"""Recuperador local sin dependencias: índice BM25 a nivel de ARTÍCULO sobre el corpus Docling.

Por qué existe: OpenRAG (Langflow + OpenSearch + Docling Serve) es el motor recomendado, pero
exige Docker/Podman y varios servicios. Este recuperador mantiene la promesa air-gapped de
JullEditor y, además, conoce los artículos que existen de cada norma, lo que permite verificar
citas aunque el LLM las invente.

Nota sobre el corpus: el campo `nombre_oficial` del frontmatter Docling es poco fiable
('INTERNATIONAL STANDARD', 'PREAMBULO', 'INDICE DE ARTICULOS'…), por eso el nombre citable se
deriva del nombre de archivo y de una tabla de alias curada (`SOURCE_ALIASES`).
"""

from __future__ import annotations

import json
import math
import re
import unicodedata
from collections import defaultdict
from pathlib import Path

from backend.jull_agent.retrieval.base import Passage

# Alias curados: coincidencia por fragmento del nombre de archivo (minúsculas).
SOURCE_ALIASES: dict[str, str] = {
    "codigo-de-procedimiento-civil": "Código de Procedimiento Civil",
    "codigo-civil": "Código Civil",
    "constitucion-nacional": "Constitución de la República Bolivariana de Venezuela",
    "ley-sobre-mensajes-de-datos": "Ley sobre Mensajes de Datos y Firmas Electrónicas",
    "ley especial de delitos inform": "Ley Especial contra los Delitos Informáticos",
    "ley-de-infogobierno": "Ley de Infogobierno",
    "manual_único_de_cadena": "Manual Único de Cadena de Custodia de Evidencias",
    "iso iec 27037": "ISO/IEC 27037:2012",
    # OJO: el archivo 'ISO-IEC 27042 2015.md' NO es la norma ISO: es el artículo de Alvarez y Loja
    # (Revista Espacios, vol. 46 n.º 4, 2025) que la aplica. Citarlo como "ISO/IEC 27042:2015"
    # sería una atribución falsa; se rotula como lo que es. Falta incorporar el texto de la norma.
    "iso-iec 27042": "Alvarez y Loja (2025), Peritaje informático según ISO/IEC 27037 y 27042 [doctrina]",
    "el peritaje inform": "El peritaje informático [doctrina]",
    "cyb_ecu_delitos": "Delitos informáticos, doctrina de Ecuador [doctrina no venezolana]",
    "analisis forense en android": "Análisis forense en Android con AVILLA Forensics [doctrina]",
    "criminolog": "La criminología, una ciencia dinámica [doctrina]",
    "iped-manual": "Manual de IPED (herramienta forense) [manual técnico]",
    "nist sp 800-101": "NIST SP 800-101 Rev. 1",
    "nist sp 800-86": "NIST SP 800-86",
    "rfc 3227": "RFC 3227",
    "acpo_good_practice": "ACPO Good Practice Guide for Digital Evidence v5",
    "creación del cenif": "Creación del CENIF (G.O. 39.847)",
    "suscerte": "Normativas SUSCERTE Forense Digital y Firma Electrónica",
}

EXCLUDED_DIRS = {"Colombia"}  # el proyecto es monojurisdiccional (Venezuela) desde v3.2.0

# Un pasaje doctrinal ilustra, pero NO fundamenta: los modos jurídicos lo rotulan aparte.
DOCTRINE_MARK = "[doctrina"
MANUAL_MARK = "[manual"


def kind_of(source: str) -> str:
    low = source.lower()
    if DOCTRINE_MARK in low:
        return "doctrina"
    if MANUAL_MARK in low:
        return "manual"
    return "norma"


# Acepta "###### Articulo 3 - La Ley no tiene efecto retroactivo" (encabezado con título) además del simple.
_ARTICLE_HEADING = re.compile(r"^#{2,6}\s*Art[ií]culo\s+([0-9]+(?:[\-\.][0-9A-Za-z]+)?)\b[ºo°]?[^\n]*$", re.M | re.I)
_ARTICLE_INLINE = re.compile(r"^Art[ií]culo\s+([0-9]+)\s*[ºo°]?\s*[\.\-–:]", re.M | re.I)
_HEADING = re.compile(r"^(#{1,6})\s+(.+?)\s*$", re.M)
_SPLIT_THOUSANDS = re.compile(r"\s*(\d{3})\s*[°º]\s*")
_INDEX_ROW = re.compile(r"^\|\s*\d+\s*\|.*\.\.\.\s*\|.*$", re.M)  # filas truncadas del índice Docling
_FRONTMATTER = re.compile(r"\A---\n.*?\n---\n", re.S)
_STOPWORDS = frozenset(
    "de la el en y a los las del se que por un una con para al lo como mas o es su sus no si ha son este esta "
    "ser sobre entre ya le o sin tambien fue haya sea sera podra deber debera todo toda todos todas".split()
)
MAX_CHUNK_CHARS = 1800


