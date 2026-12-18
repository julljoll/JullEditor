from pathlib import Path

from fastapi.testclient import TestClient

from backend import studio_ai
from backend.app import app

client = TestClient(app)


def test_studio_requests_default_to_light_granite():
    action = studio_ai.StudioActionRequest(title="Título de prueba", author="Autora")
    chat = studio_ai.StudioChatRequest()

    assert action.model == "granite3.3:2b"
    assert chat.model == "granite3.3:2b"


def test_studio_template_does_not_render_or_persist_provider_keys():
    component = Path(__file__).parents[1] / "frontend" / "src" / "components" / "Studio.astro"
    source = component.read_text(encoding="utf-8")

    assert "apiKeyInput" not in source
    assert "name=\"api_key\"" not in source
    assert "api_key:" not in source
    assert "localStorage.setItem('julleditor_gemini_api_key'" not in source
    assert "localStorage.removeItem('julleditor_gemini_api_key')" in source


def test_ai_status_uses_backend_configured_ollama_endpoint(monkeypatch):
    endpoint = "http://ollama.internal:11434"
    monkeypatch.setenv("OLLAMA_BASE_URL", endpoint)
    monkeypatch.delenv("JULLEDITOR_AIR_GAPPED", raising=False)

    async def fake_status(endpoint):
        return {"connected": True, "models": ["phi3"], "message": endpoint}

    monkeypatch.setattr(studio_ai, "_check_local_phi_status", fake_status)

    response = client.get("/api/ai-status")

    assert response.status_code == 200
    assert response.json() == {
        "connected": True,
        "models": ["phi3"],
        "message": endpoint,
        "engine": "BeeAI Framework",
        "provider": "Ollama local",
        "air_gapped": False,
    }


def test_ai_chat_uses_only_local_granite(monkeypatch):
    class LocalAdapter:
        provider = "local"
        model = "granite3.3:2b"

        async def complete(self, messages, system_instruction, temperature, max_tokens):
            assert "sin inventar hechos" in system_instruction
            assert messages[-1]["content"].endswith("INSTRUCCIÓN EDITORIAL:\nRevisa el lead.")
            assert temperature == 0.2
            return type("Result", (), {"text": "Respuesta editorial", "provider": "local", "model": self.model})()

    def fake_get_provider(provider, local_model=None):
        assert provider == "local"
        assert local_model == "granite3.3:2b"
        return LocalAdapter()

    monkeypatch.setattr(studio_ai, "get_provider", fake_get_provider)
    monkeypatch.setattr(studio_ai, "retrieve_legal_context", lambda **kwargs: "")
    response = client.post(
        "/api/ai-chat",
        json={
            "messages": [{"role": "user", "content": "Revisa el lead."}],
            "current_article": "## Borrador\nTexto.",
            "instruction": "Revisa el lead.",
            "model": "granite3.3:2b",
        },
    )

    assert response.status_code == 200
    assert response.json() == {
        "success": True,
        "message": "Respuesta editorial",
        "provider": "beeai",
        "model": "granite3.3:2b",
    }


def test_ai_chat_rejects_empty_requests():
    response = client.post("/api/ai-chat", json={})

    assert response.status_code == 400


def test_ai_action_preserves_editorial_options_and_uses_granite(monkeypatch):
    async def fake_generate(prompt, system_instruction, temperature, max_tokens, local_model):
        assert "Categoría: Derecho Digital & LegalTech" in prompt
        assert "Modo editorial: classic" in prompt
        assert "Extensión orientativa: alrededor de 1500 palabras" in prompt
        assert "Título original: Fuente de prueba" in prompt
        assert "Devuelve exactamente un objeto JSON" in system_instruction
        assert temperature == 0.25
        assert max_tokens == 4096
        assert local_model == "granite3.3:2b"
        return {
            "text": (
                '{"description":"Descripción generada","tags":["legaltech"],'
                '"body":"## Análisis\\n\\nContenido del artículo"}'
            ),
            "providerUsed": "beeai",
            "modelName": "granite3.3:2b",
        }

    monkeypatch.setattr(studio_ai, "_generate_with_beeai", fake_generate)
    monkeypatch.setattr(studio_ai, "retrieve_legal_context", lambda **kwargs: "")
    response = client.post(
        "/api/ai-action",
        json={
            "source_text": "Notas de prueba",
            "title": "Análisis LegalTech",
            "author": "Autora de prueba",
            "source_title": "Fuente de prueba",
            "theme": "legal_tech",
            "tone": "analista_tsj_revista",
            "editorial_mode": "classic",
            "jurisdiction": "international",
            "model": "granite3.3:2b",
            "target_words": 1500,
            "temperature": 0.25,
            "seo_keyword": "legaltech",
        },
    )

    assert response.status_code == 200
    data = response.json()
    assert data["success"] is True
    assert data["action"] == "generate"
    assert data["title"] == "Análisis LegalTech"
    assert data["content"].startswith("---\n")
    assert "<" not in data["content"]
    assert "# Análisis LegalTech" not in data["content"]
    assert data["description"] == "Descripción generada"
    assert data["slug"] == "analisis-legaltech"
    assert data["seoKeyword"] == "legaltech"
    assert data["category"] == "Derecho Digital & LegalTech"
    assert data["content"].rstrip().endswith("Contenido del artículo")
    assert data["words"] > 0
    assert data["readingTime"] == 1
    assert data["provider"] == "beeai"
    assert data["model"] == "granite3.3:2b"
    assert data["editorialMode"] == "classic"
    assert data["jurisdiction"] == "intl"


