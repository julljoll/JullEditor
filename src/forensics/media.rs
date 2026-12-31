use chrono::{DateTime, Utc};
use exif::{In, Reader as ExifReader, Tag};
use image::GenericImageView;
use regex::Regex;
use serde_json::{json, Map, Value};
use std::fs::{self, File};
use std::io::{BufReader, Read};
use std::path::Path;
use std::process::Command;
use std::sync::OnceLock;

use crate::forensics::hashing::hash_file;
use crate::forensics::whatsapp::parse_filename;

const AUDIO_EXT: &[&str] = &[
    ".opus", ".ogg", ".oga", ".m4a", ".mp3", ".wav", ".aac", ".amr", ".flac", ".3gp",
];
const IMAGE_EXT: &[&str] = &[
    ".jpg", ".jpeg", ".png", ".webp", ".heic", ".heif", ".gif", ".bmp", ".tif", ".tiff",
];

const PHONE_SCREENS: &[(u32, u32)] = &[
    (750, 1334),
    (828, 1792),
    (1080, 1920),
    (1080, 2160),
    (1080, 2220),
    (1080, 2340),
    (1080, 2400),
    (1170, 2532),
    (1179, 2556),
    (1242, 2688),
    (1284, 2778),
    (1290, 2796),
    (1440, 2960),
    (1440, 3040),
    (1440, 3120),
    (1440, 3200),
    (720, 1280),
    (720, 1520),
    (720, 1600),
];

fn ext_family(ext: &str) -> Option<&'static str> {
    match ext {
        ".jpg" | ".jpeg" => Some("jpeg"),
        ".png" => Some("png"),
        ".gif" => Some("gif"),
        ".opus" | ".ogg" | ".oga" => Some("ogg"),
        ".mp3" => Some("mp3"),
        ".flac" => Some("flac"),
        ".amr" => Some("amr"),
        ".webp" => Some("webp"),
        ".wav" => Some("wav"),
        ".m4a" | ".mp4" | ".3gp" | ".heic" | ".heif" => Some("mp4"),
        _ => None,
    }
}

pub fn signature_family(path: &Path) -> Option<&'static str> {
    let mut file = File::open(path).ok()?;
    let mut head = [0u8; 16];
    let n = file.read(&mut head).ok()?;
    let h = &head[..n];

    if h.starts_with(b"\xff\xd8\xff") {
        return Some("jpeg");
    }
    if h.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some("png");
    }
    if h.starts_with(b"GIF8") {
        return Some("gif");
    }
    if h.starts_with(b"OggS") {
        return Some("ogg");
    }
    if h.starts_with(b"ID3") {
        return Some("mp3");
    }
    if h.starts_with(b"fLaC") {
        return Some("flac");
    }
    if h.starts_with(b"#!AMR") {
        return Some("amr");
    }
    if h.len() >= 12 && &h[0..4] == b"RIFF" && &h[8..12] == b"WEBP" {
        return Some("webp");
    }
    if h.len() >= 12 && &h[0..4] == b"RIFF" && &h[8..12] == b"WAVE" {
        return Some("wav");
    }
    if h.len() >= 8 && &h[4..8] == b"ftyp" {
        return Some("mp4");
    }
    None
}

pub fn classify(path: &Path) -> &'static str {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| format!(".{}", s.to_lowercase()))
        .unwrap_or_default();
    if AUDIO_EXT.contains(&ext.as_str()) {
        return "audio";
    }
    if IMAGE_EXT.contains(&ext.as_str()) {
        return "imagen";
    }
    match signature_family(path) {
        Some("jpeg" | "png" | "gif" | "webp") => "imagen",
        Some("ogg" | "mp3" | "flac" | "amr" | "wav") => "audio",
        _ => "desconocido",
    }
}

pub fn basic_facts(path: &Path) -> anyhow::Result<Map<String, Value>> {
    let meta = fs::metadata(path)?;
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("archivo")
        .to_string();
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| format!(".{}", s.to_lowercase()))
        .unwrap_or_default();

    let ef = ext_family(&ext);
    let sf = signature_family(path);
    let ext_matches = match (ef, sf) {
        (Some(a), Some(b)) => Some(a == b),
        _ => None,
    };

    let modified_utc = meta
        .modified()
        .ok()
        .map(|t| {
            let dt: DateTime<Utc> = t.into();
            dt.to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
        })
        .unwrap_or_else(|| "desconocido".to_string());

    let mut map = Map::new();
    map.insert("nombre".into(), json!(name));
    map.insert("extension".into(), json!(ext));
    map.insert("tamano_bytes".into(), json!(meta.len()));
    map.insert("hash".into(), hash_file(path)?);
    map.insert(
        "sistema_de_archivos".into(),
        json!({
            "modificado_utc": modified_utc,
            "nota": "Marcas de tiempo del sistema de archivos de la copia analizada; no son fecha de creación del contenido.",
        }),
    );
    map.insert(
        "firma_de_archivo".into(),
        json!(sf.unwrap_or("no reconocida")),
    );
    map.insert("extension_coincide_con_firma".into(), json!(ext_matches));
    map.insert("whatsapp_nombre".into(), parse_filename(path));
    Ok(map)
}

