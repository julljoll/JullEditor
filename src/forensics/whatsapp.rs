use chrono::NaiveDate;
use regex::Regex;
use serde_json::{json, Value};
use std::path::Path;
use std::sync::OnceLock;

pub const CONSIDERACIONES: &[&str] = &[
    "WhatsApp recomprime las imágenes al enviarlas y suele eliminar o reescribir sus metadatos EXIF; la ausencia de datos de cámara en una imagen recibida por WhatsApp es esperable y, por sí sola, no indica manipulación.",
    "La fecha contenida en el nombre del archivo corresponde, en general, al momento de recepción o descarga en el dispositivo, no necesariamente al de captura o grabación.",
    "Las notas de voz de WhatsApp se almacenan habitualmente en Opus dentro de un contenedor Ogg (.opus); un cambio de formato o de nombre posterior puede alterar los metadatos sin alterar el contenido audible.",
    "El análisis de un archivo aislado no acredita la autenticidad de la conversación ni la identidad de los interlocutores: para ello se requiere la adquisición forense del dispositivo o de la copia de seguridad (ISO/IEC 27037; NIST SP 800-101 Rev. 1).",
];

fn map_kind(prefix: &str) -> &'static str {
    match prefix.to_uppercase().as_str() {
        "IMG" | "IMAGE" => "imagen",
        "VID" | "VIDEO" => "video",
        "PTT" | "VOICE MESSAGE" => "nota_de_voz",
        "AUD" | "AUDIO" => "audio",
        "STK" => "sticker",
        "DOC" | "DOCUMENT" => "documento",
        _ => "desconocido",
    }
}

pub fn parse_filename(path: &Path) -> Value {
    static ANDROID_RE: OnceLock<Regex> = OnceLock::new();
    static WEB_RE: OnceLock<Regex> = OnceLock::new();
    let android_re = ANDROID_RE
        .get_or_init(|| Regex::new(r"(?i)^(IMG|VID|PTT|AUD|STK|DOC)-(\d{8})-WA(\d{4})\.\w+$").unwrap());
    let web_re = WEB_RE.get_or_init(|| {
        Regex::new(r"(?i)^WhatsApp (Image|Video|Audio|Ptt|Voice Message|Document)\s+(\d{4}-\d{2}-\d{2}) at ([\d\.\: ]+\s*(?:AM|PM)?)").unwrap()
    });

    let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
    if let Some(cap) = android_re.captures(name) {
        let prefix = cap.get(1).unwrap().as_str();
        let raw_date = cap.get(2).unwrap().as_str();
        let seq = cap.get(3).unwrap().as_str();
        let declared_date = NaiveDate::parse_from_str(raw_date, "%Y%m%d")
            .ok()
            .map(|d| d.format("%Y-%m-%d").to_string());
        return json!({
            "coincide": true,
            "variante": "android",
            "tipo_declarado": map_kind(prefix),
            "fecha_en_nombre": declared_date,
            "secuencia": seq,
            "estatus": "declarado (derivado del nombre de archivo; no verificado)",
        });
    }

    if let Some(cap) = web_re.captures(name) {
        let prefix = cap.get(1).unwrap().as_str();
        let raw_date = cap.get(2).unwrap().as_str();
        let declared_date = NaiveDate::parse_from_str(raw_date, "%Y-%m-%d")
            .ok()
            .map(|d| d.format("%Y-%m-%d").to_string());
        return json!({
            "coincide": true,
            "variante": "web_desktop",
            "tipo_declarado": map_kind(prefix),
            "fecha_en_nombre": declared_date,
            "secuencia": null,
            "estatus": "declarado (derivado del nombre de archivo; no verificado)",
        });
    }

    json!({"coincide": false})
}
