"""Huellas criptográficas del archivo tal como se recibió (ISO/IEC 27037: integridad de la evidencia)."""

from __future__ import annotations

import hashlib
from pathlib import Path

CHUNK = 1024 * 1024


def hash_file(path: Path, algorithms: tuple[str, ...] = ("sha256", "sha512", "md5")) -> dict[str, str]:
    """Calcula varios resúmenes en una sola lectura. MD5 se incluye sólo por compatibilidad histórica
    con informes y herramientas previas; no debe ser el único respaldo de integridad."""
    digests = {name: hashlib.new(name) for name in algorithms}
    with Path(path).open("rb") as handle:
        for block in iter(lambda: handle.read(CHUNK), b""):
            for digest in digests.values():
                digest.update(block)
    return {name: digest.hexdigest() for name, digest in digests.items()}
