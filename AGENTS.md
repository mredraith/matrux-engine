# AGENTS.md

## Project Overview

Matrux Engine is a modular Rust-based puzzle game engine and standalone Tetris-style game.

The repository is a Cargo workspace using Rust Edition 2024.

The objective of this project is to simultaneously provide an extremely, extremely customizable modding framework for block-and-grid based puzzle games, and an easy-to-setup, highly modular, guideline-compliant Tetris clone for players to download and enjoy as easily as possible.

As such, all decisions made regarding this project should be made under the assumption that this game should be as highly customizable as possible, even for players who have no idea how to program or how to manage file structures. Comments and documentation are required.

## Workspace Structure

- `crates/matrux-core` — Core engine abstractions.
- `crates/matrux-spatial` — Spatial and board-related functionality.
- `crates/matrux-pieces` — Piece definitions and manipulation.
- `crates/matrux-gameplay` — Gameplay systems and mechanics.
- `crates/matrux-events` — Event-related functionality.
- `crates/matrux-config` — Configuration functionality.
- `applications/matrux-game` — Standalone game application.

Read the relevant crate's existing implementation before changing its responsibilities.

## Development Commands

Run commands from the repository root.

- Build: `cargo build --workspace`
- Test: `cargo test --workspace`
- Check: `cargo check --workspace`
- Format: `cargo fmt --all`
- Lint: `cargo clippy --workspace --all-targets`

For application-specific changes:

- `cargo run -p matrux-game`

## Architecture Guidelines

- Preserve the modular workspace architecture.
- Keep gameplay logic independent of rendering and window-management concerns.
- Respect existing crate responsibilities and dependency boundaries.
- Prefer extending existing abstractions over introducing parallel implementations.
- Avoid circular dependencies between crates.
- Do not move functionality between crates without a clear architectural reason.

## Rust Guidelines

- Use idiomatic Rust and the existing project conventions.
- Prefer explicit types and clear interfaces.
- Avoid unnecessary cloning and allocation.
- Handle errors explicitly; avoid introducing unnecessary panics.
- Keep public APIs minimal and intentional.
- Avoid adding dependencies unless they provide meaningful value.

## Testing and Validation

- Add or update tests when changing behavior.
- Run relevant tests after modifying a crate.
- Run `cargo test --workspace` before considering substantial changes complete.
- Run `cargo fmt --all` and `cargo clippy --workspace --all-targets`.
- Do not silence failing tests or compiler warnings merely to make checks pass.

## Change Discipline

- Inspect existing implementations before proposing architectural changes.
- Keep changes focused and avoid unrelated refactoring.
- Preserve existing behavior unless the task explicitly requires changing it.
- Update documentation when public APIs or architectural responsibilities change.
- Never claim a build or test passed unless it was actually executed.
