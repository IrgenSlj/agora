# Plan

Agora is a tool for developing several repositories at once with coding agents, across many
sessions. It is built here for the owner's own repositories first, then given to the community
as open source, so others can run their own practice the same way.

This is a building phase: exploring and joining features comes first. A step is used as soon as
it lands.

Agora is the operations layer of a code factory. People are the principals: they brief the
agents and guide the work each repository needs; agents do it. Agora runs in modes the user
turns on: watch (built), brief (next) and steer (later). The user's style and changing
expectations live in one place here, not repeated in every session. Agora computes structure;
agents keep meaning. `docs/architecture.md` sets out the modes, that split and the view rules.

## How a step goes

**The loop.** Sketch an idea, test it, then adopt it or drop it. Sketches are cheap and may run
at any time, beside the queue; at most three run at once, and a new one waits for a verdict.
Research and a short critique come before a choice that is costly to reverse, and again
whenever a sketch surprises.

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
code compiles. The owner's direction (2026-12-19): engineering here first, starting with the new
look in the deployed views and the features below; what counts as private in the views is asked
again once they mature (Later, Shared views).

The factory loop the engine lane builds, one piece per step: an idea or an outside contribution,
a report made with no model (E24), a brief (E22), an agent's work in a worktree, the inbox (a
sketch), the owner's approval, then a commit that credits the author. Agora runs no model in it;
agents spend tokens only after a report passes.

Screen lane:
- **S17. Theme** (gear 2, then 3). The owner approved the look on 2026-12-19: a dark mode on warm
  ink with neon signals, and a bright mode on the cube's paper with the same hues deeper.
  `theme.json` sits beside `vocab.json` as data: six hues, per mode a ground, signal colours and
  data colours, the roles (accent, ok, warn, fail, agent, person), and the repository colours in
  a fixed order that passes the colour-blindness check in both modes. `agora-term` maps the roles
  to the 16 terminal colours, so screens follow the user's own terminal theme in either mode;
  `NO_COLOR` and pipes stay plain. `draw` pages carry both modes as CSS variables and follow the
  reader's system setting, still with no script. The green written in `Tone::rgb` and
  `const CSS` goes. *Done when* no colour is written outside `theme.json`, a golden per mode pins
  one `draw` page, the terminal tests pin roles rather than values, and the preview deploys both
  modes.
- **S19. Wordmark** (gear 2, then 3, after S17). AGORA in two layers: solid letters, and a curved
  outline on top in neon, each outline in the next letter's colour; SOFTWARE FACTORY below. In
  the terminal on the home screen, with truecolor only (a cell's background draws the solid, its
  foreground the outline); in every `draw` page's header, embedded, with no network request. The
  typeface is the owner's own, under the SIL Open Font License, which travels with it. *Done
  when* the home screen's golden shows it, plain output gives the name as text, and a page with
  it makes no request.
- **S11. Axonometric sketch** (gear 1, the first trial of the gears). Question: can a reader see
  an upward dependency, and which repository leans on which, faster than in the stack view?
  Draft 7 fills the screen with its controls around it; a click pins a crate's files and items;
  it has both modes. *Done when* the owner gives the verdict. Up means S15.
- **S15. Cube in draw** (gear 2, then 3, after S11 is up and S17).
  `agora draw --cube [--view SPEC]`, rewritten from the sketch: layout and names in Rust from the
  spec, the viewer as `docs/architecture.md` describes it under Views, with the theme's variables
  and a mode toggle in its small script, a golden for the fixture cube, and a test that
  `--public --cube` holds catalogue crates only. Gate B writes the layer and the page shape down;
  gear 3 adds `docs/cube.md`, the viewer's contract.
- **S18. Slides in draw** (gear 2, after the slides sketch is up and S17). `agora draw --slides`:
  a title, the shape of every repository by layer, then one slide per repository, in both modes.
  *Done when* a golden pins the fixture's slides and `--public --slides` holds catalogue crates
  only.
