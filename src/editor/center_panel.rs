use eframe::egui;
use std::fs;

use crate::docx_export::markdown_to_docx_bytes;
use crate::editor::{markdown_preview, EditorMode, JullEditorApp, ViewLayout};

pub fn render_center_panel(app: &mut JullEditorApp, ui: &mut egui::Ui) {
    // Barra de herramientas editoriales
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut app.layout, ViewLayout::Edit, "Editor Markdown");
        ui.selectable_value(&mut app.layout, ViewLayout::Preview, "Vista Previa");
        ui.selectable_value(&mut app.layout, ViewLayout::Split, "Vista Dividida");
        ui.separator();

        if ui.button("✓ Auditar").clicked() {
            app.recompute_live_audit();
            app.set_toast("Auditoría determinista actualizada.", false);
        }
        if ui
            .add_enabled(!app.busy, egui::Button::new("✦ Reescribir"))
            .clicked()
        {
            app.trigger_assist("reescribir");
        }
        if ui
            .add_enabled(!app.busy, egui::Button::new("↕ Acortar"))
            .clicked()
        {
            app.trigger_assist("acortar");
        }
        if ui
            .add_enabled(!app.busy, egui::Button::new("§ Citar [S#]"))
            .clicked()
        {
            app.trigger_assist("citar");
        }
        if app.mode == EditorMode::BlogAstro
            && ui
                .add_enabled(!app.busy, egui::Button::new("? FAQ"))
                .clicked()
        {
            app.trigger_assist("faq");
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("📄 Exportar .DOCX").clicked() {
                if app.markdown.trim().is_empty() {
                    app.set_toast("No hay contenido para exportar a .docx.", true);
                } else if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Documento Word", &["docx"])
                    .set_file_name("borrador_julleditor.docx")
                    .save_file()
                {
                    let title = match app.mode {
                        EditorMode::BlogAstro => app.blog_form.topic_or_title.as_str(),
                        EditorMode::ForensicReport => "Dictamen Pericial Forense",
                    };
                    match markdown_to_docx_bytes(&app.markdown, title)
                        .and_then(|bytes| Ok(fs::write(&path, bytes)?))
                    {
                        Ok(_) => app.set_toast(format!("DOCX guardado en {}", path.display()), false),
                        Err(e) => app.set_toast(format!("Error exportando DOCX: {e}"), true),
                    }
                }
            }
            if ui.button("💾 Guardar .MD").clicked() {
                if app.markdown.trim().is_empty() {
                    app.set_toast("No hay contenido Markdown para guardar.", true);
                } else if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Markdown", &["md"])
                    .set_file_name(match app.mode {
                        EditorMode::BlogAstro => "articulo-astro.md",
                        EditorMode::ForensicReport => "dictamen-forense.md",
                    })
                    .save_file()
                {
                    match fs::write(&path, &app.markdown) {
                        Ok(_) => app.set_toast(format!("Archivo guardado en {}", path.display()), false),
                        Err(e) => app.set_toast(format!("Error guardando .md: {e}"), true),
                    }
                }
            }
        });
    });

    ui.separator();

    // Vista previa SERP de Google en Modo Blog Astro
    if app.mode == EditorMode::BlogAstro {
        if let Some(sc) = &app.last_scorecard {
            if !sc.serp_title.is_empty() || !sc.serp_description.is_empty() {
                egui::Frame::group(ui.style())
                    .fill(egui::Color32::from_rgb(28, 32, 42))
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new("Vista Previa SERP Google")
                                .small()
                                .color(egui::Color32::GRAY),
                        );
                        ui.label(
                            egui::RichText::new(&sc.serp_url)
                                .small()
                                .color(egui::Color32::from_rgb(120, 200, 140)),
                        );
                        ui.label(
                            egui::RichText::new(&sc.serp_title)
                                .size(16.0)
                                .strong()
                                .color(egui::Color32::from_rgb(138, 180, 248)),
                        );
                        ui.label(
                            egui::RichText::new(&sc.serp_description)
                                .small()
                                .color(egui::Color32::from_rgb(200, 205, 215)),
                        );
                    });
                ui.add_space(6.0);
            }
        }
    }

    match app.layout {
        ViewLayout::Edit => {
            render_markdown_editor(app, ui);
        }
        ViewLayout::Preview => {
            if let Some(pid) = markdown_preview::render_markdown_preview(ui, &app.markdown) {
                app.selected_pid = Some(pid);
                app.right_tab = crate::editor::RightTab::RagInspector;
            }
        }
        ViewLayout::Split => {
            let half = (ui.available_width() / 2.0 - 8.0).max(160.0);
            ui.columns(2, |cols| {
                cols[0].set_min_width(half.min(200.0));
                render_markdown_editor(app, &mut cols[0]);
                if let Some(pid) =
                    markdown_preview::render_markdown_preview(&mut cols[1], &app.markdown)
                {
                    app.selected_pid = Some(pid);
                    app.right_tab = crate::editor::RightTab::RagInspector;
                }
            });
        }
    }
}

fn render_markdown_editor(app: &mut JullEditorApp, ui: &mut egui::Ui) {
    let available = ui.available_size();
    egui::ScrollArea::vertical()
        .id_salt("md_editor_scroll")
        .show(ui, |ui| {
            let edit = egui::TextEdit::multiline(&mut app.markdown)
                .font(egui::TextStyle::Monospace)
                .desired_width(f32::INFINITY)
                .min_size(egui::vec2(available.x - 12.0, (available.y - 12.0).max(360.0)))
                .hint_text(match app.mode {
                    EditorMode::BlogAstro => "Aquí aparecerá el artículo Markdown con frontmatter listo para Astro…",
                    EditorMode::ForensicReport => "Aquí aparecerá el dictamen pericial forense con las 9 secciones reglamentarias…",
                });
            if ui.add(edit).changed() {
                app.recompute_live_audit();
            }
        });
}
