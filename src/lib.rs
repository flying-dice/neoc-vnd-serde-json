//! `require("@serde_json")`: JSON text in and out, as a native neoc module over the `serde_json` crate. It is the
//! `vnd:serde_json` module of earlier neoc releases (the `_legacy` crate, recoverable from this repository's history)
//! with the same five functions and typed errors.
//!
//! | Function                   | Rust equivalent                               |
//! |----------------------------|-----------------------------------------------|
//! | `from_reader(reader)`      | `serde_json::from_slice` on all of the reader |
//! | `from_str(text)`           | `serde_json::from_slice`                      |
//! | `to_string(value)`         | `serde_json::to_string`                       |
//! | `to_string_pretty(value)`  | `serde_json::to_string_pretty`                |
//! | `to_writer(value, writer)` | `serde_json::to_string`, written out          |
//!
//! Decoding walks the document straight onto the Lua stack through `neoc-module`'s serde bridge, and encoding walks
//! the table where it lies into `serde_json`; nothing goes through an mlua reference. A parsed document is plain
//! Luau data: an object is a table keyed by name, an array a sequence (marked, so an empty one is written as `[]`
//! again), and `null` is `serde_json.null`. Objects are written with their keys sorted.
//!
//! The API's rules:
//! - A failure is a typed error: `DecodeError` (`syntax` or `eof`, with the line and column) and `EncodeError`
//!   (`too_deep`, `unsupported`), returned as `nil, err`.
//! - What is not plain data (a function, a buffer anywhere inside, a table that contains itself, text that is not
//!   UTF-8, a sparse array, a key that is not a string or number) cannot be written: `unsupported`, and
//!   `too_deep` past 127 levels (a table that contains itself is one).
//! - `from_reader` and `to_writer` take a `std:io` `Reader` and `Writer` as `@neoc/io` hands them to a script, and
//!   any value with the same methods (`read_all()`, `write(data)`), such as a table of Luau functions. Their
//!   failures are `ReadError` and `WriteError`, which add `io` to the kinds above.
//! - A native module cannot yield: a reader or writer is called to completion before the function returns.

// What mlua-ir's macros imply for the module below: a script's value is read before the call, so a function takes it
// owned (`needless_pass_by_value`), and a module is named after what it exposes (`module_inception`).
#![allow(clippy::needless_pass_by_value, clippy::module_inception)]

use neoc_module::{mlua, mlua_ir};

mod sorted;
mod stream;
mod text;

/// JSON text in and out for neoc, over the `serde_json` crate.
#[mlua_ir::module("serde_json")]
mod api {
    use std::cell::Cell;

    use super::stream::{Reader, Writer};
    use super::text;
    use super::{mlua, mlua_ir};
    use mlua::Lua;
    use mlua_ir::{Bytes, Live, LuaError};
    use neoc_module::serde::{self as bridge, Options};
    use serde::Serialize;

    mlua_ir::unknown_reason!(
        /// Why a decoded document has no declared shape.
        Json = "whatever JSON text was decoded: its shape is the text's, not this API's"
    );
    mlua_ir::unknown_reason!(
        /// Why a value to write takes any shape.
        Data = "any plain data: tables, strings, numbers, booleans, nil and serde_json.null"
    );

    /// Why a text is not JSON.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, thiserror::Error, LuaError)]
    #[serde(tag = "kind", rename_all = "snake_case")]
    pub enum DecodeError {
        /// The text breaks JSON's grammar, has text after the document, is not UTF-8, or nests deeper than
        /// 127 levels.
        #[error("line {line}, column {column}: {reason}")]
        Syntax {
            /// The line the parser stopped on, counting from 1.
            line: u32,
            /// The column (in bytes), counting from 1.
            column: u32,
            /// What is wrong.
            reason: String,
        },
        /// The text ends before the document does (an empty text, an unclosed string, array or object).
        #[error("line {line}, column {column}: {reason}")]
        Eof {
            /// The line the text ends on, counting from 1.
            line: u32,
            /// The column (in bytes), counting from 1.
            column: u32,
            /// What was still expected.
            reason: String,
        },
    }

