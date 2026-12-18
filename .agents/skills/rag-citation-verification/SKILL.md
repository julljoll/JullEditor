---
name: rag-citation-verification
description: Verificación determinista de citas jurídicas generadas por LLM (mitigación de alucinaciones, marco Stanford RegLab). Úsala al tocar verify.py o al auditar un texto con citas.
---

# Verificación de citas

Recuperar documentos no evita que el modelo cite lo que no recuperó o invente su contenido. `verify.py` comprueba, sin LLM:

| Código | Severidad | Significa |
|---|---|---|
| `CITA_INEXISTENTE` | error | `[S#]` sin pasaje |
| `ARTICULO_SIN_RESPALDO` | error | artículo no presente en ningún pasaje |
| `ARTICULO_INDIRECTO` | warn | sólo mencionado dentro de otro pasaje |
| `GACETA_NO_VERIFICADA` | warn | Gaceta no consta en el contexto |
| `PARRAFO_SIN_CITA` | warn | artículos sin `[S#]` |
| `DOCTRINA_COMO_FUNDAMENTO` | warn | doctrina usada como norma |
| `SIMILITUD_FUENTE` | warn/error | copia literal (blog) |

## Límites
Comprueba **trazabilidad**, no **verdad**: un artículo recuperado puede estar derogado o mal aplicado. Es un filtro previo a la revisión humana, no un sustituto.

## Defectos conocidos del corpus (ya mitigados)
- `nombre_oficial` del frontmatter es poco fiable → nombre de fuente por alias curados.
- Código Civil/Comercio: «Artículo 1.423» partido en «Articulo 1» + «423°» → reconstruido y marcado `repaired` (verificar contra Gaceta).
- `ISO-IEC 27042 2015.md` es doctrina, no la norma → rotulado `[doctrina]`.
