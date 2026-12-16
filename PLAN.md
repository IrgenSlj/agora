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

## Next

One step per lane at a time, in this order. A step is done when its test passes, not when the
code compiles.

Screen lane:

- **S8. Find on screen.** `agora find` in the house style: kind, name and place per item, grouped
  by repository. *Done when* golden files cover hits in two repositories and a search with none.
- **S9. Narrow terminals.** Every screen fits 80 columns: long names are cut with `…`, never
  wrapped; the dupes screen first. `CLICOLOR_FORCE` turns colour on through a pipe. *Done when* a
  test renders every screen at 80 columns and no line is longer.

Engine lane:

- **E11. Session gauge.** Agora measures the work of coding agents, not only the code. It reads
  the session records each agent keeps on disk (folders of JSON Lines files named in the
  configuration), with one reader per agent's record format, all giving the same facts. Each
  session becomes one summary per model and effort level, never one per request: requests and
  tokens (input, output, cache read, cache write); calls per tool and per skill; compactions
  (the agent summarising its context to make room); helper agents; reads and edits per file inside
  a mapped repository, so the spend lands on the map. The documented fact names are the format;
  there is no separate file format. Names and counts only: no prompt, file text
  or account detail enters a fact, paths outside mapped repositories are dropped, and these facts
  never reach `agora catalogue` or `--public`. A record the reader does not know is counted, not
  guessed. `agora sessions` shows one row per session; `--json` keeps the shape. It describes; it
  does not rank settings, since settings follow the task. First use: sessions held at one effort
  level against sessions that raise it only after a failed check. *Done when* golden files pin the facts
  and the table for a hand-made sample folder (two sessions, one helper, one compaction, one
  unknown record), and a test finds no prompt text in any output.
- **E9. Watch.** The map keeps a public history by itself, pulled, never pushed by the other
  repositories. The preview workflow also runs on a schedule. Each run does
  `agora diff --public`, which logs only what `agora catalogue` may publish, and redraws the page.
  A second job adds the log entry to a `watch` branch of this repository. That job holds the only
  write permission and runs no code from the other repositories. One run at a time. *Done when* a
  run with no change adds no entry, a change in a mapped repository appears after the next run,
  and `agora log --verify` passes on the branch. GitHub stops a public repository's schedules
  after 60 days with no activity there.
- **E10. Machine output.** The first form of the door: every `--json` is a stable shape that
  scripts and agents can rely on. Each carries `v`; `map` and `show` gain the code items; a golden
  file pins each shape; `docs/json.md` lists them. Changing a shape raises its `v`. *Done when*
  every command with `--json` has a golden file.

## Later

In this repository:

1. **Formats on the map.** Every shape that crosses a boundary (data, file, protocol or API)
   becomes a part of kind `format`, with who writes and who reads it, so a format change shows
   in `agora diff`.
   Declared in the configuration first, as plates were (E3), so no other repository has to change.
   Two mapped repositories have listed theirs, 22 formats with writer and reader: the first input.

Needs work in each mapped repository:

2. **Labels.** Layers and descriptions are in every mapped crate's `Cargo.toml`; formats remain.
   A crate that spans layers takes the layer of its highest part and splits only when a named
   need arises.
3. **Checks there.** `agora check` in each repository's CI.

4. **CI on the map.** CI runs, durations and failures become facts, so `agora` shows CI health
   and a session check flags an agent waiting on CI.

**CI, loose for now.** A push runs the local check's twin on Linux and Windows plus `deny`;
macOS runs on pull requests, weekly and by hand. Tighten when a trigger fires: the first outside
contributor or public release puts every system on every push and makes all checks required; a
weekly run red twice in a row moves that system back to every push.

Reserved: bench (keep-or-revert experiments: the same past steps rerun under two settings,
graded by the check command and each step's test, measured by E11; small, five steps by two
settings by two runs, so it points a direction and proves nothing; it shows pass rate against
tokens, never one ratio), foundry (build, sign, release), contract (preview,
grant, receipt, undo for agents), door (agents query the map; begun by E10). Each starts only when
a step needs it.

## Known limits

| Limit | Fix |
|---|---|
| The dupes screen overflows a narrow terminal; colour cannot be forced through a pipe | S9 |
| `map --json` and `show --json` lack the code items | E10 |
| Catalogue `uses` are bare crate names, so same-named crates in two repositories look alike | Engine, after E10: add the repository when a name is not unique |
| No kind fits a crate built to run in a web page (WebAssembly) | `vocab.json`: add one, with its meaning |

Not now: a full-screen interactive terminal. It needs raw terminal mode, so unsafe code or a
dependency.
