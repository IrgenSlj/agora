# Plan

Agora is a tool for developing several repositories at once with coding agents, across many
sessions. It is built here for the owner's own repositories first, then given to the community
as open source, so others can run their own practice the same way.

This is a building phase: exploring and joining features comes first. A step is used as soon as
it lands: each step names its first use in the owner's own setup (the configuration, the session
hook, CI), and a feature with no use waits.

Agora is the operations layer of a code factory. People are the principals: they brief the
agents and guide the work each repository needs; agents do it. Agora runs in modes the user
turns on: watch and brief (built), steer (later). The user's style and changing expectations
live in one place here, not repeated in every session. Agora computes structure; agents keep
meaning. `docs/architecture.md` sets out the modes, that split and the view rules.

**What stays strong.** Every step keeps these true, and adds a test when it touches one: Agora
only reads the repositories it maps; history is verified and hash-chained, and no result comes
from a partial scan; the privacy gate runs before anything public is written; the code is our
own, with lexopt the only outside dependency.

## How a step goes

**The loop.** Sketch an idea, test it, then adopt it or drop it. Sketches are cheap and may run
at any time, beside the queue; at most three run at once, and a new one waits for a verdict.
Research and a short critique come before a choice that is costly to reverse, and again
whenever a sketch surprises.

Three gears do the work. Each step names its gear and starts at the lowest gear that still has
an open question. A step whose contract is already written is clear and starts at gear 3; gear 2
is for an idea whose shape is still open.
- **1 Sketch.** Git-ignored, never pushed, one session. It first writes its question, its test
  and what would drop it; it ends with a verdict: up, park or drop.
- **Gate A.** The verdict is up. The shift is a rewrite: sketch code never ships, and the sketch
  moves to the lab's archive once its rewrite lands.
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

Take the first open step in a lane and read only the section it links. Solo use stays simple:
one workspace, no agent records, no service. Contracts: [factory](docs/factory.md),
[presentations](docs/presentations.md), [agent roles](docs/prompts/README.md).

**Waiting on the owner.** Three verdicts unblock the screen lane and free sketch slots: the cube
(S11, draft 7), the slides sketch and the efficiency sketch. The `look` and `privacy` sketches
went up as S17 and E23 and are closed.

### Engine lane

- **E25. Shared rules** (the `rules` sketch when a slot frees, then gear 3). Do the shared rules
  drift between repositories? Up turns the answer into
  [prompt modules](docs/factory.md#e25--prompt-modules); first use is the brief, which names a
  repository whose shared rules differ or changed since its last visit.
- **E27. Impact** (gear 2, step 2 of 3). First use: an agent asks it before changing a shared
  crate. Step 1 is in: hidden `agora draft impact REPO/CRATE [--json]` gives each user's
  shortest path and other routes, and a direct user's declarations (`cargo.dep`: package, local
  name, kind, optional, condition, folder or Git address and pin). Ambiguous Git links stay as
  "maybe"; a removed crate is walked in the newest log entry that held it; zero users with a
  repository unread is "unknown".
  [Contract](docs/factory.md#e27--impact-and-dependency-evidence). *Next:* replay ten past
  changes in the lab against plain search (missed users, false alarms, time, input size); gate B
  then writes down the evidence fact, the JSON shape and the catalogue's qualified ids.
- **E32. Practice** (gear 2, step 1 of 3). Build, test and session habits, read from each
  repository's files: hidden `agora draft practice [REPO...]` answers eleven rules (dev debug
  info, pinned toolchain, test files per crate, feature split, quiet check, instruction size,
  file size, CI cancel, CI advice, CI deploy path, CI pins) with ok, fix or unknown. Each
  private `agora diff` logs the answers, so the brief names a rule that moved (`dev-debug
  fix→ok`); hidden `agora draft sweep RULE [REPO...]` prints one prompt per repository to fix,
  for agent sessions to carry out. [Habits and reasons](docs/practice.md). First sweep waiting:
  `test-files` in Confustudio (58 files) once its ledger batches land, since ledger rows name
  test files; Ludwig (93) any time. *Next:* `agora sessions` adds each session's context per
  request (first, mean, peak) and the share of tool output by kind, so a change to the habits is
  measured, not guessed; the goal is half the tokens per finished step. Gate B then writes the
  rules as data and a JSON shape.
