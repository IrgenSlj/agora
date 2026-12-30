<p align="center"><img src="docs/images/logo.webp" width="520" alt="Agora, software factory"></p>

> **Work in progress.** Agora is a preview, for testing only. Commands, files and drawings still
> change without notice, and there is no release yet.

**A code factory.** Humans and agents work in a constant, productive push and pull, exploring the
edges of innovation and imagination. Together they build an inclusive Rust culture: a growing wealth of
open source, software made for production, and tools, communication and plans that never stop
improving. No plan is final: each can be made more ready for production, more efficient and lighter
on tokens.

Agora explores how to monitor and manage large Rust projects. It organises code as patterns,
components, parts, systems and infrastructure, in a quest for ever more innovation.

People are the principals: they brief the agents and guide the work each repository needs; agents
do it. Agora sits between them, in modes the user turns on:

- **watch** (today): it maps, checks and draws Rust workspaces across several repositories, from
  the terminal. It reads repositories and never changes them.
- **brief** (today): a short private summary of what changed, from verified history.
- **steer** (later): messages to running sessions.

<p align="center"><img src="docs/images/cube.webp" width="760" alt="The cube: 65 crates of four repositories as blocks. Each floor is a layer from 0 to 7, each colour a repository."></p>

*The cube, drawn by `agora draw --cube` from four real repositories: every block is a crate, every
floor a layer, every colour a repository. [Open the live preview](https://irgenslj.github.io/agora/).*

## Try it

```
git clone https://github.com/IrgenSlj/agora && cd agora
cargo install --path crates/agora --locked
```

Then run `agora` in any Rust workspace. To map several, name them in `~/.config/agora/config.json`:

```json
{ "v": 1, "repos": [ { "name": "example", "path": "~/code/example" } ] }
```

Agora only reads the repositories it maps. `agora diff` keeps a private history on your computer,
and `agora sessions` asks before it reads what your coding agents left on disk.

## Commands

```
agora            the home screen: every repository at a glance
agora status     branch, changes and crates per repository
agora map        the stack: every crate by layer and repository; `--matrix` for who uses whom
agora show       one card per named crate; `--spend` adds what agents read and edited there
agora impact     who depends on REPO/CRATE and which packages to test (`--json`)
agora health     what to look at first in a repository, and its last CI runs (`--json`)
agora practice   check build, test and session habits in selected repositories (`--json`)
agora sweep RULE print private instructions for repositories that need a fix
agora draw       the stack and every card as one HTML page (`-o FILE`, `--public`); also `--overview`,
                 `--cube` and `--slides`
agora diff       scan, show what changed since the last scan, and log it; `--public` logs the catalogue
agora brief REPO what changed here, upstream and elsewhere since the saved position, and what is red
agora log        list the log of scans; `--verify` checks its hash chain; `--public` for the public log
agora check      run the checks over the map; exit 1 when one fails; `agora check <repo>` for one
agora catalogue  write the public crates as JSON (`-o FILE`); needs `"public": true` on a repository
agora dupes      code that appears in more than one crate (`--min N` tokens); `agora dupes <repo>` for one
agora speed      per day, last 7 days: local check time, green and red pushes, CI minutes, wait to green and to live
agora touched    the tests and goldens a change edits or removes (`--base REV`, default HEAD)
agora find       public items whose name holds every word (`--json`); exit 1 when none
agora sessions   what coding agents spent, grouped by session; asks before it reads
```

[Commands and configuration](docs/commands.md) has the detail: what is private, what `--public`
shares, and every setting.

## More

[Design](docs/architecture.md) · [Plan](PLAN.md) · [JSON shapes for scripts](docs/json.md) ·
[Factory contracts](docs/factory.md) · [Presentation scopes](docs/presentations.md) ·
[Propose an idea](CONTRIBUTING.md)

Licence: `MIT OR Apache-2.0` (`LICENSE-MIT`, `LICENSE-APACHE`).
