# tools/: live updates from GitHub

## What it does

`update.sh` keeps a clone of the repo current and reinstalls the wallpaper package when GitHub has new commits.

1. Picks the clone: `$DYNB_SRC`, else the repo the script lives in, else `~/.local/share/dynb/src` (cloned on first run).
2. `git fetch`, finds the remote default branch.
3. If the remote is ahead: fast-forward only. Skips (with a log line) when the clone has local changes, is on another branch, or has diverged. Never resets, forces or stashes.
4. Reinstalls: `kpackagetool6 --type Plasma/Wallpaper --upgrade <clone>/package` (falls back to `--install`).
5. Writes `~/.local/state/dynb/update.json` and, after a successful install, the new commit hash into `~/.local/state/dynb/reload`.
6. Offline or empty remote: logs and exits 0. Log: `~/.local/state/dynb/update.log`.

A fresh clone does not install (the initial install is `install.sh`'s job); updates after that do.

Env overrides: `DYNB_URL`, `DYNB_SRC`, `DYNB_BRANCH`, `DYNB_STATE_DIR`, `DYNB_KPACKAGETOOL`, `DYNB_NO_INSTALL=1` (pull only).

## Auto-update (hourly)

```
tools/enable-autoupdate.sh     # copies update.sh to ~/.local/share/dynb/tools, installs + enables dynb-update.timer
tools/disable-autoupdate.sh    # disables and removes the timer and the copied script
systemctl --user list-timers dynb-update.timer
journalctl --user -u dynb-update.service
```

Timer: 5 min after boot, then hourly, up to 10 min random delay, `Persistent=true` (runs after a missed slot). The service runs the copied script, so it works on the default clone `~/.local/share/dynb/src`; to update a dev checkout instead, add `Environment=DYNB_SRC=/path` to the service.

## Does the running wallpaper reload?

plasmashell does not reload a wallpaper's QML when the package files change, and update.sh never restarts plasmashell. A new version shows up on next login (or manual `systemctl --user restart plasma-plasmashell`).

To reload sooner without a restart, `main.qml` can watch the `reload` file or `update.json` (below) and react, for example by showing a "restart to update" hint, or by toggling a `Loader` to re-instantiate scene components (only helps for components loaded by URL, since QML files already cached by the engine need `engine.clearComponentCache()`, which is not available to wallpaper QML).

## Optional in-wallpaper indicator

`update.json` example:

```json
{
  "checked": "2026-12-19T11:57:21+02:00",
  "status": "installed",
  "current": "14c2dda...",
  "latest": "14c2dda...",
  "updateAvailable": false,
  "message": "installed, reload pending"
}
```

`status` is one of `uptodate`, `installed`, `updated`, `skipped`, `offline`, `empty`, `error`. `current` is the commit in the clone; `latest` is the remote head. After `installed`, the running wallpaper is still the old version until reload, so a UI "update installed, restart plasmashell" hint can be shown when `status === "installed"` and the commit differs from the one the wallpaper loaded with.

QML sketch (poll every 10 min, read-only):

```qml
Timer {
    interval: 600000; running: true; repeat: true; triggeredOnStart: true
    onTriggered: {
        var xhr = new XMLHttpRequest()
        xhr.open("GET", "file://" + StandardPaths.writableLocation(StandardPaths.HomeLocation) + "/.local/state/dynb/update.json")
        xhr.onreadystatechange = function () {
            if (xhr.readyState === XMLHttpRequest.DONE && xhr.status === 200) {
                var u = JSON.parse(xhr.responseText)
                root.updateAvailable = u.updateAvailable || u.status === "installed"
            }
        }
        xhr.send()
    }
}
```

Reading local files via XHR may need `QML_XHR_ALLOW_FILE_READ=1` in plasmashell's environment; untested here. Alternative: a `P5Support.DataSource` with the `executable` engine running `cat`.
