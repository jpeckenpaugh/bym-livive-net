[![Livive.net](docs/assets/livive-banner.png)](https://www.livive.net/)

# Byte-Y-Mice (`bym-livive-net`)

Deterministic, `no_std` Pac-Man-like maze-chase engine in Rust (`#![forbid(unsafe_code)]`, zero dependencies).

[![Byte-Y-Mice Demo](docs/assets/demos/latest/demo.gif)](https://bym.livive.net/)

## Quick Start

```sh
make check      # fmt-check + test
make test       # cargo test (bym-core)
make clippy     # clippy lint (deny warnings)
```

Or directly:

```sh
cargo test --workspace
```

## Documentation

- [Mechanics, Creatures & Core API](docs/mechanics.md)
- [Default Config](config/default.toml)
- [Docker Setup](docker/compose.yaml)

## Layout

- `core/` — `bym-core`, the `no_std` engine crate (state machine + 21 unit tests)
- `config/` — default configuration (`default.toml`)
- `docker/` — containerized test environment
- `docs/` — documentation and media assets

-----

[![Mapped by AI-Atlas](https://getaiatlas.com/api/badge/jpeckenpaugh/bym-livive-net)](https://getaiatlas.com/projects/jpeckenpaugh/bym-livive-net)
