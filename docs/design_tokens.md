# Tema visual de Studio y Writer

La interfaz Astro usa patrones de navegación, formularios, jerarquía tipográfica y foco visibles inspirados en USWDS, con implementación y estilos propios. No incorpora el paquete USWDS ni afirma conformidad WCAG certificada. Los estilos compartidos viven en `frontend/public/styles/global.css`.

## Tokens activos

| Variable | Valor | Uso |
|---|---|---|
| `--bg-oled` | `#f4f6f8` | Fondo general |
| `--bg-surface` | `#ffffff` | Paneles y superficies |
| `--bg-elevated` | `#f0f0f0` | Campos y superficies elevadas |
| `--color-primary` | `#005ea8` | Acciones y enlaces principales |
| `--color-primary-dark` | `#1a4480` | Texto/enlaces en estados activos |
| `--color-ink` | `#1b1b1b` | Texto principal |
| `--color-muted` | `#565c65` | Texto secundario |
| `--color-border` | `#a9aeb1` | Contornos y separadores |
| `--color-focus` | `#2491ff` | Indicador `:focus-visible` |
| `--accent-green` | `#216e1f` | Estado local disponible |
| `--accent-amber` | `#936f38` | Avisos |
| `--accent-red` | `#b50909` | Errores |

La tipografía de interfaz usa fuentes de sistema; Markdown y código usan una pila monoespaciada local; el contenido editorial usa Georgia. Paneles y controles emplean radios discretos y bordes para mantener una presentación sobria.

## Composición adaptable

- Studio coloca los datos del artículo junto al documento de trabajo y apila los paneles en pantallas estrechas.
- Writer coloca el asistente junto al mismo componente de trabajo que utiliza Studio.
- La vista de trabajo divide Markdown editable y vista visual en dos paneles; en anchuras menores se apilan para evitar scroll horizontal.
- La vista previa se convierte con `marked` y se sanitiza con DOMPurify antes de insertarse en el DOM. El editor conserva el texto Markdown sin modificar.

## Accesibilidad y alcance

Las páginas incluyen enlace para saltar al contenido, etiquetas asociadas a los campos, estados `aria-live`, foco visible y soporte de `prefers-reduced-motion`. La disposición es adaptable, pero el proyecto no declara una auditoría WCAG completa; las combinaciones y componentes deben seguir verificándose cuando cambie el tema.
