"""Extracción determinista de hechos técnicos de audio e imágenes.

Cada hecho lleva la herramienta que lo produjo. El LLM NO mide nada: sólo redacta sobre esta ficha.
No se hacen afirmaciones de autenticidad: sólo se reportan propiedades observadas y señales
compatibles/incompatibles con un origen, siempre como indicios y con sus límites.
"""

from __future__ import annotations

import json
import re
import shutil
import subprocess
from datetime import datetime, timezone
from pathlib import Path

from backend.jull_agent.forensics.hashing import hash_file
from backend.jull_agent.forensics.whatsapp import parse_filename

AUDIO_EXT = {".opus", ".ogg", ".oga", ".m4a", ".mp3", ".wav", ".aac", ".amr", ".flac", ".3gp"}
IMAGE_EXT = {".jpg", ".jpeg", ".png", ".webp", ".heic", ".heif", ".gif", ".bmp", ".tif", ".tiff"}

# Firmas de archivo (magic bytes) -> familia. Sirven para detectar extensión que no corresponde al contenido.
_MAGIC = [
    (b"\xff\xd8\xff", "jpeg"),
    (b"\x89PNG\r\n\x1a\n", "png"),
    (b"GIF8", "gif"),
    (b"OggS", "ogg"),
    (b"ID3", "mp3"),
    (b"fLaC", "flac"),
    (b"#!AMR", "amr"),
]
_EXT_FAMILY = {
    ".jpg": "jpeg", ".jpeg": "jpeg", ".png": "png", ".gif": "gif", ".opus": "ogg", ".ogg": "ogg",
    ".oga": "ogg", ".mp3": "mp3", ".flac": "flac", ".amr": "amr", ".webp": "webp", ".wav": "wav",
    ".m4a": "mp4", ".mp4": "mp4", ".3gp": "mp4", ".heic": "mp4", ".heif": "mp4",
}

# Resoluciones frecuentes de pantallas de teléfono (ancho x alto, ambas orientaciones). Lista orientativa.
_PHONE_SCREENS = {
    (750, 1334), (828, 1792), (1080, 1920), (1080, 2160), (1080, 2220), (1080, 2340), (1080, 2400),
    (1170, 2532), (1179, 2556), (1242, 2688), (1284, 2778), (1290, 2796), (1440, 2960), (1440, 3040),
    (1440, 3120), (1440, 3200), (720, 1280), (720, 1520), (720, 1600),
}
_SCREENSHOT_NAMES = re.compile(
    r"(^screenshot[_\- ]|captura de pantalla|^pantallazo|screen ?shot|^scr?_?\d{8})", re.I
)

_EXIF_KEYS = {
    "Make": "fabricante", "Model": "modelo", "Software": "software", "DateTime": "fecha_modificacion_exif",
    "DateTimeOriginal": "fecha_captura_exif", "DateTimeDigitized": "fecha_digitalizacion_exif",
    "Orientation": "orientacion", "LensModel": "objetivo", "ExposureTime": "exposicion", "FNumber": "apertura",
    "ISOSpeedRatings": "iso", "PhotographicSensitivity": "iso",
}


def _signature_family(path: Path) -> str | None:
    with path.open("rb") as handle:
        head = handle.read(16)
    for magic, family in _MAGIC:
        if head.startswith(magic):
            return family
    if head[:4] == b"RIFF" and head[8:12] == b"WEBP":
        return "webp"
    if head[:4] == b"RIFF" and head[8:12] == b"WAVE":
        return "wav"
    if head[4:8] == b"ftyp":
        return "mp4"
    return None


def classify(path: Path) -> str:
    ext = path.suffix.lower()
    if ext in AUDIO_EXT:
        return "audio"
    if ext in IMAGE_EXT:
        return "imagen"
    family = _signature_family(path)
    if family in {"jpeg", "png", "gif", "webp"}:
        return "imagen"
    if family in {"ogg", "mp3", "flac", "amr", "wav"}:
        return "audio"
    return "desconocido"


def _iso(ts: float) -> str:
    return datetime.fromtimestamp(ts, tz=timezone.utc).isoformat(timespec="seconds")


def basic_facts(path: Path) -> dict:
    stat = path.stat()
    ext_family = _EXT_FAMILY.get(path.suffix.lower())
    sig_family = _signature_family(path)
    mismatch = bool(ext_family and sig_family and ext_family != sig_family)
    return {
        "nombre": path.name,
        "extension": path.suffix.lower(),
        "tamano_bytes": stat.st_size,
        "hash": hash_file(path),
        "sistema_de_archivos": {
            "modificado_utc": _iso(stat.st_mtime),
            "nota": "Marcas de tiempo del sistema de archivos de la copia analizada; no son fecha de creación del contenido.",
        },
        "firma_de_archivo": sig_family or "no reconocida",
        "extension_coincide_con_firma": (not mismatch) if (ext_family and sig_family) else None,
        "whatsapp_nombre": parse_filename(path),
    }


def ffprobe_facts(path: Path) -> dict:
    exe = shutil.which("ffprobe")
    if not exe:
        return {"disponible": False, "motivo": "ffprobe no está instalado (instala FFmpeg)."}
    try:
        out = subprocess.run(
            [exe, "-v", "error", "-print_format", "json", "-show_format", "-show_streams", str(path)],
            capture_output=True, text=True, timeout=60, check=False,
        )
        data = json.loads(out.stdout or "{}")
    except (OSError, subprocess.SubprocessError, ValueError) as exc:
        return {"disponible": True, "error": type(exc).__name__}
    fmt = data.get("format", {})
    streams = data.get("streams", [])
    audio = next((s for s in streams if s.get("codec_type") == "audio"), {})
    return {
        "disponible": True,
        "herramienta": "ffprobe",
        "contenedor": fmt.get("format_name"),
        "duracion_s": float(fmt["duration"]) if fmt.get("duration") else None,
        "bitrate_bps": int(fmt["bit_rate"]) if fmt.get("bit_rate") else None,
        "codec": audio.get("codec_name"),
        "frecuencia_muestreo_hz": int(audio["sample_rate"]) if audio.get("sample_rate") else None,
        "canales": audio.get("channels"),
        "etiquetas_contenedor": fmt.get("tags", {}),
        "etiquetas_flujo": audio.get("tags", {}),
        "n_flujos": len(streams),
    }


