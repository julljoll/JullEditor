// JullEditor v5 — Lógica de interfaz de operador jurídico, forense y editorial (sin dependencias externas)

const state = {
  docs: {
    civil: { markdown: "", title: "Borrador_Civil", passages: [] },
    forense: { markdown: "", title: "Informe_Forense", passages: [] },
    blog: { markdown: "", title: "Articulo_Astro", passages: [] },
    history: { markdown: "", title: "Documento_Historial", passages: [] },
  },
};

function $(id) {
  return document.getElementById(id);
}

function escapeHtml(str) {
  return String(str ?? "")
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

let toastTimer = null;
function showToast(msg) {
  const el = $("toast");
  el.textContent = msg;
  el.classList.remove("hidden");
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => el.classList.add("hidden"), 3200);
}

async function copyText(text, label = "Copiado al portapapeles") {
  try {
    await navigator.clipboard.writeText(text);
    showToast(label);
  } catch {
    showToast("No se pudo copiar automáticamente");
  }
}

// ---------- Renderizador seguro de Markdown con chips [S#] y [POR COMPLETAR] ----------
function formatInline(escaped) {
  return escaped
    .replace(/\[POR COMPLETAR[^\]]*\]/gi, (m) => `<span class="todo-tag">${m}</span>`)
    .replace(/\[(S\d+)\]/g, (_, pid) => `<button type="button" class="cite-chip" data-pid="${pid}" title="Ver pasaje recuperado ${pid}">[${pid}]</button>`)
    .replace(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>")
    .replace(/`([^`]+)`/g, "<code>$1</code>")
    .replace(/\[([^\]]+)\]\((https?:\/\/[^\s)]+)\)/g, '<a href="$2" target="_blank" rel="noopener noreferrer">$1</a>');
}

function renderMarkdownSafe(md) {
  if (!md) return '<p class="muted">Sin contenido.</p>';
  let body = String(md);
  let frontmatterHtml = "";

  const fmMatch = body.match(/^---\n([\s\S]*?)\n---\n/);
  if (fmMatch) {
    frontmatterHtml = `<pre class="frontmatter-box">---&#10;${escapeHtml(fmMatch[1])}&#10;---</pre>`;
    body = body.slice(fmMatch[0].length);
  }

  const lines = body.split(/\r?\n/);
  const html = [frontmatterHtml];
  let i = 0;

  while (i < lines.length) {
    const raw = lines[i];
    const trimmed = raw.trim();

    if (!trimmed) {
      i++;
      continue;
    }

    // Tabla pipe
    if (trimmed.startsWith("|") && trimmed.slice(1).includes("|")) {
      const tLines = [];
      while (i < lines.length && lines[i].trim().startsWith("|")) {
        tLines.push(lines[i].trim());
        i++;
      }
      const rows = tLines
        .map((l) => l.replace(/^\|/, "").replace(/\|$/, "").split("|").map((c) => c.trim()))
        .filter((cells) => !cells.every((c) => /^:?-{2,}:?$/.test(c.replace(/\s+/g, ""))));
      if (rows.length) {
        let tbl = "<table><thead><tr>";
        rows[0].forEach((h) => { tbl += `<th>${formatInline(escapeHtml(h))}</th>`; });
        tbl += "</tr></thead><tbody>";
        rows.slice(1).forEach((r) => {
          tbl += "<tr>";
          r.forEach((c) => { tbl += `<td>${formatInline(escapeHtml(c))}</td>`; });
          tbl += "</tr>";
        });
        tbl += "</tbody></table>";
        html.push(tbl);
      }
      continue;
    }

    if (/^---+$/.test(trimmed)) {
      html.push("<hr />");
      i++;
      continue;
    }

    const hMatch = trimmed.match(/^(#{1,4})\s+(.+)$/);
    if (hMatch) {
      const lvl = hMatch[1].length;
      html.push(`<h${lvl}>${formatInline(escapeHtml(hMatch[2]))}</h${lvl}>`);
      i++;
      continue;
    }

    if (trimmed.startsWith(">")) {
      const q = [];
      while (i < lines.length && lines[i].trim().startsWith(">")) {
        q.push(lines[i].trim().replace(/^>\s?/, ""));
        i++;
      }
      html.push(`<blockquote>${formatInline(escapeHtml(q.join(" ")))}</blockquote>`);
      continue;
    }

    if (/^\s*[-*]\s+/.test(raw)) {
      const items = [];
      while (i < lines.length && /^\s*[-*]\s+/.test(lines[i])) {
        items.push(`<li>${formatInline(escapeHtml(lines[i].replace(/^\s*[-*]\s+/, "")))}</li>`);
        i++;
      }
      html.push(`<ul>${items.join("")}</ul>`);
      continue;
    }

    if (/^\s*\d+\.\s+/.test(raw)) {
      const items = [];
      while (i < lines.length && /^\s*\d+\.\s+/.test(lines[i])) {
        items.push(`<li>${formatInline(escapeHtml(lines[i].replace(/^\s*\d+\.\s+/, "")))}</li>`);
        i++;
      }
      html.push(`<ol>${items.join("")}</ol>`);
      continue;
    }

    html.push(`<p>${formatInline(escapeHtml(trimmed))}</p>`);
    i++;
  }

  return html.join("\n");
}

function renderIssues(containerId, issues = [], notes = []) {
  const el = $(containerId);
  const parts = [];
  issues.forEach((iss) => {
    const cls = iss.severity === "error" ? "issue-error" : "issue-warn";
    parts.push(`<div class="issue-item ${cls}"><strong>[${escapeHtml(iss.severity.toUpperCase())}:${escapeHtml(iss.code)}]</strong> ${escapeHtml(iss.message)}</div>`);
  });
  notes.forEach((n) => {
    parts.push(`<div class="issue-item issue-note">${escapeHtml(n)}</div>`);
  });
  el.innerHTML = parts.join("");
}

function renderPassagesDrawer(containerId, passages = []) {
  const el = $(containerId);
  if (!passages.length) {
    el.innerHTML = `<h4>Pasajes Normativos Recuperados</h4><p class="muted">No se recuperaron pasajes normativos para este documento.</p>`;
    return;
  }
  const cards = passages.map((p) => {
    const badges = [];
    if (p.meta?.kind === "doctrina") badges.push('<span class="pill pill-warn">Doctrina</span>');
    if (p.meta?.repaired) badges.push('<span class="pill pill-warn" title="Numeración reconstruida; verificar en Gaceta">⚠ Reconstruido</span>');
    if (p.backend) badges.push(`<span class="pill pill-info">${escapeHtml(p.backend)}</span>`);
    return `
      <div class="passage-card" data-passage-pid="${escapeHtml(p.pid)}">
        <div class="passage-head">
          <span>[${escapeHtml(p.pid)}] ${escapeHtml(p.cite || p.source)}</span>
          <span>${badges.join(" ")}</span>
        </div>
        <div class="passage-body">${escapeHtml(p.text)}</div>
      </div>`;
  });
  el.innerHTML = `<h4>Trazabilidad Normativa (${passages.length} pasajes — haz clic en [S#])</h4><div class="passages-list">${cards.join("")}</div>`;
}

function bindCitationClicks(docEl, drawerEl) {
  docEl.querySelectorAll(".cite-chip").forEach((chip) => {
    chip.addEventListener("click", () => {
      const pid = chip.dataset.pid;
      docEl.querySelectorAll(".cite-chip").forEach((c) => c.classList.toggle("active", c.dataset.pid === pid));
      drawerEl.querySelectorAll(".passage-card").forEach((card) => {
        const match = card.dataset.passagePid === pid;
        card.classList.toggle("highlighted", match);
        if (match) card.scrollIntoView({ behavior: "smooth", block: "nearest" });
      });
    });
  });
}

// ---------- Navegación ----------
function switchTab(tabName) {
  document.querySelectorAll(".nav-tab").forEach((btn) => btn.classList.toggle("active", btn.dataset.tab === tabName));
  document.querySelectorAll(".tab-panel").forEach((p) => p.classList.toggle("active", p.id === `tab-${tabName}`));
  if (tabName === "historial") loadHistory();
}

document.querySelectorAll(".nav-tab").forEach((btn) => {
  btn.addEventListener("click", () => switchTab(btn.dataset.tab));
});
$("global-semaphore").addEventListener("click", () => switchTab("doctor"));

// ---------- HU-1: Doctor ----------
async function loadDoctor() {
  const pill = $("global-semaphore");
  const pillTxt = $("global-semaphore-text");
  try {
    const res = await fetch("/api/doctor");
    const data = await res.json();

    $("badge-model").textContent = `Modelo: ${data.model}${data.air_gapped ? " (Air-Gapped)" : ""}`;
    $("badge-corpus").textContent = `Corpus: ${data.corpus_stats?.chunks ?? 0} fragmentos / ${data.corpus_stats?.sources ?? 0} fuentes`;

    pill.className = `semaphore-pill status-${data.overall_status}`;
    const labels = {
      ok: "Entorno Operativo",
      degraded: "Operativo con Avisos",
      critical: `Acción Requerida (${data.critical_failures})`,
    };
    pillTxt.textContent = labels[data.overall_status] || "Estado desconocido";

    const banner = $("doctor-banner");
    if (data.overall_status === "ok") {
      banner.className = "alert-banner alert-ok";
      banner.innerHTML = "<strong>Todos los componentes críticos responden.</strong> Puedes redactar demandas, informes forenses y artículos SEO.";
    } else if (data.overall_status === "degraded") {
      banner.className = "alert-banner alert-warning";
      banner.innerHTML = "<strong>Entorno operativo con respaldo local.</strong> Revisa los avisos opcionales (por ejemplo, OpenRAG o ffprobe).";
    } else {
      banner.className = "alert-banner alert-error";
      banner.innerHTML = "<strong>Falta al menos un componente crítico para generar con LLM</strong> (por ejemplo Ollama o el modelo Granite). La búsqueda en el corpus y la inspección forense determinista siguen activas.";
    }

    const pillClass = { ok: "pill-ok", warn: "pill-warn", error: "pill-error", info: "pill-info" };
    $("doctor-grid").innerHTML = data.checks
      .map((c) => {
        const rem = c.remediation
          ? `<div class="remediation-box"><code>${escapeHtml(c.remediation)}</code><button type="button" class="btn btn-sm" data-copy="${escapeHtml(c.remediation)}">Copiar</button></div>`
          : "";
        return `
          <div class="doctor-card">
            <div class="doctor-card-top">
              <strong>${escapeHtml(c.label)}</strong>
              <span class="pill ${pillClass[c.status] || "pill-info"}">${escapeHtml(c.status)}</span>
            </div>
            <div class="muted">${escapeHtml(c.detail)}</div>
            ${rem}
          </div>`;
      })
      .join("");

    $("doctor-grid").querySelectorAll("[data-copy]").forEach((b) => {
      b.addEventListener("click", () => copyText(b.dataset.copy, "Comando copiado"));
    });
  } catch (err) {
    pill.className = "semaphore-pill status-critical";
    pillTxt.textContent = "Sin conexión con API local";
  }
}

$("btn-refresh-doctor").addEventListener("click", loadDoctor);

$("form-corpus-search").addEventListener("submit", async (ev) => {
  ev.preventDefault();
  const q = $("corpus-q").value.trim();
  const mode = $("corpus-mode").value;
  if (!q) return;
  const box = $("corpus-results");
  box.innerHTML = '<p class="muted">Buscando en el corpus…</p>';
  const res = await fetch(`/api/corpus/search?q=${encodeURIComponent(q)}&mode=${encodeURIComponent(mode)}&k=6`);
  const data = await res.json();
  if (!data.passages?.length) {
    box.innerHTML = '<p class="muted">Sin coincidencias para esa consulta.</p>';
    return;
  }
  box.innerHTML = data.passages
    .map(
      (p) => `
      <div class="passage-card">
        <div class="passage-head">
          <span>[${escapeHtml(p.pid)}] ${escapeHtml(p.cite)}</span>
          <span class="pill pill-info">${escapeHtml(p.category || p.backend)} · score ${escapeHtml(p.score)}</span>
        </div>
        <div class="passage-body">${escapeHtml(p.text)}</div>
      </div>`
    )
    .join("");
});

// ---------- HU-2: Civil (Art. 340 CPC) ----------
function buildCivilIntakeFromForm() {
  const tipo = $("civ-tipo").value;
  if (tipo === "diligencia") {
    return {
      tipo: "diligencia",
      tribunal: $("civ-tribunal").value.trim(),
      expediente: $("dil-expediente").value.trim(),
      ciudad: $("dil-ciudad").value.trim(),
      firmante: { nombre: $("dil-firmante").value.trim() },
      caracter: $("dil-caracter").value.trim(),
      solicitud: $("dil-solicitud").value.trim(),
    };
  }
  const lines = (id) =>
    $(id)
      .value.split(/\r?\n/)
      .map((s) => s.trim())
      .filter(Boolean);

  return {
    tipo: "demanda",
    materia: $("civ-materia").value.trim(),
    tribunal: $("civ-tribunal").value.trim(),
    ciudad: $("civ-ciudad").value.trim(),
    demandante: {
      nombre: $("civ-dte-nombre").value.trim(),
      cedula: $("civ-dte-cedula").value.trim(),
      domicilio: $("civ-dte-domicilio").value.trim(),
      persona_juridica: $("civ-dte-pj").checked,
      registro: $("civ-dte-registro").value.trim(),
    },
    demandado: {
      nombre: $("civ-ddo-nombre").value.trim(),
      cedula: $("civ-ddo-cedula").value.trim(),
      domicilio: $("civ-ddo-domicilio").value.trim(),
      persona_juridica: $("civ-ddo-pj").checked,
      registro: $("civ-ddo-registro").value.trim(),
    },
    apoderado: {
      nombre: $("civ-apo-nombre").value.trim(),
      inpreabogado: $("civ-apo-inpre").value.trim(),
      poder_consignado: $("civ-apo-poder").checked,
    },
    domicilio_procesal: $("civ-dom-procesal").value.trim(),
    hechos: lines("civ-hechos"),
    pretension: $("civ-pretension").value.trim(),
    demanda_danos: $("civ-danos").checked,
    detalle_danos: $("civ-detalle-danos").value.trim(),
    cuantia: $("civ-cuantia").value.trim(),
    pruebas: $("civ-pruebas").value.trim(),
    instrumentos: lines("civ-instrumentos"),
  };
}

let validateTimer = null;
async function validateCivilLive() {
  const intake = buildCivilIntakeFromForm();
  const res = await fetch("/api/civil/validate", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ intake }),
  });
  const data = await res.json();
  const listEl = $("art340-list");
  const summaryEl = $("art340-summary");

  if (data.tipo === "diligencia") {
    const okCount = 3 - data.missing.length;
    summaryEl.textContent = data.complete ? "Diligencia completa" : `Faltan ${data.missing.length} dato(s)`;
    summaryEl.className = `pill ${data.complete ? "pill-ok" : "pill-warn"}`;
    listEl.innerHTML = (data.missing.length
      ? data.missing.map((m) => `<li class="pending"><span>⚠</span><span>${escapeHtml(m)}</span></li>`)
      : [`<li class="done"><span>✓</span><span>Tribunal, expediente y solicitud completos (${okCount}/3).</span></li>`]
    ).join("");
    return;
  }

  const doneCount = data.ordinales.filter((o) => o.cumplido).length;
  summaryEl.textContent = `${doneCount} / ${data.ordinales.length} cubiertos`;
  summaryEl.className = `pill ${doneCount === data.ordinales.length ? "pill-ok" : "pill-warn"}`;
  listEl.innerHTML = data.ordinales
    .map(
      (o) => `
      <li class="${o.cumplido ? "done" : "pending"}">
        <strong>${o.cumplido ? "✓" : "•"} Ord. ${escapeHtml(o.ordinal)}</strong>
        <span>${escapeHtml(o.descripcion)}</span>
      </li>`
    )
    .join("");
}

