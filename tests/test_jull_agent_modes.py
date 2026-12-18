import asyncio
import json
from pathlib import Path

from PIL import Image

from backend.jull_agent.config import Settings
from backend.jull_agent.modes.blog import BlogPlan, audit_seo, build_frontmatter, run_blog, slugify
from backend.jull_agent.modes.civil import check_intake, run_civil
from backend.jull_agent.modes.forensic import run_forensic
from backend.jull_agent.retrieval import KnowledgeBase, Passage


def make_settings(tmp_path):
    return Settings("http://127.0.0.1:11434", "granite4.2:8b", 16384, "", "", tmp_path, tmp_path / "out", False)


class FakeRetriever:
    name = "fake"

    def __init__(self, passages):
        self.passages = passages

    async def search(self, query, *, categories=None, k=6):
        return list(self.passages)[:k]


class FakeLLM:
    model = "fake"

    def __init__(self, texts, plan=None):
        self.texts, self.plan, self.calls = list(texts), plan, 0

    async def generate(self, system, user, **kw):
        self.calls += 1
        return self.texts.pop(0) if len(self.texts) > 1 else self.texts[0]

    async def structured(self, system, user, schema, **kw):
        if self.plan is None:
            raise RuntimeError("sin plan")
        return self.plan


CPC = [Passage("", "Código de Procedimiento Civil", "Art. 340", "El libelo de la demanda deberá expresar: 1º El Tribunal…", 5.0, "Civil", "fake", {"kind": "norma"})]


# ---------- civil ----------
def test_check_intake_reporta_ordinales_del_art_340():
    missing = check_intake({"tipo": "demanda"})
    assert any("ord. 1º" in m for m in missing) and any("ord. 8º" in m for m in missing)


def test_civil_demanda_con_cita_valida_y_marcadores(tmp_path):
    intake = {"tipo": "demanda", "materia": "Cumplimiento de contrato", "pretension": "Que cumpla el contrato",
              "hechos": ["El 5 de enero firmaron un contrato."], "demandante": {"nombre": "Ana"}, "demandado": {"nombre": "Luis"}}
    llm = FakeLLM(["## I. DE LOS HECHOS\nPRIMERO: firmaron contrato el 5 de enero.\n## II. DEL DERECHO\nEl libelo debe cumplir el artículo 340 [S1]."])
    kb = KnowledgeBase(make_settings(tmp_path), "civil", local=FakeRetriever(CPC))
    res = asyncio.run(run_civil(intake, settings=make_settings(tmp_path), llm=llm, kb=kb, use_agent=False))
    assert "[POR COMPLETAR" in res.markdown and "Código de Procedimiento Civil, Art. 340" in res.markdown
    assert not [i for i in res.issues if i.severity == "error"]
    assert res.missing and not res.ok  # faltan datos: no se declara "listo"


def test_civil_bloquea_cifra_y_articulo_inventados(tmp_path):
    intake = {"tipo": "demanda", "hechos": ["Debe dinero."], "pretension": "Pago"}
    llm = FakeLLM(["## I. DE LOS HECHOS\nDebe Bs. 50.000 desde 2020.\n## II. DEL DERECHO\nSegún el artículo 777 [S1]."])
    kb = KnowledgeBase(make_settings(tmp_path), "civil", local=FakeRetriever(CPC))
    res = asyncio.run(run_civil(intake, settings=make_settings(tmp_path), llm=llm, kb=kb, use_agent=False))
    codes = {i.code for i in res.issues}
    assert {"CIFRA_NO_SUMINISTRADA", "ARTICULO_SIN_RESPALDO"} <= codes


