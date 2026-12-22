#!/usr/bin/env bash
# Check that a release holds exactly what its tag built, before it is published.
#
#   scripts/verify-draft.sh vX.Y.Z
#
# Works on a draft and on a published release, so it can be tried on any tag.
# It downloads every file and changes nothing. The downloaded binaries are
# never run.
#
# Every check reports, then the script exits 1 if any failed.
set -euo pipefail

# Either of these makes `gh` colour the JSON it writes to a file.
unset CLICOLOR_FORCE GH_FORCE_TTY

REPO="tiredithumans/crt-query"
WORKFLOW=".github/workflows/release.yml"

tag="${1:-}"
[[ "$tag" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] ||
    { echo "usage: scripts/verify-draft.sh vX.Y.Z" >&2; exit 2; }

# The process id and the empty refmap keep two checks in one clone apart.
refs="refs/verify-draft/$$"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"; git update-ref -d "$refs/main"; git update-ref -d "$refs/tag"' EXIT
failed=0
ok() { echo "ok    $1"; }
bad() { echo "FAIL  $1"; failed=1; }

[ "$(git rev-parse --is-shallow-repository)" = false ] ||
    { echo "needs a full clone: a shallow one cannot tell what is on main" >&2; exit 2; }

# The tag and the branch as GitHub has them, by their full names: a local tag
# could be on another commit, and a tag called `main` would win over the branch.
git fetch --quiet --no-tags --refmap= origin \
    "+refs/heads/main:$refs/main" "+refs/tags/$tag:$refs/tag"
commit=$(git rev-parse "$refs/tag^{commit}")
main=$(git rev-parse "$refs/main")
if git merge-base --is-ancestor "$commit" "$main"; then
    ok "$tag is commit ${commit:0:9}, which is on main"
else
    bad "$tag is commit ${commit:0:9}, which is not on main"
fi

version=$(git show "$commit:Cargo.toml" | sed -n 's/^version = "\(.*\)"/\1/p' | head -1)
if [ "v$version" = "$tag" ]; then ok "Cargo.toml says $version"; else bad "Cargo.toml says $version"; fi

# GitHub allows a draft and a published release on one tag, and `gh` then shows
# only one of them.
releases=$(gh api --paginate "repos/$REPO/releases?per_page=100" \
    --jq ".[] | select(.tag_name == \"$tag\") | if .draft then \"draft\" else \"published\" end")
case "$releases" in
    draft | published) ok "one release has this tag: $releases" ;;
    *) bad "releases with this tag: ${releases//$'\n'/, }" ;;
esac

gh release view "$tag" -R "$REPO" --json name,body,isPrerelease,assets > "$tmp/release.json"
if [ "$(jq -r '"\(.name) \(.isPrerelease)"' "$tmp/release.json")" = "$tag false" ]; then
    ok "titled $tag, not a pre-release"
else
    bad "title and pre-release flag: $(jq -r '"\(.name) \(.isPrerelease)"' "$tmp/release.json")"
fi

# The notes are the changelog section. release.yml ends its cut at the first
# link definition; this one only leaves such lines out, so a definition in the
# middle of a section shows as a difference and not as shorter notes.
git show "$commit:CHANGELOG.md" | awk -v v="$version" '
    $0 ~ "^## \\[" v "\\] - " { inside = 1; next }
    /^## \[/                  { inside = 0 }
    /^\[[^]]+\]: +(https?:|<)/ { next }
    inside                    { print }
' > "$tmp/changelog"
jq -r .body "$tmp/release.json" | tr -d '\r' > "$tmp/notes"
if ! grep -q '[^[:space:]]' "$tmp/changelog"; then
    bad "CHANGELOG.md has no text for $version"
elif diff -B "$tmp/changelog" "$tmp/notes" > "$tmp/notes.diff"; then
    ok "the notes are the changelog section"
else
    bad "the notes differ from the changelog section:"
    cat "$tmp/notes.diff"
fi

