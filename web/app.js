const VIEW_META = {
  credenciales: ["Credenciales de acceso", "Conecta tu cuenta institucional de InfoApp para comenzar"],
  diagnostico: ["Diagnóstico del equipo", "Verifica que tu equipo y navegador estén listos"],
  formacion: ["Carga de formación", "Prepara tu listado de participantes y regístralos en InfoApp"],
  servicios: ["Registro de servicios", "Carga las atenciones brindadas a usuarios en el infocentro"],
  planillas: ["Planillas oficiales ODS", "Genera actas formativas listas para entrega en segundos"],
  reportes: ["Reportes y auditoría", "Consulta y exporta indicadores de gestión por período"],
  creditos: ["Acerca de JsBOT", "Información del proyecto y apartado técnico para desarrolladores"],
};

let state = {
  browsers: [],
  config: null,
  selectedBrowserId: null,
  logs: [],
};

const elDevTerminal = document.getElementById("dev-terminal");
const elToast = document.getElementById("toast");

// ============================================================================
// MODO CLARO / MODO OSCURO (SIN BARRIDO DE TRANSICIONES + PERSISTENTE)
// ============================================================================
function applyTheme(theme, suppress = false) {
  if (suppress) document.documentElement.classList.add("theme-switching");
  document.documentElement.setAttribute("data-theme", theme);
  document.getElementById("theme-label").textContent = theme === "dark" ? "Modo claro" : "Modo oscuro";
  try {
    localStorage.setItem("jsbot_theme", theme);
  } catch (_) {}
  if (suppress) {
    requestAnimationFrame(() => {
      requestAnimationFrame(() => document.documentElement.classList.remove("theme-switching"));
    });
  }
}

(function initTheme() {
  let saved = "light";
  try {
    saved = localStorage.getItem("jsbot_theme") || "light";
  } catch (_) {}
  applyTheme(saved, false);
})();

document.getElementById("btn-theme-toggle").addEventListener("click", () => {
  const cur = document.documentElement.getAttribute("data-theme") || "light";
  applyTheme(cur === "dark" ? "light" : "dark", true);
});

// Logos vectoriales oficiales de navegadores
function browserLogoSvg(id) {
  switch (id) {
    case "edge":
      return `<svg class="browser-logo-svg" viewBox="0 0 48 48" fill="none" aria-hidden="true">
        <defs>
          <linearGradient id="edgeG1" x1="8" y1="10" x2="40" y2="38" gradientUnits="userSpaceOnUse"><stop stop-color="#35C1F1"/><stop offset="1" stop-color="#0078D4"/></linearGradient>
          <linearGradient id="edgeG2" x1="12" y1="6" x2="36" y2="26" gradientUnits="userSpaceOnUse"><stop stop-color="#42E8B5"/><stop offset="1" stop-color="#1EA1E6"/></linearGradient>
        </defs>
        <circle cx="24" cy="24" r="20" fill="url(#edgeG1)"/>
        <path d="M10 22c2-9 10-16 20-14 6 1 11 6 12 12-3-3-8-5-14-3-6 2-9 7-8 12 1 5 6 8 12 7 3-.5 5-2 7-3-3 6-10 10-17 9-10-1-15-10-12-20z" fill="url(#edgeG2)"/>
        <circle cx="24" cy="25" r="7.5" fill="#FFFFFF"/>
        <circle cx="24" cy="25" r="4.5" fill="#0078D4"/>
      </svg>`;
    case "chrome":
      return `<svg class="browser-logo-svg" viewBox="0 0 48 48" fill="none" aria-hidden="true">
        <circle cx="24" cy="24" r="20" fill="#FBBC05"/>
        <path d="M24 4A20 20 0 0 1 42 15H24a9 9 0 0 0-8.6 6.3L7.2 13A20 20 0 0 1 24 4z" fill="#EA4335"/>
        <path d="M7.2 13l8.2 8.3A9 9 0 0 0 24 33l-6 10.2A20 20 0 0 1 7.2 13z" fill="#34A853"/>
        <circle cx="24" cy="24" r="9.5" fill="#FFFFFF"/>
        <circle cx="24" cy="24" r="7" fill="#4285F4"/>
      </svg>`;
    case "firefox":
      return `<svg class="browser-logo-svg" viewBox="0 0 48 48" fill="none" aria-hidden="true">
        <circle cx="24" cy="24" r="19" fill="#5B41F0"/>
        <path d="M38 14c4 6 5 15-1 22-6 7-18 8-25 1-6-6-7-17-1-24 2 4 6 5 9 4-4 4-3 11 2 14 6 3 13 0 14-6 1-4-1-8-4-10 3-1 5-1 6-1z" fill="#FF7139"/>
        <path d="M33 12c4 3 6 8 4 14-2 5-8 8-13 6 5 0 9-4 9-9 0-4-2-7-5-9 2-2 4-2 5-2z" fill="#FFBD4F"/>
      </svg>`;
    case "brave":
      return `<svg class="browser-logo-svg" viewBox="0 0 48 48" fill="none" aria-hidden="true">
        <path d="M12 8h24l6 10-4 18-14 8-14-8-4-18 6-10z" fill="#FB542B"/>
        <path d="M16 16l8 5 8-5-2 10-6 4-6-4-2-10z" fill="#FFFFFF"/>
      </svg>`;
    case "opera":
      return `<svg class="browser-logo-svg" viewBox="0 0 48 48" fill="none" aria-hidden="true">
        <circle cx="24" cy="24" r="20" fill="#FF1B2D"/>
        <ellipse cx="24" cy="24" rx="8.5" ry="13.5" fill="#FFFFFF"/>
      </svg>`;
    case "vivaldi":
      return `<svg class="browser-logo-svg" viewBox="0 0 48 48" fill="none" aria-hidden="true">
        <rect x="4" y="4" width="40" height="40" rx="11" fill="#EF3939"/>
        <path d="M14 15l10 20 10-20" stroke="#FFFFFF" stroke-width="4.5" stroke-linecap="round" stroke-linejoin="round"/>
      </svg>`;
    default:
      return `<svg class="browser-logo-svg" viewBox="0 0 48 48" fill="none" aria-hidden="true">
        <circle cx="24" cy="24" r="20" fill="#60A5FA"/>
        <path d="M24 4a20 20 0 0 1 18 11H24a9 9 0 0 0-8.6 6.3L7.2 13A20 20 0 0 1 24 4z" fill="#2563EB"/>
        <circle cx="24" cy="24" r="9.5" fill="#FFFFFF"/>
        <circle cx="24" cy="24" r="7" fill="#3B82F6"/>
      </svg>`;
  }
}

// ============================================================================
// TERMINAL DE EVENTOS (SOLO EN APARTADO DESARROLLADORES)
// ============================================================================
function escapeHtml(str) {
  return String(str).replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");
}

function addLog(level, section, message) {
  const time = new Date().toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", second: "2-digit" });
  state.logs.unshift({ time, level, section, message });
  if (state.logs.length > 200) state.logs.pop();
  renderDevTerminal();
}

function renderDevTerminal() {
  if (!state.logs.length) {
    elDevTerminal.innerHTML = `<div class="term-line"><span class="term-ts">Sin eventos registrados.</span></div>`;
    return;
  }
  elDevTerminal.innerHTML = state.logs
    .map(
      (it) => `
      <div class="term-line">
        <span class="term-prompt">&gt;</span>
        <span class="term-ts">[${it.time}]</span>
        <span class="term-${it.level}">[${it.level.toUpperCase()}]</span>
        <span>${escapeHtml(it.section)}: ${escapeHtml(it.message)}</span>
      </div>`
    )
    .join("");
}

