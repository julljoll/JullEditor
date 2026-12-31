use regex::Regex;
use std::io::{Cursor, Write};
use std::sync::OnceLock;
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn extract_frontmatter_title(markdown: &str) -> (String, String) {
    static FM_RE: OnceLock<Regex> = OnceLock::new();
    let re = FM_RE.get_or_init(|| Regex::new(r"(?s)\A---\r?\n(.*?)\r?\n---\r?\n").unwrap());
    if let Some(m) = re.captures(markdown) {
        let fm_block = m.get(1).unwrap().as_str();
        let body = markdown[m.get(0).unwrap().end()..].to_string();
        let mut title = String::new();
        for line in fm_block.lines() {
            if line.to_lowercase().starts_with("title:") {
                if let Some((_, raw)) = line.split_once(':') {
                    title = raw
                        .trim()
                        .trim_matches('"')
                        .trim_matches('\'')
                        .to_string();
                    break;
                }
            }
        }
        (title, body)
    } else {
        (String::new(), markdown.to_string())
    }
}

fn render_runs(text: &str, force_bold: bool, italic_default: bool) -> String {
    static TOK_RE: OnceLock<Regex> = OnceLock::new();
    let re = TOK_RE.get_or_init(|| {
        Regex::new(r"(\[POR COMPLETAR[^\]]*\]|\*\*[^*]+\*\*|`[^`]+`|\*[^*\n]+\*|_[^_\n]+_)").unwrap()
    });

    let mut out = String::new();
    let mut pos = 0;

    let push_plain = |out: &mut String, s: &str, bold: bool, italic: bool| {
        if s.is_empty() {
            return;
        }
        let mut rpr = String::new();
        if bold {
            rpr.push_str("<w:b/>");
        }
        if italic {
            rpr.push_str("<w:i/>");
        }
        let rpr_xml = if rpr.is_empty() {
            String::new()
        } else {
            format!("<w:rPr>{rpr}</w:rPr>")
        };
        out.push_str(&format!(
            "<w:r>{rpr_xml}<w:t xml:space=\"preserve\">{}</w:t></w:r>",
            xml_escape(s)
        ));
    };

    for m in re.find_iter(text) {
        if m.start() > pos {
            push_plain(&mut out, &text[pos..m.start()], force_bold, italic_default);
        }
        let tok = m.as_str();
        if tok.to_uppercase().starts_with("[POR COMPLETAR") {
            out.push_str(&format!(
                "<w:r><w:rPr><w:b/><w:highlight w:val=\"yellow\"/></w:rPr><w:t xml:space=\"preserve\">{}</w:t></w:r>",
                xml_escape(tok)
            ));
        } else if tok.starts_with("**") && tok.ends_with("**") && tok.len() >= 4 {
            push_plain(&mut out, &tok[2..tok.len() - 2], true, italic_default);
        } else if tok.starts_with('`') && tok.ends_with('`') && tok.len() >= 2 {
            out.push_str(&format!(
                "<w:r><w:rPr><w:rFonts w:ascii=\"Consolas\" w:hAnsi=\"Consolas\"/><w:sz w:val=\"19\"/></w:rPr><w:t xml:space=\"preserve\">{}</w:t></w:r>",
                xml_escape(&tok[1..tok.len() - 1])
            ));
        } else if ((tok.starts_with('*') && tok.ends_with('*'))
            || (tok.starts_with('_') && tok.ends_with('_')))
            && tok.len() >= 2
        {
            push_plain(&mut out, &tok[1..tok.len() - 1], force_bold, true);
        } else {
            push_plain(&mut out, tok, force_bold, italic_default);
        }
        pos = m.end();
    }
    if pos < text.len() {
        push_plain(&mut out, &text[pos..], force_bold, italic_default);
    }
    out
}

fn para_xml(text: &str, style: Option<&str>, force_bold: bool, italic: bool) -> String {
    let ppr = style
        .map(|s| format!("<w:pPr><w:pStyle w:val=\"{s}\"/></w:pPr>"))
        .unwrap_or_default();
    format!("<w:p>{ppr}{}</w:p>", render_runs(text, force_bold, italic))
}

