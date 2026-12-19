# Agora

**A code factory.** Humans and agents work in a constant, productive push and pull, exploring the
edges of innovation and imagination. Together they build an inclusive Rust culture: a growing wealth of
open source, software made for production, and tools, communication and plans that never stop
improving. No plan is final: each can be made more ready for production, more efficient and lighter
on tokens.

Agora explores how to monitor and manage large Rust projects. It organises code as patterns,
components, parts, systems and infrastructure, in a quest for ever more innovation.

People are the principals: they brief the agents and guide the work each repository needs; agents
do it. Agora sits between them, in modes the user turns on:

- **watch** (today): it maps, checks and draws Rust workspaces across several repositories, from
  the terminal. It reads repositories and never changes them.
- **brief** (today) gives a small private summary of changes from verified history. Each
  reader selects its own range. Automatic positions and notes are planned.
- **steer** (later): messages to running sessions.

```
agora            the home screen: every repository at a glance
agora status     branch, changes and crates per repository
agora map        the stack: every crate by layer and repository; `--matrix` for who uses whom
agora show       one card per named crate; `--spend` adds what agents read and edited there
agora draw       the stack and every card as one HTML page (`-o FILE`, `--public`)
agora diff       scan, show what changed since the last scan, and log it; `--public` logs the catalogue
agora brief REPO changed subjects, check counts and local guidance addresses from the log
agora log        list the log of scans; `--verify` checks its hash chain; `--public` for the public log
agora check      run the checks over the map; exit 1 when one fails; `agora check <repo>` for one
agora catalogue  write the public crates as JSON (`-o FILE`); needs `"public": true` on a repository
agora dupes      code that appears in more than one crate (`--min N` tokens); `agora dupes <repo>` for one
agora find       public items whose name holds every word (`--json`); exit 1 when none
agora sessions   what coding agents spent, one row per session; asks before it reads
```

[Propose an idea](CONTRIBUTING.md) · [Factory contracts](docs/factory.md) · [Presentation scopes](docs/presentations.md)

Status: early. See `PLAN.md` for the steps, `docs/architecture.md` for the design and
`docs/json.md` for the `--json` shapes scripts can rely on.

`agora diff` is the only command that writes facts. It appends to `log.jsonl` in Agora's own state
folder (`$AGORA_STATE`, else `$XDG_STATE_HOME/agora`, else `~/.local/state/agora`). A config
can set a top-level `"collection": "studio"` to keep its histories separate. Without a config,
each local folder gets its own private history. Existing configs without a collection keep
their previous log paths. To carry over an old private history, set the collection, then run
`agora log --adopt-legacy` before the first scoped scan. This copies a verified history and
refuses to replace an existing one. Use the same config for `diff`, `log` and `brief`.

Each entry
holds the facts added and removed, and the hash of the entry before it. See the log format in
`docs/architecture.md`. On screen, a list that changed shows only the members that went or came;
`--json` holds the whole facts.

`agora diff`, `agora check`, `agora catalogue` and `agora draw --public` need a complete scan. If a
repository or a file they need cannot be read, they say which, exit 1 and write nothing. The
other commands show what they could read and print a warning.

`agora diff --public` keeps a second log, `public-log.jsonl`, of only what the catalogue may
publish, including relative source filenames. Local roots, branches and heads stay private.
`agora log --public` reads it. The preview workflow updates the `watch` branch only with detailed publication enabled.

`agora check` defaults to the `house` policy. For a personal project, use
`agora check --policy home` to treat the house floor and preferred licence as guidance.
Architecture and privacy failures still block a check. Both outputs identify the policy used.

Privacy checks inspect the Git index of each selected repository. They flag tracked labs, private
paths, environment files and credential-shaped filenames, plus missing ignore rules for local
private paths. Use each repository entry's optional `"private_paths": ["notes", "src/local"]`
to name paths relative to its root. Public exports stop on privacy failures and omit those paths
from the Rust index even when ignored or untracked. The check also inspects bounded tracked
working-tree text for the local home path, Git contact email and private-key markers. Findings
show categories and counts. Text over the inspection budget blocks publication. A directory
without its own Git index has no tracked-file scan.

