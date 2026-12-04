#!/bin/sh
# ./extract.sh Discord.AppImage [output dir]
set -eu
cd_dir=$(dirname "$(realpath "$0")")
[ $# -ge 1 ] || { echo "usage: $0 Discord.AppImage [output dir]"; exit 1; }
app=$(realpath "$1")
out=$(realpath -m "${2:-$cd_dir/builds}")
mkdir -p "$out"
docker build --network host -q -t phoenix-extractor "$cd_dir" >/dev/null
docker run --rm --init --network none --shm-size 1g \
  -e APPIMAGE_NAME="$(basename "$app")" \
  -v "$app":/input.AppImage:ro -v "$out":/builds phoenix-extractor /input.AppImage /builds
