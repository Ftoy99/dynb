#!/usr/bin/env bash
# Install or upgrade the dynb wallpaper plugin for the current user.
set -e
cd "$(dirname "$0")"
if kpackagetool6 --type Plasma/Wallpaper --show org.ftoy.dynb >/dev/null 2>&1; then
  kpackagetool6 --type Plasma/Wallpaper --upgrade package
else
  kpackagetool6 --type Plasma/Wallpaper --install package
fi
echo "Installed. Pick 'dynb' in Desktop and Wallpaper settings, or run ./apply.sh"
