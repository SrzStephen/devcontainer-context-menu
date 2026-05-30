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
