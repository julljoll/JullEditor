---
name: blog-astro-seo-rewrite
description: Recrear un artículo de otro blog con SEO profesional y entregarlo como Markdown para Astro. Úsala para el modo `blog` del JullAgent.
---

# Modo blog → Astro

## Uso
`python -m backend.jull_agent blog --url https://… [--palabras 1200] [--autor "Nombre"]`
o `--archivo fuente.md --fuente-url https://…`. Salida: `Articulos Generados/blog/<titulo>.md` + `.informe.json`.

## Flujo
fuente segura (SSRF por salto, TLS verificado, 3 MB máx.) → plan SEO estructurado (`BlogPlan`) → normativa si `legal_relevant` → redacción → auditoría → **una** pasada de reparación → frontmatter.

## Reglas de salida
- Cuerpo **sin H1** (el layout de Astro pinta `title`). ≥3 H2, FAQ con H3 terminados en `?`, conclusión.
- Título 50–60 caracteres, descripción 145–160, palabra clave en título, descripción, primeras 100 palabras y algún H2; densidad ~0.5–2.5 % (umbrales orientativos).
- `draft: true` siempre: una persona publica.
- Similitud literal con la fuente (8-gramas): >6 % aviso, >12 % bloquea. Atribución con enlace obligatoria.

## Configurar el esquema de Astro
El frontmatter usa `pubDate` por defecto (plantilla blog de Astro). Si tu `content.config.ts` usa otro nombre o es `strict`, ajusta `JULL_FM_DATE_FIELD` y `build_frontmatter()` para que los campos coincidan con tu esquema Zod; campos extra pueden romper el build.
