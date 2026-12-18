"""Informe técnico forense (borrador asistido).

División de trabajo, deliberada:
  * Secciones 1, 3, 5, 7 y 9 las renderiza PYTHON a partir de los hechos medidos (no hay LLM de por medio).
  * Secciones 4, 6 y 8 las redacta el LLM, sólo sobre la ficha técnica y los pasajes normativos recuperados.
  * Un verificador revisa citas y que ningún hash/fecha de esas secciones sea ajeno a la ficha.
"""

from __future__ import annotations

import json
import re
from datetime import date

from backend.jull_agent.forensics.whatsapp import CONSIDERACIONES

AVISO = (
    "> **Borrador asistido por IA.** Este documento reúne mediciones automatizadas y redacción asistida. "
    "No constituye dictamen pericial hasta que un perito competente lo revise, lo reproduzca con sus propias "
    "herramientas, lo adopte y lo firme. Ninguna conclusión de este borrador debe presentarse como cierta sin esa revisión."
)

LIMITACIONES_BASE = [
    "El examen se limitó a los archivos entregados; no se adquirió el dispositivo de origen ni su copia de seguridad.",
    "Las propiedades técnicas observadas son compatibles o incompatibles con un origen; no prueban por sí solas autenticidad, autoría ni identidad de los interlocutores.",
    "Los indicios por reglas fijas (nombre de archivo, dimensiones, metadatos) son orientativos y pueden ser alterados por terceros.",
    "No se realizó análisis espectral, de ediciones ni de clonación de voz (audio), ni análisis de manipulación a nivel de píxel (imagen).",
]
LIMITACIONES_AUDIO = ["Un audio puede haber sido transcodificado antes de su entrega; el análisis describe el archivo recibido, no la grabación original."]
LIMITACIONES_IMAGEN = ["Las recompresiones sucesivas (mensajería, redes) degradan o eliminan metadatos y pueden enmascarar rastros de edición."]

MODALIDAD_TITULO = {
    "whatsapp_audio": "Nota de voz o audio recibido por WhatsApp",
    "whatsapp_imagen": "Imagen recibida por WhatsApp",
    "audio": "Archivo de audio",
    "imagen_camara": "Fotografía tomada con cámara de teléfono",
    "captura": "Captura de pantalla",
}


def _fmt(value) -> str:
    return "—" if value in (None, "", [], {}) else str(value)


def render_identificacion(intake: dict) -> str:
    rows = [
        ("Expediente / referencia", intake.get("expediente")),
        ("Autoridad o parte solicitante", intake.get("solicitante")),
        ("Fecha de elaboración del borrador", date.today().isoformat()),
        ("Perito responsable", intake.get("perito") or "[POR COMPLETAR: nombre, credenciales y registro]"),
    ]
    body = "\n".join(f"| {k} | {_fmt(v)} |" for k, v in rows)
    objeto = intake.get("objeto") or "[POR COMPLETAR: puntos periciales solicitados]"
    return f"## 1. Identificación del asunto\n\n| Campo | Dato |\n|---|---|\n{body}\n\n**Objeto de la pericia:** {objeto}\n"


def render_material(facts_list: list[dict]) -> str:
    out = ["## 3. Material examinado", "", "| # | Archivo | Tamaño (bytes) | SHA-256 | SHA-512 | MD5 |", "|---|---|---|---|---|---|"]
    for i, f in enumerate(facts_list, 1):
        h = f["hash"]
        out.append(f"| {i} | `{f['nombre']}` | {f['tamano_bytes']} | `{h.get('sha256','')}` | `{h.get('sha512','')}` | `{h.get('md5','')}` |")
    out.append("")
    out.append(
        "Las huellas se calcularon sobre la copia recibida, antes de cualquier otro procesamiento. "
        "Cualquier modificación posterior del archivo cambiará estos valores."
    )
    return "\n".join(out) + "\n"


def render_hechos(facts_list: list[dict]) -> str:
    out = ["## 5. Hechos constatados", "", "_Valores medidos por herramientas automatizadas; cada bloque indica su procedencia._", ""]
    for i, f in enumerate(facts_list, 1):
        mod = MODALIDAD_TITULO.get(f["modalidad"], f["modalidad"])
        out += [f"### 5.{i} `{f['nombre']}` — {mod}", ""]
        out.append(f"- **Firma de archivo (magic bytes):** {f['firma_de_archivo']}; la extensión {'coincide' if f['extension_coincide_con_firma'] else 'NO coincide' if f['extension_coincide_con_firma'] is False else 'no pudo contrastarse'} con la firma.")
        out.append(f"- **Marca de tiempo del sistema de archivos (UTC):** {f['sistema_de_archivos']['modificado_utc']}. {f['sistema_de_archivos']['nota']}")
        wa = f["whatsapp_nombre"]
        if wa.get("coincide"):
            out.append(f"- **Nombre con patrón de WhatsApp ({wa['variante']}):** tipo {wa['tipo_declarado']}, fecha en el nombre {_fmt(wa['fecha_en_nombre'])}. Estatus: {wa['estatus']}.")
        else:
            out.append("- **Nombre con patrón de WhatsApp:** no coincide.")
        a = f.get("audio")
        if a:
            if not a.get("disponible", True) or a.get("error"):
                out.append(f"- **Audio (ffprobe):** no disponible — {a.get('motivo') or a.get('error')}.")
            else:
                out.append(f"- **Audio (ffprobe):** contenedor {_fmt(a['contenedor'])}; códec {_fmt(a['codec'])}; {_fmt(a['frecuencia_muestreo_hz'])} Hz; {_fmt(a['canales'])} canal(es); duración {_fmt(a['duracion_s'])} s; tasa {_fmt(a['bitrate_bps'])} bps.")
                tags = {**(a.get("etiquetas_contenedor") or {}), **(a.get("etiquetas_flujo") or {})}
                out.append(f"- **Etiquetas de metadatos del audio:** {json.dumps(tags, ensure_ascii=False) if tags else 'ninguna'}.")
        im = f.get("imagen")
        if im:
            if not im.get("disponible", True) or im.get("error"):
                out.append(f"- **Imagen:** no analizable — {im.get('motivo') or im.get('error')}.")
            else:
                out.append(f"- **Imagen ({im['herramienta']}):** formato {im['formato']}; {im['ancho_px']}×{im['alto_px']} px; modo {im['modo_color']}.")
                out.append(f"- **EXIF:** {'presente' if im['tiene_exif'] else 'ausente'}; campos: {json.dumps(im['exif_seleccionado'], ensure_ascii=False) if im['exif_seleccionado'] else 'ninguno de interés'}; GPS {'presente' if im['gps_presente'] else 'ausente'}.")
            cap = f.get("captura_de_pantalla")
            if cap:
                a_favor = "; ".join(cap["indicios_a_favor"]) or "ninguno"
                en_contra = "; ".join(cap["indicios_en_contra"]) or "ninguno"
                out.append(f"- **Indicios de captura de pantalla:** a favor: {a_favor}. En contra: {en_contra}. Valoración orientativa: **{cap['valoracion']}**.")
        out.append("")
    return "\n".join(out)