document.querySelectorAll("[data-civil-tipo]").forEach((btn) => {
  btn.addEventListener("click", () => {
    const tipo = btn.dataset.civilTipo;
    $("civ-tipo").value = tipo;
    document.querySelectorAll("[data-civil-tipo]").forEach((b) => b.classList.toggle("active", b === btn));
    $("civil-demanda-fields").classList.toggle("hidden", tipo !== "demanda");
    $("civil-diligencia-fields").classList.toggle("hidden", tipo !== "diligencia");
    validateCivilLive();
  });
});

$("civ-dte-pj").addEventListener("change", (e) => $("wrap-dte-registro").classList.toggle("hidden", !e.target.checked));
$("civ-ddo-pj").addEventListener("change", (e) => $("wrap-ddo-registro").classList.toggle("hidden", !e.target.checked));
$("civ-danos").addEventListener("change", (e) => $("wrap-civ-danos").classList.toggle("hidden", !e.target.checked));

$("form-civil").addEventListener("input", () => {
  clearTimeout(validateTimer);
  validateTimer = setTimeout(validateCivilLive, 220);
});

$("form-civil").addEventListener("submit", async (ev) => {
  ev.preventDefault();
  const btn = $("btn-civil-generate");
  btn.disabled = true;
  btn.textContent = "Redactando y verificando citas…";
  try {
    const intake = buildCivilIntakeFromForm();
    const res = await fetch("/api/civil/generate", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ intake, use_agent: $("civ-use-agent").checked, save: true }),
    });
    const data = await res.json();
    if (!res.ok) throw new Error(data.detail || "Error al generar escrito civil");

    state.docs.civil = {
      markdown: data.markdown,
      title: `${intake.tipo}_${intake.materia || intake.expediente || "civil"}`,
      passages: data.passages || [],
    };
    $("civil-output-wrap").classList.remove("hidden");
    renderIssues("civil-issues", data.issues, data.notes);
    $("civil-doc").innerHTML = renderMarkdownSafe(data.markdown);
    renderPassagesDrawer("civil-citations", data.passages);
    bindCitationClicks($("civil-doc"), $("civil-citations"));
    showToast("Borrador civil generado");
  } catch (err) {
    showToast(err.message);
    alert(err.message);
  } finally {
    btn.disabled = false;
    btn.textContent = "Generar borrador civil";
  }
});

