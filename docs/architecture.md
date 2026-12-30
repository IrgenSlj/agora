# Architecture

## Modes

People are the principals: they brief the agents and guide the work each repository needs;
agents do it. Agora runs in modes the user turns on, all on one spine:

| Mode | What it does | State |
|---|---|---|
| watch | maps, checks and draws; reads repositories, never writes them | built |
| brief | what changed since a repository's saved position in the verified log | built |
| steer | messages to running sessions | later |

In every mode Agora writes only its state folder and the files it is told to write. A change in
a repository is made by that repository's agent. Rust is the first language: Cargo and the lexer
are sources. Another language is another source that emits the same facts; Rust keeps the most
tools.

## The spine

```
sources → facts → log → graph → checks → views → commands
```

| Stage | What it does |
|---|---|
| Source | reads something real (git, Cargo, files) and emits facts |
| Fact | one statement: subject, key, value, source, time |
| Log | appends facts, each entry chained to the previous one by hash; a diff of two scans is the change stream |
| Graph | built from facts in memory on every run: nodes (repositories, crates, formats) and edges (uses, contains, writes, reads) |
| Check | reads the graph, emits findings |
| View | turns graph and findings into terminal text, SVG/HTML or JSON |
| Command | what the person types |

## Crates (dependencies point down)

| Layer | Crate | Holds |
|---|---|---|
| 0 | `agora-json` | strict JSON: read, write, canonical form |
| 0 | `agora-hash` | SHA-256, written here from FIPS 180-4 |
| 0 | `agora-golden` | golden files for tests: compare, or bless and print a line diff; a dev-dependency only |
| 0 | `agora-lex` | the Rust lexer: tokens with exact text and line, shared by sources and the duplicate finder |
| 1 | `agora-model` | ids, nodes, edges, facts, findings, the vocabulary |
| 2 | `agora-source` | the `Source` trait; `git`, `cargo`, `files`, `remote` and `rust` (files and public items) modules; `sessions`, the agent session reader, which also times local checks on request; `touched`, the tests and goldens a change edits; `opening`, how each crate's source opens now and opened before; `practice` and `health`, what the two pages read of the tracked files; `measured`, the last saved build and test times; `ci`, CI runs read through `gh` only when a command asks |
| 3 | `agora-graph` | the graph and its queries; formats; the catalogue and the library of public items; what changed between two points of the log |
| 3 | `agora-check` | the `Check` trait, the six graph checks, the privacy rules and the `stale` rule |
| 3 | `agora-dupe` | code shared by crates: winnowing, matching; no I/O |
| 3 | `agora-work` | sums over how the work goes: check and CI records into rows, the last run of each workflow, the practice and the health rules; no I/O |
| 4 | `agora-log` | the hash-chained log of scans and saved brief positions |
| 5 | `agora-layout` | the stack layout as cells, no output |
| 5 | `agora-term` | the terminal renderer |
| 5 | `agora-draw` | the page renderer: the overview, the stack and part cards, the cube or the slide deck, as one HTML file |
| 6 | `agora` | the binary: commands, arguments, configuration; `draft` commands at gear 2 |

## The session side

Beside what the code is, Agora reads how the work goes: agent sessions, local checks, CI runs
and each repository's practice files. This side leaves the spine after the source stage: its
readings never become facts and never enter either log. A scan takes 0.36 s, while reading
every granted session record takes 5.4 s (2026-12-22), and those records hold private text. So
only a command that asks reads them; a scan and the brief never do (the owner, 2026-12-22). One
exception: `brief --advance`, which starts a session, asks GitHub for the last CI runs of its own
repository and names the red ones, within eight seconds (the owner, 2026-12-24). Nothing is kept.
Only practice files reach the log: they are small and hold no private text, so a private
`agora diff` logs each rule's answer as `practice.RULE` and `health.RULE` ([practice](practice.md)).