def test_ai_action_rejects_external_provider_and_never_echoes_submitted_key():
    secret = "client-submitted-test-key"
    response = client.post(
        "/api/ai-action",
        json={
            "source_text": "Notas de prueba",
            "title": "Artículo LegalTech de prueba",
            "author": "Autora de prueba",
            "provider": "openai",
            "api_key": secret,
        },
    )

    assert response.status_code == 422
    assert secret not in response.text
    assert "api_key" not in response.text


def test_ai_action_rejects_non_generation_actions():
    response = client.post(
        "/api/ai-action",
        json={
            "action": "summarize",
            "title": "Artículo de prueba",
            "author": "Autora de prueba",
        },
    )

    assert response.status_code == 422


def test_ai_action_requires_local_source_for_url_in_air_gapped_mode(monkeypatch):
    monkeypatch.setenv("JULLEDITOR_AIR_GAPPED", "1")
    response = client.post(
        "/api/ai-action",
        json={
            "source_url": "https://example.com/article",
            "title": "Artículo de prueba suficientemente descriptivo",
            "author": "Autora",
        },
    )

    assert response.status_code == 400
    assert "pega el texto fuente" in response.json()["error"].lower()


def test_studio_template_renders_url_scraper_and_bat_guide():
    component = Path(__file__).parents[1] / "frontend" / "src" / "components" / "Studio.astro"
    source = component.read_text(encoding="utf-8")

    assert "source-url-input" in source
    assert "btn-scrape-url" in source
    assert "ejecutar_air_gapped.bat" in source
    assert "IBM Granite 3.3" in source
    assert "BeeAI Framework" in source
    assert "requiere Internet" in source
    assert "MarkdownWorkspace" in source
    assert "/backend-api/api/ai-action" in source
    assert "provider: 'local'" in source


def test_writer_uses_reusable_sanitized_markdown_workspace():
    root = Path(__file__).parents[1] / "frontend" / "src"
    writer = (root / "components" / "Writer.astro").read_text(encoding="utf-8")
    workspace = (root / "components" / "MarkdownWorkspace.astro").read_text(encoding="utf-8")

    assert "MarkdownWorkspace" in writer
    assert "BeeAI Framework" in writer
    assert "/backend-api/api/ai-chat" in writer
    assert "marked.parse" in workspace
    assert "DOMPurify.sanitize" in workspace


def test_ai_action_accepts_source_url_and_includes_it_in_prompt(monkeypatch):
    captured_prompt = []

    async def fake_generate(prompt, system_instruction, temperature, max_tokens, local_model):
        captured_prompt.append(prompt)
        return {
            "text": '{"description":"Desc","tags":["tsj"],"body":"## Cuerpo\\n\\nContenido"}',
            "providerUsed": "beeai",
            "modelName": "granite3.3:8b",
        }

    monkeypatch.setattr(studio_ai, "_generate_with_beeai", fake_generate)
    response = client.post(
        "/api/ai-action",
        json={
            "source_text": "Texto extraído",
            "source_url": "https://ejemplo.com/articulo-original",
            "title": "Artículo Mejorado",
            "author": "Perito Informático",
            "theme": "legal_tech",
            "provider": "local",
            "jurisdiction": "international",
        },
    )

    assert response.status_code == 200
    assert "URL fuente: https://ejemplo.com/articulo-original" in captured_prompt[0]


def test_ai_action_surfaces_legal_retrieval_errors_without_generating(monkeypatch):
    def fail_retrieval(**kwargs):
        raise RuntimeError("corpus local no disponible")

    monkeypatch.setattr(studio_ai, "retrieve_legal_context", fail_retrieval)
    response = client.post(
        "/api/ai-action",
        json={
            "source_text": "Fuente con contenido jurídico suficiente para la prueba.",
            "title": "Análisis jurídico de prueba",
            "author": "Autora",
            "theme": "legal_tech",
            "jurisdiction": "venezuela",
        },
    )

    assert response.status_code == 502
    assert "corpus local no disponible" in response.json()["error"]

