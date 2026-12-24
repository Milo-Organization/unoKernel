//! Everything that has a name. The names form a tree, like files and folders do,
//! where devices are the folders.

use super::Problem;
use super::heap::{Block, Value};

/// The number of something with a name.
pub type NodeId = u32;
pub type Name = [u8; 4];

pub const ROOT: NodeId = 0;
const NONE: NodeId = u32::MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Scope,
    Device,
    Processor,
    PowerResource,
    ThermalZone,
    Alias(NodeId),
    Value(Value),
    Method {
        start: u32,
        end: u32,
        arguments: u8,
    },
    /// The method with which the firmware asks what the system can do.
    AsksForSystem,
    /// Registers or memory that fields are in.
    Region {
        space: u8,
        address: u64,
        length: u64,
    },
    /// Some bits of something. The offset is in bits.
    Field {
        source: Source,
        offset: u32,
        length: u32,
        flags: u8,
    },
    BufferField {
        block: Block,
        offset: u32,
        length: u32,
    },
    Mutex,
    Event,
}

/// How to get to the bits of a field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Region(NodeId),
    /// One field picks what the other one shows.
    Index {
        index: NodeId,
        data: NodeId,
    },
    /// The region shows something else for each value of another field.
    Bank {
        region: NodeId,
        bank: NodeId,
        value: u32,
    },
}

#[derive(Clone, Copy)]
pub struct Node {
    name: Name,
    parent: NodeId,
    next: NodeId,
    first: NodeId,
    kind: Kind,
}

impl Node {
    pub const EMPTY: Self = Self {
        name: [0; 4],
        parent: ROOT,
        next: NONE,
        first: NONE,
        kind: Kind::Scope,
    };
}

pub struct Names<'a> {
    nodes: &'a mut [Node],
    count: usize,
}

impl<'a> Names<'a> {
    /// There has to be room for at least one.
    pub fn new(nodes: &'a mut [Node]) -> Self {
        nodes[0] = Node::EMPTY;
        Self { nodes, count: 1 }
    }

    pub fn count(&self) -> usize {
        self.count
    }

    fn get(&self, id: NodeId) -> Option<&Node> {
        self.nodes[..self.count].get(id as usize)
    }

    pub fn kind(&self, id: NodeId) -> Result<Kind, Problem> {
        self.get(id).map(|node| node.kind).ok_or(Problem::NotFound)
    }

    pub fn set_kind(&mut self, id: NodeId, kind: Kind) {
        if let Some(node) = self.nodes[..self.count].get_mut(id as usize) {
            node.kind = kind;
        }
    }

    pub fn name(&self, id: NodeId) -> Name {
        self.get(id).map_or([0; 4], |node| node.name)
    }

    pub fn parent(&self, id: NodeId) -> Option<NodeId> {
        self.get(id).filter(|_| id != ROOT).map(|node| node.parent)
    }

    pub fn add(&mut self, parent: NodeId, name: Name, kind: Kind) -> Result<NodeId, Problem> {
        let next = self.get(parent).ok_or(Problem::NotFound)?.first;
        let id = self.count;
        *self.nodes.get_mut(id).ok_or(Problem::NoMemory)? = Node {
            name,
            parent,
            next,
            first: NONE,
            kind,
        };
        self.nodes[parent as usize].first = id as NodeId;
        self.count += 1;
        Ok(id as NodeId)
    }

    /// Removes everything that was added since there were this many.
    pub fn truncate(&mut self, count: usize) {
        while self.count > count {
            self.count -= 1;
            // The newest one is always the first one of its parent.
            let Node { parent, next, .. } = self.nodes[self.count];
            self.nodes[parent as usize].first = next;
        }
    }

    pub fn children(&self, id: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        let step = |id: NodeId| (id != NONE).then_some(id);
        let first = self.get(id).and_then(|node| step(node.first));
        core::iter::successors(first, move |&id| step(self.get(id)?.next))
    }

    /// The one with this name right below another one.
    pub fn child(&self, id: NodeId, name: Name) -> Option<NodeId> {
        let found = self.children(id).find(|&child| self.name(child) == name)?;
        match self.get(found)?.kind {
            Kind::Alias(target) => Some(target),
            _ => Some(found),
        }
    }

    /// Looks in a scope, and then in everything around it.
    pub fn search(&self, scope: NodeId, name: Name) -> Option<NodeId> {
        let mut scopes = core::iter::successors(Some(scope), |&id| self.parent(id));
        scopes.find_map(|scope| self.child(scope, name))
    }

    /// Finds something from a text such as `\_SB.PCI0` or `_STA`.
    pub fn find(&self, scope: NodeId, path: &str) -> Option<NodeId> {
        let (mut scope, mut rest) = match path.strip_prefix('\\') {
            Some(rest) => (ROOT, rest),
            None => (scope, path),
        };
        while let Some(shorter) = rest.strip_prefix('^') {
            scope = self.parent(scope)?;
            rest = shorter;
        }
        let mut parts = rest.split('.').filter(|part| !part.is_empty());
        parts.try_fold(scope, |scope, part| {
            // Short names have underlines behind them.
            let mut name = [b'_'; 4];
            name.get_mut(..part.len())?.copy_from_slice(part.as_bytes());
            self.child(scope, name)
        })
    }

    /// Replaces every value and block, for when they move.
    pub fn visit_values(&mut self, mut move_value: impl FnMut(Value) -> Value) {
        for node in &mut self.nodes[..self.count] {
            match &mut node.kind {
                Kind::Value(value) => *value = move_value(*value),
                Kind::BufferField { block, .. } => {
                    if let Value::Buffer(new) = move_value(Value::Buffer(*block)) {
                        *block = new;
                    }
                }
                _ => {}
            }
        }
    }
}
