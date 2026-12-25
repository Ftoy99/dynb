# AGENTS.md: installing dynb

For AI agents installing dynb for a user (Linux). Changing the code of this repo instead: read `CLAUDE.md`.

```sh
curl -fsSL https://raw.githubusercontent.com/Ftoy99/dynb/main/engine/hyprland/install.sh -o /tmp/dynb-install.sh
bash /tmp/dynb-install.sh check      # what is missing; changes nothing
bash /tmp/dynb-install.sh install    # latest release into ~/dynb, start it, verify it
```

It stops with the reason when something is wrong: report that, do not work around it. It needs no `sudo`.

Ask the user first, and wait for a yes, before you:

- install system packages (`check` prints the command)
- change their compositor config (`install` prints the line and where it goes), systemd units or shell profiles
- touch a `~/dynb` that is already there
- stop another wallpaper program

Then report the release installed, the cpu, rss_avg and fps it printed, and whether the tray icon shows.

Settings and updates only through `~/dynb/engine/hyprland/ctl.sh` (`ctl.sh update`; never `git pull`).

## Uninstall

```sh
~/dynb/engine/hyprland/ctl.sh stop
rm -rf ~/dynb ~/.config/dynb ~/.cache/dynb ~/.local/state/dynb "${XDG_RUNTIME_DIR:-/tmp}/dynb"
```

Then ask the user to remove the autostart line.
