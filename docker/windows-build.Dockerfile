# Build image for cross-compiling the Windows shell-extension DLL.
# Bakes the mingw-w64 toolchain and the windows-gnu Rust target so
# `just build-exe` reuses a cached image instead of reinstalling them on
# every run. Referenced by the `build-exe` recipe in the justfile.
FROM rust:slim-bookworm

RUN apt-get update -qq \
    && apt-get install -y -qq --no-install-recommends mingw-w64 \
    && rm -rf /var/lib/apt/lists/* \
    && rustup target add x86_64-pc-windows-gnu

WORKDIR /workspace
