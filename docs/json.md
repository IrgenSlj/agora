# Machine output

Every command that takes `--json` writes one JSON object to standard output, ending in a newline.
Each object carries `v`, the version of its shape. A change that removes or renames a field, or
changes what a field means, raises `v`; a new field does not. Read fields by name: the order of
members is not part of the shape. A golden file in `crates/agora/tests/golden/` pins each shape.

Common terms:

- **id**: `repo:NAME` for a repository, `crate:REPO/NAME` for a crate.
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
- `edges`: `from`, `to`, `kind` (`uses` or `contains`).
- `unresolved_git`: Git declarations without a single local match. Each has `from`,
  `package`, `reason` (`unmapped`, `package_missing`, or `ambiguous`), and candidate checkout
  ids. The URL and local paths are omitted. An unresolved declaration has no `uses` edge.
- `violations`: `from`, `to`: uses that point up the layers.
- `stray_plates`, `plate_conflicts`: as in `status`.

## `agora show --json <crate>...` (v 1)

- `parts`: one per named crate: `name`, `repo`, `kind`, `layer`, `layer_from` (`crate`,
  `config` or `null`), `depth`, `description`, `uses` and `used_by` (crate names), `outside`
  (the count of outside dependencies), `modules`, `version`, `license`, `items`, and `spend`.
- `spend` is `null` unless `--spend` was given; then `reads`, `edits`, `sessions`.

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
- `files`, `unmapped_files`, `bad_lines`: what was read; `other_types`: record types not used,
  with counts.

## `agora catalogue` (v 1)

Always JSON, written canonically (sorted members, no spaces), so the same map gives the same
bytes.

- `repos`: the public repositories: `name`, `crates`. Each crate: `name`, `kind`, `layer`,
  `description`, `licence`, `version`, `edition`, `targets`, `modules`, `uses` (public crate
  names, without their repository), `items` (without `line`, so the catalogue changes less often).
