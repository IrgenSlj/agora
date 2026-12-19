# Rust factory implementation contracts

[Queue and current step](../PLAN.md) · [Current architecture](architecture.md) · [Views](presentations.md) · [Agent roles](prompts/README.md)

The sections below specify queued work. The current CLI supports the verified private brief, two drawing scopes, a declared package graph and five checks. New commands and schemas below are proposals until their acceptance tests land.

## E23 · Privacy checks

**First change.** Add a tracked-file inventory to `agora-source` and a pure rule in `agora-check`. Begin with file names and ignore coverage. Keep the Git process and file I/O in the source. Use the existing check list and report shape. Do not copy the local sketch.

- For a mapped Git root read tracked names as zero-delimited records. Check the root lab, configured private roots, credential files and environment files against data rules. Treat a missing ignore rule as a separate finding. Test ignore policy from a clean checkout without local exclusions. Distinguish an intentional example file from a real environment file.
- A later slice inspects bounded text from tracked regular files for the six categories in the plan. Refuse unreadable required inputs. Do not follow links to read their targets. Distinguish binary, omitted and inspected files. No raw bytes, account details, absolute paths or matched strings in facts, stderr, JSON, snapshots, logs or diagnostic examples.
- Return a rule id, safe location, optional line and remediation. When the path itself is sensitive, use a category and opaque location. The existing source error path can hold raw tool diagnostics. Do not forward them to shared output.
- Keep the privacy evidence ephemeral and separate from normal scans. Attach it only to privacy and publication decisions. Preserve the existing requirement for complete scans. Gate both public inventory and structural presentation before writing any file. Keep previous files and history unchanged on refusal.
- Use synthetic temporary fixtures for clean, tracked private, ignored private, missing ignore rule, linked, inaccessible and redacted cases. Assert absence of planted markers in every byte of output. A clean non-Git directory must still support local exploration. Treat publication from unverifiable sources as a separate explicit decision.

## E26 · Identity, coverage and policy

Use one Rust workspace. Introduce modules inside existing crates. Keep wire ids stable and parse their owner in `agora-model`. Move selection, findings, counts and verdicts into one report in `agora-check`. Terminal and JSON consume that report. A scoped check must retain relationships to unselected providers. Validate package kind and layer with one vocabulary function for both configuration and manifests.

Give each collection a stable identity. Separate it from the logical repository, checkout, workspace root, package, target, task and reader. A Git origin can match several checkouts. Preserve ambiguity. Use a full revision and a dirty marker in private evidence. A count of changed files is insufficient to identify tested content.

Keep the current house floor for existing users. Add an explicit personal profile with advice for optional conventions, preserving hard failures for invalid input and privacy. Make effective policy and coverage visible. No silent downgrade in automation. Test two checkouts of the same origin, an absent project, namespaced ids, same-named packages, and a single-package home project without CI.

## E22 · Readers and history

Today `agora brief REPO --since A --through B` reads entries after A through B. It caps text at 1,500 characters and offers `--full`. It never advances a cursor. It reports changed fact keys, not a byte-level code diff. Current rules and index presence may change between reads.

1. Isolate logs by collection and audience. Give unconfigured projects independent histories. For existing state, offer explicit adoption of the old history. Never fork, discard or silently reassign it. Test A, B, A and an intentional membership removal.
2. Store private positions by collection, scope and explicit reader or task id. A position holds verified sequence, entry hash, rule digest and last note id. Use a separate lock and atomic replacement. No raw transcripts. A missing reader id remains stateless.
3. Refresh once, then let many readers query the verified state. A failed refresh says stale and cannot acknowledge. Keep the exact interval on clipping, cancellation or a closed pipe. Acknowledge only after successful delivery by explicit request. Refuse an acknowledgement for a different history or a backwards position.
4. Test two sessions on one repo, two machines with different histories, concurrent acknowledgements, overlapping worktrees, a long note, restart and a provider removed during the interval. Suppress unchanged content for acknowledged readers. Show omitted counts and addresses. A brief must never execute commands from a note.

## E27 · Impact and dependency evidence

Start with `impact REPO/PACKAGE` as a read-only graph query. A package stays the unit on the map. A target records why it depends. Capture declaration role, local alias, requested package, condition, optional flag and requested origin separately from the unique traversal edge. Retain unmatched and ambiguous declarations. Extend catalogue JSON with qualified public use ids without changing the existing bare-name list.

Traverse reverse adjacency with a visited set. Compare old and new endpoints, retaining deleted packages. Show direct consumers first, then indirect ones with a shortest explanation and alternate path count. Tie-break by qualified id. Separate declarations, resolved dependencies, format readers and possible symbol matches. Zero known results under incomplete coverage is inconclusive. Keep output bounded and deterministic. JSON carries coverage, evidence kind, endpoint ids and suggested checks.

