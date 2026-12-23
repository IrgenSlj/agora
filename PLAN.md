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

**Running.** The hook trial, 12-22 to 12-29: sessions here, in Confustudio and in Ludwig, and in
JuneAI since 12-23, start with `agora diff` and `agora brief REPO --advance`, then report whether
the brief helped. By 12-23 the hook had run 13 times and always had something to say, while
the three products' sessions had typed an Agora command 3 times. What reaches an agent is the
brief, so better words there come before new commands for agents.

### Engine lane, in order

E40, E41 and E42 come from the review of 2026-12-23: the faults were reproduced, the sizes
measured, and each line of the health page was first counted by hand in four repositories.

1. **E42. One health page per repository** (gear 2; the owner's first pick). `agora health REPO`
   answers "what would a careful reviewer look at first?" on one screen, worst first:
   - *from the source, each time:* public items no product code uses; functions over 100 lines;
     checks that run in debug builds only; tests by place, test programs, tests over 80 lines;
     files near the size limit; broken links between tracked pages; plan rows without a "done
     when";
   - *from the last saved results, with their age:* the slowest tests, the rebuild time after one
     edit, the last full run and the last CI run on all systems. Agora runs nothing in the
     repository: `scripts/measure.sh` saves them;
   - *disk:* the size of `target/` and of the private lab.

   It repeats no other command: `practice` judges settings and `sweep` writes the prompt to fix
   them, `check` judges structure, `speed` shows days, `dupes` shows copies. Health gives one line
   for each, with the command to type. *Done when* it finds, in the four repositories at the
   review's commits, what the review found by hand; each line names a file and a line; and its two
   worst lines stand in the brief, which is what an agent reads. A new module per source
   (`agora-check` for the counts, `agora-work` for the results), nothing in `main.rs` but its row.
2. **E40. One way to start Git** (gear 3). Five modules start Git; only `privacy` clears the
   variables a Git hook sets. *Fault 1:* inside a Git hook, `agora diff` reads the hook's
   repository in place of each mapped one. It logged branch and head as removed and a foreign
   address as added, from a scan that called itself complete. *Fault 2:* `agora status` starts
   the program a mapped repository's own Git settings name (`core.fsmonitor`). *Done when* one
   function in `agora-source` starts Git, clears those variables and turns such settings off; a
   folder with `.git` that Git does not take for a work tree is an error; and a test for each
   fault failed first.
3. **E41. History without line numbers** (gear 3). Every edit moves the line of each public item
   below it. Of the text the log stored for 181 changed item lists, 83% was line numbers (650 KB
   against 110), and 42 of the lists had no other change. The log is 3.6 MB after 38 entries, and
   each `brief` and `diff` opens it (0.18 s). *Done when* a commit that only moves code adds no
   item change, old entries still verify, `find` keeps its lines (it reads the live scan), and the
   commit gives the size per entry before and after.
4. **E38. Commands only read and print** (gear 2; the owner, 2026-12-22, for the session side).
   Sums go to a crate on layer 3, text to `agora-term`, and session readings never enter a log;
   the contract is [the session side](docs/architecture.md#the-session-side). `speed` and
   `practice` have moved. Open, each when next changed: `sessions`, `spend`, `sweep`, `touched`,
   and by the same rule `brief` (850 lines) and `impact` (781). Before another command arrives,
   the JSON of `status` and `map` leaves `main.rs`, which is at 958 of 1,000 lines.

### Screen lane

**Paused** (the owner, 2026-12-23): the owner is adjusting the drawings, so no step here or in
the sketches `anatomy`, `templates` and S22 starts before their word.

The neon theme and both audiences carry through every new view. Project public data before
computing geometry. See [the presentation trial](docs/presentations.md#acceptance-trial).

- **S20. Architecture diagrams** (gear 2, after the screen trial). Provider and consumer paths
  in two dimensions; cycles kept, upward uses marked; selection shared with the cube. *Done
  when* a diamond, a cycle and a hidden neighbour pass [the view spec](docs/presentations.md).

## Sketches to pick from

Proposals, each one session at gear 1. The owner picks; nothing here is promised.

| Sketch | Question | Test | Drop when |
|---|---|---|---|
| `behind` (waits: no mapped repository depends on another yet) | Which Git dependencies between mapped repositories point at an old commit? | A fixture first, then the first shared crate | No crate is shared |
| `anatomy` (S23; locked until the owner's comments) | Can one drawing explain an agent program, its parts and one request passing through them? Three drafts of one plant: factory, tower, line | A person who has not seen the code can say what the agent was allowed to do, what it chose and what left the machine | The cube with one lit path, or a flat drawing, explains it as well |
| `templates` (S25, after the comments on S23) | Can any agent make a drawing at our quality for its own project? A template holds the layout; the agent fills a small plan by a one-page guide; code checks the plan against the map | An agent that has not seen S23 draws three repositories; the owner would show two of them, after at most three rounds each | Each project needs new layout code |

## Later

Grouped by whom it serves. Each starts when a step needs it; the written contracts stay in
`docs/factory.md`.

**The agents that build**
- **E39. Readers and notes** (gear 2): a position per reader and notes for the next one. The hook
  trial decides whether it comes first.
- **E29. Inbox** (gear 1): tasks and decisions from explicit events; no stale approvals.
- **E16. Experiments** (gear 1): a change to how agents work is a commit to the rules file;
  Agora compares the periods before and after on one metric (tokens per green step, red pushes,
  steps per active hour), with the spread, never one ratio. It reruns nothing.
- **Practice follow-up**, when the owner asks for a sweep: `agora practice` has the counts. In
  Confustudio wait for the ledger batches, because the rows name test files. Compare tokens per
  finished step on similar work; the goal is to halve them.

**Several repositories at once**
- **E43. The first shared crate: saving a file whole** (gear 1). Four repositories hold at least ten
  own functions that write a file beside its place and rename it. They differ in what they forget:
  the file's rights, a link at the name, the folder's own sync. *Test:* one list of cases that all
  must pass; then judge whether one small crate serves all four better than ten functions. It
  would also be the first use of `behind`.
- **One standard for the owner's saved files**, and one folder of sample files (good, cut off,
  newer, hostile) that every reader runs. The products build it; Agora keeps the list.
- **E28. Reuse** (gear 2): share, merge, approved copy or separation, each with a reason; the
  scanner never writes a target project.
- **E30. Other languages** (gear 1): one non-Rust reader of a Rust-written format.
- **Prompts for the other repositories**, one each, sent together and only on the owner's word:
  1. *Labels.* Formats remain (E14): Agora's six are in the configuration, the other repositories'
     22 follow. A crate that spans layers takes its highest part's layer.
  2. *Checks there.* `agora check` in each repository's CI. Until then the daily job here checks
     every repository it draws.
  3. *CI on the map.* Runs, durations and failures become facts.
  4. *Gears there*, once the owner approves the rule here.
  5. *The sketching app's pad.* An Agora sheet as an underlay to draw over.
  6. *Shared rules on top.* A rewrite that says what Agora does for every repository, and how they
     pass messages through it (the owner, 2026-12-19).

**People outside, before a first release**
- **Untrusted repositories.** After E40, `cargo metadata` still follows the mapped folder's
  toolchain file, and one with an absolute path starts the program it names (reproduced
  2026-12-23). Until that is closed, [the security note](SECURITY.md) says: map what you trust.
- **E24. Ideas intake** (gear 2): proposals by [the written policy](CONTRIBUTING.md), text
  only, selected and specified by a maintainer, built from scratch.
- **Shared views.** The [audience matrix](docs/presentations.md) governs every drawing. The
  hosted preview publishes a structural page only; detail and watch updates need opt-in.
- **CI, loose for now.** A push runs the check on Linux and Windows plus `deny`; macOS runs on pull
  requests, weekly and by hand. The first outside contributor or public release puts every system
  on every push; a weekly run red twice in a row moves that system back to every push.

**Speed**, only when 200 ms per command starts to matter: two thirds of the scan's own time lexes
every Rust file again, so keep each file's items by size and change time; and one
`git status --porcelain=v2 --branch` answers four of the six git calls per repository.

**Drawings** (paused with the screen lane)
- **S22. One camera** (gear 1). The cube's four fixed views become one camera in `agora-layout`,
  with today's views as its presets. The same Rust draws stills and, compiled for the browser,
  lets a visitor orbit, pan and zoom. Blocks on a floor are drawn in an order found from their
  footprints, because a centre-depth order fails for boxes of different sizes. *Done when* a
  verdict gives the module's size and the time per frame on a desktop and a phone.
- **Drawing sheets**, each a gear-1 sketch first: a plan per layer; a metric city (private
  only); a filmstrip of the log; bundled cross-repository edges; the matrix as a sheet.

Reserved names, each started only when a step needs it: bench (past steps rerun under two
settings), foundry (build, sign, release), contract (preview, grant, receipt, undo for agents),
door (agents query the map), steer (messages to running sessions), teams, blueprints (the best
version of a module that matured across repositories, for agents to read and extend).

## Known limits

| Limit | Fix |
|---|---|
| The map uses declared normal and build dependencies, path and Git | Resolved registry, feature and target graphs need their own step |
| The item map indexes written `pub` declarations under `src/` | Reachability needs module, re-export, macro and configuration analysis |
| One brief position per repository, not per reader | [E39 readers](docs/factory.md#e39--readers-and-notes), when two sessions share a repository |
| Every open replays the whole log, about 50 ms per MB | E41 first; a checkpoint when a brief takes over half a second |
| Live map commands rescan the collection | Refresh by Git tree hashes, when the count of repositories makes it matter |
| `--spend` rereads every granted record on each run | Read only newer records, if it matters in use |
| Spend counts reads and edits, not tokens | If a need is named |
| No page shows the public history on the `watch` branch | If a need is named |
| No kind fits a crate built to run in a web page | Add one to `vocab.json`, with its meaning |

Not now: a full-screen interactive terminal. It needs raw terminal mode, so unsafe code or a
dependency.

## Done

What is built is in [the architecture](docs/architecture.md) and [the commands](docs/commands.md);
Git holds each step's detail. Here only what a new step could trip over.

- **Tried without gain.** S14: twelve helper runs found every caller of a changed crate with one
  name search, with or without the view text, so the view spec stays a hidden draft (S13). E25, a
  drift check on the shared rules: they never differed for longer than 50 minutes. E15, gears on
  the map: no crate is at gear 2.
- **S24, tool cards on a small model** (kept): better words, one rule and code that finds the day
  took one local model from 30 to 48 right answers of 60. The bench is a private skill now.
- **The `stale` rule** named 8 of 65 crates, 5 of them rightly.
- **Built, by id.** Map and screens: S1 to S10, S12, S16 to S19, S21. Log and history: E4, E9, E37.
  Checks, privacy and identity: E5, E17 to E21, E23, E26. Catalogue, items and duplicates: E6 to
  E8. JSON: E1, E2, E10. Sessions and practice: E11 to E13, E32 to E36. Brief: E22. Impact: E27.
  Formats: E14. Command table: E31. Drawings: S15, S18.
