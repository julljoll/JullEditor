import sys

import pytest

import backend.tui_app
import run


def test_default_command_starts_python_editor(monkeypatch):
    calls = []
    monkeypatch.setattr(sys, "argv", ["run.py"])
    monkeypatch.setattr(run, "ensure_env_file", lambda: None)
    monkeypatch.setattr(run, "run_bootstrap", lambda: calls.append("bootstrap"))
    monkeypatch.setattr(backend.tui_app, "main", lambda args=None: calls.append(("tui", args)) or 0)

    with pytest.raises(SystemExit) as result:
        run.main()

    assert result.value.code == 0
    assert calls == ["bootstrap", ("tui", [])]
