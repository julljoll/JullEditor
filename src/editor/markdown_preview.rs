use eframe::egui;
use regex::Regex;
use std::sync::OnceLock;

/// Renderiza Markdown en egui con botones interactivos `[S#]` y resaltado amarillo para `[POR COMPLETAR...]`.
/// Devuelve `Some("S1")` si el usuario hizo clic en una cita.
pub fn render_markdown_preview(ui: &mut egui::Ui, markdown: &str) -> Option<String> {
    static TOKEN_RE: OnceLock<Regex> = OnceLock::new();
    let tok_re = TOKEN_RE.get_or_init(|| {
        Regex::new(r"(\[S\d+\]|\[POR COMPLETAR[^\]]*\])").unwrap()
    });

    let mut clicked_pid = None;
    egui::ScrollArea::vertical()
        .id_salt("md_preview_scroll")
        .show(ui, |ui| {
            if markdown.trim().is_empty() {
                ui.label(
                    egui::RichText::new("La vista previa aparecerá aquí.")
                        .italics()
                        .color(egui::Color32::GRAY),
                );
                return;
            }

            let mut in_frontmatter = false;
            let mut fm_done = false;
            for (i, line) in markdown.lines().enumerate() {
                let trimmed = line.trim();
                if i == 0 && trimmed == "---" {
                    in_frontmatter = true;
                    ui.label(
                        egui::RichText::new("Frontmatter Astro YAML")
                            .small()
                            .strong()
                            .color(egui::Color32::from_rgb(130, 180, 255)),
                    );
                    continue;
                }
                if in_frontmatter && !fm_done {
                    if trimmed == "---" {
                        fm_done = true;
                        ui.separator();
                    } else {
                        ui.label(
                            egui::RichText::new(line)
                                .monospace()
                                .small()
                                .color(egui::Color32::from_rgb(180, 195, 215)),
                        );
                    }
                    continue;
                }

                if trimmed.is_empty() {
                    ui.add_space(4.0);
                    continue;
                }
                if trimmed == "---" {
                    ui.separator();
                    continue;
                }
                if let Some(h1) = trimmed.strip_prefix("# ") {
                    ui.label(egui::RichText::new(h1).size(20.0).strong());
                    ui.add_space(4.0);
                    continue;
                }
                if let Some(h2) = trimmed.strip_prefix("## ") {
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(h2)
                            .size(16.0)
                            .strong()
                            .color(egui::Color32::from_rgb(140, 195, 255)),
                    );
                    continue;
                }
                if let Some(h3) = trimmed.strip_prefix("### ") {
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new(h3).size(14.0).strong());
                    continue;
                }
                if let Some(quote) = trimmed.strip_prefix("> ") {
                    egui::Frame::group(ui.style())
                        .fill(egui::Color32::from_rgb(45, 40, 25))
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new(quote)
                                    .italics()
                                    .color(egui::Color32::from_rgb(245, 220, 140)),
                            );
                        });
                    continue;
                }

                // Línea normal con tokens interactivos [S#] y [POR COMPLETAR]
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    let mut pos = 0;
                    for m in tok_re.find_iter(line) {
                        if m.start() > pos {
                            ui.label(&line[pos..m.start()]);
                        }
                        let tok = m.as_str();
                        if tok.starts_with("[S") {
                            let pid = tok.trim_matches(|c| c == '[' || c == ']').to_string();
                            let btn = egui::Button::new(
                                egui::RichText::new(tok)
                                    .small()
                                    .strong()
                                    .color(egui::Color32::from_rgb(160, 220, 255)),
                            )
                            .fill(egui::Color32::from_rgb(30, 60, 95));
                            if ui.add(btn).clicked() {
                                clicked_pid = Some(pid);
                            }
                        } else {
                            ui.label(
                                egui::RichText::new(tok)
                                    .strong()
                                    .background_color(egui::Color32::from_rgb(110, 88, 15))
                                    .color(egui::Color32::from_rgb(255, 238, 150)),
                            );
                        }
                        pos = m.end();
                    }
                    if pos < line.len() {
                        ui.label(&line[pos..]);
                    }
                });
            }
        });

    clicked_pid
}
