#!/bin/bash
# Local arm64/x86_64 build, with ad-hoc signatures only. No Apple account use.
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ "$(uname -s)" != Darwin || "$(id -u)" == 0 ]]; then
  echo 'Run as a regular macOS user' >&2
  exit 1
fi
export MACOSX_DEPLOYMENT_TARGET=13.0
export CARGO_TARGET_DIR="$PWD/target"
# Keep local developer paths out of Rust panic locations in distributed binaries.
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$PWD=/afterrun"$'\037'"--remap-path-prefix=$HOME=/builder"
version="$(node -p "require('./package.json').version")"
out="$PWD/target/packages"
mkdir -p "$out"
stage="$(mktemp -d "$CARGO_TARGET_DIR/package.XXXXXXXX")"
trap 'rm -rf -- "$stage"' EXIT
host="$(rustc -vV | sed -n 's/^host: //p')"
pnpm exec tauri build --target "$host" --bundles app --no-sign --ci -- --locked
cargo build --target "$host" --locked --release -p afterrun
app="$CARGO_TARGET_DIR/$host/release/bundle/macos/AfterRun.app"
binary="$CARGO_TARGET_DIR/$host/release/afterrun"
codesign --force --sign - "$app"
codesign --force --sign - "$binary"
codesign --verify --strict --deep "$app"
codesign --verify --strict "$binary"
arch="$(lipo -archs "$binary")"
[[ "$(lipo -archs "$app/Contents/MacOS/afterrun-desktop")" == "$arch" ]]
stem="AfterRun-${version}-macOS-${arch}"
mkdir -p "$stage/disk" "$stage/cli"
ditto "$app" "$stage/disk/AfterRun.app"
ln -s /Applications "$stage/disk/Applications"
ditto "$binary" "$stage/cli/afterrun"
ditto skills "$stage/cli/skills"
cp LICENSE "$stage/cli/"
hdiutil create -quiet -fs HFS+ -format UDZO -volname AfterRun -srcfolder "$stage/disk" "$stage/$stem.dmg"
hdiutil verify -quiet "$stage/$stem.dmg"
COPYFILE_DISABLE=1 tar -czf "$stage/$stem-cli.tar.gz" -C "$stage/cli" afterrun LICENSE skills
(cd "$stage" && shasum -a 256 "$stem.dmg" "$stem-cli.tar.gz" > "$stem.sha256")
mv "$stage/$stem.dmg" "$stage/$stem-cli.tar.gz" "$stage/$stem.sha256" "$out/"
echo "Local build ready in $out. Apple notarization is not included."
