#!/bin/sh
# ./latest.sh [download dir]
# newest linux-x64 build from sunbird.tools, copied to builds/latest-linux-x64
set -eu
cd_dir=$(dirname "$(realpath "$0")")
dir=$(realpath -m "${1:-$cd_dir/appimages}")
builds="$cd_dir/builds"
page=$(curl -fsSL https://sunbird.tools/)

link=$(printf '%s' "$page" | grep -o 'href="https://dl\.redeem\.saarland/desktop/g[0-9a-f]*/linux-x64\.AppImage"' | head -n 1 | cut -d '"' -f 2)
sha=$(printf '%s' "$page" | grep -o 'linux-x64\.AppImage"[^>]*>[^<]*</a><code[^>]*>[0-9a-f]\{64\}<' | grep -o '[0-9a-f]\{64\}' | head -n 1)
[ -n "$link" ] && [ -n "$sha" ] || { echo "linux-x64 link or SHA-256 not found, the page changed"; exit 1; }
commit=$(basename "$(dirname "$link")")
echo "latest: $commit $sha"

build_of_sha() {
  python3 -c 'import json, sys
index = json.load(open(sys.argv[1]))
print(next((k for k, v in index.items() if v.get("appimage_sha256") == sys.argv[2]), ""))' "$builds/index.json" "$sha" 2>/dev/null || true
}

if [ -n "$(build_of_sha)" ]; then
  echo "already extracted"
else
  mkdir -p "$dir"
  file="$dir/linux-x64_$commit.AppImage"
  if [ ! -f "$file" ] || [ "$(sha256sum "$file" | cut -d ' ' -f 1)" != "$sha" ]; then
    curl -fL --proto =https -o "$file.part" "$link"
    got=$(sha256sum "$file.part" | cut -d ' ' -f 1)
    [ "$got" = "$sha" ] || { echo "bad SHA-256 $got, kept $file.part"; exit 1; }
    mv "$file.part" "$file"
  fi
  echo "downloaded: $file"
  "$cd_dir/extract.sh" "$file" "$builds"
fi

build=$(build_of_sha)
[ -n "$build" ] || { echo "extraction did not add $sha to builds/index.json"; exit 1; }
mkdir -p "$builds/latest-linux-x64"
cp "$builds/$build"/*.json "$builds/latest-linux-x64/"
echo "latest-linux-x64: $build"
