# Machine output

Every command that takes `--json` writes one JSON object to standard output, ending in a newline.
Each object carries `v`, the version of its shape. A change that removes or renames a field, or
changes what a field means, raises `v`; a new field does not. Read fields by name: the order of
members is not part of the shape. A golden file in `crates/agora/tests/golden/` pins each shape.

Common terms:

- **id**: `repo:NAME` for a repository, `crate:REPO/NAME` for a crate, `format:ID@V` for one
  version of a format. A format's handle is `ID@V`.
- **format entry**: `id`, `name`, `v`, `writers` and `readers` (`REPO/CRATE` as declared, found
  or not), the same shape as the configuration's `formats`.
- A list of kinds may grow: skip a `kind` you do not know.
- **item**: a public item of a crate: `kind` (`fn`, `method`, `struct`, `enum`, `union`, `trait`,
  `type`, `const`, `static` or `mod`), `name`, `path` (the file, relative to the crate's folder,
  with `/` between folders) and `line` (counted from 1).
- A missing value is `null`, never a missing member.

`--json` with no command, or with `draw`, is a usage error (exit 2): those have no JSON shape.

Both `status` and `map` include `coverage` with `complete` and `failures`. Each failure gives
`repo` and `source` (`root` for the folder itself). Incomplete results can omit packages or
edges. Complete means every selected source ran successfully. It cannot certify that every
external dependency is mapped.

Privacy findings in `check --json` use `privacy.*` rule names. Their subject is the
repository and their messages give counts and remedies. They omit matching text and filenames.

## `agora status --json` (v 1)

- `repos`: one per configured checkout. `repository` is the logical repository label and
  defaults to `name`. `revision` and `dirty` are the full Git object id and worktree dirty flag,
  or `null` when unavailable. The remaining fields are `name`, `branch`, `head`, `changes`, `unpushed`, `last_commit`
  (as git gives them, or `null`), `crates`, `labelled` (crates with a layer), `described`
  (crates with a description), `missing` (the folder is not there).
- `stray_plates`: ids of configured plates that match no crate.
- `plate_conflicts`: `id`, `crate_layer`, `config_layer`, where a crate's own layer and its plate
  disagree.

## `agora map --json` (v 1)

- `nodes`: `id`, `kind`, `name`, `repo`, `layer` (or `null`), `description` (or `null`), `items`.
  A format node has kind `format`, `repo` `""` and its human name.
- `edges`: `from`, `to`, `kind` (`uses`, `contains`, `writes` or `reads`). `writes` and `reads`
  go from a crate to a format.
- `unresolved_git`: Git declarations without a single local match. Each has `from`,
  `package`, `reason` (`unmapped`, `package_missing`, or `ambiguous`), and candidate checkout
  ids. The URL and local paths are omitted. An unresolved declaration has no `uses` edge.
- `violations`: `from`, `to`: uses that point up the layers.
- `stray_plates`, `plate_conflicts`: as in `status`.

## `agora show --json <crate or format>...` (v 1)

- `parts`: one per named crate: `name`, `repo`, `kind`, `layer`, `layer_from` (`crate`,
  `config` or `null`), `depth`, `description`, `uses` and `used_by` (crate names), `writes`
  and `reads` (format handles), `outside` (the count of outside dependencies), `modules`,
  `version`, `license`, `items`, and `spend`.
- `formats`: one format entry per named format, found by id, handle or node id.
- `spend` is `null` unless `--spend` was given; then `reads`, `edits`, `sessions`.

## `agora impact REPO/CRATE --json` (v 1)

- `crate` names the target. Crates here use `REPO/CRATE`. A null `entry` means a live walk.
  Otherwise it identifies the newest private log entry that held the target.
- `users` follows normal and build dependencies. `test_users` adds packages whose development
  dependencies reach the target or one of its users. The walk stops at a development dependency.
  Both lists sort by `distance` in edges, then by `crate`. Each row includes the intermediate
  crates `via` in order from user towards target and the number of other first hops in `others`.
- `evidence` lists declarations for a direct user or the first hop for a test user. Each gives
  `package`, local `name`, `kind` (normal, build or dev), `optional`, platform condition `when`,
  `from` (path or git), repository-relative `path`, Git address `git` and requested `pin`.
  An older log entry may lack evidence or test users. Treat this report as private.
- `maybe` groups unresolved Git declarations of the target package by `crate` and origin.
  Each row lists possible repository names in `checkouts` and the matching `evidence`.
- `coverage` counts configured `repos` and lists those `unread` in the current scan. The first
  applicable `answer` wins. Either confirmed list gives `users`, possible users give `maybe`,
  an incomplete scan gives `unknown`, and an empty complete result gives `none`.
