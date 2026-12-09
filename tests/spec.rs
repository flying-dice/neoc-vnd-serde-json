//! The executable spec: the Gherkin features in `features/`, plus the standard ones neoc-module-spec ships (require,
//! types, performance), run against the built module as a black box by the neoc module kit (`neoc-kit spec`).
//!
//! JSON is compared here with serde_json, independently of the module; Luau values are compared in Luau.

use std::process::Command;

use cucumber::{then, when};
use neoc_module_spec::{HELPERS, Spec, luau_text, run_script};

/// Named inputs a table cell cannot spell, beyond the ones every module has (`neoc_module_spec::fixture`).
fn fixture(name: &str) -> Option<String> {
    match name {
        "a document nested 200 levels deep" => {
            Some(r#"string.rep("[", 200) .. string.rep("]", 200)"#.into())
        }
        "text that is not UTF-8" => Some(r#""[\255]""#.into()),
        "a document that breaks on its second line" => Some(r#""{\"ok\": 1,\n bad}""#.into()),
        _ => neoc_module_spec::fixture(name),
    }
}

/// Luau for a step's JSON text: the fixture it names, or the text itself.
fn text(json: &str) -> String {
    fixture(json).unwrap_or_else(|| luau_text(json))
}

/// A function of a script that says what went wrong in a decoding error: `<kind> at line L, column C: <reason>`.
const SAID: &str = r#"function(_, e) return e.kind .. " at line " .. e.line .. ", column " .. e.column .. ": " .. e.reason end"#;

// ---------------------------------------------------------------- encode and decode

#[when(regex = r"^I encode (.+)$")]
fn encode(world: &mut Spec, value: String) {
    world.call = Some(format!(
        "serde_json.to_string({})",
        fixture(&value).unwrap_or(value)
    ));
}

#[when(regex = r"^I decode (.+)$")]
fn decode(world: &mut Spec, json: String) {
    world.call = Some(format!("serde_json.from_str({})", text(&json)));
}

#[when(regex = r"^I write (.+) as pretty JSON$")]
fn pretty(world: &mut Spec, value: String) {
    world.call = Some(format!(
        "serde_json.to_string_pretty({})",
        fixture(&value).unwrap_or(value)
    ));
}

#[when(regex = r"^the JSON (.+) is decoded and encoded again$")]
fn decode_encode(world: &mut Spec, json: String) {
    world.call = Some(format!(
        "serde_json.to_string((serde_json.from_str({})))",
        luau_text(&json)
    ));
}

#[when(regex = r"^the value (.+) is encoded and decoded again$")]
fn encode_decode(world: &mut Spec, value: String) {
    world.call = Some(format!(
        "serde_json.from_str((serde_json.to_string({value})))"
    ));
}

#[when(regex = r"^the value (.+) is written as pretty JSON and read again$")]
fn pretty_decode(world: &mut Spec, value: String) {
    world.call = Some(format!(
        "serde_json.from_str((serde_json.to_string_pretty({value})))"
    ));
}

#[when(regex = r"^I ask what went wrong decoding (.+)$")]
fn decode_said(world: &mut Spec, json: String) {
    world.call = Some(format!(
        "(function() return ({SAID})(serde_json.from_str({})) end)()",
        text(&json)
    ));
}

#[when(regex = r"^I ask what went wrong encoding (.+)$")]
fn encode_said(world: &mut Spec, value: String) {
    world.call = Some(format!(
        "(function() local _, e = serde_json.to_string({}) return e.kind end)()",
        fixture(&value).unwrap_or(value)
    ));
}

#[when(regex = r"^I write data nested (\d+) levels deep and read it back$")]
fn nested_round_trip(world: &mut Spec, levels: usize) {
    world.call = Some(format!(
        "(function() local v = {{}} for _ = 2, {levels} do v = {{ v }} end \
         return serde_json.from_str((assert(serde_json.to_string(v)))) ~= nil end)()"
    ));
}

#[when(regex = r"^I pass the number (\d+) to decode$")]
fn decode_number(world: &mut Spec, number: String) {
    world.call = Some(format!("serde_json.from_str({number})"));
}

#[when(regex = r"^I ask what went wrong reading from a table whose read_all returns nil and (.+)$")]
fn reader_fails(world: &mut Spec, error: String) {
    world.call = Some(format!(
        "(function() local _, e = serde_json.from_reader({{ read_all = function() return nil, {error} end }}) \
         return e.kind .. \": \" .. e.reason end)()"
    ));
}

#[when(regex = r"^I ask what went wrong writing to a table whose write returns nil and (.+)$")]
fn writer_fails(world: &mut Spec, error: String) {
    world.call = Some(format!(
        "(function() local _, e = serde_json.to_writer({{ a = 1 }}, {{ write = function() return nil, {error} end }}) \
         return e.kind .. \": \" .. e.reason end)()"
    ));
}

#[then(regex = r"^I get the JSON (.+)$")]
fn exact_json(world: &mut Spec, json: String) {
    assert_eq!(world.value_text(), json);
}

#[then(regex = r"^I get JSON equivalent to (.+)$")]
fn equivalent_json(world: &mut Spec, json: String) {
    let got = world.value_text();
    let got_value: sj::Value =
        sj::from_str(&got).unwrap_or_else(|e| panic!("{got} is not JSON: {e}"));
    let want: sj::Value = sj::from_str(&json).expect("the expected JSON parses");
    assert_eq!(got_value, want, "got {got}");
}

// ---------------------------------------------------------------- std:io readers and writers

/// What an io scenario does, as the Luau of a function that returns its result: `@neoc/io` is a module a script has to
/// be granted, which the generic steps' runner does not do, so these scenarios run their own.
#[derive(Default)]
struct Stream(String);

/// Runs the scenario's call in neoc, with the module and `@neoc/io` granted, and returns its one result line: `raised`
/// and the error, or `value` and what `check` (Luau that sees the result as `value`) printed.
fn run_stream(world: &mut Spec, check: &str) -> (String, String) {
    let call = world.state::<Stream>().0.clone();
    let script = format!(
        "local serde_json = require(\"serde_json\")\nlocal io = require(\"@neoc/io\")\n{HELPERS}\n\
         local ok, value = pcall({call})\n\
         if not ok then print(\"raised\\t\" .. (string.gsub(tostring(value), \"%s+\", \" \"))) return end\n\
         {check}\n"
    );
    let output = Command::new(neoc_module_spec::neoc())
        .args(["run", "--no-prompt", "--allow", "serde_json,@neoc/io"])
        .arg(script_file(&script))
        .env("LUA_CPATH", cpath())
        .output()
        .unwrap_or_else(|e| panic!("cannot run neoc: {e}"));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "neoc failed: {}\n{stdout}",
        String::from_utf8_lossy(&output.stderr)
    );
    let line = stdout.lines().last().unwrap_or_default();
    let (kind, detail) = line.split_once('\t').unwrap_or((line, ""));
    (kind.to_owned(), detail.to_owned())
}

/// A file of its own in the scratch folder for a script.
fn script_file(script: &str) -> std::path::PathBuf {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let file = neoc_module_spec::scratch("stream-scripts").join(format!(
        "scenario{}.luau",
        COUNT.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::write(&file, script).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    file
}

/// The `LUA_CPATH` that finds the library under test.
fn cpath() -> String {
    let library = neoc_module_spec::library();
    let ext = library.extension().unwrap_or_default().to_string_lossy();
    format!("{}/neoc-?.{ext}", library.parent().unwrap().display())
}

#[when(regex = r"^I read (.+) from a std:io reader$")]
fn read_reader(world: &mut Spec, json: String) {
    world.state::<Stream>().0 = format!(
        "function() return serde_json.from_reader(io.from_string({})) end",
        text(&json)
    );
}

#[when(regex = r"^I read the rest of a std:io reader that held a line, then (.+)$")]
fn read_rest(world: &mut Spec, json: String) {
    world.state::<Stream>().0 = format!(
        "function() local reader = io.from_string(\"skipped\\n\" .. {}) reader:read_line() \
         return serde_json.from_reader(reader) end",
        text(&json)
    );
}

#[when(regex = r"^I ask what went wrong reading (.+) from a std:io reader$")]
fn read_reader_said(world: &mut Spec, json: String) {
    world.state::<Stream>().0 = format!(
        "function() return ({SAID})(serde_json.from_reader(io.from_string({}))) end",
        text(&json)
    );
}

#[when(regex = r"^I read from a std:io writer$")]
fn read_from_writer(world: &mut Spec) {
    world.state::<Stream>().0 = "function() return serde_json.from_reader(io.buffer()) end".into();
}

#[when(regex = r"^I write (.+) to a std:io writer$")]
fn write_writer(world: &mut Spec, value: String) {
    world.state::<Stream>().0 = format!(
        "function() local sink = io.buffer() assert(serde_json.to_writer({}, sink)) return sink:contents() end",
        fixture(&value).unwrap_or(value)
    );
}

#[when(regex = r"^I write (.+) to a std:io writer, and ask what it kept$")]
fn write_writer_said(world: &mut Spec, value: String) {
    world.state::<Stream>().0 = format!(
        "function() local sink = io.buffer() local _, e = serde_json.to_writer({}, sink) \
         return e.kind .. \", \" .. (if sink:contents() == \"\" then \"nothing written\" else \"something written\") end",
        fixture(&value).unwrap_or(value)
    );
}

#[when(regex = r"^I write (.+) to a std:io reader$")]
fn write_to_reader(world: &mut Spec, value: String) {
    world.state::<Stream>().0 = format!(
        "function() return serde_json.to_writer({}, io.from_string(\"\")) end",
        fixture(&value).unwrap_or(value)
    );
}

#[then(regex = r"^the result is (.+)$")]
fn stream_result(world: &mut Spec, expected: String) {
    let (kind, detail) = run_stream(
        world,
        &format!("print(equal(value, {expected}) and \"equal\" or \"differs\\t\" .. show(value))"),
    );
    assert_eq!(kind, "equal", "{detail}");
}

#[then(regex = r#"^the call raises, saying "(.+)"$"#)]
fn stream_raises(world: &mut Spec, said: String) {
    let (kind, detail) = run_stream(world, r#"print("value\t" .. show(value))"#);
    assert_eq!(kind, "raised", "{detail}");
    assert!(detail.contains(&said), "{detail} does not say {said}");
}

// ---------------------------------------------------------------- documents of every size

/// A sized document: the bytes asked for, the text, and the text after decoding and encoding it again.
#[derive(Default)]
struct Sized(usize, String, String);

/// bench/workloads.lua: the documents the benches time, built here at any size.
const WORKLOADS: &str = include_str!("../bench/workloads.lua");

#[when(
    regex = r"^a document of at least (\d+) (KB|MB) holding every kind of JSON value is decoded and encoded again$"
)]
fn sized_document(world: &mut Spec, amount: usize, unit: String) {
    let bytes = amount * if unit == "MB" { 1 << 20 } else { 1 << 10 };
    let script = format!(
        "local workloads = (function()\n{WORKLOADS}\nend)()\n\
         local serde_json = require(\"serde_json\")\n\
         local document = workloads.document({bytes})\n\
         local value, decode_err = serde_json.from_str(document)\n\
         assert(value ~= nil, decode_err and decode_err.message)\n\
         local again, encode_err = serde_json.to_string(value)\n\
         assert(again ~= nil, encode_err and encode_err.message)\n\
         print(\"original\\t\" .. document)\n\
         print(\"encoded\\t\" .. again)\n"
    );
    let output = run_script(&script);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).expect("UTF-8 output");
    let line = |prefix: &str| {
        stdout
            .lines()
            .find_map(|l| l.strip_prefix(prefix))
            .unwrap_or_else(|| panic!("no {prefix} line"))
            .to_owned()
    };
    *world.state() = Sized(bytes, line("original\t"), line("encoded\t"));
}

/// JSON equality with numbers compared by value: 1.5e3 written back as 1500 is the same number.
fn same(a: &sj::Value, b: &sj::Value) -> bool {
    use sj::Value::{Array, Number, Object};
    match (a, b) {
        (Number(x), Number(y)) => x.as_f64() == y.as_f64(),
        (Array(x), Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(x, y)| same(x, y)),
        (Object(x), Object(y)) => {
            x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same(v, w)))
        }
        _ => a == b,
    }
}

#[then(regex = r"^the JSON is equivalent to the original$")]
fn equivalent_to_original(world: &mut Spec) {
    let Sized(bytes, original, encoded) = world.state::<Sized>();
    assert!(
        original.len() >= *bytes,
        "the document is {} bytes, under {bytes}",
        original.len()
    );
    let original: sj::Value = sj::from_str(original).expect("the original is JSON");
    let encoded: sj::Value = sj::from_str(encoded).expect("the encoded text is JSON");
    assert!(
        same(&original, &encoded),
        "the document changed on its way through decode and encode"
    );
}

fn main() {
    neoc_module_spec::run(env!("CARGO_MANIFEST_DIR"));
}
