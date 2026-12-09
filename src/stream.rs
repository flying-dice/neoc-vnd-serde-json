//! The values `from_reader` and `to_writer` take: what `@neoc/io` hands a script as a `Reader` and a `Writer`, and
//! anything with the same methods. They are userdata with methods in neoc, which a native module calls as a script
//! would (`reader:read_all()`, `writer:write(data)`); a table of Luau functions is the same to it.

use neoc_module::{mlua, mlua_ir};

use mlua::{IntoLuaMulti, Lua, MultiValue, ObjectLike, Value};
use mlua_ir::ir::Ty;
use mlua_ir::{FromLuaArg, Registry, Shape};

/// A value with a `read_all` method: a `std:io` `Reader`, or a table of functions that stands in for one.
pub struct Reader(Value);

/// A value with a `write` method: a `std:io` `Writer`, or a table of functions that stands in for one.
pub struct Writer(Value);

/// How a stream's value is declared: unknown, for its methods are the script's.
fn declared(reason: &str) -> Ty {
    Ty::Unknown {
        reason: reason.to_owned(),
    }
}

impl Shape for Reader {
    fn shape(_: &mut Registry) -> Ty {
        declared("a std:io Reader, or any value with a read_all method that returns the bytes")
    }
}

impl Shape for Writer {
    fn shape(_: &mut Registry) -> Ty {
        declared("a std:io Writer, or any value with a write method that takes the bytes")
    }
}

impl FromLuaArg for Reader {
    fn from_lua_arg(value: Value, _: &Lua) -> Result<Self, String> {
        with_method(value, "read_all", "a Reader").map(Reader)
    }
}

impl FromLuaArg for Writer {
    fn from_lua_arg(value: Value, _: &Lua) -> Result<Self, String> {
        with_method(value, "write", "a Writer").map(Writer)
    }
}

/// `value` when it is a table or userdata with a function `method`.
fn with_method(value: Value, method: &str, what: &str) -> Result<Value, String> {
    let found = match &value {
        Value::Table(table) => table.get::<Value>(method).ok(),
        Value::UserData(data) => data.get::<Value>(method).ok(),
        _ => None,
    };
    match found {
        Some(Value::Function(_)) => Ok(value),
        _ => Err(mlua_ir::expected(
            &format!("{what} (a value with a `{method}` method)"),
            &value,
        )),
    }
}

/// What `method` of `value` gave, called as `value:method(args)`; an error it raised is the message it said.
fn call(value: &Value, method: &str, args: impl IntoLuaMulti) -> Result<MultiValue, String> {
    let called = match value {
        Value::Table(table) => table.call_method(method, args),
        Value::UserData(data) => data.call_method(method, args),
        _ => unreachable!("a stream is a table or userdata"),
    };
    called.map_err(|error| error.to_string())
}

/// The reason in `(nil, err)`: what an error value (a typed error of `@neoc/io`, or text) says.
fn reason(error: Option<&Value>) -> String {
    match error {
        Some(Value::Table(table)) => table
            .get::<String>("message")
            .unwrap_or_else(|_| "failed".to_owned()),
        Some(Value::String(text)) => text.to_string_lossy(),
        _ => "failed".to_owned(),
    }
}

impl Reader {
    /// Everything the reader has left: `read_all()`.
    pub fn read_all(&self) -> Result<Vec<u8>, String> {
        let results = call(&self.0, "read_all", ())?;
        match results.front() {
            Some(Value::String(bytes)) => Ok(bytes.as_bytes().to_vec()),
            Some(Value::Buffer(buffer)) => Ok(buffer.to_vec()),
            Some(Value::Nil) if results.len() > 1 => Err(reason(results.get(1))),
            _ => Err("read_all gave neither bytes nor an error".to_owned()),
        }
    }
}

impl Writer {
    /// Hands `bytes` to the writer: `write(bytes)`. It succeeded only when it gave `true`; `nil` or `false`
    /// with an error, or with nothing at all, is a failure.
    pub fn write(&self, lua: &Lua, bytes: &[u8]) -> mlua::Result<Result<(), String>> {
        let data = lua.create_string(bytes)?;
        Ok(call(&self.0, "write", data).and_then(|results| {
            match (results.front(), results.get(1)) {
                (Some(Value::Boolean(true)), _) => Ok(()),
                (Some(Value::Nil | Value::Boolean(false)), Some(error)) if !error.is_nil() => {
                    Err(reason(Some(error)))
                }
                _ => Err("write gave neither true nor an error".to_owned()),
            }
        }))
    }
}