pub fn ffprobe_facts(path: &Path) -> Value {
    let output = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-print_format",
            "json",
            "-show_format",
            "-show_streams",
        ])
        .arg(path)
        .output();

    let Ok(out) = output else {
        return json!({
            "disponible": false,
            "motivo": "ffprobe no está instalado (instala FFmpeg)."
        });
    };
    if !out.status.success() && out.stdout.is_empty() {
        return json!({
            "disponible": true,
            "error": "ffprobe falló al inspeccionar el archivo"
        });
    }
    let Ok(data) = serde_json::from_slice::<Value>(&out.stdout) else {
        return json!({
            "disponible": true,
            "error": "Salida inválida de ffprobe"
        });
    };

    let fmt = &data["format"];
    let empty_vec = Vec::new();
    let streams = data["streams"].as_array().unwrap_or(&empty_vec);
    let audio = streams
        .iter()
        .find(|s| s["codec_type"].as_str() == Some("audio"))
        .cloned()
        .unwrap_or(Value::Null);

    let duracion_s = fmt["duration"].as_str().and_then(|s| s.parse::<f64>().ok());
    let bitrate_bps = fmt["bit_rate"].as_str().and_then(|s| s.parse::<u64>().ok());
    let sample_rate = audio["sample_rate"]
        .as_str()
        .and_then(|s| s.parse::<u64>().ok());

    json!({
        "disponible": true,
        "herramienta": "ffprobe",
        "contenedor": fmt["format_name"],
        "duracion_s": duracion_s,
        "bitrate_bps": bitrate_bps,
        "codec": audio["codec_name"],
        "frecuencia_muestreo_hz": sample_rate,
        "canales": audio["channels"],
        "etiquetas_contenedor": fmt["tags"].is_object().then(|| fmt["tags"].clone()).unwrap_or_else(|| json!({})),
        "etiquetas_flujo": audio["tags"].is_object().then(|| audio["tags"].clone()).unwrap_or_else(|| json!({})),
        "n_flujos": streams.len(),
    })
}

