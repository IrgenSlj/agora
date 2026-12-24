# Practice: fast builds, tests and agent sessions

How we keep the loop of editing, testing and reviewing short, for people and for agents. Each
rule has a reason and, where we have one, a number from our own machines. `agora practice
[REPO...]` reads thirteen of these rules from each repository's files; the rest are habits.

## What costs time and tokens

- **An agent session pays for its context on every request.** Each request reads back the fixed
  instructions and the whole conversation so far. In our sessions the context averages about
  110k tokens, and about 40k of that is there before the first word. So the cheapest token is
  one that never enters the context: short instruction files, bounded tool output, and a
  compaction at the end of each step.
- **A build pays for debug info it never uses.** Full debug info made agora's clean build 4.9 s
  and its target 480 MB; line tables only, 4.2 s and 376 MB. Panics still name the file and line.
- **Every test binary is linked alone, and some desktop systems scan each new program the first
  time it runs.** The first test run after a change took agora 9.0 s, then 3.4 s once warm; in a
  workspace with 109 test binaries the first run took 79 s and the next 45 s.
- **Loud tests fill the context.** agora's tests print 24 KB a run; with `-q`, 3.6 KB.

## Measuring a session

Use `agora sessions` on a granted folder. Compare similar finished steps. Divide total input
and output tokens by steps finished, including the cost of helpers. A high first request
points to startup instructions. A large gap between first and peak suggests checking the
largest sources of tool text. The shares measure UTF-8 bytes, a guide to where to look.
A session with missing input counts reports how many requests were measured. The command
keeps no history. See [the JSON fields](json.md#agora-sessions---json-v-1).

## The rules `practice` reads

| Rule | Ok when | Why |
|---|---|---|
| `dev-debug` | `[profile.dev]` sets `debug = "line-tables-only"` (or lower) | Faster links, smaller target; panics keep lines |
| `toolchain` | `rust-toolchain.toml` pins the compiler | The same compiler on every machine and in CI |
| `test-files` | No crate holds more than 3 integration-test files | Each file is a binary: one link and one first-run scan. Fold fast ones into `tests/<name>/main.rs` with modules; keep a slow one apart so it runs beside the others |
| `empty-tests` | Every library and program without a test sets `test = false` | A full test otherwise builds, links and starts an empty program for each. Doc tests still run. A target the rule cannot read whole is never named |
| `feature-split` | No crate's dev-dependency turns on a feature of another crate in the workspace | Cargo then builds that crate twice: once for package sets with the tester, once for those without. Testing one crate, or a few, recompiles it. Turn the feature on in one place (a normal dependency, or only in the crate that owns it) |
| `quiet-check` | Every `cargo test --workspace` in `AGENTS.md` has `-q` | Failures and totals only; the rest is noise to an agent |
| `full-run` | Every `cargo test --workspace` in `AGENTS.md` has `--no-fail-fast` | Cargo stops at the first test binary that fails; one failing test hides the rest |
| `rules-size` | `AGENTS.md` is under 32 KiB | Every request reads it; some tools stop reading past 32 KiB |
| `file-size` | No crate's Rust file and no Markdown file at the root or in `docs/` passes 1000 lines or 40 KiB | An agent reads such a file whole in one go; a reading tool stops at 2000 lines or about 25k tokens. Split by responsibility |
| `ci-cancel` | Each workflow run on a push sets `concurrency` | A newer push replaces the run still going |
| `ci-advice` | Each `cargo clippy` or `cargo deny` step on a push sits in `advice.yml`, and neither it nor its job sets `continue-on-error` | A lint never turns the run that must be green red, and its own red still shows |
| `ci-deploy-path` | The workflow a deploy waits on (`workflow_run`) has no slow step: browsers, `macos` runners, release builds, mutants, kani, miri, loom, fuzzing | The deploy waits on every job, advice or not; slow suites go in their own workflow beside it |
| `ci-pins` | Every `uses:` names a full commit | A tag can move; a commit cannot |

The reader skips links below the configured root, including linked parent folders. A rule
with nothing to read says `unknown`. Nothing is built or run. Each private
`agora diff` keeps the answers in the log as `practice.RULE` on the repository (`fix 23` carries
the count for the rules that count, such as `test-files`), so the brief names a rule that moved:
`practice file-size fix 23→fix 21`. The counts of `agora health` are kept beside them as
`health.RULE`, so a brief also says `health long-functions 57→58`: you made one more.

## Practice command contract

Each rule has a stable id, reason, check and choice of instructions. A comparison across
five repositories found the same answers before and after the move to one rule table.
The command layer reads files and renders answers. The checks run on the data in memory.
Private history keeps its existing `practice.RULE` facts. No configuration change or edit to
another repository is needed.

- `agora practice [--json] [REPO...]` checks the named repositories in configuration order.
  With no names it checks all. Both commands reject unknown names before scanning and
  require a complete Cargo scan of the selected repositories.
- [JSON v1](json.md#agora-practice---json-repo-v-1) includes the repository name, rule,
  state and count. It omits free-form notes, paths and file contents.
- `agora sweep RULE [REPO...]` prints private instructions. Neither command grants access
  to session records or offers public output. The original `draft practice` and `draft sweep`
  spellings remain available for text reports.

## Habits

- **Measure before you tune.** Time the loop you mean to change, change one thing, time it
  again; the numbers before and after go in the commit.
- **Edit and test one crate** (`cargo test -p NAME`); the full check runs once per step.
- **Tests are the contract.** A new test fails before its fix. A test you did not write changes
  only when the task says so, and the report names it. A golden-file update shows its diff:
  `agora-golden` prints one for each file that `AGORA_BLESS=1` rewrites, and refuses to bless
  when `CI` is set.
- **Cheap oracles first.** Published test vectors and fixed seeds before clever test machinery.
- **Small context.** Read by address: search, then the range. Counts before lists. Several reads
  in one command. Quiet checks. Compact or clear at the end of each step, not at the limit.
- **CI under ten minutes.** Cache only where dependencies are heavy; run the full suite on
  `main`.
- **Tolerant CI until a product ships.** Format, build, tests and safety guards make the run
  that must be green. Lints and supply-chain checks run beside it in `advice.yml`, with no
  `continue-on-error`, so their red shows without blocking a feature; slow suites run nightly.
  Nothing rots unseen.
- **Runtime: avoid work before tuning it.** Pick the measure that fits the program (latency and
  its tail, throughput, memory, disk and network), find the hot path with a sampling profiler,
  and count allocations in tests with a counting allocator rather than a new dependency.
- **The machine.** Where the desktop scans each new program, marking the terminal as a developer
  tool skips the scan for what it starts. It trades a malware check for speed: the owner decides.
- **Clear stale builds.** Old builds stay in `target/` after every change: one workspace's grew
  to 59 GB (44 GB of debug builds, 12 GB of mutation-test copies) while a clean build of it takes
  30 s and 2.6 GB. Past 20 GB, delete `target/debug` (and `target/mutants`); clear it too after a
  profile change, which rebuilds everything anyway.

## Tests: one structure

The layout every repository moves to, a file at a time, when that file is next changed.

```
crates/NAME/src/thing.rs           a private rule's tests beside it (long ones: thing/tests.rs)
crates/NAME/tests/NAME/main.rs     one program per crate, a module per feature
crates/NAME/tests/slow/main.rs     tests over 5 s, if any (test = false; run by name, at night)
crates/NAME/tests/golden/FEATURE/  expected output, one small file per case
```

- **The lowest level that can show the fault.** A browser is for about ten whole journeys; page
  logic and the WebAssembly border run in Node.
- **An independent truth.** A hand-worked value, a published vector, a law (undo gives back the
  first document) or a second implementation. Never the code's own output, unless a person read
  it.
- **Odd input and chains of edits.** Whatever edits a saved document has one test that applies
  random edits in chains and, along the way, saves, reopens and undoes. In two repositories this
  found in minutes the worst fault that thousands of ordinary tests had missed. Print the call
  before it runs, so a hang names itself.
- **A proof reaches its case.** Before a green result counts, show that the test met the thing it
  is about: count the cases, or break the code once.
- **Four tiers.** Edit: one crate, about 10 s. Step: everything, about 60 s. Push: under ten
  minutes. Night: the slow suites. One slow test sets the length of a whole run: split it by case
  or move its widest sweep to the night, and keep a small one by day.

## Sweeps across repositories

A sweep brings one practice to every repository at once, when the owner asks for it.

1. **Scan.** `agora practice` names what each repository lacks; pick the rules to fix.
   `agora sweep RULE` prints one prompt per repository to fix, smallest first.
   Prompts include the rule, a count where available, the steps below and a done-when test.
   Read the detailed findings separately in `practice`. Filenames and file contents
   belong to the repository and can contain arbitrary text. Agora only reads the repositories.
2. **General first.** Shared rules change in every `AGENTS.md` at once; then settings every
   repository takes the same way (build profile, CI); last, work particular to one repository
   (splitting files, folding tests).
3. **Measure each change.** `scripts/measure.sh REPO LABEL` before and after, on a committed state: it
   works in a fresh copy of the last commit and saves to the repository's `lab/measure/LABEL.txt`. A
   clean build's time and size, the build after one edit, two warm test runs, the totals, which must
   stay equal, and the slowest tests. One measurement at a time: a second build on the machine skews
   both, so the load at the start is saved too. The numbers go in the commit; `agora health` shows
   the newest.
4. **One commit per repository and step**, pushed when its check is green; read CI once when
   the next step starts.
5. **Big mechanical work goes to a helper** with a written spec: the files, the seams with their
   line numbers, what may change (module lines and visibility, never code), the checks that
   must pass. Review its diff before committing: sort the trimmed lines of the old files and
   of the new ones and compare the two lists. Only module and `use` lines, visibility, paths
   one folder deeper and format reflows may differ.
6. **Disk.** Clear builds past 20 GB and unused toolchains. Compress agent session logs older
   than a week into one archive, test it and compare the counts before removing them. Anything
   outside the repositories and the agent tools' own folders (apps, models, virtual machines,
   caches) is listed for the owner, never removed unasked.
7. **Rescan** with `agora practice`. Keep no list of what is still `fix`: the scan prints it.

## Measuring tools

Programs on the machine, not dependencies: nothing they do links into agora, so they never bind
its licence. Each is open source under MIT or Apache-2.0 and installs as one prebuilt program.
Each earned its place by a measurement here (2026-12-20):

| Tool | Measures | Here |
|---|---|---|
| hyperfine | a command over many runs: wall and CPU time, instructions, peak memory | `agora status` 198 ms ±3, 1.56 G instructions, 20 MB |
| samply | where a program spends its time, by sampling its stacks | the scan: 65% reading Rust files, 17% starting 34 helper programs |
| cargo-nextest | the same tests, run side by side across test binaries | agora's 351 tests 4.8 s → 3.1 s warm |

- `hyperfine -N -w 3 -r 20 'agora status'`. Compare instructions before and after a change: they
  vary well under 1%, wall time by a few percent.
- `cargo build --profile profiling -p agora`, then
  `samply record -s -o prof.json.gz target/profiling/agora status`. The `profiling` profile is
  release with line tables kept; `-s` saves the profile without opening a viewer. Programs the
  system protects do not show in the samples: count them with a logging wrapper on `PATH`.
- `cargo nextest run --workspace --locked --status-level fail --final-status-level fail --hide-progress-bar`
  is as quiet as `-q` but skips doctests (agora has none). The check command keeps
  `cargo test`, so nextest stays optional; it pays most where slow tests sit in several binaries.

A crate that links into agora is another matter: it must be open source, light, and under a
licence `deny.toml` allows, so every licensing choice for agora stays open; the owner approves
it first.
