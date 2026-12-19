# Rust factory implementation contracts

[Queue and current step](../PLAN.md) · [Current architecture](architecture.md) · [Views](presentations.md) · [Agent roles](prompts/README.md)

The sections below specify queued work. The current CLI supports the verified private brief, two drawing scopes, a declared package graph, five architecture checks and a privacy path check. New commands and schemas below are proposals until their acceptance tests land.

## E23 · Privacy checks

The path gate is built. Git supplies zero-delimited index names. The rule engine counts tracked
labs, configured private paths, credential-shaped filenames and environment files. A separate
rule checks ignore coverage for configured paths and a present root lab. Reports use categories
and counts. Public Cargo scans also exclude configured private paths and the lab from source
indexing. A private target or workspace member invalidates public scope.

Tracked regular working-tree text is also inspected for the user's home path, the configured
Git contact email and private-key markers. Each finding counts affected files. The reader skips
links, non-regular files, absent working-tree files and binary data. It stops at 512 KiB per
text file and 32 MiB read per repository. Large files get a short binary probe. A read error
fails the check. A limit gives a warning in `check` and blocks public exports.

Evidence stays out of normal scans, public output and history. Publication checks run before
writing. A configured public directory without its own Git index uses path filtering. The text
scan covers current working-tree files named in the Git index. Staged bytes, untracked text,
Git history and other forms of secrets are outside its coverage.

## E26 · Identity, coverage and policy

Use one Rust workspace. Introduce modules inside existing crates. Keep wire ids stable and parse their owner in `agora-model`. Selection, findings and counts now
come from one report in `agora-check`. Terminal, JSON and brief consume its verdict. A scoped
check retains relationships to unselected providers. Configuration and manifests share vocabulary
validation. Live scans and log-only briefs use different inputs to the same graph rules.

The configured name is the checkout id used in package addresses and existing history. The
optional logical repository label groups related checkouts without changing those addresses.
Private status records the full Git revision and dirty flag. A count of changed files is
insufficient to identify tested content. Multiple checkouts of a Git origin produce an
unresolved declaration in the private map. A path match uses the exact checkout. Collection,
workspace, target, task and reader identity build on this boundary.

The default `house` profile applies the existing severities. Choosing `check --policy home`
makes the floor and preferred licence advisory. Layer violations, privacy failures and
incomplete scans keep their verdicts. The profile is shown in text and JSON. Briefs still
apply current house graph rules to recorded evidence. The publishing workflow uses the house
profile and applies the public privacy gate.

## E22 · Readers and history

Today `agora brief REPO --since A --through B` reads entries after A through B. It caps text at 1,500 characters and offers `--full`. It never advances a cursor. It reports changed fact keys, not a byte-level code diff. Current rules and index presence may change between reads.

Named collections and unconfigured folders now have independent histories. Explicit private
adoption copies verified legacy bytes to an unused scope. Configurations without a collection
id retain their original history location. Tests cover A, B, A, membership removal and adoption.

1. Store private positions by collection, scope and explicit reader or task id. A position holds verified sequence, entry hash, rule digest and last note id. Use a separate lock and atomic replacement. No raw transcripts. A missing reader id remains stateless.
2. Refresh once, then let many readers query the verified state. A failed refresh says stale and cannot acknowledge. Keep the exact interval on clipping, cancellation or a closed pipe. Acknowledge only after successful delivery by explicit request. Refuse an acknowledgement for a different history or a backwards position.
3. Test two sessions on one repo, two machines with different histories, concurrent acknowledgements, overlapping worktrees, a long note, restart and a provider removed during the interval. Suppress unchanged content for acknowledged readers. Show omitted counts and addresses. A brief must never execute commands from a note.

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
