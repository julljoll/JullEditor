---
name: civil-venezuela-drafting
description: Redactar borradores de demandas y diligencias civiles venezolanas con RAG sobre el corpus normativo y verificación de citas. Úsala para el modo `civil`.
---

# Modo civil

## Uso
1. `python -m backend.jull_agent plantilla demanda > caso.json` (o `diligencia`) y completar.
2. `python -m backend.jull_agent civil --datos caso.json`

## Estructura
Encabezado, partes, petitorio, estimación, instrumentos, pruebas y firma = plantilla **determinista**. El LLM sólo escribe *I. De los hechos* (con lo suministrado) y *II. Del derecho* (con `[S#]`).
`check_intake` valida los 9 ordinales del art. 340 CPC y lista lo que falta. Se fijan siempre los arts. 340 y 174 CPC en el contexto.

## Reglas
- Dato faltante → `[POR COMPLETAR: …]`; el modelo no rellena.
- Cifras que no estén en el JSON → error `CIFRA_NO_SUMINISTRADA`.
- Artículo citado sin pasaje recuperado → error `ARTICULO_SIN_RESPALDO`.
- La doctrina no fundamenta pretensiones.

## Antes de presentar (responsabilidad del abogado)
Vigencia de cada norma · competencia por materia, cuantía y territorio · procedimiento aplicable · poder y legitimación. El corpus no incluye leyes especiales de arrendamientos, registros y notarías, ni jurisprudencia reciente: ampliarlo antes de redactar en esas materias.