def normalize(text: str) -> str:
    text = unicodedata.normalize("NFD", text.lower())
    return "".join(c for c in text if unicodedata.category(c) != "Mn")


def tokenize(text: str) -> list[str]:
    tokens = []
    for tok in re.findall(r"[a-z0-9]+", normalize(text)):
        if tok in _STOPWORDS or len(tok) < 2:
            continue
        if len(tok) > 4 and tok.endswith("es"):
            tok = tok[:-2]
        elif len(tok) > 3 and tok.endswith("s"):
            tok = tok[:-1]
        tokens.append(tok)
    return tokens


def source_name(path: Path) -> str:
    stem = path.stem
    lowered = stem.lower()
    for fragment, alias in SOURCE_ALIASES.items():
        if fragment in lowered:
            return alias
    pretty = re.sub(r"[-_]+", " ", stem).strip()
    return pretty[:1].upper() + pretty[1:] if pretty else stem


def _split_long(text: str) -> list[str]:
    if len(text) <= MAX_CHUNK_CHARS:
        return [text]
    parts, buf = [], ""
    for para in re.split(r"\n\s*\n", text):
        if buf and len(buf) + len(para) > MAX_CHUNK_CHARS:
            parts.append(buf.strip())
            buf = ""
        buf += para + "\n\n"
    if buf.strip():
        parts.append(buf.strip())
    return parts


def chunk_markdown(md: str) -> list[tuple[str, str, bool]]:
    """Devuelve [(locator, texto, numeracion_reparada)] para un documento Docling en Markdown."""
    md = _FRONTMATTER.sub("", md, count=1)
    md = _INDEX_ROW.sub("", md)
    chunks: list[tuple[str, str, bool]] = []

    matches = list(_ARTICLE_HEADING.finditer(md)) or list(_ARTICLE_INLINE.finditer(md))
    if matches:
        for i, m in enumerate(matches):
            end = matches[i + 1].start() if i + 1 < len(matches) else len(md)
            body = md[m.end() : end].strip() if m.re is _ARTICLE_HEADING else md[m.start() : end].strip()
            body = re.sub(r"^#+\s*$", "", body, flags=re.M).strip()
            number = m.group(1).strip()
            repaired = False
            # Defecto del corpus (Código Civil, 2.ª mitad): Docling partió "Artículo 1.423" en un
            # encabezado "Articulo 1" + cuerpo "423° …". Se reconstruye 1.423 y se marca para verificar.
            fix = _SPLIT_THOUSANDS.match(body)
            if fix and number.isdigit() and int(number) < 10:
                number, body, repaired = f"{number}{fix.group(1)}", body[fix.end() :].strip(), True
            if len(body) < 20:
                continue
            for part in _split_long(body):
                chunks.append((f"Art. {number}", part, repaired))
        return chunks

    # Documentos sin artículos (ISO, NIST, manuales): ventanas bajo el último encabezado visto.
    headings = [(h.start(), h.group(2).strip(" #*")) for h in _HEADING.finditer(md)]
    pos, h_idx, current = 0, -1, "Documento"
    for block in re.split(r"\n\s*\n", md):
        pos = md.find(block, pos) if block else pos
        while h_idx + 1 < len(headings) and headings[h_idx + 1][0] <= pos:
            h_idx += 1
            current = headings[h_idx][1][:90]
        block = block.strip()
        if len(block) < 40 or block.startswith("#") and len(block) < 120:
            continue
        for part in _split_long(block):
            chunks.append((current, part, False))
    return chunks


