#!/bin/bash
# Publish a reviewed local Apple Silicon bundle. Never stage packages on main.
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(node -p "require('./package.json').version")
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]
tag="v$version"
stem="AfterRun-$version-macOS-arm64"
out="$PWD/target/packages"
[[ "$(git branch --show-current)" = main && -z "$(git status --porcelain)" ]]
[[ -f "docs/releases/$tag.md" && ! -e payload ]]
source_commit=$(git rev-parse HEAD)
[[ "$(git ls-remote origin refs/heads/main | cut -f1)" = "$source_commit" ]]
[[ -z "$(git ls-remote origin "refs/tags/$tag" "refs/tags/afterrun-upload-$tag")" ]]
(cd "$out" && shasum -a 256 "$stem.dmg" "$stem-cli.tar.gz" | cmp - "$stem.sha256")
[[ "${1:-}" = "--publish-$tag" ]] || { echo "Review the DMG and CLI, then pass --publish-$tag to publish."; exit 1; }

# Transport only the three named public assets in an isolated index.
work=$(mktemp -d "$PWD/target/preview.XXXXXXXX")
trap 'rm -f "$work/index" "$work/index.lock"; rmdir "$work"' EXIT
export GIT_INDEX_FILE="$work/index"
git read-tree "$source_commit"
for file in "$stem.dmg" "$stem-cli.tar.gz" "$stem.sha256"; do
  [[ -f "$out/$file" && ! -L "$out/$file" ]]
  blob=$(git hash-object -w -- "$out/$file")
  git update-index --add --cacheinfo "100644,$blob,payload/$file"
done
packet=$(git commit-tree "$(git write-tree)" -p "$source_commit" -m "Transfer verified macOS assets for $tag")
echo "Upload commit $packet"
git push --atomic origin "$source_commit:refs/tags/$tag" "$packet:refs/tags/afterrun-upload-$tag"
echo "After verifying downloads, remove only the temporary afterrun-upload-$tag tag at $packet."
