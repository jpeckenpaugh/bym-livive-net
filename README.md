<p align="center">
  <a href="https://www.livive.net/">
    <img src="docs/assets/livive-banner.png" alt="Livive — interactive portfolio of games, AI/ML, vision, language, and dev tools" width="100%">
  </a>
</p>

# bym-livive-net

**Byte-Y-Mice** — a deterministic, `no_std` Pac-Man-style maze-chase engine in
Rust, with zero dependencies and `#![forbid(unsafe_code)]`.

[![CI](https://github.com/jpeckenpaugh/bym-livive-net/actions/workflows/ci.yml/badge.svg)](https://github.com/jpeckenpaugh/bym-livive-net/actions/workflows/ci.yml)
[![Live demo](https://img.shields.io/badge/demo-bym.livive.net-blue.svg)](https://bym.livive.net/)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](#license)

**▶ [Explore the project](https://bym.livive.net/)** — steer a hungry mouse through
a 15×19 maze, eat every crumb, dodge six creature types, and trigger themed
power-ups.

<p align="center">
  <a href="https://bym.livive.net/">
    <img src="docs/assets/demos/latest/demo.gif" alt="Byte-Y-Mice demo: a mouse clears crumbs, dodges cats and other creatures, and uses bite-back cheese, shield, speed, and jumpy boots power-ups" width="100%">
  </a>
</p>
<p align="center"><sub><a href="https://bym.livive.net/">Live project page</a> · <a href="https://www.livive.net/p/bym-livive-net/">Livive project page</a></sub></p>

## What it is

- **Deterministic state machine.** A tick-driven `step(action)` advances the
  game; the same level plus the same actions always produce identical state and
  events. No wall clock, no ambient randomness, no I/O.
- **`no_std`, allocation-light, zero dependencies.** Flat fixed-size grid
  (`ROWS = 15`, `COLS = 19`), fixed creature/event capacity, `#![forbid(unsafe_code)]`.
- **Six creature types with explicit rules.** Cats chase and can be eaten while
  scared; dogs, snakes, and hawks are hostile; squirrels relocate crumbs; owls
  turn friendly while the mouse waits — and dogs turn friendly under a shield.
- **Five themed power-ups.** Crumbs, bite-back cheese, shields, speed boosts,
  and jumpy boots that leap two cells over a wall or creature.
- **Engine only, by design.** `bym-core` exposes a portable authority for
  appliance, referee, C ABI, wasm, or embedded wrappers — rendering and input
  belong to the caller.
- **Verified in CI.** 21 unit tests cover movement, win/loss, every power-up, and
  each creature/friendly rule; CI also enforces `cargo fmt`.

## Quick start

```sh
make check      # fmt-check + test
make test       # cargo test (bym-core)
make clippy     # clippy lint (deny warnings)
```

Or directly with Cargo:

```sh
cargo test --workspace
```

## Documentation

| Doc | Contents |
| --- | --- |
| [Mechanics & Core API](docs/mechanics.md) | grid, ticks, power-ups, creature behaviors, friendly rules, `Game` API |
| [Default config](config/default.toml) | grid size, starting lives, seed, and scoring |
| [Docker setup](docker/compose.yaml) | containerized `cargo test --workspace --locked` environment |

## Project layout

```
core/       bym-core: no_std engine crate (state machine + 21 unit tests)
config/     default configuration (default.toml)
docker/     containerized test environment
docs/       mechanics documentation and media assets
.github/    CI workflow (fmt check + workspace tests)
```

## License

MIT — see [LICENSE](LICENSE).

-----

[![Mapped by AI-Atlas](https://getaiatlas.com/api/badge/jpeckenpaugh/bym-livive-net)](https://getaiatlas.com/projects/jpeckenpaugh/bym-livive-net)
