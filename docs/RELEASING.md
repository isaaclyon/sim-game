# Release policy

Greenfield releases itself **every Friday at 9:00** (Denver time) if changes are waiting and every check
passes. A GitHub Release marks a snapshot you can build from source. Before 1.0 they are **prereleases**:
previews, not hosted builds. Version 1.0 is the Steam release ([roadmap](ROADMAP.md)).

## The changelog

A change a player would notice adds a file to [`changes/`](../changes/README.md) with the change itself.
[CHANGELOG.md](../CHANGELOG.md) holds released versions only, and only a release adds to it.

## Versions

The version is in the root `Cargo.toml`, and only a release changes it. The entries decide the next one:

| | An entry starts with `Breaking:` | No entry does |
| --- | --- | --- |
| Before 1.0.0 | 0.3.2 to 0.4.0 | 0.3.2 to 0.3.3 |
| From 1.0.0 | 1.4.2 to 2.0.0 | 1.4.2 to 1.5.0 |

Breaking means that towns saved by the last release no longer open. Save files and command logs have
format numbers of their own; a release never changes those.

## How a release happens

A Workbench automation, "Weekly Greenfield release", runs `scripts/release.mjs` in a fresh worktree on the
Mac mini, which has to be on. You can run it yourself at any time, from a clean checkout of the newest
`main`:

```sh
node scripts/release.mjs --dry-run   # the next version and its notes; changes nothing
node scripts/release.mjs             # release it
```

It needs the [build tools](../README.md#get-started), Gitleaks and a signed-in `gh`. It:

1. Stops if `changes/` is empty.
2. Picks the version, and moves the entries to `CHANGELOG.md`.
3. Runs `scripts/check.sh` on exactly what it will push.
4. Commits "Release v<version>", and pushes the commit and its tag together.
5. Publishes the GitHub prerelease with the entries as its notes.

If a check fails, or `main` moves meanwhile, it releases nothing and puts the files back: fix the cause and
run it again, or leave it to the next Friday. If only the last step fails, the next run publishes that
release. Never move or reuse a published tag; fix a bad release with a new one.
