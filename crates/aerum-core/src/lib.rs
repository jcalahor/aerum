pub mod client;
pub mod router;
pub mod serve;
pub mod transport;

pub use client::AerumClient;
pub use router::Router;
pub use serve::serve;
pub use transport::Transport;

use std::collections::HashMap;
use std::ops::{Add, Sub};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FnId(pub(crate) u8);

#[derive(Debug, Clone, Copy)]
pub enum Value {
    Int(i64),
    Float(f64),
}

impl Value {
    pub const WIRE_SIZE: usize = 9; // 1 tag + 8 data

    pub fn encode(self) -> [u8; Self::WIRE_SIZE] {
        let mut buf = [0u8; Self::WIRE_SIZE];
        match self {
            Value::Int(v) => {
                buf[0] = 0;
                buf[1..9].copy_from_slice(&v.to_le_bytes());
            }
            Value::Float(v) => {
                buf[0] = 1;
                buf[1..9].copy_from_slice(&v.to_le_bytes());
            }
        }
        buf
    }

    pub fn decode(buf: &[u8]) -> Option<Self> {
        if buf.len() < Self::WIRE_SIZE {
            return None;
        }
        match buf[0] {
            0 => Some(Value::Int(i64::from_le_bytes(buf[1..9].try_into().ok()?))),
            1 => Some(Value::Float(f64::from_le_bytes(buf[1..9].try_into().ok()?))),
            _ => None,
        }
    }
}

impl std::fmt::Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Value::Int(v)   => write!(f, "{}", v),
            Value::Float(v) => write!(f, "{}", v),
        }
    }
}

impl Add for Value {
    type Output = Value;
    fn add(self, rhs: Value) -> Value {
        match (self, rhs) {
            (Value::Int(a),   Value::Int(b))   => Value::Int(a + b),
            (Value::Int(a),   Value::Float(b)) => Value::Float(a as f64 + b),
            (Value::Float(a), Value::Int(b))   => Value::Float(a + b as f64),
            (Value::Float(a), Value::Float(b)) => Value::Float(a + b),
        }
    }
}

impl Sub for Value {
    type Output = Value;
    fn sub(self, rhs: Value) -> Value {
        match (self, rhs) {
            (Value::Int(a),   Value::Int(b))   => Value::Int(a - b),
            (Value::Int(a),   Value::Float(b)) => Value::Float(a as f64 - b),
            (Value::Float(a), Value::Int(b))   => Value::Float(a - b as f64),
            (Value::Float(a), Value::Float(b)) => Value::Float(a - b),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Request {
    pub a: Value,
    pub b: Value,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Command {
    pub fn_id:   FnId,
    pub request: Request,
}

impl Command {
    pub const WIRE_SIZE: usize = 1 + Value::WIRE_SIZE * 2; // 19

    pub fn encode(&self) -> [u8; Self::WIRE_SIZE] {
        let mut buf = [0u8; Self::WIRE_SIZE];
        buf[0] = self.fn_id.0;
        buf[1..10].copy_from_slice(&self.request.a.encode());
        buf[10..19].copy_from_slice(&self.request.b.encode());
        buf
    }

    pub fn decode(buf: &[u8]) -> Option<Self> {
        if buf.len() < Self::WIRE_SIZE {
            return None;
        }
        let fn_id = FnId(buf[0]);
        let a = Value::decode(&buf[1..10])?;
        let b = Value::decode(&buf[10..19])?;
        Some(Self { fn_id, request: Request { a, b } })
    }
}

pub struct Response {
    pub result: Value,
}

impl Response {
    pub const WIRE_SIZE: usize = Value::WIRE_SIZE; // 9

    pub fn encode(&self) -> [u8; Self::WIRE_SIZE] {
        self.result.encode()
    }

    pub fn decode(buf: &[u8]) -> Option<Self> {
        if buf.len() < Self::WIRE_SIZE {
            return None;
        }
        let result = Value::decode(buf)?;
        Some(Self { result })
    }
}

pub(crate) struct FunctionRegistry {
    fns:   HashMap<u8, Box<dyn Fn(Value, Value) -> Value + Send + Sync>>,
    names: HashMap<u8, &'static str>,
}

impl FunctionRegistry {
    pub fn new() -> Self {
        Self { fns: HashMap::new(), names: HashMap::new() }
    }

    pub fn register<F>(&mut self, id: u8, name: &'static str, f: F)
    where
        F: Fn(Value, Value) -> Value + Send + Sync + 'static,
    {
        self.fns.insert(id, Box::new(f));
        self.names.insert(id, name);
    }

    pub fn call(&self, fn_id: FnId, a: Value, b: Value) -> Option<Value> {
        self.fns.get(&fn_id.0).map(|f| f(a, b))
    }

    pub fn name(&self, fn_id: FnId) -> &str {
        self.names.get(&fn_id.0).copied().unwrap_or("unknown")
    }
}
