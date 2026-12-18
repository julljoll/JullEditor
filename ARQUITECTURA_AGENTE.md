# JullAgent v5 — arquitectura y plan

## 1. Decisión de modelo
| Opción | Veredicto |
|---|---|
| `granite4.2:3b` (~2 GB) | Respaldo para equipos con < 12 GB de RAM |
| **`granite4.2:8b` (~5 GB)** | **Por defecto**: 128K de contexto, tool calling, español, suficiente para RAG con citas |
| `granite4.2:30b` | Descartado: costo de hardware sin ganancia para redacción asistida |

## 2. Arquitectura

```mermaid
flowchart LR
  U[Usuario / CLI] --> M{Modo}
  M --> B[blog]
  M --> F[forense]
  M --> C[civil]
  F --> T[Herramientas deterministas<br/>hash · ffprobe · EXIF · WhatsApp]
  B & C & F --> A[RequirementAgent BeeAI<br/>buscar_normativa]
  A --> KB[KnowledgeBase]
  KB -->|si responde| OR[OpenRAG<br/>Langflow+OpenSearch+Docling]
  KB -->|respaldo| LC[Índice local BM25<br/>por artículo]
  OR & LC --> P[Pasajes S1..Sn]
  P & T --> LLM[Granite 4.2 · Ollama · BeeAI ChatModel]
  LLM --> V[Verificador<br/>citas · cifras · hashes · similitud]
  V --> OUT[Markdown + informe .json]
```

## 3. Por qué esta combinación
- **BeeAI `RequirementAgent`**: control del flujo con requisitos (buscar ≥1 vez) en lugar de confiar en que un 8B "decida" bien.
- **OpenRAG**: recuperación semántica y parsing con Docling a escala; reemplaza el RAG artesanal cuando esté desplegado.
- **Índice local**: mantiene el modo air-gapped y habilita verificación por artículo.
- **Docling**: ya presente en tu pipeline de ingesta del corpus.
- **Candidatos IBM no incluidos aún** (por peso/riesgo, ver backlog): Granite Guardian (detección de groundedness), Granite Vision (OCR/descripción de capturas), Granite Speech (transcripción de notas de voz).

## 4. Brechas detectadas
1. **Forense:** un LLM no puede ser perito; el sistema produce *borrador* con firma y custodia en blanco. El análisis de un archivo aislado no acredita autenticidad (ISO/IEC 27037/NIST 800-101 exigen adquisición del dispositivo). Faltan en el corpus ISO/IEC 27041/27042/27043 y 17025.
2. **Corpus:** `ISO-IEC 27042` es un artículo académico; Código Civil/Comercio tienen numeración partida (≈1.100 fragmentos reconstruidos); `nombre_oficial` poco fiable; no hay control de **vigencia** ni fecha de corte por norma.
3. **Civil:** faltan leyes especiales (arrendamientos, registros y notarías, familia/LOPNNA completa), y jurisprudencia vigente del TSJ. La competencia por cuantía no se calcula: se marca para verificación.
4. **Seguridad del scraper existente:** `verify=False` y `follow_redirects=True` tras validar sólo la URL inicial (SSRF por redirección). El modo blog usa su propia descarga segura; conviene corregir `backend/scraper.py`.
5. **Blog:** recrear un artículo ajeno es obra derivada; se mide similitud y se atribuye, pero la decisión editorial/legal es tuya. El esquema Zod de tu Astro no estaba en el repo: confirma los campos del frontmatter.
6. **No verificado en esta sesión:** inferencia real con Granite (sin Ollama/GPU en el entorno de pruebas) y OpenRAG real. Las 28 pruebas usan un LLM simulado; `doctor` valida lo demás en tu equipo.

## 5. Backlog ágil sugerido (Sprint 1–3)
**HU-1** Como operador, quiero ver el resultado de `doctor` en una pantalla, para saber si puedo trabajar. *Criterio:* muestra Ollama, modelo, corpus y OpenRAG con semáforo.
**HU-2** Como abogado, quiero un formulario guiado para la demanda, para no editar JSON. *Criterio:* valida los 9 ordinales del art. 340 antes de generar.
**HU-3** Como perito, quiero ver los hechos medidos junto al borrador, para contrastarlos. *Criterio:* panel dividido hechos/redacción, con hashes copiables.
**HU-4** Como jurado/revisor, quiero cada cita con enlace a su pasaje. *Criterio:* clic en `[S#]` muestra el texto recuperado.
**HU-5** Incorporar ISO/IEC 27041/27042/27043 y leyes especiales civiles al corpus. **HU-6** Guardian para groundedness. **HU-7** Granite Speech/Vision.

UX: lenguaje de operador jurídico, estados vacíos claros, advertencias visibles (no en pie), exportación a .docx para la firma.

## 6. Instalación
```bash
pip install -r requirements-agent.txt
ollama pull granite4.2:8b          # o granite4.2:3b
ollama pull granite-embedding:278m # sólo si usas OpenRAG
python -m backend.jull_agent doctor
python -m backend.jull_agent blog --url https://…
```