fn parse_table_row(line: &str) -> Vec<String> {
    let mut s = line.trim();
    if let Some(rest) = s.strip_prefix('|') {
        s = rest;
    }
    if let Some(rest) = s.strip_suffix('|') {
        s = rest;
    }
    s.split('|').map(|c| c.trim().to_string()).collect()
}

fn is_separator_row(cells: &[String]) -> bool {
    static SEP_RE: OnceLock<Regex> = OnceLock::new();
    let re = SEP_RE.get_or_init(|| Regex::new(r"^:?-{2,}:?$").unwrap());
    !cells.is_empty()
        && cells
            .iter()
            .all(|c| re.is_match(&c.replace(' ', "")))
}

fn render_table(table_lines: &[String]) -> String {
    let rows: Vec<Vec<String>> = table_lines
        .iter()
        .filter(|l| !l.trim().is_empty())
        .map(|l| parse_table_row(l))
        .filter(|r| !is_separator_row(r))
        .collect();
    if rows.is_empty() {
        return String::new();
    }
    let col_count = rows.iter().map(|r| r.len()).max().unwrap_or(1);
    let mut out = String::from(
        "<w:tbl><w:tblPr><w:tblBorders>\
        <w:top w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"999999\"/>\
        <w:left w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"999999\"/>\
        <w:bottom w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"999999\"/>\
        <w:right w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"999999\"/>\
        <w:insideH w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"CCCCCC\"/>\
        <w:insideV w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"CCCCCC\"/>\
        </w:tblBorders></w:tblPr>",
    );
    for (r_idx, row) in rows.iter().enumerate() {
        out.push_str("<w:tr>");
        for c_idx in 0..col_count {
            let val = row.get(c_idx).map(|s| s.as_str()).unwrap_or("");
            out.push_str("<w:tc>");
            out.push_str(&para_xml(val, None, r_idx == 0, false));
            out.push_str("</w:tc>");
        }
        out.push_str("</w:tr>");
    }
    out.push_str("</w:tbl><w:p/>");
    out
}

