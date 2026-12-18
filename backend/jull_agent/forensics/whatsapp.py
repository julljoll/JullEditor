"""Reconocimiento de nombres de archivo de WhatsApp y consideraciones técnicas asociadas.

Lo que se obtiene del NOMBRE es una declaración del sistema de archivos, no una prueba de origen:
cualquiera puede renombrar un archivo. Por eso se reporta como `declarado`, nunca como `verificado`.
"""

from __future__ import annotations

import re
from datetime import datetime
from pathlib import Path

_PATTERNS = [
    # Android: IMG-20240105-WA0012.jpg, PTT-20240105-WA0003.opus, AUD-…-WA….m4a, VID-…, STK-…, DOC-…
    (re.compile(r"^(IMG|VID|PTT|AUD|STK|DOC)-(\d{8})-WA(\d{4})\.\w+$", re.I), "android"),
    # WhatsApp Web/Desktop/iOS exportado: "WhatsApp Image 2024-01-05 at 10.22.33.jpeg"
    (re.compile(r"^WhatsApp (Image|Video|Audio|Ptt|Voice Message|Document)\s+(\d{4}-\d{2}-\d{2}) at ([\d\.\: ]+\s*(?:AM|PM)?)", re.I), "web_desktop"),
]
_KIND = {
    "IMG": "imagen",
    "VID": "video",
    "PTT": "nota_de_voz",
    "AUD": "audio",
    "STK": "sticker",
    "DOC": "documento",
    "IMAGE": "imagen",
    "VIDEO": "video",
    "AUDIO": "audio",
    "PTT_": "nota_de_voz",
    "VOICE MESSAGE": "nota_de_voz",
    "DOCUMENT": "documento",
}

CONSIDERACIONES = [
    "WhatsApp recomprime las imágenes al enviarlas y suele eliminar o reescribir sus metadatos EXIF; "
    "la ausencia de datos de cámara en una imagen recibida por WhatsApp es esperable y, por sí sola, "
    "no indica manipulación.",
    "La fecha contenida en el nombre del archivo corresponde, en general, al momento de recepción o descarga "
    "en el dispositivo, no necesariamente al de captura o grabación.",
    "Las notas de voz de WhatsApp se almacenan habitualmente en Opus dentro de un contenedor Ogg (.opus); "
    "un cambio de formato o de nombre posterior puede alterar los metadatos sin alterar el contenido audible.",
    "El análisis de un archivo aislado no acredita la autenticidad de la conversación ni la identidad de "
    "los interlocutores: para ello se requiere la adquisición forense del dispositivo o de la copia de "
    "seguridad (ISO/IEC 27037; NIST SP 800-101 Rev. 1).",
]


def parse_filename(path: Path) -> dict:
    name = Path(path).name
    for pattern, flavor in _PATTERNS:
        m = pattern.match(name)
        if not m:
            continue
        prefix = m.group(1).upper()
        kind = _KIND.get(prefix, "desconocido")
        declared_date = None
        raw_date = m.group(2)
        for fmt in ("%Y%m%d", "%Y-%m-%d"):
            try:
                declared_date = datetime.strptime(raw_date, fmt).date().isoformat()
                break
            except ValueError:
                continue
        return {
            "coincide": True,
            "variante": flavor,
            "tipo_declarado": kind,
            "fecha_en_nombre": declared_date,
            "secuencia": m.group(3) if flavor == "android" else None,
            "estatus": "declarado (derivado del nombre de archivo; no verificado)",
        }
    return {"coincide": False}