// ---------- HU-3: Forense (Panel dividido + Hashes copiables) ----------
function renderForensicFacts(factsList) {
  const box = $("forense-facts-list");
  box.innerHTML = factsList
    .map((f, idx) => {
      const h = f.hash || {};
      const sigOk = f.extension_coincide_con_firma;
      const sigBadge =
        sigOk === true
          ? '<span class="pill pill-ok">Firma = Extensión</span>'
          : sigOk === false
          ? '<span class="pill pill-error">Firma ≠ Extensión</span>'
          : '<span class="pill pill-info">Firma sin contraste</span>';

      const hashRows = ["sha256", "sha512", "md5"]
        .filter((k) => h[k])
        .map(
          (k) => `
          <div class="hash-row">
            <div><strong>${k.toUpperCase()}:</strong> <span class="hash-val">${escapeHtml(h[k])}</span></div>
            <button type="button" class="btn btn-sm" data-copy-hash="${escapeHtml(h[k])}">Copiar</button>
          </div>`
        )
        .join("");

      let extra = "";
      if (f.imagen && f.imagen.disponible !== false && !f.imagen.error) {
        extra += `<p><strong>Imagen (${escapeHtml(f.imagen.herramienta)}):</strong> ${escapeHtml(f.imagen.formato)} · ${escapeHtml(f.imagen.ancho_px)}×${escapeHtml(f.imagen.alto_px)} px · EXIF: ${f.imagen.tiene_exif ? "presente" : "ausente"} · GPS: ${f.imagen.gps_presente ? "presente" : "ausente"}</p>`;
      }
      if (f.captura_de_pantalla) {
        extra += `<p><strong>Valoración captura:</strong> ${escapeHtml(f.captura_de_pantalla.valoracion)}</p>`;
      }
      if (f.audio) {
        extra += f.audio.disponible === false || f.audio.error
          ? `<p><strong>Audio:</strong> ${escapeHtml(f.audio.motivo || f.audio.error)}</p>`
          : `<p><strong>Audio (ffprobe):</strong> ${escapeHtml(f.audio.contenedor)} / ${escapeHtml(f.audio.codec)} · ${escapeHtml(f.audio.frecuencia_muestreo_hz)} Hz · ${escapeHtml(f.audio.duracion_s)} s</p>`;
      }
      if (f.whatsapp_nombre?.coincide) {
        extra += `<p><strong>Patrón WhatsApp:</strong> ${escapeHtml(f.whatsapp_nombre.tipo_declarado)} (${escapeHtml(f.whatsapp_nombre.fecha_en_nombre || "—")}) · <em>${escapeHtml(f.whatsapp_nombre.estatus)}</em></p>`;
      }

      return `
        <div class="fact-card">
          <h4><span>5.${idx + 1} ${escapeHtml(f.nombre)}</span> ${sigBadge}</h4>
          <p class="muted">Modalidad: <strong>${escapeHtml(f.modalidad)}</strong> · Tamaño: ${escapeHtml(f.tamano_bytes)} bytes · Magic: ${escapeHtml(f.firma_de_archivo)}</p>
          ${hashRows}
          ${extra}
        </div>`;
    })
    .join("");

  box.querySelectorAll("[data-copy-hash]").forEach((b) => {
    b.addEventListener("click", () => copyText(b.dataset.copyHash, "Hash copiado al portapapeles"));
  });
}

