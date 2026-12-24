//! Runs the small programs in the ACPI tables. The firmware brings them along to
//! explain how the parts of this device work that have no standard, such as its
//! battery, or how its touchpad is connected.
//!
//! They are in a language called AML. Nothing in here can bring down the kernel:
//! whatever does not make sense ends the method with a problem.

mod fields;
mod heap;
mod names;
mod run;
mod test;
mod values;

pub use heap::Value;
pub use names::{Kind, Name, Node, NodeId, ROOT};
pub use test::self_test;

use heap::Heap;
use names::Names;
use run::{Cursor, Frame};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    /// The code makes no sense.
    Damaged,
    /// Nothing has this name.
    NotFound,
    WrongType,
    NoMemory,
    /// Too many methods call each other.
    TooDeep,
    /// It takes too long.
    TooLong,
    DivisionByZero,
    /// There is a part of the language that this does not know.
    Unsupported(u8),
    /// The hardware does not answer, or the kernel cannot reach it.
    NoHardware,
}

/// Where registers are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Space {
    Memory,
    Ports,
    Pci {
        bus: u8,
        slot: u8,
        function: u8,
    },
    /// The controller that runs the battery, the fans and the keys of a laptop.
    Controller,
}

/// The number that the code has for `Space::Controller`.
pub const CONTROLLER: u8 = 3;

/// What the methods work with. Sizes are in bytes: 1, 2, 4 or 8.
pub trait Hardware {
    fn read(&mut self, space: Space, address: u64, size: u8) -> Result<u64, Problem>;
    fn write(&mut self, space: Space, address: u64, size: u8, value: u64) -> Result<(), Problem>;
    /// Waits for this many microseconds.
    fn wait(&mut self, microseconds: u64);
    /// Microseconds since some time.
    fn time(&mut self) -> u64;
    /// Something about a device has changed.
    fn notify(&mut self, id: NodeId, value: u64);
}

/// Every running method has eight variables and seven arguments, and one that
/// nobody uses.
const SLOTS_PER_METHOD: usize = 16;
const MAX_METHODS: usize = 32;
pub const SLOTS: usize = SLOTS_PER_METHOD * MAX_METHODS;
pub type Slots = [Value; SLOTS];

/// The memory that all of this works in.
pub struct Memory<'a> {
    pub nodes: &'a mut [Node],
    pub heap: &'a mut [u64],
    pub slots: &'a mut Slots,
}

pub struct Machine<'a, H> {
    code: &'a [u8],
    names: Names<'a>,
    heap: Heap<'a>,
    slots: &'a mut Slots,
    used_slots: usize,
    /// Old code only has numbers with 32 bits.
    has_long_numbers: bool,
    /// The address of something on the stack when it started, and how far down
    /// it got since the beginning.
    stack_start: usize,
    pub deepest: usize,
    until: u64,
    /// How many parts of the tables could not be used, and why the first one.
    pub skipped: usize,
    pub first_problem: Option<(Problem, usize)>,
    pub hardware: H,
}

impl<'a, H: Hardware> Machine<'a, H> {
    /// `code` has every table behind each other, without the headers.
    pub fn new(code: &'a [u8], has_long_numbers: bool, memory: Memory<'a>, hardware: H) -> Self {
        let mut names = Names::new(memory.nodes);
        for name in [b"_GPE", b"_PR_", b"_SB_", b"_SI_", b"_TZ_"] {
            let _ = names.add(ROOT, *name, Kind::Scope);
        }
        let _ = names.add(ROOT, *b"_GL_", Kind::Mutex);
        let _ = names.add(ROOT, *b"_OSI", Kind::AsksForSystem);
        let _ = names.add(ROOT, *b"_REV", Kind::Value(Value::Integer(2)));
        let mut heap = Heap::new(memory.heap);
        let system = heap.add_bytes(b"Microsoft Windows NT".iter().copied());
        let system = system.map_or(Value::Nothing, Value::Text);
        let _ = names.add(ROOT, *b"_OS_", Kind::Value(system));
        Self {
            code,
            names,
            heap,
            slots: memory.slots,
            used_slots: 0,
            has_long_numbers,
            stack_start: 0,
            deepest: 0,
            until: 0,
            skipped: 0,
            first_problem: None,
            hardware,
        }
    }

    /// Reads one of the tables, which is a part of the code.
    pub fn load(&mut self, start: usize, end: usize) {
        self.prepare();
        let frame = Frame {
            scope: ROOT,
            slots: 0,
            is_loading: true,
        };
        // Each table can use the variables, although they hardly ever do.
        self.used_slots = SLOTS_PER_METHOD;
        let end = end.min(self.code.len());
        if let Err(problem) = self.block(Cursor { at: start, end }, &frame) {
            self.skip(problem, start);
        }
        self.used_slots = 0;
    }

    fn skip(&mut self, problem: Problem, at: usize) {
        self.skipped += 1;
        self.first_problem.get_or_insert((problem, at));
    }

    /// Gets ready to run something from the outside.
    fn prepare(&mut self) {
        const LONGEST: u64 = 5_000_000;
        self.stack_start = run::stack_position();
        self.until = self.hardware.time() + LONGEST;
        if self.heap.is_half_full() {
            self.heap.start_move();
            let heap = &mut self.heap;
            self.names.visit_values(|value| heap.rescue(value));
            self.heap.finish_move();
        }
    }

    pub fn find(&self, scope: NodeId, path: &str) -> Option<NodeId> {
        self.names.find(scope, path)
    }

