//! What the parser makes of a program: statements, and expressions in them.

use alloc::boxed::Box;
use alloc::rc::Rc;
use alloc::vec::Vec;

pub type Name = Rc<str>;

#[derive(Clone, Debug)]
pub enum Constant {
    None,
    True,
    False,
    Dots,
    /// Digits, and their base.
    Int(Rc<str>, u32),
    Float(f64),
    Text(Rc<str>),
    Bytes(Rc<[u8]>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unary {
    Not,
    Minus,
    Plus,
    Invert,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Binary {
    Add,
    Subtract,
    Multiply,
    Divide,
    FloorDivide,
    Modulo,
    Power,
    MatrixMultiply,
    ShiftLeft,
    ShiftRight,
    And,
    Or,
    Xor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Compare {
    Equal,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    In,
    NotIn,
    Is,
    IsNot,
}

#[derive(Clone, Debug)]
pub struct Expression {
    pub line: u32,
    pub kind: ExpressionKind,
}

#[derive(Clone, Debug)]
pub enum ExpressionKind {
    Constant(Constant),
    Name(Name),
    /// An f-string.
    Joined(Vec<Piece>),
    Tuple(Vec<Expression>),
    List(Vec<Expression>),
    Set(Vec<Expression>),
    /// Without a key, all of another dictionary goes in.
    Dict(Vec<(Option<Expression>, Expression)>),
    Unary(Unary, Box<Expression>),
    Binary(Binary, Box<Expression>, Box<Expression>),
    /// `and`, or `or` if the first one is false.
    Logic(bool, Vec<Expression>),
    Compare(Box<Expression>, Vec<(Compare, Expression)>),
    /// The condition, and the values if it is true or not.
    Choice(Box<[Expression; 3]>),
    Lambda(Box<Function>),
    Call(Box<Expression>, Vec<Argument>),
    Attribute(Box<Expression>, Name),
    Item(Box<Expression>, Box<Expression>),
    Slice(Box<[Option<Expression>; 3]>),
    Star(Box<Expression>),
    Comprehension(Box<Comprehension>),
    Yield(Option<Box<Expression>>),
    YieldFrom(Box<Expression>),
    /// `name := value`
    Named(Name, Box<Expression>),
}

/// A part of an f-string.
#[derive(Clone, Debug)]
pub enum Piece {
    Text(Rc<str>),
    Value {
        value: Expression,
        /// `r`, `s` or `a`, after an exclamation mark.
        conversion: Option<char>,
        format: Vec<Piece>,
    },
}

#[derive(Clone, Debug)]
pub enum Argument {
    One(Expression),
    Star(Expression),
    Named(Name, Expression),
    DoubleStar(Expression),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Collects {
    List,
    Set,
    Dict,
    Generator,
}

#[derive(Clone, Debug)]
pub struct Comprehension {
    pub scope: usize,
    pub collects: Collects,
    /// The key for dictionaries, or the value.
    pub item: Expression,
    pub value: Option<Expression>,
    pub loops: Vec<ComprehensionLoop>,
}

#[derive(Clone, Debug)]
pub struct ComprehensionLoop {
    pub target: Expression,
    pub iterable: Expression,
    pub conditions: Vec<Expression>,
}

#[derive(Clone, Debug)]
pub struct Parameter {
    pub name: Name,
    pub default: Option<Expression>,
}

#[derive(Clone, Debug, Default)]
pub struct Parameters {
    pub positional: Vec<Parameter>,
    /// How many of those cannot be given by name.
    pub positional_only: usize,
    pub star: Option<Name>,
    pub named_only: Vec<Parameter>,
    pub double_star: Option<Name>,
    /// The texts behind the names, and the one for the result.
    pub annotations: Vec<(Name, Rc<str>)>,
}

#[derive(Clone, Debug)]
pub struct Function {
    pub scope: usize,
    pub name: Name,
    pub parameters: Parameters,
    pub body: Vec<Statement>,
    pub decorators: Vec<Expression>,
}

#[derive(Clone, Debug)]
pub struct Class {
    pub scope: usize,
    pub name: Name,
    pub arguments: Vec<Argument>,
    pub body: Vec<Statement>,
    pub decorators: Vec<Expression>,
}

#[derive(Clone, Debug)]
pub struct Statement {
    pub line: u32,
    pub kind: StatementKind,
}

pub type Block = Vec<Statement>;

#[derive(Clone, Debug)]
pub enum StatementKind {
    Expression(Expression),
    /// The targets from left to right, and the value.
    Assign(Vec<Expression>, Expression),
    ChangeAssign(Binary, Expression, Expression),
    /// The target, the text of the annotation, and the value if there is one.
    Annotate(Expression, Rc<str>, Option<Expression>),
    Delete(Vec<Expression>),
    Pass,
    Break,
    Continue,
    Return(Option<Expression>),
    Raise(Option<Expression>, Option<Expression>),
    Assert(Expression, Option<Expression>),
    Global(Vec<Name>),
    Nonlocal(Vec<Name>),
    /// Modules with dots in their names, and what they are called here.
    Import(Vec<(Name, Option<Name>)>),
    /// How many folders to go up, the module, and what to take. Without names, that is
    /// everything.
    ImportFrom(u32, Name, Option<Vec<(Name, Option<Name>)>>),
    If(Expression, Block, Block),
    While(Expression, Block, Block),
    For(Expression, Expression, Block, Block),
    Try(Box<Try>),
    With(Vec<(Expression, Option<Expression>)>, Block),
    Function(Box<Function>),
    Class(Box<Class>),
    Match(Expression, Vec<Case>),
}

#[derive(Clone, Debug)]
pub struct Try {
    pub body: Block,
    pub handlers: Vec<Handler>,
    pub otherwise: Block,
    pub finally: Block,
}

#[derive(Clone, Debug)]
pub struct Handler {
    pub line: u32,
    pub class: Option<Expression>,
    pub name: Option<Name>,
    pub body: Block,
}

#[derive(Clone, Debug)]
pub struct Case {
    pub pattern: Pattern,
    pub condition: Option<Expression>,
    pub body: Block,
}

#[derive(Clone, Debug)]
pub enum Pattern {
    /// Fits everything, and can give it a name.
    Any(Option<Name>),
    Value(Expression),
    /// `None`, `True` or `False`, which have to be the same thing.
    Same(Expression),
    Sequence(Vec<Pattern>),
    /// Everything else in a sequence.
    Star(Option<Name>),
    Mapping(Vec<(Expression, Pattern)>, Option<Name>),
    Class(Expression, Vec<Pattern>, Vec<(Name, Pattern)>),
    Or(Vec<Pattern>),
    As(Box<Pattern>, Name),
}
