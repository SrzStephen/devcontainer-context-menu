"""Tests for the dcode CLI."""

from pathlib import Path
from unittest.mock import patch

from typer.testing import CliRunner

from devcontainer_context_menu.cli import app

runner = CliRunner()


def test_dcode_explicit_path_calls_open(tmp_path):
    with patch("devcontainer_context_menu.cli.open_devcontainer") as mock_open:
        result = runner.invoke(app, [str(tmp_path)])
    assert result.exit_code == 0
    mock_open.assert_called_once_with(tmp_path)


def test_dcode_nonexistent_path_exits_1():
    result = runner.invoke(app, ["/nonexistent/path/xyz123"])
    assert result.exit_code == 1
    assert "not an existing directory" in result.output


def test_dcode_file_path_exits_1(tmp_path):
    f = tmp_path / "file.txt"
    f.write_text("x")
    result = runner.invoke(app, [str(f)])
    assert result.exit_code == 1
    assert "not an existing directory" in result.output


def test_dcode_default_uses_cwd(tmp_path, monkeypatch):
    monkeypatch.chdir(tmp_path)
    with patch("devcontainer_context_menu.cli.open_devcontainer") as mock_open:
        result = runner.invoke(app, [])
    assert result.exit_code == 0
    mock_open.assert_called_once()
    called_path: Path = mock_open.call_args[0][0]
    assert called_path.resolve() == tmp_path.resolve()
