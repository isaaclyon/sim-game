# Release policy

GitHub Releases mark snapshots of the browser game you can build from source. Before
1.0, publish them as **prereleases**: they are previews, not hosted builds or promises
of save compatibility. The first preview is `v0.0.1`. Version 1.0 is reserved for the
Steam release, as described in the [roadmap](ROADMAP.md).

## Choosing a version

- Use `MAJOR.MINOR.PATCH` and prefix Git tags with `v`. Before 1.0, increment the
  minor version for substantial gameplay additions or incompatible changes. Increment
  the patch version for fixes and small, compatible improvements. Skip a release for
  internal-only changes unless they matter to people building or running the game.
- Match the version in the root `Cargo.toml` and both workspace entries in
  `Cargo.lock`. The Rust crates and web package are private; do not publish them to
  package registries.
- The save format and command log format have their own version numbers. Do not bump
  them for a release alone. If old saves or shared cities won't open, say so in the
  changelog and the release notes. State which save format the release reads.

## Cutting a release

1. Open a release pull request. Set the version and refresh `Cargo.lock` with Cargo.
   Move the relevant [Unreleased notes](../CHANGELOG.md#unreleased) into a dated
   `## [X.Y.Z] - YYYY-MM-DD` section (UTC), leaving an empty Unreleased heading at the
   top. Summarize player-facing changes rather than listing commits.
2. Install the [build prerequisites](../README.md#run) and Gitleaks, then run
   `(cd web && npm ci)` from the repository root. Run `scripts/check.sh` and
   `(cd web && npm run build)`. Merge only after the pull request checks pass.
   Wait for CI, including the production build, to pass on the exact `main` commit
   you will release.
3. Create an annotated tag on that checked commit. Publish a GitHub prerelease with the
   dated changelog entry as its notes. Include only GitHub's source archives; publishing
   a playable build or deploying the game is a separate step.

   From the repository root, set `version` to the chosen release number without the
   `v`, and `sha` to the verified commit on `main`. Save the notes as Markdown
   and set `notes_file` to their path. Then run:

   ```sh
   (
     set -eu
     tag="v$version"
     git tag -a "$tag" "$sha" -m "Release $tag"
     git push origin "refs/tags/$tag"
     remote_tag=$(git ls-remote --exit-code origin "refs/tags/$tag^{}")
     test "$(printf '%s\n' "$remote_tag" | cut -f1)" = "$sha"
     gh release create "$tag" --verify-tag --prerelease --latest=false \
       --title "$tag" --notes-file "$notes_file"
   )
   ```

4. Verify that the public release points to the checked commit and that the notes
   include any save compatibility warning. Do not move or reuse a published tag.
   Fix a bad release with a new version.
