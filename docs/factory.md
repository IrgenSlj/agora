# Factory contracts

[Plan](../PLAN.md) · [Architecture](architecture.md) · [Views](presentations.md) · [Agent roles](prompts/README.md)

Contracts for queued engine steps. What is built is in `architecture.md`; a contract here is a
proposal until its tests land.

## E22 · Brief positions

`agora brief REPO` compares two points of the verified log: the repository's saved position
and the newest entry. It never reads a partial scan.

**Output**, at most 1,500 characters unless `--full`, in this order:
1. A header: the repository, the entries compared and when they were written.
2. **Uses**: crates of other repositories that this one uses, with the public items they lost.
3. **Others**: one line per other repository that changed.
4. **Here**: this repository's head, then per crate the items, modules and uses that came and
   went and the lines changed, the largest change first. A cut names how many crates it hid and
   the flag that shows them.
5. Check counts under the `house` policy.

Nothing changed prints nothing. Counts come from the facts in the log, never from rereading the
repositories.

**Positions.** `--advance` saves the newest entry's number and hash for this collection and
repository, after the brief is written. The file has its own lock and is replaced whole. A
position from another history (its hash is not in this log) or one ahead of the log is refused
with a message, never moved silently. Without a position, the brief compares with the entry
before the newest. `--since N` and `--through M` still pick any interval and save nothing.

**Tests.** A fixture log with two repositories: a removed upstream item shows under Uses; a cut
brief names the hidden count; a second `--advance` with no new entry prints nothing; a position
from another log is refused; two briefs at once leave a valid position.

Later, when two sessions on one repository need it: one position per reader id, and notes left
for the next reader. A note is text to read, never a command to run.

## E25 · Prompt modules

The shared rules head every repository's `AGENTS.md`. Agora reads that section in each mapped
repository, compares it with this repository's copy (line endings ignored), and reports where
it differs and where. It never rewrites another repository.

The brief names a repository whose shared rules changed since its last visit, before any other
line. A returning reader sees only rules that changed; a new reader gets the addresses. Reading
a file is not proof an agent followed it.

**Tests.** Two repositories and two readers; change the shared section, one local check and one
role in turn; only the readers each change affects see it.

## E27 · Impact and dependency evidence

`agora impact REPO/CRATE` answers who is affected by a change to a crate. It only reads the map.

Each dependency keeps its evidence apart from the edge the graph walks: who declared it, the
local name, the package asked for, any condition or optional flag, and where it comes from.
Unmatched and ambiguous declarations are kept. The catalogue gains qualified use ids beside its
bare names.

The walk goes backwards from the crate over users, with a visited set. Direct users come
first, then indirect ones with the shortest path and a count of other paths; ties go by id. A
removed crate is still found through the older entry. Zero results from an incomplete scan
says "unknown", never "none". JSON carries coverage, the kind of evidence and checks to run.

**Tests.** A shared kit with two applications, a diamond, a cycle, a crate used both to build
and to run, a removed dependency and a Git link to an old commit. Then replay ten past changes
and compare missed users, false alarms, time and input size against plain search.

## E14 and E28 · Formats and reuse

A format has its own id, version, writers and readers; it is a node on the map, not a crate.
An unknown reader or a format with no owner is a finding. Two versions may live side by side.
Only a format whose crates are all public reaches a public page.

Reuse joins what Agora already knows: plates, `find`, `dupes` matches, licences, format owners,
tests and users. A textual match suggests a review; it never proves two things mean the same or
grants leave to copy.

| Decision | Needs | Checked by |
|---|---|---|
| Share one dependency | One contract, matching release needs, an owner and its users | Each user tested against the chosen commit; duplicate versions found |
| Merge implementations | What each does, the order to move users, a way back | Old and new tests pass; the old copies have no users |
| Copy an owned module | The owner's yes, why it will diverge, its origin and commit, licence, who updates it | Notices kept; divergence recorded; upstream fixes flagged |
| Keep separate | Different contracts, safety limits or lifecycles | Why the duplicate warning was dismissed, and when to look again |

Agora proposes; the target repository's agent makes one approved change at a time. First
fixture: two exact copies, a renamed copy, boilerplate, and an unrelated crate with the same
name.

## E16 · Private lab and measurements

Today the brief checks a fixed list of lab index files and reads none of them. A missing lab is
normal. Next, each repository may list its lab indexes in a local manifest; paths stay inside an
ignored lab, with no links or `..`. Summaries first; a record opens only on demand. Nothing
from a lab enters the log or any public output.

A measurement is one record per check run (the names here are invented):

```json
{"v":1,"task":"T17","repo":"editor","package":"import","revision":"fixture-a","dirty":false,"policy":"house","check":"workspace","elapsed_ms":780,"result":"pass","coverage":"complete","fail":0,"warn":1,"input_tokens":null}
```

Compare like with like: the same tool, target, cache state and machine class. Report count,
median, spread, failures and missing samples. Never rank people or guess tokens per crate. A
cache comes only after profiling, and any unknown input forces a refresh.

## E24 and E29 · Selection and human review

Outside ideas follow the [policy](../CONTRIBUTING.md): text only, treated as untrusted. No
branches fetched, links followed, samples run or patches applied. The owner selects, defers or
declines; a selected idea becomes a requirement and test written by a maintainer, built from
scratch. Security reports go privately.

The inbox tracks tasks by id, scope, worktree, base, expected outcome, reviewer, evidence and
decision. A finished worker, a passing test and an approval are three separate events. A
changed commit, policy or dirty state voids an approval. Nothing runs before selection, and
nothing merges by itself. A solo user needs no queue service.

## E30 · Other languages

One non-Rust reader of a Rust-written format first, from declared metadata; its own manifest
source only after that. Identity, coverage and dependency queries are shared; targets,
visibility and checks stay with each language's source. Rust ids and goldens do not change. A
plugin protocol waits for a second real language.
