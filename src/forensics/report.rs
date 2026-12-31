use chrono::Local;
use serde_json::Value;

use crate::forensics::whatsapp::CONSIDERACIONES;

pub const AVISO: &str = "> **Borrador asistido por IA.** Este documento reúne mediciones automatizadas y redacción asistida. No constituye dictamen pericial hasta que un perito competente lo revise, lo reproduzca con sus propias herramientas, lo adopte y lo firme. Ninguna conclusión de este borrador debe presentarse como cierta sin esa revisión.";

pub const LIMITACIONES_BASE: &[&str] = &[
    "El examen se limitó a los archivos entregados; no se adquirió el dispositivo de origen ni su copia de seguridad.",
    "Las propiedades técnicas observadas son compatibles o incompatibles con un origen; no prueban por sí solas autenticidad, autoría ni identidad de los interlocutores.",
    "Los indicios por reglas fijas (nombre de archivo, dimensiones, metadatos) son orientativos y pueden ser alterados por terceros.",
    "No se realizó análisis espectral, de ediciones ni de clonación de voz (audio), ni análisis de manipulación a nivel de píxel (imagen).",
];

const LIMITACIONES_AUDIO: &[&str] = &[
    "Un audio puede haber sido transcodificado antes de su entrega; el análisis describe el archivo recibido, no la grabación original.",
];

const LIMITACIONES_IMAGEN: &[&str] = &[
    "Las recompresiones sucesivas (mensajería, redes) degradan o eliminan metadatos y pueden enmascarar rastros de edición.",
];

fn modalidad_titulo(m: &str) -> &str {
    match m {
        "whatsapp_audio" => "Nota de voz o audio recibido por WhatsApp",
        "whatsapp_imagen" => "Imagen recibida por WhatsApp",
        "audio" => "Archivo de audio",
        "imagen_camara" => "Fotografía tomada con cámara de teléfono",
        "captura" => "Captura de pantalla",
        other => other,
    }
}

pub fn fmt_val(v: &Value) -> String {
    match v {
        Value::Null => "—".to_string(),
        Value::String(s) if s.trim().is_empty() => "—".to_string(),
        Value::String(s) => s.clone(),
        Value::Array(a) if a.is_empty() => "—".to_string(),
        Value::Object(o) if o.is_empty() => "—".to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        other => other.to_string(),
    }
}

pub fn render_identificacion_files(intake: &Value) -> String {
    let today = Local::now().format("%Y-%m-%d").to_string();
    let perito = match intake["perito"].as_str() {
        Some(s) if !s.trim().is_empty() => s.to_string(),
        _ => match intake["perito"]["nombre"].as_str() {
            Some(s) if !s.trim().is_empty() => s.to_string(),
            _ => "[POR COMPLETAR: nombre, credenciales y registro]".to_string(),
        },
    };
    let rows = [
        ("Expediente / referencia", fmt_val(&intake["expediente"])),
        (
            "Autoridad o parte solicitante",
            fmt_val(&intake["solicitante"]),
        ),
        ("Fecha de elaboración del borrador", today),
        ("Perito responsable", perito),
    ];
    let body = rows
        .iter()
        .map(|(k, v)| format!("| {k} | {v} |"))
        .collect::<Vec<_>>()
        .join("\n");
    let objeto = match intake["objeto"].as_str() {
        Some(s) if !s.trim().is_empty() => s.to_string(),
        _ => "[POR COMPLETAR: puntos periciales solicitados]".to_string(),
    };
    format!(
        "## 1. Identificación del asunto\n\n| Campo | Dato |\n|---|---|\n{body}\n\n**Objeto de la pericia:** {objeto}\n"
    )
}