document.getElementById("btn-clear-log").addEventListener("click", () => {
  state.logs = [];
  renderDevTerminal();
});

document.getElementById("btn-copy-log").addEventListener("click", async () => {
  const txt = state.logs.map((l) => `[${l.time}] [${l.level.toUpperCase()}] ${l.section}: ${l.message}`).join("\n");
  try {
    await navigator.clipboard.writeText(txt);
    showToast("Registro copiado");
  } catch (_) {
    showToast("No se pudo copiar automáticamente");
  }
});

// ============================================================================
// TOAST Y NAVEGACIÓN RESPONSIVE
// ============================================================================
let toastTimer = null;
function showToast(msg) {
  elToast.textContent = msg;
  elToast.classList.add("show");
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => elToast.classList.remove("show"), 3000);
}

const elSidebar = document.getElementById("sidebar");
const elBackdrop = document.getElementById("sidebar-backdrop");

function closeMobileSidebar() {
  elSidebar.classList.remove("open");
  elBackdrop.classList.add("hidden");
}

document.getElementById("btn-open-sidebar").addEventListener("click", () => {
  elSidebar.classList.add("open");
  elBackdrop.classList.remove("hidden");
});
document.getElementById("btn-close-sidebar").addEventListener("click", closeMobileSidebar);
elBackdrop.addEventListener("click", closeMobileSidebar);
document.addEventListener("keydown", (e) => {
  if (e.key === "Escape") closeMobileSidebar();
});

function switchView(view) {
  document.querySelectorAll(".nav-item").forEach((b) => {
    b.classList.toggle("active", b.dataset.view === view);
  });
  document.querySelectorAll(".view").forEach((v) => v.classList.remove("active"));
  const target = document.getElementById(`view-${view}`);
  if (target) target.classList.add("active");

  const [title, sub] = VIEW_META[view] || [view, ""];
  document.getElementById("view-title").textContent = title;
  document.getElementById("view-subtitle").textContent = sub;
  closeMobileSidebar();
}

document.querySelectorAll(".nav-item").forEach((btn) => {
  btn.addEventListener("click", () => switchView(btn.dataset.view));
});

// Mostrar / ocultar contraseña
const btnTogglePass = document.getElementById("btn-toggle-pass");
btnTogglePass.addEventListener("click", () => {
  const input = document.getElementById("cred-pass");
  const visible = input.type === "password";
  input.type = visible ? "text" : "password";
  btnTogglePass.setAttribute("aria-pressed", String(visible));
  btnTogglePass.setAttribute("aria-label", visible ? "Ocultar contraseña" : "Mostrar contraseña");
});

// ============================================================================
// STEPPER DINÁMICO Y RESUMEN DE ESTADO EN SIDEBAR
// ============================================================================
function updateStepperAndSummary() {
  const userSaved = (state.config?.usuario_infoapp || "").trim();
  const activeBrowser = state.browsers.find((b) => b.id === state.selectedBrowserId) || state.browsers[0];
  const shortBrowser = activeBrowser
    ? activeBrowser.name.replace("Microsoft ", "").replace("Google ", "")
    : "Sin navegador";

  document.getElementById("sb-summary").textContent = `${shortBrowser} · ${userSaved ? "Cuenta activa" : "Cuenta pendiente"}`;
  if (activeBrowser) {
    document.getElementById("trust-browser-line").textContent = `Integración directa con ${activeBrowser.name}`;
  }

  const s1 = document.getElementById("step-1");
  const s1Icon = document.getElementById("step-1-icon");
  const l1 = document.getElementById("step-line-1");
  const s2 = document.getElementById("step-2");
  const s2Icon = document.getElementById("step-2-icon");
  const l2 = document.getElementById("step-line-2");
  const s3 = document.getElementById("step-3");

  const checkSvg = `<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"><polyline points="20 6 9 17 4 12"/></svg>`;

  if (userSaved) {
    s1.className = "step-item done";
    s1Icon.innerHTML = checkSvg;
    l1.classList.add("done");
  } else {
    s1.className = "step-item active";
    s1Icon.textContent = "1";
    l1.classList.remove("done");
  }

  if (activeBrowser && activeBrowser.cdp_supported) {
    s2.className = "step-item done";
    s2Icon.innerHTML = checkSvg;
    l2.classList.add("done");
  } else {
    s2.className = userSaved ? "step-item active" : "step-item";
    s2Icon.textContent = "2";
    l2.classList.remove("done");
  }

  s3.className = userSaved && activeBrowser?.cdp_supported ? "step-item active" : "step-item";
}

// ============================================================================
// DROPZONES ILUSTRADOS (Arrastrar o seleccionar archivo)
// ============================================================================
document.querySelectorAll(".dropzone").forEach((zone) => {
  const inputId = zone.dataset.dropzone;
  const input = document.getElementById(inputId);
  const label = zone.querySelector(`[data-filename="${inputId}"]`);
  const title = zone.querySelector(".dropzone-title");

  const updateFile = (file) => {
    if (!file) return;
    const kb = Math.max(1, Math.round(file.size / 1024));
    zone.classList.add("has-file");
    title.textContent = file.name;
    label.textContent = `Archivo listo (${kb} KB) — haz clic para cambiarlo`;
    addLog("ok", "Archivo", `Cargado ${file.name} (${kb} KB).`);
  };

  input.addEventListener("change", () => updateFile(input.files[0]));
  zone.addEventListener("dragover", (e) => {
    e.preventDefault();
    zone.classList.add("dragover");
  });
  zone.addEventListener("dragleave", () => zone.classList.remove("dragover"));
  zone.addEventListener("drop", (e) => {
    e.preventDefault();
    zone.classList.remove("dragover");
    if (e.dataTransfer.files && e.dataTransfer.files[0]) {
      input.files = e.dataTransfer.files;
      updateFile(e.dataTransfer.files[0]);
    }
  });
});

// Selector visual de formato en Planillas ODS (.ods vs .xlsx)
document.querySelectorAll(".format-card").forEach((card) => {
  card.addEventListener("click", () => {
    const fmt = card.dataset.format;
    document.getElementById("plan-formato").value = fmt;
    document.querySelectorAll(".format-card").forEach((c) => {
      const sel = c.dataset.format === fmt;
      c.classList.toggle("selected", sel);
      c.setAttribute("aria-checked", String(sel));
    });
    addLog("info", "Planillas", `Formato seleccionado: .${fmt}`);
  });
});

