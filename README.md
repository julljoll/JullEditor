# JullEditor

<p align="center">
  <strong>Estudio editorial Python para crear artículos técnicos y jurídicos.</strong><br>
  Interfaz Textual con BeeAI Framework e IBM Granite mediante Ollama local.
</p>

<p align="center">
  <a href="#inicio-local">Inicio local</a> ·
  <a href="#flujo-de-trabajo">Flujo de trabajo</a> ·
  <a href="#elegir-un-motor-de-ia">Motores de IA</a> ·
  <a href="#despliegues">Despliegues</a> ·
  <a href="#marco-editorial-y-jurídico">Marco editorial y jurídico</a> ·
  <a href="#exportar-publicar-e-imprimir">Exportar e imprimir</a> ·
  <a href="#verificación">Verificación</a>
</p>

> [!IMPORTANT]
> **Interfaz predeterminada:** JullEditor abre su interfaz editorial Python Textual. BeeAI Framework conecta la generación con IBM Granite local a través de Ollama. Astro Studio/Writer permanece como ruta web opcional de compatibilidad y publicación. El asistente puede equivocarse: confirma las referencias en las fuentes y revisa los resultados de validación.

> **Recomendación de uso:** el panel está diseñado para computadoras y aprovecha monitores amplios para mostrar edición, configuración y auditoría en paralelo. En pantallas estrechas los paneles se apilan sin ocultar funciones.

## En esta página

