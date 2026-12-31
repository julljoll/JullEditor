---
name: blog-astro-seo-rewrite
description: Redactar artículos SEO de primer nivel para Astro Framework en Rust con Scorecard 0-100 y citas verificadas [S#].
---

# Modo Blog SEO → Astro (`src/modes/blog.rs`)

## Perfiles Astro
- `AstroForensicLegal` (default): frontmatter completo para blogs jurídico-forenses (`normativaCitada`, `readingTime`, `canonicalURL`, `tags`, `keywords`, `draft: true`).
- `AstroBlogStandard`: compatible con la plantilla estándar de Astro (`title`, `description`, `pubDate`, `updatedDate`, `heroImage`, `tags`, `slug`, `draft: true`).
- `AstroStarlightDocs`: compatible con Starlight (`sidebar.label`, `tags`, `lastUpdated`, `draft: true`).

## Reglas SEO y anti-alucinación
- Cuerpo **sin H1** (el layout de Astro pinta `title`).
- Scorecard determinista 0–100 (`compute_seo_scorecard`) con 12 criterios ponderados.
- Similitud literal (8-gramas): `>6%` aviso, `>12%` bloquea y dispara una pasada de reparación.
