//! Unit tests of the API in lib.rs, run with Luau embedded (`cargo test --lib --no-default-features`); kept out of
//! lib.rs so that coverage measures the module, not its tests. `neoc_module::module!` adds the declarations and
//! doc-example tests. Most of them are the linked module's tests (`_legacy/src/lib.rs`), carried over to plain data.

use neoc_module::mlua::prelude::*;

/// What a script's code gives back, with the module as the global `serde_json`.
fn eval<T: FromLuaMulti>(code: &str) -> T {
    let lua = neoc_module::testing::lua();
    lua.globals()
        .set("serde_json", crate::serde_json(&lua).unwrap())
        .unwrap();
    lua.load(code).eval().unwrap()
}

/// A script that must raise: the message it raised with.
fn raised(code: &str) -> String {
    let lua = neoc_module::testing::lua();
    lua.globals()
        .set("serde_json", crate::serde_json(&lua).unwrap())
        .unwrap();
    lua.load(code).eval::<LuaValue>().unwrap_err().to_string()
}

#[test]
fn an_object_and_an_array_are_plain_tables() {
    let ok: bool = eval(
        r#"
        local object, err = serde_json.from_str('{"name":"alice","age":30,"tags":["a","b"],"none":null}')
        assert(err == nil)
        assert(object.name == "alice" and object.age == 30 and object.tags[2] == "b")
        assert(object.none == serde_json.null)
        local array = assert(serde_json.from_str("[1,2,3]"))
        return #array == 3 and array[1] == 1 and array[3] == 3
        "#,
    );
    assert!(ok);
}

#[test]
fn a_scalar_is_a_lua_value_and_null_is_the_sentinel() {
    let ok: bool = eval(
        r#"
        assert(serde_json.from_str('"hello"') == "hello")
        assert(serde_json.from_str("42") == 42 and serde_json.from_str("-1.5e3") == -1500)
        assert(serde_json.from_str("true") == true and serde_json.from_str("false") == false)
        local value, err = serde_json.from_str(" null ")
        return value == serde_json.null and err == nil
        "#,
    );
    assert!(ok);
}

