# Agora

Agora maps, checks and draws Rust workspaces across several repositories, from the terminal.
It reads repositories and never changes them.

```
agora           the home screen: every repository at a glance
agora status    branch, changes and crates per repository
agora map       the stack: every crate by layer and repository
```

Status: early. See `PLAN.md` for the steps and `docs/architecture.md` for the design.

Configuration lives in `~/.config/agora/config.json` (or `$AGORA_CONFIG`):

```json
{ "v": 1, "repos": [ { "name": "example", "path": "~/code/example" } ] }
```

Without it, Agora maps the current directory.

To place crates of a repository Agora only reads, add a `plates` member. A plate is a layer
number from 0 to 7, or an object with `layer` and an optional `kind`. A crate's own
`[package.metadata.agora]` always wins over its plate.

```json
{ "v": 1,
  "repos": [ { "name": "alpha", "path": "~/alpha" } ],
  "plates": {
    "alpha": { "alpha-core": 1, "alpha-daemon": { "layer": 4, "kind": "machine" } }
  } }
```

`agora draw -o stack.html` writes the stack and a card for every crate as one HTML page. It has
no script and makes no network request. To set its headings in a font you own, add a `font`
member with the path of a font file (`woff2`, `woff`, `ttf` or `otf`). Agora reads the file when
it draws and embeds it in the page. It never stores it. Without it, or if the file cannot be
read, headings use a monospace face.

```json
{ "v": 1,
  "repos": [ { "name": "alpha", "path": "~/alpha" } ],
  "font": "~/fonts/YourFont.woff2" }
```

`feed/revocations.json` stays here because published versions of the earlier TypeScript tool
(`agora-hub` on npm, tag `v0.7.0`) download it from this branch.

Licence: `MIT OR Apache-2.0` (`LICENSE-MIT`, `LICENSE-APACHE`).