    /// Why a value cannot be written as JSON.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, thiserror::Error, LuaError)]
    #[serde(tag = "kind", rename_all = "snake_case")]
    pub enum EncodeError {
        /// The value nests deeper than `from_str` reads back (a table that contains itself does).
        #[error("the value nests more than {max_depth} levels deep")]
        TooDeep {
            /// The most levels a document may nest (127).
            max_depth: u32,
        },
        /// The value holds something JSON has no form for: a function, thread, buffer, vector or userdata, a
        /// sparse array, a key that is not a string or number, or text that is not UTF-8.
        #[error("{reason}")]
        Unsupported {
            /// What the encoder said.
            reason: String,
        },
    }

    /// Why a reader does not give a JSON document.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, thiserror::Error, LuaError)]
    #[serde(tag = "kind", rename_all = "snake_case")]
    pub enum ReadError {
        /// The reader failed, or did not give bytes.
        #[error("{reason}")]
        Io {
            /// What the reader said.
            reason: String,
        },
        /// The text breaks JSON's grammar, has text after the document, is not UTF-8, or nests deeper than
        /// 127 levels.
        #[error("line {line}, column {column}: {reason}")]
        Syntax {
            /// The line the parser stopped on, counting from 1.
            line: u32,
            /// The column (in bytes), counting from 1.
            column: u32,
            /// What is wrong.
            reason: String,
        },
        /// The text ends before the document does (an empty text, an unclosed string, array or object).
        #[error("line {line}, column {column}: {reason}")]
        Eof {
            /// The line the text ends on, counting from 1.
            line: u32,
            /// The column (in bytes), counting from 1.
            column: u32,
            /// What was still expected.
            reason: String,
        },
    }

    /// Why a value was not written to a writer as JSON.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, thiserror::Error, LuaError)]
    #[serde(tag = "kind", rename_all = "snake_case")]
    pub enum WriteError {
        /// The writer failed.
        #[error("{reason}")]
        Io {
            /// What the writer said.
            reason: String,
        },
        /// The value nests deeper than `from_str` reads back (a table that contains itself does).
        #[error("the value nests more than {max_depth} levels deep")]
        TooDeep {
            /// The most levels a document may nest (127).
            max_depth: u32,
        },
        /// The value holds something JSON has no form for: a function, thread, buffer, vector or userdata, a
        /// sparse array, a key that is not a string or number, or text that is not UTF-8.
        #[error("{reason}")]
        Unsupported {
            /// What the encoder said.
            reason: String,
        },
    }

    impl From<DecodeError> for ReadError {
        fn from(error: DecodeError) -> Self {
            match error {
                DecodeError::Syntax {
                    line,
                    column,
                    reason,
                } => ReadError::Syntax {
                    line,
                    column,
                    reason,
                },
                DecodeError::Eof {
                    line,
                    column,
                    reason,
                } => ReadError::Eof {
                    line,
                    column,
                    reason,
                },
            }
        }
    }

    impl From<EncodeError> for WriteError {
        fn from(error: EncodeError) -> Self {
            match error {
                EncodeError::TooDeep { max_depth } => WriteError::TooDeep { max_depth },
                EncodeError::Unsupported { reason } => WriteError::Unsupported { reason },
            }
        }
    }

    /// JSON null, as `from_str` returns it and `to_string` accepts it.
    #[allow(non_upper_case_globals)]
    pub const null: mlua_ir::Null = mlua_ir::Null;

    /// Parse the document in `text` (the whole of it: text after the document is an error). Objects become tables
    /// keyed by name, arrays become sequences (marked, so an empty one is written as `[]` again), strings,
    /// numbers and booleans their Luau values, and `null` is `serde_json.null`.
    ///
    /// ```luau
    /// local body = assert(serde_json.from_str('{"name":"ada","tags":["a","b"],"port":null}')) :: any
    /// assert(body.name == "ada" and body.tags[2] == "b" and body.port == serde_json.null)
    /// local _, err = serde_json.from_str("{bad}")
    /// assert(err ~= nil and err.kind == "syntax" and err.line == 1)
    /// ```
    pub fn from_str(lua: &Lua, text: Bytes) -> mlua::Result<Result<Live<Json>, DecodeError>> {
        decode(lua, &text.0)
    }

