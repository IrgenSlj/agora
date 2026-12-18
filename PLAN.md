# Plan

Agora is a tool for developing several repositories at once with coding agents, across many
sessions. It is built here for the owner's own repositories first, then given to the community
as open source, so others can run their own practice the same way.

This is a building phase: exploring and joining features comes first. A step is used as soon as
it lands.

Agora is the operations layer of a code factory. People are the principals: they brief the
agents and guide the work each repository needs; agents do it. Agora runs in modes the user
turns on: watch (map, check, draw, suggest; reads only), brief (sessions pull the rules, changes
and notes left for them), and later steer (messages to running sessions). The user's style and
changing expectations live in one place here, not repeated in every session. Any language can
be mapped; Rust gets the most tools. How Agora keeps track of many repositories at least cost is
the open research question.

## How a step goes

**The loop.** Sketch an idea, test it, then adopt it or drop it. Sketches are cheap and may run
at any time, beside the queue. Research and a short critique come before a choice that is costly
to reverse, and again whenever a sketch surprises.

Three gears do the work. Each step names its gear, a proposal (the owner's yes first), and starts
at the lowest gear that still has an open question: a clear fix starts at gear 3.
- **1 Sketch.** Git-ignored, never pushed, one session. It first writes its question, its test
  and what would drop it; it ends with a verdict: up, park or drop.
- **Gate A.** The verdict is up. The shift is a rewrite: sketch code never ships.
- **2 Develop.** On `main` under a hidden `agora draft <name>`, so the check command still builds
  and lints it. One end-to-end test first, behaviour tests as the shape settles; no goldens. At
  most three steps.
- **Gate B (fit).** The shape held for a whole step; the layer, the JSON shape and the effect on
  the other repositories are written down.
- **3 Engineer.** Rewritten clean where the draft shows; goldens, three systems, docs.

A dropped idea loses its code and keeps its lesson, one line in the ledger.

**Lanes.** The screen lane (what a person sees) owns `agora-term`, `agora-layout`, `agora-draw`
and the golden files. The engine lane (what Agora knows) owns the other crates. Two sessions can
then work side by side; each adds its own command to the shared `agora` binary.

## Next

One step per lane at a time, in this order. A step is done when its test passes, not when the
code compiles. The order of the screen lane is the owner's (2026-12-17).

Screen lane:
- **S11. Axonometric sketch** (gear 1, the first trial of the gears). Question: can a reader see
  an upward dependency, and which repository leans on which, faster than in the stack view?
  Drafts 1 to 5 drew the owner's real repositories as a cube (floors as dashed planes,
  repositories as strips, blocks to scale, cuts on sliders); the owner called draft 5 much better,
  names still weak. Draft 6: names on the lid when they fit, each with the zoom from which it fits
  (computed in Rust), so zooming into a cut names more; callouts with leaders that do not cross
  for the still picture; hover for the rest; iso, front, side and top views. *Done when* the owner
  gives the verdict. Up means S15.
- **S14. Brief trial** (gear 1). Question: does the view text help an agent make the right edit for
  fewer tokens? Three tasks that cross crates, where searching for a word does not find the
  place; each run twice with the text and twice without. Score whether the edit was right (the
  check command and the task's own test) and the tokens read before it. Twelve runs point a
  direction and prove nothing. *Done when* the verdict is written; up turns S13 into
  `agora map --view` (gear 3), no gain drops the text and keeps the drawing.
- **S15. Cube in draw** (gear 2, then 3, after S11 is up). `agora draw --cube [--view SPEC]`,
  rewritten from the sketch: layout and names in Rust from the spec, the viewer described under Views, a golden
  for the fixture cube, and a test that `--public --cube` holds catalogue crates only. Gate B
  writes the layer and the page shape down; gear 3 adds `docs/cube.md`, the viewer's contract.
- **S10. Matrix** (gear 3). `agora map --matrix`: crates in layer order on both axes, one
  character per dependency; a mark above the diagonal breaks the layer rule and shows in the
  warning colour. Columns are numbered, so about 55 crates fit 80 columns; past that, one matrix
  per repository and one of repositories. Also a sheet in `agora draw`. *Done when* a golden pins
  the matrix for the fixture workspaces and an upward dependency lands above the diagonal.
- **S12. Formats on screen** (gear 3, after E14). Formats drawn as services that run through
  the floors, from the writer to its readers, in `draw` and `show`.

Engine lane:
- **E14. Formats on the map** (gear 3). The configuration declares formats as it declares plates:
  `formats`, each with an `id`, a `name`, a `v`, its `writers` and its `readers` (crate ids).
  They become parts of kind `format` with `writes` and `reads` edges; `show`, `map --json` and
  `draw` include them; `check` warns on a format with no writer or no reader, or one that names
  no crate; the catalogue publishes a format only when all its crates are public.
  The first fixture is Agora's own formats (configuration, the two logs, the catalogue, the JSON
  shapes, the vocabulary), so the step does not wait on other repositories; their 22 follow.
  *Done when* Agora's own formats map with writer and reader, a changed reader shows in
  `agora diff`, and goldens pin `show` and `map --json`.