// ============================================================================
// DATOS DEL SISTEMA Y NAVEGADORES
// ============================================================================
function renderBrowsers() {
  const list = document.getElementById("browser-list");
  const active = state.browsers.find((b) => b.id === state.selectedBrowserId) || state.browsers[0];

  document.getElementById("d-active-browser").textContent = active ? active.name : "Sin navegador";
  document.getElementById("d-browsers-count").textContent = `${state.browsers.length} navegador(es) disponible(s)`;
  updateStepperAndSummary();

  if (!state.browsers.length) {
    list.innerHTML = `<p class="card-desc">No se detectaron navegadores instalados en las rutas habituales.</p>`;
    return;
  }

  list.innerHTML = state.browsers
    .map((b) => {
      const sel = b.id === state.selectedBrowserId ? "selected" : "";
      const pill = b.cdp_supported
        ? `<span class="pill ${b.recommended ? "pill-ok" : "pill-muted"}">${b.recommended ? "Recomendado" : "Compatible"}</span>`
        : `<span class="pill pill-warn">Solo consulta</span>`;
      return `
        <div class="browser-item ${sel}" data-id="${b.id}" role="button" tabindex="0">
          <div class="browser-left">
            <div class="browser-icon-box" aria-hidden="true">${browserLogoSvg(b.id)}</div>
            <div class="browser-info">
              <span class="browser-name">${b.name}</span>
              ${pill}
            </div>
          </div>
          <span class="browser-radio" aria-hidden="true">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"><polyline points="20 6 9 17 4 12"/></svg>
          </span>
        </div>
      `;
    })
    .join("");

  list.querySelectorAll(".browser-item").forEach((el) => {
    const selectThis = () => {
      state.selectedBrowserId = el.dataset.id;
      const chosen = state.browsers.find((b) => b.id === state.selectedBrowserId);
      renderBrowsers();
      persistConfig(true);
      addLog("info", "Navegador", `Seleccionado ${chosen ? chosen.name : state.selectedBrowserId}.`);
    };
    el.addEventListener("click", selectThis);
    el.addEventListener("keydown", (e) => {
      if (e.key === "Enter" || e.key === " ") {
        e.preventDefault();
        selectThis();
      }
    });
  });
}

function collectDatosActividad() {
  return {
    estado: document.getElementById("ficha-estado").value.trim(),
    codigo_infocentro: document.getElementById("ficha-codigo").value.trim(),
    nombre_infocentro: document.getElementById("ficha-infocentro").value.trim(),
    nombre_facilitador: document.getElementById("ficha-facilitador").value.trim(),
    cedula_facilitador: document.getElementById("ficha-cedula").value.trim(),
    modulo: document.getElementById("ficha-modulo").value.trim(),
    contenido: document.getElementById("ficha-contenido").value.trim(),
    hora_inicio: document.getElementById("ficha-inicio").value.trim(),
    hora_fin: document.getElementById("ficha-fin").value.trim(),
  };
}

function fillDatosActividad(d) {
  if (!d) return;
  document.getElementById("ficha-estado").value = d.estado || "";
  document.getElementById("ficha-codigo").value = d.codigo_infocentro || "";
  document.getElementById("ficha-infocentro").value = d.nombre_infocentro || "";
  document.getElementById("ficha-facilitador").value = d.nombre_facilitador || "";
  document.getElementById("ficha-cedula").value = d.cedula_facilitador || "";
  document.getElementById("ficha-modulo").value = d.modulo || "";
  document.getElementById("ficha-contenido").value = d.contenido || "";
  document.getElementById("ficha-inicio").value = d.hora_inicio || "";
  document.getElementById("ficha-fin").value = d.hora_fin || "";
}

function syncAudModoUI() {
  const modo = document.getElementById("aud-modo").value;
  const inp = document.getElementById("aud-criterio");
  const selEst = document.getElementById("aud-criterio-estado");
  const lbl = document.getElementById("aud-criterio-lbl");

  if (modo === "estado") {
    lbl.textContent = "Estado / Entidad federal";
    inp.classList.add("hidden");
    selEst.classList.remove("hidden");
  } else {
    selEst.classList.add("hidden");
    inp.classList.remove("hidden");
    if (modo === "infoid") {
      lbl.textContent = "Código de Infocentro (InfoID)";
      inp.placeholder = "Ej. NRYAR24";
    } else {
      lbl.textContent = "Criterio de búsqueda (UID)";
      inp.placeholder = "Ej. 1325";
    }
  }
}

function syncAudCredBox() {
  const checked = document.getElementById("aud-rol-auditor").checked;
  document.getElementById("aud-cred-box").classList.toggle("hidden", !checked);
  const badge = document.getElementById("aud-cred-badge");
  const hasAud = Boolean((state.config?.usuario_auditor || "").trim() && state.config?.has_clave_auditor);
  badge.textContent = hasAud ? `Auditor: ${state.config.usuario_auditor}` : "Usará cuenta principal";
  badge.className = `pill ${hasAud ? "pill-ok" : "pill-muted"}`;
}

async function loadStatus() {
  const res = await fetch("/api/status");
  const data = await res.json();
  state.config = data.config;
  state.browsers = data.browsers || [];
  state.selectedBrowserId =
    data.config.navegador_preferido ||
    (state.browsers.find((b) => b.recommended) || state.browsers[0] || {}).id ||
    null;

  document.getElementById("d-host").textContent = data.diagnostics.hostname;
  document.getElementById("d-user").textContent = `Sesión: ${data.diagnostics.username}`;

  const suites = data.diagnostics.office_suites || [];
  document.getElementById("d-office").textContent = suites.length
    ? suites.map((s) => s.name).join(" + ")
    : "Modo integrado";
  document.getElementById("d-office-note").textContent = suites.length
    ? "Instalada y lista para abrir planillas"
    : "JsBOT genera .ods y .xlsx sin instalar Office";

  const userSaved = (data.config.usuario_infoapp || "").trim();
  document.getElementById("cred-user").value = userSaved;
  document.getElementById("cred-pass").value = "";
  document.getElementById("cred-pass").placeholder = data.config.has_clave_infoapp
    ? "Contraseña guardada (escribe para cambiarla)"
    : "Ingresa tu contraseña";

  document.getElementById("aud-cred-user").value = data.config.usuario_auditor || "";
  document.getElementById("aud-cred-pass").value = "";
  document.getElementById("aud-cred-pass").placeholder = data.config.has_clave_auditor
    ? "Contraseña auditor guardada"
    : "Contraseña auditor";

  // Catálogo oficial de 19 servicios
  const servCatalog = data.catalogo_servicios || [];
  if (servCatalog.length) {
    const servSel = document.getElementById("serv-tipo");
    servSel.innerHTML = servCatalog
      .map(
        (s) =>
          `<option value="${escapeHtml(s)}" ${
            s === "Actividades de educación o aprendizaje" ? "selected" : ""
          }>${escapeHtml(s)}</option>`
      )
      .join("");
  }

  // Selector de 26 estados en Reportes
  const estados = data.estados_venezuela || [];
  if (estados.length) {
    const estSel = document.getElementById("aud-criterio-estado");
    estSel.innerHTML = estados
      .map((e) => `<option value="${escapeHtml(e)}" ${e === "Yaracuy" ? "selected" : ""}>${escapeHtml(e)}</option>`)
      .join("");
  }

  fillDatosActividad(data.config.datos_actividad);

  const visible = Boolean(data.config.modo_visible);
  ["diag-visible", "form-visible", "serv-visible"].forEach((id) => {
    document.getElementById(id).checked = visible;
  });
  document.getElementById("form-gen-ods").checked = Boolean(data.config.formacion_generar_ods);
  document.getElementById("aud-modo-rapido").checked = Boolean(data.config.reportes_modo_rapido);
  document.getElementById("aud-rol-auditor").checked = Boolean(data.config.reportes_rol_auditor);
  syncAudModoUI();
  syncAudCredBox();

  // Apartado técnico (Solo Desarrolladores en Acerca de)
  const sizeTxt = data.binary_size_kb > 1024
    ? `${(data.binary_size_kb / 1024).toFixed(2)} MB`
    : `${data.binary_size_kb} KB`;
  document.getElementById("dev-ver").textContent = `v${data.version} (Rust nativo)`;
  document.getElementById("dev-os").textContent = `${data.diagnostics.os} (${data.diagnostics.arch})`;
  document.getElementById("dev-cpu").textContent = `${data.diagnostics.cpu_cores} hilos`;
  document.getElementById("dev-startup").textContent = `${data.startup_ms} ms`;
  document.getElementById("dev-size").textContent = sizeTxt;
  const allPaths = [
    ...state.browsers.map((b) => `${b.name}: ${b.path}`),
    ...suites.map((s) => `${s.name}: ${s.path}`),
  ];
  document.getElementById("dev-paths").textContent = allPaths.length ? allPaths.join(" | ") : "Ninguna";

  const hoy = new Date().toISOString().slice(0, 10);
  document.getElementById("serv-date").value = hoy;
  document.getElementById("aud-desde").value = hoy.slice(0, 8) + "01";
  document.getElementById("aud-hasta").value = hoy;

  renderBrowsers();
  addLog("ok", "Sistema", `JsBOT iniciado en ${data.startup_ms} ms.`);
  if (state.browsers.length) {
    addLog("info", "Diagnóstico", `Detectados ${state.browsers.length} navegadores instalados.`);
  }
}

