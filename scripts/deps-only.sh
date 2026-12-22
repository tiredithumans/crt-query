#!/usr/bin/env bash
# Check that two releases differ only in their dependencies, by content and not
# by commit title: a commit called "deps:" can still change what the tool does.
#
#   scripts/deps-only.sh <published tag> <new tag>
#
# Exits 0 when everything that changed is a dependency version or cannot reach
# a user's machine, 1 with the reasons when not.
set -euo pipefail

version='^v[0-9]+\.[0-9]+\.[0-9]+$'
[[ "${1:-}" =~ $version && "${2:-}" =~ $version ]] ||
    { echo "usage: scripts/deps-only.sh <published tag> <new tag>" >&2; exit 2; }

# The tags as GitHub has them. A local tag stays on its old commit when the
# tag is deleted and made again elsewhere, and then this would check one
# release while verify-draft.sh checks another.
# The process id keeps two checks in one clone apart.
refs="refs/deps-only/$$"
git fetch --quiet --no-tags origin "+refs/tags/$1:$refs/old" "+refs/tags/$2:$refs/new"
old=$(git rev-parse "$refs/old^{commit}")
new=$(git rev-parse "$refs/new^{commit}")
git update-ref -d "$refs/old"
git update-ref -d "$refs/new"

failed=0
bad() { echo "FAIL  $1"; failed=1; }

git merge-base --is-ancestor "$old" "$new" || bad "$1 is not an ancestor of $2"

# Cargo.toml with every version replaced by "*". Comments and blank lines go:
# neither changes a build. Everything else has to be the same.
manifest() {
    git show "$1:Cargo.toml" | awk '
        /^[[:space:]]*(#|$)/ { next }
        /^\[/ { section = $0 }
        section == "[package]" { sub(/^(version|rust-version) = "[^"]*"/, "VERSION") }
        section ~ /dependencies\]$/ {
            sub(/^[A-Za-z0-9_-]+ = "[^"]*"/, "& VERSION")
            sub(/ = "[^"]*" VERSION/, " = VERSION")
        }
        # Also in a table of its own, [dependencies.NAME], where any other key
        # could name a different crate.
        section ~ /dependencies/ { sub(/version = "[^"]*"/, "version = VERSION") }
        { print }
    '
}

# rust-toolchain.toml without its version.
toolchain() { git show "$1:rust-toolchain.toml" | sed 's/^channel = "[0-9.]*"$/channel = VERSION/'; }

# release.yml without the pins: the action commits and the Rust version. Any
# other line of it decides how the published files are made. Comments stay in:
# inside a `run:` block a line that starts with # can be part of a command.
workflow() {
    git show "$1:.github/workflows/release.yml" | sed \
        -e 's/\(uses: [A-Za-z0-9_./-]*\)@[0-9a-f]\{40\} # v\{0,1\}[0-9][0-9.]*$/\1@PIN/' \
        -e 's/^\( *toolchain: \)[0-9.]*$/\1VERSION/'
}

# What starts a workflow ($2) and what it may write to. One that starts when a
# release is published could still replace the files that were checked.
powers() {
    git show "$1:$2" | awk '
        /^[[:space:]]*(#|$)/ { next }
        { match($0, /^ */); depth = RLENGTH }
        inside && depth <= start { inside = 0 }
        /^on:|^ *permissions:/ && !inside { inside = 1; start = depth }
        inside { print }
    '
}

# $1: file, $2 and $3: what is left of it before and after.
same() {
    [ "$2" = "$3" ] && return
    bad "$1 changed in more than its versions:"
    diff <(echo "$2") <(echo "$3") || true
}

# Each result goes into a variable first, because `set -e` does not see a
# command that fails inside an argument or inside `< <(...)`: a failed `git`
# would leave nothing to compare, and nothing to compare would pass.
# `diff-tree`, because `diff` follows the git settings of the machine.
files=$(git diff-tree -r --name-only --no-renames --ignore-submodules=none "$old" "$new")
while IFS= read -r file; do
    case "$file" in
        '') ;;
        Cargo.toml)
            before=$(manifest "$old")
            after=$(manifest "$new")
            same "$file" "$before" "$after"
            ;;
        rust-toolchain.toml)
            before=$(toolchain "$old")
            after=$(toolchain "$new")
            same "$file" "$before" "$after"
            ;;
        .github/workflows/release.yml)
            before=$(workflow "$old")
            after=$(workflow "$new")
            same "$file" "$before" "$after"
            ;;
        .github/workflows/ci.yml | .github/workflows/codeql.yml | .github/workflows/dependabot-automerge.yml)
            before=$(powers "$old" "$file")
            after=$(powers "$new" "$file")
            [ "$before" = "$after" ] || bad "$file changed what starts it or what it may write to"
            ;;
        # Another workflow or a local action could take part in the release.
        # `scripts` holds these checks: whoever changes them reads the release.
        .github/workflows/* | .github/actions/* | scripts/* | src/*) bad "$file changed" ;;
        # Not part of the binary and not run by an install. The licences are
        # not here, because they are in every archive.
        Cargo.lock | *.md | deny.toml | .cargo/audit.toml | justfile | .gitignore) ;;
        .github/* | .claude/* | tests/*) ;;
        *) bad "$file changed" ;;
    esac
done <<< "$files"

# A dependency from anywhere but crates.io is not a version bump.
sources=$(git show "$new:Cargo.lock" | sed -n '/^source/p' | sort -u)
[ "$sources" = 'source = "registry+https://github.com/rust-lang/crates.io-index"' ] ||
    bad "Cargo.lock takes crates from: $sources"

if [ "$failed" = 0 ]; then result=OK; else result=FAILED; fi
echo "deps-only $result: $1 (${old:0:9}) to $2 (${new:0:9})"
exit "$failed"
