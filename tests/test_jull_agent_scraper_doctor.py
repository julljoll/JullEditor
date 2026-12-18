import asyncio

import pytest

from backend.jull_agent.config import WORKSPACE_ROOT, Settings
from backend.jull_agent.doctor import collect_doctor_report
from backend.jull_agent.modes.blog import fetch_source
from backend.scraper import extract_article_from_url, is_safe_url, parse_html_to_clean_article


def test_is_safe_url_bloquea_direcciones_internas_y_esquemas_invalidos():
    assert not is_safe_url("http://localhost:8000/admin")
    assert not is_safe_url("http://127.0.0.1:11434/api/tags")
    assert not is_safe_url("http://[::1]:3000/")
    assert not is_safe_url("http://10.0.0.8/internal")
    assert not is_safe_url("http://192.168.1.10/router")
    assert not is_safe_url("http://169.254.169.254/latest/meta-data")
    assert not is_safe_url("file:///etc/passwd")
    assert not is_safe_url("http://servidor.local/api")
    assert is_safe_url("https://93.184.216.34/articulo")


def test_air_gapped_bloquea_descarga_de_urls(monkeypatch):
    monkeypatch.setenv("JULLEDITOR_AIR_GAPPED", "1")
    with pytest.raises(ValueError, match="air-gapped"):
        asyncio.run(extract_article_from_url("https://93.184.216.34/articulo"))
    with pytest.raises(ValueError, match="air-gapped"):
        asyncio.run(fetch_source("https://93.184.216.34/articulo"))


def test_parse_html_extrae_articulo_limpio_sin_scripts():
    html = """
    <html lang="es">
      <head>
        <title>Título de ventana</title>
        <meta property="og:title" content="Cadena de custodia digital en Venezuela" />
        <meta name="description" content="Guía técnica sobre preservación y hash SHA-256." />
      </head>
      <body>
        <nav>Menú principal que no debe salir</nav>
        <article>
          <h1>Cadena de custodia digital en Venezuela</h1>
          <h2>Preservación inicial de la evidencia</h2>
          <p>La preservación de evidencia digital exige calcular huellas criptográficas verificables antes de examinar el soporte recibido.</p>
          <p>Todo procedimiento pericial debe documentar cada eslabón de entrega y recepción conforme a estándares técnicos reconocidos.</p>
          <script>alert('xss')</script>
        </article>
        <footer>Todos los derechos reservados</footer>
      </body>
    </html>
    """
    parsed = parse_html_to_clean_article(html, "https://ejemplo.org/post")
    assert parsed["title"] == "Cadena de custodia digital en Venezuela"
    assert "Preservación inicial" in parsed["text"]
    assert "huellas criptográficas" in parsed["text"]
    assert "alert(" not in parsed["text"]
    assert "Menú principal" not in parsed["text"]


def test_doctor_estructurado_valida_corpus_docling_real():
    corpus_dir = WORKSPACE_ROOT / "Informacion_docling_rag"
    s = Settings(
        ollama_url="http://127.0.0.1:59999",  # puerto cerrado deliberado para probar degradación limpia
        model="granite4.2:8b",
        num_ctx=16384,
        openrag_url="",
        openrag_api_key="",
        corpus_dir=corpus_dir,
        output_dir=WORKSPACE_ROOT / "Articulos Generados",
        air_gapped=False,
    )
    report = asyncio.run(collect_doctor_report(s))
    by_key = {c.key: c for c in report.checks}
    assert by_key["python"].status == "ok"
    assert by_key["beeai"].status == "ok"
    assert by_key["corpus"].status == "ok"
    assert report.corpus_stats["chunks"] > 1000
    assert report.corpus_stats["sources"] >= 50
    assert by_key["ollama"].status == "error"
    assert report.overall_status == "critical"


def test_settings_from_env_ignora_cadenas_vacias_de_plantilla_env(monkeypatch):
    monkeypatch.setenv("JULL_CORPUS_DIR", "")
    monkeypatch.setenv("JULL_OUTPUT_DIR", "   ")
    monkeypatch.setenv("JULL_NUM_CTX", "")
    s = Settings.from_env(load_dotenv_file=False)
    assert s.corpus_dir == WORKSPACE_ROOT / "Informacion_docling_rag"
    assert s.output_dir == WORKSPACE_ROOT / "Articulos Generados"
    assert s.num_ctx == 16384