| Part | Crate | Rule |
|---|---|---|
| Readers | `agora-source`: `sessions`, `ci`, `touched`, `practice`, `health`, `measured` | Read only when a command asks. Session folders only with a grant; CI only through `gh`. |
| Sums | `agora-work` (layer 3) | Pure functions from records to rows, such as check medians per day, and the practice and health rules. No I/O. |
| Text | `agora-term` | Draws the rows. |
| Command | `agora` | Reads, sums and prints; nothing else. |

`agora-work` depends on `agora-model` and `agora-source`, which no layer-3 crate does, so it
is its own crate. New session-side features start there. `spend` works out facts too, but only for
the graph a private view draws in that run: they never enter a log.

## Computed and kept

Agora computes *structure*: which crates and modules exist, their uses, public items and size.
It is exact, cannot drift, and is cheap: a full scan of five repositories takes about 0.4 s.
Agents keep *meaning*, which code cannot give: each crate's description, layer and kind in its
`[package.metadata.agora]`, the plate. No agent is asked to keep a list that code can compute.

Meaning can go out of date. The `stale` rule [below](#checks) asks about a description when the
crate's own opening comment has moved on without it.

[Factory contracts](factory.md) define the next steps and their acceptance tests.

Planned on this split:
- **Refresh by Git.** One `git ls-tree` per repository gives every crate's tree hash; a crate
  whose hash is unchanged keeps its facts. Not needed at today's scale.
- **Deltas for agents.** An agent gets what changed for it, under a fixed cap, never an
  overview: the whole map as JSON is about 257,000 tokens (2026-12-23).
- **Pull first, push later.** A session pulls its brief when it starts, through its tool's
  start hook or one line in `AGENTS.md`. Pushing into a running session waits for steer mode
  and a stable way to do it.

## Views

Set by the owner on 2026-12-17. One view spec, read by one module (`crates/agora/src/draft_view.rs`,
hidden `agora draft view` today), written two ways: text for agents and the cube for people.
Agents drive the drawing; people preview, play and share it.
1. Agora only reads; it writes to the screen or to one named file.
2. One spec has three spellings (flags, a line of text, the page address) and the same spec gives
   the same crates in the same places.
3. Agents get text: one line per crate with what it uses. People get the cube.
4. A text cut to a token budget says what it cut and how to ask for the rest, never silently.
5. Layout and names are computed in Rust and pinned by goldens; the page only shows, hides and
   zooms what Rust placed.
6. The public cube holds catalogue crates only, and a test says so.
7. Own code, std and lexopt; no network.
8. Token counts are estimates (4 characters a token) and say so.

The cube is the signature view: Agora gives it whenever a view is asked for, and the text answer
names the command that draws it. It is interactive for preview and sharing, never for editing:
section planes on sliders (floors on the left, repositories on top) that cut, ghost and zoom;
iso, front, side and top views; colour, size, grouping and names modes; hover for a name and its
uses; the address carries the whole view, so a link shares it. Its viewer has its own script:
inline, small, no network request, and the page still shows the whole cube without it. Its
contract is [the cube viewer](cube.md). Every `draw` page also carries a small theme script
that takes the mode from the bar (`draw --tabs`) or from `?theme=`. `draw --slides` gives the deck: a title, the shape
(every repository by layer), a 16:9 sheet per repository (crowded bands split into numbered
continuations), then the longest chain of uses as one journey. Hover a box to light its lines;
scroll snaps slide to slide; print gives one page per slide. `--public --slides` draws catalogue
crates only. After the sheets come the cube and the stills of a folder (`--stills`).
`draw --overview` gives each repository's size and state. The moving drawings are a workspace of
their own, `drawings/`: Rust gives the paths of each frame, compiled for the browser into one page
(`drawings/build.py`), and the same Rust writes the stills. See [the audience and interaction contract](presentations.md) for diagrams and slides.

On a screen narrower than 760 pixels the stack shows one repository at a time: a choice per
repository, then its layers as a list, each crate a link to its card. It opens on
the first repository that holds crates, needs no script, and print always gives the whole picture. The cube there waits for a tap before it takes the finger.

### Impact

`agora impact` walks normal and build uses to everyone a change reaches, and adds their test users once,
at the end. It reads the map, each crate's private `cargo.dep` facts (one per path or Git declaration) and,
for a crate that is gone, the newest log entry that held it. Test edges never reach the map or the
catalogue. On ten past changes in four workspaces it found every user; a plain search missed 14 of 52.

### Presentation scope

The private default and explicit `draw --local` use the local graph. Public drawings project
the catalogue onto names, kinds, layers and public relationships before layout. Public pages
carry no private fonts or detail payload. Both pages use `crates/agora-model/theme.json`,
with light and dark colours by purpose, print styles and a visible audience label.
Both carry the wordmark as inline SVG in the header: Confu Bold solid, the Confu Italic line on
top, inset and leaning left, glowing and flickering (still when the reader asks for reduced
motion), and SOFTWARE FACTORY as the line alone; drawn from the typeface sources by
`scripts/wordmark.py` into `crates/agora-draw/src/wordmark.svg` (generated; the licence notice
travels in its first line). Its letter colours are the `wordmark` entry of `theme.json`.
The terminal uses the corresponding standard colour slots. Pipes remain plain. On the home
screen a truecolor terminal (`COLORTERM`) shows the same wordmark as neon pixels, two a cell,
from `crates/agora-term/src/wordmark.txt` (drawn by the same script, notice first); other
colour terminals show the block logo, and plain output the name as text.

A single dependency pair produces one graph edge even if declared more than once. Forward and
reverse adjacency lists support queries. Two iterative passes group mutually dependent packages
within each repository. Each group shares the deepest external dependency level plus one step
per member. A group with no dependencies starts at its size minus one. Cross-repository edges
remain visible but do not change these local depths.

## Complete scans

A source gives fewer facts when something is rightly absent: no `Cargo.toml`, no commit yet, no
upstream. When something is there and cannot be read, it gives an error. A command that keeps or
publishes its result refuses a scan with such an error:

| Command | Needs |
|---|---|
| `agora diff` | every source, every repository |
| `agora check` | `cargo`, `files` and `remote`, every repository |
| `agora catalogue`, `draw --public`, `diff --public` | `cargo` and `remote`, the public repositories; it reads no others |

A repository whose folder cannot be read stops all of them. Rust entries must name workspace
roots. Before indexing source text the scanner checks each manifest, source directory and target
against the canonical root. Invalid labels also fail the Cargo source. Every other command warns and shows
the rest. A `.rs` file that is not UTF-8 is not Rust, so it is skipped.

## Private handoffs

`brief` opens the verified private log, never a partial live scan. It compares the facts at
two entries (`Log::facts_at`), so a change that came and went between them does not show. The
start is the repository's saved position, else the entry before the newest; `--since` and
`--through` pick any interval. Output, at most 1,500 characters unless `--full`: the header,
**Here** (head, then crates by size of change: items, modules, uses, lines), **Uses** (crates of
other repositories it uses, at either end, with the items they lost), **Formats** (a format
with an end in this repository whose ends were added or dropped, or whose crate at one end
changed while another end is here), **Others** (one line per repository), then check counts under `house` and which local index files exist. A cut drops
crates first and names the command that shows all. Nothing changed prints nothing.

`--advance` saves the newest entry's number and hash in `positions.json` beside the log, only
after the text was written. The file has its own lock and is replaced whole. A position never
moves back, and one whose hash is not in this log is refused until `--since N --advance` saves
a new one. Index files are checked by metadata, never read, and links are skipped.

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

A private log keeps each public item by kind, name and file, sorted, and never its line: nearly every
edit moves the items below it. `find` gives lines from the live scan. Entries before 2026-12-24 hold
lines and still verify.

When a held list changes, the line stores a patch on the old list instead of both lists. Such a
line is version 2 and has one more member, `changed`:

```
{"v":2,...,"changed":[{"subject":"..","key":"..","source":"..","v":1,"at":"..","patch":[[skip,drop,[elements]]]}],"hash":"<hex>"}
```

- A fact is patched when its old and new values are lists, the log holds it once (one fact
  with that subject, key and source), and the entry removes and adds it once. Its facts are
  then in neither `added` nor `removed`.
- Each hunk keeps `skip` elements of the old list, drops the next `drop`, then inserts its
  elements; elements after the last hunk are kept. `v` and `at` belong to the new fact.
- A line with nothing to patch stays version 1, so a log of version 1 lines is still valid.
- Opening the log applies each patch to the fact held at that point; a patch that does not fit
  names its line. A writer reads each line back before it writes it.

A fact is the same fact when its subject, key, source and value are the same. Its own time is
ignored, so a rescan with no real change adds no entry. Opening the log replays every line and
checks the order and the chain. A bad line is an error that names the line. A last line with no
newline is reported as a torn write. Nothing repairs the file. A lock file next to it keeps two
writers apart.

An entry is checked before it is written, and the file must still end with the entry the writer
last read, so a refused entry leaves the file as it was. A write the system cuts short can leave
part of a line: the next open reports it as torn.

### Collections

A configured `collection` places both logs under `collections/named-ID/` with separate
filenames for private and public facts. All commands select the log using the same scope.
Configurations without an id retain the original state layout. The no-config current
folder uses a private history keyed by its canonical path. Moving that folder changes its
automatic key. Use a named collection when a stable identity across moves matters.

Membership can change inside a collection. The next complete scan records those removals in
that collection. `log --adopt-legacy` copies a verified old private log under both writer locks
and leaves the original bytes intact. An existing target or corrupt source refuses the copy.
The user chooses which legacy history belongs to which named collection.

## Privacy

Checks and public exports read an ephemeral Git index inventory. The source supplies paths and
ignore coverage. The text source visits bounded tracked worktree files. The privacy policy
returns redacted category counts. Public Cargo scans use
the same private-root predicate before indexing. A public manifest or target outside the selected
source scope aborts publication. The public gate runs before file output or history append.
Private history and ordinary views do not run the privacy inventory. Privacy is a second path
beside the graph checks, not a `Check`: it reads files, which a graph check never does.

## Checks

`agora check` runs six graph checks, then the privacy checks above and the `stale` rule. Each finding is `fail` or `warn`. Any `fail`
makes the command exit 1. The expected values are data, in `crates/agora-check/floor.json`.

| Check | Level | Looks for |
|---|---|---|
| `layer-rule` | fail | a crate that uses a crate in a higher layer |
| `plate` | warn | a crate with no layer, a plate that names no crate, a plate that disagrees with the crate |
| `licence` | fail | a crate whose licence is missing or not the floor's |
| `description` | warn | a crate with no description |
| `floor` | fail, warn | in each repository with a root `Cargo.toml`: a missing floor file, no CI workflow, a wrong toolchain pin or resolver, a wrong edition (fail); no `rust-version` (warn) |
| `format` | warn | a format with no writer, no reader, or a named crate the map lacks |

A format finding counts for a selection when a selected repository holds one of the crates it
names; a format that names none counts everywhere.

**The `stale` rule** warns and never fails: it is a question for a person. Two Git calls per
repository find the commit that last wrote each crate's `description` and the first paragraph of
the crate's `//!` comment at that commit. The rule names the crate when today's paragraph has two
or more words that neither the old paragraph nor the description has, and lists them. Rewording
the description answers it. A shallow clone holds no older comment, so the rule is silent there.
Moving a crate counts as writing its description. Measured on 65 crates (2026-12-23): it named 8,
of which 5 were out of date.

The `files` source reads the facts `floor` needs: `files.present`, `files.workflows`,
`files.toolchain` and `files.resolver`. It reads only names and two small files.

**Policies.** `house`, the default, applies the levels above. `--policy home`, for a personal
project, turns `floor` and `licence` into warnings; layer, privacy and incomplete-scan failures
stay. Text and JSON name the policy used. The brief and the publishing workflow use `house`.

**What the text scan covers.** Tracked working-tree files only, up to 4 MiB a file and 32 MiB
a repository. It skips links and binary files; a read error fails the check, and a limit warns in
`check` and blocks public exports. Staged bytes, untracked files and Git history are outside it.

## Catalogue

`agora catalogue` writes the public library of code as canonical JSON: for every crate in a
repository marked `"public": true`, its name, kind, layer, description, licence, version,
edition, targets, modules and the public crates it uses. Output is sorted and has no
timestamps, so two runs give the same bytes. It holds no local path, no branch, no change
count, no head id and no file content. A crate in a repository that is not public never
appears, not even as the name of a crate that is used.

The page, public log and catalogue keep the repository of every public crate that is used.
Catalogue v1 lists sorted `use_ids` such as `crate:kit/core`. The original `uses` list keeps
each bare name once, even when two repositories supply different crates with that name.

## What the map covers

- **Uses.** The normal and build dependencies each `Cargo.toml` declares, between mapped crates.
  A path dependency is matched by its folder. A Git dependency is matched by its address to the
  `origin` remote of a mapped repository; when two mapped repositories share an address, neither
  is chosen. The map shows the code on disk, not the tag or revision the dependency asks for.
  Development dependencies, features and the resolved versions are not on the map.
- **Items.** Every `pub` declaration written under `src/`. Whether another crate can reach it is
  not worked out.

## Kinds and layers

The kinds of part and the layers, with their meanings and glyphs, are data in
`crates/agora-model/vocab.json`; read them there.

A crate may declare its layer and kind in `[package.metadata.agora]`; otherwise the kind is
derived from its targets and the layer is unknown. The user's configuration may also place a
crate (`plates`): the facts `plate.layer` and `plate.kind` from the source `config`. The crate's
own `cargo.layer` and `cargo.kind` win; the graph records the origin as `layer.from`.

## Extending
- A new source or check implements its trait and joins one list.
- A new view is a function. A new command is a function and one row of `COMMANDS` in
  `crates/agora/src/main.rs`: its flags, the words after it and what it reads. Flag errors and
  conflicts come from that table (`crates/agora/src/cli.rs`).
- Outside tools: an `agora-<name>` program on `PATH` runs as `agora <name>`.
- Every format carries a version field `v`.

## Formats

A format is a shape that crosses a boundary: a file, a log, a JSON shape. The configuration
declares each version under `formats` with `id`, `name`, `v`, `writers` and `readers`
(`REPO/CRATE`). Each becomes facts from the source `config` on the subject `format:ID@V`: one
for the name, one for the version and one per writer and reader, so a changed reader is one line
in `agora diff`. The graph makes a node of kind `format` and a `writes` or `reads` edge from each
named crate it finds; a named crate in a scanned repository that it does not find is a gap, which
`check` reports. A format whose crates all sit in repositories outside the scan stays off the
map. Two versions are two nodes. `show` finds a format by id, `ID@V` or node id. The catalogue
and public scans keep a format only when it names at least one crate and every one is public. An end that
is no crate, such as a person writing the configuration, is `outside`.
The brief names a format whose other side moved (see the brief above). The stack page in `draw`
draws each format as a riser: a thin line down the gutter after its first writer's column, with
its `ID@V` on top. A tap runs in the gap above each end's box and ends in a mark on the box's
top edge: a dot for a writer, a ring for a reader. Hovering lights the whole riser. The public
page draws the catalogue's formats only.