pub fn render_material_files(facts_list: &[Value]) -> String {
    let mut out = vec![
        "## 3. Material examinado".to_string(),
        String::new(),
        "| # | Archivo | Tamaño (bytes) | SHA-256 | SHA-512 | MD5 |".to_string(),
        "|---|---|---|---|---|---|".to_string(),
    ];
    for (i, f) in facts_list.iter().enumerate() {
        let name = f["nombre"].as_str().unwrap_or("archivo");
        let size = f["tamano_bytes"].as_u64().unwrap_or(0);
        let h = &f["hash"];
        let s256 = h["sha256"].as_str().unwrap_or("");
        let s512 = h["sha512"].as_str().unwrap_or("");
        let md5 = h["md5"].as_str().unwrap_or("");
        out.push(format!(
            "| {} | `{name}` | {size} | `{s256}` | `{s512}` | `{md5}` |",
            i + 1
        ));
    }
    out.push(String::new());
    out.push(
        "Las huellas se calcularon sobre la copia recibida, antes de cualquier otro procesamiento. Cualquier modificación posterior del archivo cambiará estos valores.".to_string(),
    );
    out.join("\n") + "\n"
}

pub fn render_hechos_files(facts_list: &[Value]) -> String {
    let mut out = vec![
        "## 5. Hechos constatados".to_string(),
        String::new(),
        "_Valores medidos por herramientas automatizadas; cada bloque indica su procedencia._"
            .to_string(),
        String::new(),
    ];
    for (i, f) in facts_list.iter().enumerate() {
        let idx = i + 1;
        let name = f["nombre"].as_str().unwrap_or("archivo");
        let mod_str = f["modalidad"].as_str().unwrap_or("desconocido");
        let mod_title = modalidad_titulo(mod_str);
        out.push(format!("### 5.{idx} `{name}` — {mod_title}"));
        out.push(String::new());

        let sig = f["firma_de_archivo"].as_str().unwrap_or("no reconocida");
        let match_txt = match f["extension_coincide_con_firma"].as_bool() {
            Some(true) => "coincide",
            Some(false) => "NO coincide",
            None => "no pudo contrastarse",
        };
        out.push(format!(
            "- **Firma de archivo (magic bytes):** {sig}; la extensión {match_txt} con la firma."
        ));

        let mtime = f["sistema_de_archivos"]["modificado_utc"]
            .as_str()
            .unwrap_or("—");
        let note = f["sistema_de_archivos"]["nota"].as_str().unwrap_or("");
        out.push(format!(
            "- **Marca de tiempo del sistema de archivos (UTC):** {mtime}. {note}"
        ));

        let wa = &f["whatsapp_nombre"];
        if wa["coincide"].as_bool() == Some(true) {
            out.push(format!(
                "- **Nombre con patrón de WhatsApp ({}):** tipo {}, fecha en el nombre {}. Estatus: {}.",
                wa["variante"].as_str().unwrap_or(""),
                wa["tipo_declarado"].as_str().unwrap_or(""),
                fmt_val(&wa["fecha_en_nombre"]),
                wa["estatus"].as_str().unwrap_or("")
            ));
        } else {
            out.push("- **Nombre con patrón de WhatsApp:** no coincide.".to_string());
        }

        if let Some(a) = f.get("audio").filter(|v| !v.is_null()) {
            if a["disponible"].as_bool() == Some(false) || !a["error"].is_null() {
                let reason = a["motivo"]
                    .as_str()
                    .or_else(|| a["error"].as_str())
                    .unwrap_or("desconocido");
                out.push(format!("- **Audio (ffprobe):** no disponible — {reason}."));
            } else {
                out.push(format!(
                    "- **Audio (ffprobe):** contenedor {}; códec {}; {} Hz; {} canal(es); duración {} s; tasa {} bps.",
                    fmt_val(&a["contenedor"]),
                    fmt_val(&a["codec"]),
                    fmt_val(&a["frecuencia_muestreo_hz"]),
                    fmt_val(&a["canales"]),
                    fmt_val(&a["duracion_s"]),
                    fmt_val(&a["bitrate_bps"])
                ));
            }
        }

        if let Some(im) = f.get("imagen").filter(|v| !v.is_null()) {
            if im["disponible"].as_bool() == Some(false) || !im["error"].is_null() {
                let reason = im["motivo"]
                    .as_str()
                    .or_else(|| im["error"].as_str())
                    .unwrap_or("desconocido");
                out.push(format!("- **Imagen:** no analizable — {reason}."));
            } else {
                out.push(format!(
                    "- **Imagen ({}):** formato {}; {}×{} px; modo {}.",
                    im["herramienta"].as_str().unwrap_or("imagen"),
                    fmt_val(&im["formato"]),
                    fmt_val(&im["ancho_px"]),
                    fmt_val(&im["alto_px"]),
                    fmt_val(&im["modo_color"])
                ));
                let exif_sel = &im["exif_seleccionado"];
                let exif_json = if exif_sel.as_object().map(|m| m.is_empty()).unwrap_or(true) {
                    "ninguno de interés".to_string()
                } else {
                    serde_json::to_string(exif_sel).unwrap_or_default()
                };
                out.push(format!(
                    "- **EXIF:** {}; campos: {}; GPS {}.",
                    if im["tiene_exif"].as_bool() == Some(true) {
                        "presente"
                    } else {
                        "ausente"
                    },
                    exif_json,
                    if im["gps_presente"].as_bool() == Some(true) {
                        "presente"
                    } else {
                        "ausente"
                    }
                ));
            }
            if let Some(cap) = f.get("captura_de_pantalla").filter(|v| !v.is_null()) {
                let a_favor = cap["indicios_a_favor"]
                    .as_array()
                    .map(|arr| {
                        let s: Vec<&str> = arr.iter().filter_map(|v| v.as_str()).collect();
                        if s.is_empty() {
                            "ninguno".to_string()
                        } else {
                            s.join("; ")
                        }
                    })
                    .unwrap_or_else(|| "ninguno".to_string());
                let en_contra = cap["indicios_en_contra"]
                    .as_array()
                    .map(|arr| {
                        let s: Vec<&str> = arr.iter().filter_map(|v| v.as_str()).collect();
                        if s.is_empty() {
                            "ninguno".to_string()
                        } else {
                            s.join("; ")
                        }
                    })
                    .unwrap_or_else(|| "ninguno".to_string());
                let val = cap["valoracion"].as_str().unwrap_or("indeterminado");
                out.push(format!(
                    "- **Indicios de captura de pantalla:** a favor: {a_favor}. En contra: {en_contra}. Valoración orientativa: **{val}**."
                ));
            }
        }
        out.push(String::new());
    }
    out.join("\n")
}

pub fn render_limitaciones_files(facts_list: &[Value]) -> String {
    let mut items: Vec<String> = LIMITACIONES_BASE.iter().map(|s| s.to_string()).collect();
    let mods: Vec<&str> = facts_list
        .iter()
        .filter_map(|f| f["modalidad"].as_str())
        .collect();
    if mods.iter().any(|m| m.ends_with("audio") || *m == "audio") {
        items.extend(LIMITACIONES_AUDIO.iter().map(|s| s.to_string()));
    }
    if mods
        .iter()
        .any(|m| m.contains("imagen") || *m == "captura" || *m == "imagen_camara")
    {
        items.extend(LIMITACIONES_IMAGEN.iter().map(|s| s.to_string()));
    }
    if mods.iter().any(|m| m.starts_with("whatsapp")) {
        for c in CONSIDERACIONES {
            items.push(format!(
                "Consideración técnica general (no proviene del corpus normativo; a confirmar por el perito): {c}"
            ));
        }
    }
    let body = items
        .iter()
        .enumerate()
        .map(|(i, t)| format!("{}. {t}", i + 1))
        .collect::<Vec<_>>()
        .join("\n");
    format!("## 7. Limitaciones\n\n{body}\n")
}