async function persistConfig(silent = false, goNext = false) {
  const inputUser = document.getElementById("cred-user");
  const inputPass = document.getElementById("cred-pass");
  const errUser = document.getElementById("err-user");
  const errPass = document.getElementById("err-pass");

  const user = inputUser.value.trim();
  const pass = inputPass.value;
  const hasSavedPass = Boolean(state.config?.has_clave_infoapp);

  if (!silent) {
    const missingUser = !user;
    const missingPass = !pass && !hasSavedPass;
    inputUser.classList.toggle("invalid", missingUser);
    inputPass.classList.toggle("invalid", missingPass);
    errUser.classList.toggle("hidden", !missingUser);
    errPass.classList.toggle("hidden", !missingPass);
    if (missingUser || missingPass) {
      if (missingUser) inputUser.focus();
      else inputPass.focus();
      return;
    }
  }

  const audUser = document.getElementById("aud-cred-user").value.trim();
  const audPass = document.getElementById("aud-cred-pass").value;

  const payload = {
    navegador_preferido: state.selectedBrowserId,
    modo_visible: document.getElementById("diag-visible").checked,
    usuario_infoapp: user,
    usuario_auditor: audUser,
    formacion_generar_ods: document.getElementById("form-gen-ods").checked,
    reportes_modo_rapido: document.getElementById("aud-modo-rapido").checked,
    reportes_rol_auditor: document.getElementById("aud-rol-auditor").checked,
    datos_actividad: collectDatosActividad(),
  };
  if (pass) payload.clave_infoapp = pass;
  if (audPass) payload.clave_auditor = audPass;

  const res = await fetch("/api/config", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(payload),
  });
  const data = await res.json();
  if (data.ok) {
    state.config = {
      ...state.config,
      ...payload,
      has_clave_infoapp: hasSavedPass || Boolean(pass),
      has_clave_auditor: Boolean(state.config?.has_clave_auditor) || Boolean(audPass),
    };
    if (pass) {
      inputPass.value = "";
      inputPass.placeholder = "Contraseña guardada (escribe para cambiarla)";
    }
    if (audPass) {
      document.getElementById("aud-cred-pass").value = "";
      document.getElementById("aud-cred-pass").placeholder = "Contraseña auditor guardada";
    }
    syncAudCredBox();
    updateStepperAndSummary();
    if (!silent) {
      showToast("Credenciales guardadas");
      addLog("ok", "Credenciales", "Credenciales guardadas en este equipo.");
      if (goNext) {
        setTimeout(() => switchView("formacion"), 450);
      }
    }
  } else if (!silent) {
    showToast(data.message);
    addLog("error", "Credenciales", data.message);
  }
}

document.getElementById("form-creds").addEventListener("submit", (e) => {
  e.preventDefault();
  persistConfig(false, true);
});

["cred-user", "cred-pass"].forEach((id) => {
  document.getElementById(id).addEventListener("input", (e) => {
    e.target.classList.remove("invalid");
    const errId = id === "cred-user" ? "err-user" : "err-pass";
    document.getElementById(errId).classList.add("hidden");
  });
});

document.getElementById("btn-rescan").addEventListener("click", async () => {
  const res = await fetch("/api/browsers/rescan", { method: "POST" });
  state.browsers = await res.json();
  renderBrowsers();
  showToast(`Se encontraron ${state.browsers.length} navegador(es)`);
  addLog("ok", "Diagnóstico", `Búsqueda completada: ${state.browsers.length} navegador(es).`);
});

document.getElementById("btn-test-cdp").addEventListener("click", async (e) => {
  if (!state.selectedBrowserId) {
    showToast("Selecciona un navegador primero");
    return;
  }
  const btn = e.currentTarget;
  const box = document.getElementById("cdp-result");
  const chosen = state.browsers.find((b) => b.id === state.selectedBrowserId);
  btn.disabled = true;
  box.className = "result-box";
  box.textContent = `Abriendo ${chosen ? chosen.name : state.selectedBrowserId} para verificar la conexión...`;
  addLog("info", "Prueba", `Verificando conexión con ${chosen ? chosen.name : state.selectedBrowserId}...`);

  try {
    const res = await fetch("/api/test-browser", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        browser_id: state.selectedBrowserId,
        visible: document.getElementById("diag-visible").checked,
      }),
    });
    const data = await res.json();
    box.className = `result-box ${data.ok ? "ok" : "err"}`;
    if (data.ok) {
      box.textContent = `Navegador verificado: ${data.browser_name} está listo para automatizar.`;
      document.getElementById("dev-cdp").textContent = `${data.browser_version || "N/D"} | ${data.websocket_url || "N/D"}`;
      addLog("ok", "Prueba", `Navegador verificado (${data.browser_name}).`);
    } else {
      box.textContent = data.message;
      addLog("warn", "Prueba", data.message);
    }
  } catch (err) {
    box.className = "result-box err";
    box.textContent = "No se pudo completar la prueba de conexión.";
    addLog("error", "Prueba", `Error de comunicación local: ${err}`);
  } finally {
    btn.disabled = false;
  }
});

// Sincronización y guardado automático de todos los toggles
const visibleIds = ["diag-visible", "form-visible", "serv-visible"];
visibleIds.forEach((id) => {
  document.getElementById(id).addEventListener("change", (e) => {
    const checked = e.target.checked;
    visibleIds.forEach((other) => (document.getElementById(other).checked = checked));
    persistConfig(true);
    addLog("info", "Preferencia", `Ventana visible del navegador: ${checked ? "Activada" : "Oculta"}.`);
  });
});

[
  ["form-gen-ods", "Generar planilla ODS al terminar"],
  ["aud-modo-rapido", "Modo rápido de consulta"],
  ["aud-rol-auditor", "Rol de auditor"],
].forEach(([id, label]) => {
  document.getElementById(id).addEventListener("change", (e) => {
    if (id === "aud-rol-auditor") syncAudCredBox();
    persistConfig(true);
    addLog("info", "Preferencia", `${label}: ${e.target.checked ? "Activado" : "Desactivado"}.`);
  });
});

document.getElementById("aud-modo").addEventListener("change", syncAudModoUI);
document.getElementById("btn-save-aud-creds").addEventListener("click", async () => {
  await persistConfig(true);
  showToast("Credenciales de auditor guardadas");
  addLog("ok", "Reportes", "Credenciales de rol auditor actualizadas.");
});

// ============================================================================
// MOTOR ETL EN VIVO (POST /api/etl/preview) + TABLA DE REVISIÓN
// ============================================================================
let etlState = {
  lastResult: null,
  filter: "all",
};