def exiftool_facts(path: Path) -> dict | None:
    exe = shutil.which("exiftool")
    if not exe:
        return None
    try:
        out = subprocess.run([exe, "-j", "-G1", "-n", str(path)], capture_output=True, text=True, timeout=60, check=False)
        data = json.loads(out.stdout or "[]")
        return data[0] if data else None
    except (OSError, subprocess.SubprocessError, ValueError):
        return None


def image_facts(path: Path) -> dict:
    try:
        from PIL import Image
        from PIL.ExifTags import TAGS
    except ImportError:
        return {"disponible": False, "motivo": "Falta Pillow (`pip install pillow`)."}
    try:
        with Image.open(path) as img:
            exif_raw = img.getexif()
            exif = {}
            for tag_id, value in exif_raw.items():
                key = TAGS.get(tag_id, str(tag_id))
                if key in _EXIF_KEYS:
                    exif[_EXIF_KEYS[key]] = str(value)
            try:  # IFD Exif (fecha de captura, etc.) vive en un sub-directorio
                for tag_id, value in exif_raw.get_ifd(0x8769).items():
                    key = TAGS.get(tag_id, str(tag_id))
                    if key in _EXIF_KEYS:
                        exif[_EXIF_KEYS[key]] = str(value)
            except Exception:
                pass
            gps_present = bool(exif_raw.get_ifd(0x8825)) if hasattr(exif_raw, "get_ifd") else False
            facts = {
                "disponible": True,
                "herramienta": f"Pillow {getattr(Image, '__version__', '')}".strip(),
                "formato": img.format,
                "modo_color": img.mode,
                "ancho_px": img.width,
                "alto_px": img.height,
                "tiene_exif": bool(exif_raw),
                "exif_seleccionado": exif,
                "gps_presente": gps_present,
                "perfil_icc": "icc_profile" in img.info,
                "dpi": [float(x) for x in img.info["dpi"]] if "dpi" in img.info else None,
                "n_cuadros": getattr(img, "n_frames", 1),
            }
        return facts
    except Exception as exc:
        return {"disponible": True, "error": f"No se pudo abrir como imagen ({type(exc).__name__})."}


def screenshot_indicators(path: Path, img_facts: dict) -> dict:
    """Indicios (no prueba) de que una imagen es captura de pantalla. Cada indicio lleva su motivo."""
    indicators: list[str] = []
    against: list[str] = []
    if _SCREENSHOT_NAMES.search(path.name):
        indicators.append("El nombre del archivo sigue un patrón habitual de capturas de pantalla.")
    if img_facts.get("disponible") and not img_facts.get("error"):
        size = (img_facts.get("ancho_px"), img_facts.get("alto_px"))
        if size in _PHONE_SCREENS or size[::-1] in _PHONE_SCREENS:
            indicators.append(f"Dimensiones {size[0]}×{size[1]} px coinciden con una resolución de pantalla de teléfono frecuente.")
        if img_facts.get("formato") == "PNG":
            indicators.append("Formato PNG sin pérdida, habitual en capturas del sistema.")
        exif = img_facts.get("exif_seleccionado", {})
        if exif.get("fabricante") or exif.get("modelo"):
            against.append("Contiene fabricante/modelo de cámara en EXIF, propio de una fotografía.")
        if img_facts.get("gps_presente"):
            against.append("Contiene coordenadas GPS en EXIF, propio de una fotografía.")
        if not exif:
            indicators.append("No contiene datos de cámara en EXIF.")
    verdict = (
        "compatible con captura de pantalla" if len(indicators) >= 2 and not against
        else "compatible con fotografía de cámara" if against
        else "indeterminado"
    )
    return {"indicios_a_favor": indicators, "indicios_en_contra": against, "valoracion": verdict,
            "nota": "Valoración orientativa por reglas fijas; no sustituye el examen del perito."}


def analyze(path: Path, kind: str = "auto") -> dict:
    """Ficha técnica completa de un archivo de evidencia."""
    path = Path(path)
    if not path.is_file():
        raise FileNotFoundError(f"No existe el archivo: {path}")
    detected = classify(path)
    facts = basic_facts(path)
    facts["tipo_detectado"] = detected
    if detected == "audio":
        facts["audio"] = ffprobe_facts(path)
    elif detected == "imagen":
        facts["imagen"] = image_facts(path)
        extra = exiftool_facts(path)
        if extra:
            facts["exiftool"] = {"herramienta": "exiftool", "datos": {k: str(v)[:200] for k, v in list(extra.items())[:80]}}
        facts["captura_de_pantalla"] = screenshot_indicators(path, facts["imagen"])
    wa = facts["whatsapp_nombre"]
    if kind == "auto":
        if wa.get("coincide"):
            kind = "whatsapp_" + ("audio" if detected == "audio" else "imagen" if detected == "imagen" else "archivo")
        elif detected == "imagen" and facts["captura_de_pantalla"]["valoracion"].startswith("compatible con captura"):
            kind = "captura"
        elif detected == "imagen":
            kind = "imagen_camara"
        else:
            kind = detected
    facts["modalidad"] = kind
    return facts