- **S12. Formats on screen** (gear 3, after E14). Formats drawn as services that run through
  the floors, from the writer to its readers, in `draw` and `show`.
- **S14. Brief trial** (gear 1). Question: does the view text help an agent make the right edit for
  fewer tokens? Three tasks that cross crates, where searching for a word does not find the
  place; each run twice with the text and twice without. Score whether the edit was right (the
  check command and the task's own test) and the tokens read before it. Twelve runs point a
  direction and prove nothing. *Done when* the verdict is written; up turns S13 into
  `agora map --view` (gear 3), no gain drops the text and keeps the drawing.

Engine lane:
- **E23. Privacy check** (gear 3). The owner's standard (2026-12-19), the same for every user:
  what is private stays on the machine. `agora check` gains `privacy`, over each mapped
  repository's tracked files: the user's home path, the user's Git email, text shaped like a key
  (the patterns are data in `vocab.json`), key files and `.env` files, and anything inside the
  private folders the configuration names, which must also be ignored by Git. A finding gives the
  file, the line and the kind, never the text it matched, so the output is safe in public CI. The
  `git` source reads; the check judges. A sketch scan of the five mapped repositories found
  nothing and caught all six kinds planted in a throwaway repository. *Done when* a fixture with
  one planted leak of each kind gives one finding each, a clean fixture gives none, and no
  finding's text holds a planted value.
  Its rules (path patterns and text shapes, as data) are written so the intake report (E24)
  reuses them.
- **E22. Brief** (gear 1), the first step of brief mode. Question: can one command start every
  session with only what changed for it? `agora brief <repo>`: what changed in the mapped
  repositories since this session's last visit (its own position in the log, which also ends
  `diff` seeing only the last scan by anyone), the shared rules if they changed, and the notes
  left for it. At most about 1,500 characters; nothing when nothing changed. Run by the agent
  tool's session-start hook in this repository for a few days. *Done when* the verdict is
  written: up when the owner stops repeating the style and the brief stays under its cap; drop
  when sessions ignore it or it grows into an overview. Open: a position per session or per
  repository, since a session has no stable name across tools.
  *Running since 2026-12-19:* the sketch keeps one position per repository, shows each crate's
  items, modules, uses and lines that changed (most first, cut to fit), and runs from this
  repository's start hook. Notes are left with `--note REPO|all TEXT`.
  The brief is how the factory loop reaches a session: notes now, later a re-applied
  contribution or a delegation prompt.
