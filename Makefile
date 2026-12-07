# Byte-Y-Mice (bym-core) — common commands.

SHELL := /bin/sh

.PHONY: help all check test build fmt fmt-check clippy doc clean

help:
	@printf '%s\n' \
	  'Byte-Y-Mice targets:' \
	  '  make check      fmt check + test' \
	  '  make test       cargo test (bym-core)' \
	  '  make build      cargo build (workspace)' \
	  '  make fmt        format Rust sources' \
	  '  make fmt-check  verify formatting' \
	  '  make clippy     clippy lint (deny warnings)' \
	  '  make doc        build rustdoc' \
	  '  make clean      remove build artifacts'

all: check

check: fmt-check test

test:
	cargo test

build:
	cargo build

fmt:
	cargo fmt --all

fmt-check:
	cargo fmt --all -- --check

clippy:
	cargo clippy --workspace --all-targets -- -D warnings

doc:
	cargo doc --no-deps

clean:
	cargo clean
