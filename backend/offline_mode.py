"""Shared configuration for strict air-gapped operation."""

import os


def is_air_gapped() -> bool:
    return os.getenv("JULLEDITOR_AIR_GAPPED", "").strip().lower() in {
        "1",
        "true",
        "yes",
        "on",
    }
