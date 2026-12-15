# Plan

Each step replaces something done by hand today and is used as soon as it lands.

Two lanes run side by side: the screen (what a person sees) and the engine (what Agora knows).
Each lane owns its crates, so the two never edit the same file. The `agora` binary is shared:
each lane adds its own command.

| Lane | Owns |
|---|---|
| Screen | `agora-term`, `agora-layout`, `agora-draw`, the golden files |
| Engine | `agora-json`, `agora-model`, `agora-source`, `agora-graph`, `agora-log`, `agora-check` |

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

## Next

Screen lane, in order:

- **S2. Show.** `agora show <crate>...`: a part card with kind, repository, layer, depth,
  description, what it uses and what uses it, outside crates, modules, release, and how to add
  a missing plate.
- **S3. Draw.** `agora draw`: one static HTML + SVG file of the home, map and part cards; cards
  on click; zoom from repositories down to modules. Headings in Confu when the mapped font
  repository is present (read at run time, never stored here), text in a monospace face, a green
  phosphor screen. The page makes no network requests.

Engine lane, in order:

- **E3. Plates in the configuration.** Place a crate on a layer without editing its repository;
  the crate's own plate wins.
- **E4. Log.** Each scan appends facts to a hash-chained log (canonical JSON, SHA-256 written
  here); `agora diff` shows what changed.
- **E5. Check.** Rules over the graph as `Check` modules: the layer rule, the house floor,
  licences, descriptions. `agora check`.

## Later

6. **Catalogue.** `catalogue.json` and a public view of public repositories.
7. **Labels.** Plates and descriptions in every mapped crate, added in each repository.
8. **Duplicates.** Duplicate code across repositories.

Reserved: bench (keep-or-revert experiments), foundry (build, sign, release), contract (preview,
grant, receipt, undo for agents), door (agents query the map).

Not now: a full-screen interactive terminal. It needs raw terminal mode, so unsafe code or a
dependency.
