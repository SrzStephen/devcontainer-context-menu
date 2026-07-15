default: all

all: lint typecheck test-full

lint: lint-py lint-rust

lint-py:
    uvx ruff check .
    uvx ruff format --check .

lint-rust:
    cargo fmt --manifest-path windows/shell-ext/Cargo.toml --check
    cargo clippy --manifest-path windows/shell-ext/Cargo.toml --all-targets -- -D warnings

lint-fix:
    uvx ruff check --fix .
    uvx ruff format .
    cargo fmt --manifest-path windows/shell-ext/Cargo.toml

typecheck:
    uv run ty check src/

test: test-py test-rust

test-py:
    uv run pytest -rsx

test-py-fast:
    uv run pytest --no-cov -rsx

test-rust:
    cargo test --manifest-path windows/shell-ext/Cargo.toml

# Prebuilt build image with the mingw-w64 toolchain + windows-gnu target.
win-build-image := "devcontainer-context-menu-winbuild"
# Prebuilt build image with dpkg + uv for packaging the .deb.
deb-build-image := "devcontainer-context-menu-debbuild"
# Prebuilt build image with Wine + .NET Framework for the Intune content-prep tool.
intunewin-build-image := "devcontainer-context-menu-intunewinbuild"

build-exe:
    #!/usr/bin/env bash
    set -euo pipefail
    VERSION=$(python3 -c "import tomllib; d=tomllib.load(open('pyproject.toml','rb')); print(d['project']['version'])")
    docker build -q -t {{win-build-image}} \
        -f "{{justfile_directory()}}/docker/windows-build.Dockerfile" \
        "{{justfile_directory()}}/docker"
    docker run --rm \
        -v "{{justfile_directory()}}:/workspace" \
        -w /workspace \
        {{win-build-image}} \
        cargo build --release --target x86_64-pc-windows-gnu --manifest-path windows/shell-ext/Cargo.toml
    cp "{{justfile_directory()}}/windows/shell-ext/target/x86_64-pc-windows-gnu/release/open_devcontainer.dll" \
       "{{justfile_directory()}}/windows/"
    mkdir -p "{{justfile_directory()}}/dist"
    docker run --rm \
        -v "{{justfile_directory()}}:/work" \
        amake/innosetup \
        /work/windows/installer.iss "/DAppVersion=${VERSION}"
    rm -f "{{justfile_directory()}}/windows/open_devcontainer.dll"
    echo "Built: {{justfile_directory()}}/dist/code-devcontainer-setup.exe"

# Wrap the installer .exe into an Intune .intunewin package (built under Wine).
build-intunewin: build-exe
    docker build -q -t {{intunewin-build-image}} \
        -f "{{justfile_directory()}}/docker/intunewin-build.Dockerfile" \
        "{{justfile_directory()}}/docker"
    docker run --rm \
        -v "{{justfile_directory()}}/dist:/out" \
        {{intunewin-build-image}} \
        /out/code-devcontainer-setup.exe /out
    echo "Built: {{justfile_directory()}}/dist/code-devcontainer-setup.intunewin"

build-deb:
    docker build -q -t {{deb-build-image}} \
        -f "{{justfile_directory()}}/docker/deb-build.Dockerfile" \
        "{{justfile_directory()}}/docker"
    docker run --rm \
        -v "{{justfile_directory()}}:/workspace" \
        -w /workspace \
        {{deb-build-image}} \
        bash debian/build.sh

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
