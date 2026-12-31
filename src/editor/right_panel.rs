use eframe::egui;

use crate::editor::{EditorMode, JullEditorApp, RightTab};

pub fn render_right_panel(app: &mut JullEditorApp, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.selectable_value(&mut app.right_tab, RightTab::Audit, "🛡 Auditoría");
        ui.selectable_value(&mut app.right_tab, RightTab::RagInspector, "📚 RAG [S#]");
    });
    ui.separator();

    egui::ScrollArea::vertical().show(ui, |ui| match app.right_tab {
        RightTab::Audit => render_audit_tab(app, ui),
        RightTab::RagInspector => render_rag_tab(app, ui),
    });
}

fn render_audit_tab(app: &mut JullEditorApp, ui: &mut egui::Ui) {
    if app.mode == EditorMode::BlogAstro {
        if let Some(sc) = &app.last_scorecard {
            let score_col = if sc.score >= 80 {
                egui::Color32::from_rgb(80, 215, 125)
            } else if sc.score >= 55 {
                egui::Color32::from_rgb(245, 190, 70)
            } else {
                egui::Color32::from_rgb(245, 100, 95)
            };
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("SEO Scorecard").strong().size(15.0));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(format!("{}/100", sc.score))
                            .strong()
                            .size(20.0)
                            .color(score_col),
                    );
                });
            });
            ui.add(egui::ProgressBar::new(sc.score as f32 / 100.0).fill(score_col));
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(format!(
                    "{} palabras · {} min lectura · KW {}% · Similitud fuente {:.1}%",
                    sc.audit.palabras,
                    sc.audit.tiempo_lectura_min,
                    sc.audit.densidad_kw_pct,
                    sc.audit.copied_ratio * 100.0
                ))
                .small()
                .color(egui::Color32::LIGHT_GRAY),
            );
            ui.separator();

            for chk in &sc.checks {
                let (icon, col) = if chk.passed {
                    ("✔", egui::Color32::from_rgb(80, 215, 125))
                } else if chk.severity == "error" {
                    ("✖", egui::Color32::from_rgb(245, 100, 95))
                } else {
                    ("▲", egui::Color32::from_rgb(245, 190, 70))
                };
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(icon).color(col).strong());
                    ui.label(egui::RichText::new(&chk.label).small().strong());
                });
                ui.label(
                    egui::RichText::new(format!("   {}", chk.detail))
                        .small()
                        .color(egui::Color32::GRAY),
                );
            }
            ui.separator();
        } else {
            ui.label("Pulsa 'Auditar' o genera un artículo para ver el Scorecard SEO 0-100.");
        }
    } else {
        ui.heading("Trazabilidad Pericial");
        ui.label(
            egui::RichText::new(format!(
                "Evidencias medidas en Rust: {}\nCampos [POR COMPLETAR]: {}",
                app.forensic_form.evidence_facts.len(),
                app.pending_todos_count
            ))
            .small(),
        );
        ui.separator();
    }

    ui.label(egui::RichText::new("Verificador Anti-Alucinación").strong());
    if app.issues.is_empty() {
        ui.label(
            egui::RichText::new("✔ Sin errores de citas, artículos, hashes ni lenguaje prohibido.")
                .color(egui::Color32::from_rgb(80, 215, 125))
                .small(),
        );
    } else {
        for iss in &app.issues {
            let col = if iss.severity == "error" {
                egui::Color32::from_rgb(245, 100, 95)
            } else {
                egui::Color32::from_rgb(245, 190, 70)
            };
            ui.label(egui::RichText::new(iss.to_string()).small().color(col));
        }
    }

    if !app.notes.is_empty() {
        ui.separator();
        ui.label(egui::RichText::new("Notas del sistema:").small().strong());
        for n in &app.notes {
            ui.label(egui::RichText::new(format!("• {n}")).small().color(egui::Color32::GRAY));
        }
    }
}

fn render_rag_tab(app: &mut JullEditorApp, ui: &mut egui::Ui) {
    ui.label(egui::RichText::new("Buscador Corpus Docling Local").strong());
    ui.horizontal(|ui| {
        let resp = ui.add(
            egui::TextEdit::singleline(&mut app.rag_query)
                .desired_width(ui.available_width() - 70.0)
                .hint_text("Ej.: ISO 27037, cadena de custodia…"),
        );
        if ui.button("Buscar").clicked()
            || (resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
        {
            app.trigger_rag_search();
        }
    });
    ui.label(
        egui::RichText::new(format!("Motor activo: {}", app.rag_backend))
            .small()
            .color(egui::Color32::GRAY),
    );
    ui.separator();

    let mut insert_pid = None;
    if !app.passages.is_empty() {
        ui.label(egui::RichText::new("Pasajes citables del borrador:").strong().small());
        for p in &app.passages {
            let selected = app.selected_pid.as_deref() == Some(p.pid.as_str());
            egui::Frame::group(ui.style())
                .fill(if selected {
                    egui::Color32::from_rgb(35, 55, 85)
                } else {
                    egui::Color32::from_rgb(28, 32, 42)
                })
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let tag = format!("[{}] {}", p.pid, p.meta.kind);
                        if ui.selectable_label(selected, tag).clicked() {
                            app.selected_pid = Some(p.pid.clone());
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Insertar").clicked() {
                                insert_pid = Some(p.pid.clone());
                            }
                        });
                    });
                    ui.label(egui::RichText::new(p.cite()).small().strong());
                    let preview: String = p.text.chars().take(if selected { 1200 } else { 180 }).collect();
                    ui.label(
                        egui::RichText::new(preview)
                            .small()
                            .color(egui::Color32::LIGHT_GRAY),
                    );
                });
        }
    }

    if let Some(pid) = insert_pid {
        app.markdown.push_str(&format!(" [{pid}]"));
        app.recompute_live_audit();
        app.set_toast(format!("Referencia [{pid}] insertada."), false);
    }

    if !app.rag_results.is_empty() {
        ui.separator();
        ui.label(egui::RichText::new("Resultados de búsqueda directa:").strong().small());
        for p in &app.rag_results {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.label(
                    egui::RichText::new(format!("[{}] {} ({:.2})", p.pid, p.cite(), p.score))
                        .small()
                        .strong(),
                );
                let preview: String = p.text.chars().take(240).collect();
                ui.label(
                    egui::RichText::new(preview)
                        .small()
                        .color(egui::Color32::LIGHT_GRAY),
                );
            });
        }
    }
}
