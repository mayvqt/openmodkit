# Decisions

Choices a future reader would otherwise question or undo. One entry each,
newest first, as a `## YYYY-MM-DD Decision in a few words` heading followed by
what was chosen, the main alternative rejected, **Why:** and **Revisit if:**.
Delete entries that no longer apply; skip routine choices the code already
explains.

## 2026-12-21 Game support is compiled in, with games as data files

Engine handlers are crates built into the app, and each game is a TOML file in
`games/`. Rejected: loading one dynamic library per game at runtime.
**Why:** all game support lives in this repository, so runtime loading would
add an ABI layer (Rust has no stable one) and run unreviewed native code for
no gain; a data file is something anyone can write and review.
**Revisit if:** game support needs to ship separately from the app; prefer
sandboxed WASM over native libraries then.