class LocalCorpusRetriever:
    """BM25 sobre chunks. Construcción perezosa y caché JSON invalidada por (ruta, tamaño, mtime)."""

    name = "local"

    def __init__(self, corpus_dir: Path, cache_dir: Path | None = None, include_dirs: set[str] | None = None):
        self.corpus_dir = Path(corpus_dir)
        self.cache_dir = Path(cache_dir) if cache_dir else None
        self.include_dirs = include_dirs
        self._chunks: list[dict] = []
        self._postings: dict[str, list[tuple[int, int]]] = {}
        self._doc_len: list[int] = []
        self._avg_len = 1.0
        self._articles: dict[str, set[str]] = defaultdict(set)
        self._built = False

    # ---------- construcción ----------
    def _files(self) -> list[Path]:
        files = []
        for path in sorted(self.corpus_dir.rglob("*.md")):
            rel = path.relative_to(self.corpus_dir)
            top = rel.parts[0] if len(rel.parts) > 1 else ""
            if top in EXCLUDED_DIRS:
                continue
            if self.include_dirs is not None and top not in self.include_dirs:
                continue
            files.append(path)
        return files

    def _signature(self, files: list[Path]) -> str:
        return json.dumps([[str(f), f.stat().st_size, int(f.stat().st_mtime)] for f in files])

    def build(self) -> None:
        if self._built:
            return
        files = self._files()
        signature = self._signature(files)
        cache_file = self.cache_dir / "corpus_chunks.json" if self.cache_dir else None
        chunks: list[dict] | None = None
        if cache_file and cache_file.exists():
            try:
                cached = json.loads(cache_file.read_text(encoding="utf-8"))
                if cached.get("signature") == signature:
                    chunks = cached["chunks"]
            except (OSError, ValueError, KeyError):
                chunks = None
        if chunks is None:
            chunks = []
            for path in files:
                rel = path.relative_to(self.corpus_dir)
                category = rel.parts[0] if len(rel.parts) > 1 else ""
                try:
                    md = path.read_text(encoding="utf-8", errors="ignore")
                except OSError:
                    continue
                name = source_name(path)
                for locator, text, repaired in chunk_markdown(md):
                    chunks.append(
                        {"source": name, "locator": locator, "text": text, "category": category, "repaired": repaired}
                    )
            if cache_file:
                try:
                    cache_file.parent.mkdir(parents=True, exist_ok=True)
                    cache_file.write_text(
                        json.dumps({"signature": signature, "chunks": chunks}, ensure_ascii=False), encoding="utf-8"
                    )
                except OSError:
                    pass
        self._index(chunks)
        self._built = True

    def _index(self, chunks: list[dict]) -> None:
        self._chunks = chunks
        postings: dict[str, list[tuple[int, int]]] = defaultdict(list)
        lengths: list[int] = []
        for idx, chunk in enumerate(chunks):
            # el localizador y la fuente también puntúan: "artículo 340 código procedimiento civil"
            tokens = tokenize(f"{chunk['source']} {chunk['locator']} {chunk['text']}")
            lengths.append(len(tokens))
            tf: dict[str, int] = defaultdict(int)
            for tok in tokens:
                tf[tok] += 1
            for tok, count in tf.items():
                postings[tok].append((idx, count))
            if chunk["locator"].startswith("Art. "):
                self._articles[chunk["source"]].add(chunk["locator"][5:].strip())
        self._postings = dict(postings)
        self._doc_len = lengths
        self._avg_len = (sum(lengths) / len(lengths)) if lengths else 1.0

    # ---------- consulta ----------
    def stats(self) -> dict:
        self.build()
        return {"chunks": len(self._chunks), "sources": len({c["source"] for c in self._chunks})}

    def article_exists(self, source: str, number: str) -> bool:
        self.build()
        return number.strip() in self._articles.get(source, set())

    def get_article(self, source: str, number: str) -> Passage | None:
        """Pasaje exacto de un artículo (búsqueda por localizador, no por relevancia léxica)."""
        self.build()
        parts = [c for c in self._chunks if c["source"] == source and c["locator"] == f"Art. {number.strip()}"]
        if not parts:
            return None
        first = parts[0]
        return Passage("", source, first["locator"], "\n\n".join(c["text"] for c in parts)[:3000], 99.0, first["category"], self.name,
                       {"kind": kind_of(source), "repaired": bool(first.get("repaired")), "pinned": True})

    def _bm25(self, query_tokens: list[str], k1: float = 1.5, b: float = 0.75) -> dict[int, float]:
        n_docs = len(self._chunks)
        scores: dict[int, float] = defaultdict(float)
        for tok in set(query_tokens):
            posting = self._postings.get(tok)
            if not posting:
                continue
            idf = math.log(1 + (n_docs - len(posting) + 0.5) / (len(posting) + 0.5))
            for idx, tf in posting:
                norm = tf * (k1 + 1) / (tf + k1 * (1 - b + b * self._doc_len[idx] / self._avg_len))
                scores[idx] += idf * norm
        return scores

    async def search(self, query: str, *, categories: list[str] | None = None, k: int = 6) -> list[Passage]:
        self.build()
        scores = self._bm25(tokenize(query))
        wanted = {c.lower() for c in categories} if categories else None
        ranked = sorted(scores.items(), key=lambda kv: kv[1], reverse=True)
        out: list[Passage] = []
        for idx, score in ranked:
            chunk = self._chunks[idx]
            if wanted and chunk["category"].lower() not in wanted:
                continue
            out.append(
                Passage(
                    pid="",
                    source=chunk["source"],
                    locator=chunk["locator"],
                    text=chunk["text"],
                    score=round(score, 3),
                    category=chunk["category"],
                    backend=self.name,
                    meta={"kind": kind_of(chunk["source"]), "repaired": bool(chunk.get("repaired"))},
                )
            )
            if len(out) >= k:
                break
        return out
