# Working on the dynb code

For AI agents changing this repo. Installing dynb for a user: `AGENTS.md`. Writing a background, with the API and performance rules: `backgrounds/README.md`.

## Find code through the graph, not by reading files

[gortex](https://github.com/zzet/gortex) indexes the repo into a local code graph (optional, everything stays on your machine). Use its MCP tools when they are loaded, or the same graph from a shell:

```sh
gortex track .                                    # once per checkout
gortex query symbol Atlas                         # where is it: prints symbol ids
gortex node dynb/engine/src/api/kit.rs::Atlas     # source of that one symbol
gortex query callers ID                           # who calls it (also: calls, usages, dependents)
gortex explore "how a shader backdrop is drawn"   # working set for a task
```

`callers` and `usages` miss many method calls (`atlas.draw(..)`): confirm with grep before changing or deleting a method. Read a whole file only when you need most of it. Shaders, manifests and docs: read or grep them directly. Without gortex, use `rg`.

## Write the least code that fully works

Reuse `engine/src/api` helpers, no new crates, no options or layers nobody asked for, delete rather than add. Never trade away error handling, security or a measured speed-up.

## Keep the repo clean

Only finished work is committed: no drafts, screenshots, logs, benchmark results or notes. `python3 -m unittest discover engine/tools` fails on stray, oversized or unused files; CI runs it on every push to `main` and on pull requests. Add a preview image once, when the background is final, because every version stays in the history.
