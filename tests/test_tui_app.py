import asyncio

from backend import tui_app
from backend.providers import ProviderResult


def test_python_editor_uses_beeai_local_provider(monkeypatch):
    calls = []

    class FakeProvider:
        async def stream(self, messages, system_instruction, temperature, max_tokens, on_chunk):
            calls.append((messages, system_instruction, temperature, max_tokens))
            on_chunk("Línea uno\n")
            on_chunk("Línea dos")
            return ProviderResult("Línea uno\nLínea dos", "local", "granite3.3:2b")

    class FakeLog:
        lines = []

        def write(self, text):
            self.lines.append(text)

    monkeypatch.setattr(tui_app, "get_provider", lambda *args, **kwargs: FakeProvider())
    monkeypatch.setattr(tui_app, "OllamaProvider", FakeProvider)
    log = FakeLog()
    result = asyncio.run(
        tui_app.JullEditorTUI._run_inference(
            None,
            "prompt de redacción",
            {"model": "granite3.3:2b", "temperature": 0.2},
            log,
        )
    )

    assert result == "Línea uno\nLínea dos"
    assert calls == [
        ([{"role": "user", "content": "prompt de redacción"}], "", 0.2, 4096)
    ]
    assert log.lines == ["Línea uno", "Línea dos"]
