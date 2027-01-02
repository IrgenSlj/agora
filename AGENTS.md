# Agora: agent instructions

## Shared rules

The same in every one of the owner's repositories; change them everywhere at once. They are
defaults: break one when it clearly costs more than it saves, and say why in your report. The owner
leads; their word beats these rules and any tool default.

- **Work.** One step at a time, each with a done-when test that passes before the step counts.
  Commit to `main` and push each green step, then go on: read CI once when the next step starts,
  never wait on it. No versions, tags or releases unless the owner asks. Work on through the plan
  alone; stop when a talk with the owner would serve better than a guess. Before you ask, do all
  that does not hang on the answer; then ask everything at once.
- **Context.** Compact or clear between steps, with the next step as the hand-off; split a step
  that outgrows that. Read by address (search, then the range). Keep output small: quiet checks
  (`-q`), counts before lists, several reads in one command.
- **Files.** A hand-written file stays under 1,000 lines and 40 KB (about 10k tokens), so an agent
  reads it whole in one go. Split one that has grown past that, by responsibility, when you next
  change it; data and generated files are exempt.
- **Tests.** Tests are the contract. A new test fails before its fix. A test you did not write
  changes only when the task says so, and the report names it. A golden-file update shows its
  diff. After a second red run in a row, find the cause before you run again.
- **Feedback.** In a test session, write the owner's comments down and fix only what stops the test.
  Then sort them: those about one place become one step, and its module is named before any code.
  Over a round, five numbers may not grow: files over 1,000 lines, functions over 100, the share of
  code in them, copied lines, uses against the module order. A round ends with one clean-up, only of
  files it touched. A comment made twice becomes a check.
- **CI.** Until a product ships, a red run means broken: format, build or tests failed. Lints,
  supply-chain checks and slow suites (mutation, model checking, browsers, phones, release builds)
  run as advice or nightly; fix what they find when you next touch that code.
- **Speed.** Measure before you tune; the numbers before and after go in the commit. Edit and
  test one crate; the full check runs once per step. What takes over 30 seconds runs in the
  background while you go on with the next part.
- **Numbers.** A number told to the owner comes from a saved result (a file, a commit, a CI run),
  never from memory; without one, say that it is an estimate.
- **Effort.** High for faults, design and what is costly to reverse. Medium is on trial for planned
  steps with a clear test (from 2027-01-02, ten steps). One level up only to retry a verified failure.
- **Thinking.** Research before a choice that is costly to reverse, reusing local notes first. A
  light critique when a design is set; the full loop for core decisions.
- **Helpers.** A precise spec and the cheapest model that can do it. Short answers come back
  inline, long results in files. Their worktrees stay git-ignored.
- **Own code.** We write our own. Copied code and new dependencies are rare exceptions that the
  owner approves first: name the need and what writing it ourselves would cost.
- **Safety.** No secrets, keys, personal data or private paths in tracked files or tests. Name the
  owner by role; their name appears only in licence notices.
- **Commits.** In the owner's name alone: no AI co-author line, no AI mention.
- **Words.** Plain English, short sentences; define a term on first use.
- **This file.** The one source for every agent tool; a tool's own file only imports it and adds
  tool-only lines. Keep it under 32 KiB, where some tools stop reading.

## This repository

Agora is one Rust workspace: a command-line tool that maps, checks and draws Rust workspaces
across repositories. It only reads the repositories it maps.

**Check command:** `cargo fmt --all --check && cargo clippy --workspace --all-targets --locked -- -D warnings && cargo test --workspace --locked -q --no-fail-fast`

**While editing:** `cargo test -p CRATE -q` for one crate; `cargo test -p agora -q --test cli NAME`
for one command-line test. `AGORA_BLESS=1` before either rewrites its golden files and prints the
diff. `cargo run -q -p agora -- COMMAND` tries a change without installing it.

## Shape (see `docs/architecture.md`)
- One spine: sources → facts → log → graph → checks → views → commands. A new feature is a
  module at one stage. Dependencies point down the layers only (the `layer` in each crate's
  `[package.metadata.agora]`).
- The session side (agent sessions, check times, CI runs) leaves the spine after the sources:
  read only when a command asks, never a fact, never logged. Its sums go in `agora-work`, its
  text in `agora-term`.
- A new crate only when its dependencies differ or another repository could reuse it; otherwise a
  module inside the stage's crate.
- Sources and checks are traits (`Source`, `Check`), each registered in one plain list. Views and
  commands are plain functions; each command is one row of the table in
  `crates/agora/src/main.rs`.
- The vocabulary (kinds, layers, glyphs) is data in `vocab.json`, not code.

## House rules
- A session starts with `agora diff > /dev/null && agora brief agora --advance` (the session
  hook runs it): a scan, then what changed since the last brief. If the scan fails, the brief
  is not current.
- Open `PLAN.md` at `## Next`, pick one lane and read only its linked contract. Prefer
  `show REPO/CRATE` and `find WORD` to a whole map. Keep labs, agent records and handoffs
  private. Outside proposals follow `CONTRIBUTING.md`.
- Reinstall after a step that changes the tool: `cargo install --path crates/agora --locked`.
- Keep each crate's plate true (`[package.metadata.agora]`: description, layer, kind) when its
  purpose changes. Agora computes the rest; never hand-keep a list it can compute.
- Allowed dependency today: lexopt. A new one must be open source, light and under a licence
  `deny.toml` allows. Measuring tools that never link in are fine: `docs/practice.md`.
- Libraries return their own hand-written error enum; panics only on broken invariants.
- Pure logic below, I/O at the edge. Tests beside the code; golden files for output.
- Build, test and session habits: `docs/practice.md`. `agora practice` reads thirteen of them
  in every repository.
- No other companies' brand names in code or docs.
