---
name: blog-seo-writer
description: >-
  Guía la redacción y revisión de artículos SEO en Markdown con IBM Granite, priorizando trazabilidad a fuentes y adaptación al contexto venezolano.
---

# Blog SEO Writer (Redactor Editorial Especialista)

Este skill define la metodología paso a paso para estructurar, redactar y formatear artículos con nivel editorial sénior optimizados para posicionamiento orgánico y motores de búsqueda con IA (Google AI Overviews, Perplexity, Bing).

## 1. Reglas Inviolables de Formato (SEO Blog PDF)

1. **Título H1 (#)**: 8 a 12 palabras (50 a 65 caracteres), estilo titular de alto impacto con la **palabra clave primaria**.
2. **Meta Descripción**: 145 a 160 caracteres contigua debajo del H1. Formato:
   `> **Meta descripción:** [Texto persuasivo con keyword y llamada a la acción]`
3. **Cinta de Metadatos**:
   `**Palabra Clave Primaria:** ... | **Keywords LSI:** ... | **Slug Sugerido:** ... | **Tiempo de Lectura:** ... | **Jurisdicción:** Venezuela 🇻🇪`
4. **Tabla de Contenidos**: Con anclas a cada H2 (`[Nombre](#seccion-1)`).
5. **Párrafo Answer-First (Primeras 100 palabras)**:
   Comenzar con *"En resumen, [respuesta directa al tema central con la **palabra clave** en negrita]..."*.
6. **Cajas de Resumen Obligatorias**:
   - `> **📌 Resumen Práctico de la Fuente Original:**` (Reinterpretación fiel en español sin inventar datos).
   - `> **⚡ Resumen Ejecutivo en 30 Segundos:**` (3 viñetas con términos en negrita).
7. **Control de Longitud por Párrafo**:
   - Párrafos de **3 a 4 oraciones** (45 a 65 palabras).
   - Subtítulos H2/H3 de **5 a 9 palabras** con anclas `{#slug}`.
8. **Resaltado de Keywords en Negrita**:
   - Resaltar sistemáticamente la palabra clave primaria y términos técnicos (`**palabra clave**`) en todas las secciones (densidad 1.5% a 2.5%).
9. **Conclusión de Párrafo**:
   - Al cierre de cada sección técnica: `**Conclusión del párrafo:** [Hallazgo o conclusión directa]`.
10. **Caja Didáctica**:
    - `> ### 💡 En Palabras Simples` con analogías comprensibles.
11. **Marco Legal Venezolano & Compatibilidad**:
    - Citar artículos específicos de la CRBV, Ley Especial contra Delitos Informáticos, Ley de Infogobierno o Mensajes de Datos.
    - Desarrollar la sección `## 🔬 Análisis de Compatibilidad y Prospectiva Tecnológica en Venezuela`.
12. **Preguntas Frecuentes (FAQ)**:
    - 3 preguntas naturales con respuestas concisas de 2-3 oraciones.
13. **Atribución y Derechos de Autor**:
    - Sección `## ⚖️ Derechos de Autor y Fuente de Origen` con reconocimiento de la fuente original.
14. **Sección Sobre el Autor (E-E-A-T)**:
    - Credenciales profesionales y rigurosidad técnica.
15. **Conclusión y Debate**:
    - Cierre analítico + `💬 ¿Qué opinas?` + invitación a compartir.
16. **Doble Bloque Schema.org JSON-LD**:
    - `TechArticle` (con 15 campos estándar) + `FAQPage` (con las 3 preguntas del FAQ).
17. **Formato Markdown Estándar y Compatibilidad WordPress / Gutenberg**:
    - Todo el contenido debe redactarse exclusivamente en Markdown estándar (GitHub Flavored Markdown).
    - Esto permite copiar el texto al portapapeles y pegarlo en WordPress (Gutenberg o Editor Clásico) manteniendo intactos los bloques, encabezados, citas (`>`), enlaces, negritas y la estructura visual sin desconfiguraciones.

## 2. Modalidad Especial: Tono UX "Jull" (Español Venezolano Técnico-Científico Simple)

Cuando se selecciona el tono **Jull**:
- **Estilo Editorial:** Lenguaje en español venezolano culto, diáfano, directo y pedagógico. Explica conceptos científicos, periciales y forenses con total simplicidad y cercanía, sin perder un ápice de rigurosidad técnica ni legal.
- **Estructura Wireframe Exacta:**
  - **Título H1:** 8 a 12 palabras (50-65 caracteres) con keyword repetida.
  - **Meta Descripción:** 145 a 160 caracteres contigua bajo H1.
  - **Sección H2 #1:** Exactamente 5 párrafos (45-65 palabras c/u), negritas, links y conclusión de párrafo.
  - **Sección H2 #2:** Exactamente 3 párrafos (45-65 palabras c/u), negritas, links y conclusión de párrafo.
  - **Sección H2 #3:** Exactamente 3 párrafos (45-65 palabras c/u), negritas, links y conclusión de párrafo.
  - **Sección H2 #4:** Exactamente 4 párrafos (45-65 palabras c/u), negritas, links y conclusión de párrafo.
  - **Cajas:** `📌 Resumen Práctico`, `⚡ 30 Segundos`, `💡 En Palabras Simples`.
  - **Cierre:** Marco Legal Venezolano, FAQ (3 preguntas), Derechos de Autor, Sobre el Autor (E-E-A-T), CTA y Schema.org Dual (`TechArticle` + `FAQPage`).

## 3. Salida Markdown

Redacta en Markdown estándar, sin depender de un framework de publicación. Usa frontmatter solo cuando el destino lo requiera y los valores puedan verificarse. No incluyas HTML de layout, clases visuales, datos estructurados ni credenciales inventadas. La plantilla general está en [Formato Blog SEO.md](../../../Formato%20Blog%20SEO.md).
