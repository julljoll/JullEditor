"""Extracción segura de artículos web con protección anti-SSRF por salto y verificación TLS.

Corrige las brechas detectadas en ARQUITECTURA_AGENTE.md (§ 4.4):
- Verificación estricta de certificados TLS (`verify=True`).
- Validación anti-SSRF en la URL inicial y en cada redirección (`follow_redirects=False`).
- Bloqueo total de red externa cuando `JULLEDITOR_AIR_GAPPED=1`.
- Límite de tamaño de respuesta (3 MB) y limpieza de HTML sin dependencias legadas.
"""

from __future__ import annotations

import asyncio
import ipaddress
import os
import re
import socket
from typing import Any
from urllib.parse import urljoin, urlparse

import httpx
from bs4 import BeautifulSoup

MAX_BYTES = 3 * 1024 * 1024
MAX_REDIRECTS = 4
USER_AGENT = "JullEditor/5.0 (+lectura-editorial-local)"


def _is_air_gapped() -> bool:
    return os.getenv("JULLEDITOR_AIR_GAPPED", "").strip().lower() in {"1", "true", "yes", "on"}


def _is_forbidden_ip(ip_str: str) -> bool:
    ip_obj = ipaddress.ip_address(ip_str)
    return bool(
        ip_obj.is_loopback
        or ip_obj.is_private
        or ip_obj.is_link_local
        or ip_obj.is_multicast
        or ip_obj.is_reserved
        or ip_obj.is_unspecified
    )


def is_safe_url(url: str) -> bool:
    """Valida esquema http/https y rechaza IPs internas, privadas, loopback o link-local (SSRF)."""
    try:
        parsed = urlparse(url.strip())
        if parsed.scheme not in ("http", "https"):
            return False
        hostname = (parsed.hostname or "").strip().lower()
        if not hostname or hostname in {"localhost", "127.0.0.1", "::1", "0.0.0.0"} or hostname.endswith(".local"):
            return False

        # Si ya es un literal IP, validarlo sin DNS adicional
        try:
            if _is_forbidden_ip(hostname):
                return False
            return True
        except ValueError:
            pass

        addr_info = socket.getaddrinfo(hostname, None)
        if not addr_info:
            return False
        for _, _, _, _, sockaddr in addr_info:
            ip_str = sockaddr[0].split("%", 1)[0]
            if _is_forbidden_ip(ip_str):
                return False
        return True
    except Exception:
        return False


