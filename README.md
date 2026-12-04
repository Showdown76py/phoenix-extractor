# phoenix-extractor

Reads the constants and network fingerprints of a Discord Phoenix Linux AppImage.
Phoenix runs unmodified, headless, in a container without network, against a fake Discord.

    ./extract.sh Discord.AppImage [output dir]

To download the newest linux-x64 build listed on sunbird.tools and extract it, if not done yet:

    ./latest.sh [download dir]

`builds/latest-linux-x64/` always holds a copy of the newest linux-x64 build.
The GitHub action `.github/workflows/latest.yml` runs it every 3 hours and commits new builds.

Results go to `builds/<build>/`: `all.json` holds everything, the other files hold one part each.
`builds/index.json` lists every build.
Needs Docker only.