function buildForenseFormData() {
  const input = $("for-archivos");
  if (!input.files.length) {
    alert("Selecciona al menos un archivo de evidencia.");
    return null;
  }
  const fd = new FormData();
  Array.from(input.files).forEach((f) => fd.append("files", f));
  fd.append("kind", $("for-tipo").value);
  fd.append("expediente", $("for-expediente").value);
  fd.append("solicitante", $("for-solicitante").value);
  fd.append("perito", $("for-perito").value);
  fd.append("entrega", $("for-entrega").value);
  fd.append("objeto", $("for-objeto").value);
  return fd;
}

$("btn-forense-inspect").addEventListener("click", async () => {
  const fd = buildForenseFormData();
  if (!fd) return;
  const btn = $("btn-forense-inspect");
  btn.disabled = true;
  try {
    const res = await fetch("/api/forense/inspect", { method: "POST", body: fd });
    const data = await res.json();
    if (!res.ok) throw new Error(data.detail || "Error al examinar archivos");
    $("forense-split").classList.remove("hidden");
    renderForensicFacts(data.facts);
    showToast(`Medición completada (${data.count} archivo(s))`);
  } catch (err) {
    alert(err.message);
  } finally {
    btn.disabled = false;
  }
});

$("form-forense").addEventListener("submit", async (ev) => {
  ev.preventDefault();
  const fd = buildForenseFormData();
  if (!fd) return;
  const btn = $("btn-forense-generate");
  btn.disabled = true;
  btn.textContent = "Calculando hashes y redactando borrador…";
  try {
    const res = await fetch("/api/forense/generate", { method: "POST", body: fd });
    const data = await res.json();
    if (!res.ok) throw new Error(data.detail || "Error al generar informe forense");

    $("forense-split").classList.remove("hidden");
    renderForensicFacts(data.facts);

    state.docs.forense = {
      markdown: data.markdown,
      title: `Informe_forense_${data.facts?.[0]?.nombre || "evidencia"}`,
      passages: data.passages || [],
    };
    renderIssues("forense-issues", data.issues, data.notes);
    $("forense-doc").classList.remove("empty-state");
    $("forense-doc").innerHTML = renderMarkdownSafe(data.markdown);
    renderPassagesDrawer("forense-citations", data.passages);
    bindCitationClicks($("forense-doc"), $("forense-citations"));
    showToast("Borrador forense generado");
  } catch (err) {
    alert(err.message);
  } finally {
    btn.disabled = false;
    btn.textContent = "2. Generar borrador de informe forense";
  }
});

