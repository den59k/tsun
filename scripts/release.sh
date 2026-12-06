#!/usr/bin/env bash
# Publishes a release of tsun: `bash scripts/release.sh [version] [--dry-run]`.
#
#   bash scripts/release.sh            releases the version Cargo.toml has
#   bash scripts/release.sh 0.2.0      sets the version first (Cargo.toml, Cargo.lock; one commit)
#   bash scripts/release.sh --dry-run  checks everything and says what it would do
#
# It makes sure of what a release by hand gets wrong: the tree is clean, the branch is main, the
# commit is the one GitHub's main has (it pushes main when it is behind), the tag is new, and the
# tag is put on that very commit. Then `gh release create` publishes the release, and the release
# workflow (.github/workflows/release.yml) builds the binaries and attaches them.
set -euo pipefail
cd "$(dirname "$0")/.."

version=""; dry=0
for a in "$@"; do
  case "$a" in
    --dry-run) dry=1 ;;
    -*) echo "unknown option $a" >&2; exit 2 ;;
    *) version="${a#v}" ;;
  esac
done
say() { printf '%s\n' "$*"; }
die() { printf 'release: %s\n' "$*" >&2; exit 1; }
run() { if [ "$dry" = 1 ]; then say "  would run: $*"; else "$@"; fi; }

command -v gh >/dev/null || die "gh (the GitHub CLI) is not installed"
[ "$(git rev-parse --abbrev-ref HEAD)" = main ] || die "not on main"
[ -z "$(git status --porcelain)" ] || die "the working tree has changes: commit or drop them first"

current=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
[ -n "$current" ] || die "no version in Cargo.toml"
if [ -n "$version" ] && [ "$version" != "$current" ]; then
  [[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+([-+].+)?$ ]] || die "\"$version\" is not a version (1.2.3)"
  say "version $current -> $version"
  if [ "$dry" = 0 ]; then
    sed -i "0,/^version = \"$current\"/s//version = \"$version\"/" Cargo.toml
    # tsun's own entry in the lock file: the line after its name.
    sed -i "/^name = \"tsun\"$/{n;s/^version = \"$current\"/version = \"$version\"/}" Cargo.lock
    cargo metadata --locked --offline --format-version 1 >/dev/null || die "Cargo.lock does not fit Cargo.toml after the change"
    git commit -q -am "release: v$version"
  else
    say "  would set the version in Cargo.toml and Cargo.lock and commit \"release: v$version\""
  fi
else
  version="$current"
fi
tag="v$version"

git remote get-url origin >/dev/null 2>&1 || die "no remote named origin"
head=$(git rev-parse HEAD)
remote=$(git ls-remote origin refs/heads/main | cut -f1)
if [ "$remote" != "$head" ]; then
  if [ -n "$remote" ] && ! git merge-base --is-ancestor "$remote" "$head" 2>/dev/null; then
    die "GitHub's main ($remote) is not behind this commit: fetch and sort it out first"
  fi
  say "GitHub's main is behind: pushing main"
  run git push origin main
  [ "$dry" = 1 ] || [ "$(git ls-remote origin refs/heads/main | cut -f1)" = "$head" ] || die "the push did not land"
fi
[ -z "$(git ls-remote origin "refs/tags/$tag")" ] || die "the tag $tag is already on GitHub: a released version is not released again, take the next one"

say "releasing $tag at $(git rev-parse --short HEAD): $(git log -1 --format=%s)"
run gh release create "$tag" --target "$head" --title "$tag" --generate-notes
[ "$dry" = 1 ] && { say "dry run: nothing was changed"; exit 0; }
say "published. The binaries are being built:"
say "  gh run watch \$(gh run list --workflow release --limit 1 --json databaseId --jq '.[0].databaseId')"
say "  gh release view $tag --web"
