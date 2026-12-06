#!/bin/sh
# ./extract.sh <Discord.AppImage | full.distro> [output dir]
set -eu
cd_dir=$(dirname "$(realpath "$0")")
[ $# -ge 1 ] || { echo "usage: $0 <Discord.AppImage | full.distro> [output dir]"; exit 1; }
package=$(realpath "$1")
out=$(realpath -m "${2:-$cd_dir/builds}")
mkdir -p "$out"
docker build --network host -q -t phoenix-extractor "$cd_dir" >/dev/null
docker run --rm --init --network none --shm-size 1g \
  -e PACKAGE_NAME="$(basename "$package")" \
  -v "$package":/input:ro -v "$out":/builds phoenix-extractor /input /builds
