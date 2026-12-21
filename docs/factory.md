# Factory contracts

[Plan](../PLAN.md) · [Architecture](architecture.md) · [Views](presentations.md) · [Agent roles](prompts/README.md)

Contracts for queued engine steps. What is built is in `architecture.md`; a contract here is a
proposal until its tests land.

## E22 · Readers and notes

Built: one saved position per repository (see Private handoffs in `architecture.md`). Next,
when two sessions on one repository need it: one position per reader id, and notes left for the
next reader. A note is text to read, never a command to run. Tests: two readers on one
repository, a long note, a restart, and two briefs at once leaving a valid position.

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

`agora impact REPO/CRATE` answers who is affected by a change to a crate. It reads the map,
the declarations and, for a missing crate, the newest private log entry that held it.

**Gate B.** The Cargo source records one `cargo.dep` fact per path or Git declaration on its
declaring crate. Its value has `package`, local `name`, `kind` (normal, build or dev), `optional`,
`when` and either `path` from the repository root or normalized `git` and `pin`. It stays private.
The graph matches Git origins. The command walks normal and build edges and adds test users
once, at the end. No writes or builds in mapped repositories. Older entries can only explain
declarations they recorded.

Impact JSON v1 holds `crate` (`REPO/CRATE`), `entry` (null for a live walk), `answer`, `users`,
`test_users`, `maybe`, `coverage` and `checks`. Each user has a `crate`, `distance`, shortest
`via` from user towards target, `others` (other first hops) and `evidence` (declarations with
`from` and nulls for absent fields). Sort by distance then id. A test user's evidence describes
its first hop. A possible Git user has `crate`, `checkouts` and `evidence`. Coverage counts
`repos` and names `unread`. The answer in order is `users` for either confirmed list, `maybe`
for possible users, `unknown` for unread repositories, else `none`. Checks pair `repo` with a
suggested `run` command for packages still on the map.

Catalogue v1 keeps the distinct bare names in `uses`. Add sorted `use_ids` in the map's
`crate:REPO/CRATE` form, from the same public projection. No test edges or private ids.

**Trial.** For ten past changes in four workspaces, read each parent snapshot in isolation.
Use workspace membership and a separate walk of the manifests as the reference. For plain
search, count each other member whose manifest names the package anywhere. Count a user once
per change. The walk found all 34 direct and 17 indirect normal and build users with no false
alarms. Search missed 14 indirect users and picked up one extra crate, a real test user.
Neither method here measures whether a particular change breaks a build.

| Ten changes | Missed checks out of 52 | Extra checks | Median ms (range) | Median text bytes (range) |
|---|---:|---:|---:|---:|
| Plain search | 14 | 0 | 7 (7–9) | 312 (46–663) |
| First draft | 1 | 0 | 84 (58–126) | 347 (111–1,240) |
| With test users | 0 | 0 | 87 (60–124) | 347 (111–1,240) |

Time the whole command six times per change after warming both, alternating order. Take the
median for each change. Input size is the text an agent would read. All samples completed.
These single-workspace snapshots exercise path dependencies. Check Git and history in fixtures.

**Tests.** Keep the diamond, cycle, build and run, removal and pinned Git cases. Add a crate
whose tests use a normal user of the target. Include that crate in the checks and stop there.
Development dependencies must leave the architecture map and the public catalogue unchanged.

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