# One archive for every target in the build matrix of the tag's own workflow.
git show "$commit:$WORKFLOW" | sed -n 's/^ *- target: *//p' | while read -r target; do
    case "$target" in
        *-windows-*) echo "crt-query-$tag-$target.zip" ;;
        *) echo "crt-query-$tag-$target.tar.gz" ;;
    esac
done | sort > "$tmp/archives"
{ cat "$tmp/archives"; echo SHA256SUMS; } | sort > "$tmp/expected"
jq -r '.assets[].name' "$tmp/release.json" | sort > "$tmp/actual"
if [ ! -s "$tmp/archives" ]; then
    bad "no build targets found in $WORKFLOW"
elif diff "$tmp/expected" "$tmp/actual" > "$tmp/assets.diff"; then
    ok "$(wc -l < "$tmp/archives" | tr -d ' ') archives and SHA256SUMS, nothing else"
else
    bad "files, < is expected and > is there:"
    cat "$tmp/assets.diff"
fi

mkdir "$tmp/files"
gh release download "$tag" -R "$REPO" --dir "$tmp/files"

if command -v sha256sum > /dev/null; then sha256=(sha256sum); else sha256=(shasum -a 256); fi
if [ ! -f "$tmp/files/SHA256SUMS" ]; then
    bad "no SHA256SUMS to check against"
else
    sed 's/^[0-9a-f]* [ *]\(\.\/\)\{0,1\}//' "$tmp/files/SHA256SUMS" | sort > "$tmp/summed"
    if ! diff "$tmp/archives" "$tmp/summed" > "$tmp/summed.diff"; then
        bad "SHA256SUMS, < is expected and > is listed:"
        cat "$tmp/summed.diff"
    elif (cd "$tmp/files" && "${sha256[@]}" --strict -c SHA256SUMS) > "$tmp/sums" 2>&1; then
        ok "every archive matches its line in SHA256SUMS"
    else
        bad "checksums:"
        grep -v ': OK$' "$tmp/sums" || true
    fi
fi

# The attestation is the one proof that does not come from the release page: it
# is signed by the workflow run. `gh` prints nothing without a terminal, so only
# the exit code counts.
attested=0
for file in "$tmp"/files/*; do
    name=$(basename "$file")
    if gh attestation verify "$file" --repo "$REPO" \
        --signer-workflow "$REPO/$WORKFLOW" --deny-self-hosted-runners \
        --source-ref "refs/tags/$tag" --source-digest "$commit" > "$tmp/attest" 2>&1; then
        attested=$((attested + 1))
    else
        bad "attestation of $name: $(tail -1 "$tmp/attest")"
    fi
done
if [ "$attested" -gt 0 ] && [ "$attested" = "$(wc -l < "$tmp/expected" | tr -d ' ')" ]; then
    ok "all $attested files were built by $WORKFLOW from that commit"
else
    bad "$attested files have a valid attestation"
fi

# Last, so that a build which started during the checks is seen. A push run is
# one that builds the files. Publishing starts another run on the same tag, and
# that one builds nothing. A tag that was made twice has two push runs, and the
# slower one would replace the files.
runs=$(gh run list -R "$REPO" --workflow release.yml --branch "$tag" --limit 100 \
    --json databaseId,event,status,conclusion,headSha \
    --jq '.[] | "\(.event) \(.databaseId) \(.status) \(.conclusion) \(.headSha)"')
run=$(awk '$1 == "push" { print; exit }' <<< "$runs")
if [[ "$run" == *" completed success $commit" ]]; then
    ok "build run $(cut -d ' ' -f 2 <<< "$run") succeeded on that commit"
else
    bad "build run: ${run:-none found}"
fi
going=$(awk '$1 != "release" && $3 != "completed" { print $2 }' <<< "$runs")
if [ -z "$going" ]; then
    ok "no other build is going for this tag"
else
    bad "still building for this tag: run ${going//$'\n'/, }"
fi

if [ "$failed" = 0 ]; then echo "verify-draft OK: $tag"; else echo "verify-draft FAILED: $tag"; fi
exit "$failed"