- **E24. Intake** (gear 1, then 2). The owner's contribution practice (2026-12-19), built in with
  modes for other practices: each repository names its mode in the configuration, one of
  `closed`, `ideas`, `intake`, `vouched` or `open`. In `intake`, a contributor's branch is fetched
  as data, never built or run, and a report judges it with no model, from E23's rules and the git
  and Cargo sources: size, crates and layers touched, new dependencies, build scripts, `unsafe`,
  CI and agent instruction files, sign-off. A pass becomes a brief: an agent re-applies it in a
  sandbox with no secrets, the owner approves, and the commit credits the author (how is the
  owner's choice). The repository host's side (pull requests from collaborators only, an issue
  form, a short note on how to contribute) changes only with the owner's yes. *Done when* two
  planted contributions give the expected result: the clean one passes, the risky one is held
  with each risk named. Drop when a contribution is easier to review as a plain pull request.
- **E25. Prompts** (gear 1). Question: does a shared, versioned set of delegation prompts make
  sessions cheaper or better? For example: plan a feature into numbered tasks, simplify a diff,
  split work into reviewable commits, hand off to another agent, review a branch as an
  adversary. They are files, as data: Agora lists those in the repository and in folders the
  user granted, keeps each version's hash, lets a brief name the one a task needs, and counts
  from the session records which ran. It never runs a model. *Done when* the verdict is
  written; up hands the before-and-after comparison to E16.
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
| `impact` | Before an edit, who leans on this item, in every repository? | Ten public items from past breaking changes: does the list name the crates that had to change? | A plain text search names them as well |
| `reuse` | Can Agora say "you already wrote this" while an agent writes? `dupes` on one uncommitted file against every repository | The known copies, replayed as new files: found within a second, few false alarms | More than one alarm in three is boilerplate |
| `rules` | Do the shared rules differ between repositories? Compare the section on top of every `AGENTS.md` | Run on the mapped repositories: each real difference found, none invented | They never drift |
| `stale` | Is a crate's stated meaning out of date? A plate is stale when its crate's code has changed since the plate was last touched; Git answers it | Run on the mapped repositories: a person agrees with each plate it names | One plate in three that it names is still right |
| `behind` | Which Git dependencies between mapped repositories point at an old commit? | A fixture first, then the first shared crate | No crate is shared |
| `efficiency` (running) | Where do agents and people lose time in each repository (check, tests, builds, waiting on CI), and which small central change saves the most? Read from session records and CI, running nothing | It finds what was measured by hand: a check that grew from about 24 s to about 200 s, and the test programs that take most of it | The records are too thin to time a check, or the suggestions are obvious |
| `inbox` | What is each session doing, in every repository: working, blocked on the person, or done? Read only, from the session records and the terminal's status where it offers one | A week of the owner's sessions: each blocked session shows within a minute, none missed | The owner notices blocked sessions as fast without it |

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
bundled along repository and crate; the dependency matrix as a sheet, from S10's layout. Then
2D architecture diagrams and flow charts, for presentations, analysis and documentation.

**Shared views.** Each view says where its data came from: public code, or local records such as
session logs. Sharing or exporting a view with local data is refused unless asked, and names the
local part. The owner uses the views privately for now; what counts as private is asked again
once the views mature (owner, 2026-12-19).

Other repositories: collected here and sent together later, one prompt per repository. Add to
this list as more turn up; nothing goes out before the owner says so.

3. **Labels.** Layers and descriptions are in every mapped crate's `Cargo.toml`; formats remain.
   A crate that spans layers takes the layer of its highest part and splits only when a named
   need arises. A repository with no crates needs a place for its meaning: a small file at its
   root or a section of `AGENTS.md`, the owner's choice.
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
   agent. This repository's file is already so. Once the steps in Next are done, the shared rules
   are rewritten to say what Agora does for every repository and how repositories pass messages
   through it (owner, 2026-12-19).

**CI, loose for now.** A push runs the local check's twin on Linux and Windows plus `deny`;
macOS runs on pull requests, weekly and by hand. Tighten when a trigger fires: the first outside
contributor or public release puts every system on every push and makes all checks required; a
weekly run red twice in a row moves that system back to every push.

Reserved: bench (keep-or-revert experiments: the same past steps rerun under two settings,
graded by the check command and each step's test, measured by E11; small, five steps by two
settings by two runs, so it points a direction and proves nothing; it shows pass rate against
tokens, never one ratio), foundry (build, sign, release), contract (preview,
grant, receipt, undo for agents), door (agents query the map; begun by E10), steer (messages to running sessions, through an
agent tool's push channel or a protocol's resource subscription, once one is stable), teams (many people and their agents: see, filter,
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
| `agora diff` compares with the last scan by anyone, so a second session that starts sees no change | E22: a position per session |
| Every command rescans every repository: about 0.4 s for five | Refresh by Git tree hashes (`docs/architecture.md`), when the count of repositories makes it matter |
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
- **S10. Matrix.** `agora map --matrix`: crates in layer order on both axes, a user after what
  it uses within a layer, one character per use; a use that points up a layer lands above the
  diagonal in the warning colour. 61 crates fit 80 columns; past that, a matrix of repositories,
  then one per repository.