    pub fn kind(&self, id: NodeId) -> Kind {
        self.names.kind(id).unwrap_or(Kind::Scope)
    }

    pub fn name(&self, id: NodeId) -> Name {
        self.names.name(id)
    }

    pub fn parent(&self, id: NodeId) -> Option<NodeId> {
        self.names.parent(id)
    }

    pub fn children(&self, id: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        self.names.children(id)
    }

    /// Everything that the tables have.
    pub fn all(&self) -> impl Iterator<Item = NodeId> + use<H> {
        0..self.names.count() as NodeId
    }

    /// Reads something, or runs it if it is a method. The result, and values from
    /// `new_buffer`, are only good until the next time.
    pub fn evaluate(&mut self, id: NodeId, arguments: &[Value]) -> Result<Value, Problem> {
        if arguments.is_empty() {
            self.prepare();
        }
        let value = match self.names.kind(id)? {
            Kind::Method { .. } => self.call(id, arguments)?,
            _ => self.read_node(id)?,
        };
        self.settle(value)
    }

    /// The same for something in a scope.
    pub fn get(&mut self, scope: NodeId, path: &str) -> Result<Value, Problem> {
        let id = self.find(scope, path).ok_or(Problem::NotFound)?;
        self.evaluate(id, &[])
    }

    pub fn get_integer(&mut self, scope: NodeId, path: &str) -> Result<u64, Problem> {
        let value = self.get(scope, path)?;
        self.as_integer(value)
    }

    /// Runs a method that gets numbers.
    pub fn run(&mut self, id: NodeId, numbers: &[u64]) -> Result<Value, Problem> {
        self.prepare();
        let mut arguments = [Value::Nothing; 7];
        for (argument, number) in arguments.iter_mut().zip(numbers) {
            *argument = Value::Integer(*number);
        }
        self.evaluate(id, &arguments[..numbers.len().min(7)])
    }

    /// Runs a device's own method, as `_DSM` calls it: with an identifier, a
    /// revision and the number of a function.
    pub fn run_special(
        &mut self,
        device: NodeId,
        identifier: &[u8; 16],
        revision: u64,
        function: u64,
    ) -> Result<Value, Problem> {
        self.prepare();
        let method = self.find(device, "_DSM").ok_or(Problem::NotFound)?;
        let identifier = self.heap.add_bytes(identifier.iter().copied())?;
        let nothing = self.heap.new_package(0)?;
        let arguments = [
            Value::Buffer(identifier),
            Value::Integer(revision),
            Value::Integer(function),
            Value::Package(nothing),
        ];
        self.evaluate(method, &arguments)
    }

    pub fn part_of(&mut self, package: Value, place: usize) -> Result<Value, Problem> {
        let Value::Package(block) = package else {
            return Err(Problem::WrongType);
        };
        let value = self.heap.element(block, place).ok_or(Problem::NotFound)?;
        self.settle(value)
    }

    /// A number in a package.
    pub fn integer_in(&mut self, package: Value, place: usize) -> Result<u64, Problem> {
        let value = self.part_of(package, place)?;
        self.as_integer(value)
    }

    /// Copies a buffer or text, and returns how long it is.
    pub fn copy_bytes(&self, value: Value, to: &mut [u8]) -> Option<usize> {
        let (Value::Buffer(block) | Value::Text(block)) = value else {
            return None;
        };
        for (to, from) in to.iter_mut().zip(self.heap.bytes(block)) {
            *to = from;
        }
        Some(self.heap.length(block).min(to.len()))
    }

    /// Is this a device of a kind, such as `PNP0C0A`?
    pub fn is_device(&mut self, id: NodeId, wanted: &str) -> bool {
        if self.kind(id) != Kind::Device {
            return false;
        }
        for name in ["_HID", "_CID"] {
            let Ok(value) = self.get(id, name) else {
                continue;
            };
            let count = match value {
                Value::Package(block) => self.heap.length(block),
                _ => 1,
            };
            for place in 0..count {
                let value = match value {
                    Value::Package(block) => self.heap.element(block, place),
                    _ => Some(value),
                };
                if value.is_some_and(|value| self.is_identifier(value, wanted)) {
                    return true;
                }
            }
        }
        false
    }

    fn is_identifier(&self, value: Value, wanted: &str) -> bool {
        match value {
            Value::Text(block) => self.heap.bytes(block).eq(wanted.bytes()),
            Value::Integer(number) => compress(wanted) == Some(number as u32),
            _ => false,
        }
    }

    /// Is a device there, and does it work? Everything is, unless it says
    /// something else.
    pub fn is_present(&mut self, id: NodeId) -> bool {
        const IS_THERE: u64 = 1 << 0;
        const WORKS: u64 = 1 << 3;
        match self.get_integer(id, "_STA") {
            Ok(status) => status & (IS_THERE | WORKS) != 0,
            Err(problem) => problem == Problem::NotFound,
        }
    }
}

/// Three letters and four digits fit into a number, which is how the tables have
/// most of them.
fn compress(text: &str) -> Option<u32> {
    let bytes: &[u8; 7] = text.as_bytes().try_into().ok()?;
    let letters = bytes[..3].iter().try_fold(0, |sum, &letter| {
        letter
            .is_ascii_uppercase()
            .then(|| sum << 5 | u32::from(letter - 0x40))
    })?;
    let digits = u32::from_str_radix(text.get(3..)?, 16).ok()?;
    Some((letters << 16 | digits).swap_bytes())
}
