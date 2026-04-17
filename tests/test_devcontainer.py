"""Tests for core devcontainer module."""

import json
import pytest
from code_devcontainer.devcontainer import (
    build_folder_uri,
    get_container_workspace,
    strip_jsonc_comments,
)


# ── strip_jsonc_comments ──────────────────────────────────────────────────────

def test_strip_jsonc_plain_json():
    assert strip_jsonc_comments('{"a": 1}') == '{"a": 1}'


def test_strip_jsonc_line_comment():
    result = strip_jsonc_comments('// comment\n{"a": 1}')
    assert result == '\n{"a": 1}'


def test_strip_jsonc_block_comment():
    result = strip_jsonc_comments('/* comment */{"a": 1}')
    assert result == '{"a": 1}'


def test_strip_jsonc_inline_line_comment():
    result = strip_jsonc_comments('{"a": 1} // trailing')
    assert result == '{"a": 1} '


def test_strip_jsonc_url_in_string_not_stripped():
    text = '{"url": "http://example.com"}'
    assert strip_jsonc_comments(text) == text


def test_strip_jsonc_block_comment_markers_in_string_not_stripped():
    text = '{"key": "/* not a comment */"}'
    assert strip_jsonc_comments(text) == text


def test_strip_jsonc_escaped_quote_in_string():
    text = r'{"key": "value \"quoted\""}'
    assert strip_jsonc_comments(text) == text


def test_strip_jsonc_result_is_valid_json():
    text = '// header\n{"name": "test" /* , "unused": 1 */}'
    parsed = json.loads(strip_jsonc_comments(text))
    assert parsed == {"name": "test"}
