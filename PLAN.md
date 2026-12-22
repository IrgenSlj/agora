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

**Verdicts.** The owner (2026-12-21): the cube and the slides are up, both on the deploy;
S18 and S15 are done. The efficiency sketch went up as E36 (2026-12-22). The `look` and
`privacy` sketches went up as S17 and E23 and are closed. Dropped on 2026-12-22: the `rules`
sketch (E25), since in six days and six versions no repository's shared rules differed from
agora's for longer than 50 minutes (a check must compare prose word for word, not by line);
and E15, gears on the map, since gear-2 work lives as hidden `draft` commands inside
engineered crates, and none of the 66 crates in the five repositories is at gear 2.
From the direction review (2026-12-22): E37 and E38 go up; for one week (12-22 to 12-29)
every product session starts with `agora diff` and `agora brief REPO --advance`, set in its
own git-ignored settings, and reports whether the brief helped.

### Engine lane

- **E33. Tests and CI, wave 1** (gear 3). The owner, 2026-12-21, for every repository. Advice
  (clippy, deny) moves to its own `advice` workflow with no `continue-on-error`, so a red shows;
  `check` stays the run that must be green. Every workflow gets `permissions: contents: read`.
  A `repeat` workflow, run by hand, runs the tests 20 times and counts failures per test. The
  three golden helpers (`agora-draw`, `agora-term`, the CLI tests) become one, which refuses to
  bless when `CI` is set and prints a line diff for each golden it changes (47 of the last 200
  commits changed a golden, counted 2026-12-21). One test fails on a count, not on time.
  *Done when* both workflows run on a push, the repeat summary is in the commit, and an
  injected fault fails the count test. Done on 2026-12-21: `agora-golden` holds the helper;
  the git source's scan pins five git calls per repository.
- **E34. Touched tests** (gear 2). The owner chose a printed list, not a block: one agora
  command prints which existing tests and goldens a change touched, against a base commit, in
  any repository. *Done when* a fixture change that edits one test and one golden prints those
  two and nothing else. Done on 2026-12-21: `agora touched [--base REV] [REPO...]`; it also
  lists helpers, the plain functions inside test code.
