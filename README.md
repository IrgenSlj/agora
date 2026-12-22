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
- **brief** (today): a short private summary of what changed, from verified history.
- **steer** (later): messages to running sessions.

```
agora            the home screen: every repository at a glance
agora status     branch, changes and crates per repository
agora map        the stack: every crate by layer and repository; `--matrix` for who uses whom
agora show       one card per named crate; `--spend` adds what agents read and edited there
agora impact     who depends on REPO/CRATE and which packages to test (`--json`)
agora practice   check build, test and session habits in selected repositories (`--json`)
agora sweep RULE print private instructions for repositories that need a fix
agora draw       the stack and every card as one HTML page (`-o FILE`, `--public`)
agora diff       scan, show what changed since the last scan, and log it; `--public` logs the catalogue
agora brief REPO what changed here, upstream and elsewhere since the saved position
agora log        list the log of scans; `--verify` checks its hash chain; `--public` for the public log
agora check      run the checks over the map; exit 1 when one fails; `agora check <repo>` for one
agora catalogue  write the public crates as JSON (`-o FILE`); needs `"public": true` on a repository
agora dupes      code that appears in more than one crate (`--min N` tokens); `agora dupes <repo>` for one
agora speed      per day, last 7 days: local check time, green and red pushes, CI minutes, wait to green
agora touched    the tests and goldens a change edits or removes (`--base REV`, default HEAD)
agora find       public items whose name holds every word (`--json`); exit 1 when none
agora sessions   what coding agents spent, grouped by session; asks before it reads
```

[Propose an idea](CONTRIBUTING.md) · [Factory contracts](docs/factory.md) · [Presentation scopes](docs/presentations.md)

Status: early. See `PLAN.md` for the steps, `docs/architecture.md` for the design and
`docs/json.md` for the `--json` shapes scripts can rely on.

`agora diff` is the only command that writes facts. It appends to `log.jsonl` in Agora's own state
folder (`$AGORA_STATE`, else `$XDG_STATE_HOME/agora`, else `~/.local/state/agora`). Each entry
holds the facts added and removed, and the hash of the entry before it. A top-level
`"collection"` in the config keeps a separate history; `agora log --adopt-legacy` carries an old
one over. See [Log format](docs/architecture.md#log-format).

`agora diff`, `agora check`, `agora catalogue` and `agora draw --public` need a complete scan. If a
repository or a file they need cannot be read, they say which, exit 1 and write nothing. The
other commands show what they could read and print a warning.

Before changing a shared crate, try `agora impact agora/agora-graph`. A bare crate name
works when it is unique on the map. The report shows a shortest route for each user and
suggests a test command per repository. It includes packages whose tests depend on an
affected crate. It never runs those commands. A Git pin may still select older code when
you run them. Check the reported revision before relying on a passing test.

Use the full `REPO/CRATE` for a removed crate. Agora looks up its last recorded users in the
private log and suggests checks for packages still present. An unread repository can hide
users. Check the coverage line even when you get results.

`agora diff --public` keeps a second log, `public-log.jsonl`, of only what the catalogue may
publish, including relative source filenames. Local roots, branches and heads stay private.
`agora log --public` reads it. The preview workflow updates the `watch` branch only with detailed publication enabled.

`agora check` defaults to the `house` policy. For a personal project, use
`agora check --policy home` to treat the house floor and preferred licence as guidance.
Architecture and privacy failures still block a check. Both outputs identify the policy used.

`agora check` also runs the privacy checks over each repository's tracked files: tracked labs,
private paths (a repository's optional `"private_paths"`), environment and credential files,
missing ignore rules, and the home path, Git email or private keys in tracked text. Findings are
categories and counts. Public exports stop on any of them. See
[Privacy](docs/architecture.md#privacy).

For a short handoff, run `agora diff > /dev/null && agora brief example --advance`: what
changed since the last time, then the position moves on. `--since 7 --through 12` picks
entries 8 to 12. See [Private handoffs](docs/architecture.md#private-handoffs).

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

To map a shape that crosses a boundary (a file, a log, a JSON shape), add a `formats` member.
Each version names the crates that write and read it as `REPO/CRATE`; `outside` stands for a
person, an agent or another program. `agora show log@1` gives its card, `agora check` warns on a
format with no writer, no reader or a crate the map lacks, and the catalogue publishes one only
when every crate it names is public.

```json
"formats": [
  { "id": "log", "name": "Scan log", "v": 1,
    "writers": ["alpha/alpha-log"], "readers": ["alpha/alpha-core", "outside"] }
]
```

`agora draw -o stack.html` writes the stack and a card for every crate as one HTML page. Its
only script sets the colour mode, and it makes no network request. `--cube` draws the cube
([its viewer](docs/cube.md)), `--slides` the deck, and `--tabs` a bar that opens the three
pages from beside it. To set its headings in a font you own, add a `font`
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

`agora practice [REPO...]` checks [thirteen rules](docs/practice.md#the-rules-practice-reads).
Use `agora practice --json` for names, states and counts. Text reports can include filenames.
`agora sweep RULE [REPO...]` prints private prompts that can contain local paths. Neither
command edits a repository or reads session records.

`agora sessions` reads the session records coding agents keep on disk, from folders you name
under `sessions`. Before asking it counts files and bytes. With permission it parses complete
records locally and counts activity, tool inputs and mapped file paths. It reports first, mean
and peak input tokens per request, including cache reads and writes. It measures each tool
kind's share of result text in bytes and discards the text. Only `agora sessions --waits`
checks shell command text for waits, for that run alone. Only `y` or `yes` grants; the grant and its date go to `sessions-grants.json` in the state
folder, and `agora sessions forget` takes it back. Grants use the resolved directory. A changed
link target or an old grant stored under an alias can require a new grant. Overlapping folders
count each resolved record file once. Without a terminal it refuses, unless
`--allow FOLDER` grants that folder for one run. Reading a file stops at an invalid or unmapped working
directory. Paths containing `..` cannot establish a match, even for file activity. Summaries
are never stored or sent.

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