function renderEtlTable() {
  const res = etlState.lastResult;
  if (!res) return;
  const tbody = document.getElementById("etl-tbody");
  const list = res.participantes.filter((p) => {
    if (etlState.filter === "ok") return p.estado === "ok";
    if (etlState.filter === "issues") return p.estado !== "ok";
    return true;
  });

  if (!list.length) {
    tbody.innerHTML = `<tr><td colspan="7" style="text-align:center;color:#64748B;padding:18px;">No hay registros en este filtro.</td></tr>`;
    return;
  }

  tbody.innerHTML = list
    .map((p) => {
      const doc = p.cedulado === "si"
        ? `V-${p.cedula}`
        : p.cedulado === "escolar"
        ? `Escolar: ${p.cedula_escolar || "Pendiente"}`
        : "Sin documento";
      const pill = p.estado === "ok"
        ? `<span class="pill pill-ok">Válido</span>`
        : p.estado === "advertencia"
        ? `<span class="pill pill-warn">Advertencia</span>`
        : `<span class="pill pill-err">Error</span>`;
      const alertsHtml = p.alertas && p.alertas.length
        ? `<ul class="etl-alert-list">${p.alertas.map((a) => `<li>${escapeHtml(a)}</li>`).join("")}</ul>`
        : "";
      return `
        <tr class="row-${p.estado}">
          <td>${p.fila_origen}</td>
          <td><strong>${escapeHtml(p.nombre)}</strong> ${escapeHtml(p.apellido)}</td>
          <td>${escapeHtml(doc)}</td>
          <td>${escapeHtml(p.nacimiento || "—")}${p.edad ? ` (${p.edad})` : ""}</td>
          <td>${escapeHtml(p.genero)}</td>
          <td>${escapeHtml(p.telefono)}</td>
          <td>${pill}${alertsHtml}</td>
        </tr>`;
    })
    .join("");
}

async function runEtlPreview(file, sheetName = "") {
  const btn = document.getElementById("btn-form-preview");
  const card = document.getElementById("etl-preview-card");
  btn.disabled = true;

  try {
    const bytes = await file.arrayBuffer();
    const headers = {
      "Content-Type": "application/octet-stream",
      "X-Filename": encodeURIComponent(file.name),
    };
    if (sheetName) headers["X-Sheet"] = encodeURIComponent(sheetName);

    const resp = await fetch("/api/etl/preview", {
      method: "POST",
      headers,
      body: bytes,
    });
    const data = await resp.json();
    if (!data.ok) {
      showToast(data.message || "No se pudo leer el archivo");
      addLog("error", "ETL", data.message || "Error leyendo archivo");
      return;
    }

    etlState.lastResult = data;
    card.classList.remove("hidden");
    document.getElementById("etl-title").textContent = `Revisión: ${data.archivo}`;
    document.getElementById("etl-subtitle").textContent = `Hoja "${data.hoja_activa}" — ${data.resumen.total} participante(s) detectado(s).`;

    const sel = document.getElementById("etl-sheet-select");
    if (data.hojas && data.hojas.length > 1) {
      sel.innerHTML = data.hojas
        .map((h) => `<option value="${escapeHtml(h)}" ${h === data.hoja_activa ? "selected" : ""}>Hoja: ${escapeHtml(h)}</option>`)
        .join("");
      sel.classList.remove("hidden");
    } else {
      sel.classList.add("hidden");
    }

    const r = data.resumen;
    document.getElementById("etl-stats").innerHTML = `
      <div class="etl-stat"><span>Total</span><strong>${r.total}</strong></div>
      <div class="etl-stat ok"><span>Válidos</span><strong>${r.validos}</strong></div>
      <div class="etl-stat warn"><span>Advertencias</span><strong>${r.advertencias}</strong></div>
      <div class="etl-stat err"><span>Errores</span><strong>${r.errores}</strong></div>
      <div class="etl-stat"><span>Escolares</span><strong>${r.escolares}</strong></div>
      <div class="etl-stat"><span>Duplicados</span><strong>${r.duplicados}</strong></div>
    `;

    renderEtlTable();
    card.scrollIntoView({ behavior: "smooth", block: "nearest" });
    showToast(`Listado analizado: ${r.validos} válidos, ${r.errores} errores`);
    addLog("ok", "ETL", `${data.archivo}: ${r.total} filas (${r.validos} OK, ${r.advertencias} avisos, ${r.errores} errores).`);
  } catch (err) {
    showToast("Error al analizar el archivo");
    addLog("error", "ETL", `Error enviando archivo: ${err}`);
  } finally {
    btn.disabled = false;
  }
}

document.querySelectorAll(".etl-tab").forEach((tab) => {
  tab.addEventListener("click", () => {
    etlState.filter = tab.dataset.etlFilter;
    document.querySelectorAll(".etl-tab").forEach((t) => t.classList.remove("active"));
    tab.classList.add("active");
    renderEtlTable();
  });
});

document.getElementById("etl-sheet-select").addEventListener("change", (e) => {
  const file = document.getElementById("form-file").files[0];
  if (file) runEtlPreview(file, e.target.value);
});

// Enlace de botones operativos
document.getElementById("btn-form-preview").addEventListener("click", () => {
  const file = document.getElementById("form-file").files[0];
  if (!file) {
    showToast("Primero selecciona un archivo de participantes");
    return;
  }
  runEtlPreview(file);
});

// ============================================================================
// MOTOR RPA EN VIVO (FASE 3 — FORMACIÓN Y SERVICIOS POR CDP)
// ============================================================================
let rpaPollTimer = null;

function renderRpaProgress(snap) {
  const isForm = snap.tipo === "formacion";
  const prefix = isForm ? "rpa-f" : "rpa-s";
  const card = document.getElementById(isForm ? "rpa-card-formacion" : "rpa-card-servicios");
  const btnStart = document.getElementById(isForm ? "btn-form-start" : "btn-serv-start");
  const btnCancel = document.getElementById(isForm ? "btn-cancel-formacion" : "btn-cancel-servicios");

  card.classList.remove("hidden");
  btnStart.disabled = snap.running;
  btnCancel.disabled = !snap.running;

  if (isForm) {
    const dl = document.getElementById("rpa-f-download-ods");
    if (snap.planilla_generada) {
      dl.href = `/api/planillas/archivo?name=${encodeURIComponent(snap.planilla_generada)}`;
      dl.classList.remove("hidden");
    } else {
      dl.classList.add("hidden");
    }
  }

  const pct = snap.total > 0 ? Math.round((snap.procesados / snap.total) * 100) : (snap.running ? 12 : 100);
  document.getElementById(`${prefix}-bar`).style.width = `${pct}%`;
  document.getElementById(`${prefix}-step`).textContent = snap.paso_actual || "Procesando...";
  document.getElementById(`${prefix}-sub`).textContent = snap.error_fatal
    ? snap.error_fatal
    : snap.participante_actual
    ? `Participante actual: ${snap.participante_actual} (${pct}%)`
    : `Progreso: ${pct}%`;

  document.getElementById(`${prefix}-stats`).innerHTML = `
    <div class="etl-stat"><span>Total</span><strong>${snap.total}</strong></div>
    <div class="etl-stat"><span>Procesados</span><strong>${snap.procesados}</strong></div>
    <div class="etl-stat ok"><span>Exitosos</span><strong>${snap.exitosos}</strong></div>
    <div class="etl-stat err"><span>Fallidos</span><strong>${snap.fallidos}</strong></div>
  `;

  document.getElementById(`${prefix}-logs`).innerHTML = (snap.logs || [])
    .slice(0, 40)
    .map((l) => `<div class="rpa-log-row"><span class="rpa-dot ${l.level}"></span><span>${escapeHtml(l.text)}</span></div>`)
    .join("");
}