def test_civil_diligencia(tmp_path):
    intake = {"tipo": "diligencia", "tribunal": "Juzgado Primero", "expediente": "AP11-V-2024-1", "solicitud": "copia certificada"}
    llm = FakeLLM(["## EXPOSICIÓN Y PETICIÓN\nSolicito copia certificada del escrito de fecha [POR COMPLETAR: fecha]."])
    kb = KnowledgeBase(make_settings(tmp_path), "civil", local=FakeRetriever(CPC))
    res = asyncio.run(run_civil(intake, settings=make_settings(tmp_path), llm=llm, kb=kb, use_agent=False))
    assert "# DILIGENCIA" in res.markdown and "AP11-V-2024-1" in res.markdown and "Solicito copia certificada" in res.markdown


# ---------- forense ----------
ISO = [Passage("", "ISO/IEC 27037:2012", "Preservación", "La integridad de la evidencia digital debe preservarse.", 3.0, "Informatica", "fake", {"kind": "norma"})]
SECCIONES = ("## 4. Metodología y normas de referencia\nSe calcularon huellas conforme a [S1].\n\n## 6. Consideraciones técnicas\nEl archivo es compatible con una fotografía.\n\n"
             "## 8. Conclusiones\n1. Las propiedades observadas son compatibles con una fotografía (ver 5.1).")


def _foto(tmp_path):
    f = tmp_path / "foto.jpg"
    Image.new("RGB", (4000, 3000)).save(f, "JPEG")
    return f


def test_forense_documento_completo_y_ok(tmp_path):
    kb = KnowledgeBase(make_settings(tmp_path), "forense", local=FakeRetriever(ISO))
    res = asyncio.run(run_forensic([_foto(tmp_path)], intake={"objeto": "Examinar la foto"}, settings=make_settings(tmp_path), llm=FakeLLM([SECCIONES]), kb=kb))
    md = res.markdown
    assert res.ok and "Borrador asistido por IA" in md
    for n in range(1, 10):
        assert f"## {n}." in md, n
    assert res.facts[0]["hash"]["sha256"] in md and "ISO/IEC 27037:2012" in md
    assert "[POR COMPLETAR" in md  # perito y cadena de custodia nunca se inventan


def test_forense_rechaza_hash_inventado_y_conclusion_de_autenticidad(tmp_path):
    bad = SECCIONES.replace("compatibles con una fotografía (ver 5.1)", f"auténticas; hash {'b' * 64}. Es auténtica")
    kb = KnowledgeBase(make_settings(tmp_path), "forense", local=FakeRetriever(ISO))
    res = asyncio.run(run_forensic([_foto(tmp_path)], intake={}, settings=make_settings(tmp_path), llm=FakeLLM([bad]), kb=kb))
    codes = {i.code for i in res.issues}
    assert {"HECHO_NO_RESPALDADO", "CONCLUSION_NO_PERMITIDA"} <= codes and not res.ok


# ---------- blog ----------
def _plan(**kw):
    base = dict(primary_keyword="evidencia digital", secondary_keywords=["cadena de custodia", "hash"], title="Evidencia digital: guía práctica para peritos y abogados",
                description="Aprende qué es la evidencia digital, cómo preservarla y qué errores evitar en un proceso. Guía clara con pasos prácticos y ejemplos reales.",
                outline=["Qué es la evidencia digital", "Cómo se preserva", "Errores comunes"], faq=["¿Qué es?", "¿Cómo se preserva?", "¿Qué errores evitar?"])
    base.update(kw)
    return BlogPlan(**base)


def _body(prefix="La evidencia digital es todo dato electrónico con valor probatorio."):
    return (f"{prefix} " + "Explicamos con palabras propias cada paso del proceso. " * 12 + "\n\n## Qué es la evidencia digital\nTexto propio sobre el tema.\n\n"
            "## Cómo se preserva\nSe calcula una huella y se documenta.\n\n## Errores comunes\nAlterar el original.\n\n## Preguntas frecuentes\n\n### ¿Qué es?\nRespuesta.\n\n"
            "### ¿Cómo se preserva?\nRespuesta.\n\n### ¿Qué errores evitar?\nRespuesta.\n\n## Conclusión\nCierre.\n\n[Fuente original](https://ejemplo.com/a)")