| Quiero… | Ir a |
|---|---|
| Instalar y arrancar la aplicación en mi equipo | [Inicio local](#inicio-local) |
| Elegir una fuente, tema y modo de edición | [Flujo de trabajo](#flujo-de-trabajo) |
| Configurar IBM Granite con Ollama local | [Motor local](#motor-local-ibm-granite) |
| Desplegar en Vercel o con Docker | [Despliegues](#despliegues) |
| Copiar, preparar o imprimir un artículo | [Exportar, publicar e imprimir](#exportar-publicar-e-imprimir) |
| Ejecutar las comprobaciones | [Verificación](#verificación) |
| Consultar el alcance jurídico y sus límites | [Marco editorial y jurídico](#marco-editorial-y-jurídico) |
| Consultar preguntas frecuentes y versión | [FAQ y versionado](#preguntas-frecuentes-y-versionado) |

## Qué incluye

| Área | Función |
|---|---|
| **Editor Python** (`python run.py`) | Selecciona fuentes locales, configura tema, voz, modelo y extensión, redacta con BeeAI/Granite y guarda/audita el artículo. |
| **API** | FastAPI ofrece rutas locales para generación, historial, validación e integraciones. |
| **Studio/Writer Astro** (`python run.py --web`) | Interfaz web opcional con edición, vista previa y publicación del contenido Astro. Requiere Node.js y dependencias de `frontend/`. |
| **Contenido** | Corpus local de fuentes venezolanas y técnicas para apoyar el trabajo editorial. |

### Arquitectura

```mermaid
flowchart LR
    U[Persona usuaria] --> T[Textual · interfaz Python predeterminada]
    T --> B[BeeAI Framework]
    B -->|Ollama local| O[IBM Granite]
    T -->|opcional| F[FastAPI]
    F -->|web opcional| A[Astro Studio / artículos publicados]
    F -->|contexto local cuando aplica| R[Corpus jurídico local]
```

BeeAI Framework no incluye una interfaz editorial de usuario final. El inicio predeterminado usa Textual, una interfaz Python del proyecto. La opción `--web` conserva Astro Studio y el destino editorial Astro, pero exige Node.js.

La interfaz sigue siendo el Studio/Writer de Astro, integrado con BeeAI Framework en FastAPI; no se incorpora Agent Stack, para conservar el flujo de publicación Astro y el modo sin servicios de plataforma adicionales.

## Flujo de trabajo

### Studio y Writer: redactar, editar o revisar

1. Abre Studio y elige las opciones editoriales, el modelo IBM Granite y la extensión.
2. Pega notas, carga un `.md`, `.txt` o `.json` local, o importa una URL cuando tengas conexión. En modo air-gapped, la extracción web se bloquea y la URL solo queda como referencia.
3. Edita el Markdown; la vista visual se actualiza al escribir y sanitiza el HTML antes de renderizarlo.
4. Ejecuta la auditoría SEO/legal, guarda el borrador y, tras revisarlo, publícalo en la colección Astro.
5. En Writer puedes conversar con Granite sobre el borrador abierto y decidir si aplicas una respuesta.

Las llamadas de generación, chat y estado salen del navegador solo hacia la ruta proxy de Astro (`/backend-api/`), que reenvía las solicitudes a FastAPI. FastAPI usa BeeAI Framework con Ollama local; no se envían solicitudes del navegador directamente a proveedores de modelos.

### Temas y enfoques

El Studio ofrece plantillas de informática forense/TSJ, delitos informáticos, firmas y mensajes de datos, IA/gobernanza y documento en blanco, con perfiles editoriales configurables.

## Inicio local

### Requisitos

| Componente | Requisito |
|---|---|
| Python | 3.10 o superior |
| Ollama | Necesario para la generación local con Granite |
| BeeAI Framework | Se instala desde `requirements.txt` dentro de `.venv` |
| Node.js y npm | Solo para la interfaz web Astro opcional (`--web`) |

### Instalar

Para usar la interfaz Python predeterminada, ejecuta el lanzador de tu sistema:

```powershell
.\ejecutar_local.bat
```

En macOS/Linux, desde la raíz ejecuta `bash ./ejecutar_local.sh`. Ambos lanzadores preparan `.venv`; el bootstrap analiza CPU/RAM, instala las dependencias que falten, configura Ollama con concurrencia/modelos limitados y prepara `granite3.3:2b`. La primera ejecución necesita conexión para instalar paquetes y descargar el modelo; después la inferencia es local.

### Inicio rápido en Windows (sin conocimientos técnicos · 1 solo clic)

En Windows, haz doble clic en **`ejecutar_local.bat`**. Si Python 3.10+ falta, intenta instalar Python 3.12 mediante winget; después prepara el entorno virtual y ejecuta el editor Python. El bootstrap instala Ollama si hace falta y descarga **IBM Granite 3.3 2B**. En Linux/macOS, `ejecutar_local.sh` usa el gestor de paquetes disponible para instalar Python si falta y requiere autorización del sistema cuando sea necesaria.

### Modo air-gapped en Windows

`ejecutar_air_gapped.bat` no instala ni descarga nada. Antes de desconectar el equipo, prepara Python, BeeAI y verifica que Ollama tenga `granite3.3:2b`. En este modo, el backend bloquea la extracción web y los proveedores externos; usa texto pegado o archivos locales. El modo `--web` sigue requiriendo Node.js y las dependencias de Astro.

Para preparar un wheelhouse fuera de línea en una máquina con el mismo sistema operativo y versión de Python:

```powershell
python -m pip download -r requirements.txt -d wheelhouse
python -m pip install --no-index --find-links=wheelhouse -r requirements.txt
```

Instala también las dependencias de `frontend/` solo si necesitas la interfaz Astro.

Si usarás un proveedor local en Linux o macOS, instala y arranca Ollama, y asegúrate de que el modelo seleccionado esté disponible allí. Para configurar modelos cloud, consulta [Elegir un motor de IA](#elegir-un-motor-de-ia).

`python run.py` ejecuta el bootstrap del proyecto, que comprueba las dependencias, Ollama y un modelo recomendado. Si prefieres instalar o descargar un modelo manualmente, sigue las instrucciones de [Ollama](https://ollama.com/download) y ejecuta `ollama pull <modelo>`; configura después `OLLAMA_MODEL` o `GRANITE_MODEL` según corresponda.

### Arrancar

```powershell
python run.py
```

El comando predeterminado inicia la interfaz Python Textual. Para iniciar la interfaz web Astro, ejecuta `python run.py --web`; FastAPI escucha en `http://127.0.0.1:8000` y Astro en `http://127.0.0.1:3000`. Las opciones incluyen:

| Comando | Uso |
|---|---|
| `python run.py --cli` | Generador interactivo en terminal |
| `python run.py --tui` | Interfaz editorial Python Textual |
| `python run.py --web` | Interfaz Astro opcional junto a FastAPI |
| `python run.py --file ruta\fuente.md` | Inicia el modo CLI con un archivo |
| `python run.py --port 8001` | Cambia el puerto de FastAPI |
| `python run.py --studio-port 3001` | Cambia el puerto de Astro |
| `python run.py --no-bootstrap` | Omite el bootstrap automático |
| `python run.py --test` | Ejecuta la suite de pruebas Python con pytest |

Para operar Astro directamente, ejecuta sus comandos desde `frontend/` (la API FastAPI debe estar levantada por separado):

| Comando | Uso |
|---|---|
| `npm run dev` | Servidor de desarrollo Astro |
| `npm run build` | Build de producción |
| `npm run preview` | Previsualiza el build |

## Motor local IBM Granite

Configura Ollama y un modelo IBM Granite accesible desde el proceso FastAPI:

| Variable | Se usa para |
|---|---|
| `OLLAMA_BASE_URL` | URL base de Ollama accesible desde FastAPI |
| `GRANITE_MODEL` | Modelo IBM Granite usado por la generación |
| `JULLEDITOR_AIR_GAPPED` | Cuando es `1`, bloquea URLs externas y proveedores de IA no locales |

BeeAI Framework ofrece una interfaz de Python hacia Ollama, sin añadir un modelo cloud. El Studio ofrece `granite3.3:2b` como opción predeterminada y `granite3.3:8b` como alternativa de mayor consumo; el modelo seleccionado debe estar instalado en Ollama. Se elige 2B para reescritura en español por su menor tamaño y porque IBM declara soporte para español, no como garantía de calidad jurídica: revisa las citas y afirmaciones del borrador. Phi-4-mini (3,8B) no se fija como predeterminado porque demanda más recursos y el Studio actual está configurado para Granite. Si FastAPI está en otro host o contenedor, `localhost` apunta a ese host/contenedor, no al equipo del navegador. La importación de URLs requiere conectividad; los documentos locales y el modelo no.

Referencias del modelo: [IBM Granite 3.3 2B](https://huggingface.co/ibm-granite/granite-3.3-2b-instruct) · [tamaño y variantes de Ollama](https://ollama.com/library/granite3.3).

## Despliegues

### Vercel

Vercel aloja el frontend Astro y su proxy; **no aloja este backend FastAPI ni Ollama**. Configura un backend remoto accesible por HTTPS antes de habilitar las funciones de IA del Studio en producción.

1. En Vercel, establece **Root Directory** en `frontend`.
2. Usa el framework **Astro**, el comando de instalación `npm ci --include=optional --workspaces=false` y el comando de build `npm run build`.
3. No configures un directorio de salida personalizado.
4. Define estas variables en **Project Settings → Environment Variables**:

| Variable | Dónde se usa | Valor |
|---|---|---|
| `PUBLIC_SITE_URL` | Build de Astro | URL pública del sitio |
| `BACKEND_API_URL` | Proxy server-side `/backend-api/` | URL HTTPS base de FastAPI, sin barra final |

Configura ambas variables en los entornos Preview y Production que correspondan. Si falta `BACKEND_API_URL`, el proxy responde `503`. No uses `localhost` como URL de FastAPI en Vercel.

Las claves `GEMINI_API_KEY`, `OPENAI_API_KEY` y `ANTHROPIC_API_KEY` van **solo en el entorno del host FastAPI**. FastAPI y Ollama deben poder comunicarse entre sí cuando se seleccione el motor local. El publicador guarda artículos en el disco del backend: usa almacenamiento persistente en ese host; el filesystem de Vercel no debe tratarse como almacenamiento duradero.

### Docker Compose

El compose incluido inicia Ollama, la aplicación Astro/FastAPI y Nginx. Desde la raíz:

```powershell
docker compose -f docker/docker-compose.yml up --build
```

Nginx publica el sitio por el puerto 80; Compose también mapea los puertos 3000, 8000 y 11434. En un host expuesto a Internet, limita mediante firewall el acceso directo a FastAPI y Ollama y publica el sitio a través de un proxy HTTPS. Docker instala las dependencias del backend desde `requirements-cloud.txt`; `requirements.txt` corresponde al entorno local completo.

### Oracle Cloud con Docker

En una VM Linux con Docker Compose instalado, clona el repositorio en `/opt/granite-blog` (la ruta que espera el archivo systemd incluido) y arranca los servicios:

```bash
sudo git clone https://github.com/julljoll/JullEditor.git /opt/granite-blog
cd /opt/granite-blog
sudo docker compose -f docker/docker-compose.yml up --build -d
```

Opcionalmente, habilita la unidad systemd que inicia Compose al arrancar la VM:

```bash
sudo cp deploy/oracle/granite-blog.service /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now granite-blog.service
```

Antes de exponer el servicio, configura TLS y reglas de red en la VM y restringe los puertos de backend/modelo. Los artículos guardados deben estar en almacenamiento persistente del host.

### Extracción y Parseo de Artículos Externos

El Studio incorpora un extractor y limpiador de fuentes web (`/backend-api/api/scrape`), disponible cuando el equipo puede acceder a la URL:
- Pega cualquier URL de blog o noticia técnica/jurídica en el campo **URL de artículo de otro blog**.
- Haz clic en **Extraer y Parsear Artículo**.
- El sistema extrae automáticamente el contenido limpio, preserva el título y metadatos, y lo vuelca al campo de texto fuente con atribución de autor y copyright.
- Desde allí, BeeAI Framework y el modelo local **IBM Granite 3.3** pueden sintetizarlo, reversionarlo o enriquecerlo con el marco jurídico venezolano.

## Exportar, publicar e imprimir

| Acción | Dónde | Resultado |
|---|---|---|
| Guardar borrador | Studio | Conserva Markdown, HTML y una copia de la fuente en el backend local |
| Publicar | Studio | Publica el borrador guardado en `frontend/src/content/blog/` |
| Copiar o descargar `.md` | Studio | Exporta el borrador revisado |
| Imprimir artículo | Página del artículo | Abre el diálogo de impresión del navegador; desde ahí se puede elegir una impresora o guardar como PDF |

El catálogo y su taxonomía se consultan desde FastAPI; Writer comparte el mismo componente de edición y vista previa que Studio. Las páginas publicadas de artículos conservan sus rutas.

La vista previa de Markdown es una representación de lectura sanitizada; revisa el artículo final en el sitio Astro después de publicarlo.

| Atajo | Comportamiento |
|---|---|
| `Enter` en la instrucción de Writer | Envía el mensaje a FastAPI para procesarlo con IBM Granite local. |
| `Ctrl+P` (Windows/Linux) o `Cmd+P` (macOS) | Atajo estándar del navegador para abrir el diálogo de impresión; también está disponible el botón **Imprimir Formato Oficio** en la página del artículo. |

No hay otros atajos globales propios de la aplicación documentados actualmente.

## Marco editorial y jurídico

JullEditor está orientado a la producción editorial sobre informática forense, ciberseguridad, LegalTech y derecho venezolano. El repositorio incluye materiales locales sobre, entre otros:

- Constitución de la República Bolivariana de Venezuela.
- Ley Especial contra los Delitos Informáticos.
- Ley sobre Mensajes de Datos y Firmas Electrónicas.
- Ley de Infogobierno, Manual Único de Cadena de Custodia de Evidencias (2017), materiales de CENIF, normativas SUSCERTE y documentos de jurisprudencia del TSJ.
- Referencias técnicas como ISO/IEC 27037, ISO/IEC 27042, RFC 3227 y NIST SP 800-86.

El enfoque jurídico principal es Venezuela. La cobertura depende de las fuentes disponibles en el corpus y del flujo utilizado; la presencia de una fuente no sustituye la comprobación de su vigencia y aplicabilidad. El contenido generado es un borrador de apoyo: verifica las citas y el análisis antes de publicarlo o utilizarlo profesionalmente.

## Preguntas frecuentes y versionado

<details>
<summary><strong>¿Se puede trabajar sin conexión?</strong></summary>
Con Python, Ollama, BeeAI, las dependencias y el modelo ya instalados, se puede redactar con fuentes locales sin enviar el prompt a proveedores externos. Node.js solo se necesita para la interfaz Astro opcional. `ejecutar_air_gapped.bat` bloquea la extracción desde URLs; la instalación inicial, la preparación del modelo y la importación web antes del modo aislado requieren conexión.
</details>

<details>
<summary><strong>¿Se necesitan claves de API?</strong></summary>
No para el MVP: la generación y el chat utilizan IBM Granite local mediante Ollama. Las credenciales de proveedores externos no se solicitan ni se usan desde estas pantallas.
</details>

<details>
<summary><strong>¿Las verificaciones de Control de calidad son pruebas de runtime?</strong></summary>
El resumen del catálogo es estático y se calcula durante el build. La auditoría SEO/legal del borrador es una llamada runtime a FastAPI; ninguno de estos controles certifica exactitud jurídica.
</details>

<details>
<summary><strong>¿Qué pasa después de “Preparar para Astro”?</strong></summary>
El artículo se valida y copia a la colección de contenido. Ejecuta nuevamente `npm run build` en `frontend/` para regenerar las rutas prerenderizadas del sitio.
</details>

<details>
<summary><strong>¿El contenido generado constituye una opinión jurídica?</strong></summary>
No. Es un borrador asistido por IA. La persona responsable debe revisar fuentes, vigencia normativa, citas, interpretación y atribución antes de publicarlo o utilizarlo en una actuación profesional.
</details>

Para comprobar la API local, abre `http://127.0.0.1:8000/api/health`; la documentación interactiva de FastAPI está en `http://127.0.0.1:8000/docs`.

La versión de código se define en [`backend/version.py`](backend/version.py). El historial de cambios está en [`CHANGELOG.md`](CHANGELOG.md), y las versiones publicadas deben contrastarse con las etiquetas y releases de GitHub. El proyecto sigue [Semantic Versioning](https://semver.org/lang/es/): PATCH para correcciones compatibles, MINOR para funciones compatibles y MAJOR para cambios incompatibles.

## Verificación

### Frontend

Desde `frontend/`:

```powershell
npm run build
npx tsc --noEmit -p tsconfig.json
```

No hay un script `lint` definido en `frontend/package.json`; el chequeo TypeScript se ejecuta con el segundo comando.

### Backend

Con las dependencias de `requirements.txt` instaladas, agrega pytest al entorno de desarrollo y ejecuta desde la raíz:

```powershell
python -m pip install pytest
python -m pytest tests/test_providers.py tests/test_studio_ai.py
python run.py --test
```

Las pruebas de proveedor usan mocks; no requieren credenciales reales ni llamadas a Internet.

## Estructura del repositorio

| Ruta | Contenido |
|---|---|
| `backend/app.py` | FastAPI, endpoint principal de generación, publicación y healthcheck |
| `backend/studio_ai.py` | Acciones y chat del Studio |
| `backend/providers.py` | Adaptadores server-side; BeeAI gestiona el acceso de Studio y Writer a Ollama local |
| `backend/offline_mode.py` | Modo air-gapped compartido por FastAPI y los adaptadores |
| `backend/` | Otros módulos de generación, corpus/RAG, validaciones y exportación |
| `frontend/src/pages/` | Studio, páginas de artículos publicados y proxy `/backend-api/` |
| `frontend/src/content/blog/` | Colección de artículos Astro |
| `Informacion_docling_rag/` | Fuentes jurídicas y técnicas locales |
| `tests/` | Pruebas Python |
| `ejecutar_local.bat` | Lanzador y auto-instalador 100% desatendido para Windows |
| `ejecutar_local.sh` | Lanzador Python para Linux/macOS; instala Python vía el gestor del sistema si falta |
| `ejecutar_air_gapped.bat` | Lanzador sin descargas, con URL y proveedores externos bloqueados |
| `docker/` | Dockerfile, Compose y configuración de Nginx |
| `deploy/oracle/` | Unidad systemd para iniciar Docker Compose en una VM Linux de Oracle Cloud |
| `requirements.txt` | Dependencias Python para desarrollo local |
| `requirements-cloud.txt` | Dependencias Python necesarias para Docker |
| `.env.example` | Plantilla de variables de entorno |

## Enlaces útiles

- [Astro](https://astro.build/)
- [FastAPI](https://fastapi.tiangolo.com/)
- [Ollama](https://ollama.com/)
- [Semantic Versioning](https://semver.org/lang/es/)