function startRpaPolling() {
  clearInterval(rpaPollTimer);
  rpaPollTimer = setInterval(async () => {
    try {
      const res = await fetch("/api/rpa/status");
      const snap = await res.json();
      if (snap.tipo) renderRpaProgress(snap);
      if (!snap.running) {
        clearInterval(rpaPollTimer);
        if (snap.error_fatal) {
          showToast(snap.error_fatal);
          addLog("error", "RPA", snap.error_fatal);
        } else if (snap.finished) {
          showToast(`Proceso finalizado: ${snap.exitosos} exitosos, ${snap.fallidos} fallidos`);
          addLog("ok", "RPA", `Finalizado (${snap.tipo}): ${snap.exitosos} exitosos, ${snap.fallidos} fallidos.`);
        }
      }
    } catch (_) {
      clearInterval(rpaPollTimer);
    }
  }, 600);
}

async function cancelActiveRpa() {
  await fetch("/api/rpa/cancel", { method: "POST" });
  showToast("Deteniendo automatización...");
  addLog("warn", "RPA", "Cancelación solicitada por el usuario.");
}

document.getElementById("btn-cancel-formacion").addEventListener("click", cancelActiveRpa);
document.getElementById("btn-cancel-servicios").addEventListener("click", cancelActiveRpa);

document.getElementById("btn-form-start").addEventListener("click", async () => {
  const file = document.getElementById("form-file").files[0];
  const act = document.getElementById("form-url").value.trim();
  const visible = document.getElementById("form-visible").checked;
  const genOds = document.getElementById("form-gen-ods").checked;
  if (!file) {
    showToast("Selecciona primero el archivo de participantes");
    return;
  }
  if (!act) {
    showToast("Escribe el código o enlace de la actividad");
    document.getElementById("form-url").focus();
    return;
  }
  const bytes = await file.arrayBuffer();
  const sheet = document.getElementById("etl-sheet-select").value || "";
  const headers = {
    "Content-Type": "application/octet-stream",
    "X-Filename": encodeURIComponent(file.name),
    "X-Activity": encodeURIComponent(act),
    "X-Visible": String(visible),
    "X-Gen-Ods": String(genOds),
  };
  if (sheet) headers["X-Sheet"] = encodeURIComponent(sheet);

  const res = await fetch("/api/rpa/formacion", { method: "POST", headers, body: bytes });
  const data = await res.json();
  if (!data.ok) {
    showToast(data.message);
    addLog("error", "Formación", data.message);
    return;
  }
  showToast("Iniciando carga automática en InfoApp...");
  addLog("info", "Formación", `Lanzada carga RPA para actividad ${act} (${file.name}).`);
  document.getElementById("rpa-card-formacion").classList.remove("hidden");
  document.getElementById("rpa-card-formacion").scrollIntoView({ behavior: "smooth", block: "nearest" });
  startRpaPolling();
});

document.getElementById("btn-serv-hoy").addEventListener("click", () => {
  document.getElementById("serv-date").value = new Date().toISOString().slice(0, 10);
  showToast("Fecha actualizada a hoy");
});

document.getElementById("btn-serv-preview").addEventListener("click", async () => {
  const file = document.getElementById("serv-file").files[0];
  if (!file) {
    showToast("Selecciona primero el archivo de usuarios atendidos");
    return;
  }
  const btn = document.getElementById("btn-serv-preview");
  btn.disabled = true;
  try {
    const bytes = await file.arrayBuffer();
    const res = await fetch("/api/etl/preview?modo=servicios", {
      method: "POST",
      headers: {
        "Content-Type": "application/octet-stream",
        "X-Filename": encodeURIComponent(file.name),
      },
      body: bytes,
    });
    const data = await res.json();
    if (!data.ok) {
      showToast(data.message || "Error leyendo el listado");
      return;
    }
    const card = document.getElementById("serv-etl-card");
    card.classList.remove("hidden");
    document.getElementById("serv-etl-title").textContent = `Revisión para Servicios: ${data.archivo}`;
    document.getElementById("serv-etl-sub").textContent = `${data.resumen.total} usuario(s) con documento válido listo(s) para registrar.`;
    document.getElementById("serv-etl-stats").innerHTML = `
      <div class="etl-stat ok"><span>Listos</span><strong>${data.resumen.total}</strong></div>
      <div class="etl-stat"><span>Escolares / Menores</span><strong>${data.resumen.escolares}</strong></div>
      <div class="etl-stat"><span>Cedulados</span><strong>${data.resumen.total - data.resumen.escolares}</strong></div>
    `;
    const tbody = document.getElementById("serv-etl-tbody");
    tbody.innerHTML = data.participantes.length
      ? data.participantes
          .map((p) => {
            const doc = p.cedulado === "si" ? p.cedula : p.cedula_escolar || `Rep: ${p.cedula_padre}`;
            return `<tr>
              <td>${p.fila_origen}</td>
              <td><strong>${escapeHtml(p.nombre)}</strong> ${escapeHtml(p.apellido)}</td>
              <td>${escapeHtml(doc)}</td>
              <td>${escapeHtml(p.nacimiento || "—")}</td>
              <td>${escapeHtml(p.genero)}</td>
              <td>${escapeHtml(p.telefono)}</td>
            </tr>`;
          })
          .join("")
      : `<tr><td colspan="6" style="text-align:center;color:#64748B;padding:16px;">No hay usuarios con documento válido.</td></tr>`;
    card.scrollIntoView({ behavior: "smooth", block: "nearest" });
  } catch (err) {
    showToast("Error al analizar el listado");
  } finally {
    btn.disabled = false;
  }
});

document.getElementById("btn-serv-start").addEventListener("click", async () => {
  const file = document.getElementById("serv-file").files[0];
  const fecha = document.getElementById("serv-date").value;
  const tipo = document.getElementById("serv-tipo").value;
  const visible = document.getElementById("serv-visible").checked;
  if (!file) {
    showToast("Selecciona primero el archivo de usuarios atendidos");
    return;
  }
  const bytes = await file.arrayBuffer();
  const res = await fetch("/api/rpa/servicios", {
    method: "POST",
    headers: {
      "Content-Type": "application/octet-stream",
      "X-Filename": encodeURIComponent(file.name),
      "X-Fecha": encodeURIComponent(fecha),
      "X-Tipo": encodeURIComponent(tipo),
      "X-Visible": String(visible),
    },
    body: bytes,
  });
  const data = await res.json();
  if (!data.ok) {
    showToast(data.message);
    addLog("error", "Servicios", data.message);
    return;
  }
  showToast("Iniciando registro de servicios en InfoApp...");
  addLog("info", "Servicios", `Lanzado registro RPA (${tipo} · ${fecha}).`);
  document.getElementById("rpa-card-servicios").classList.remove("hidden");
  document.getElementById("rpa-card-servicios").scrollIntoView({ behavior: "smooth", block: "nearest" });
  startRpaPolling();
});

document.getElementById("btn-save-ficha").addEventListener("click", async () => {
  await persistConfig(true);
  showToast("Ficha formativa guardada");
  addLog("ok", "Planillas", "Ficha formativa del acta guardada.");
});

