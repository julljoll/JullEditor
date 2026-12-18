---
name: forensic-evidence-report
description: Informe técnico forense (borrador) de audios/notas de voz, fotos de celular, capturas de pantalla e imágenes de WhatsApp. Úsala para el modo `forense` y para ampliar analizadores.
---

# Modo forense

## Uso
`python -m backend.jull_agent forense archivo1.opus foto.jpg --expediente X --solicitante Y --objeto "…" --perito "…"`

## División de trabajo (no cambiar sin revisión)
| Sección | Quién |
|---|---|
| 1 Identificación, 3 Material (hashes), 5 Hechos, 7 Limitaciones, 9 Cadena de custodia | **Python**, determinista |
| 4 Metodología/normas, 6 Consideraciones, 8 Conclusiones | LLM, sólo sobre la ficha y pasajes `[S#]` |

## Qué mide
SHA-256/512/MD5 · firma de archivo vs extensión · marcas del sistema de archivos · patrón de nombre WhatsApp (siempre «declarado, no verificado») · ffprobe (audio) · Pillow/exiftool (imagen) · indicios de captura de pantalla.

## Lo que NUNCA hace
Afirmar autenticidad, autoría o manipulación; análisis espectral/ediciones/voz clonada; sustituir adquisición forense del dispositivo. El verificador bloquea «es auténtic…», hashes y fechas ajenos a la ficha.

## Normas del corpus
ISO/IEC 27037, NIST SP 800-101 r1 y 800-86, RFC 3227, ACPO, Manual Único de Cadena de Custodia, Ley sobre Mensajes de Datos y Firmas Electrónicas. **Faltan** las normas ISO/IEC 27041, 27042 y 27043 (el archivo «27042» del corpus es un artículo académico).

## Para añadir un analizador
Función en `forensics/media.py` que devuelva dict con la herramienta que midió; renderizarla en `report.render_hechos`; test en `tests/test_jull_agent_forensics.py`.