- **E16. Experiments** (gear 1): Later item 2. *Done when* the sketch's verdict is written; the
  steps after it are planned from the verdict.
- **E15. Gears on the map** (gear 2, then 3), only after two steps have used the gears by hand.
  A crate may declare `gear` in `[package.metadata.agora]` or a plate, as it declares `layer`.
  `status`, `show` and `draw` show it as line weight (pencil, then solid); `check` warns when a
  crate depends on a crate in a lower gear; the catalogue holds engineered or undeclared crates
  only. *Done when* a fixture with a gear-2 crate used by a gear-3 crate gives one finding, and
  the gear-2 crate is absent from `catalogue`.

## Sketches to pick from

Proposals, each one session at gear 1. The owner picks; nothing here is promised.

| Sketch | Question | Test | Drop when |
|---|---|---|---|
| `since` | Can each session start from what changed since its own last visit? `agora diff --since ENTRY`, worked out from the log, writes nothing | Replay a real day with two sessions: each sees the other's changes, once | The answer is longer than the log of commits that says the same |
| `impact` | Before an edit, who leans on this item, in every repository? | Ten public items from past breaking changes: does the list name the crates that had to change? | A plain text search names them as well |
| `reuse` | Can Agora say "you already wrote this" while an agent writes? `dupes` on one uncommitted file against every repository | The known copies, replayed as new files: found within a second, few false alarms | More than one alarm in three is boilerplate |
| `rules` | Do the shared rules differ between repositories? Compare the section on top of every `AGENTS.md` | Run on the mapped repositories: each real difference found, none invented | They never drift |
| `brief` | Can one command start every session? `agora brief <repo>`: the shared rules if changed, what changed elsewhere since its last visit (`since`), notes left for it | A day of real sessions starts with it and none is told the style by hand | Sessions still need the owner to repeat it |
| `index` | Can agents keep an index of their modules that Agora only collects, on refresh or live? Shape and method come from the tracking research | One repository's index kept by its agent for a week, against what Agora computes | The index drifts more than Agora can check cheaply |
| `behind` | Which Git dependencies between mapped repositories point at an old commit? | A fixture first, then the first shared crate | No crate is shared |

## Views

Set by the owner on 2026-12-17. One view spec, read by one module, written two ways: text for
agents and the cube for people. Agents drive the drawing; people preview, play and share it.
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

The cube page is what Agora is expected to give the owner whenever a view is asked for, and the
text answer names the command that draws it. It is interactive for preview and sharing, never for
editing: section planes on sliders (floors on the left, repositories on top) that cut, ghost and
zoom; iso, front, side and top views; colour, size, grouping and names modes; hover for a name and
its uses; the address carries the whole view, so a link shares it. This is the one `draw` page
with a script: inline, small, no network request, and the page still shows the whole cube without
it. Every other `draw` page keeps no script.

## Later

In this repository (items 1 and 2 are queued in Next as E14 and E16):