pub fn markdown_to_docx_bytes(markdown: &str, title: &str) -> anyhow::Result<Vec<u8>> {
    static HEADING_RE: OnceLock<Regex> = OnceLock::new();
    static BULLET_RE: OnceLock<Regex> = OnceLock::new();
    static NUMBERED_RE: OnceLock<Regex> = OnceLock::new();
    static HR_RE: OnceLock<Regex> = OnceLock::new();

    let heading_re = HEADING_RE.get_or_init(|| Regex::new(r"^(#{1,4})\s+(.+?)\s*$").unwrap());
    let bullet_re = BULLET_RE.get_or_init(|| Regex::new(r"^\s*[-*]\s+(.+)$").unwrap());
    let numbered_re = NUMBERED_RE.get_or_init(|| Regex::new(r"^\s*(\d+)\.\s+(.+)$").unwrap());
    let hr_re = HR_RE.get_or_init(|| Regex::new(r"^\s*---+\s*$").unwrap());

    let (fm_title, body) = extract_frontmatter_title(markdown);
    let effective_title = if !title.trim().is_empty() {
        title.trim().to_string()
    } else {
        fm_title.trim().to_string()
    };

    let mut body_xml = String::new();
    if !effective_title.is_empty() && !body.trim_start().starts_with("# ") {
        body_xml.push_str(&para_xml(&effective_title, Some("Heading1"), true, false));
    }

    let lines: Vec<&str> = body.lines().collect();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let stripped = line.trim();
        if stripped.is_empty() {
            i += 1;
            continue;
        }
        if stripped.starts_with('|') {
            let mut table_lines = Vec::new();
            while i < lines.len() && lines[i].trim().starts_with('|') {
                table_lines.push(lines[i].to_string());
                i += 1;
            }
            body_xml.push_str(&render_table(&table_lines));
            continue;
        }
        if hr_re.is_match(stripped) {
            body_xml.push_str(&para_xml("────────────────────────────────────────", None, false, false));
            i += 1;
            continue;
        }
        if let Some(cap) = heading_re.captures(stripped) {
            let level = cap.get(1).unwrap().as_str().len().min(4);
            let htext = cap.get(2).unwrap().as_str();
            let style = format!("Heading{level}");
            body_xml.push_str(&para_xml(htext, Some(&style), true, false));
            i += 1;
            continue;
        }
        if stripped.starts_with('>') {
            let q = stripped.trim_start_matches('>').trim();
            body_xml.push_str(&para_xml(q, None, false, true));
            i += 1;
            continue;
        }
        if let Some(cap) = bullet_re.captures(line) {
            let txt = format!("• {}", cap.get(1).unwrap().as_str());
            body_xml.push_str(&para_xml(&txt, None, false, false));
            i += 1;
            continue;
        }
        if let Some(cap) = numbered_re.captures(line) {
            let txt = format!("{}. {}", cap.get(1).unwrap().as_str(), cap.get(2).unwrap().as_str());
            body_xml.push_str(&para_xml(&txt, None, false, false));
            i += 1;
            continue;
        }
        body_xml.push_str(&para_xml(stripped, None, false, false));
        i += 1;
    }

    let document_xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
        <w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\
        <w:body>{body_xml}<w:sectPr><w:pgMar w:top=\"1368\" w:right=\"1440\" w:bottom=\"1368\" w:left=\"1512\"/></w:sectPr></w:body></w:document>"
    );

    let content_types = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
        <Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
        <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
        <Default Extension=\"xml\" ContentType=\"application/xml\"/>\
        <Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/>\
        <Override PartName=\"/word/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml\"/>\
        </Types>";

    let rels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
        <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
        <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/>\
        </Relationships>";

    let doc_rels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
        <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
        <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/>\
        </Relationships>";

    let styles_xml = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
        <w:styles xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\
        <w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\">\
            <w:name w:val=\"Normal\"/>\
            <w:rPr><w:rFonts w:ascii=\"Calibri\" w:hAnsi=\"Calibri\"/><w:sz w:val=\"22\"/></w:rPr>\
        </w:style>\
        <w:style w:type=\"paragraph\" w:styleId=\"Heading1\">\
            <w:name w:val=\"heading 1\"/><w:basedOn w:val=\"Normal\"/>\
            <w:rPr><w:b/><w:sz w:val=\"32\"/></w:rPr>\
        </w:style>\
        <w:style w:type=\"paragraph\" w:styleId=\"Heading2\">\
            <w:name w:val=\"heading 2\"/><w:basedOn w:val=\"Normal\"/>\
            <w:rPr><w:b/><w:sz w:val=\"26\"/></w:rPr>\
        </w:style>\
        <w:style w:type=\"paragraph\" w:styleId=\"Heading3\">\
            <w:name w:val=\"heading 3\"/><w:basedOn w:val=\"Normal\"/>\
            <w:rPr><w:b/><w:sz w:val=\"24\"/></w:rPr>\
        </w:style>\
        <w:style w:type=\"paragraph\" w:styleId=\"Heading4\">\
            <w:name w:val=\"heading 4\"/><w:basedOn w:val=\"Normal\"/>\
            <w:rPr><w:b/><w:sz w:val=\"22\"/></w:rPr>\
        </w:style>\
        </w:styles>";

    let mut buf = Cursor::new(Vec::new());
    {
        let mut zip = ZipWriter::new(&mut buf);
        let opts = SimpleFileOptions::default();
        zip.start_file("[Content_Types].xml", opts)?;
        zip.write_all(content_types.as_bytes())?;
        zip.start_file("_rels/.rels", opts)?;
        zip.write_all(rels.as_bytes())?;
        zip.start_file("word/_rels/document.xml.rels", opts)?;
        zip.write_all(doc_rels.as_bytes())?;
        zip.start_file("word/styles.xml", opts)?;
        zip.write_all(styles_xml.as_bytes())?;
        zip.start_file("word/document.xml", opts)?;
        zip.write_all(document_xml.as_bytes())?;
        zip.finish()?;
    }
    Ok(buf.into_inner())
}
