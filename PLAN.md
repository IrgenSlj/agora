# Plan

Each step replaces something done by hand today and is used as soon as it lands.

Two lanes run side by side: the screen (what a person sees) and the engine (what Agora knows).
Each lane owns its crates, so the two never edit the same file. The `agora` binary is shared:
each lane adds its own command.

| Lane | Owns |
|---|---|
| Screen | `agora-term`, `agora-layout`, `agora-draw`, the golden files |
| Engine | `agora-json`, `agora-hash`, `agora-lex`, `agora-model`, `agora-source`, `agora-graph`, `agora-log`, `agora-check`, `agora-dupe` |

## Done

1. **Map.** Model, git and Cargo sources, graph, stack layout, terminal; `agora`, `status`, `map`.

- **S1. Screens.** Home, status and map in the approved design, with the Confu wordmark.
- **E1. JSON.** `agora-json`: strict reader, canonical writer, typed conversion, no dependencies.
- **E2. Own JSON everywhere.** serde gone; lexopt is the only outside dependency.
- **S2. Show.** `agora show <crate>...`: one part card per crate.
- **E3. Plates in the configuration.** Place a crate on a layer without editing its repository.
- **E4. Log.** SHA-256 and a hash-chained log; `agora diff`, `agora log --verify`.
- **S3. Plates on screen.** Cards, status and map say where a layer came from.
- **S4. Draw.** `agora draw`: the stack and every card as one HTML page, no script, no network.
- **E5. Check.** `agora check`: five rules (layer rule, plates, licences, descriptions, the floor).
- **E6. Catalogue.** `agora catalogue`: the public crates as canonical JSON, safe to publish.
- **S5. Finish the edges.** `diff`, `log` and `check` in the house style; quiet on a closed pipe;
  colour only on a terminal.
- **E7. Duplicates.** `agora dupes`: code shared by crates, found by token fingerprints, so renamed
  copies still match.
- **S6. Public page.** `agora draw --public`: the page built from the catalogue alone.
- **S7. Duplicates on screen.** `agora dupes` in the house style: two lines per pair, a footer
  with the counts.
- **E8. Code library.** Every `pub` item of every crate as facts; `agora find <word>`; items in the
  catalogue; one lexer, `agora-lex`, for the sources and the duplicate finder.
- **Preview.** A draft of the public page deploys from main after every push, even when the checks
  fail, marked work in progress and not indexed. The repositories it draws are a repository
  variable, `PREVIEW_REPOS`.

## Next

Screen lane:

- **S8. Find on screen.** `agora find` in the house style: kind, name and place per item, grouped by
  repository.

Engine lane:

- **E9. Watch.** Later item 7, begun by the preview: a scan and a log entry after each commit, and
  `agora check` in each repository's CI.

## Later

6. **Labels.** Plates and descriptions in every mapped crate, added in each repository.
7. **Watch.** The map keeps itself current: a scan, a log entry and a fresh page after each commit,
   and `agora check` in each repository's CI. No hand upkeep.
8. **Formats on the map.** The data shapes and protocols that cross a boundary become parts of
   kind `format`, with who writes and who reads them, so a format change shows in `agora diff`.

Reserved: bench (keep-or-revert experiments), foundry (build, sign, release), contract (preview,
grant, receipt, undo for agents), door (agents query the map).

Not now: a full-screen interactive terminal. It needs raw terminal mode, so unsafe code or a
dependency.
