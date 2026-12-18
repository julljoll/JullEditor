"""Exportador determinista de borradores Markdown a Word (.docx) para revisión y firma.

No interviene ningún LLM: traduce de forma exacta encabezados, advertencias, listas,
tablas (hashes SHA-256, identificación, cadena de custodia), líneas de firma y resalta
los marcadores `[POR COMPLETAR: …]` para que el operador los complete antes de firmar.
"""

from __future__ import annotations

import io
import re
from pathlib import Path

from docx import Document
from docx.enum.text import WD_COLOR_INDEX
from docx.shared import Inches, Pt, RGBColor

_FRONTMATTER_RE = re.compile(r"\A---\n(.*?)\n---\n", re.S)
_HEADING_RE = re.compile(r"^(#{1,4})\s+(.+?)\s*$")
_BULLET_RE = re.compile(r"^\s*[-*]\s+(.+)$")
_NUMBERED_RE = re.compile(r"^\s*(\d+)\.\s+(.+)$")
_HR_RE = re.compile(r"^\s*---+\s*$")
_INLINE_TOKEN_RE = re.compile(
    r"(\[POR COMPLETAR[^\]]*\]|\*\*[^*]+\*\*|`[^`]+`|\*[^*\n]+\*|_[^_\n]+_)"
)


def _extract_frontmatter_title(markdown: str) -> tuple[str, str]:
    match = _FRONTMATTER_RE.match(markdown)
    if not match:
        return "", markdown
    fm_block = match.group(1)
    body = markdown[match.end() :]
    title = ""
    for line in fm_block.splitlines():
        if line.lower().startswith("title:"):
            raw = line.split(":", 1)[1].strip().strip('"').strip("'")
            title = raw
            break
    return title, body


def _append_rich_runs(paragraph, text: str) -> None:
    """Añade fragmentos respetando negritas, cursivas, código inline y resaltando [POR COMPLETAR]."""
    pos = 0
    for match in _INLINE_TOKEN_RE.finditer(text):
        if match.start() > pos:
            paragraph.add_run(text[pos : match.start()])
        token = match.group(0)
        if token.upper().startswith("[POR COMPLETAR"):
            run = paragraph.add_run(token)
            run.bold = True
            run.font.highlight_color = WD_COLOR_INDEX.YELLOW
        elif token.startswith("**") and token.endswith("**"):
            run = paragraph.add_run(token[2:-2])
            run.bold = True
        elif token.startswith("`") and token.endswith("`"):
            run = paragraph.add_run(token[1:-1])
            run.font.name = "Consolas"
            run.font.size = Pt(9.5)
        elif (token.startswith("*") and token.endswith("*")) or (token.startswith("_") and token.endswith("_")):
            run = paragraph.add_run(token[1:-1])
            run.italic = True
        else:
            paragraph.add_run(token)
        pos = match.end()
    if pos < len(text):
        paragraph.add_run(text[pos:])


def _parse_table_row(line: str) -> list[str]:
    stripped = line.strip()
    if stripped.startswith("|"):
        stripped = stripped[1:]
    if stripped.endswith("|"):
        stripped = stripped[:-1]
    return [cell.strip() for cell in stripped.split("|")]


def _is_separator_row(cells: list[str]) -> bool:
    return bool(cells) and all(re.fullmatch(r":?-{2,}:?", c.replace(" ", "")) for c in cells)


def _render_table(doc: Document, table_lines: list[str]) -> None:
    rows = [_parse_table_row(ln) for ln in table_lines if ln.strip()]
    rows = [r for r in rows if not _is_separator_row(r)]
    if not rows:
        return
    col_count = max(len(r) for r in rows)
    table = doc.add_table(rows=len(rows), cols=col_count)
    table.style = "Table Grid"
    for r_idx, row_cells in enumerate(rows):
        for c_idx in range(col_count):
            val = row_cells[c_idx] if c_idx < len(row_cells) else ""
            cell_para = table.cell(r_idx, c_idx).paragraphs[0]
            cell_para.paragraph_format.space_after = Pt(2)
            _append_rich_runs(cell_para, val)
            if r_idx == 0:
                for run in cell_para.runs:
                    run.bold = True
    doc.add_paragraph()


