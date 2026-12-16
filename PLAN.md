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
  the session records an agent keeps on disk (folders of JSON Lines files) and gives one summary
  per session and per model and effort level, never one per request: requests and tokens (input,
  output, cache read, cache write), counted once per request even when the record splits one
  request over several lines; calls per tool and per skill; compactions (the agent summarising its
  context to make room); helper agents; active time. A session belongs to the mapped repository
  its records say it ran in; any other session is dropped at its first such record. Reading is a
  tolerant allowlist: only known record types and fields are read; any other type is counted by
  name and never opened, since some carry prompt text; a line that is not JSON is counted. Names
  and counts only: no prompt, command, file text or account detail enters a summary. Summaries are
  worked out on each run and never stored, so nothing reaches the log, `agora catalogue` or
  `--public`. `agora sessions` shows one row per session; `--json` keeps the shape. It describes;
  it does not rank settings, since settings follow the task. First use: sessions held at one effort
  level against sessions that raise it only after a failed check.
  **Permission first.** The record folders are named in the configuration, and Agora reads nothing
  in one until the user grants it. `agora sessions` lists each folder not yet granted (path, files,
  size), what it reads and what it never reads, and asks; only `y` or `yes` grants. A grant is kept
  with its date in Agora's state folder. `agora sessions forget` revokes, one command as the grant
  was one answer. With no terminal it refuses unless `--allow <folder>`, which grants for that run
  only. *Done when* golden files pin the table and the JSON for a hand-made sample folder (two
  sessions, one helper, one compaction, one request over several lines, one unknown type, one bad
  line, one session from an unmapped folder); a test finds no prompt text in any output; without a
  terminal and without `--allow` it reads nothing and exits 1 naming the folder; `forget` removes
  the grant.
- **E12. Session checks.** Rules over the session summaries for the waste shapes measured most
  often in our own records: waiting on CI or sleeping; the same file read three times with no edit
  between; effort changed mid-session, which voids the prompt cache. A command is matched against
  fixed patterns and only the count is kept. Reads and edits per file inside a mapped repository
  put the spend on the map, in private views only. *Done when* each rule has a golden case that
  fires and one that does not.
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
| The dupes screen overflows a narrow terminal; colour cannot be forced through a pipe | S9 |
| `map --json` and `show --json` lack the code items | E10 |
| Catalogue `uses` are bare crate names, so same-named crates in two repositories look alike | Engine, after E10: add the repository when a name is not unique |
| No kind fits a crate built to run in a web page (WebAssembly) | `vocab.json`: add one, with its meaning |

Not now: a full-screen interactive terminal. It needs raw terminal mode, so unsafe code or a
dependency.
