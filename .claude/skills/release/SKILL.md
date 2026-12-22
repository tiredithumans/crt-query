---
name: release
description: Cut and publish a release — bump the version, sync the lockfile, finalize CHANGELOG.md [Unreleased] → [X.Y.Z], release PR, tag the merge commit, verify the draft's binaries and checksums, publish on human sign-off (the maintenance run has its own rule for its dependency-only drafts). Use when the user says "release", "cut a release", "bump version", or asks to publish a new version.
argument-hint: "[bump type: patch, minor, major]"
---

# Release — bump → lockfile → changelog → PR → tag → draft → publish

The pipeline: release PR onto `main` → annotated `vX.Y.Z` tag on the **merge commit** →
`.github/workflows/release.yml` builds eight target binaries and assembles a **draft** release with
`SHA256SUMS` → a human publishes it, or the maintenance run does when nothing but dependencies
and the pinned Rust version changed. Publishing is the only step that reaches users.

`main` is protected — never commit to it directly; everything lands via the release PR.

## 0. Determine the bump type

Use the argument if given. Otherwise read the commits since the last tag
(`git log $(git describe --tags --abbrev=0)..HEAD --oneline`):

- breaking change (`!` type, or a `**Breaking:**` changelog entry) → major
- any `feat:` → minor
- only `fix:` / `chore:` / `docs:` / `deps:` / `ci:` → patch

Pre-1.0 note: while the version is `0.x`, a breaking change bumps the **minor**.

## 1. Bump the version

One manifest, one place: `version` under `[package]` in `Cargo.toml`. The `guard` job in
`release.yml` fails the whole build if the tag and this value disagree.

## 2. Sync the lockfile

Every gate runs `--locked`, so a stale lockfile fails CI right after a version bump:

```sh
cargo update --workspace   # touches only the crt-query version line, no dep churn
```

Do not run a full `cargo build` just to refresh the lock.

## 3. Finalize the changelog

- Tighten any `[Unreleased]` entry that breaks CONTRIBUTING.md § Writing changelog entries (one
  sentence, user-visible effect, PR number, `**Breaking:**` on contract changes). These lines become
  the release notes verbatim.
- Roll `## [Unreleased]` into `## [X.Y.Z] - YYYY-MM-DD` — **no `v` prefix, ASCII hyphen**
  (e.g. `## [0.2.0] - 2026-09-02`). This exact shape is load-bearing twice over: the `guard` job
  greps for it and fails without it, and the `draft` job extracts the release notes by matching it.
- Add a fresh empty `## [Unreleased]` stub above the new section.
- Update the link definitions at the bottom of the file.

## 4. Verify, commit, PR

```sh
just verify-full                       # full CI parity, incl. audit + deny
git checkout -b release/vX.Y.Z
git commit -m "chore: release vX.Y.Z"
git push -u origin release/vX.Y.Z
gh pr create --base main --title "chore: release vX.Y.Z" --body …
```

Run `verify-full`, not `verify`: the release re-runs the RustSec scan against this exact lockfile,
so catching a fresh advisory locally saves a whole cut cycle.

## 5. Wait for every check, macOS too, then merge

`Test (macos-latest)` is not required to merge other PRs, but it is for this one: after the tag,
`release.yml` builds for two Mac targets, and a break found there costs a re-cut. Branch protection
wants an up-to-date branch, so the job ran on the files the tag will hold. `cancelled` with the
annotation "not acquired by Runner" means that GitHub had no Mac for it: `gh run rerun <run> --failed`
and wait again, up to three times. Still none: do not merge, and ask the owner whether to try later
or to release without that check.

Watch with `gh pr checks <num> --watch`, or poll `gh pr view <num> --json statusCheckRollup` in a
background loop (~45s apart). If the branch goes behind, `gh pr update-branch <num>` and re-wait.

`gh pr merge <num> --squash --delete-branch`. Never `--admin`.

## 6. Tag the merge commit

```sh
git checkout main && git pull origin main
git tag -a vX.Y.Z -m "vX.Y.Z" <merge-sha>   # the MERGE COMMIT on main, not the branch head
git push origin vX.Y.Z
```

