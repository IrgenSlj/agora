# Practice: fast builds, tests and agent sessions

How we keep the loop of editing, testing and reviewing short, for people and for agents. Each
rule has a reason and, where we have one, a number from our own machines. `agora draft practice
[REPO...]` reads seven of these rules from each repository's files; the rest are habits.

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

## The rules `draft practice` reads

| Rule | Ok when | Why |
|---|---|---|
| `dev-debug` | `[profile.dev]` sets `debug = "line-tables-only"` (or lower) | Faster links, smaller target; panics keep lines |
| `toolchain` | `rust-toolchain.toml` pins the compiler | The same compiler on every machine and in CI |
| `test-files` | No crate holds more than 3 integration-test files | Each file is a binary: one link and one first-run scan. Fold fast ones into `tests/<name>/main.rs` with modules; keep a slow one apart so it runs beside the others |
| `quiet-check` | Every `cargo test --workspace` in `AGENTS.md` has `-q` | Failures and totals only; the rest is noise to an agent |
| `rules-size` | `AGENTS.md` is under 32 KiB | Every request reads it; some tools stop reading past 32 KiB |
| `ci-cancel` | Each workflow run on a push sets `concurrency` | A newer push replaces the run still going |
| `ci-pins` | Every `uses:` names a full commit | A tag can move; a commit cannot |

A rule with nothing to read says `unknown`, never `ok`. Nothing is built or run.

## Habits

- **Measure before you tune.** Time the loop you mean to change, change one thing, time it
  again; the numbers before and after go in the commit.
- **Edit and test one crate** (`cargo test -p NAME`); the full check runs once per step.
- **Tests are the contract.** A new test fails before its fix. A test you did not write changes
  only when the task says so, and the report names it. A golden-file update shows its diff.
- **Cheap oracles first.** Published test vectors and fixed seeds before clever test machinery.
- **Small context.** Read by address: search, then the range. Counts before lists. Several reads
  in one command. Quiet checks. Compact or clear at the end of each step, not at the limit.
- **CI under ten minutes.** Cache only where dependencies are heavy; run the full suite on
  `main`.
- **Runtime: avoid work before tuning it.** Pick the measure that fits the program (latency and
  its tail, throughput, memory, disk and network), find the hot path with a sampling profiler,
  and count allocations in tests with a counting allocator rather than a new dependency.
- **The machine.** Where the desktop scans each new program, marking the terminal as a developer
  tool skips the scan for what it starts. It trades a malware check for speed: the owner decides.
