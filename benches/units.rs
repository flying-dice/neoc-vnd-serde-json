//! Unit benches: instructions per call of the module's own functions, counted by callgrind (gungraun), with Luau
//! embedded. Deterministic, so a change of 1% shows. The neoc module kit runs them (`kit units`, and
//! `-- --save-baseline=NAME` / `-- --baseline=NAME` to compare).
//!
//! The documents are bench/workloads.lua's, the ones the kit's bench times against cjson. Each bench builds its Lua
//! state and input in a setup that is not counted, and returns the state, so that dropping it is not counted either.

use std::hint::black_box;

use gungraun::prelude::*;
use neoc_module::mlua::prelude::*;

/// A document of bench/workloads.lua, by its size's name.
fn document(size: &str) -> String {
    let lua = Lua::new();
    let workloads: LuaTable = lua
        .load(include_str!("../bench/workloads.lua"))
        .eval()
        .expect("workloads.lua runs");
    let bytes: f64 = workloads
        .get::<LuaTable>("sizes")
        .unwrap()
        .get(size)
        .unwrap();
    workloads
        .get::<LuaFunction>("document")
        .unwrap()
        .call(bytes)
        .unwrap()
}

/// A Lua state as neoc sets one up, and the module's table in it.
fn module() -> (Lua, LuaTable) {
    let lua = neoc_module::testing::lua();
    let exports = module_of(&lua);
    (lua, exports)
}

fn module_of(lua: &Lua) -> LuaTable {
    serde_json::serde_json(lua).unwrap()
}

fn decoding(text: String) -> (Lua, LuaFunction, LuaString) {
    let (lua, exports) = module();
    let text = lua.create_string(text).unwrap();
    (lua, exports.get("from_str").unwrap(), text)
}

fn encoding(text: String) -> (Lua, LuaFunction, LuaValue) {
    let (lua, exports) = module();
    let document = exports
        .get::<LuaFunction>("from_str")
        .unwrap()
        .call(text)
        .unwrap();
    (lua, exports.get("to_string").unwrap(), document)
}

// decode: JSON text to Lua values, through the module's C function.
#[library_benchmark]
#[bench::small(args = (document("small")), setup = decoding)]
#[bench::large(args = (document("large")), setup = decoding)]
fn decode((lua, decode, text): (Lua, LuaFunction, LuaString)) -> (Lua, LuaValue) {
    let value: LuaValue = black_box(&decode).call(black_box(text)).unwrap();
    (lua, value)
}

// encode: Lua values to JSON text, through the module's C function.
#[library_benchmark]
#[bench::small(args = (document("small")), setup = encoding)]
#[bench::large(args = (document("large")), setup = encoding)]
fn encode((lua, encode, document): (Lua, LuaFunction, LuaValue)) -> (Lua, LuaValue) {
    let json: LuaValue = black_box(&encode).call(black_box(document)).unwrap();
    (lua, json)
}

// encode_pretty: the same, written over several lines.
fn encoding_pretty(text: String) -> (Lua, LuaFunction, LuaValue) {
    let (lua, _, document) = encoding(text);
    let exports = module_of(&lua);
    (lua, exports.get("to_string_pretty").unwrap(), document)
}

#[library_benchmark]
#[bench::small(args = (document("small")), setup = encoding_pretty)]
#[bench::large(args = (document("large")), setup = encoding_pretty)]
fn encode_pretty((lua, encode, document): (Lua, LuaFunction, LuaValue)) -> (Lua, LuaValue) {
    let json: LuaValue = black_box(&encode).call(black_box(document)).unwrap();
    (lua, json)
}

// serde_json alone, parsing without building anything: the floor decode can approach.
#[library_benchmark]
#[bench::small(document("small").into_bytes())]
#[bench::large(document("large").into_bytes())]
fn parse_only(bytes: Vec<u8>) -> Vec<u8> {
    let _: serde::de::IgnoredAny = sj::from_slice(black_box(&bytes)).unwrap();
    bytes
}

// serde_json alone, writing a tree it already holds: the floor encode can approach.
#[library_benchmark]
#[bench::small(sj::from_str(&document("small")).unwrap())]
#[bench::large(sj::from_str(&document("large")).unwrap())]
fn write_only(tree: sj::Value) -> (sj::Value, String) {
    let text = sj::to_string(black_box(&tree)).unwrap();
    (tree, text)
}

library_benchmark_group!(
    name = units,
    benchmarks = [decode, encode, encode_pretty, parse_only, write_only]
);
main!(library_benchmark_groups = units);
