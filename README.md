# Byte-Y-Mice (`bym-livive-net`)

Deterministic, `no_std` Pac-Man-like maze-chase engine (Rust).

The player is a **Mouse** moving through a maze, eating **crumbs**. Clear all
crumbs (and cheese pickups) to win the level. **Cats** chase the mouse; other
creatures have distinct behaviors. Power-ups give temporary advantages.

This crate is designed to be portable and testable: no wall clock, no ambient
randomness, no I/O, and `#![forbid(unsafe_code)]`.

## Layout

- `core/` — `bym-core`, the `no_std` engine crate (state machine + tests)
- `Cargo.toml` — workspace

## Build / test

```sh
make check      # fmt-check + test
make test       # cargo test (bym-core)
make build
make fmt
make clippy
```

Or directly:

```sh
cargo test
```

## Core API

```rust
use bym_core::{Action, Dir, Game, Status};

let mut game = Game::new();              // built-in demo level
let events = game.step(Action::Move(Dir::Right));
let events = game.step(Action::Jump(Dir::Right)); // uses a boots charge
let events = game.step(Action::Wait);

assert_eq!(game.status(), Status::Playing);
```

Useful accessors: `mouse()`, `score()`, `lives()`, `crumbs_remaining()`,
`status()`, `tick_count()`, `cell(pos)`, `creatures()`, `events()`,
`bite_back_ticks()`, `shield_ticks()`, `speed_ticks()`, `boots_charges()`.

Construct custom levels:

```rust
use bym_core::{Game, ROWS, COLS};

let map: [&str; ROWS] = [ /* 15 rows x 19 cols ASCII */ ];
let game = Game::from_ascii(ROWS, COLS, &map, 0xC0FFEE /* seed */);
```

## Mechanics

- **Grid/tick driven**: one `step(action)` advances one tick.
- **Crumbs** (`.`): +10 score. Clearing all crumbs + cheese wins.
- **Bite-back cheese** (`o`): +50 score, scares cats for a fixed duration so the
  mouse can bite them (+200). Bitten cats respawn at home.
- **Shield** (`S`): absorbs one hostile hit (then consumed).
- **Speed boost** (`V`): for N ticks the mouse takes an extra step in the same
  move direction.
- **Jumpy boots** (`J`): grants charges. `Action::Jump(dir)` leaps 2 cells
  (skipping one wall/creature/obstacle) if the landing cell is walkable.
  Consumes 1 charge and triggers a cooldown.
- **Lives**: 3. On a non-absorbed hit the mouse and creatures reset to spawn;
  map/score/remaining crumbs are kept. Lives reaching 0 => Game Over.

## Creatures and friendly rules (explicit, deterministic)

| Creature | Behavior | Friendly condition |
|---|---|---|
| **Cat** (`C`) | Chases the mouse. Scared/fleeing during bite-back; can be bitten. | Not "friendly" — but edible while scared. |
| **Dog** (`D`) | Hostile chaser. | **Friendly when `shield_ticks > 0`** (shield calms the dog). While friendly it holds position and contact is non-harming (`FriendNudge`). |
| **Squirrel** (`Q`) | Neutral scavenger. Moves slowly, prefers crumbs and relocates them (swaps a crumb to its previous cell) without consuming score. | Neutral (never harms). |
| **Snake** (`N`) | Slow corridor patrol; reverses at walls. Dangerous on contact. | Never friendly. |
| **Hawk** (`H`) | Patrols; when aligned with the mouse on a clear row/column it swoops (fast straight-line move). Dangerous on contact. | Never friendly. |
| **Owl** (`O`) | Slow patrol. Dangerous on contact. | **Friendly when the mouse is "quiet"**: the last action was `Action::Wait`. While friendly contact is non-harming (`FriendNudge`). Moving makes it hostile again. |

Friendly/hostile status is exposed via `Game::is_friendly(&creature)`.

## Demo level

`Game::new()` loads a built-in 15x19 demo (`core/src/level.rs`) containing the
mouse, all creature types, and all power-ups.

Legend: `#` wall, `.` crumb, `o` cheese, `S` shield, `V` speed, `J` boots, `M`
mouse, `C` cat, `D` dog, `Q` squirrel, `N` snake, `H` hawk, `O` owl.

## Design notes / limits

- Fixed-size grid (`ROWS=15`, `COLS=19`) and fixed creature capacity; no heap
  allocation in the engine.
- Deterministic: same level + same action sequence => same state/events. A small
  seeded LCG is included for optional schedule use (`rng` field) but core logic
  does not depend on random draws.
- Creature AI is intentionally simple and deterministic (greedy Manhattan chase,
  patrol, alignment swoop) so behavior is testable and portable.
- The engine is a state machine only; rendering/input/real-time loops are up to
  the caller (fits a C ABI / wasm / embedded wrapper).

## Status / integration notes

- **Crate:** `bym-core` (`core/`), `no_std`, `forbid(unsafe_code)`, no dependencies.
- **Tests:** 21 unit tests covering movement, win/loss, power-ups, and each creature/friendly-condition rule (see `core/src/lib.rs`).
- **Intended use:** portable game authority/state machine for the arm-js appliance/referee/wasm UIs (same role as other livive-net game cores). Future work can add a C ABI/wasm wrapper, a `game-core` adapter, or extra levels/entities while keeping this core deterministic.
- **Repo:** `jpeckenpaugh/bym-livive-net` (submodule at `vendor/bym-livive-net` in `arm-js`).