// ---------- Modo Blog ----------
$("form-blog").addEventListener("submit", async (ev) => {
  ev.preventDefault();
  const btn = $("btn-blog-generate");
  btn.disabled = true;
  btn.textContent = "Planificando SEO, redactando y auditando…";
  try {
    const payload = {
      url: $("blog-url").value.trim(),
      source_text: $("blog-texto").value.trim(),
      source_title: $("blog-titulo-fuente").value.trim(),
      source_url: $("blog-url-atribucion").value.trim(),
      author: $("blog-autor").value.trim() || "Equipo editorial",
      target_words: Number($("blog-palabras").value) || 1200,
      use_agent: $("blog-use-agent").checked,
      save: true,
    };
    const res = await fetch("/api/blog/generate", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(payload),
    });
    const data = await res.json();
    if (!res.ok) throw new Error(data.detail || "Error al generar artículo");

    state.docs.blog = {
      markdown: data.markdown,
      title: data.plan?.title || "Articulo_Astro",
      passages: data.passages || [],
    };
    $("blog-output-wrap").classList.remove("hidden");

    const a = data.audit || {};
    $("blog-metrics").innerHTML = [
      `Palabras: <strong>${a.palabras ?? 0}</strong>`,
      `H2: <strong>${a.h2 ?? 0}</strong>`,
      `Densidad KW: <strong>${a.densidad_kw_pct ?? 0}%</strong>`,
      `Similitud fuente (8-gramas): <strong>${Math.round((a.copied_ratio ?? 0) * 100)}%</strong>`,
      `Título: <strong>${a.titulo_chars ?? 0} chars</strong>`,
      `Descripción: <strong>${a.descripcion_chars ?? 0} chars</strong>`,
    ]
      .map((m) => `<div class="metric-chip">${m}</div>`)
      .join("");

    renderIssues("blog-issues", data.issues, data.notes);
    $("blog-doc").innerHTML = renderMarkdownSafe(data.markdown);
    renderPassagesDrawer("blog-citations", data.passages);
    bindCitationClicks($("blog-doc"), $("blog-citations"));
    showToast("Artículo Astro generado");
  } catch (err) {
    alert(err.message);
  } finally {
    btn.disabled = false;
    btn.textContent = "Generar artículo Astro SEO";
  }
});

