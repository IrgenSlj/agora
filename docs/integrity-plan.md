# Integrity plan

Run E17 through E20 in order. Start each step with its failing regression, run the workspace
check command in [AGENTS.md](../AGENTS.md), then commit and push that step. Keep the existing
crate layers and dependencies. Keep valid configuration, JSON output and log entries readable
by their existing consumers.

## E17. Enforce repository identity

Two temporary workspaces sharing a configured name exported a private fixture item through
`catalogue`. Reversing the entries can change which facts win. Distinct names also fail when the
private name is `example/internal` and the public name is `example`. The current prefix match
gives the private crate a second owner and includes it in the public catalogue. Both failures
occur before the catalogue applies its list of public repositories.

1. In [config.rs](../crates/agora/src/config.rs), validate the decoded `repos` list before loading
   plates or deriving the list of public repositories. Match names exactly as graph IDs do.
   Reject any repeated name, including two entries for the same path. Use the existing
   `FromJsonError` path to identify the second `repos[i].name` and name the first entry in the
   message. Leave case, slash-separated names and the implicit current-directory config valid.
2. In [the graph builder](../crates/agora-graph/src/lib.rs), group crate subjects by their exact
   owner. Strip `crate:` and split on the final slash because Cargo package names contain no
   slashes. Preserve repository order and the sorted crate order. Keep the existing subject
   strings so the log and plate IDs remain valid. Audit consumers that parse those subjects,
   including repository grouping in [screens.rs](../crates/agora-term/src/screens.rs).
3. Use a config unit test for duplicate diagnostics. Add a CLI fixture that runs `catalogue`,
   `draw --public` and `diff --public` with duplicate names in both orders. Assert failure,
   empty stdout and no output or state file. Then use `example` and `example/internal` with
   those same workspaces. A private map must contain both correctly owned crates. Public output
   must contain the public fixture item and omit the private fixture item and crate. Include
   the cases where both workspaces have a crate with the same package name and where an existing
   same-name plate must still apply to just its configured repository.

*Done when* the regressions pass and successful output for the existing fixtures keeps its
shape. Document the unique-name requirement in the configuration section of the README. A
fixed scan cannot retract previously published facts. If an affected configuration was used
to publish history, tell the owner which output is affected before any history changes.

## E18. Require complete scans for publication, logs and checks

A successful public scan added 15 facts. Breaking its Cargo manifest produced a warning,
removed all 15 facts and exited zero. The [preview workflow](../.github/workflows/preview.yml)
could publish such a scan and append its removals to `watch`. Hash verification accepts those
removals because the log has no information about scan coverage. The private diff can also
record false removals. A check over a partial graph can pass because the affected crates or
edges never reach it.

1. In [agora-source](../crates/agora-source/src/lib.rs) and the CLI scan in
   [main.rs](../crates/agora/src/main.rs), carry scan problems with the repository and source
   that failed. Reuse the `Source::scan` result for failures. Treat a successful empty result
   as valid where the source explicitly allows it. Collect facts and issues in the CLI and
   use the issues for command decisions. Keep existing private read diagnostics and JSON
   shapes by adapting them from this result at the output boundary.
2. In [cargo.rs](../crates/agora-source/src/cargo.rs), return a source error on a failed metadata
   command or malformed required metadata, including a missing or invalid package list. Report
   an I/O failure when scanning Rust files would yield a partial inventory. Thread errors from
   the walk and file reads through [rust.rs](../crates/agora-source/src/rust.rs) and audit its
   other callers. Apply the same distinction to the private sources `files` and `git`.
   A missing configured root or a failed required read is an error. A readable non-Rust root,
   an absent optional file, an intentionally skipped directory, a non-Git root, an unborn
   Git branch and a missing upstream are valid empty or optional results. Use the existing
   source error enum for read and command failures. Prefer deterministic fixtures over
   permission-only tests that can pass as an administrator.
3. Gate private `diff` on all configured scan sources before calling
   [log_cmd::diff](../crates/agora/src/log_cmd.rs). For `catalogue`, `draw --public` and
   `diff --public`, scan only public roots and the sources their output needs. Today that
   means Cargo metadata and its Rust inventory, plus applicable config plates. Abort before
   opening or writing any output on a relevant failure. Private read-only views can still
   show partial results with diagnostics. For `check`, gate on Cargo and files across the
   configured graph because a check scoped to one repository can still follow cross-repo
   dependencies. A Git status error alone should not block it.
