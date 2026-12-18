# Formato editorial para artículos SEO

Plantilla de apoyo para redactar y revisar artículos técnicos y jurídicos. Adapta o elimina las secciones que no aporten valor. No inventes fuentes, resultados, credenciales ni conclusiones para completar el formato.

## Criterios editoriales

- Formula la pregunta que resolverá el texto y responde lo esencial al inicio.
- Distingue hechos documentados, interpretación, opinión y recomendaciones.
- Declara jurisdicción, materia y fecha de corte cuando sean relevantes.
- Sustenta las afirmaciones importantes con fuentes identificables y enlaces verificables.
- Separa citas literales de paráfrasis y conserva el contexto de la fuente.
- Expón límites, incertidumbre, discrepancias y vigencia cuando aplique.
- Protege datos personales y confidenciales; publica solo materiales autorizados.
- No afirmes que una auditoría automatizada garantiza exactitud jurídica o posicionamiento.

## Metadatos sugeridos

```yaml
---
title: "Título descriptivo y específico"
description: "Resumen fiel del alcance y el aporte principal"
date: AAAA-MM-DD
author: "Nombre de la persona autora"
tags: ["tema-principal", "tema-secundario"]
source_url: "URL de la fuente, si aplica"
draft: true
---
```

## Estructura sugerida

```markdown
# Título del artículo

> **Descripción:** síntesis clara y fiel del contenido.

En resumen, [respuesta directa a la pregunta central, con los límites necesarios].

## Pregunta y alcance

[Problema, audiencia, jurisdicción y fecha de corte.]

## Fuentes y método

[Fuentes examinadas, método realmente aplicado y sus límites.]

## Análisis

[Explicación basada en las fuentes; distingue evidencia de interpretación.]

## Implicaciones prácticas

[Consecuencias o recomendaciones condicionadas por la evidencia disponible.]

## Conclusiones

[Respuesta concisa a la pregunta inicial y límites restantes.]

## Fuentes y referencias

- [Autor u órgano, título, identificador y fecha](URL verificable)

## Preguntas frecuentes

### [Pregunta pertinente]

[Respuesta directa respaldada por el contenido.]
```

No agregues microdatos ni bloques JSON-LD salvo que el destino de publicación los requiera y puedan verificarse por separado.
