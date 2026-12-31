use eframe::egui;

use crate::editor::{BlogInputKind, EditorMode, JullEditorApp};
use crate::modes::blog::AstroSchemaProfile;
use crate::modes::forensic::MateriaForense;

pub fn render_left_panel(app: &mut JullEditorApp, ui: &mut egui::Ui) {
    egui::ScrollArea::vertical().show(ui, |ui| match app.mode {
        EditorMode::BlogAstro => render_blog_form(app, ui),
        EditorMode::ForensicReport => render_forensic_form(app, ui),
    });
}

fn char_counter_color(len: usize, ideal_min: usize, ideal_max: usize) -> egui::Color32 {
    if len == 0 {
        egui::Color32::GRAY
    } else if (ideal_min..=ideal_max).contains(&len) {
        egui::Color32::from_rgb(80, 210, 120)
    } else if len <= ideal_max + 15 {
        egui::Color32::from_rgb(240, 190, 70)
    } else {
        egui::Color32::from_rgb(245, 100, 95)
    }
}

fn render_blog_form(app: &mut JullEditorApp, ui: &mut egui::Ui) {
    ui.heading("Blog SEO → Astro");
    ui.label(
        egui::RichText::new("Redacción editorial con marco anti-alucinación IBM Granite.")
            .small()
            .color(egui::Color32::GRAY),
    );
    ui.separator();

    ui.label("Perfil de esquema Astro:");
    egui::ComboBox::from_id_salt("astro_profile")
        .selected_text(app.blog_form.profile.label())
        .width(ui.available_width())
        .show_ui(ui, |ui| {
            for &prof in AstroSchemaProfile::all() {
                ui.selectable_value(&mut app.blog_form.profile, prof, prof.label());
            }
        });

    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.selectable_value(
            &mut app.blog_form.input_kind,
            BlogInputKind::TopicWithRag,
            "Tema + RAG Local",
        );
        ui.selectable_value(
            &mut app.blog_form.input_kind,
            BlogInputKind::UrlOrSource,
            "Reescribir URL/Fuente",
        );
    });
    ui.add_space(6.0);

    let title_len = app.blog_form.topic_or_title.chars().count();
    ui.horizontal(|ui| {
        ui.label("Título SEO / Tema:");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                egui::RichText::new(format!("{title_len}/60"))
                    .small()
                    .color(char_counter_color(title_len, 50, 60)),
            );
        });
    });
    if ui
        .text_edit_singleline(&mut app.blog_form.topic_or_title)
        .changed()
    {
        app.recompute_live_audit();
    }

    let desc_len = app.blog_form.meta_description.chars().count();
    ui.horizontal(|ui| {
        ui.label("Meta descripción:");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                egui::RichText::new(format!("{desc_len}/160"))
                    .small()
                    .color(char_counter_color(desc_len, 145, 160)),
            );
        });
    });
    if ui
        .add(
            egui::TextEdit::multiline(&mut app.blog_form.meta_description)
                .desired_rows(2)
                .desired_width(f32::INFINITY),
        )
        .changed()
    {
        app.recompute_live_audit();
    }

    ui.label("Palabra clave principal:");
    if ui
        .text_edit_singleline(&mut app.blog_form.primary_keyword)
        .changed()
    {
        app.recompute_live_audit();
    }

    ui.label("Secundarias (separadas por coma):");
    ui.text_edit_singleline(&mut app.blog_form.secondary_keywords);

    if app.blog_form.input_kind == BlogInputKind::UrlOrSource {
        ui.label("URL pública fuente (anti-SSRF):");
        ui.text_edit_singleline(&mut app.blog_form.source_url);
    }

    ui.label("Texto fuente / Brief técnico:");
    ui.add(
        egui::TextEdit::multiline(&mut app.blog_form.source_text)
            .desired_rows(5)
            .desired_width(f32::INFINITY)
            .hint_text("Pega el artículo fuente o los puntos clave que deseas desarrollar…"),
    );

    ui.horizontal(|ui| {
        ui.label("Autor:");
        ui.text_edit_singleline(&mut app.blog_form.author);
    });
    ui.horizontal(|ui| {
        ui.label("Dominio base:");
        ui.text_edit_singleline(&mut app.blog_form.base_domain);
    });
    ui.add(
        egui::Slider::new(&mut app.blog_form.target_words, 300..=3000)
            .text("Palabras objetivo"),
    );
    ui.checkbox(
        &mut app.blog_form.use_agent,
        "Ampliar búsqueda normativa (agente investigador)",
    );

    ui.add_space(10.0);
    let btn = egui::Button::new(
        egui::RichText::new("✦ Generar Artículo Astro (IBM Granite)")
            .strong()
            .color(egui::Color32::WHITE),
    )
    .fill(egui::Color32::from_rgb(38, 108, 210))
    .min_size(egui::vec2(ui.available_width(), 36.0));
    if ui.add_enabled(!app.busy, btn).clicked() {
        app.trigger_generate_blog();
    }
}

