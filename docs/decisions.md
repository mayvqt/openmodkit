# Decisions

Choices a future reader would otherwise question or undo. One entry each,
newest first, as a `## YYYY-MM-DD Decision in a few words` heading followed by
what was chosen, the main alternative rejected, **Why:** and **Revisit if:**.
Delete entries that no longer apply; skip routine choices the code already
explains.

## 2026-12-21 Mods are stored beside the program

The store is a `mods` folder next to the executable, not the user's data
folder. **Why:** the app and its mods are one folder that can be moved,
backed up or put on another drive. **Traps:** the app cannot be installed
somewhere it cannot write, such as `/usr/bin`; and a development build keeps
its store in `target/`, where a clean build deletes it.

## 2026-12-21 On Windows the virtual file system is usvfs, loaded at run time

The Windows build ships Mod Organizer 2's usvfs binaries beside the app and
loads them when Play is pressed; without them Play links files into the game
folder. Rejected for now: writing the file-call hooks in Rust.
**Why:** usvfs is GPL like this project and carries years of fixes for real
games. A Rust port is still the goal, tested against usvfs.
**Trap:** when usvfs cannot hook a game it starts it anyway, unmodded and
without an error. Its 32-bit helper fails like that under Proton (Wine), so
32-bit games can only be checked on real Windows.

## 2026-12-21 On Linux the game is started directly through Proton, inside an overlay

Play runs the Steam runtime and Proton itself, in a private namespace where
the game folder is an overlay of the mods over the real folder. Rejected:
linking mod files into the game folder, and a Steam launch-option wrapper.
**Why:** nothing is ever written to the game folder, and it needs no setup in
Steam. The price is that Steam does not see the launch, so there is no Steam
overlay, cloud sync or playtime for that session.
**Revisit if:** those are missed; the same overlay code can run as a launch
option wrapper, which Steam's Play button then goes through.

## 2026-12-21 RAR support uses `rars`, not unRAR

**Why:** the unRAR source that the usual crates wrap has a licence that is not
compatible with GPL-3.0. `rars` is young; it is the only pure-Rust reader.
**Revisit if:** it mishandles real mods; libarchive is the fallback, at the
cost of a C dependency on both systems.

## 2026-12-21 Game support is compiled in, with games as data files

Engine handlers are crates built into the app, and each game is a TOML file in
`games/`. Rejected: loading one dynamic library per game at runtime.
**Why:** all game support lives in this repository, so runtime loading would
add an ABI layer (Rust has no stable one) and run unreviewed native code for
no gain; a data file is something anyone can write and review.
**Revisit if:** game support needs to ship separately from the app; prefer
sandboxed WASM over native libraries then.