// Generación real de planillas oficiales (.ods / .xlsx) en Rust
document.getElementById("btn-plan-generate").addEventListener("click", async (e) => {
  const file = document.getElementById("plan-file").files[0];
  const act = document.getElementById("plan-actividad").value.trim() || "general";
  const fmt = document.getElementById("plan-formato").value;
  if (!file) {
    showToast("Selecciona primero el archivo fuente de participantes");
    return;
  }
  const btn = e.currentTarget;
  btn.disabled = true;
  try {
    await persistConfig(true);
    const bytes = await file.arrayBuffer();
    const res = await fetch("/api/planillas/generar", {
      method: "POST",
      headers: {
        "Content-Type": "application/octet-stream",
        "X-Filename": encodeURIComponent(file.name),
        "X-Activity": encodeURIComponent(act),
        "X-Format": fmt,
      },
      body: bytes,
    });
    if (!res.ok) {
      const err = await res.json().catch(() => ({ message: "Error generando la planilla" }));
      showToast(err.message);
      addLog("error", "Planillas", err.message);
      return;
    }
    const outName = res.headers.get("X-Generated-Filename") || `Planilla_Participantes_Actividad_${act}.${fmt}`;
    const blob = await res.blob();
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = outName;
    document.body.appendChild(a);
    a.click();
    a.remove();
    URL.revokeObjectURL(url);
    showToast(`Planilla oficial generada: ${outName}`);
    addLog("ok", "Planillas", `Generada y guardada en Planillas/${outName}`);
  } catch (err) {
    showToast("Error generando la planilla");
    addLog("error", "Planillas", `Error: ${err}`);
  } finally {
    btn.disabled = false;
  }
});

// ============================================================================
// AUDITORÍA Y REPORTES EN VIVO (4 KPIs + PESTAÑAS + CACHÉ + EXPORTACIÓN)
// ============================================================================
let audPollTimer = null;
const audState = {
  lastSnap: null,
  tab: "actividades",
  search: "",
};

function renderAuditoriaTable() {
  const snap = audState.lastSnap;
  const thead = document.getElementById("aud-thead");
  const tbody = document.getElementById("aud-tbody");
  const q = audState.search.trim().toLowerCase();

  if (!snap || (!snap.actividades?.length && !snap.servicios?.length && !snap.resumen_facilitadores?.length)) {
    document.getElementById("aud-toolbar").classList.add("hidden");
    document.getElementById("aud-table-wrap").classList.add("hidden");
    return;
  }

  document.getElementById("aud-toolbar").classList.remove("hidden");
  document.getElementById("aud-table-wrap").classList.remove("hidden");

  if (audState.tab === "servicios") {
    thead.innerHTML = `<tr>
      <th>Fecha</th><th>Servicio / Trámite</th><th>Cédula</th><th>Usuario atendido</th><th>Profesión</th><th>Sede</th>
    </tr>`;
    const rows = (snap.servicios || []).filter(
      (s) =>
        !q ||
        `${s.fecha} ${s.servicio} ${s.cedula} ${s.usuario} ${s.info_id}`.toLowerCase().includes(q)
    );
    tbody.innerHTML = rows.length
      ? rows
          .map(
            (s) => `<tr>
            <td>${escapeHtml(s.fecha)}</td>
            <td><strong>${escapeHtml(s.servicio)}</strong></td>
            <td>${escapeHtml(s.cedula)}</td>
            <td>${escapeHtml(s.usuario)}</td>
            <td>${escapeHtml(s.profesion)}</td>
            <td>${escapeHtml(s.info_id || "—")}</td>
          </tr>`
          )
          .join("")
      : `<tr><td colspan="6" style="text-align:center;color:#64748B;padding:18px;">No hay servicios que coincidan con la búsqueda.</td></tr>`;
    return;
  }

  if (audState.tab === "facilitadores") {
    thead.innerHTML = `<tr>
      <th>UID</th><th>Facilitador / Responsable</th><th>Sede</th><th>Form.</th><th>Formados</th><th>Prod.</th><th>Otras</th><th>Serv.</th><th>Total Act.</th>
    </tr>`;
    const rows = (snap.resumen_facilitadores || []).filter(
      (f) => !q || `${f.uid} ${f.nombre} ${f.info_id}`.toLowerCase().includes(q)
    );
    tbody.innerHTML = rows.length
      ? rows
          .map(
            (f) => `<tr>
            <td>${escapeHtml(f.uid)}</td>
            <td><strong>${escapeHtml(f.nombre)}</strong></td>
            <td>${escapeHtml(f.info_id)}</td>
            <td>${f.formaciones}</td>
            <td><strong>${f.estudiantes}</strong></td>
            <td>${f.productos}</td>
            <td>${f.otras}</td>
            <td>${f.servicios}</td>
            <td><strong>${f.total_act}</strong></td>
          </tr>`
          )
          .join("")
      : `<tr><td colspan="9" style="text-align:center;color:#64748B;padding:18px;">Sin facilitadores en este filtro.</td></tr>`;
    return;
  }

  // Pestaña Actividades (distingue claramente Formación vs Producto vs Otras)
  thead.innerHTML = `<tr>
    <th>Fecha</th><th>Tipo</th><th>Título / Área</th><th>Facilitador / Sede</th><th>Formados</th><th>Prod.</th>
  </tr>`;
  const rows = (snap.actividades || []).filter(
    (a) =>
      !q ||
      `${a.fecha} ${a.tipo_label} ${a.titulo} ${a.dimensiones} ${a.responsable} ${a.info_id}`
        .toLowerCase()
        .includes(q)
  );
  tbody.innerHTML = rows.length
    ? rows
        .map((a) => {
          const isForm = a.tipo_clasificacion === "formacion";
          const isProd = a.tipo_clasificacion === "producto";
          const badgeClass = isForm ? "pill-ok" : isProd ? "pill-blue" : "pill-muted";
          const partCell = isForm
            ? `<strong>${a.participantes}</strong>`
            : `<span class="muted-cell">No formación${a.participantes ? ` (${a.participantes})` : ""}</span>`;
          return `<tr>
            <td>${escapeHtml(a.fecha)}</td>
            <td><span class="pill ${badgeClass}">${escapeHtml(a.tipo_label || "Actividad")}</span></td>
            <td><strong>${escapeHtml(a.titulo)}</strong><br><small class="muted-cell">${escapeHtml(a.area || a.linea_accion)}</small></td>
            <td>${escapeHtml(a.responsable)}${a.info_id ? ` · ${escapeHtml(a.info_id)}` : ""}</td>
            <td>${partCell}</td>
            <td>${a.productos}</td>
          </tr>`;
        })
        .join("")
    : `<tr><td colspan="6" style="text-align:center;color:#64748B;padding:18px;">No hay actividades que coincidan con la búsqueda.</td></tr>`;
}

