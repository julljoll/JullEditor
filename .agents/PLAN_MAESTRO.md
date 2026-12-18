# PLAN MAESTRO UNIFICADO DE ARQUITECTURA Y EJECUCIÓN — JullEditor v4.0

> **Documento Canónico Unificado para Agentes IA y Desarrolladores**  
> **Estado:** COMPLETADO AL 100% · EN PRODUCCIÓN (v4.0.0)  
> **Ubicación Canónica:** `.agents/PLAN_MAESTRO.md` (unificación de todos los planes históricos)  
> **Repositorio:** `julljoll/JullEditor` (`main`)  
> **Lanzador Canónico en 1 Clic:** `ejecutar_local.bat` (Windows) / `ejecutar_local.sh` (Linux/macOS)
> **Interfaz predeterminada:** Python Textual + BeeAI Framework · IBM Granite 3.3 vía Ollama local. Astro Studio/Writer sigue como interfaz web opcional.

---

## 1. VISIÓN EJECUTIVA Y PRINCIPIOS RECTORES

JullEditor es una **estación editorial de redacción de artículos técnicos, jurídicos y de ciberseguridad forense**. Studio y Writer usan **BeeAI Framework** con **IBM Granite 3.3** servido por Ollama local; la generación no requiere proveedores de IA en la nube. El modo air-gapped bloquea la extracción de URLs externas.

El sistema integra:
1. **Compilación Editorial Determinista para Astro**: Transforma la salida del modelo de lenguaje en maquetación de periódico de gran tirada (3 columnas responsivas, dropcaps, pull quotes, entradillas y cajas de lección) lista para las Colecciones de Contenido de Astro (`frontend/src/content/blog/`).
2. **Auto-Arranque y Despliegue en 1 Clic (`ejecutar_local.bat`, `ejecutar_local.sh`)**: Prepara Python 3.10+, `.venv`, dependencias Python, Ollama y Granite 3.3 2B según el perfil detectado; inicia la interfaz Textual Python. Astro se mantiene opcional para el sitio/editor web y requiere Node.js.
3. **Fidelidad y revisión normativa (Venezuela exclusiva)**: El corpus jurídico nacional (`Informacion_docling_rag/`) puede aportar contexto sobre CRBV, Códigos, Leyes Especiales, Manual Único de Cadena de Custodia y jurisprudencia del TSJ. La IA puede equivocarse; las citas requieren verificación editorial.
4. **Sistema de Diseño Oficial USWDS sin Emojis**: Interfaz operativa en Modo Oscuro Estricto (WCAG 2.1 AA/AAA) con iconos SVG nativos de USWDS (`UswdsIcon.astro`), paleta Cyber-Legal de alto contraste y reglas de impresión pericial `@media print` en tamaño oficio.
5. **Extractor y Parser de Artículos Externos**: Con conectividad, permite extraer el contenido limpio de enlaces vía `/backend-api/api/scrape`. En modo air-gapped, el usuario aporta texto o un archivo local y la URL se conserva solo como metadato de atribución.
6. **Persistencia Dual Automática (`Articulos Generados/`)**: Todo artículo redactado se guarda simultáneamente en formato `.md` (con Frontmatter YAML canónico) y en `.html` (autónomo, estilizado y con esquemas JSON-LD `TechArticle` y `FAQPage`).

---

## 2. ARQUITECTURA TÉCNICA GLOBAL

```mermaid
flowchart TD
    subgraph INGESTA["1. Ingesta de Fuentes (Offline-First)"]
        F1["Docling Markdown / JSON<br/>(Informacion_docling_rag/)"]
        F2["Texto Pegado / Notas"]
        F3["URL Externa<br/>(/api/scrape)"]
    end

    subgraph PREPROCESO["2. Preprocesamiento & RAG"]
        DPK["IBM Data Prep Kit<br/>(Limpieza, PII, Deduplicación)"]
        DOC["Docling Parser<br/>(Estructuración jerárquica)"]
        RAG["RAG Manager & Vector Store<br/>(ChromaDB + BM25 sobre Corpus VE)"]
    end

    subgraph INFERENCIA["3. Inferencia local (BeeAI + Ollama)"]
        FRAMEWORK["BeeAI Framework<br/>Backend Python"]
        PROMPT["Prompts Especializados<br/>(IRAC, Anti-Alucinación, 4 Especialidades)"]
        MODEL["IBM Granite 3.3 2B<br/>(predeterminado ligero; 8B opcional)"]
    end

    subgraph COMPILADOR["4. Compilador Editorial Determinista"]
        AEC["AstroEditorialCompiler (Python)<br/>• Lead & Dropcaps<br/>• 3 Columnas Responsivas<br/>• FAQ Grid USWDS<br/>• Frontmatter YAML Zod<br/>• Dual Schema JSON-LD"]
    end

    subgraph SALIDA["5. Presentación & Salida"]
        STUDIO["Astro Studio (/studio)<br/>(Editor, Preview en vivo, QA)"]
        DUAL["Articulos Generados/<br/>• {slug}.md (Astro Ready)<br/>• {slug}.html (Cyber-Legal Autónomo)"]
        BLOG["Colección de Contenido Astro<br/>(frontend/src/content/blog/)"]
    end

    INGESTA --> PREPROCESO
    PREPROCESO --> INFERENCIA
    FRAMEWORK --> MODEL
    INFERENCIA --> COMPILADOR
    COMPILADOR --> SALIDA
```

