import asyncio

from backend.jull_agent.retrieval import LocalCorpusRetriever, Passage
from backend.jull_agent.retrieval.local_corpus import chunk_markdown, kind_of, source_name
from backend.jull_agent.verify import article_mentions, render_references, similarity_report, verify_citations
from pathlib import Path

MD = """---
nombre_oficial: "INDICE DE ARTICULOS"
---
# Ley de prueba

| 1 | La Ley es obligatoria desde su publicación en la Gaceta Ofic... | --- |

###### Articulo 1

La Ley es obligatoria desde su publicación en la Gaceta Oficial de la República.

###### Articulo 3 - La Ley no tiene efecto retroactivo

La Ley no tiene efecto retroactivo, salvo disposición en contrario.

###### Articulo 1

423°

La experticia se hará por tres expertos, a menos que las partes convengan en que se haga por uno solo.
"""


def test_chunk_markdown_reconstruye_articulo_partido_y_acepta_encabezado_con_titulo():
    chunks = chunk_markdown(MD)
    locators = [c[0] for c in chunks]
    assert "Art. 1" in locators and "Art. 3" in locators
    repaired = [c for c in chunks if c[2]]
    assert repaired and repaired[0][0] == "Art. 1423"
    assert "experticia" in repaired[0][1]
    assert not any("Ofic..." in c[1] for c in chunks)  # el índice truncado no se indexa


def test_alias_de_fuentes_no_confunde_articulo_doctrinal_con_norma_iso():
    name = source_name(Path("ISO-IEC 27042 2015.md"))
    assert "doctrina" in name.lower() and kind_of(name) == "doctrina"
    assert kind_of(source_name(Path("ISO IEC 27037-2012.md"))) == "norma"


def test_recuperador_local_encuentra_articulo_y_sabe_que_existe(tmp_path):
    folder = tmp_path / "Civil"
    folder.mkdir()
    (folder / "codigo-civil.md").write_text(MD, encoding="utf-8")
    r = LocalCorpusRetriever(tmp_path)
    found = asyncio.run(r.search("la experticia se hará por tres expertos", k=2))
    assert found and found[0].locator == "Art. 1423" and found[0].meta["repaired"]
    assert r.article_exists("Código Civil", "3") and not r.article_exists("Código Civil", "999")


def _ctx():
    return [
        Passage("S1", "Código de Procedimiento Civil", "Art. 340", "El libelo de la demanda deberá expresar…", meta={"kind": "norma"}),
        Passage("S2", "Código de Procedimiento Civil", "Art. 642", "Se expresarán los requisitos exigidos en el Artículo 341 de este código.", meta={"kind": "norma"}),
    ]


def test_article_mentions_formatos_habituales():
    assert article_mentions("artículos 340 y 341; arts. 4, 8 y 9; artículo 1.423") == ["340", "341", "4", "8", "9", "1423"]


def test_verificador_distingue_respaldado_indirecto_y_sin_respaldo():
    text = "Conforme al artículo 340 [S1]. Véase el artículo 341 [S2]. También el artículo 777 [S1]. Ver [S9]."
    codes = {i.code: i.severity for i in verify_citations(text, _ctx())}
    assert codes["ARTICULO_INDIRECTO"] == "warn"
    assert codes["ARTICULO_SIN_RESPALDO"] == "error"
    assert codes["CITA_INEXISTENTE"] == "error"


def test_gaceta_no_verificada_y_parrafo_sin_cita():
    issues = verify_citations("Según el artículo 340, véase Gaceta Oficial N° 37.313.", _ctx())
    codes = {i.code for i in issues}
    assert {"GACETA_NO_VERIFICADA", "PARRAFO_SIN_CITA"} <= codes


def test_referencias_solo_incluyen_lo_citado_y_marcan_numeracion_reconstruida():
    ps = _ctx() + [Passage("S3", "Código Civil", "Art. 1423", "x", meta={"kind": "norma", "repaired": True})]
    out = render_references("Texto [S1] y [S3].", ps)
    assert "[S1]" in out and "[S3]" in out and "[S2]" not in out.split("Fuentes normativas citadas")[1]
    assert "reconstruida" in out


def test_similitud_detecta_copia_literal():
    src = " ".join(f"palabra{i}" for i in range(200))
    assert similarity_report(src, src)["verdict"] == "error"
    assert similarity_report(src, " ".join(f"otra{i}" for i in range(200)))["verdict"] == "ok"
