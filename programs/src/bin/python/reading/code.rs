//! What the compiler makes of a program: small steps for a machine with a stack.

use super::tree::{Binary, Compare, Unary};
use crate::values::text::Text;
use crate::values::value::Value;
use alloc::rc::Rc;
use alloc::vec::Vec;

/// One step. The numbers are places in the lists of the code, or steps to go to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op {
    Nothing,
    Constant(u32),
    Pop,
    /// Puts the value at the top there once more.
    Copy,
    CopyTwo,
    Swap,
    /// Moves the top value below the two others.
    SinkTwo,

    LoadLocal(u32),
    StoreLocal(u32),
    DeleteLocal(u32),
    LoadCell(u32),
    StoreCell(u32),
    DeleteCell(u32),
    LoadGlobal(u32),
    StoreGlobal(u32),
    DeleteGlobal(u32),
    LoadName(u32),
    StoreName(u32),
    DeleteName(u32),
    /// The name in the class, or else the cell.
    LoadNameOrCell(u32, u32),

    LoadAttribute(u32),
    StoreAttribute(u32),
    DeleteAttribute(u32),
    /// Leaves a function and its `self`, for `CallMethod`.
    LoadMethod(u32),
    GetItem,
    SetItem,
    DeleteItem,
    BuildSlice,

    Unary(Unary),
    Binary(Binary),
    Change(Binary),
    Compare(Compare),

    Jump(u32),
    JumpIfFalse(u32),
    JumpIfTrue(u32),
    /// These keep the value if they jump.
    JumpIfFalseOrPop(u32),
    JumpIfTrueOrPop(u32),

    GetIterator,
    /// Puts the next value on top. After the last one, takes the iterator away and jumps.
    ForNext(u32),

    BuildTuple(u32),
    BuildList(u32),
    BuildSet(u32),
    BuildDict(u32),
    BuildText(u32),
    /// How far below the top the list or dictionary is.
    AppendList(u32),
    AddSet(u32),
    AddDict(u32),
    /// Adds everything in the top value to what is below it.
    ExtendList,
    ExtendSet,
    ExtendDict,
    /// The same for what comes after `*` and `**` in a call.
    ExtendArguments,
    ExtendNamed,
    ListToTuple,
    /// Turns a value into text. The character is `r`, `s`, `a` or zero.
    Show(char),
    /// The format is on top of the value.
    Format,

    Unpack(u32),
    /// How many come before the one with the star, and after it.
    UnpackStar(u16, u16),

    MakeFunction(u32),
    MakeClass,
    Call(u32),
    CallMethod(u32),
    /// The number of all arguments, and the names of the last ones.
    CallNamed(u32, u32),
    /// With a tuple and a dictionary.
    CallStar,

    Return,
    Yield,
    YieldFrom,

    /// If something goes wrong from now on, go there with the exception on top.
    Handle(u32),
    /// The same, but the top value is not there yet.
    HandleBelow(u32),
    EndHandle,
    /// Begins or ends dealing with the exception on top.
    BeginError,
    EndError,
    IsError,
    Raise,
    RaiseFrom,
    RaiseAgain,
    /// Passes on the exception on top.
    PassOn,
    AssertFailed,

    EnterWith,
    LeaveWith,
    /// Tells `with` about an exception. Leaves whether that settles it.
    LeaveWithError,

    /// Imports a module with everything in its path, and leaves the first one of those.
    Import(u32),
    /// The same, but it leaves the last one. The name can have dots in front.
    ImportLast(u32),
    /// Takes something out of the module on top, which stays.
    ImportFrom(u32),
    ImportAll,

    /// Whether the top value is a sequence with at least or exactly so many items.
    IsSequence(u32, bool),
    /// Whether it is a dictionary with the keys in the tuple on top. Leaves the values.
    HasKeys,
    /// A dictionary without these keys.
    OtherKeys,
    /// The class is on top. The constant has how many are positional, and the names.
    FitsClass(u32, u32),

    /// All names of the function, or of the module.
    Locals,
    Globals,

    /// Shows a value, when someone types at the prompt.
    Echo,
}

#[derive(Debug)]
pub struct Code {
    pub name: Rc<Text>,
    /// With the functions and classes around it.
    pub full_name: Rc<Text>,
    pub file: Rc<str>,
    pub first_line: u32,
    pub ops: Vec<Op>,
    /// The line of each step.
    pub lines: Vec<u32>,
    pub constants: Vec<Value>,
    pub names: Vec<Rc<Text>>,
    pub codes: Vec<Rc<Code>>,
    pub locals: Vec<Rc<Text>>,
    /// Slots without a name, after the locals.
    pub hidden: usize,

    pub positional: usize,
    pub positional_only: usize,
    pub named_only: usize,
    pub has_star: bool,
    pub has_double_star: bool,

    pub cells: Vec<Rc<Text>>,
    /// Parameters that are cells: the slot and the cell.
    pub cell_parameters: Vec<(u32, u32)>,
    /// For every cell from outside: which one it is there.
    pub free: Vec<u32>,
    pub free_names: Vec<Rc<Text>>,
    pub is_generator: bool,
    pub documentation: Option<Rc<Text>>,
    /// The texts of the types behind the parameters, and behind `->`.
    pub annotations: Vec<(Rc<Text>, Rc<Text>)>,
}

impl Code {
    pub fn slots(&self) -> usize {
        self.locals.len() + self.hidden
    }

    /// How many slots the arguments fill.
    pub fn parameters(&self) -> usize {
        self.positional
            + self.named_only
            + usize::from(self.has_star)
            + usize::from(self.has_double_star)
    }

    pub fn line_at(&self, at: usize) -> u32 {
        self.lines.get(at).copied().unwrap_or(self.first_line)
    }
}