def parse_html_to_clean_article(html: str, url: str = "") -> dict[str, Any]:
    """Extrae título, metadatos básicos y cuerpo limpio de un documento HTML."""
    soup = BeautifulSoup(html or "", "html.parser")

    # 1. Título
    title = ""
    og_title = soup.find("meta", property="og:title") or soup.find("meta", attrs={"name": "twitter:title"})
    if og_title and og_title.get("content"):
        title = str(og_title["content"]).strip()
    if not title and soup.find("h1"):
        title = soup.find("h1").get_text(" ", strip=True)
    if not title and soup.title and soup.title.string:
        title = soup.title.string.strip()

    # 2. Metadatos opcionales
    meta_desc = ""
    desc_tag = soup.find("meta", attrs={"name": "description"}) or soup.find("meta", property="og:description")
    if desc_tag and desc_tag.get("content"):
        meta_desc = str(desc_tag["content"]).strip()

    source_author = ""
    author_tag = soup.find("meta", attrs={"name": "author"}) or soup.find("meta", property="article:author")
    if author_tag and author_tag.get("content"):
        source_author = str(author_tag["content"]).strip()

    source_lang = ""
    if soup.html and soup.html.get("lang"):
        source_lang = str(soup.html["lang"]).strip()

    # 3. Eliminar etiquetas de ruido estructural
    for tag_name in (
        "script",
        "style",
        "nav",
        "footer",
        "header",
        "aside",
        "form",
        "noscript",
        "iframe",
        "svg",
        "button",
        "input",
        "select",
        "dialog",
    ):
        for match in soup.find_all(tag_name):
            match.decompose()

    # 4. Seleccionar el contenedor principal por densidad de párrafos útiles
    candidates = list(soup.find_all("article"))
    main_elem = soup.find("main") or soup.find(attrs={"role": "main"})
    if main_elem:
        candidates.append(main_elem)
    for elem in soup.find_all(
        attrs={
            "class": re.compile(
                r"post-content|article-body|entry-content|story-body|content-body|blog-post|rich-text|article__content",
                re.I,
            )
        }
    ):
        candidates.append(elem)
    if soup.body:
        candidates.append(soup.body)

    def _score(container) -> int:
        if not container:
            return 0
        return sum(len(p.get_text(" ", strip=True)) for p in container.find_all("p") if len(p.get_text(" ", strip=True)) > 20)

    container = max(candidates, key=_score) if candidates else (soup.body or soup)

    noise_re = re.compile(
        r"\b(ad-box|advertisement|ad-container|social-share|share-buttons|cookie-notice|cookie-banner|newsletter|comments-area)\b",
        re.I,
    )
    for elem in list(container.find_all(attrs={"class": noise_re})):
        if len(elem.get_text(" ", strip=True)) < 280 and not elem.find(["h1", "h2", "article"]):
            elem.decompose()

    blocks: list[str] = []
    skip_phrases = (
        "política de privacidad",
        "configuración de cookies",
        "todos los derechos reservados",
        "suscríbete a nuestro boletín",
    )
    for elem in container.find_all(["h2", "h3", "h4", "p", "li", "blockquote"]):
        txt = elem.get_text(" ", strip=True)
        if len(txt) < 18:
            continue
        if any(phrase in txt.lower() for phrase in skip_phrases):
            continue
        if elem.name in ("h2", "h3", "h4"):
            prefix = "#" * int(elem.name[1])
            blocks.append(f"{prefix} {txt}")
        elif elem.name == "li":
            blocks.append(f"- {txt}")
        elif elem.name == "blockquote":
            blocks.append(f"> {txt}")
        else:
            blocks.append(txt)

    clean_text = "\n\n".join(dict.fromkeys(blocks))
    if len(clean_text) < 100:
        lines = [ln.strip() for ln in container.get_text("\n").splitlines() if len(ln.strip()) > 25]
        clean_text = "\n\n".join(lines[:80])

    return {
        "url": url,
        "title": title,
        "meta_description": meta_desc,
        "source_author": source_author,
        "source_lang": source_lang,
        "text": clean_text,
        "word_count": len(clean_text.split()),
        "status": "success",
    }


async def extract_article_from_url(url: str) -> dict[str, Any]:
    """Descarga una URL pública verificando TLS y SSRF en cada salto de redirección."""
    if _is_air_gapped():
        raise ValueError("Modo air-gapped activo (JULLEDITOR_AIR_GAPPED=1): la descarga desde URLs externas está deshabilitada.")

    current = url.strip()
    if not current.startswith(("http://", "https://")):
        current = "https://" + current

    headers = {
        "User-Agent": USER_AGENT,
        "Accept": "text/html,application/xhtml+xml",
        "Accept-Language": "es-VE,es;q=0.9,en;q=0.7",
    }
    timeout = httpx.Timeout(connect=8.0, read=20.0, write=5.0, pool=10.0)

    async with httpx.AsyncClient(timeout=timeout, follow_redirects=False, verify=True) as client:
        for _ in range(MAX_REDIRECTS + 1):
            if not await asyncio.to_thread(is_safe_url, current):
                raise ValueError("URL rechazada por seguridad SSRF: apunta a una dirección interna, privada o no permitida.")
            async with client.stream("GET", current, headers=headers) as resp:
                if resp.is_redirect:
                    location = resp.headers.get("location", "")
                    if not location:
                        raise ValueError("Redirección HTTP sin encabezado Location.")
                    current = urljoin(current, location)
                    continue
                resp.raise_for_status()
                ctype = resp.headers.get("content-type", "").lower()
                if ctype and "html" not in ctype and "xhtml" not in ctype:
                    raise ValueError(f"La URL no devuelve contenido HTML ({ctype}).")
                body = bytearray()
                async for chunk in resp.aiter_bytes():
                    body.extend(chunk)
                    if len(body) > MAX_BYTES:
                        raise ValueError("La página supera el tamaño máximo permitido (3 MB).")
                html = body.decode(resp.encoding or "utf-8", errors="ignore")
                return parse_html_to_clean_article(html, current)

    raise ValueError("Demasiadas redirecciones al descargar la fuente.")