def render_limitaciones(facts_list: list[dict]) -> str:
    items = list(LIMITACIONES_BASE)
    mods = {f["modalidad"] for f in facts_list}
    if any(m.endswith("audio") or m == "audio" for m in mods):
        items += LIMITACIONES_AUDIO
    if any("imagen" in m or m in {"captura", "imagen_camara"} for m in mods):
        items += LIMITACIONES_IMAGEN
    if any(m.startswith("whatsapp") for m in mods):
        items += [f"Consideración técnica general (no proviene del corpus normativo; a confirmar por el perito): {c}" for c in CONSIDERACIONES]
    return "## 7. Limitaciones\n\n" + "\n".join(f"{i}. {t}" for i, t in enumerate(items, 1)) + "\n"


def render_cadena_custodia(facts_list: list[dict], intake: dict) -> str:
    rows = ["| Fecha y hora | Entregado por | Recibido por | Motivo | Estado del embalaje/soporte | Firma |", "|---|---|---|---|---|---|"]
    rows.append(f"| [POR COMPLETAR] | {_fmt(intake.get('entrega'))} | [POR COMPLETAR] | Recepción para pericia | [POR COMPLETAR] | |")
    return (
        "## 9. Cadena de custodia\n\n"
        "_Formato de apoyo; debe ajustarse al Manual Único de Cadena de Custodia de Evidencias aplicable y completarse por quien custodia la evidencia._\n\n"
        + "\n".join(rows) + "\n"
    )


def render_firma(intake: dict) -> str:
    return (
        "\n---\n\n**Perito responsable:** [POR COMPLETAR]  \n**Credenciales / registro:** [POR COMPLETAR]  \n"
        "**Firma:** ______________________  \n**Lugar y fecha:** [POR COMPLETAR]\n"
    )


SYSTEM_PROMPT = """Eres un asistente de redacción de informes técnicos forenses en español de Venezuela.
REGLAS INVIOLABLES:
1. Sólo puedes afirmar lo que conste en la FICHA TÉCNICA o en los PASAJES NORMATIVOS entregados.
2. Cita las normas únicamente con la etiqueta del pasaje, así: [S1]. No cites artículos ni normas que no estén en los pasajes.
3. No concluyas autenticidad, autoría ni manipulación. Usa lenguaje de compatibilidad: "es compatible con", "no se observan indicios de … en las propiedades examinadas".
4. No inventes valores, fechas, hashes ni nombres de herramientas. Si falta un dato, escribe [POR COMPLETAR].
5. Redacta exactamente tres secciones, con estos encabezados y en este orden:
## 4. Metodología y normas de referencia
## 6. Consideraciones técnicas
## 8. Conclusiones
En «8. Conclusiones» enumera conclusiones numeradas y remite a la sección 5 con "(ver 5.n)"."""


def build_user_prompt(facts_list: list[dict], context: str, intake: dict) -> str:
    compact = json.dumps(
        [{k: v for k, v in f.items() if k not in {"exiftool"}} for f in facts_list], ensure_ascii=False, indent=1
    )
    return (
        f"OBJETO DE LA PERICIA: {intake.get('objeto') or '[POR COMPLETAR]'}\n\n"
        f"FICHA TÉCNICA (hechos medidos, JSON):\n{compact}\n\n"
        f"PASAJES NORMATIVOS RECUPERADOS:\n{context or '(ninguno recuperado)'}\n\n"
        "Redacta las secciones 4, 6 y 8 siguiendo las reglas."
    )


_HEX = re.compile(r"\b[0-9a-f]{32,128}\b", re.I)
_DATE = re.compile(r"\b\d{4}-\d{2}-\d{2}\b")


def check_facts_consistency(llm_text: str, facts_list: list[dict]) -> list[str]:
    """Hashes y fechas escritos por el LLM deben existir en la ficha; si no, son inventados."""
    blob = json.dumps(facts_list, ensure_ascii=False).lower()
    problems = []
    for h in set(_HEX.findall(llm_text)):
        if h.lower() not in blob:
            problems.append(f"Hash inventado o alterado en la redacción: {h[:16]}…")
    for d in set(_DATE.findall(llm_text)):
        if d not in blob and d != date.today().isoformat():
            problems.append(f"Fecha {d} no consta en la ficha técnica.")
    return problems
