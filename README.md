# phoenix-extractor

Reads the constants and network fingerprints of a Discord Phoenix Linux build,
either an AppImage or a `full.distro` package from Discord's CDN.
Phoenix runs unmodified, headless, in a container without network, against a fake Discord.

    ./extract.sh <Discord.AppImage | full.distro> [output dir]

To download the linux-x64 build Sunbird recommends (`update.sunbird.tools/discord.json`) and extract it, if not done yet:

    ./latest.sh [download dir]

`builds/latest-linux-x64/` always holds a copy of the newest linux-x64 build.
The GitHub action `.github/workflows/latest.yml` runs it every 3 hours and commits new builds.

Results go to `builds/<build>/`: `all.json` holds everything, the other files hold one part each.
`builds/index.json` lists every build.
Needs Docker only.
