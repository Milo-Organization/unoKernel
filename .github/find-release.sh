#!/usr/bin/env bash
# Looks for a line like "Release: 0.2.0" in the messages of the commits that
# were just pushed, and checks that the release is ready to be made.
#
#   find-release.sh <commit before the push> <commit after the push>
#
# Prints the version and the commit, or nothing if no release was asked for.
set -euo pipefail

before=$1
after=$2

fail() {
    echo "::error::$1" >&2
    exit 1
}

# There is no earlier commit to compare with for a new or rewritten branch.
if git merge-base --is-ancestor "$before" "$after" 2>/dev/null; then
    commits=$(git rev-list "$before..$after")
else
    commits=$(git rev-parse "$after")
fi

for commit in $commits; do # newest first
    line=$(git log -1 --format=%B "$commit" | tr -d '\r' | grep -iE '^release: *v?[0-9]' | tail -n 1 || true)
    [ -n "$line" ] || continue

    version=$(sed -E 's/^[^:]*: *[vV]?//; s/ *$//' <<< "$line")
    [[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] ||
        fail "'$line' is not a version like 0.2.0."
    package=$(git show "$commit:Cargo.toml" | sed -nE 's/^version = "(.*)"$/\1/p')
    [ "$package" = "$version" ] ||
        fail "The commit asks for release $version, but Cargo.toml says $package."
    git cat-file -e "$commit:releases/$version/notes.md" 2>/dev/null ||
        fail "The release notes are missing. Add releases/$version/notes.md."
    if git rev-parse -q --verify "refs/tags/$version" > /dev/null; then
        fail "Version $version was released already."
    fi

    echo "version=$version"
    echo "commit=$commit"
    exit 0
done
echo "No release was asked for." >&2
