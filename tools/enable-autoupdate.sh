#!/usr/bin/env bash
# Install tools to ~/.local/share/dynb/tools and enable the hourly user timer.
set -eu
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
DEST="$HOME/.local/share/dynb/tools"
UNITS="$HOME/.config/systemd/user"
mkdir -p "$DEST" "$UNITS"
install -m 755 "$HERE/update.sh" "$DEST/update.sh"
install -m 644 "$HERE/dynb-update.service" "$HERE/dynb-update.timer" "$UNITS/"
systemctl --user daemon-reload
systemctl --user enable --now dynb-update.timer
echo "autoupdate enabled (hourly). Log: ~/.local/state/dynb/update.log"
systemctl --user list-timers dynb-update.timer --no-pager || true
