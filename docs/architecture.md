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
| 1 | `agora-model` | ids, nodes, edges, facts, findings, the vocabulary |
| 3 | `agora-source` | the `Source` trait; `git` and `cargo` modules |
| 4 | `agora-graph` | the graph and its queries |
| 5 | `agora-layout` | the stack layout as cells, no output |
| 5 | `agora-term` | the terminal renderer |
| 6 | `agora` | the binary: commands, arguments, configuration |

Later: `agora-log` (2), `agora-check` (4), `agora-draw` (5); reserved: catalogue, bench, foundry,
contract, door.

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
derived from its targets and the layer is unknown.

## Extending
- A new source, check, view or command implements its trait and joins one list.
- Outside tools: an `agora-<name>` program on `PATH` runs as `agora <name>`.
- Every format carries a version field `v`.
