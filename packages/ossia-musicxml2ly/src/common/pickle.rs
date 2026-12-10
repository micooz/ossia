//! Python's pickle format, read into a tree of values and written back,
//! as far as music21's cache files use it.
//!
//! music21 keeps its corpus metadata as a pickled `MetadataBundle`. Reading
//! one runs pickle's stack machine over its opcodes; what comes out is a
//! [`Pickle`]: every value the stream built, in one arena, with objects of
//! Python classes kept as the class they name, the arguments they were made
//! with and the state they were given. Nothing is imported or run. Writing
//! is the reverse: a [`Pickle`] built with [`Pickle::push`] is written as
//! protocol 5, which Python's own `pickle.loads` reads.
//!
//! ```
//! use music21::common::pickle::{Pickle, PickleValue};
//!
//! let mut built = Pickle::default();
//! let key = built.push(PickleValue::Text("title".into()));
//! let value = built.push(PickleValue::Int(7));
//! let root = built.push(PickleValue::Dict(vec![(key, value)]));
//! built.set_root(root);
//!
//! let read = Pickle::read(&built.write()).unwrap();
//! let found = read.dict_get(read.root(), "title").unwrap();
//! assert_eq!(read.get(found), &PickleValue::Int(7));
//! ```

use std::collections::HashMap;

use crate::error::{Error, Result};

/// Where a value sits in a [`Pickle`]'s arena.
pub type ValueId = usize;

/// The protocol [`Pickle::write`] writes, as music21's `pickle.dumps(...,
/// protocol=5)` does.
pub const PROTOCOL: u8 = 5;

// The opcodes read and written, as Python's `pickletools` names them.
const MARK: u8 = b'(';
const STOP: u8 = b'.';
const POP: u8 = b'0';
const POP_MARK: u8 = b'1';
const DUP: u8 = b'2';
const BININT: u8 = b'J';
const BININT1: u8 = b'K';
const BININT2: u8 = b'M';
const NONE: u8 = b'N';
const BINUNICODE: u8 = b'X';
const BINBYTES: u8 = b'B';
const SHORT_BINBYTES: u8 = b'C';
const APPEND: u8 = b'a';
const BUILD: u8 = b'b';
const GLOBAL: u8 = b'c';
const DICT: u8 = b'd';
const EMPTY_DICT: u8 = b'}';
const APPENDS: u8 = b'e';
const BINGET: u8 = b'h';
const LONG_BINGET: u8 = b'j';
const LIST: u8 = b'l';
const EMPTY_LIST: u8 = b']';
const BINPUT: u8 = b'q';
const LONG_BINPUT: u8 = b'r';
const SETITEM: u8 = b's';
const TUPLE: u8 = b't';
const EMPTY_TUPLE: u8 = b')';
const SETITEMS: u8 = b'u';
const BINFLOAT: u8 = b'G';
const PROTO: u8 = 0x80;
const NEWOBJ: u8 = 0x81;
const TUPLE1: u8 = 0x85;
const TUPLE2: u8 = 0x86;
const TUPLE3: u8 = 0x87;
const NEWTRUE: u8 = 0x88;
const NEWFALSE: u8 = 0x89;
const LONG1: u8 = 0x8a;
const REDUCE: u8 = b'R';
const SHORT_BINUNICODE: u8 = 0x8c;
const BINUNICODE8: u8 = 0x8d;
const BINBYTES8: u8 = 0x8e;
const EMPTY_SET: u8 = 0x8f;
const ADDITEMS: u8 = 0x90;
const FROZENSET: u8 = 0x91;
const NEWOBJ_EX: u8 = 0x92;
const STACK_GLOBAL: u8 = 0x93;
const MEMOIZE: u8 = 0x94;
const FRAME: u8 = 0x95;

/// How an object of a Python class was made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Construction {
    /// `cls.__new__(cls, *args)`: pickle's `NEWOBJ`, what a plain class's
    /// instance is written as.
    New,
    /// `callable(*args)`: pickle's `REDUCE`, what `OrderedDict()` is.
    Call,
}

/// One value a pickle builds.
#[derive(Clone, Debug, PartialEq)]
pub enum PickleValue {
    /// `None`.
    None,
    /// `True` or `False`.
    Bool(bool),
    /// An `int` that fits in 64 bits.
    Int(i64),
    /// A `float`.
    Float(f64),
    /// A `str`.
    Text(String),
    /// A `bytes`.
    Bytes(Vec<u8>),
    /// A `tuple`.
    Tuple(Vec<ValueId>),
    /// A `list`.
    List(Vec<ValueId>),
    /// A `dict`, its items in order.
    Dict(Vec<(ValueId, ValueId)>),
    /// A `set` or `frozenset`.
    Set(Vec<ValueId>),
    /// A class or function, by its module and name.
    Global {
        /// Its module's dotted name.
        module: String,
        /// Its name there.
        name: String,
    },
    /// An object made from a class or callable.
    Object {
        /// The [`PickleValue::Global`] it was made from.
        class: ValueId,
        /// How it was made.
        construction: Construction,
        /// The arguments it was made with.
        args: Vec<ValueId>,
        /// What `BUILD` gave it: its `__setstate__` argument or `__dict__`.
        state: Option<ValueId>,
        /// What was appended to it, as to a list.
        items: Vec<ValueId>,
        /// What was set in it, as in a dict.
        entries: Vec<(ValueId, ValueId)>,
    },
}

/// A pickle's values, as read or as built to be written.
#[derive(Clone, Debug, Default)]
pub struct Pickle {
    values: Vec<PickleValue>,
    root: ValueId,
}

impl Pickle {}

/// What sits on the reading stack: a value, or a mark.
#[derive(Clone, Copy)]
enum Slot {
    Value(ValueId),
    Mark,
}

/// Pickle's stack machine.
struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
    stack: Vec<Slot>,
    memo: HashMap<u64, ValueId>,
    built: Pickle,
}

impl<'a> Reader<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            at: 0,
            stack: Vec::new(),
            memo: HashMap::new(),
            built: Pickle::default(),
        }
    }
}