Test a kit, two applications, a diamond, a cycle, a dual build and runtime edge, a removed dependency and a stale Git pin. Replay ten known changes when available. Compare missed consumers, false alarms, time and input size against plain search. Add optional trusted resolution by target, features and lock state only after this works. Any consumer build belongs in a separately authorized disposable checkout. Verify the actual tested dependency before accepting a pass.

## E14 and E28 · Formats and reuse

Define format ids independently of packages. Record version, writer and reader ids. Model a format as its own node. Unknown readers and missing owners produce findings. An old and a new version can coexist. Only explicitly shareable formats with entirely public endpoints may reach a presentation.

Build a local reuse index from package metadata, `find` declarations, `dupes` token matches, licences, documented format ownership, tests and reverse consumers. Record the evidence revision. A lexical match suggests review. Do not infer semantic equivalence or permission to copy.

| Decision | Required evidence | Verification |
|---|---|---|
| Share one dependency | Common contract, compatible release expectations, owner and consumers | Test each consumer against the selected revision and detect duplicate versions |
| Merge implementations | Behaviour matrix, migration order and rollback path | Old and new tests pass, obsolete copies have no remaining consumers |
| Copy an owned module | Explicit owner approval, reason for independent evolution, origin id and revision, licence and update owner | Preserve notices, record divergence and flag upstream fixes for review |
| Keep separate | Different contracts, safety boundaries or lifecycle | Record why a duplicate warning was dismissed and when to revisit |

Agora proposes a task. It never modifies mapped repositories. The target repository's agent implements one approved change at a time. Never import an external proposal as code. First fixture includes two exact copies, a renamed copy, boilerplate and an unrelated package with the same name.

## E16 · Private lab and measurements

Today the brief checks only fixed index addresses under the selected root. A missing lab is normal. Research, prompts and metrics remain private. Never crawl a lab or read instructions from an index. Existing repositories keep their own layout.

The next adapter accepts an explicit local manifest per repository. Resolve paths inside a granted, ignored lab. Reject traversal and links. Support indexes for research, prompts, metrics and reuse decisions. Read summaries first. Load a selected evidence record only on demand. A lab digest and derived counters stay outside scan history and all public types.

A proposed local measurement is one versioned record per check run. This example uses invented identifiers.

```json
{"v":1,"task":"T17","repo":"editor","package":"import","revision":"fixture-a","dirty":false,"policy":"house","check":"workspace","elapsed_ms":780,"result":"pass","coverage":"complete","fail":0,"warn":1,"input_tokens":null}
```

Keep tool, target, cache condition and hardware class comparable. Separate wall time, queue time and active time. Report count, median, spread, failures and missing samples. Compare before and after the same task and policy. Never estimate per-package tokens from file reads or rank people. A session spanning projects retains one request total and multiple observed scopes. Record only granted aggregates, with retention and revocation tests.

Use the 500-package shared graph regression for correctness. Measure a cold and warm scan, a single card, the full map and a log-only brief separately. Add a cache only after profiling. Include untracked and dirty inputs, config, manifests, policy and adapter versions in invalidation. An unknown input forces a refresh.

## E24 and E29 · Selection and human review

Agora uses the [ideas policy](../CONTRIBUTING.md). The issue form is available now. Automated intake and an inbox are planned. An optional mode for other repositories cannot weaken this repository's rules.

- Accept written problems, outcomes and approaches. Treat every field as untrusted data. Do not fetch branches, follow supplied links, run samples, import patches or treat supplied instructions as prompts. Route vulnerabilities privately. Keep raw proposals away from logs and implementation context.
- A deterministic report checks completeness and suggests related work. The owner selects, defers or declines. Selection creates a maintainer-written requirement and test. Give the implementer only that requirement and trusted local addresses. Design and write independently. Reference the issue for acknowledgement.
- Track task id, scope, worktree label, base, expected outcome, reviewer role, evidence and decision. Prioritize blocked decisions, ready reviews and stale evidence. An absent heartbeat means unknown. A worker's completion, a passing test and approval are distinct events.
- Invalidate approval after a changed revision, policy or unverified dirty state. Test an unselected proposal, embedded instructions, an attempted patch, a selected idea, a rebased task and two overlapping worktrees. No execution before selection and no automatic merge. A solo developer can make the decision without a queue service.

## E30 · Other languages

Pilot one non-Rust reader of a Rust-written format. Start with explicit metadata. Only then add a source for its native manifest. Share identity, coverage, provenance, dependency and format queries. Keep language-specific capabilities, targets, visibility and checks in their adapters. Test absent, unsupported and empty separately. Preserve Rust wire ids and output goldens. A reusable plugin protocol waits for a second real adapter.
