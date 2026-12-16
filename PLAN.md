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
- **E11. Session gauge.** `agora sessions`: names and counts per session, read only from folders
  the user granted; `forget` takes a grant back; nothing stored.
- **E12. Session checks.** `agora sessions` flags waiting on CI or sleeping, a file read a third
  time with no edit between, and effort changed mid-session; commands are matched, never kept.
- **E13. Session spend on the map.** `show --spend` and `draw --spend`: reads, edits and
  sessions per crate, from granted folders only; worked out per run, never logged or public.
- **S8. Find on screen.** `agora find` in the house style: kind, name, crate and place per item,
  grouped by repository; a long name or place is cut with `…`.
- **S9. Narrow terminals.** Every screen fits 80 columns, tested in one place: long names are cut
  with `…`; the status table drops HEAD, then DESCRIBED, then LABELLED when it must.
  `CLICOLOR_FORCE` keeps colour through a pipe; `NO_COLOR` still wins.

## Next

One step per lane at a time, in this order. A step is done when its test passes, not when the
code compiles.

Screen lane: none queued; E13 and E10 will each need their screen.

Engine lane:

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
2. **Experiments.** A change to how agents work is a commit to the rules file: Agora finds it in
   git and compares the periods before and after on one chosen metric (tokens per green step, red
   pushes, steps per active hour), with the spread, never one ratio. It reruns nothing, unlike the
   bench. It shows evidence; the user decides.

Needs work in each mapped repository:

3. **Labels.** Layers and descriptions are in every mapped crate's `Cargo.toml`; formats remain.
   A crate that spans layers takes the layer of its highest part and splits only when a named
   need arises.
4. **Checks there.** `agora check` in each repository's CI.
5. **CI on the map.** CI runs, durations and failures become facts, so `agora` shows CI health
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
| `map --json` and `show --json` lack the code items | E10 |
| Catalogue `uses` are bare crate names, so same-named crates in two repositories look alike | Engine, after E10: add the repository when a name is not unique |
| `--spend` rereads every granted record on each run, so it is slow on large folders | Engine: read only records newer than the last run's, if it matters in use |
| Spend counts reads and edits, not tokens: a tool call's tokens are not split by file | Engine, if a need is named |
| No kind fits a crate built to run in a web page (WebAssembly) | `vocab.json`: add one, with its meaning |

Not now: a full-screen interactive terminal. It needs raw terminal mode, so unsafe code or a
dependency.
