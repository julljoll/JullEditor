import asyncio

import pytest

from backend import providers


def test_ollama_provider_uses_configured_local_model(monkeypatch):
    captured = {}

    class FakeModel:
        def __init__(self, *, model_id, base_url):
            captured["model_id"] = model_id
            captured["base_url"] = base_url
            self.parameters = type("Parameters", (), {})()

        async def run(self, messages):
            captured["messages"] = messages
            captured["temperature"] = self.parameters.temperature
            captured["max_tokens"] = self.parameters.max_tokens
            return type("Response", (), {"get_text_content": lambda _self: "Respuesta local"})()

    monkeypatch.setattr(
        providers,
        "_load_beeai_ollama",
        lambda: (
            FakeModel,
            lambda content: {"role": "system", "content": content},
            lambda content: {"role": "user", "content": content},
            lambda content: {"role": "assistant", "content": content},
        ),
    )
    adapter = providers.OllamaProvider("http://ollama.local:11434", "granite-test")

    result = asyncio.run(
        adapter.complete([{"role": "user", "content": "Pregunta"}], "Sistema", 0.1, 200)
    )

    assert captured == {
        "model_id": "granite-test",
        "base_url": "http://ollama.local:11434",
        "messages": [
            {"role": "system", "content": "Sistema"},
            {"role": "user", "content": "Pregunta"},
        ],
        "temperature": 0.1,
        "max_tokens": 200,
    }
    assert result.provider == "local"
    assert result.text == "Respuesta local"


def test_ollama_provider_streams_through_beeai(monkeypatch):
    captured = {"chunks": []}

    class FakeEmitter:
        def on(self, event, callback):
            captured["event"] = event
            captured["callback"] = callback

    class FakeRun:
        def observe(self, configure):
            configure(FakeEmitter())
            return self

        def __await__(self):
            async def finish():
                event = type(
                    "TokenEvent",
                    (),
                    {"value": type("Chunk", (), {"get_text_content": lambda _self: "Artículo"})()},
                )()
                await captured["callback"](event, None)
                return type(
                    "Response",
                    (),
                    {"get_text_content": lambda _self: "Artículo completo"},
                )()

            return finish().__await__()

    class FakeModel:
        def __init__(self, *, model_id, base_url):
            captured["model_id"] = model_id
            captured["base_url"] = base_url
            self.parameters = type("Parameters", (), {})()

        def run(self, messages, *, stream):
            captured["messages"] = messages
            captured["stream"] = stream
            return FakeRun()

    monkeypatch.setattr(
        providers,
        "_load_beeai_ollama",
        lambda: (
            FakeModel,
            lambda content: {"role": "system", "content": content},
            lambda content: {"role": "user", "content": content},
            lambda content: {"role": "assistant", "content": content},
        ),
    )
    adapter = providers.OllamaProvider("http://127.0.0.1:11434", "granite3.3:2b")

    result = asyncio.run(
        adapter.stream(
            [{"role": "user", "content": "Fuente"}],
            "Instrucción",
            0.2,
            4096,
            captured["chunks"].append,
        )
    )

    assert captured["event"] == "new_token"
    assert captured["stream"] is True
    assert captured["chunks"] == ["Artículo"]
    assert result.text == "Artículo completo"


def test_get_provider_rejects_non_local_models():
    with pytest.raises(providers.ProviderConfigurationError, match="Solo se admite"):
        providers.get_provider("google")


def test_air_gapped_mode_requires_loopback_ollama(monkeypatch):
    monkeypatch.setenv("JULLEDITOR_AIR_GAPPED", "1")

    with pytest.raises(providers.ProviderConfigurationError, match="loopback"):
        providers.validate_local_endpoint("http://ollama.internal:11434")
    assert providers.validate_local_endpoint("http://127.0.0.1:11434")
