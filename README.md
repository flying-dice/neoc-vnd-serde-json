# serde_json for neoc

[![Live CI status](https://github.com/flying-dice/neoc-vnd-serde-json/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/flying-dice/neoc-vnd-serde-json/actions/workflows/ci.yml)

<a href="https://github.com/flying-dice/neoc-vnd-serde-json/actions/workflows/ci.yml">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/flying-dice/neoc-vnd-serde-json/metrics/dashboard.dark.svg">
    <img alt="Module health dashboard: feature coverage, unit coverage and benchmark timings from CI" src="https://raw.githubusercontent.com/flying-dice/neoc-vnd-serde-json/metrics/dashboard.light.svg" width="420">
  </picture>
</a>

The dashboard image is read from this repository's dedicated `metrics` branch. Today that branch is written by the
pinned standalone `neoc-ci-metrics` source, which publishes recorded snapshots from the artifacts of completed hosted CI
runs. The automatic publisher still awaits the corresponding NeoC release, so the image reflects the latest published
snapshot rather than updating on every run; this README carries no metrics of its own. The CI badge above is live. Feature coverage
measures Rust source lines executed through the Gherkin `.feature` files against the instrumented module, unit
coverage measures the same lines through the Rust unit tests, and the benchmark times this module against the
references in [`bench/kit.toml`](bench/kit.toml).

JSON text in and out for [neoc](https://github.com/flying-dice/neoc), as a native module over the
[`serde_json`](https://github.com/serde-rs/json) crate. It is the `vnd:serde_json` module of earlier neoc releases, with
the same five functions and the same typed errors. It ships as a shared library (`neoc-serde_json.so`, `.dylib` on
macOS) that neoc loads with `require("@serde_json")` once the script is granted `serde_json`; nothing is linked into neoc.
Its old linked-crate source is recoverable from this repository's history (see
[Recovered from history](#recovered-from-history)); the `_legacy/` folder is gone from the current tree.

```luau
local serde_json = require("@serde_json")   -- an alias for the library, see "Get the library"
local doc = assert(serde_json.from_str('{"name":"ada","tags":["a","b"],"none":null}')) :: any
assert(doc.tags[2] == "b" and doc.none == serde_json.null)
print(serde_json.to_string({ name = "ada", tags = { "a", "b" } }))   -- {"name":"ada","tags":["a","b"]}
```

## The API

| Function                   | Rust equivalent                               |
|----------------------------|-----------------------------------------------|
| `from_str(text)`           | `serde_json::from_slice`                      |
| `from_reader(reader)`      | `serde_json::from_slice` on all of the reader |
| `to_string(value)`         | `serde_json::to_string`                       |
| `to_string_pretty(value)`  | `serde_json::to_string_pretty`                |
| `to_writer(value, writer)` | `serde_json::to_string`, written out          |

Plus the constant `serde_json.null`. The declarations are in [`types/serde_json.d.luau`](types/serde_json.d.luau).

- A parsed document is plain Luau data: an object is a table keyed by name, an array a sequence (marked, so an empty one
  is written as `[]` again), and `null` is `serde_json.null`. A whole number past 2^53 is the nearest number.
- Objects are written with their keys sorted. A number that is not finite is written `null`.
- A failure is a typed error returned as `nil, err`, whose `kind` is stable: `DecodeError` is `syntax` or `eof` (with
  `line` and `column`, from 1, and `reason`), `EncodeError` is `too_deep` (with `max_depth`, 127) or `unsupported`
  (with `reason`: a function, thread, buffer or userdata, a sparse array, a key that is not a string or number, text
  that is not UTF-8). `from_reader` adds `io` (`reason`) to the decode kinds, and `to_writer` adds it to the encode
  kinds. Every error also has `message` and `op`.
- A document nests at most 127 levels in both directions (neoc's own limit, and what `serde_json` reads back). A table
  that contains itself, or one nested a hundred thousand deep, is refused as `too_deep`, never overflowed.
- A wrong argument (`from_str(42)`, a `from_reader` argument without `read_all`) is raised, naming the argument.
- `from_reader(reader)` takes a `std:io` `Reader` as `@neoc/io` hands it to a script and calls `reader:read_all()`, which
  gives the bytes (a string or a buffer); any value with that method does as well (a table of Luau functions, for a
  custom source). `to_writer(value, writer)` calls `writer:write(data)` once, with the compact JSON, on a `std:io`
  `Writer` or any value with that method, which must return `true` as a `Writer` does. A method that returns `nil` (or
  `false`) and an error is an `io` error whose `reason` is the error's `message` (or the text it returned); one that
  raises, or gives neither bytes (or `true`) nor an error, is an `io` error too.

### What differs from the linked `vnd:serde_json`

A native module is not the linked crate, and the differences are the ones the native ABI forces. Callers change
`require("vnd:serde_json")` to `require("@serde_json")` through a `.luaurc` alias, and grant `serde_json`.

| linked `vnd:serde_json` | this module |
|---|---|
| `from_str` returned a `lib:json` `Object` or `Array` handle (`:get`, `:at`, `:len`, `:push`, ...) | plain tables, indexed as usual: `doc.tags[2]`, `#doc.tags` (native modules cannot create or share `lib:json` handles) |
| a JSON `null` document read as `nil`, inside a container as the handle's `null` kind | `serde_json.null` everywhere, so a null member keeps its key and writes back |
| `to_string` took a `lib:json` handle as well as plain data | plain data only (`serde_json.null` stands for null) |
| a value that is not plain data was **raised** as a wrong argument | returned as `nil, err` with `kind = "unsupported"` (a table that contains itself and deep tables are `too_deep`, as before) |
| `from_reader` and `to_writer` took only `std:io`'s `Reader` and `Writer`, refusing anything else | the same two userdata, and any value with `read_all` or `write` |
| module name `vnd:serde_json` | library name `serde_json`, required as `@serde_json` through an alias |

A native module cannot yield, so `from_reader` and `to_writer` call the reader's and writer's methods to completion
before they return. Nothing else about the five functions waits.

A native module has the process's full power, so it is granted by its library name (`--allow serde_json`, or
`{ "allow": ["serde_json"] }` in `neoc.json`) and a script that holds the grant can do anything the process can. Give
it to the apps that need JSON and no others, and trust where the file came from (the `.sha256` checks the archive against
its download, not its publisher).

## Get the library

Each release has one archive per machine, with a `.sha256` next to it. Download it once per machine, into a `native/`
folder in your project:

| machine | `t` | `e` |
|---|---|---|
| Linux x86-64 | `x86_64-unknown-linux-gnu` | `so` |
| Linux arm64 | `aarch64-unknown-linux-gnu` | `so` |
| macOS arm64 | `aarch64-apple-darwin` | `dylib` |
| macOS x86-64 | `x86_64-apple-darwin` | `dylib` |

**Not yet released.** The repository had no releases before this port (and so no older assets to keep); the first one
is `v0.1.0`, cut by tagging `v0.1.0` (Cargo.toml's version) on `main`. Until it exists the commands below have nothing to
download; build from source (see [Develop](#develop)). Once released:

```sh
v=0.1.0 t=x86_64-unknown-linux-gnu e=so   # your machine's row
a=neoc-serde_json-$v-$t.tar.gz
u=https://github.com/flying-dice/neoc-vnd-serde-json/releases/download/v$v
curl -fsSLO "$u/$a" && curl -fsSLO "$u/$a.sha256" && shasum -a 256 -c "$a.sha256" &&
  mkdir -p native && tar xzf "$a" -C native "neoc-serde_json.$e" "types/serde_json.d.luau" &&
  mv "native/neoc-serde_json.$e" "native/serde_json.$e" && rm "$a" "$a.sha256"
```

Nothing is unpacked unless both downloads succeed and `shasum` prints `OK`. Alias the library in your project's
`.luaurc` (`{ "aliases": { "serde_json": "./native/serde_json" } }`), require it as `require("@serde_json")`, and grant it
by its library name, in the project's `neoc.json` (`{ "allow": ["serde_json"] }`) or on the command line:
`neoc run --allow serde_json main.luau`. To read from or write to a `std:io` stream the script also needs `@neoc/io`
(`--allow serde_json,@neoc/io`). Don't commit `native/`. Native modules aren't supported on Windows.
[NeoC's native-modules guide for v0.3.0](https://github.com/flying-dice/neoc/blob/v0.3.0/_docs/native-modules/neoc.md)
has the rest.

The archive's declarations, now at `native/types/serde_json.d.luau`, declare `require("serde_json")` only, so luau-lsp
rejects `require("@serde_json")` with them as they are. Leave that file as it is and give luau-lsp a copy that also
accepts the alias, in place of it:

```sh
awk '{ print } $0 == "declare require: ((path: \"serde_json\") -> serde_json)" { printf "\t& ((path: \"@serde_json\") -> serde_json)\n" }' \
  native/types/serde_json.d.luau > serde_json.alias.d.luau
```

## Release

A release is NeoC's reusable [`native-module-release.yml@v0.3.0`](.github/workflows/release.yml): for Linux x86-64 and
arm64 and macOS arm64 and x86-64 it builds the library, checks it with that release's neoc, packages
`neoc-serde_json-<version>-<target>.tar.gz` (the library, `types/serde_json.d.luau`, `manifest.json`) and its `.sha256`,
specs each unpacked archive, and on a tag `v<version>` (Cargo.toml's) attaches them to the GitHub release. Running
`release.yml` by hand against `main` is a packaging rehearsal that publishes nothing. A release keeps every earlier one:
assets are never replaced, and the next one is the next unused `v<version>`.

## Develop

Every check runs in the neoc module kit, the image of the NeoC version this module builds against, from the repository
root. It builds what it tests and writes reports to `bench/out/`:

```sh
kit() { docker run --rm -v "$PWD:/work" -v neoc-vnd-serde-json-kit-cache:/cache -v "$LUTE:/usr/local/bin/lute:ro" -e LUTE=/usr/local/bin/lute \
  ghcr.io/flying-dice/neoc-module-kit:0.3.0 "$@"; }   # LUTE: a Lute v1.0.0 release binary, for the Lute reference
kit doctor --strict             # the pins and the DRY rules, as CI checks them; builds nothing
kit spec                        # bench against cjson and Lute's @std/json, then every feature against the built library
kit spec --coverage --no-bench  # feature coverage: 100% of src/ lines is the gate, through the features alone
kit coverage-units              # unit coverage: the same gate, through the unit tests alone
kit lint                        # rustfmt's default style and clippy -D warnings
kit units -- --save-baseline=before                     # instructions per call; then -- --baseline=before
```

`NEOC_REGENERATE=1 cargo test --no-default-features --lib` rewrites the declarations after an API change. Use a Linux
Docker (on Windows, through WSL): native modules do not build for Windows. The stories are in [`features/`](features),
their steps in [`tests/spec.rs`](tests/spec.rs), the unit tests in [`src/lib_tests.rs`](src/lib_tests.rs), and the bench
operations in [`bench/bench.lua`](bench/bench.lua) (cjson, under LuaJIT) and [`bench/bench.lute.luau`](bench/bench.lute.luau)
(Lute's `@std/json`), over the documents in [`bench/workloads.lua`](bench/workloads.lua). The bench compares what the two
sides read back, so a result that differs fails it.

Two agent skills come with the repository (`git clone --recurse-submodules`, or `git submodule update --init` in a
clone), linked for Claude Code from `.claude/skills/`: [neoc-module-dev](.agents/skills/neoc-module-dev/SKILL.md) and
[fd-build](.agents/skills/fd-build/SKILL.md).

## NeoC version

This module builds against NeoC v0.3.0, pinned in four places that the kit refuses to see differ: `neoc-module` and
`neoc-module-spec` in `Cargo.toml` (`tag = "v0.3.0"`, locked in `Cargo.lock`), `ci.yml` (`native-module-ci.yml@v0.3.0`
with `neoc: 0.3.0`), `release.yml` (`native-module-release.yml@v0.3.0` with `neoc: 0.3.0`) and the kit image (`:0.3.0`).
To move to a newer NeoC, change all of them together and run `cargo update -p neoc-module -p neoc-module-spec`.

## Recovered from history

The linked-crate module this one replaces lived in `src/lib.rs` until commit `9ec064f` ("Move everything into
`_legacy`"), and in `_legacy/` after it, where it was deleted once this port passed its checks. Recover it with:

```sh
git show 9ec064f:_legacy/src/lib.rs      # the module, with its unit tests
git show 9ec064f:_legacy/Cargo.toml      # its crate
git show 8436d4f:src/lib.rs              # the same source before the move
```

## Licence

MIT or Apache-2.0, at your option, as NeoC: [LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE).