- **E35. Speed on the map** (gear 2). The owner chose to build it here: [CI on the
  map](#later) (item 3) plus the measures of E16, per repository and day: green steps, red
  pushes, CI minutes, time from push to green. Read only, from git and the CI's run list.
  *Done when* the four repositories show today's numbers and a day with no CI shows none.
  Done on 2026-12-21: `agora speed [REPO...]` reads runs through `gh` only when asked (the
  owner's choice); a push is green or red by the one workflow that runs the tests on a push.
- **E36. Check times** (gear 2; the owner, 2026-12-22, raised the efficiency sketch for this
  half only). `agora speed` gains CHECK: per repository and day, the middle time of a local
  check, read from the session folders that hold a grant, as `agora sessions` reads them. A
  check is one shell call that runs `xtask check` without `--fast`, or both `cargo clippy` and
  `cargo test`; background calls do not count; the command is matched, never kept. Naming the
  slow tests stays out. *Done when* the column agrees with the sketch's check-by-day medians
  for the same days, and a day with checks but no CI has a row. Done on 2026-12-22, with the
  owner's grant of the session folder: the sketch run with agora's rule gives the same middle
  in all 20 days with checks. With its own rule it differs on 4 days by 1 to 4 s: it also
  counts calls that only mention the commands (35 in 7 days: heredocs, `pgrep`, sleep loops),
  keeps fractions of a second, and averages the two middles. Agora's rule still counts a
  heredoc that only mentions both commands; dropping heredoc bodies would also drop gate
  scripts written and run in one call, the longest checks, so the rule stays.
- **E37. History v2** (gear 2; the owner, 2026-12-22, from the direction review). Each entry
  stores every crate's whole item list again: the private log is 2.1 MB after 21 entries, and
  the public log on `watch` is 961 KB after 7 days. Each list is stored once, under its hash,
  and an entry names the hash; `log --verify` checks the stored lists as well as the chain.
  The public log starts a new chain in the new format (the owner's choice); the old one stays
  in the `watch` branch's history. *Done when* an entry for an unchanged scan is small (sizes
  before and after in the commit), `brief` and `log` print as before (goldens), and one
  changed byte in a stored list fails `--verify`.
- **E38. Session stage** (gear 1, then 2; the owner, 2026-12-22). About 2,900 lines in the
  command crate read session records, CI runs and practice files (practice, sessions, speed,
  spend, sweep, touched) outside the `Source` trait, so what they find never becomes a fact
  and no check reads it. First a contract: a section in `docs/architecture.md` naming the
  stage, its sources (granted session folders, CI runs, practice files) and its log rule
  (private only; spend is never logged). Then `speed` moves into it as the trial; E16, E22,
  E29 and steer start there; the rest moves when next touched. *Done when* the contract is
  written, `agora speed` prints the same (golden) from its new home, and the command crate
  shrinks by those lines.

### Screen lane

The neon theme and both audiences carry through every new view. Project public data before
computing geometry. See [the presentation trial](docs/presentations.md#acceptance-trial).

- **S15. Cube in draw** (gear 2, then 3; S11 up on 2026-12-21). `agora draw --cube [--view SPEC]`,
  rewritten from the sketch: layout and names in Rust from the spec, the viewer as
  `docs/architecture.md` describes it under Views, the theme's variables, a golden for the
  fixture cube, and a test that `--public --cube` holds catalogue crates only. Gear 3 adds
  `docs/cube.md`, the viewer's contract. Steps, each with its tests (1 to 4 done on 2026-12-21):
  1. *Layout* (`agora-layout`, `cube.rs`): blocks by floor and strip, sized by items or lines,
     grouped by repository or role; crates off the floors listed, not placed.
  2. *Projection*: the four views and each name's zoom and covers, in Rust.
  3. *The page without script*: `agora draw --cube`, the theme, the fixture's golden, the
     public test.
  4. *The viewer*: views, modes, floor and strip sliders, hover and pin, keys, the address as a
     view spec; `--view SPEC`. In four parts: (a) the colour modes as data, (b) every view as
     its own SVG, (c) the script, (d) `--view SPEC`. The owner, 2026-12-21: the sketch's
     colours in `theme.json`, with a dark version of each at the same hue, judged on the
     deploy; the public cube keeps unit blocks, without the size control or the item-mix and
     balance modes (both need item kinds). The address holds spec words only: `repos=` when
     the strips are repositories, and a role cut stays out of it. `--view` ghosts the crates
     outside the pick in place (faint, their uses hidden), and `floors=` sets the floor
     slider. Done on 2026-12-21.
  5. *The deploy*: the cube on the preview, inside S21's bar, and
     [the viewer's contract](docs/cube.md). Done on 2026-12-21.
- **S21. The deploy's viewer** (gear 2; the owner, 2026-12-21, from the "Agora views" sketch,
  wordmark excepted). The preview opens on a bar with the neon wordmark, tabs for Stack, Cube
  and Slides, a Bright/Dark button and Full screen; each page sits in a frame. Each tool page
  gains a small script that takes the mode from the bar or from `?theme=`, and still follows
  the device without it. The stack page takes the sketch's look: sans-serif body (code and
  drawings stay monospace), headings in the text colour with a small glowing square, a pink
  glow on the opened card, a glow on the box under the pointer; boxes keep their repository
  colours. *Done when* the deploy shows the three tabs, the button switches all three pages,
  and the stack golden shows the new styles. In three parts: (1) the theme script in every
  page, (2) `agora draw --tabs` and the deploy's four pages, (3) the stack's look. Done on
  2026-12-21.
- **S20. Architecture diagrams** (gear 2, after the screen trial). Provider and consumer paths
  in two dimensions; cycles kept, upward uses marked; selection shared with the cube. *Done
  when* a diamond, a cycle and a hidden neighbour pass [the view spec](docs/presentations.md).

## Sketches to pick from

Proposals, each one session at gear 1. The owner picks; nothing here is promised. None chosen
to run next.

| Sketch | Question | Test | Drop when |
|---|---|---|---|
| `stale` | Is a crate's stated meaning out of date? A plate is stale when its crate's code changed since the plate was last touched; Git answers it | A person agrees with each plate it names | One plate in three that it names is still right |
| `behind` | Which Git dependencies between mapped repositories point at an old commit? | A fixture first, then the first shared crate | No crate is shared |
| `efficiency` (up on 2026-12-22 as E36, check times only) | Where do agents and people lose time (check, tests, builds, CI waits), and which small central change saves most? Read from records, running nothing | It finds what was measured by hand: a check that grew from about 24 s to about 200 s, and the tests behind it | The records are too thin, or the suggestions are obvious |

## Later

Each starts when a step needs it; the written contracts stay in `docs/factory.md`.

- **Practice follow-up**, when the owner asks for the first sweep. Use `agora sweep test-files`
  for current counts. Ludwig can go first. In Confustudio wait for the ledger batches because
  the rows name test files. Compare tokens per finished step on similar work. The goal is to
  halve them.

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
- **S22. One camera** (gear 1, after the design round; the owner, 2026-12-22). The cube's four
  fixed views become one camera (yaw, pitch, zoom, pan) in `agora-layout`, with today's views as
  its presets. The same Rust runs twice: the command draws stills from any camera, and the page
  runs it compiled for the browser so the visitor can orbit, pan and zoom on phone, tablet and
  desktop. Blocks on a floor are drawn in an order found from their footprints, because a
  centre-depth order fails for boxes of different sizes. The sketch borrows Ludwig's way of
  building Rust for the browser (plain exports, no binding library). *Done when:* a verdict
  with numbers: the module's size and the time per frame on a desktop and a phone.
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
4. **Format lists.** Each repository's formats that cross a boundary go into the
   configuration's `formats` (E14); Agora's six are in, the other repositories' 22 follow.
5. **Gears there.** The gear rule in each repository's shared rules, once the owner approves it
   here.
6. **The sketching app's pad.** An Agora sheet as an underlay to draw over; later a hand sketch
   of the intended architecture compared with the map as built.
7. **Shared rules on top.** Each `AGENTS.md` opens with the shared rules; the repository's own
   guidance follows. Once E25 lands, the shared rules are rewritten to say what Agora does for
   every repository and how repositories pass messages through it (owner, 2026-12-19).
   E25 was dropped on 2026-12-22, so this rewrite waits for the owner's word.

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
| The log stores a crate's whole item list again when one item changes: 953 KB after 8 entries, 90 % of it items | [E37](#engine-lane), now |
| The map uses declared normal and build dependencies, path and Git | Resolved registry, feature and target graphs need their own step |
| The item map indexes written `pub` declarations under `src/` | Reachability needs module, re-export, macro and configuration analysis |
| One brief position per repository, not per reader | [E22 readers](docs/factory.md#e22--readers-and-notes), when two sessions share a repository |
| Live map commands rescan the collection | Refresh by Git tree hashes, when the count of repositories makes it matter |
| `--spend` rereads every granted record on each run | Read only newer records, if it matters in use |
| Spend counts reads and edits, not tokens | If a need is named |
| No page shows the public history on the `watch` branch | If a need is named |
| The CLI's JSON golden test fails in a checkout with no upstream (a worktree): `unpushed` is null, the golden expects a number | Mask a null `unpushed` too, when worktrees become a habit |
| No kind fits a crate built to run in a web page | Add one to `vocab.json`, with its meaning |

Not now: a full-screen interactive terminal. It needs raw terminal mode, so unsafe code or a
dependency.

## Done

One line per step, newest first. Git holds the detail.

- **S14. Brief trial.** Twelve helper runs on three edits that cross crates: all twelve made
  the right edit, with or without the view text, for about the same reading. Each helper found
  every caller with one search by name. No gain, so S13 stays a hidden draft and the drawing
  keeps `--view`.
- **S12. Formats on screen.** The brief's **Formats** section names a format whose ends moved
  or whose other side changed. The stack page draws each format as a riser down a gutter: a dot
  on each writer's box, a ring on each reader's. The public page draws the catalogue's only.
- **S19. Wordmark.** AGORA from the Confu sources: inline SVG in every page's header; on the
  home screen, neon pixels on a truecolor terminal, the block logo on other colour terminals,
  the name as text in plain output. One script, `scripts/wordmark.py`, draws both.
- **S18. Slides.** `agora draw --slides`: title, shape, a sheet per repository, one journey; no
  script; goldens for the fixture and the public deck; `slides.html` on the deploy.
- **E14. Formats on the map.** The configuration's `formats` become `format:ID@V` parts with
  `writes` and `reads` edges in `show`, `map --json`, `check` and the catalogue; `outside`
  names an end that is no crate. Agora's six formats are mapped.

- **E32. Practice.** [Eleven checks](docs/practice.md#practice-command-contract) in
  `agora practice [--json]`, private history and `agora sweep RULE`. Sessions report context
  per request and tool text by kind.
- **E27. Impact.** `agora impact REPO/CRATE [--json]` before a shared change. Ten
  [replays](docs/factory.md#e27--impact-and-dependency-evidence) covered all 52 affected
  packages with no extras. Catalogue v1 keeps qualified public ids beside bare names.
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
