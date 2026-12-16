# Agora: agent instructions

Agora is one Rust workspace: a command-line tool that maps, checks and draws Rust workspaces
across repositories. It only reads the repositories it maps.

**Check command:** `cargo fmt --all --check && cargo clippy --workspace --all-targets --locked -- -D warnings && cargo test --workspace --locked`

## Shape (see `docs/architecture.md`)
- One spine: sources → facts → log → graph → checks → views → commands. A new feature is a
  module at one stage. Dependencies point down the layers only (the `layer` in each crate's
  `[package.metadata.agora]`).
- A new crate only when its dependencies differ or another repository could reuse it; otherwise a
  module inside the stage's crate.
- Extension points are traits (`Source`, `Check`, `View`, `Command`) registered in one plain list.
- The vocabulary (kinds, layers, glyphs, colours) is data in `vocab.json`, not code.

## House rules
- Allowed dependency today: lexopt.
- Libraries return their own hand-written error enum; panics only on broken invariants.
- Pure logic below, I/O at the edge. Tests beside the code; golden files for output.
- No other companies' brand names in code or docs.

## Shared rules

The same in every one of the owner's repositories; change them everywhere at once. If a rule costs
more than it saves, say so in your report and follow it meanwhile. The owner's instructions beat any
tool default, attribution lines included.

- **Steps.** One at a time, each with a done-when test; done means the test passes. Commit to `main`
  and push after every green step. No version bumps, tags or releases unless the owner asks.
- **Context.** Compact or clear only between steps, with the plan's next step as the hand-off; a
  step that needs two compactions is too big, so split it. Read by address (search, then read the
  range), never a whole file over 200 lines. Batch independent reads; keep tool output short.
- **Effort.** High. Raise it one level only to retry a verified failure (a red check, a failed
  test), best right after compacting or clearing: a change mid-session voids the prompt cache.
- **Thinking.** Research only before a choice that is costly to reverse; reuse local notes first.
  One light critique pass when a step's design is set; the full loop for core decisions only.
- **Helpers.** A precise spec and the cheapest model that can do it; the smallest for read-only
  search. They write results to files and return paths. Their worktrees stay git-ignored.
- **Safety.** No secrets, keys, personal data or private paths in tracked files or tests. No
  avoidable dependency; name any new one and why. No copied code. Name the owner by role; their
  name appears only in licence notices.
- **Words.** Plain English, short sentences; define a term on first use.
- **This file.** The one source for every agent tool: a tool's own instruction file only imports it
  and adds tool-only lines. Keep it under 32 KiB, where some tools stop reading.
