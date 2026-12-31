---
name: forensic-evidence-report
description: Redactar dictámenes periciales de informática forense y jurídica en Rust combinando análisis determinista y RAG local.
---

# Modo Dictamen Forense Informático-Jurídico (`src/modes/forensic.rs`)

## Materias soportadas
`whatsapp`, `audio`, `imagen`, `captura`, `documento`, `correo_red`, `sistema_logs`.

## División de trabajo
- **Rust (`src/forensics/`):** hashes `SHA-256`/`SHA-512`/`MD5`, magic bytes vs. extensión, EXIF nativo, `ffprobe` opcional, patrones WhatsApp, identificación, alcance, tabla de material, hechos constatados, limitaciones, planilla PRCC y firma.
- **IBM Granite 4.2:** únicamente secciones 4 (metodología/normas `[S#]`), 6 (consideraciones técnicas) y 8 (conclusiones de compatibilidad remitidas a `(ver 5.n)`).
- **`src/verify.rs` + `check_consistency`:** bloquean `[S#]` inexistentes, artículos sin respaldo, hashes/fechas inventadas y afirmaciones concluyentes de autenticidad o manipulación.