def build_docx_document(markdown: str, title: str = "") -> Document:
    """Construye un objeto `docx.Document` a partir de un borrador Markdown de JullAgent."""
    fm_title, body = _extract_frontmatter_title(markdown or "")
    effective_title = title.strip() or fm_title.strip()

    doc = Document()
    for section in doc.sections:
        section.top_margin = Inches(0.95)
        section.bottom_margin = Inches(0.95)
        section.left_margin = Inches(1.05)
        section.right_margin = Inches(1.0)

    normal_style = doc.styles["Normal"]
    normal_style.font.name = "Calibri"
    normal_style.font.size = Pt(11)

    lines = body.splitlines()
    has_h1 = any(ln.lstrip().startswith("# ") for ln in lines)
    if effective_title and not has_h1:
        h = doc.add_heading(effective_title, level=1)
        h.paragraph_format.space_after = Pt(8)

    idx = 0
    total = len(lines)
    while idx < total:
        line = lines[idx]
        stripped = line.strip()

        if not stripped:
            idx += 1
            continue

        # Tablas Markdown
        if stripped.startswith("|") and "|" in stripped[1:]:
            table_buf: list[str] = []
            while idx < total and lines[idx].strip().startswith("|"):
                table_buf.append(lines[idx])
                idx += 1
            _render_table(doc, table_buf)
            continue

        # Separador horizontal
        if _HR_RE.match(stripped):
            p = doc.add_paragraph()
            run = p.add_run("─" * 48)
            run.font.color.rgb = RGBColor(160, 160, 160)
            idx += 1
            continue

        # Encabezados
        m_head = _HEADING_RE.match(stripped)
        if m_head:
            level = min(len(m_head.group(1)), 4)
            h_para = doc.add_heading(level=level)
            _append_rich_runs(h_para, m_head.group(2))
            idx += 1
            continue

        # Bloques de cita / advertencia (> **Borrador asistido por IA...**)
        if stripped.startswith(">"):
            quote_lines: list[str] = []
            while idx < total and lines[idx].strip().startswith(">"):
                quote_lines.append(lines[idx].strip().lstrip(">").strip())
                idx += 1
            p = doc.add_paragraph()
            p.paragraph_format.left_indent = Inches(0.3)
            p.paragraph_format.right_indent = Inches(0.2)
            p.paragraph_format.space_before = Pt(4)
            p.paragraph_format.space_after = Pt(8)
            _append_rich_runs(p, " ".join(quote_lines))
            for run in p.runs:
                if not run.font.highlight_color:
                    run.font.color.rgb = RGBColor(120, 53, 15)
            continue

        # Lista con viñetas
        m_bul = _BULLET_RE.match(line)
        if m_bul:
            p = doc.add_paragraph(style="List Bullet")
            _append_rich_runs(p, m_bul.group(1).strip())
            idx += 1
            continue

        # Lista numerada
        m_num = _NUMBERED_RE.match(line)
        if m_num:
            p = doc.add_paragraph(style="List Number")
            _append_rich_runs(p, m_num.group(2).strip())
            idx += 1
            continue

        # Párrafo estándar (acumula líneas contiguas simples; respeta doble espacio final como salto)
        para_parts: list[str] = []
        while idx < total:
            cur = lines[idx]
            cur_s = cur.strip()
            if (
                not cur_s
                or cur_s.startswith(("#", ">", "|"))
                or _HR_RE.match(cur_s)
                or _BULLET_RE.match(cur)
                or _NUMBERED_RE.match(cur)
            ):
                break
            para_parts.append(cur_s)
            idx += 1
            if cur.endswith("  "):
                break

        p = doc.add_paragraph()
        p.paragraph_format.space_after = Pt(6)
        _append_rich_runs(p, " ".join(para_parts))

    return doc


def markdown_to_docx_bytes(markdown: str, title: str = "") -> bytes:
    """Convierte Markdown a bytes `.docx` listos para respuesta HTTP o escritura en disco."""
    doc = build_docx_document(markdown, title=title)
    buffer = io.BytesIO()
    doc.save(buffer)
    return buffer.getvalue()


def save_docx(markdown: str, target_path: Path, title: str = "") -> Path:
    """Guarda el documento `.docx` en `target_path` (creando directorios padre si hace falta)."""
    target_path = Path(target_path)
    target_path.parent.mkdir(parents=True, exist_ok=True)
    target_path.write_bytes(markdown_to_docx_bytes(markdown, title=title))
    return target_path
