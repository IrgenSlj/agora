# Plan

Each step replaces something done by hand today and is used as soon as it lands.

1. **Map.** Done: model, sources (git, Cargo), graph, stack layout, terminal renderer.
   Commands: `agora`, `agora status`, `agora map`.
   - Next for the map: show a repository's shared crate prefix once in the column head;
     wrap long layer names instead of cutting them; put labelled repositories first.
   - The terminal logo is one constant in `agora-term`; it will be redrawn from the Confu
     typeface shapes.
2. **Log.** Each scan appends facts to a hash-chained log; `agora diff` shows what changed.
3. **Check.** Rules over the graph: the layer rule, the house floor, licences, descriptions.
   Duplicate code across repositories.
4. **Draw.** `agora draw`: one static HTML + SVG page of the stack, each part with its kind and a
   one-line explanation, cards on click, zoom from all repositories down to modules. Headings in
   Confu (SIL Open Font License), text in a monospace face, a green phosphor screen.
5. **Show.** `agora show <crate>`: a part card with kind, layer, depth, description, what it
   uses and what uses it, outside crates, modules, and how to add a missing label.
6. **Catalogue.** `catalogue.json` and a public view of public repositories.
7. **Labels.** Descriptions and layer labels in every mapped crate.

Reserved for later: bench (keep-or-revert experiments), foundry (build, sign, release),
contract (preview, grant, receipt, undo for agents), door (agents query the map).
