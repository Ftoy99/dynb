#!/usr/bin/env bash
# Set dynb as the wallpaper plugin on every desktop of the running Plasma session.
set -e
qdbus6 org.kde.plasmashell /PlasmaShell org.kde.PlasmaShell.evaluateScript '
for (var d of desktops()) {
  d.wallpaperPlugin = "org.ftoy.dynb";
  d.currentConfigGroup = ["Wallpaper", "org.ftoy.dynb", "General"];
}'