4. For each diff mode, seed a log from a temporary workspace, break its manifest and rerun
   with `--json`. Assert exit 1, an error naming the repository and source, empty stdout and
   byte-for-byte unchanged log contents. Repeat with a missing configured root. Restore the
   workspace and confirm there is no delta. Make a real package change and confirm it logs
   once. Remove a repository from an otherwise valid configuration and confirm genuine
   removals still work. Test public outputs with a broken public root and with a broken private
   root next to a healthy public one. Test that a failed public draw or catalogue leaves an
   existing `-o` file untouched. Replace the old public warn-and-succeed test and add a check
   fixture that would otherwise return a successful verdict after a source failure.

*Done when* a required scan failure cannot produce a successful publication, log append or
check verdict. Update the CLI documentation. Verify that a nonzero public command already
stops preview artifact upload, with no workflow change required.

## E19. Validate log entries before appending

A library call to `Log::append` with a removal absent from state wrote 219 bytes before
returning an error. Reopening then failed. The same mutation-before-validation order inside
`replay` can leave a live handle partly changed if a later fact is invalid. The writer lock
serializes cooperating processes, but the stale-handle check compares only file lengths.

1. In [agora-log](../crates/agora-log/src/lib.rs), split entry handling into a read-only
   transition check and application of the checked transition. Reuse that check in replay and
   append. Use the existing canonical fact identity. Validate sequence, parent hash, missing
   and repeated removals, repeated additions and additions that would duplicate surviving
   facts. Keep remove-then-add of an existing identity valid as it is today. Derive and retain
   identity keys for just the entry so a small append needs no clone of the full fact map.
2. In append, validate before creating or modifying the log. Hold the existing lock from
   the stale-state check through the write and sync. Check file length and the last verified
   entry against the snapshot opened by this handle. Compare the exact head line bytes or
   their digest using the file handle that will be appended to, and treat only a missing file
   as absent. Commit entries, facts and byte count in memory only after the write and sync
   succeed. This head check covers cooperating writers and stale heads. Full chain validation
   stays in `Log::open`.
3. Assert that an invalid first append creates no log, and that an invalid append to an
   existing log leaves bytes and live state unchanged. Include a mixed change with a valid
   first removal followed by a missing or repeated removal, and an addition duplicated within
   the entry. On the same handle, append a valid change after the failure and reopen to verify
   the chain and facts. Add a valid same-length replacement with a different head and check
   that a stale append refuses it. Keep the existing no-op, lock and torn-tail tests.

*Done when* logical rejections publish no bytes and leave the handle reusable. Preserve
append-only crash behavior. A write or sync error can leave uncertain bytes on disk, so report
the I/O error, keep in-memory state at the last confirmed entry and have the caller reopen
before retrying. Keep torn-tail reporting and leave repair of existing logs to a separate
operation. Document this distinction in [architecture.md](architecture.md).

## E20. Preserve public dependency targets

[catalogue.rs](../crates/agora-graph/src/catalogue.rs) drops the repository from dependency
targets. Its `home_of` then picks the consumer's repository or the first matching repository.
This can draw or log an edge to a different crate than the Cargo path points to. A lookup
heuristic cannot recover an identity once the exporter has discarded it.

1. Keep the qualified target ID in the in-memory public projection used by `draw --public`
   and `diff --public`. Derive it from the real graph edge after checking both endpoint
   repositories are public. Use the same projection to derive catalogue v1's sorted bare
   names. Remove the name-to-repository inference from the path that builds public facts.
   Preserve the catalogue JSON shape and the public log's existing `cargo.uses` fact shape.
2. Add a graph fixture with one consumer and two public crates sharing a package name. Make
   the true destination differ from the first or local match. Check the drawn graph and
   public facts use the correct qualified target. Switch the destination and check the public
   diff contains the old edge removal and the new edge addition. Include a same-named private
   target and ensure filtering does not substitute a public one.
3. Update [the architecture](architecture.md) and [the JSON guide](json.md) to describe the
   current scan's scope. Dependency facts describe declared normal and build path dependencies
   between mapped crates. The Rust item scan indexes literal `pub` declarations under `src/`.
   A resolved dependency graph and a reachable public API require different evidence and can
   be designed when a command needs them.

*Done when* public graph edges preserve exact destinations and the catalogue v1 golden still
passes. Existing log history remains readable. A corrected edge can appear as an ordinary
change on the next verified scan.