// ---------- Acciones de barra (Copiar, .md, .docx) ----------
function downloadBlob(blob, filename) {
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  document.body.appendChild(a);
  a.click();
  a.remove();
  URL.revokeObjectURL(url);
}

document.querySelectorAll("[data-action]").forEach((btn) => {
  btn.addEventListener("click", async () => {
    const target = btn.dataset.target;
    const action = btn.dataset.action;
    const doc = state.docs[target];
    if (!doc?.markdown) {
      showToast("Aún no hay documento generado");
      return;
    }
    if (action === "copy") {
      await copyText(doc.markdown, "Markdown copiado");
    } else if (action === "md") {
      downloadBlob(new Blob([doc.markdown], { type: "text/markdown;charset=utf-8" }), `${doc.title}.md`);
    } else if (action === "docx") {
      const res = await fetch("/api/export/docx", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ markdown: doc.markdown, title: doc.title, filename: doc.title }),
      });
      if (!res.ok) {
        alert("No se pudo generar el archivo .docx");
        return;
      }
      const blob = await res.blob();
      downloadBlob(blob, `${doc.title}.docx`);
      showToast("Documento Word (.docx) descargado");
    }
  });
});

// ---------- Historial ----------
async function loadHistory() {
  const box = $("history-list");
  const res = await fetch("/api/history");
  const data = await res.json();
  if (!data.items?.length) {
    box.innerHTML = '<p class="muted">Todavía no hay borradores guardados en <code>Articulos Generados/</code>.</p>';
    return;
  }
  box.innerHTML = data.items
    .map(
      (it) => `
      <div class="history-row">
        <div>
          <span class="pill pill-info">${escapeHtml(it.mode)}</span>
          <strong style="margin-left:0.5rem">${escapeHtml(it.name)}</strong>
          <span class="muted" style="margin-left:0.5rem">(${it.avisos_count} aviso(s))</span>
        </div>
        <button type="button" class="btn btn-sm btn-secondary" data-open-mode="${escapeHtml(it.mode)}" data-open-name="${escapeHtml(it.name)}">Abrir borrador</button>
      </div>`
    )
    .join("");

  box.querySelectorAll("[data-open-name]").forEach((b) => {
    b.addEventListener("click", async () => {
      const r = await fetch(`/api/history/${encodeURIComponent(b.dataset.openMode)}/${encodeURIComponent(b.dataset.openName)}`);
      const item = await r.json();
      state.docs.history = { markdown: item.markdown, title: item.name.replace(/\.md$/i, ""), passages: [] };
      $("history-viewer-title").textContent = `${item.mode.toUpperCase()} · ${item.name}`;
      $("history-doc").innerHTML = renderMarkdownSafe(item.markdown);
      $("history-viewer").classList.remove("hidden");
    });
  });
}

$("btn-refresh-history").addEventListener("click", loadHistory);

// Arranque
loadDoctor();
validateCivilLive();
