# Commands and configuration

What each command reads, writes and refuses, and what the configuration file may hold. The list of
commands is in the [README](../README.md#commands). `agora help` prints it too.

`agora diff` is the only command that writes facts. It appends to `log.jsonl` in Agora's own state
folder (`$AGORA_STATE`, else `$XDG_STATE_HOME/agora`, else `~/.local/state/agora`). Each entry
holds the facts added and removed, and the hash of the entry before it. A top-level
`"collection"` in the config keeps a separate history; `agora log --adopt-legacy` carries an old
one over. See [Log format](architecture.md#log-format).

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

`agora check` also asks about a crate whose opening comment gained words that its description
lacks. It reads each repository's Git history for this. The question is a warning and never fails
the check: reword the description, or the comment. See [the `stale` rule](architecture.md#checks).

`agora check` also runs the privacy checks over each repository's tracked files: tracked labs,
private paths (a repository's optional `"private_paths"`), environment and credential files,
missing ignore rules, and the home path, Git email or private keys in tracked text. Findings are
categories and counts. Public exports stop on any of them. See
[Privacy](architecture.md#privacy).

For a short handoff, run `agora diff > /dev/null && agora brief example --advance`: what
changed since the last time, then the position moves on. With `--advance` the brief also names each
CI run of that repository that is not green now, for as long as it is not, and says so when CI
cannot be read. `--since 7 --through 12` picks entries 8 to 12. See [Private handoffs](architecture.md#private-handoffs).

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
([its viewer](cube.md)), `--overview` the size and state of each repository, `--slides` the deck
(`--stills DIR` adds a folder of pictures), and `--tabs` a bar that opens the pages beside it.
`scripts/site.sh OUT` draws them all, with the moving drawings of `drawings/`. To set its headings in a font you own, add a `font`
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

`agora speed` finds a repository's local check in the session records you grant: `cargo xtask check`,
or `cargo clippy` and `cargo test` in one call. When one script checks everything, name its first
words in that repository's entry: `"check": "gate.sh alpha"`. It then counts for `alpha` from any
folder, and nothing else does. A check in the background is timed to the notice of its end, any wait for its turn included.
LIVE is the wait from a push to the first green run, on its commit, of a workflow with an
`environment`.

`agora health [REPO...]` says what a careful reviewer looks at first: checks that only debug
builds make, functions over 100 lines, public items no shipped code names, modules of one crate
that use each other in a circle (it names the few uses to cut), tests over 80 lines or ignored
without a reason, broken links between tracked pages, and plan steps without a "done when". Its `code` line counts the lines that are not tests and the share of them in functions over
100 lines; copied lines are in `agora dupes`, files over the size limit in `agora practice`. The rules read tracked files only and compare names, not types, so an "unused" item is a
question, not a verdict. Above the rules stands the last finished CI run of each workflow on the main
branch, by what started it, so a red run on every system shows while each push is green. `red` is a
failure. `none` is a run that says nothing: it was stopped, by hand or at its time limit, or GitHub
had no computer free for it. A red run whose failed jobs passed in a later run counts as green. Each
line names the run to open. That part asks GitHub through `gh`, for eight seconds at most; when no answer
comes, the page says so and the command ends with 1. `--full` lists every place and every green run.
Below it stands what `scripts/measure.sh REPO` last saved in the repository's `lab/measure/`: the
time of a clean build, of the build after one edit and of the tests, with its age, commit and file.
For one repository, or with `--full`, the five slowest tests follow. The page never measures: it says
when nothing was measured, when a result is over two weeks old and when the computer was busy.

`agora practice [REPO...]` checks [thirteen rules](practice.md#the-rules-practice-reads).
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