def test_frontmatter_astro_es_yaml_valido_y_slug_limpio(monkeypatch):
    monkeypatch.delenv("JULL_FM_DATE_FIELD", raising=False)
    fm = build_frontmatter(_plan(title='Título con "comillas": y dos puntos'), source_url="https://ejemplo.com/a", author="Jull")
    assert fm.startswith("---\n") and fm.rstrip().endswith("---")
    assert "pubDate:" in fm and "draft: true" in fm and json.loads(fm.split("title: ")[1].splitlines()[0])
    assert slugify("¿Qué es la Evidencia Digital?") == "que-es-la-evidencia-digital"


def test_auditoria_seo_marca_h1_y_titulo_largo():
    _, issues = audit_seo(_plan(title="x" * 80), "# H1 prohibido\n\n## a\n## b", target_words=0)
    codes = {i.code for i in issues}
    assert {"TITULO_LONGITUD", "H1_EN_CUERPO", "POCOS_H2"} <= codes


def test_blog_flujo_completo_sin_errores(tmp_path):
    src = "Texto original muy distinto sobre otra redacción completamente diferente. " * 30
    res = asyncio.run(run_blog(source_text=src, source_title="Fuente", source_url="https://ejemplo.com/a", settings=make_settings(tmp_path),
                               llm=FakeLLM([_body()], plan=_plan()), target_words=150, use_agent=False))
    assert res.markdown.startswith("---\n") and "Fuente original" in res.markdown
    assert res.audit["copied_ratio"] < 0.06 and res.ok, [str(i) for i in res.issues]


def test_blog_repara_una_vez_si_copia_la_fuente(tmp_path):
    src = " ".join(f"termino{i}" for i in range(300))
    copiado = "## A\n" + src + "\n## B\nx\n## C\ny\n[Fuente original](https://ejemplo.com/a)"
    llm = FakeLLM([copiado, _body()], plan=_plan())
    res = asyncio.run(run_blog(source_text=src, source_url="https://ejemplo.com/a", settings=make_settings(tmp_path), llm=llm, target_words=150, use_agent=False))
    assert llm.calls == 2 and any("reparación" in n for n in res.notes) and res.audit["copied_ratio"] < 0.06


def test_blog_sin_plan_estructurado_usa_heuristica(tmp_path):
    res = asyncio.run(run_blog(source_text="seguridad informática " * 80, source_title="Seguridad", settings=make_settings(tmp_path),
                               llm=FakeLLM([_body()], plan=None), target_words=150, use_agent=False))
    assert any("heurística" in n for n in res.notes) and res.markdown.startswith("---")


def test_civil_fija_art_340_aunque_el_ranking_no_lo_traiga(tmp_path):
    folder = tmp_path / "Civil"
    folder.mkdir()
    (folder / "codigo-de-procedimiento-civil.md").write_text(
        "###### Articulo 340\n\nEl libelo de la demanda deberá expresar: 1º El Tribunal ante el cual se propone la demanda.\n\n"
        "###### Articulo 174\n\nEl poder se otorgará por instrumento autenticado.\n\n###### Articulo 900\n\nTexto sobre otra cosa distinta de todo.\n", encoding="utf-8")
    s = Settings("http://x", "m", 1, "", "", tmp_path, tmp_path / "o", False)
    kb = KnowledgeBase(s, "civil")
    res = asyncio.run(run_civil({"tipo": "demanda", "materia": "otra cosa distinta"}, settings=s, llm=FakeLLM(["## I. DE LOS HECHOS\nx\n## II. DEL DERECHO\nArtículo 340 [S1]."]), kb=kb, use_agent=False))
    assert [p.locator for p in res.passages][:2] == ["Art. 340", "Art. 174"] and not [i for i in res.issues if i.severity == "error"]