---

## 3. COMPILADOR EDITORIAL DETERMINISTA (`AstroEditorialCompiler`)

### 3.1 Principio Rector
> **¿Por qué NO pedirle a un SLM local (IBM Granite 3.3 de 2B/8B) que redacte directamente cientos de líneas de HTML anidado complejo?**  
> Forzar a un modelo de lenguaje local a generar decenas de etiquetas `<div>`, clases CSS, grid USWDS y dropcaps mientras mantiene la coherencia pericial y legal produce etiquetas sin cerrar, sangrías erróneas que Markdown interpreta como bloques de código literal y pérdida de consistencia.

**Solución Implementada:**
1. **IBM Granite 3.3** genera un artículo en **Markdown Semántico Puro**:
   - Answer-First en las primeras 100 palabras.
   - Subtítulos H2 con intención de búsqueda SEO.
   - Párrafos rítmicos de 45-65 palabras.
   - Términos clave resaltados en **negrita**.
   - Cita destacada pericial.
   - Cajas de resumen y checklist accionable.
   - Marco legal venezolano estricto con citas literales.
   - FAQ de 3 preguntas en formato `**P: ...**` y `**R: ...**`.
2. **`AstroEditorialCompiler` (Python)** ensambla el Markdown de forma matemática y 100% determinista:
   - Envuelve la apertura en `<div class="editorial-lead">`.
   - Inyecta la letra capitular `<span class="editorial-dropcap">X</span>` en el primer carácter del cuerpo.
   - Extrae y posiciona la cita pericial en `<div class="editorial-quote">`.
   - Divide las secciones H2 en columnas dentro de `<div class="editorial-three-columns">`.
   - Convierte el bloque de FAQ en la cuadrícula responsiva USWDS (`<div class="grid-row grid-gap-2">`).
   - Genera el Frontmatter YAML exacto según el esquema Zod de Astro.
   - Elimina encabezados `# H1` duplicados (el layout de Astro renderiza el H1 desde el frontmatter).
   - Inyecta el doble bloque Schema.org (`TechArticle` con 15 campos y `FAQPage`).

### 3.2 Esquema Zod Oficial de Astro (`frontend/src/content.config.ts`)

```typescript
import { defineCollection, z } from 'astro:content';

const blog = defineCollection({
  type: 'content',
  schema: ({ image }) => z.object({
    title: z.string().max(75, "El título SEO no debe exceder 75 caracteres"),
    title_en: z.string().optional(),
    description: z.string().min(100).max(165),
    pubDate: z.coerce.date(),
    updatedDate: z.coerce.date().optional(),
    author: z.string().default("Equipo Pericial sha256.us"),
    tags: z.array(z.string()).min(1).max(8),
    categories: z.array(z.string()).default(["Ciberseguridad"]),
    heroImage: z.string().optional(),
    seoKeyword: z.string().optional(),
    readingTime: z.number().int().positive().default(5),
    featured: z.boolean().default(false),
    draft: z.boolean().default(false),
    lang: z.enum(['es', 'en']).default('es'),
  }),
});

export const collections = { blog };
```

---

## 4. LANZADORES 1-CLIC (`ejecutar_local.bat`, `ejecutar_local.sh`)

El proyecto ofrece un lanzador por sistema operativo; ambos llaman al mismo bootstrap Python:

Windows: `ejecutar_local.bat` · Linux/macOS: `ejecutar_local.sh`

### Secuencia de Ejecución Interna:
1. **Verificación de Python**: Comprueba Python 3.10+. Windows intenta instalar Python 3.12 con winget; Linux/macOS usa el gestor de paquetes disponible y puede requerir autorización del sistema.
2. **Entorno Virtual y Dependencias**: Crea `.venv` si no existe y el bootstrap instala las dependencias faltantes desde `requirements.txt`.
3. **Motor Ollama**: Detecta Ollama; si falta, usa el instalador oficial compatible con Windows, Linux o macOS. El servicio local se limita a loopback, nube desactivada por defecto y una inferencia/modelo cargado a la vez.
4. **Perfil Ligero y Asignación de Modelo**: Descarga `granite3.3:2b` como modelo base de menor consumo; ajusta contexto e hilos según RAM y CPU detectados. `granite3.3:8b` queda como alternativa manual si el usuario prioriza capacidad y dispone de más recursos.
   - Comprueba con `ollama list` si el modelo ya está instalado localmente para evitar descargas redundantes.
