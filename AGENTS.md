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
- Security first: no secrets, keys, personal data or private paths in tracked files or tests.
- No avoidable dependency. Allowed today: serde, serde_json, lexopt. Name any new one and why.
- Libraries return their own hand-written error enum; panics only on broken invariants.
- Pure logic below, I/O at the edge. Tests beside the code; golden files for output.
- No other companies' brand names in code or docs. No copied code.
- Plain English in docs and messages; short sentences.
