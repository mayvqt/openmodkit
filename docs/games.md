# Supported games

<!-- generated: sed -n 's/^name = "\(.*\)"$/- \1/p' games/*.toml | sort -->
- Resident Evil 0 HD Remaster
- Resident Evil HD Remaster
<!-- end generated -->

## Adding a game

A game on an engine that is already supported is one file in `games/`, named
after its `id`. A new engine is a crate in `crates/` plus a variant of
`Engine` in `crates/core/src/game.rs`.