5. **Arranque del Orquestador**: Invoca el entorno virtual y abre la interfaz Python Textual. `python run.py --web` conserva el inicio opcional de FastAPI + Astro. Para el modo sin descargas, usa `ejecutar_air_gapped.bat` con BeeAI, Ollama y el modelo ya preparados.

---

## 5. SISTEMA DE DISEÑO USWDS DARK-ONLY (WCAG 2.1 AA/AAA)

El frontend opera bajo los estándares oficiales del **U.S. Web Design System (USWDS)** adaptados a modo oscuro pericial:
- **Cero Emojis**: Todos los indicadores y botones utilizan iconos SVG vectoriales del catálogo de USWDS mediante el componente `UswdsIcon.astro` (iconos autorizados: `shield`, `check_circle`, `warning`, `error`, `content_copy`, `download`, `refresh`, `code`, `article`, `file_present`, etc.).
- **Paleta Cyber-Legal**:
  - Fondo App: `--bg-app` (`#0B0E12`)
  - Paneles: `--bg-panel` (`#12161C`)
  - Tarjetas / Inputs: `--bg-elevated` (`#181D25`)
  - Lienzo de Lectura: `--bg-reading` (`#0F1318`)
  - Oro Primario: `--color-primary` (`#F2C230`) y Oro Foco (`#FFD54A`)
  - Verde Pericial: `--color-secondary` (`#3DD68C`)
- **Regla de Impresión Oficio**: `@media print` fuerza fondo blanco y texto en negro absoluto (`#000000`) formateado en dimensiones legales venezolanas (216 mm × 330 mm).

---

## 6. MAPA DE RUTAS Y ENDPOINTS DE LA API (FastAPI)

| Método | Endpoint | Descripción |
|---|---|---|
| `GET` | `/api/health` | Estado del backend, conexión con Ollama y modelo activo |
| `POST` | `/api/generate-stream` | Generación por streaming SSE de artículos con IBM Granite |
| `POST` | `/api/stop-generation` | Detención inmediata del flujo de streaming |
| `POST` | `/api/ai-action` | Acciones directas del Studio (resumir, generar, transformar) |
| `POST` | `/api/ai-chat` | Chat interactivo del copiloto editorial pericial |
| `POST` | `/api/scrape` | Extractor y parser de artículos web externos |
| `POST` | `/api/save-generated-article` | Persistencia dual (.md y .html) en `Articulos Generados/` |
| `GET` | `/api/articles-history` | Listado del inventario de artículos guardados |
| `GET` | `/api/articles-history/{filename}` | Lectura del contenido de un artículo específico |
| `POST` | `/api/seo-audit` | Auditoría de 25 puntos de control de calidad SEO/Legal |
| `POST` | `/api/export/publish` | Publicación de artículos hacia `frontend/src/content/blog/` |

---

## 7. MATRIZ DE FASES HISTÓRICAS COMPLETADAS (DoD)

| Fase | Alcance | Estado | Criterio de Aceptación Verificado |
|---|---|---|---|
| **Fase 0** | Higiene y Desacoplamiento | Completada | Monorepo limpio, ramas unificadas en `main`, .gitignore robusto. |
| **Fase 1** | Backend 100% Python | Completada | Toda la lógica de negocio migrada a FastAPI/Python puro. |
| **Fase 2** | Corpus y RAG Legal Venezuela | Completada | 96 fuentes en `Informacion_docling_rag/` indexadas en ChromaDB + BM25. |
| **Fase 3** | Pipeline Agéntico de Redacción | Completada | Inferencia streaming con IBM Granite 3.3 y contexto cerrado con directrices de fidelidad a las fuentes. |
| **Fase 4** | Compilador Editorial Astro | Completada | `AstroEditorialCompiler` determinista con 3 columnas, dropcaps, quotes y FAQ USWDS. |
| **Fase 5** | Frontend Astro & Studio | Completada | Interfaz completa con Studio editor, inventario, vista previa y tokens USWDS. |
| **Fase 6** | Extractor URL & Persistencia Dual | Completada | Scraping de blogs externos (`/api/scrape`) y guardado dual .md/.html en `Articulos Generados/`. |
| **Fase 7** | Launcher 1-Clic & Limpieza | Completada | Creación de `ejecutar_local.bat`

# Linux/macOS
bash ./ejecutar_local.sh, eliminación de scripts obsoletos y 149/149 tests verdes. |

---

## 8. COMANDOS DE OPERACIÓN Y VERIFICACIÓN

```bash
# 1. Ejecución completa 1-clic en Windows (usuarios y producción)
ejecutar_local.bat

# 2. Ejecución manual del orquestador (desarrollo multiplataforma)
python run.py

# 3. Ejecución de la suite completa de pruebas (149 tests)
.venv/bin/pytest           # Linux/macOS
.\.venv\Scripts\pytest     # Windows

# 4. Verificación del build del frontend Astro
cd frontend && npm run build
```
