# Plan

Each step replaces something done by hand today and is used as soon as it lands.

1. **Map.** Model, sources (git, Cargo), graph, stack layout, terminal renderer.
   Commands: `agora`, `agora status`, `agora map`.
2. **Log.** Each scan appends facts to a hash-chained log; `agora diff` shows what changed.
3. **Check.** Rules over the graph: the layer rule, the house floor, licences, descriptions.
   Duplicate code across repositories.
4. **Draw.** `agora draw`: one static HTML + SVG page of the stack, each part with its kind and a
   one-line explanation, cards on click, zoom from all repositories down to modules.
5. **Catalogue.** `catalogue.json` and a public view of public repositories.
6. **Labels.** Descriptions and layer labels in every mapped crate.

Reserved for later: bench (keep-or-revert experiments), foundry (build, sign, release),
contract (preview, grant, receipt, undo for agents), door (agents query the map).