For a short handoff, run `agora diff > /dev/null && agora brief example` with the configured
repository name. The brief reads the latest private entry even when the new scan had no changes.
Use `agora brief example --since 7 --through 12` for entries 8 to 12. Each reader can retain
its own last entry number. Add `--full` to reopen a clipped interval. No cursor is consumed.
The default limit is 1,500 characters. A brief reports changed fact keys, including direct
providers at either endpoint. It applies today's rules to the recorded facts using the current
repository configuration. The listed guidance and lab indexes are present now. It reads no
lab contents or session transcripts. Run `agora check` for a live verdict.

Configuration lives in `~/.config/agora/config.json` (or `$AGORA_CONFIG`):

```json
{ "v": 1, "repos": [ { "name": "example", "path": "~/code/example" } ] }
```

Each repository needs a name of its own. Without the default file, Agora maps the current directory. An explicit `AGORA_CONFIG` must exist. Point each Rust entry at the workspace root. Workspace members and source roots must stay within it.

For more than one checkout of a project, give each entry its own `name` and set the same optional
`repository` label. Keep using the checkout name to select a package. `status --json` gives
the full Git revision and dirty flag for each checkout. `map --json` lists ambiguous Git
dependencies under `unresolved_git`. Path dependencies still use the exact configured folder.

To place crates of a repository Agora only reads, add a `plates` member. A plate is a layer
number from 0 to 7, or an object with `layer` and an optional `kind`. A crate's own
`[package.metadata.agora]` always wins over its plate.

```json
{ "v": 1,
  "repos": [ { "name": "alpha", "path": "~/alpha" } ],
  "plates": {
    "alpha": { "alpha-core": 1, "alpha-daemon": { "layer": 4, "kind": "machine" } }
  } }
```

`agora draw -o stack.html` writes the stack and a card for every crate as one HTML page. It has
no script and makes no network request. To set its headings in a font you own, add a `font`
member with the path of a font file (`woff2`, `woff`, `ttf` or `otf`). Agora reads the file when
it draws and embeds it in the page. It never stores it. Without it, or if the file cannot be
read, headings use a monospace face.

Drawings follow the system light or dark theme. The audience is a separate choice.

- `agora draw --local -o local.html` is the private default. Keep the file local. It can contain
  every project, source folders, descriptions, checks, an embedded font and opt-in `--spend` counts.
- `agora draw --public -o public.html` is a structural preview of explicitly public workspaces.
  Review the repository and package names, layers, kinds and relationships before sharing.
  Public pages omit free text, module names, release details, checks, font files and session data.
  Changing the colour theme cannot reveal hidden fields.

The separate `catalogue` and `diff --public` interfaces publish a richer inventory, including
descriptions, versions, declaration names and relative source filenames. The hosted
preview checks the selected projects before publishing. It shares only the structural
page by default. Setting the repository variable `PREVIEW_INVENTORY=true` additionally publishes
the catalogue and resumes the append-only `watch` history. Prior history stays visible.
Only enable this for workspaces whose full inventory may be shared.

```json
{ "v": 1,
  "repos": [ { "name": "alpha", "path": "~/alpha" } ],
  "font": "~/fonts/YourFont.woff2" }
```

`agora sessions` reads the session records coding agents keep on disk, from folders you name
under `sessions`. Before asking it counts files and bytes. With permission it parses complete
records locally and counts activity, tool inputs and mapped file paths. Only `agora sessions --waits`
checks shell command text for waits, for that run alone. Only `y` or `yes` grants; the grant and its date go to `sessions-grants.json` in the state
folder, and `agora sessions forget` takes it back. Grants use the resolved directory. A changed
link target or an old grant stored under an alias can require a new grant. Overlapping folders
count each resolved record file once. Without a terminal it refuses, unless
`--allow FOLDER` grants that folder for one run. Sessions from outside your mapped repositories
are dropped, and the summaries are never stored or sent.

`agora show --spend` and `agora draw --spend` add a SPEND row to each card: the reads and edits
agents made in that crate's files, and in how many sessions. They read granted folders only and
never ask; the counts are worked out on each run, never logged, and never reach `--public` or the
catalogue.

```json
{ "v": 1,
  "repos": [ { "name": "alpha", "path": "~/alpha" } ],
  "sessions": [ "~/agent-records" ] }
```

Licence: `MIT OR Apache-2.0` (`LICENSE-MIT`, `LICENSE-APACHE`).
