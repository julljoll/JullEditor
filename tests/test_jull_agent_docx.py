import io

from docx import Document
from docx.enum.text import WD_COLOR_INDEX

from backend.jull_agent.docx_export import markdown_to_docx_bytes, save_docx

SAMPLE_MD = """---
title: "Informe de Prueba Pericial"
pubDate: 2026-12-18
draft: true
---
# INFORME TÉCNICO FORENSE

> **Borrador asistido por IA.** Requiere revisión y firma del perito responsable.

## 1. Material examinado

| # | Archivo | SHA-256 |
|---|---|---|
| 1 | `foto.jpg` | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` |

## 2. Datos pendientes

Perito designado: [POR COMPLETAR: nombre y credenciales del perito]

- Punto técnico primero con cita [S1].
- Punto técnico segundo.
"""


def test_markdown_to_docx_preserva_tablas_hashes_y_resalta_por_completar(tmp_path):
    raw = markdown_to_docx_bytes(SAMPLE_MD)
    assert raw[:2] == b"PK"

    doc = Document(io.BytesIO(raw))
    full_text = "\n".join(p.text for p in doc.paragraphs)
    assert "INFORME TÉCNICO FORENSE" in full_text
    assert "Borrador asistido por IA." in full_text
    assert "[POR COMPLETAR: nombre y credenciales del perito]" in full_text

    # Verificar que el marcador [POR COMPLETAR] quedó resaltado en amarillo
    highlighted = [
        run.text
        for p in doc.paragraphs
        for run in p.runs
        if run.font.highlight_color == WD_COLOR_INDEX.YELLOW
    ]
    assert any("POR COMPLETAR" in t for t in highlighted)

    # Verificar tabla de hashes
    assert len(doc.tables) == 1
    table_text = " ".join(cell.text for row in doc.tables[0].rows for cell in row.cells)
    assert "foto.jpg" in table_text
    assert "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855" in table_text

    saved = save_docx(SAMPLE_MD, tmp_path / "salida" / "informe.docx")
    assert saved.exists() and saved.stat().st_size > 1000
