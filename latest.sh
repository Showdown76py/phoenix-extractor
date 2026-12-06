#!/bin/sh
# ./latest.sh [download dir]
# linux-x64 build sunbird recommends (update.sunbird.tools/discord.json), copied to builds/latest-linux-x64
set -eu
cd_dir=$(dirname "$(realpath "$0")")
dir=$(realpath -m "${1:-$cd_dir/appimages}")
builds="$cd_dir/builds"

# "url sha256 size version", empty if the json changed
pin=$(curl -fsSL https://update.sunbird.tools/discord.json | python3 -c 'import json, sys
try:
    d = json.load(sys.stdin)["distros"]["linux-x86_64"]
    print(d["url"], d["sha256"], int(d["size"]), d["version"])
except (KeyError, TypeError, ValueError):
    pass')
set -- $pin
link=${1:-} sha=${2:-} size=${3:-} version=${4:-}
# only discord's own package host, like sunbird's installer
case $link in https://*.dl2.discordapp.net/distro/phoenix/*) ;; *) link= ;; esac
printf '%s' "$sha" | grep -qx '[0-9a-f]\{64\}' || sha=
[ -n "$link" ] && [ -n "$sha" ] || { echo "linux-x86_64 distro not found in discord.json, the format changed"; exit 1; }
echo "latest: $version $sha"

build_of_sha() {
  python3 -c 'import json, sys
index = json.load(open(sys.argv[1]))
print(next((k for k, v in index.items() if v.get("appimage_sha256") == sys.argv[2]), ""))' "$builds/index.json" "$sha" 2>/dev/null || true
}

if [ -n "$(build_of_sha)" ]; then
  echo "already extracted"
else
  mkdir -p "$dir"
  file="$dir/linux-x64_$version.distro"
  if [ ! -f "$file" ] || [ "$(sha256sum "$file" | cut -d ' ' -f 1)" != "$sha" ]; then
    curl -fL --proto =https -o "$file.part" "$link"
    got_size=$(wc -c <"$file.part" | tr -d ' ')
    [ "$got_size" = "$size" ] || { echo "bad size $got_size, kept $file.part"; exit 1; }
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
