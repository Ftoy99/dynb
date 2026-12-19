#!/usr/bin/env bash
# Disable and remove the dynb update timer. Leaves the installed wallpaper alone.
set -eu
systemctl --user disable --now dynb-update.timer 2>/dev/null || true
rm -f "$HOME/.config/systemd/user/dynb-update.service" "$HOME/.config/systemd/user/dynb-update.timer"
rm -f "$HOME/.local/share/dynb/tools/update.sh"
systemctl --user daemon-reload
echo "autoupdate disabled"
