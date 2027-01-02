# Changelog entries

Each change a player would notice adds one file here, in the same commit or branch. Separate files keep
branches from conflicting. The weekly release moves every entry to [CHANGELOG.md](../CHANGELOG.md),
breaking ones first, and deletes the files.

Name the file after the change, in lowercase with hyphens, such as `night-buses.md`. It holds one bullet,
or a few when one change does several things:

```markdown
- **Night buses:** Lines run until two in the morning if you pay for it. Set it on the line's card.
```

- Say what the player can do or will see now, not how it was built. No headings or blank lines; indent a
  wrapped line by two spaces.
- Start with `Breaking:` if towns saved by the last release stop opening, and say so.
- To change an entry that isn't released yet, edit its file.
- Leave out fixes to something that isn't released yet, and work nobody playing would notice.

`scripts/check.sh` checks the format. The rules are in the [release policy](../docs/RELEASING.md).