1. **Formats on the map.** Every shape that crosses a boundary (data, file, protocol or API)
   becomes a part of kind `format`, with who writes and who reads it, so a format change shows
   in `agora diff`.
   Declared in the configuration first, as plates were (E3), so no other repository has to change.
   Two mapped repositories have listed theirs, 22 formats with writer and reader: the first input.
2. **Experiments.** A change to how agents work is a commit to the rules file: Agora finds it in
   git and compares the periods before and after on one chosen metric (tokens per green step, red
   pushes, steps per active hour), with the spread, never one ratio. It reruns nothing, unlike the
   bench. It shows evidence; the user decides.

The drawing set's later sheets, each a gear-1 sketch first: a plan per layer (what sits on each
floor across repositories); a metric city (footprint lines, height agent spend, colour findings;
private only); a filmstrip of the log, one small section per entry; cross-repository edges
bundled along repository and crate. Then 2D architecture diagrams and flow charts, for
presentations, analysis and documentation.

Other repositories: collected here and sent together later, one prompt per repository. Add to
this list as more turn up; nothing goes out before the owner says so.

3. **Labels.** Layers and descriptions are in every mapped crate's `Cargo.toml`; formats remain.
   A crate that spans layers takes the layer of its highest part and splits only when a named
   need arises.
4. **Checks there.** `agora check` in each repository's CI. Until then this repository's daily
   job checks every repository it draws and turns red when a check fails.
5. **CI on the map.** CI runs, durations and failures become facts, so `agora` shows CI health
   and a session check flags an agent waiting on CI.
6. **Format lists.** Each repository lists the formats that cross a crate or repository
   boundary (name, writer, reader); two have, the rest follow. They feed E14's configuration.
7. **Gears there.** The gear rule in each repository's shared rules, once the owner approves it
   here; then `gear` on crates that are not engineered yet (test kernels, spikes).
8. **The sketching app's pad.** An Agora sheet as an underlay to draw over, once the pad's
   underlays land; later, a hand sketch of the intended architecture read back and compared with
   the map as built.
9. **Shared rules on top.** Each `AGENTS.md` opens with the shared rules, which Agora and the
   agents exchange; the repository's own guidance and goals follow, between the owner and its
   agent. This repository's file is already so.

**CI, loose for now.** A push runs the local check's twin on Linux and Windows plus `deny`;
macOS runs on pull requests, weekly and by hand. Tighten when a trigger fires: the first outside
contributor or public release puts every system on every push and makes all checks required; a
weekly run red twice in a row moves that system back to every push.

Reserved: bench (keep-or-revert experiments: the same past steps rerun under two settings,
graded by the check command and each step's test, measured by E11; small, five steps by two
settings by two runs, so it points a direction and proves nothing; it shows pass rate against
tokens, never one ratio), foundry (build, sign, release), contract (preview,
grant, receipt, undo for agents), door (agents query the map; begun by E10), teams (many people and their agents: see, filter,
measure, copy, move and clean up repositories), blueprints (when a module such as a JSON
reader or an engine matures across repositories, Agora keeps its best version; an agent that makes or
updates the same kind reads it and extends it for its own need; a shared Git dependency only
where the need is truly the same; later anyone could download the best versions, a small
personal package manager or a better way for developers to exchange modules). Each starts only
when a step needs it.

## Known limits

| Limit | Fix |
|---|---|
| Catalogue v1 `uses` are bare crate names, so same-named crates in two repositories look alike | The page and the public log keep exact targets. A qualified catalogue field needs a format decision |
| The dependency map uses declared normal and build path dependencies | `docs/architecture.md` says so. Resolved registry, feature and target graphs need their own step |
| The item map indexes written `pub` declarations under `src/` | `docs/architecture.md` says so. Public API reachability would need module, re-export, macro and configuration analysis |
| `agora diff` compares with the last scan by anyone, so a second session that starts sees no change | The `since` sketch |
| `--spend` rereads every granted record on each run, so it is slow on large folders | Engine: read only records newer than the last run's, if it matters in use |
| Spend counts reads and edits, not tokens: a tool call's tokens are not split by file | Engine, if a need is named |
| The `watch` branch holds the log, not a view of it: no page shows the public history yet | Screen, if a need is named |
| No kind fits a crate built to run in a web page (WebAssembly) | `vocab.json`: add one, with its meaning |

