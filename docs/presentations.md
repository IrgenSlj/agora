# Architecture views and presentations

`agora draw` gives the overview, the stack with its crate cards, the cube and the slides; `drawings/` holds the two moving drawings (June, and an MCP server as a process). `scripts/site.sh OUT` draws them all as the public site. This is their contract.

## One selection, two audiences

The drawing audience and the light or dark theme are independent. Local is the default. A public preview is the exact file someone could share. Opening it makes no network request. Never switch from a public file to a private view by unhiding content. Build a new file from local data instead.

| Field | Local preview | Public presentation |
|---|---|---|
| Repository and package names | All selected | Explicitly public workspaces only |
| Size and state: lines of Rust, number of tests, the commit drawn and its day, what the last checks said | On the overview | On the overview (the owner, 2026-12-28), public workspaces only |
| Kind, layer and uses | All known, unknown marked | Public endpoints only |
| Counts, geometry and colours | Selected graph | Recompute after filtering, including ordering and totals |
| Descriptions, module names, paths, versions and licence text | On cards where available | Omit |
| What waits on this computer (files changed, commits not pushed) | On the overview | Omit |
| Private findings, branches, other metrics, reader positions, notes, `lab/` and `bench/` | Request by purpose, with permission where required | Omit |
| Session activity | Aggregate reads and edits with `--spend` and permission | Refuse |
| Font | Configured local font or system | System only |
| Format risers on the stack | Show known endpoints | Explicitly approved format and every endpoint public |

Both audiences may show upward relationships derived directly from visible layers. Never include a private shortcut through a hidden module. Test visible HTML, attributes, tooltips, fragments, serialized data, print and accessibility text. Adding an unrelated private repository must leave public bytes identical. Stop on ambiguous workspace scope. Detailed inventory is a separate publication decision described in the [README](../README.md).

## Shared drawing surface

- `agora-model/theme.json` holds the dark (neon) and light (paper) palettes, the terminal roles and the wordmark's letter colours (solid, then neon line). Accent signals focus, green means pass, amber means missing evidence, red means a failing rule. Violet and pink distinguish agent and person only on private activity views. Label every meaning in words or shapes. Repository identity also has a column name and stable order.
- Use role colours consistently on screen and in print. Check both modes for readable text, focus rings, low contrast and colour vision differences. No network fonts, analytics or remote assets. Preserve plain terminals. The wordmark is optional and carries its own licence (S19).
- Rust owns selection, layout, labels, edge paths and stable ids. Move selection out of `draft_view.rs` only when a second caller needs it. Every view consumes the same filtered graph and reports omitted relationships. Machine output stays independent of screen size.
- **One look** (the owner, 2026-12-28). A cube is its dashed outline alone, the thickest line of the drawing: no line crosses what stands inside. Then ways and machines, then parts, then details. Floors are clear planes with square corners. Text windows stand outside the cube, near what they tell about. Colours come from `theme.json`, line weights from `drawings/pens.css`. A repository has the same colour on every page.
- Golden fixtures cover zero, one and many repositories, repeated names, long Unicode labels, unknown layers, missing evidence, upward use, cross-repository cycles and hidden neighbours. Compare the selected ids with the text query. Inspect at phone, laptop, projector and print widths.

## S11 and S15 · Cube

Question for the next screen session: can someone identify a reverse dependency, a layer violation and the first consumer to check faster than with the stack?

Preserve the full-screen model, floor and repository cuts, ghosting, zoom, orthographic views and pinned selection. Give each package a stable id. A pin shows direct providers, consumers and the shortest reason for highlighting a path. Local detail can open declaration addresses. A public pin receives only the public fields above. Include keyboard equivalents, reset, a text summary and a static fallback. Only the cube and the tab bar may add a script beyond the small theme script every page shares. Restrict link state to validated public selections. A fragment must never trigger I/O.

Use `agora draft view focus=REPO/CRATE around=1 --tokens 350` as the selection reference. Verify identical filtered ids, disabled scripting, deep links, both themes and no external requests. Record the owner's trial verdict before promoting the sketch.

## S20 · Architecture diagrams

Produce a legible two-dimensional dependency drawing from the same package positions. The overview groups by repository and layer. A focused diagram shows the selected package, providers and consumers with edge direction and reason. Route return edges outside the normal paths. Draw ambiguous links distinctly. Put formats between writers and readers. Label build and optional relationships when that evidence exists.

Allow hiding a transitive shortcut only for presentation. State how many links were collapsed and provide the full relationship list. Do not drop a direct violation or a unique format relationship. Keep cycles visible. Verify printed labels, collision-free bounds, stable ordering and exact reachability on a diamond and a cycle.

## S18 · Slides

Use a title, portfolio overview, one 16:9 architecture sheet per repository and one focused journey from provider to consumer. Private reviews may append a decision slide with evidence and responsible role. Generate the public deck independently. No hidden notes, workspace coordinates or private totals. Split crowded sheets into numbered continuations. After the sheets come the pictures: the cube, then the stills in the folder `--stills` names (`drawings/build.py` makes them). A still may hold no script, link or address. Keep print order and navigation usable without script. Test screen and printed pages against the same selection and ensure no label is clipped.

## Acceptance trial

Use the same tasks and fixtures for the stack, cube and diagrams. Record correctness first, then time to locate the first relevant consumer and identify the reason. Keep the existing agent text trial separate. Compare successful edits and input size before first useful edit. Keep a drawing that improves human decisions even if an agent learns faster from a short text query.
