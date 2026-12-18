import hashlib
import io

from docx import Document
from fastapi.testclient import TestClient
from PIL import Image

from backend.jull_agent.config import Settings
from backend.jull_agent.modes.blog import BlogPlan
from backend.jull_agent.web.app import create_app


class FakeWebLLM:
    model = "fake-granite"

    def __init__(self, reply: str, plan: BlogPlan | None = None):
        self.reply = reply
        self.plan = plan

    async def generate(self, system: str, user: str, **kw) -> str:
        return self.reply

    async def structured(self, system: str, user: str, schema, **kw):
        if self.plan is not None:
            return self.plan
        raise RuntimeError("sin plan estructurado")


def _build_test_corpus(root):
    civ = root / "Civil"
    civ.mkdir(parents=True)
    (civ / "codigo-de-procedimiento-civil.md").write_text(
        "###### Articulo 340\n\nEl libelo de la demanda deberá expresar: 1º El Tribunal ante el cual se propone la demanda.\n\n"
        "###### Articulo 174\n\nLas partes deberán indicar una sede o dirección en su domicilio procesal.\n",
        encoding="utf-8",
    )
    inf = root / "Informatica"
    inf.mkdir(parents=True)
    (inf / "ISO IEC 27037-2012.md").write_text(
        "# ISO/IEC 27037\n\n## Preservación\n\nLa identificación recolección adquisición y preservación de evidencia digital requiere verificar integridad mediante funciones hash criptográficas.\n",
        encoding="utf-8",
    )


def _settings(tmp_path, *, air_gapped: bool = False) -> Settings:
    corpus = tmp_path / "corpus"
    if not corpus.exists():
        _build_test_corpus(corpus)
    return Settings(
        ollama_url="http://127.0.0.1:59998",
        model="granite4.2:8b",
        num_ctx=16384,
        openrag_url="",
        openrag_api_key="",
        corpus_dir=corpus,
        output_dir=tmp_path / "out",
        air_gapped=air_gapped,
    )


def test_web_ui_y_doctor_hu1(tmp_path):
    client = TestClient(create_app(settings=_settings(tmp_path)))
    home = client.get("/")
    assert home.status_code == 200 and "JullEditor" in home.text

    doc = client.get("/api/doctor").json()
    assert doc["corpus_stats"]["chunks"] >= 3
    assert any(c["key"] == "corpus" and c["status"] == "ok" for c in doc["checks"])

    search = client.get("/api/corpus/search", params={"q": "libelo de la demanda", "mode": "civil"}).json()
    assert search["passages"] and search["passages"][0]["locator"] == "Art. 340"


def test_web_civil_validacion_y_generacion_hu2_hu4(tmp_path):
    reply = (
        "## I. DE LOS HECHOS\nPRIMERO: El demandado suscribió contrato de suministro.\n\n"
        "## II. DEL DERECHO\nFundamento la presente acción conforme al artículo 340 [S1] y artículo 174 [S2]."
    )
    client = TestClient(create_app(settings=_settings(tmp_path), llm_factory=lambda _s: FakeWebLLM(reply)))

    tpl = client.get("/api/civil/templates").json()
    assert len(tpl["requisitos_art_340"]) == 9

    val = client.post("/api/civil/validate", json={"intake": {"tipo": "demanda", "tribunal": "Juzgado Primero"}}).json()
    assert not val["complete"]
    by_ord = {o["ordinal"]: o["cumplido"] for o in val["ordinales"]}
    assert by_ord["1º"] is True and by_ord["8º"] is False

    gen = client.post(
        "/api/civil/generate",
        json={
            "intake": {
                "tipo": "demanda",
                "materia": "Cumplimiento de contrato",
                "tribunal": "Juzgado Primero Civil",
                "hechos": ["El demandado suscribió contrato de suministro."],
                "pretension": "Cumplimiento",
            },
            "use_agent": False,
        },
    )
    assert gen.status_code == 200
    payload = gen.json()
    assert "[POR COMPLETAR" in payload["markdown"]
    assert payload["passages"][0]["pid"] == "S1"
    assert not [i for i in payload["issues"] if i["severity"] == "error"]


