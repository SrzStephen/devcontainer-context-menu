# Devcontainer Rust Support

**Date:** 2026-05-31

## Problem

The devcontainer has no Rust toolchain. `just test` runs both `test-py` and `test-rust`, where `test-rust` calls `cargo test --manifest-path windows/shell-ext/Cargo.toml`. Running `just test` inside the container currently fails because `cargo` is not installed.

## Solution

Add Rust support to `devcontainer.json` using the standard devcontainer feature pattern already used for every other tool in the project.

## Changes

### 1. Rust feature

Add to the `features` block:

```json
"ghcr.io/devcontainers/features/rust:1": {}
```

Installs `rustup` and the stable toolchain. No extra options required.

### 2. Cargo registry cache mounts

Add two bind mounts mirroring the existing uv cache pattern:

```json
"source=${localEnv:HOME}/.cargo/registry,target=/home/vscode/.cargo/registry,type=bind,consistency=cached",
"source=${localEnv:HOME}/.cargo/git,target=/home/vscode/.cargo/git,type=bind,consistency=cached"
```

Extend `initializeCommand` to create the host-side directories:

```bash
mkdir -p ${localEnv:HOME}/.cargo/registry ${localEnv:HOME}/.cargo/git
```

This avoids re-downloading crates (notably the large `windows` crate) on every container rebuild.

### 3. VS Code extension and setting

Add to `extensions`:

```json
"rust-lang.rust-analyzer"
```

Add to `settings`:

```json
"rust-analyzer.linkedProjects": ["windows/shell-ext/Cargo.toml"]
```

`linkedProjects` is required because the Cargo workspace root is not the devcontainer workspace root — without it, rust-analyzer won't discover the crate.

## Out of scope

- Cross-compilation toolchain (`x86_64-pc-windows-gnu` + mingw-w64): `build-exe` already handles this via a Docker container, so it doesn't belong in the devcontainer.
- `post-create.sh` changes: none needed — `cargo` will be on `PATH` and `just test-rust` works as-is.
