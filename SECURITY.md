# Security

Report vulnerabilities privately through GitHub's private vulnerability
reporting: open this repository's Security tab and choose "Report a
vulnerability". Please do not open a public issue.

The supported version is `main`.

## Map only what you trust

Agora never changes a repository it maps, but it starts `git`, `cargo` and, for `agora speed`,
`gh` inside it. Those programs follow the settings they find there, and a few settings name a
program to run. Closing this is the first engine step in the [plan](PLAN.md#engine-lane-in-order).