- **E14. Formats on the map** (gear 3). The configuration declares `formats`, each with an
  `id`, a `name`, a `v`, its `writers` and its `readers` (crate ids). They become parts of kind
  `format` with `writes` and `reads` edges in `show`, `map --json` and `draw`; `check` warns on
  a format with no writer, no reader or an unknown crate; the catalogue publishes one only when
  all its crates are public. First fixture: Agora's own formats (configuration, the two logs,
  the catalogue, the JSON shapes, the vocabulary); the other repositories' 22 follow. *Done
  when* they map with writer and reader, a changed reader shows in `agora diff`, and goldens pin
  `show` and `map --json`.
- **E15. Gears on the map** (gear 2, then 3), only after two steps have used the gears by hand.
  A crate may declare `gear` as it declares `layer`; screens draw it as line weight (pencil,
  then solid); `check` warns when a crate uses one in a lower gear; the catalogue holds
  engineered or undeclared crates only. *Done when* a gear-2 crate used by a gear-3 crate gives
  one finding and is absent from `catalogue`.

### Screen lane

The neon theme and both audiences carry through every new view. Project public data before
computing geometry. See [the presentation trial](docs/presentations.md#acceptance-trial).
`crates/agora-term/src/lib.rs` is 1,414 lines: the step that next changes it splits it by
responsibility first (shared rule "Files").

- **S11. Cube verdict** (gear 1, waiting on the owner). Can a reader see an upward dependency,
  and which repository leans on which, faster than in the stack view? Draft 7 fills the screen
  with its controls around it; a click pins a crate's files and items. Up means S15.
- **S19. Wordmark** (gear 2, then 3). AGORA in two layers: solid letters, and a curved neon
  outline on top, each outline in the next letter's colour; SOFTWARE FACTORY below. On the home
  screen with truecolor only, and embedded in every `draw` page's header with no network
  request. The typeface is the owner's own, under the SIL Open Font License, which travels with
  it. *Done when* the home screen's golden shows it, plain output gives the name as text, and a
  page with it makes no request.
- **S15. Cube in draw** (gear 2, then 3, after S11 is up). `agora draw --cube [--view SPEC]`,
  rewritten from the sketch: layout and names in Rust from the spec, the viewer as
  `docs/architecture.md` describes it under Views, the theme's variables, a golden for the
  fixture cube, and a test that `--public --cube` holds catalogue crates only. Gear 3 adds
  `docs/cube.md`, the viewer's contract.
- **S20. Architecture diagrams** (gear 2, after the screen trial). Provider and consumer paths
  in two dimensions; cycles kept, upward uses marked; selection shared with the cube. *Done
  when* a diamond, a cycle and a hidden neighbour pass [the view spec](docs/presentations.md).
- **S18. Slides in draw** (gear 2, after the slides sketch is up). `agora draw --slides`: a
  title, every repository by layer, then one slide per repository, in both modes. *Done when* a
  golden pins the fixture's slides and `--public --slides` holds catalogue crates only.
- **S12. Formats on screen** (gear 3, after E14). Formats drawn as services that run through
  the floors, from the writer to its readers, in `draw` and `show`.
- **S14. Brief trial** (gear 1). Does the view text help an agent make the right edit for fewer
  tokens? Three tasks that cross crates, each run twice with the text and twice without; score
  the edit and the tokens read before it. *Done when* the verdict is written; up turns S13 into
  `agora map --view`, no gain drops the text and keeps the drawing.

## Sketches to pick from

Proposals, each one session at gear 1. The owner picks; nothing here is promised. Running now:
the cube, slides and efficiency (the limit of three).

| Sketch | Question | Test | Drop when |
|---|---|---|---|
| `stale` | Is a crate's stated meaning out of date? A plate is stale when its crate's code changed since the plate was last touched; Git answers it | A person agrees with each plate it names | One plate in three that it names is still right |
| `behind` | Which Git dependencies between mapped repositories point at an old commit? | A fixture first, then the first shared crate | No crate is shared |
| `efficiency` (running) | Where do agents and people lose time (check, tests, builds, CI waits), and which small central change saves most? Read from records, running nothing | It finds what was measured by hand: a check that grew from about 24 s to about 200 s, and the tests behind it | The records are too thin, or the suggestions are obvious |

## Later

Each starts when a step needs it; the written contracts stay in `docs/factory.md`.

- **Scan cost**, only when 200 ms per command starts to matter: two thirds of the scan's own time
  lexes every Rust file again, so keep each file's items by size and change time; and one
  `git status --porcelain=v2 --branch` answers four of the six git calls per repository.

- **E22. Readers and notes** (gear 2): a position per reader and notes for the next one.
- **E24. Ideas intake** (gear 2): proposals by [the written policy](CONTRIBUTING.md), text
  only, selected and specified by a maintainer, built from scratch.
- **E29. Inbox** (gear 1): tasks and decisions from explicit events; no stale approvals.
- **E28. Reuse** (gear 2): share, merge, approved copy or separation, each with a reason; the
  scanner never writes a target project.
- **E30. Other languages** (gear 1): one non-Rust reader of a Rust-written format.
- **E16. Experiments** (gear 1): a change to how agents work is a commit to the rules file;
  Agora compares the periods before and after on one metric (tokens per green step, red pushes,
  steps per active hour), with the spread, never one ratio. It reruns nothing.
- **Drawing sheets**, each a gear-1 sketch first: a plan per layer; a metric city (private
  only); a filmstrip of the log; bundled cross-repository edges; the matrix as a sheet.
- **Shared views.** The [audience matrix](docs/presentations.md) governs every drawing. The
  hosted preview publishes a structural page only; detail and watch updates need opt-in.

For the other repositories, collected here and sent together later, one prompt per
repository; nothing goes out before the owner says so:

1. **Labels.** Layers and descriptions are in every mapped crate; formats remain. A crate that
   spans layers takes its highest part's layer. A repository with no crates keeps its meaning
   in a small root file or a section of `AGENTS.md`, the owner's choice.
2. **Checks there.** `agora check` in each repository's CI. Until then the daily job here
   checks every repository it draws.
3. **CI on the map.** Runs, durations and failures become facts; a session check flags an
   agent waiting on CI.
4. **Format lists.** Each repository lists the formats that cross a boundary (name, writer,
   reader); two have. They feed E14.
5. **Gears there.** The gear rule in each repository's shared rules, once the owner approves it
   here.
6. **The sketching app's pad.** An Agora sheet as an underlay to draw over; later a hand sketch
   of the intended architecture compared with the map as built.
7. **Shared rules on top.** Each `AGENTS.md` opens with the shared rules; the repository's own
   guidance follows. Once E25 lands, the shared rules are rewritten to say what Agora does for
   every repository and how repositories pass messages through it (owner, 2026-12-19).

**CI, loose for now.** A push runs the check on Linux and Windows plus `deny`; macOS runs on pull
requests, weekly and by hand. The first outside contributor or public release puts every system
on every push; a weekly run red twice in a row moves that system back to every push.

Reserved names, each started only when a step needs it: bench (past steps rerun under two
settings; pass rate against tokens, never one ratio), foundry (build, sign, release), contract
(preview, grant, receipt, undo for agents), door (agents query the map; begun by E10), steer
(messages to running sessions, once a stable channel exists), teams (many people and their
agents), blueprints (Agora keeps the best version of a module that matured across repositories;
agents read and extend it; a shared Git dependency only where the need is truly the same).

## Known limits

| Limit | Fix |
|---|---|
| The log stores a crate's whole item list again when one item changes: 953 KB after 8 entries, 90 % of it items | One fact per item, when the log passes 10 MB or `brief` takes over 0.1 s |
| Catalogue v1 `uses` are bare crate names, so same-named crates in two repositories look alike | The page and the public log keep exact targets; E27 adds qualified ids |
| The map uses declared normal and build dependencies, path and Git | Resolved registry, feature and target graphs need their own step |
| The item map indexes written `pub` declarations under `src/` | Reachability needs module, re-export, macro and configuration analysis |
| One brief position per repository, not per reader | [E22 readers](docs/factory.md#e22--readers-and-notes), when two sessions share a repository |
| Live map commands rescan the collection | Refresh by Git tree hashes, when the count of repositories makes it matter |
| `--spend` rereads every granted record on each run | Read only newer records, if it matters in use |
| Spend counts reads and edits, not tokens | If a need is named |
| No page shows the public history on the `watch` branch | If a need is named |
| No kind fits a crate built to run in a web page | Add one to `vocab.json`, with its meaning |

Not now: a full-screen interactive terminal. It needs raw terminal mode, so unsafe code or a
dependency.

## Done

One line per step, newest first. Git holds the detail.

- **E31. Command table.** Each command is one row: its flags, words and what it reads; flag
  errors and conflicts come from the table; `run()` is 20 lines.
- **E26. Identity and policy.** One scoped check report; checkout revisions and dirty flags;
  ambiguous Git links shown; house and home policies.
- **E23. Privacy.** Tracked-path, ignore and bounded text checks; a gate before any public export.
- **E22. Brief.** Here, Uses with the items they lost, Others; `--advance` saves a verified
  position per repository; the session hook runs it. Named collections, per-folder histories,
  verified legacy adoption.
- **S17. Theme and audiences.** Neon and paper modes, terminal roles, structural public pages.
- **Safety.** Workspace boundaries, explicit configuration, label validation, check ownership,
  resolved session grants.
- **Graph.** Unique indexed edges, cycle grouping, bounded concurrency, JSON coverage.
- **E24 and E25 foundations.** Written proposals, role prompts, one handoff format.
- **S10. Matrix.** `map --matrix`: crates in layer order on both axes, upward uses above the
  diagonal.
- **S16. Short diffs.** A changed list shows only the members that went or came.
- **E21. Git dependencies.** One that points at a mapped repository is a use; its address stays
  private.
- **E17 to E20. Integrity.** One name per repository; no partial scan reaches a log, a check or
  public output; the log checks an entry before writing it; public uses keep their repository.
- **S13. View spec** (gear 2). Hidden `agora draft view SPEC [--tokens N]`: one line per crate
  within a budget; a 61-crate map in about 1,100 tokens.
- **Daily check.** The preview workflow runs `agora check` over every repository it draws.
- **E13. Spend on the map.** `show --spend`, `draw --spend`; never logged or public.
- **E12. Session checks.** Waiting on CI, a third read with no edit, effort changed mid-session.
- **E11. Session gauge.** `agora sessions`, from granted folders only; `forget` takes a grant back.
- **E10. Machine output.** Every `--json` carries `v` and a golden; shapes in `docs/json.md`.
- **E9. Watch.** `diff --public` keeps its own log; the daily job appends it to `watch`.
- **S9. Narrow terminals.** Every screen fits 80 columns; `CLICOLOR_FORCE` and `NO_COLOR` work.
- **S8. Find on screen.** One line per item, grouped by repository.
- **Preview.** The public page deploys from `main` on every push, marked as a draft.
- **E8. Code library.** Every `pub` item as facts; `agora find`; one lexer, `agora-lex`.
- **E7, S7. Duplicates.** `agora dupes`: token fingerprints, two lines per pair.
- **E6, S6. Catalogue and public page.** `agora catalogue`; `draw --public` from it alone.
- **S5. Edges.** House style for `diff`, `log`, `check`; quiet on a closed pipe.
- **E5. Check.** Five rules. **S4. Draw.** One HTML page, no script, no network.
- **E4. Log.** SHA-256 and a hash-chained log; `diff`, `log --verify`.
- **E3, S3. Plates.** The configuration places a crate on a layer; screens say where it came from.
- **E1, E2. JSON.** `agora-json`, strict and canonical; lexopt the only outside dependency.
- **Map, S1, S2.** Model, Git and Cargo sources, graph, stack layout, terminal; home, status,
  map and `show`.