#[test]
fn text_is_read_from_a_buffer_too() {
    let ok: bool =
        eval(r#"return assert(serde_json.from_str(buffer.fromstring('{"a":1}'))).a == 1"#);
    assert!(ok);
}

#[test]
fn invalid_json_is_a_typed_error() {
    let (kind, line, column, reason, text): (String, u32, u32, String, String) = eval(
        r#"
        local value, err = serde_json.from_str('{"ok": 1,\n bad}')
        assert(value == nil and err.op == "serde_json.from_str")
        return err.kind, err.line, err.column, err.reason, tostring(err)
        "#,
    );
    assert_eq!((kind.as_str(), line, column), ("syntax", 2, 2));
    assert_eq!(reason, "key must be a string");
    assert_eq!(
        text,
        "serde_json.from_str: syntax: line 2, column 2: key must be a string"
    );
}

#[test]
fn text_after_the_document_is_a_syntax_error() {
    let (kind, line, column, reason): (String, u32, u32, String) = eval(
        r#"
        local value, err = serde_json.from_str('{"a":1} trailing')
        assert(value == nil)
        return err.kind, err.line, err.column, err.reason
        "#,
    );
    assert_eq!((kind.as_str(), line, column), ("syntax", 1, 9));
    assert_eq!(reason, "trailing characters");
}

#[test]
fn a_text_that_ends_early_is_eof() {
    let kinds: Vec<String> = eval(
        r#"
        local out = {}
        for _, text in { "", "  ", '{"a":', "[1, 2", '"open' } do
            local value, err = serde_json.from_str(text)
            assert(value == nil and err.line >= 1)
            table.insert(out, err.kind)
        end
        return out
        "#,
    );
    assert_eq!(kinds, ["eof"; 5]);
}

#[test]
fn text_that_is_not_utf8_or_nests_too_deep_is_a_syntax_error() {
    let (bad_utf8, deep): (String, String) = eval(
        r#"
        local _, bad = serde_json.from_str('"\255"')
        local _, deep = serde_json.from_str(("["):rep(100000) .. ("]"):rep(100000))
        assert(bad.kind == "syntax" and deep.kind == "syntax")
        return bad.reason, deep.reason
        "#,
    );
    assert!(bad_utf8.contains("invalid unicode"), "got: {bad_utf8}");
    assert!(
        deep.contains("nests deeper") || deep.contains("recursion limit"),
        "got: {deep}"
    );
}

#[test]
fn the_most_a_document_may_nest_is_what_reads_back() {
    let (kinds, max_depth): (Vec<String>, u32) = eval(
        r#"
        local function nested(depth)
            local v = {}
            for _ = 2, depth do v = { v } end
            return v
        end
        local text = assert(serde_json.to_string(nested(127)))
        assert(serde_json.from_str(text) ~= nil)
        assert(serde_json.from_str(("["):rep(127) .. ("]"):rep(127)) ~= nil)
        local _, too_deep_text = serde_json.from_str(("["):rep(128) .. ("]"):rep(128))
        assert(too_deep_text.kind == "syntax")
        local out, max_depth = {}, nil
        for _, encode in { serde_json.to_string, serde_json.to_string_pretty } do
            local refused, err = encode(nested(128))
            assert(refused == nil)
            table.insert(out, err.kind)
            max_depth = err.max_depth
        end
        return out, max_depth
        "#,
    );
    assert_eq!(kinds, ["too_deep", "too_deep"]);
    assert_eq!(max_depth, 127);
}

#[test]
fn encodes_every_kind_of_value() {
    let seen: Vec<String> = eval(
        r#"
        return {
            serde_json.to_string(42),
            serde_json.to_string(1.5),
            serde_json.to_string("hello"),
            serde_json.to_string(true),
            serde_json.to_string(nil),
            serde_json.to_string(serde_json.null),
            serde_json.to_string({ 1, "two", false }),
            serde_json.to_string({ b = 1, a = { nested = { "x" } } }),
            serde_json.to_string({}),
            serde_json.to_string({ n = 0 / 0, big = math.huge }),
            serde_json.to_string('quote " and \n newline'),
            serde_json.to_string({ [1] = "a", [2] = "b", note = "c" }),
        }
        "#,
    );
    assert_eq!(
        seen,
        [
            "42",
            "1.5",
            "\"hello\"",
            "true",
            "null",
            "null",
            "[1,\"two\",false]",
            "{\"a\":{\"nested\":[\"x\"]},\"b\":1}",
            "{}",
            "{\"big\":null,\"n\":null}",
            "\"quote \\\" and \\n newline\"",
            "{\"1\":\"a\",\"2\":\"b\",\"note\":\"c\"}",
        ]
    );
}

#[test]
fn object_keys_are_written_sorted_however_many() {
    let json: String = eval(
        r#"
        local t = {}
        for i = 1, 200 do t["key" .. string.format("%03d", (i * 37) % 200)] = i end
        return assert(serde_json.to_string(t))
        "#,
    );
    let keys: Vec<&str> = json.split("\"key").skip(1).map(|k| &k[..3]).collect();
    let mut sorted = keys.clone();
    sorted.sort_unstable();
    assert_eq!((keys.len(), keys), (200, sorted));
}

#[test]
fn pretty_output_is_indented_and_reads_back() {
    let (pretty, ok): (String, bool) = eval(
        r#"
        local pretty = assert(serde_json.to_string_pretty({ a = 1, list = { true } }))
        local back = assert(serde_json.from_str(pretty))
        return pretty, back.a == 1 and back.list[1] == true
        "#,
    );
    assert_eq!(pretty, "{\n  \"a\": 1,\n  \"list\": [\n    true\n  ]\n}");
    assert!(ok);
}

#[test]
fn a_decoded_document_is_written_as_what_it_holds() {
    let (text, pretty): (String, String) = eval(
        r#"
        local doc = assert(serde_json.from_str('{"users":[{"name":"ada"}],"none":null,"empty":[],"map":{}}'))
        table.insert(doc.users, { name = "grace" })
        return serde_json.to_string(doc), serde_json.to_string_pretty(doc.users[2])
        "#,
    );
    assert_eq!(
        text,
        r#"{"empty":[],"map":{},"none":null,"users":[{"name":"ada"},{"name":"grace"}]}"#
    );
    assert_eq!(pretty, "{\n  \"name\": \"grace\"\n}");
}

#[test]
fn round_trips_a_nested_structure() {
    let ok: bool = eval(
        r#"
        local original = { name = "bob", scores = { 1, 2, 3 }, active = true, deep = { a = { b = "c" } } }
        local decoded = assert(serde_json.from_str((assert(serde_json.to_string(original)))))
        return decoded.name == "bob" and decoded.active == true
            and #decoded.scores == 3 and decoded.deep.a.b == "c"
        "#,
    );
    assert!(ok);
}

/// A table that contains itself, or one nested a hundred thousand deep, is refused: no stack overflow.
#[test]
fn cyclic_and_very_deep_tables_are_refused_not_a_stack_overflow() {
    let (kinds, depth): (Vec<String>, u32) = eval(
        r#"
        local cyclic = {}
        cyclic.self = cyclic
        local deep = {}
        for _ = 1, 100000 do deep = { deep } end
        local out, depth = {}, nil
        for _, value in { cyclic, deep } do
            local json, err = serde_json.to_string(value)
            assert(json == nil)
            table.insert(out, err.kind)
            depth = err.max_depth
        end
        return out, depth
        "#,
    );
    assert_eq!(
        (kinds, depth),
        (vec!["too_deep".to_owned(), "too_deep".to_owned()], 127)
    );
}

/// A buffer is refused, never turned into an array of numbers; a function, thread or userdata is as well.
#[test]
fn what_is_not_plain_data_is_unsupported() {
    let refused: Vec<String> = eval(
        r#"
        local deep = { buffer.create(2) }
        for _ = 2, 100 do
            deep = { inner = deep }
        end
        local out = {}
        for _, value in {
            buffer.create(2), { data = { buffer.fromstring("ab") } }, deep, print, { f = print },
            coroutine.create(function() end), vector.create(1, 2, 3), { [true] = "yes" }, { [1] = "a", [3] = "c" },
            "\255", { ["\255"] = 1 },
        } do
            for _, encode in { serde_json.to_string, serde_json.to_string_pretty } do
                local json, err = encode(value)
                assert(json == nil and err.kind == "unsupported" and err.op:find("^serde_json%.to_string"))
                table.insert(out, err.reason)
            end
        end
        assert(serde_json.to_string({ data = buffer.tostring(buffer.fromstring("ab")) }) == '{"data":"ab"}')
        return out
        "#,
    );
    assert_eq!(refused.len(), 22);
    assert!(
        refused.iter().all(|reason| !reason.is_empty()),
        "{refused:#?}"
    );
    assert!(refused[0].contains("buffer"), "{refused:#?}");
}

#[test]
fn a_wrong_argument_raises() {
    for code in [
        "return serde_json.from_str(42)",
        "return serde_json.from_str(nil)",
        "return serde_json.from_reader(42)",
        "return serde_json.from_reader({})",
        "return serde_json.from_reader({ read_all = 1 })",
        "return serde_json.to_writer({ x = 1 }, 'writer')",
        "return serde_json.to_writer({ x = 1 }, { write = true })",
    ] {
        let message = raised(code);
        assert!(message.contains("argument #"), "{code}: {message}");
    }
    assert!(
        raised("return serde_json.from_str(42)")
            .contains("serde_json.from_str: argument #1 'text'")
    );
    assert!(raised("return serde_json.from_reader({})").contains("expected a Reader"));
    assert!(raised("return serde_json.to_writer(1, 'writer')").contains("expected a Writer"));
}

#[test]
fn from_reader_reads_a_reader_to_its_end() {
    let ok: bool = eval(
        r#"
        local function reader(text)
            local rest = text
            return {
                read_all = function(_self)
                    local all = rest
                    rest = ""
                    return all
                end,
            }
        end
        local source = reader('{"name":"alice","tags":["a","b"]}')
        local object, err = serde_json.from_reader(source)
        assert(err == nil and source:read_all() == "")
        assert(object.name == "alice" and object.tags[2] == "b")
        assert(serde_json.from_reader(reader("42")) == 42)
        assert(#assert(serde_json.from_reader(reader("[1,2,3]"))) == 3)
        assert(serde_json.from_reader({ read_all = function() return buffer.fromstring("true") end }) == true)
        return serde_json.from_reader(reader("null")) == serde_json.null
        "#,
    );
    assert!(ok);
}

#[test]
fn what_a_reader_gives_can_fail_three_ways() {
    let seen: Vec<String> = eval(
        r#"
        local function reader(text) return { read_all = function() return text end } end
        local value, syntax = serde_json.from_reader(reader('{"ok": 1,\n bad}'))
        assert(value == nil and syntax.kind == "syntax" and syntax.line == 2 and syntax.column == 2)
        local _, eof = serde_json.from_reader(reader(""))
        assert(eof.kind == "eof" and eof.line == 1)
        local _, trailing = serde_json.from_reader(reader("1 2"))
        assert(trailing.kind == "syntax")
        local _, failed = serde_json.from_reader({ read_all = function() return nil, { message = "the pipe is closed" } end })
        assert(failed.kind == "io" and failed.reason == "the pipe is closed")
        local _, text_error = serde_json.from_reader({ read_all = function() return nil, "no such file" end })
        assert(text_error.reason == "no such file")
        local _, nameless = serde_json.from_reader({ read_all = function() return nil, {} end })
        assert(nameless.reason == "failed")
        local _, raised = serde_json.from_reader({ read_all = function() error("reader exploded") end })
        assert(raised.kind == "io" and raised.reason:find("reader exploded", 1, true))
        local _, neither = serde_json.from_reader({ read_all = function() return 42 end })
        assert(neither.kind == "io" and neither.reason == "read_all gave neither bytes nor an error")
        local _, bare = serde_json.from_reader({ read_all = function() return nil, 7 end })
        assert(bare.reason == "failed")
        return { tostring(syntax), eof.op, tostring(failed) }
        "#,
    );
    assert_eq!(
        seen,
        [
            "serde_json.from_reader: syntax: line 2, column 2: key must be a string",
            "serde_json.from_reader",
            "serde_json.from_reader: io: the pipe is closed",
        ]
    );
}

#[test]
fn to_writer_writes_what_to_string_gives() {
    let (ok, written): (bool, String) = eval(
        r#"
        local written = {}
        local writer = { write = function(_self, data) table.insert(written, data) return true end }
        local ok, err = serde_json.to_writer({ result = "ok", list = { 1, 2 } }, writer)
        assert(ok == true and err == nil)
        assert(writer:write("\n"))
        return serde_json.to_writer(assert(serde_json.from_str("[true,null]")), writer), table.concat(written)
        "#,
    );
    assert!(ok);
    assert_eq!(written, "{\"list\":[1,2],\"result\":\"ok\"}\n[true,null]");
}

#[test]
fn to_writer_fails_typed_and_writes_nothing_it_cannot_encode() {
    let (seen, writes): (Vec<String>, u32) = eval(
        r#"
        local writes = 0
        local writer = { write = function() writes += 1 return true end }
        local deep = {}
        for _ = 2, 128 do
            deep = { deep }
        end
        local ok, too_deep = serde_json.to_writer(deep, writer)
        assert(ok == nil and too_deep.kind == "too_deep" and too_deep.max_depth == 127)
        local _, unsupported = serde_json.to_writer({ data = buffer.create(2) }, writer)
        assert(unsupported.kind == "unsupported")
        local _, failed = serde_json.to_writer({ a = 1 }, { write = function() return nil, { message = "read-only" } end })
        assert(failed.kind == "io" and failed.reason == "read-only")
        local _, raised = serde_json.to_writer({ a = 1 }, { write = function() error("disk full") end })
        assert(raised.kind == "io" and raised.reason:find("disk full", 1, true))
        local _, silent = serde_json.to_writer({ a = 1 }, { write = function() end })
        assert(silent.kind == "io" and silent.reason == "write gave neither true nor an error")
        local _, refused = serde_json.to_writer({ a = 1 }, { write = function() return false, "no space" end })
        assert(refused.kind == "io" and refused.reason == "no space")
        return { too_deep.op, tostring(failed), unsupported.op }, writes
        "#,
    );
    assert_eq!(writes, 0, "nothing reaches the writer");
    assert_eq!(
        seen,
        [
            "serde_json.to_writer",
            "serde_json.to_writer: io: read-only",
            "serde_json.to_writer"
        ]
    );
}

/// A userdata with the methods stands in for a `std:io` `Reader` and `Writer` as neoc hands them to a script.
#[test]
fn a_userdata_with_the_methods_is_a_reader_and_a_writer() {
    struct Source(&'static str);
    impl LuaUserData for Source {
        fn add_methods<M: LuaUserDataMethods<Self>>(methods: &mut M) {
            methods.add_method("read_all", |_, this, ()| Ok(this.0));
        }
    }
    struct Sink;
    impl LuaUserData for Sink {
        fn add_methods<M: LuaUserDataMethods<Self>>(methods: &mut M) {
            methods.add_method("write", |lua, _, data: String| {
                lua.globals().set("written", data)?;
                Ok(true)
            });
        }
    }
    let lua = neoc_module::testing::lua();
    lua.globals()
        .set("serde_json", crate::serde_json(&lua).unwrap())
        .unwrap();
    lua.globals()
        .set(
            "source",
            lua.create_userdata(Source(r#"{"x":[1]}"#)).unwrap(),
        )
        .unwrap();
    lua.globals()
        .set("sink", lua.create_userdata(Sink).unwrap())
        .unwrap();
    let (read, written): (bool, String) = lua
        .load(
            r#"
            local doc = assert(serde_json.from_reader(source))
            assert(serde_json.to_writer({ y = true }, sink))
            return doc.x[1] == 1, written
            "#,
        )
        .eval()
        .unwrap();
    assert!(read);
    assert_eq!(written, r#"{"y":true}"#);
    let message = lua
        .load("return serde_json.from_reader(sink)")
        .eval::<LuaValue>()
        .unwrap_err()
        .to_string();
    assert!(message.contains("expected a Reader"), "{message}");
}

/// What `serde_json` says about a text, in the API's terms.
#[test]
fn a_message_is_split_into_where_and_why() {
    use crate::api::DecodeError::{Eof, Syntax};
    assert_eq!(
        crate::text::decode_error("expected value at line 3 column 7"),
        Syntax {
            line: 3,
            column: 7,
            reason: "expected value".into()
        }
    );
    assert_eq!(
        crate::text::decode_error("EOF while parsing a value at line 1 column 0"),
        Eof {
            line: 1,
            column: 0,
            reason: "EOF while parsing a value".into()
        }
    );
    assert_eq!(
        crate::text::decode_error("no place at all"),
        Syntax {
            line: 1,
            column: 1,
            reason: "no place at all".into()
        }
    );
    assert!(crate::text::is_too_deep(
        "value nests deeper than 127 levels (or contains itself)"
    ));
    assert!(!crate::text::is_too_deep("cannot encode a buffer"));
}

/// What the sorted writer says is `serde_json`'s own writing, with its objects in key order.
mod sorted {
    use std::collections::{BTreeMap, HashMap};

    use serde::{Serialize, Serializer};

    const REFUSED: &str = "only sequences, maps and scalars can be written";

    fn written<T: Serialize + ?Sized>(value: &T) -> Result<String, String> {
        let mut out = Vec::new();
        crate::sorted::write(value, &mut out).map_err(|error| error.to_string())?;
        Ok(String::from_utf8(out).unwrap())
    }

    #[derive(Serialize)]
    struct Unit;
    #[derive(Serialize)]
    struct Newtype(u8);
    #[derive(Serialize)]
    struct Pair(u8, u8);
    #[derive(Serialize)]
    struct Fields {
        a: u8,
    }
    #[derive(Serialize)]
    enum Kinds {
        Unit,
        Newtype(u8),
        Tuple(u8, u8),
        Struct { a: u8 },
    }

    /// `serialize_bytes`, which no derive reaches.
    struct Bytes;
    impl Serialize for Bytes {
        fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            serializer.serialize_bytes(&[1, 2])
        }
    }

    /// A map of one entry with the key `K`.
    struct Entry<K>(K);
    impl<K: Serialize> Serialize for Entry<K> {
        fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            serializer.collect_map([(&self.0, 1u8)])
        }
    }

    /// A map of the given entries in the given order, repeats and all.
    struct Pairs<'a>(&'a [(&'a str, u8)]);
    impl Serialize for Pairs<'_> {
        fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            serializer.collect_map(self.0.iter().map(|(key, value)| (key, value)))
        }
    }

    #[test]
    fn scalars_are_written_as_serde_json_writes_them() {
        assert_eq!(written(&true).unwrap(), "true");
        for (got, want) in [
            (written(&-8i8), "-8"),
            (written(&-16i16), "-16"),
            (written(&-32i32), "-32"),
            (written(&-64i64), "-64"),
            (written(&8u8), "8"),
            (written(&16u16), "16"),
            (written(&32u32), "32"),
            (written(&64u64), "64"),
            (written(&1.5f32), "1.5"),
            (written(&2.5f64), "2.5"),
            (written(&f64::NAN), "null"),
            (written(&'x'), r#""x""#),
            (written("say \"hi\"\n\u{1}"), r#""say \"hi\"\n\u0001""#),
            (written(&Bytes), "[1,2]"),
            (written(&None::<u8>), "null"),
            (written(&Some(3u8)), "3"),
            (written(&()), "null"),
            (written(&Unit), "null"),
            (written(&Newtype(4)), "4"),
            (written(&Kinds::Unit), r#""Unit""#),
        ] {
            assert_eq!(got.unwrap(), want);
        }
    }

    #[test]
    fn a_sequence_is_written_in_order_and_an_empty_one_is_brackets() {
        assert_eq!(written(&vec![3, 1, 2]).unwrap(), "[3,1,2]");
        assert_eq!(written(&Vec::<u8>::new()).unwrap(), "[]");
    }

    #[test]
    fn a_map_is_written_with_its_keys_in_byte_order_at_every_level() {
        type Leaf<'a> = Vec<HashMap<&'a str, u8>>;
        let mut map: HashMap<String, BTreeMap<&str, Leaf<'_>>> = HashMap::new();
        for key in ["b", "a", "é", "B", "a\"", "a#", "a\\", "\u{1}"] {
            map.entry(key.to_owned())
                .or_default()
                .insert("z", vec![HashMap::from([("y", 1), ("x", 2)])]);
        }
        let inner = r#"{"z":[{"x":2,"y":1}]}"#;
        let want = [
            r#""\u0001""#,
            r#""B""#,
            r#""a""#,
            r#""a\"""#,
            r#""a#""#,
            r#""a\\""#,
            r#""b""#,
            r#""é""#,
        ]
        .map(|key| format!("{key}:{inner}"));
        assert_eq!(written(&map).unwrap(), format!("{{{}}}", want.join(",")));
        assert_eq!(written(&HashMap::<String, u8>::new()).unwrap(), "{}");
    }

    #[test]
    fn a_key_written_twice_is_one_entry_the_last() {
        let pairs = [("b", 1), ("a", 2), ("b", 3), ("c", 4), ("b", 5)];
        assert_eq!(written(&Pairs(&pairs)).unwrap(), r#"{"a":2,"b":5,"c":4}"#);
    }

    #[test]
    fn what_a_table_is_not_is_refused() {
        assert_eq!(written(&(1, 2)).unwrap_err(), REFUSED);
        assert_eq!(written(&Pair(1, 2)).unwrap_err(), REFUSED);
        assert_eq!(written(&Fields { a: 1 }).unwrap_err(), REFUSED);
        assert_eq!(written(&Kinds::Newtype(1)).unwrap_err(), REFUSED);
        assert_eq!(written(&Kinds::Tuple(1, 2)).unwrap_err(), REFUSED);
        assert_eq!(written(&Kinds::Struct { a: 1 }).unwrap_err(), REFUSED);
        assert_eq!(written(&vec![Fields { a: 1 }]).unwrap_err(), REFUSED);
    }

    #[test]
    fn a_key_that_is_not_text_is_refused() {
        macro_rules! refused {
            ($($key:expr),* $(,)?) => {
                $(assert_eq!(written(&Entry($key)).unwrap_err(), REFUSED, "{}", stringify!($key));)*
            };
        }
        refused!(
            true,
            -1i8,
            -1i16,
            -1i32,
            -1i64,
            1u8,
            1u16,
            1u32,
            1u64,
            1.5f32,
            1.5f64,
            'c',
            Bytes,
            (),
            None::<u8>,
            Some(1u8),
            Unit,
            Newtype(1),
            Kinds::Unit,
            Kinds::Newtype(1),
            Kinds::Tuple(1, 2),
            Kinds::Struct { a: 1 },
            vec![1u8],
            (1, 2),
            Pair(1, 2),
            Fields { a: 1 },
            HashMap::from([("a", 1u8)]),
        );
        assert_eq!(written(&Entry("text")).unwrap(), r#"{"text":1}"#);
    }
}