    /// Read `reader` to its end with `read_all()` and parse what it gave as a JSON text, as `from_str` does. The
    /// reader is a `std:io` `Reader` or any value with a `read_all()` that returns the bytes, or `nil` and an error.
    ///
    /// ```luau
    /// local reader = { read_all = function(_self) return '{"name":"ada"}' end }
    /// local body = assert(serde_json.from_reader(reader)) :: any
    /// assert(body.name == "ada")
    /// ```
    pub fn from_reader(lua: &Lua, reader: Reader) -> mlua::Result<Result<Live<Json>, ReadError>> {
        match reader.read_all() {
            Err(reason) => Ok(Err(ReadError::Io { reason })),
            Ok(bytes) => decode(lua, &bytes).map(|decoded| decoded.map_err(ReadError::from)),
        }
    }

    fn decode(lua: &Lua, text: &[u8]) -> mlua::Result<Result<Live<Json>, DecodeError>> {
        let ended = Cell::new(None);
        let decoded = bridge::decode(lua, &Options::JSON, |push| {
            let mut deserializer = sj::Deserializer::from_slice(text);
            push.value(&mut deserializer)?;
            deserializer.end().map_err(|error| {
                ended.set(Some(error.to_string()));
                String::new()
            })
        })?;
        Ok(decoded.map(Live::new).map_err(|reason| match ended.take() {
            Some(trailing) => text::decode_error(&trailing),
            None => text::decode_error(&reason),
        }))
    }

    /// Write a value as compact JSON, its object keys sorted: plain data (a table without holes is an array, any
    /// other table an object, `nil` is `null`). A number that is not finite is written `null`.
    ///
    /// ```luau
    /// local json = assert(serde_json.to_string({ name = "ada", tags = { "a", "b" } }))
    /// assert(json == '{"name":"ada","tags":["a","b"]}')
    /// local _, err = serde_json.to_string({ handler = print })
    /// assert(err ~= nil and err.kind == "unsupported")
    /// ```
    pub fn to_string(lua: &Lua, value: Live<Data>) -> mlua::Result<Result<Bytes, EncodeError>> {
        Ok(encode(lua, value, text::compact)?.map(Bytes))
    }

    /// Write a value as JSON over several lines, indented by two spaces, its object keys sorted.
    ///
    /// ```luau
    /// assert(serde_json.to_string_pretty({ a = { true } }) == '{\n  "a": [\n    true\n  ]\n}')
    /// ```
    pub fn to_string_pretty(
        lua: &Lua,
        value: Live<Data>,
    ) -> mlua::Result<Result<Bytes, EncodeError>> {
        Ok(encode(lua, value, text::pretty)?.map(Bytes))
    }

    /// Write a value to `writer` as compact JSON, as `to_string` writes it, with one `write(data)` call. The
    /// writer is a `std:io` `Writer` or any value with a `write(data)` that returns `true`, or `nil` and an error.
    /// Nothing is written when the value cannot be encoded.
    ///
    /// ```luau
    /// local written = {}
    /// local writer = { write = function(_self, data) table.insert(written, data) return true end }
    /// assert(serde_json.to_writer({ ok = true }, writer))
    /// assert(table.concat(written) == '{"ok":true}')
    /// ```
    pub fn to_writer(
        lua: &Lua,
        value: Live<Data>,
        writer: Writer,
    ) -> mlua::Result<Result<(), WriteError>> {
        match encode(lua, value, text::compact)? {
            Err(error) => Ok(Err(error.into())),
            Ok(json) => Ok(writer
                .write(lua, &json)?
                .map_err(|reason| WriteError::Io { reason })),
        }
    }

    fn encode(
        lua: &Lua,
        value: Live<Data>,
        write: fn(&bridge::Slot) -> Result<Vec<u8>, String>,
    ) -> mlua::Result<Result<Vec<u8>, EncodeError>> {
        let walked = bridge::encode(lua, value.value, &text::ENCODE, write)?;
        Ok(walked.map_err(|reason| {
            if text::is_too_deep(&reason) {
                text::too_deep()
            } else {
                EncodeError::Unsupported { reason }
            }
        }))
    }
}

neoc_module::module!(serde_json, api);

#[cfg(all(test, not(feature = "module")))]
#[path = "lib_tests.rs"]
mod tests;