- `checks` pairs each `repo` with a suggested `run` command for the target, users and possible
  users still on the map. These commands do not change Git pins or select optional features.

## `agora health --json [REPO...]` (v 1)

`repos` lists the selected repositories in configuration order. Each has its `name`, its
`tests` counted by place (`beside` the code, in an `own_file` inside `src`, in a `tests`
`folder`) and `rules` in the order of the page. A rule has every one of its `places`, worst
first: a repository-relative `path`, a `line` and `what` is there. `ci` is null with no address on
GitHub, an object with an `error` when the runs can't be read, or a list, red ones first: the
`workflow`, the `event` that started it, the number of the last finished `run`, when it ended (`at`),
how many are `red_in_a_row` and the `last_green` time or null. `measured` is null before a first
measurement, an object with an `error` when it can't be read, or the newest one: its file (`path`),
when (`at`) and at which `commit`, `load_percent` (work waiting at the start, 100 when every core
had some), `clean_build_ms`, `clean_target_mb`, `rebuild_ms` after one edit in the file `edited`,
`tests_ms`, how many `failed`, and the `slowest` tests as `ms` and `name`. A number that was not
measured is null. Treat the report as private.

## `agora practice --json [REPO...]` (v 1)

`repos` lists the selected repositories in configuration order. Each has a configured `name`
and a `findings` array in [rule order](practice.md#the-rules-practice-reads). A finding has
`rule`, `state` (`ok`, `fix` or `unknown`) and `count`. The count measures all integration test
files for `test-files`, development dependencies that split features for `feature-split` and
oversized files for `file-size`. It is `null` for other rules and for missing evidence.
The private report excludes notes, file paths and file contents.

## `agora diff --json` (v 1), also with `--public`

- `seq`: the number of the entry written, or `null` when nothing changed.
- `added`, `removed`: facts, each `v`, `subject`, `key`, `value`, `source`, `at`.

## `agora log --json` (v 1), also with `--public`

- `entries`: `seq`, `at`, `added` and `removed` (fact counts), `hash`. Empty before the first
  `agora diff`.

With `--verify`: `ok` (`true` or `false`), then `entries` (the count) when it holds, or `error`
when it does not. The exit code is 1 when the chain is broken.

## `agora check --json` (v 1)

- `policy`: the effective check profile, `house` or `home`.
- `findings`: `check`, `level` (`fail` or `warn`), `subject` (an id), `message`.
- `fail`, `warn`: the counts. The exit code is 1 when `fail` is not 0.

## `agora dupes --json` (v 1)

- `twins`: `tokens` (the length of the shared code), then `a` and `b`, each `repo`, `crate`,
  `path`, `first_line`, `last_line`.

## `agora find --json <word>...` (v 1)

- `items`: `repo`, `crate`, then the item fields. The exit code is 1 when there are none.

## `agora sessions --json` (v 1)

- `waits_enabled` records the per-run `--waits` opt-in. When false, a zero wait count means unmeasured.

- `sessions`: `id`, `repo`, `first` and `last` (times), `active_minutes`, `prompts`,
  `compactions`, `helpers`, `checks` (`waits`, `rereads`, `effort_changes`), `tools` and
  `skills` (name to count), and `groups`: one per model, effort and helper, with `requests`,
  `input`, `output`, `cache_read` and `cache_write` token counts.
- Each session has `context`, or `null` if no request reports input. Its `requests` counts
  measured requests including helpers. `first`, `mean` (rounded down) and `peak` are input
  tokens per measured request, including cache reads and writes. The earliest timestamp
  wins, with file order breaking ties or used when all times are missing. Repeated records
  for one request in the same agent contribute each usage field once.
- Each session's `tool_output_bytes` maps kinds to UTF-8 bytes of result text. Divide by the
  sum for each kind's share. Only positive sizes appear. Non-text blocks are skipped.
  Kinds are `Read`, `Bash`, `Edit` (including writes), `Search`, `Agent`, `Skill`, `External`,
  `Other` and `Unmatched` (no matching call in that agent).
- `files`, `unmapped_files`, `bad_lines`: what was read; `other_types`: record types not used,
  with counts.

## `agora catalogue` (v 1)

Always JSON, written canonically (sorted members, no spaces), so the same map gives the same
bytes.

- `repos`: the public repositories: `name`, `crates`. Each crate: `name`, `kind`, `layer`,
  `description`, `licence`, `version`, `edition`, `targets`, `modules`, `uses` (distinct public
  crate names), `use_ids` (sorted public crate ids including their repository), `items`
  (without `line`, so the catalogue changes less often).
- `formats`: format entries, by id then version, for each format that names at least one crate
  and only crates of public repositories.
