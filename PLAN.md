# Plan

Each step replaces something done by hand today and is used as soon as it lands.

Two lanes run side by side: the screen (what a person sees) and the engine (what Agora knows).
Each lane owns its crates, so the two never edit the same file. The `agora` binary is shared:
each lane adds its own command.

| Lane | Owns |
|---|---|
| Screen | `agora-term`, `agora-layout`, `agora-draw`, the golden files |
| Engine | `agora-json`, `agora-hash`, `agora-model`, `agora-source`, `agora-graph`, `agora-log`, `agora-check` |

## Done

1. **Map.** Model, sources (git, Cargo), graph, stack layout, terminal renderer.
   Commands: `agora`, `agora status`, `agora map`.

- **S1. Screens.** Home, status and map follow the approved design: the Confu wordmark in half
  blocks, counts, headings, a footer bar. The map shows each repository's crate prefix once and
  wraps long names instead of cutting them.
- **E1. JSON.** `agora-json` (layer 0, no dependencies): a strict reader (RFC 8259 and I-JSON),
  compact, pretty and canonical (RFC 8785) writers, typed conversion without macros. On the
  public parsing suite it accepts nothing invalid and never panics; it rejects duplicate names
  on purpose. Two million random numbers read back exactly.
- **E2. Own JSON everywhere.** Every crate moved off serde; `--json` output is unchanged. The only
  outside dependency is lexopt. Clean release build 9 s to 5 s. Adds the `cargo.modules` fact.
- **S2. Show.** `agora show <crate>...`: a part card with kind, repository, layer, depth,
  description, uses and used by, outside crates, modules, release, checks, and how to add a
  missing plate. Close names on a typo.
- **E3. Plates in the configuration.** A `plates` member places a crate on a layer without
  editing its repository; the crate's own plate wins. Stray plates and conflicts are reported.

## Next

Screen lane, in order:

- **S3. Plates on screen.** Cards and the map say where a layer came from (the crate or the
  configuration); a missing plate offers both ways to add one; stray plates and conflicts show
  in status and map. The card's JSON uses agora-json. Singular and plural counts.
- **S4. Draw.** `agora draw [-o file]`: one static HTML file with inline SVG: the stack, then a
  card for every crate, linked both ways. No script: links and `:target` do the clicking.
  Headings in Confu when the configuration names a font file (read at run time, embedded in
  the output, never stored here); otherwise a monospace face. Green phosphor screen. The page
  makes no network requests.

Engine lane, in order:

- **E4. Log.** `agora-hash` (layer 0): SHA-256 written here, tested on the published vectors.
  `agora-log` (layer 4): an append-only JSON Lines file of scans; each entry holds the facts
  added and removed since the last one, and the hash of the previous entry. `agora diff` scans,
  shows what changed since the last entry and appends one. `agora log` lists entries and
  verifies the chain. Only `agora diff` writes, and only to Agora's own state folder.
- **E5. Check.** Rules over the graph as `Check` modules: the layer rule, the house floor,
  licences, descriptions. `agora check`, exit 1 on a failing rule.

## Later

6. **Catalogue.** `catalogue.json` and a public view of public repositories.
7. **Labels.** Plates and descriptions in every mapped crate, added in each repository.
8. **Duplicates.** Duplicate code across repositories.

Reserved: bench (keep-or-revert experiments), foundry (build, sign, release), contract (preview,
grant, receipt, undo for agents), door (agents query the map).

Not now: a full-screen interactive terminal. It needs raw terminal mode, so unsafe code or a
dependency.
