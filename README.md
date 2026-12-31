# JullEditor

**Editor Nativo 100% Rust para Windows · IA Exclusiva IBM Granite · RAG Local Anti-Alucinación**

![Version](https://img.shields.io/badge/Version-6.0.0-161616?style=flat-square&labelColor=262626)
![Rust](https://img.shields.io/badge/100%25_Rust-Native_Windows-161616?style=flat-square&labelColor=262626&logo=rust&logoColor=f4f4f4)
![IBM Granite](https://img.shields.io/badge/IA_Exclusiva-IBM_Granite_4.2-0f62fe?style=flat-square&labelColor=161616)
![RAG Local](https://img.shields.io/badge/RAG_Local-IBM_Docling-24a148?style=flat-square&labelColor=161616)

> [!IMPORTANT]
> **Propósito central:** JullEditor resuelve el riesgo de alucinaciones, citas legales inventadas, plagio involuntario y exposición de información sensible en la nube al redactar contenido técnico-jurídico y pericial con inteligencia artificial.

---

## Qué problema resuelve

Los asistentes de IA convencionales suelen inventar artículos de ley, alterar hashes o fechas de evidencia digital, emitir conclusiones periciales indebidas y copiar literalmente textos de origen, además de depender de servicios externos en la nube.

JullEditor elimina esos riesgos mediante un **marco determinista anti-alucinación** que se ejecuta completamente en local en Windows:

- **Separación estricta entre hechos y redacción:** Los datos medibles y las estructuras formales los genera Rust sin intervención del modelo de lenguaje; la IA sólo redacta prosa anclada a los hechos suministrados y a los pasajes recuperados del corpus interno.
- **Trazabilidad verificable:** Cada norma citada se contrasta de forma automática contra el corpus normativo local (**IBM Docling**) antes de entregar el borrador, bloqueando citas inexistentes, artículos sin respaldo, hashes o fechas alteradas y afirmaciones prohibidas.
- **Privacidad y control total:** Opera localmente con modelos exclusivos de la familia **IBM Granite** (`granite4.2:8b`, `granite4.2:3b` y `granite-embedding:278m`), sin enviar expedientes ni borradores a terceros.

---

## Cuál es su función

JullEditor es una **estación de redacción asistida de escritorio** enfocada en dos funciones especializadas:

| Función | Qué hace |
| :--- | :--- |
| **1. Redactor de artículos SEO para blogs en Astro Framework** | Elabora artículos originales o reescritos de temática jurídica e informática forense listos para **Astro** (con frontmatter estructurado, auditoría SEO 0–100 en vivo, control de similitud literal frente a la fuente y citas normativas reales). |
| **2. Redactor de dictámenes periciales de informática forense y jurídica** | Combina mediciones técnicas deterministas sobre la evidencia digital (hashes `SHA-256` / `SHA-512` / `MD5`, firmas de archivo y metadatos) con los hallazgos del perito y la normativa técnica y legal aplicable del RAG local, generando borradores estructurados listos para revisión y firma en Markdown y `.docx`. |

---

> [!NOTE]
> Para consultar la arquitectura interna, las capas del marco anti-alucinación y la estructura del código fuente, revisa [ARQUITECTURA_AGENTE.md](ARQUITECTURA_AGENTE.md).
