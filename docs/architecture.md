# Architecture

## The spine

```
sources → facts → log → graph → checks → views → commands
```

| Stage | What it does |
|---|---|
| Source | reads something real (git, Cargo, files) and emits facts |
| Fact | one statement: subject, key, value, source, time |
| Log | appends facts, each entry chained to the previous one by hash; a diff of two scans is the change stream |
| Graph | built from facts in memory on every run: nodes (parts) and edges (uses, contains) |
| Check | reads the graph, emits findings |
| View | turns graph and findings into terminal text, SVG/HTML or JSON |
| Command | what the person types |

## Crates (dependencies point down)

| Layer | Crate | Holds |
|---|---|---|
| 0 | `agora-json` | strict JSON: read, write, canonical form |
| 0 | `agora-hash` | SHA-256, written here from FIPS 180-4 |
| 0 | `agora-lex` | the Rust lexer: tokens with exact text and line, shared by sources and the duplicate finder |
| 1 | `agora-model` | ids, nodes, edges, facts, findings, the vocabulary |
| 2 | `agora-source` | the `Source` trait; `git`, `cargo` and `files` modules |
| 3 | `agora-graph` | the graph and its queries |
| 3 | `agora-check` | the `Check` trait and the five checks |
| 3 | `agora-dupe` | code shared by crates: lexer, winnowing, matching; no I/O |
| 4 | `agora-log` | the hash-chained log of scans |
| 5 | `agora-layout` | the stack layout as cells, no output |
| 5 | `agora-term` | the terminal renderer |
| 5 | `agora-draw` | the page renderer: the stack and part cards as one HTML file |
| 6 | `agora` | the binary: commands, arguments, configuration |

Reserved: catalogue, bench, foundry, contract, door.

## Log format

The log is one JSON Lines file, `log.jsonl`, in Agora's state folder: `$AGORA_STATE`, else
`$XDG_STATE_HOME/agora`, else `~/.local/state/agora`. Only `agora diff` writes to it. Each line
is one entry:

```
{"v":1,"seq":1,"at":"<rfc3339>","prev":"","added":[facts],"removed":[facts],"hash":"<hex>"}
```

- `seq` counts from 1 with no gaps.
- `prev` is the `hash` of the entry before it; it is empty for entry 1.
- `added` and `removed` are facts, sorted by subject, key and value.
- `hash` is the SHA-256, in lowercase hex, of the canonical JSON (RFC 8785) of the entry
  without its `hash` member.

A fact is the same fact when its subject, key, source and value are the same. Its own time is
ignored, so a rescan with no real change adds no entry. Opening the log replays every line and
checks the order and the chain. A bad line is an error that names the line. A last line with no
newline is reported as a torn write. Nothing repairs the file. A lock file next to it keeps two
writers apart.

## Checks

`agora check` runs five checks over the graph. Each finding is `fail` or `warn`. Any `fail`
makes the command exit 1. The expected values are data, in `crates/agora-check/floor.json`.

| Check | Level | Looks for |
|---|---|---|
| `layer-rule` | fail | a crate that uses a crate in a higher layer |
| `plate` | warn | a crate with no layer, a plate that names no crate, a plate that disagrees with the crate |
| `licence` | fail | a crate whose licence is missing or not the floor's |
| `description` | warn | a crate with no description |
| `floor` | fail, warn | in each repository with a root `Cargo.toml`: a missing floor file, no CI workflow, a wrong toolchain pin or resolver, a wrong edition (fail); no `rust-version` (warn) |

The `files` source reads the facts `floor` needs: `files.present`, `files.workflows`,
`files.toolchain` and `files.resolver`. It reads only names and two small files.

## Catalogue

`agora catalogue` writes the public library of code as canonical JSON: for every crate in a
repository marked `"public": true`, its name, kind, layer, description, licence, version,
edition, targets, modules and the public crates it uses. Output is sorted and has no
timestamps, so two runs give the same bytes. It holds no local path, no branch, no change
count, no head id and no file content. A crate in a repository that is not public never
appears, not even as the name of a crate that is used.

## Kinds of part

| Kind | Meaning |
|---|---|
| product | something a person installs and uses |
| machine | a long-running program: a daemon, an engine, a server |
| tool | a program that runs and ends |
| component | a library crate |
| part | a module inside a crate |
| format | a shape that crosses a boundary: data, file, protocol or API |

A crate may declare its layer and kind in `[package.metadata.agora]`; otherwise the kind is
derived from its targets and the layer is unknown. The user's configuration may also place a
crate (`plates`): the facts `plate.layer` and `plate.kind` from the source `config`. The crate's
own `cargo.layer` and `cargo.kind` win; the graph records the origin as `layer.from`.

## Extending
- A new source, check, view or command implements its trait and joins one list.
- Outside tools: an `agora-<name>` program on `PATH` runs as `agora <name>`.
- Every format carries a version field `v`.

## Layers

| Layer | Name | What lives there |
|---|---|---|
| 0 | Primitives | maths, strict JSON, hashing, atomic write, transport |
| 1 | Contracts | traits, units, schemas, file formats, command tables |
| 2 | Modules and adapters | things that plug into a contract |
| 3 | Engines | what runs the modules |
| 4 | Session | documents, history, migrations, vaults |
| 5 | Control, surface, render | commands, permissions, gestures, previews |
| 6 | Hosts | CLI, daemon, web, native shell, plugin, MCP server |
| 7 | Interface | widgets, app screens |
