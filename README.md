# openmodkit

An open mod manager for Windows and Linux. It keeps mods outside the game
folder, merges mods that change the same game archive, and can put the game
back exactly as it was. The first games are Resident Evil HD Remaster and
Resident Evil 0 HD Remaster. Licensed GPL-3.0-only: it and every game it
supports stay open.

Early work: the app only lists the supported games so far.

## Commands

- `scripts/check [quick|slow|full]`: every check; CI runs the same. `quick`
  (the default) builds nothing, `slow` is the build and slow tests.
- `cargo run -p openmodkit`: start the app. Linux needs WebKitGTK 4.1
  installed; Windows uses the WebView2 that ships with Windows 10 and 11.
- `cargo test -p openmodkit-mtframework`: the archive format tests alone.

## Adding a game

A game on an engine that is already supported is one file in `games/`, named
after its `id`. A new engine is a crate in `crates/` plus a variant of
`Engine` in `crates/core/src/game.rs`.

Non-obvious choices: [decisions](docs/decisions.md).

## Map

[docs/map](docs/map/README.md): each area, what verifies it and which docs
explain it.