def test_web_forense_inspect_y_generate_hu3_hu4(tmp_path):
    img_buf = io.BytesIO()
    img = Image.new("RGB", (1920, 1080), "navy")
    exif = Image.Exif()
    exif[0x010F] = "Motorola"
    img.save(img_buf, format="JPEG", exif=exif)
    raw_bytes = img_buf.getvalue()
    expected_sha256 = hashlib.sha256(raw_bytes).hexdigest()

    forensic_sections = (
        "## 4. Metodología y normas de referencia\nSe aplicaron pautas de preservación digital [S1].\n\n"
        "## 6. Consideraciones técnicas\nLas propiedades examinadas son compatibles con imagen JPEG.\n\n"
        "## 8. Conclusiones\n1. Propiedades compatibles con imagen JPEG recibida (ver 5.1)."
    )
    client = TestClient(create_app(settings=_settings(tmp_path), llm_factory=lambda _s: FakeWebLLM(forensic_sections)))

    insp = client.post(
        "/api/forense/inspect",
        files=[("files", ("IMG-20260501-WA0004.jpg", raw_bytes, "image/jpeg"))],
    )
    assert insp.status_code == 200
    facts = insp.json()["facts"]
    assert facts[0]["hash"]["sha256"] == expected_sha256
    assert facts[0]["modalidad"] == "whatsapp_imagen"

    gen = client.post(
        "/api/forense/generate",
        files=[("files", ("IMG-20260501-WA0004.jpg", raw_bytes, "image/jpeg"))],
        data={"expediente": "MP-2026-99", "objeto": "Verificar integridad y metadatos"},
    )
    assert gen.status_code == 200
    body = gen.json()
    assert body["ok"] is True
    assert expected_sha256 in body["markdown"]
    assert body["passages"]


def test_web_blog_docx_e_historial(tmp_path):
    plan = BlogPlan(
        primary_keyword="evidencia digital",
        secondary_keywords=["cadena de custodia", "hash sha256"],
        title="Evidencia digital: guía práctica para peritos forenses",
        description="Aprende qué es la evidencia digital, cómo preservarla con hash SHA-256 y qué errores evitar en la cadena de custodia técnica.",
        outline=["Qué es la evidencia digital", "Cómo preservar la integridad", "Errores habituales"],
        faq=["¿Qué es la evidencia digital?", "¿Para qué sirve el hash?", "¿Qué errores evitar?"],
    )
    article_body = (
        "La evidencia digital comprende todo registro electrónico susceptible de examen técnico. "
        + ("Documentar cada soporte con rigor metodológico evita cuestionamientos posteriores. " * 14)
        + "\n\n## Qué es la evidencia digital\nExplicación técnica clara.\n\n"
        "## Cómo preservar la integridad\nCálculo inmediato de huellas criptográficas.\n\n"
        "## Errores habituales\nManipular el archivo original sin copia.\n\n"
        "## Preguntas frecuentes\n\n### ¿Qué es la evidencia digital?\nEs información almacenada en formato binario.\n\n"
        "### ¿Para qué sirve el hash?\nGarantiza comprobar integridad matemática.\n\n"
        "### ¿Qué errores evitar?\nAbrir archivos directamente sobre el medio original.\n\n"
        "## Conclusión\nSíntesis práctica.\n\n[Fuente original](https://ejemplo.org/base)"
    )
    client = TestClient(create_app(settings=_settings(tmp_path, air_gapped=True), llm_factory=lambda _s: FakeWebLLM(article_body, plan=plan)))

    # En air-gapped debe rechazar descarga por URL externa
    blocked = client.post("/api/blog/generate", json={"url": "https://ejemplo.org/base"})
    assert blocked.status_code == 400 and "air-gapped" in blocked.json()["detail"].lower()

    # Con texto fuente local funciona 100% offline
    ok_res = client.post(
        "/api/blog/generate",
        json={
            "source_text": "Texto base completamente diferente sobre almacenamiento magnético antiguo. " * 25,
            "source_title": "Referencia técnica",
            "source_url": "https://ejemplo.org/base",
            "target_words": 180,
            "use_agent": False,
        },
    )
    assert ok_res.status_code == 200
    blog_data = ok_res.json()
    assert blog_data["markdown"].startswith("---\n")
    assert blog_data["ok"] is True

    # Exportar a .docx
    docx_res = client.post("/api/export/docx", json={"markdown": blog_data["markdown"], "title": plan.title})
    assert docx_res.status_code == 200
    doc = Document(io.BytesIO(docx_res.content))
    assert any("Qué es la evidencia digital" in p.text for p in doc.paragraphs)

    # Historial contiene el borrador recién guardado
    hist = client.get("/api/history").json()
    assert len(hist["items"]) == 1
    item = hist["items"][0]
    loaded = client.get(f"/api/history/{item['mode']}/{item['name']}").json()
    assert "evidencia digital" in loaded["markdown"].lower()