fn render_forensic_form(app: &mut JullEditorApp, ui: &mut egui::Ui) {
    ui.heading("Dictamen Forense");
    ui.label(
        egui::RichText::new("Informática forense y jurídica · Hechos medidos en Rust + IBM Granite.")
            .small()
            .color(egui::Color32::GRAY),
    );
    ui.separator();

    ui.label("Materia pericial:");
    egui::ComboBox::from_id_salt("forensic_materia")
        .selected_text(app.forensic_form.materia.label())
        .width(ui.available_width())
        .show_ui(ui, |ui| {
            for &m in MateriaForense::all() {
                ui.selectable_value(&mut app.forensic_form.materia, m, m.label());
            }
        });

    ui.add_space(6.0);
    if ui
        .add(egui::Button::new("+ Agregar Evidencia Digital (Hash/EXIF/Magic)"))
        .clicked()
    {
        if let Some(files) = rfd::FileDialog::new().pick_files() {
            app.add_forensic_files(files);
        }
    }

    let mut remove_idx = None;
    for (idx, fact) in app.forensic_form.evidence_facts.iter().enumerate() {
        egui::Frame::group(ui.style()).show(ui, |ui| {
            let name = fact["nombre"].as_str().unwrap_or("archivo");
            let sig = fact["firma_de_archivo"].as_str().unwrap_or("?");
            let sha = fact["hash"]["sha256"].as_str().unwrap_or("");
            let short_sha: String = sha.chars().take(20).collect();
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(name).strong().small());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("✖").clicked() {
                        remove_idx = Some(idx);
                    }
                    if ui.small_button("Copiar SHA-256").clicked() {
                        ui.output_mut(|o| o.copied_text = sha.to_string());
                    }
                });
            });
            ui.label(
                egui::RichText::new(format!("Firma: {sig} · SHA-256: {short_sha}…"))
                    .small()
                    .color(egui::Color32::LIGHT_GRAY),
            );
        });
    }
    if let Some(i) = remove_idx {
        app.forensic_form.evidence_paths.remove(i);
        app.forensic_form.evidence_facts.remove(i);
        app.recompute_live_audit();
    }

    ui.add_space(6.0);
    ui.label("Expediente / Referencia:");
    ui.text_edit_singleline(&mut app.forensic_form.expediente);
    ui.label("Autoridad / Solicitante:");
    ui.text_edit_singleline(&mut app.forensic_form.solicitante);
    ui.label("Tribunal / Fiscalía:");
    ui.text_edit_singleline(&mut app.forensic_form.tribunal_fiscalia);
    ui.label("Objeto de la pericia (puntos periciales):");
    ui.add(
        egui::TextEdit::multiline(&mut app.forensic_form.objeto)
            .desired_rows(2)
            .desired_width(f32::INFINITY),
    );
    ui.label("Perito responsable:");
    ui.text_edit_singleline(&mut app.forensic_form.perito_nombre);
    ui.horizontal(|ui| {
        ui.label("Credenciales:");
        ui.text_edit_singleline(&mut app.forensic_form.perito_credenciales);
    });
    ui.horizontal(|ui| {
        ui.label("Registro / Colegio:");
        ui.text_edit_singleline(&mut app.forensic_form.perito_registro);
    });
    ui.horizontal(|ui| {
        ui.label("Ciudad:");
        ui.text_edit_singleline(&mut app.forensic_form.ciudad);
    });
    ui.label("Hallazgos adicionales del perito (1 por línea):");
    ui.add(
        egui::TextEdit::multiline(&mut app.forensic_form.hallazgos_text)
            .desired_rows(3)
            .desired_width(f32::INFINITY),
    );
    ui.label("Herramientas declaradas (1 por línea):");
    ui.add(
        egui::TextEdit::multiline(&mut app.forensic_form.herramientas_text)
            .desired_rows(2)
            .desired_width(f32::INFINITY),
    );
    ui.checkbox(
        &mut app.forensic_form.use_agent,
        "Ampliar búsqueda normativa (agente investigador)",
    );

    ui.add_space(10.0);
    let btn = egui::Button::new(
        egui::RichText::new("⚖ Generar Dictamen Forense (IBM Granite)")
            .strong()
            .color(egui::Color32::WHITE),
    )
    .fill(egui::Color32::from_rgb(35, 130, 95))
    .min_size(egui::vec2(ui.available_width(), 36.0));
    if ui.add_enabled(!app.busy, btn).clicked() {
        app.trigger_generate_forensic();
    }
}
