default: all

all: lint typecheck test

lint:
    uvx ruff check .
    uvx ruff format --check .

lint-fix:
    uvx ruff check --fix .
    uvx ruff format .

typecheck:
    uv run ty check src/

test: test-py test-windows

test-py:
    uv run pytest -rsx

test-py-fast:
    uv run pytest --no-cov -rsx

test-windows:
    pwsh -Command "Invoke-Pester windows/ -Output Detailed -PassThru | ForEach-Object { if (\$_.FailedCount -gt 0) { exit 1 } }"

test-deb:
    bash debian/build.sh
    docker build -f tests/deb/Dockerfile -t code-devcontainer-test .
    docker run --rm code-devcontainer-test

test-full: test test-deb

pre-commit:
    uv run pre-commit run --all-files

setup:
    uv sync --all-groups
    uv run pre-commit install

build-windows:
	mkdir -p dist
	docker run --rm \
	  -v "$(pwd)/windows:/work" \
	  -v "$(pwd)/dist:/dist" \
	  amake/innosetup \
	  installer.iss /DAppVersion=0.0.0-dev
