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
| 1 | `agora-model` | ids, nodes, edges, facts, findings, the vocabulary |
| 2 | `agora-source` | the `Source` trait; `git` and `cargo` modules |
| 3 | `agora-graph` | the graph and its queries |
| 5 | `agora-layout` | the stack layout as cells, no output |
| 5 | `agora-term` | the terminal renderer |
| 5 | `agora-draw` | the page renderer: the stack and part cards as one HTML file |
| 6 | `agora` | the binary: commands, arguments, configuration |

Next: `agora-log` (4), `agora-check` (3). Reserved: catalogue,
bench, foundry, contract, door.

## Kinds of part

| Kind | Meaning |
|---|---|
| product | something a person installs and uses |
| machine | a long-running program: a daemon, an engine, a server |
| tool | a program that runs and ends |
| component | a library crate |
| part | a module inside a crate |
| format | a data shape that crosses a boundary |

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