pub fn image_facts(path: &Path) -> Value {
    let format = image::ImageFormat::from_path(path)
        .ok()
        .map(|f| format!("{f:?}").to_uppercase());
    let img = match image::open(path) {
        Ok(i) => i,
        Err(e) => {
            return json!({
                "disponible": true,
                "error": format!("No se pudo abrir como imagen ({e}).")
            });
        }
    };

    let (w, h) = img.dimensions();
    let color = format!("{:?}", img.color());

    let mut exif_map = Map::new();
    let mut tiene_exif = false;
    let mut gps_presente = false;

    if let Ok(file) = File::open(path) {
        let mut reader = BufReader::new(file);
        if let Ok(exif_data) = ExifReader::new().read_from_container(&mut reader) {
            tiene_exif = true;
            for f in exif_data.fields() {
                if f.ifd_num == In::PRIMARY || f.ifd_num == In::THUMBNAIL {
                    let val = f.display_value().with_unit(&exif_data).to_string();
                    match f.tag {
                        Tag::Make => {
                            exif_map.insert("fabricante".into(), json!(val));
                        }
                        Tag::Model => {
                            exif_map.insert("modelo".into(), json!(val));
                        }
                        Tag::Software => {
                            exif_map.insert("software".into(), json!(val));
                        }
                        Tag::DateTime => {
                            exif_map.insert("fecha_modificacion_exif".into(), json!(val));
                        }
                        Tag::DateTimeOriginal => {
                            exif_map.insert("fecha_captura_exif".into(), json!(val));
                        }
                        Tag::DateTimeDigitized => {
                            exif_map.insert("fecha_digitalizacion_exif".into(), json!(val));
                        }
                        Tag::Orientation => {
                            exif_map.insert("orientacion".into(), json!(val));
                        }
                        Tag::LensModel => {
                            exif_map.insert("objetivo".into(), json!(val));
                        }
                        Tag::ExposureTime => {
                            exif_map.insert("exposicion".into(), json!(val));
                        }
                        Tag::FNumber => {
                            exif_map.insert("apertura".into(), json!(val));
                        }
                        Tag::PhotographicSensitivity => {
                            exif_map.insert("iso".into(), json!(val));
                        }
                        Tag::GPSLatitude | Tag::GPSLongitude | Tag::GPSAltitude => {
                            gps_presente = true;
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    json!({
        "disponible": true,
        "herramienta": "rust-image + kamadak-exif",
        "formato": format,
        "modo_color": color,
        "ancho_px": w,
        "alto_px": h,
        "tiene_exif": tiene_exif,
        "exif_seleccionado": exif_map,
        "gps_presente": gps_presente,
        "n_cuadros": 1
    })
}

pub fn screenshot_indicators(path: &Path, img_facts: &Value) -> Value {
    static SCREENSHOT_NAMES: OnceLock<Regex> = OnceLock::new();
    let re = SCREENSHOT_NAMES.get_or_init(|| {
        Regex::new(r"(?i)(^screenshot[_\- ]|captura de pantalla|^pantallazo|screen ?shot|^scr?_?\d{8})").unwrap()
    });

    let mut indicators = Vec::new();
    let mut against = Vec::new();

    let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
    if re.is_match(name) {
        indicators.push("El nombre del archivo sigue un patrón habitual de capturas de pantalla.".to_string());
    }

    if img_facts["disponible"].as_bool() == Some(true) && img_facts["error"].is_null() {
        let w = img_facts["ancho_px"].as_u64().unwrap_or(0) as u32;
        let h = img_facts["alto_px"].as_u64().unwrap_or(0) as u32;
        if PHONE_SCREENS.contains(&(w, h)) || PHONE_SCREENS.contains(&(h, w)) {
            indicators.push(format!(
                "Dimensiones {w}×{h} px coinciden con una resolución de pantalla de teléfono frecuente."
            ));
        }
        if img_facts["formato"].as_str() == Some("PNG") {
            indicators.push("Formato PNG sin pérdida, habitual en capturas del sistema.".to_string());
        }
        let exif = &img_facts["exif_seleccionado"];
        if !exif["fabricante"].is_null() || !exif["modelo"].is_null() {
            against.push(
                "Contiene fabricante/modelo de cámara en EXIF, propio de una fotografía."
                    .to_string(),
            );
        }
        if img_facts["gps_presente"].as_bool() == Some(true) {
            against.push(
                "Contiene coordenadas GPS en EXIF, propio de una fotografía.".to_string(),
            );
        }
        if exif.as_object().map(|m| m.is_empty()).unwrap_or(true) {
            indicators.push("No contiene datos de cámara en EXIF.".to_string());
        }
    }

    let verdict = if indicators.len() >= 2 && against.is_empty() {
        "compatible con captura de pantalla"
    } else if !against.is_empty() {
        "compatible con fotografía de cámara"
    } else {
        "indeterminado"
    };

    json!({
        "indicios_a_favor": indicators,
        "indicios_en_contra": against,
        "valoracion": verdict,
        "nota": "Valoración orientativa por reglas fijas; no sustituye el examen del perito."
    })
}

pub fn analyze(path: &Path, kind: &str) -> anyhow::Result<Value> {
    if !path.is_file() {
        anyhow::bail!("No existe el archivo: {}", path.display());
    }
    let detected = classify(path);
    let mut facts = basic_facts(path)?;
    facts.insert("tipo_detectado".into(), json!(detected));

    if detected == "audio" {
        facts.insert("audio".into(), ffprobe_facts(path));
    } else if detected == "imagen" {
        let im = image_facts(path);
        let cap = screenshot_indicators(path, &im);
        facts.insert("imagen".into(), im);
        facts.insert("captura_de_pantalla".into(), cap);
    }

    let wa_match = facts["whatsapp_nombre"]["coincide"].as_bool() == Some(true);
    let modalidad = if kind == "auto" {
        if wa_match {
            match detected {
                "audio" => "whatsapp_audio",
                "imagen" => "whatsapp_imagen",
                _ => "whatsapp_archivo",
            }
        } else if detected == "imagen"
            && facts["captura_de_pantalla"]["valoracion"]
                .as_str()
                .unwrap_or("")
                .starts_with("compatible con captura")
        {
            "captura"
        } else if detected == "imagen" {
            "imagen_camara"
        } else {
            detected
        }
    } else {
        kind
    };
    facts.insert("modalidad".into(), json!(modalidad));
    Ok(Value::Object(facts))
}
