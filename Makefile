# faraday Makefile

# Conventions: namespaced targets, no ':' in names, self-documenting help.

ADAPTER ?= /tmp/faraday-dev
CARGO   ?= cargo

.DEFAULT_GOAL := help

## Show this help
help:
	@grep -E '^## ' $(MAKEFILE_LIST) | sed 's/^## //; s/@.*/ @/' | column -t -s'|'

## Install build dependencies (libudev for the serialport crate)
deps:
	sudo apt-get update && sudo apt-get install -y libudev-dev pkg-config

## Build all crates in debug mode
build:
	$(CARGO) build

## Build all crates in release mode
build/release:
	$(CARGO) build --release --bins

## Run the full test suite (all features, all targets)
test:
	$(CARGO) test --all-features

## Lint: clippy with warnings as errors
lint:
	$(CARGO) clippy --all-features --all-targets -- -D warnings

## Check formatting
fmt/check:
	$(CARGO) fmt --all -- --check

## Format all code
fmt:
	$(CARGO) fmt

## Build API documentation
doc:
	$(CARGO) doc --no-deps

## Produce release artifacts (faraday + faraday-emu) under target/release/
release: build/release
	@echo "Artifacts:"
	@ls -la target/release/faraday target/release/faraday-emu

## Verify the release artifacts run (version output)
release/verify: release
	./target/release/faraday --version
	./target/release/faraday-emu --version

## Start the emulator with a symlink at $(ADAPTER)
emu:
	$(CARGO) build -p faraday-emu
	./target/debug/faraday-emu --link $(ADAPTER)

## Clean build artifacts
clean:
	$(CARGO) clean

.PHONY: help deps build build/release test lint fmt/check fmt doc release release/verify emu clean