function renderAuditoriaStatus(snap) {
  audState.lastSnap = snap;
  const card = document.getElementById("aud-results-card");
  const btn = document.getElementById("btn-aud-generate");
  const btnCancel = document.getElementById("btn-cancel-auditoria");
  const exportBtns = document.getElementById("aud-export-btns");
  const diagBanner = document.getElementById("aud-diag-banner");

  card.classList.remove("hidden");
  btn.disabled = snap.running;
  btnCancel.classList.toggle("hidden", !snap.running);
  document.getElementById("aud-res-title").textContent = snap.paso_actual || "Auditoría";
  document.getElementById("aud-res-sub").textContent = snap.error_fatal
    ? snap.error_fatal
    : `${snap.criterio_label}${snap.motor_usado ? ` · Motor: ${snap.motor_usado}` : ""}`;

  const nForm = snap.total_formaciones || 0;
  const nProd = snap.total_productos || 0;
  const nOtr = snap.total_otras || 0;
  const estReal = snap.total_estudiantes ?? snap.total_participantes ?? 0;
  const prom = nForm > 0 ? (estReal / nForm).toFixed(1) : "0.0";
  const conc = snap.conciliacion || { cuadra: true, dictamen: "—", hallazgos: [] };
  const concClass = snap.running
    ? ""
    : snap.total_actividades === 0 && (snap.total_servicios || 0) === 0
    ? ""
    : conc.cuadra
    ? "ok"
    : "err";

  document.getElementById("aud-res-stats").innerHTML = `
    <div class="aud-kpi-card">
      <span>Total actividades</span>
      <strong>${snap.total_actividades}</strong>
      <small>${nForm} Form · ${nProd} Prod · ${nOtr} Otras (${snap.sedes_unicas || 0} sede)</small>
    </div>
    <div class="aud-kpi-card ok">
      <span>Formados reales</span>
      <strong>${estReal}</strong>
      <small>Solo línea de formación (Prom: ${prom}/aula)</small>
    </div>
    <div class="aud-kpi-card">
      <span>Servicios brindados</span>
      <strong>${snap.total_servicios || 0}</strong>
      <small>${snap.cedulados_serv || 0} cedulados · ${snap.no_cedulados_serv || 0} s/c</small>
    </div>
    <div class="aud-kpi-card ${concClass}">
      <span>Estado de cuadre</span>
      <strong>${snap.running ? "..." : conc.cuadra ? "100%" : `${(conc.hallazgos || []).length} hallazgo(s)`}</strong>
      <small>${escapeHtml(conc.dictamen || "Verificando")}</small>
    </div>
  `;

  if (!snap.running && snap.diagnostico && snap.diagnostico.sin_participantes_count > 0) {
    diagBanner.className = "result-box";
    diagBanner.textContent = `Diagnóstico preventivo: ${snap.diagnostico.mensaje}`;
  } else {
    diagBanner.className = "result-box hidden";
  }

  const hasData = Boolean(
    (snap.actividades && snap.actividades.length) ||
    (snap.servicios && snap.servicios.length)
  );
  exportBtns.classList.toggle("hidden", !hasData);
  renderAuditoriaTable();
}

document.querySelectorAll("#aud-tabs .etl-tab").forEach((tab) => {
  tab.addEventListener("click", () => {
    audState.tab = tab.dataset.audTab;
    document.querySelectorAll("#aud-tabs .etl-tab").forEach((t) => t.classList.remove("active"));
    tab.classList.add("active");
    renderAuditoriaTable();
  });
});

document.getElementById("aud-search").addEventListener("input", (e) => {
  audState.search = e.target.value;
  renderAuditoriaTable();
});

document.getElementById("btn-aud-cache").addEventListener("click", async () => {
  const res = await fetch("/api/auditoria/cache");
  if (!res.ok) {
    const err = await res.json().catch(() => ({ message: "No hay consulta en caché todavía" }));
    showToast(err.message);
    return;
  }
  const snap = await res.json();
  renderAuditoriaStatus(snap);
  document.getElementById("aud-results-card").scrollIntoView({ behavior: "smooth", block: "nearest" });
  showToast("Última consulta restaurada desde caché");
  addLog("ok", "Reportes", "Auditoría restaurada desde caché local.");
});

document.getElementById("btn-cancel-auditoria").addEventListener("click", async () => {
  await fetch("/api/auditoria/cancel", { method: "POST" });
  showToast("Cancelando consulta...");
  addLog("warn", "Reportes", "Cancelación de auditoría solicitada.");
});

document.getElementById("btn-aud-generate").addEventListener("click", async () => {
  const modo = document.getElementById("aud-modo").value;
  const criterio = modo === "estado"
    ? document.getElementById("aud-criterio-estado").value
    : document.getElementById("aud-criterio").value.trim();
  const elDesde = document.getElementById("aud-desde");
  const elHasta = document.getElementById("aud-hasta");
  const desde = elDesde.value;
  const hasta = elHasta.value;
  const rapido = document.getElementById("aud-modo-rapido").checked;
  const rolAuditor = document.getElementById("aud-rol-auditor").checked;

  elDesde.classList.remove("invalid");
  elHasta.classList.remove("invalid");

  if (!criterio) {
    showToast("Escribe el criterio de búsqueda");
    document.getElementById("aud-criterio").focus();
    return;
  }
  if (desde && hasta && desde > hasta) {
    elDesde.classList.add("invalid");
    elHasta.classList.add("invalid");
    showToast("La fecha 'Desde' no puede ser posterior a 'Hasta'");
    elDesde.focus();
    return;
  }

  const res = await fetch("/api/auditoria/ejecutar", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ modo, criterio, desde, hasta, modo_rapido: rapido, rol_auditor: rolAuditor }),
  });
  const data = await res.json();
  if (!data.ok) {
    showToast(data.message);
    addLog("error", "Reportes", data.message);
    return;
  }
  showToast("Consultando reportes en InfoApp...");
  addLog("info", "Reportes", `Auditoría lanzada (${modo}=${criterio}, ${desde}..${hasta}, rápido=${rapido}, auditor=${rolAuditor}).`);
  document.getElementById("aud-results-card").classList.remove("hidden");
  document.getElementById("aud-results-card").scrollIntoView({ behavior: "smooth", block: "nearest" });

  clearInterval(audPollTimer);
  audPollTimer = setInterval(async () => {
    try {
      const r = await fetch("/api/auditoria/status");
      const snap = await r.json();
      renderAuditoriaStatus(snap);
      if (!snap.running) {
        clearInterval(audPollTimer);
        if (snap.error_fatal) {
          showToast(snap.error_fatal);
          addLog("error", "Reportes", snap.error_fatal);
        } else {
          showToast(`Auditoría lista: ${snap.total_actividades} act · ${snap.total_estudiantes} formados`);
          addLog(
            "ok",
            "Reportes",
            `Completado (${snap.motor_usado}): ${snap.total_actividades} actividades, ${snap.total_estudiantes} formados en ${snap.total_formaciones} aulas, ${snap.total_servicios} servicios.`
          );
        }
      }
    } catch (_) {
      clearInterval(audPollTimer);
    }
  }, 700);
});

// Cerrar JsBOT e intentar cerrar solo esta pestaña
document.getElementById("btn-shutdown").addEventListener("click", async () => {
  try {
    await fetch("/api/shutdown", { method: "POST", keepalive: true });
  } catch (_) {}

  window.open("", "_self");
  window.close();

  setTimeout(() => {
    document.body.innerHTML = `
      <div style="display:grid;place-items:center;height:100vh;text-align:center;padding:24px;background:#F5F7FB;color:#0F172A;">
        <div style="max-width:420px;background:#FFFFFF;padding:32px;border-radius:16px;border:1px solid #E2E8F0;box-shadow:0 8px 24px rgba(15,23,42,0.06);">
          <img src="/robot_logo.png" alt="JsBOT" style="width:48px;height:48px;margin-bottom:12px;" />
          <h1 style="margin:0 0 8px;font-size:1.3rem;">JsBOT detenido</h1>
          <p style="color:#64748B;margin:0;font-size:0.9rem;">El asistente se cerró correctamente. Si tu navegador no cerró esta pestaña automáticamente, puedes cerrarla con <strong>Ctrl + W</strong>.</p>
        </div>
      </div>
    `;
  }, 250);
});

loadStatus();