Not now: a full-screen interactive terminal. It needs raw terminal mode, so unsafe code or a
dependency.

## Done

One line per step; git holds the detail.

- **Map.** Model, git and Cargo sources, graph, stack layout, terminal; `agora`, `status`, `map`.
- **S1. Screens.** Home, status and map in the approved design.
- **E1. JSON.** `agora-json`: strict reader, canonical writer, no dependencies.
- **E2. Own JSON everywhere.** lexopt is the only outside dependency.
- **S2. Show.** `agora show`: one card per crate.
- **E3. Plates.** The configuration places a crate on a layer.
- **E4. Log.** SHA-256 and a hash-chained log; `agora diff`, `agora log --verify`.
- **S3. Plates on screen.** Cards, status and map say where a layer came from.
- **S4. Draw.** `agora draw`: one HTML page, no script, no network.
- **E5. Check.** `agora check`: five rules.
- **E6. Catalogue.** `agora catalogue`: the public crates as canonical JSON.
- **S5. Edges.** House style for `diff`, `log`, `check`; quiet on a closed pipe.
- **E7. Duplicates.** `agora dupes`: token fingerprints, so renamed copies match.
- **S6. Public page.** `agora draw --public`, from the catalogue alone.
- **S7. Duplicates on screen.** Two lines per pair, a footer with the counts.
- **E8. Code library.** Every `pub` item as facts; `agora find`; one lexer, `agora-lex`.
- **Preview.** The public page deploys from `main` on every push, marked as a draft; the
  repositories it draws are the variable `PREVIEW_REPOS`.
- **E11. Session gauge.** `agora sessions`: names and counts per session, read only from folders
  the user granted; `forget` takes a grant back; nothing stored.
- **E12. Session checks.** `agora sessions` flags waiting on CI or sleeping, a file read a third
  time with no edit between, and effort changed mid-session; commands are matched, never kept.
- **E10. Machine output.** Every `--json` carries `v` and has a golden file; `map` and `show`
  hold the code items; `docs/json.md` lists the shapes. `--json` without a shape is refused.
- **E9. Watch.** `agora diff --public` logs only what the catalogue may publish, in its own
  log; the preview workflow runs daily and its record job, the only one that may write, appends
  each entry to the `watch` branch and refuses a rewritten log.
- **E13. Session spend on the map.** `show --spend` and `draw --spend`: reads, edits and
  sessions per crate, from granted folders only; worked out per run, never logged or public.
- **S8. Find on screen.** `agora find` in the house style: kind, name, crate and place per item,
  grouped by repository; a long name or place is cut with `…`.
- **S9. Narrow terminals.** Every screen fits 80 columns, tested in one place: long names are cut
  with `…`; the status table drops HEAD, then DESCRIBED, then LABELLED when it must.
  `CLICOLOR_FORCE` keeps colour through a pipe; `NO_COLOR` still wins.
- **S13. View spec** (gear 2). Hidden `agora draft view SPEC [--tokens N]`. `floors`, `repos`,
  `focus` and `around` pick crates; `colour`, `group`, `size`, `names` and `view` pass to the page;
  unknown keys are refused. One line per crate with its floor, reach and uses; a budget keeps the
  most reach, and the `cut:` line names the rest and the spec that asks for all; a `draw:` line
  names the drawing. A 61-crate map fits in about 1,100 tokens, against about 177,000 for
  `map --json`.
- **E17 to E20. Integrity.** A repository name belongs to one repository; a scan that is not
  complete never reaches a log, a check or public output; the log checks an entry before it
  writes; public uses keep the repository they point to.
- **E21. Git dependencies.** One that points at a mapped repository, matched by its address, is
  a use on the map; the address stays private.
- **S16. Short diffs.** A changed list shows only the members that went or came. Five commits that
  took 13,100 characters to read now take 1,150.
- **Daily check.** The preview workflow runs `agora check` over every repository it draws.