The tag push triggers `release.yml`: `guard` (tag ↔ manifest ↔ changelog) → an 8-target build matrix
→ a **draft** release.

## 7. Verify the draft

```sh
just verify-draft vX.Y.Z               # about half a minute; prints ok or FAIL for each check
```

It checks the draft against the tag: the build run, the exact set of files (one archive for each
target in `release.yml`'s matrix, plus `SHA256SUMS`), every checksum, the build-provenance attestation
of every file, and the notes against `CHANGELOG.md`. Any `FAIL` means the draft is not published.

## 8. Publish — ONLY on explicit human instruction

The one exception is the maintenance run's own dependency-only draft, under the "Publish" rule in
`.claude/skills/maintain` §4.

```sh
gh release edit vX.Y.Z --draft=false --latest
```

Never `gh release create`: the workflow already made the draft, and a second release would bypass
the assembled assets and checksums.

## 9. Homebrew formula — automated, but confirm it ran

Publishing fires `release: published`, which runs the `tap` job in `release.yml`. That job
regenerates the formula from the published `SHA256SUMS`, verifies it, and pushes it to
`tiredithumans/homebrew-tap` as `Formula/crt-query.rb`. Nothing to do by hand — but it is the step
that reaches `brew install` users, so check it actually ran:

```sh
gh run list --workflow=release.yml --event release --branch vX.Y.Z --limit 1   # wait until it is there and completed
gh api repos/tiredithumans/homebrew-tap/contents/Formula/crt-query.rb -q .content \
  | base64 -d | grep -m1 'url "'                   # should name the version just published
```

It needs the `TAP_TOKEN` secret (a fine-grained PAT with Contents: read and write on the tap). If
that is missing the job fails loudly on its first step and the tap is left untouched — the release
itself is already published and unaffected.

To re-sync without cutting a release — after fixing a token, say:

```sh
gh workflow run release.yml -f tap_only=true       # skips the build; syncs from the latest release
```

The local `just homebrew-formula` still exists as a fallback and for inspecting the generated file.
It writes `packaging/homebrew/crt-query.rb`, which is gitignored: the tap is the only copy anyone
installs from, and the `tap` job never writes the file back to this repo, so there is nothing to
commit here after a release. Copying it into the tap by hand is only necessary if the automation is
broken.

Why it hangs off publish rather than the tag push: `generate.sh` copies every checksum out of the
release's own `SHA256SUMS`, fetched over the public download URL, which serves nothing for a draft.

Homebrew runs the installed binary at install time (`generate_completions_from_executable`) and again
in `test do`, so the formula must only call subcommands that exist in the release it points at —
never one that only exists on `main`. The `tap` job now enforces this by downloading the published
Linux archive and making exactly those calls before it pushes anything.

## Re-cut pattern (broken draft, not yet published)

1. Fix on a **new** branch; PR + merge as usual (steps 4–5).
2. Delete the stale draft and tag:
   `gh release delete vX.Y.Z --yes && git push origin :refs/tags/vX.Y.Z && git tag -d vX.Y.Z`
3. Re-tag the new merge commit (step 6). Reusing the version number is fine — the first draft never
   published.

Never re-point a pushed tag with a force-push.

## Output format

```
release: v0.2.0 (minor)

✅ version bumped (Cargo.toml) · lockfile synced
✅ CHANGELOG [Unreleased] → [0.2.0] - 2026-09-02
✅ verify-full green · PR #NN merged · tagged v0.2.0 on <merge-sha>
✅ draft verified (just verify-draft)

⏸ awaiting human sign-off, then:
   gh release edit v0.2.0 --draft=false --latest
```

## Failure handling

- `just verify-full` fails → stop and report the failing gate.
- `guard` fails (tag/manifest/changelog drift) → fix on a new branch, then use the re-cut pattern.
- A build leg fails → the draft is incomplete; re-cut rather than publishing a partial asset set.
- Tag already exists → re-cut pattern; never overwrite silently.
