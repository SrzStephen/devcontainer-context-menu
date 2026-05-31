default: all

all: lint typecheck test-full

lint:
    uvx ruff check .
    uvx ruff format --check .

lint-fix:
    uvx ruff check --fix .
    uvx ruff format .

typecheck:
    uv run ty check src/

test: test-py test-rust

test-py:
    uv run pytest -rsx

test-py-fast:
    uv run pytest --no-cov -rsx

test-rust:
    cargo test --manifest-path windows/shell-ext/Cargo.toml

build-exe:
    #!/usr/bin/env bash
    set -euo pipefail
    VERSION=$(python3 -c "import tomllib; d=tomllib.load(open('pyproject.toml','rb')); print(d['project']['version'])")
    docker run --rm \
        -v "{{justfile_directory()}}:/workspace" \
        -w /workspace \
        rust:slim-bookworm \
        bash -c "apt-get update -qq && apt-get install -y -qq mingw-w64 && rustup target add x86_64-pc-windows-gnu && cargo build --release --target x86_64-pc-windows-gnu --manifest-path windows/shell-ext/Cargo.toml"
    cp "{{justfile_directory()}}/windows/shell-ext/target/x86_64-pc-windows-gnu/release/open_devcontainer.dll" \
       "{{justfile_directory()}}/windows/"
    mkdir -p "{{justfile_directory()}}/dist"
    docker run --rm \
        -v "{{justfile_directory()}}:/work" \
        amake/innosetup \
        /work/windows/installer.iss "/DAppVersion=${VERSION}"
    rm -f "{{justfile_directory()}}/windows/open_devcontainer.dll"
    echo "Built: {{justfile_directory()}}/dist/code-devcontainer-setup.exe"

build-deb:
    docker run --rm \
        -v "{{justfile_directory()}}:/workspace" \
        -w /workspace \
        python:3.12-slim \
        bash -c "apt-get update -qq && apt-get install -y -qq dpkg && pip install uv -q && bash debian/build.sh"

test-deb:
    just build-deb
    docker build -f tests/deb/Dockerfile -t code-devcontainer-test .
    docker run --rm code-devcontainer-test

test-full: test test-deb

pre-commit:
    uv run pre-commit run --all-files

setup:
    uv sync --all-groups
    uv run pre-commit install
