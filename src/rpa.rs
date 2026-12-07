use crate::browsers::DetectedBrowser;
use crate::config::{
    resolve_activity_url, DatosActividad, InfocentroConfig, INFOAPP_SERVICES_URL, INFOAPP_URL,
    INFOAPP_USERFORM_URL, SERVICIO_POR_DEFECTO,
};
use crate::etl::{fecha_actual_ymd, solo_digitos, Participante};
use serde::Serialize;
use serde_json::{json, Value};
use std::io::{BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Serialize)]
pub struct RpaLogEntry {
    pub level: String, // "ok" | "info" | "warn" | "error"
    pub text: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct RpaProgress {
    pub running: bool,
    pub finished: bool,
    pub tipo: String, // "formacion" | "servicios" | ""
    pub total: usize,
    pub procesados: usize,
    pub exitosos: usize,
    pub fallidos: usize,
    pub paso_actual: String,
    pub participante_actual: String,
    pub logs: Vec<RpaLogEntry>,
    pub planilla_generada: Option<String>,
    pub error_fatal: Option<String>,
}

impl Default for RpaProgress {
    fn default() -> Self {
        Self {
            running: false,
            finished: false,
            tipo: String::new(),
            total: 0,
            procesados: 0,
            exitosos: 0,
            fallidos: 0,
            paso_actual: String::new(),
            participante_actual: String::new(),
            logs: Vec::new(),
            planilla_generada: None,
            error_fatal: None,
        }
    }
}

pub struct RpaManager {
    pub progress: Mutex<RpaProgress>,
    pub cancel_flag: AtomicBool,
}

impl RpaManager {
    pub fn new() -> Self {
        Self {
            progress: Mutex::new(RpaProgress::default()),
            cancel_flag: AtomicBool::new(false),
        }
    }

    pub fn push_log(&self, level: &str, text: impl Into<String>) {
        let mut p = self.progress.lock().unwrap();
        p.logs.insert(
            0,
            RpaLogEntry {
                level: level.to_string(),
                text: text.into(),
            },
        );
        if p.logs.len() > 150 {
            p.logs.pop();
        }
    }

    pub fn set_step(&self, step: impl Into<String>) {
        self.progress.lock().unwrap().paso_actual = step.into();
    }
}

// ============================================================================
// CLIENTE WEBSOCKET RFC 6455 + CDP EN RUST PURO (ZERO DEPENDENCIAS EXTERNAS)
// ============================================================================
pub(crate) struct CdpClient {
    stream: TcpStream,
    next_id: u64,
    child: Child,
    profile_dir: std::path::PathBuf,
}

impl CdpClient {
    pub(crate) fn launch_and_connect(browser: &DetectedBrowser, visible: bool) -> Result<Self, String> {
        if !browser.cdp_supported {
            return Err(format!(
                "{} no soporta control directo CDP. Selecciona Edge, Chrome, Brave, Opera o Chromium en Diagnóstico.",
                browser.name
            ));
        }

        let listener = TcpListener::bind("127.0.0.1:0")
            .map_err(|e| format!("No se pudo reservar puerto CDP: {}", e))?;
        let port = listener
            .local_addr()
            .map_err(|e| e.to_string())?
            .port();
        drop(listener);

        // Perfil temporal aislado por sesión (evita bloqueos de perfil entre ejecuciones consecutivas en Edge/Chrome)
        let profile_dir = std::env::temp_dir().join(format!("jsbot_rpa_profile_{}", port));
        let _ = std::fs::create_dir_all(&profile_dir);

        let mut cmd = Command::new(&browser.path);
        cmd.arg(format!("--remote-debugging-port={}", port))
            .arg(format!("--user-data-dir={}", profile_dir.display()))
            .arg("--no-first-run")
            .arg("--no-default-browser-check")
            .arg("--disable-popup-blocking")
            .arg("--disable-extensions")
            .arg("--disable-sync")
            .arg("--disable-background-networking")
            .arg("--disable-features=msEdgeFirstRunExperience,StartupBoost")
            .stdout(Stdio::null())
            .stderr(Stdio::null());

        if visible {
            cmd.arg("--start-maximized");
        } else {
            cmd.arg("--headless=new");
        }
        #[cfg(target_os = "windows")]
        if !visible {
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        #[cfg(target_os = "linux")]
        {
            cmd.arg("--no-sandbox").arg("--disable-dev-shm-usage");
        }

        cmd.arg("about:blank");

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("No se pudo iniciar {}: {}", browser.name, e))?;

        // Esperar a que /json/list publique una pestaña (detectando salida prematura del proceso)
        let mut ws_path: Option<String> = None;
        for _ in 0..50 {
            thread::sleep(Duration::from_millis(200));
            if let Some(path) = fetch_first_page_ws_path(port) {
                ws_path = Some(path);
                break;
            }
            if let Ok(Some(status)) = child.try_wait() {
                let _ = std::fs::remove_dir_all(&profile_dir);
                return Err(format!(
                    "{} se cerró inesperadamente al iniciar (código {:?}).",
                    browser.name,
                    status.code()
                ));
            }
        }

        let ws_path = match ws_path {
            Some(p) => p,
            None => {
                let _ = child.kill();
                let _ = std::fs::remove_dir_all(&profile_dir);
                return Err(format!(
                    "{} no habilitó el canal de control en el puerto {} tras 10 segundos.",
                    browser.name, port
                ));
            }
        };

        let mut stream = TcpStream::connect(("127.0.0.1", port))
            .map_err(|e| format!("Error conectando al WebSocket CDP: {}", e))?;
        let _ = stream.set_read_timeout(Some(Duration::from_secs(20)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));

        // Handshake WebSocket RFC 6455
        let handshake = format!(
            "GET {} HTTP/1.1\r\n\
             Host: 127.0.0.1:{}\r\n\
             Upgrade: websocket\r\n\
             Connection: Upgrade\r\n\
             Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\
             Sec-WebSocket-Version: 13\r\n\r\n",
            ws_path, port
        );
        stream
            .write_all(handshake.as_bytes())
            .map_err(|e| format!("Error en handshake WebSocket: {}", e))?;

        // Leer encabezados de respuesta HTTP 101
        let mut header_buf = Vec::new();
        let mut byte = [0u8; 1];
        loop {
            stream
                .read_exact(&mut byte)
                .map_err(|e| format!("Error leyendo respuesta WebSocket: {}", e))?;
            header_buf.push(byte[0]);
            if header_buf.ends_with(b"\r\n\r\n") || header_buf.len() > 8192 {
                break;
            }
        }
        let header_str = String::from_utf8_lossy(&header_buf);
        if !header_str.contains("101") {
            let _ = child.kill();
            let _ = std::fs::remove_dir_all(&profile_dir);
            return Err("El navegador rechazó la conexión WebSocket CDP.".into());
        }

        let mut client = Self {
            stream,
            next_id: 1,
            child,
            profile_dir,
        };
        let _ = client.send_cmd("Page.enable", json!({}));
        let _ = client.send_cmd("Runtime.enable", json!({}));
        Ok(client)
    }

    fn ws_write_text(&mut self, text: &str) -> Result<(), String> {
        let payload = text.as_bytes();
        let len = payload.len();
        let mut frame = Vec::with_capacity(len + 14);
        frame.push(0x81); // FIN + Text opcode
        if len < 126 {
            frame.push(0x80 | (len as u8));
        } else if len <= 65535 {
            frame.push(0x80 | 126);
            frame.extend_from_slice(&(len as u16).to_be_bytes());
        } else {
            frame.push(0x80 | 127);
            frame.extend_from_slice(&(len as u64).to_be_bytes());
        }
        // Mask key (RFC 6455 requiere masking cliente -> servidor)
        let mask = [0x37u8, 0xFA, 0x21, 0x3D];
        frame.extend_from_slice(&mask);
        for (i, &b) in payload.iter().enumerate() {
            frame.push(b ^ mask[i & 3]);
        }
        self.stream
            .write_all(&frame)
            .map_err(|e| format!("Error enviando comando CDP: {}", e))
    }

    fn ws_read_text(&mut self) -> Result<String, String> {
        let mut assembled = Vec::new();
        loop {
            let mut hdr = [0u8; 2];
            self.stream
                .read_exact(&mut hdr)
                .map_err(|e| format!("Error leyendo respuesta CDP: {}", e))?;
            let fin = (hdr[0] & 0x80) != 0;
            let opcode = hdr[0] & 0x0F;
            let masked = (hdr[1] & 0x80) != 0;
            let mut plen = (hdr[1] & 0x7F) as u64;

            if plen == 126 {
                let mut ext = [0u8; 2];
                self.stream.read_exact(&mut ext).map_err(|e| e.to_string())?;
                plen = u16::from_be_bytes(ext) as u64;
            } else if plen == 127 {
                let mut ext = [0u8; 8];
                self.stream.read_exact(&mut ext).map_err(|e| e.to_string())?;
                plen = u64::from_be_bytes(ext);
            }

            let mut mask = [0u8; 4];
            if masked {
                self.stream.read_exact(&mut mask).map_err(|e| e.to_string())?;
            }

            let mut data = vec![0u8; plen as usize];
            if plen > 0 {
                self.stream.read_exact(&mut data).map_err(|e| e.to_string())?;
                if masked {
                    for (i, b) in data.iter_mut().enumerate() {
                        *b ^= mask[i & 3];
                    }
                }
            }

            match opcode {
                0x8 => return Err("El navegador cerró la conexión CDP.".into()),
                0x9 => {
                    // Ping -> responder Pong
                    let mut pong = vec![0x8A, 0x80, 0, 0, 0, 0];
                    let _ = self.stream.write_all(&mut pong);
                }
                0xA => {} // Pong -> ignorar
                0x0 | 0x1 | 0x2 => {
                    assembled.extend_from_slice(&data);
                    if fin {
                        return String::from_utf8(assembled)
                            .map_err(|e| format!("UTF-8 inválido en CDP: {}", e));
                    }
                }
                _ => {}
            }
        }
    }

    fn send_cmd(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let id = self.next_id;
        self.next_id += 1;
        let msg = json!({ "id": id, "method": method, "params": params });
        self.ws_write_text(&msg.to_string())?;

        // Leer mensajes hasta encontrar la respuesta con nuestro id (ignorando eventos asíncronos)
        let deadline = Instant::now() + Duration::from_secs(20);
        while Instant::now() < deadline {
            let txt = self.ws_read_text()?;
            if let Ok(val) = serde_json::from_str::<Value>(&txt) {
                if val.get("id").and_then(|v| v.as_u64()) == Some(id) {
                    if let Some(err) = val.get("error") {
                        return Err(format!("CDP error: {}", err));
                    }
                    return Ok(val.get("result").cloned().unwrap_or(Value::Null));
                }
            }
        }
        Err(format!("Tiempo de espera agotado ejecutando {}", method))
    }

    pub(crate) fn eval_js(&mut self, expr: &str) -> Result<Value, String> {
        let res = self.send_cmd(
            "Runtime.evaluate",
            json!({
                "expression": expr,
                "returnByValue": true,
                "awaitPromise": true
            }),
        )?;
        Ok(res
            .get("result")
            .and_then(|r| r.get("value"))
            .cloned()
            .unwrap_or(Value::Null))
    }

    pub(crate) fn navigate(&mut self, url: &str) -> Result<(), String> {
        self.send_cmd("Page.navigate", json!({ "url": url }))?;
        thread::sleep(Duration::from_millis(900));
        for _ in 0..35 {
            if let Ok(Value::String(s)) = self.eval_js("document.readyState") {
                if s == "interactive" || s == "complete" {
                    break;
                }
            }
            thread::sleep(Duration::from_millis(250));
        }
        self.wait_ajax(10);
        Ok(())
    }

    fn limpiar_overlays(&mut self) {
        let _ = self.eval_js(
            "document.querySelectorAll('#cover-spin, .toastify, .alert, .badge, .modal-backdrop, .loading, .swal2-container').forEach(e => { e.style.display='none'; e.remove(); });",
        );
    }

    fn wait_ajax(&mut self, timeout_secs: u64) {
        let deadline = Instant::now() + Duration::from_secs(timeout_secs);
        while Instant::now() < deadline {
            let ready = self
                .eval_js(
                    "(() => { \
                        let s = document.getElementById('cover-spin'); \
                        let okS = !s || s.style.display === 'none' || getComputedStyle(s).display === 'none'; \
                        let okJ = (typeof window.jQuery !== 'undefined') ? (window.jQuery.active === 0) : true; \
                        return okS && okJ; \
                    })()",
                )
                .ok()
                .and_then(|v| v.as_bool())
                .unwrap_or(true);
            if ready {
                break;
            }
            thread::sleep(Duration::from_millis(250));
        }
        self.limpiar_overlays();
    }
}

impl Drop for CdpClient {
    fn drop(&mut self) {
        // Cierre limpio por CDP para cerrar también todos los procesos hijos de Edge/Chrome
        let _ = self.ws_write_text(r#"{"id":999999,"method":"Browser.close","params":{}}"#);
        thread::sleep(Duration::from_millis(250));
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.profile_dir);
    }
}

fn fetch_first_page_ws_path(port: u16) -> Option<String> {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).ok()?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let req = format!(
        "GET /json/list HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\n\r\n",
        port
    );
    stream.write_all(req.as_bytes()).ok()?;

    let mut reader = BufReader::new(stream);
    let mut raw = String::new();
    let _ = reader.read_to_string(&mut raw);
    let body = raw.split("\r\n\r\n").nth(1)?;
    let arr: Vec<Value> = serde_json::from_str(body).ok()?;
    let target = arr
        .iter()
        .find(|t| t.get("type").and_then(|v| v.as_str()) == Some("page"))?;
    let ws_url = target.get("webSocketDebuggerUrl")?.as_str()?;
    // Extraer solo la ruta "/devtools/page/..."
    let idx = ws_url.find("/devtools/")?;
    Some(ws_url[idx..].to_string())
}

// ============================================================================
// FLUJOS DE AUTOMATIZACIÓN INFOAPP (LOGIN, FORMACIÓN Y SERVICIOS)
// ============================================================================
pub(crate) fn realizar_login(cdp: &mut CdpClient, usuario: &str, clave: &str) -> Result<(), String> {
    cdp.navigate(INFOAPP_URL)?;

    let user_js = serde_json::to_string(usuario).unwrap_or_else(|_| "\"\"".into());
    let pass_js = serde_json::to_string(clave).unwrap_or_else(|_| "\"\"".into());

    // Esperar brevemente a que el DOM del formulario de login termine de pintarse (importante en modo visible)
    let mut needs_login = false;
    for _ in 0..15 {
        if cdp
            .eval_js("Boolean(document.querySelector(\"input[name='email'], input#email\"))")
            .ok()
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
        {
            needs_login = true;
            break;
        }
        // Si ya estamos autenticados (hay tabla o menú de admin), salir de inmediato
        if cdp
            .eval_js("Boolean(document.querySelector('.sidebar, nav, .main-panel, a[href*=\"logout\"]'))")
            .ok()
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
        {
            break;
        }
        thread::sleep(Duration::from_millis(200));
    }

    if needs_login {
        let script = format!(
            "(() => {{ \
                const u = document.querySelector(\"input[name='email'], input#email\"); \
                const p = document.querySelector(\"input[name='password'], input#password\"); \
                if (u) {{ u.focus(); u.value = {u}; u.dispatchEvent(new Event('input', {{bubbles:true}})); u.dispatchEvent(new Event('change', {{bubbles:true}})); }} \
                if (p) {{ p.focus(); p.value = {p}; p.dispatchEvent(new Event('input', {{bubbles:true}})); p.dispatchEvent(new Event('change', {{bubbles:true}})); }} \
                const btn = document.querySelector(\"input[value*='Iniciar'], input[type='submit'], button[type='submit']\"); \
                if (btn) btn.click(); \
                else {{ const f = document.querySelector('form'); if (f) f.submit(); }} \
                return true; \
            }})()",
            u = user_js,
            p = pass_js
        );
        let _ = cdp.eval_js(&script);

        // Esperar activamente hasta 15s a que complete el POST y desaparezca el formulario de login
        // (sin interrumpir la redirección PHP con un navigate prematuro)
        let deadline = Instant::now() + Duration::from_secs(15);
        while Instant::now() < deadline {
            thread::sleep(Duration::from_millis(400));
            let ready = cdp
                .eval_js("document.readyState === 'complete' && !document.querySelector(\"input[name='email'], input#email\")")
                .ok()
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            if ready {
                break;
            }
        }
        cdp.wait_ajax(10);
    }

    let still_login = cdp
        .eval_js("Boolean(document.querySelector(\"input[name='email'], input#email\"))")?
        .as_bool()
        .unwrap_or(false);

    if still_login {
        return Err(
            "No se pudo iniciar sesión en InfoApp. Verifica tu usuario, contraseña o conexión a internet."
                .into(),
        );
    }
    Ok(())
}

fn split_two_parts(s: &str) -> (String, String) {
    let parts: Vec<&str> = s.split_whitespace().collect();
    if parts.is_empty() {
        (String::new(), String::new())
    } else if parts.len() == 1 {
        (parts[0].to_string(), String::new())
    } else {
        (parts[0].to_string(), parts[1..].join(" "))
    }
}

fn calcular_edad_dinamica(p: &Participante) -> i32 {
    if let Some(e) = p.edad {
        if e > 0 {
            return e;
        }
    }
    if p.nacimiento.len() == 10 {
        if let (Ok(by), Ok(bm), Ok(bd)) = (
            p.nacimiento[..4].parse::<i32>(),
            p.nacimiento[5..7].parse::<u32>(),
            p.nacimiento[8..10].parse::<u32>(),
        ) {
            let (hy, hm, hd) = fecha_actual_ymd();
            let mut age = hy - by;
            if (hm, hd) < (bm, bd) {
                age -= 1;
            }
            if age >= 0 {
                return age;
            }
        }
    }
    10
}

fn guardar_checkpoint_json(tipo: &str, id_ref: &str, idx: usize, total: usize) {
    let dir = std::path::PathBuf::from("logs");
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join(format!("session_state_{}.json", tipo));
    let tmp = dir.join(format!("session_state_{}.json.tmp", tipo));
    let payload = json!({
        "tipo": tipo,
        "id_ref": id_ref,
        "indice_ultimo_procesado": idx,
        "total": total,
    });
    if let Ok(s) = serde_json::to_string_pretty(&payload) {
        if std::fs::write(&tmp, s).is_ok() {
            let _ = std::fs::rename(&tmp, &path);
        }
    }
}

fn limpiar_checkpoint_json(tipo: &str) {
    let path = std::path::PathBuf::from("logs").join(format!("session_state_{}.json", tipo));
    let _ = std::fs::remove_file(path);
}

fn asegurar_sesion_cdp(cdp: &mut CdpClient, usuario: &str, clave: &str) -> Result<(), String> {
    let url = cdp
        .eval_js("window.location.href || ''")
        .ok()
        .and_then(|v| v.as_str().map(str::to_lowercase))
        .unwrap_or_default();
    if url.contains("login") || url.contains("acceder") {
        realizar_login(cdp, usuario, clave)?;
    }
    Ok(())
}

fn registrar_participante_formacion(
    cdp: &mut CdpClient,
    p: &Participante,
    url_actividad: &str,
) -> Result<(), String> {
    // Bloqueo preventivo si no posee documento propio ni de representante
    if p.cedula.trim().is_empty()
        && p.cedula_escolar.trim().is_empty()
        && p.cedula_padre.trim().is_empty()
    {
        return Err("Participante sin documento propio ni de representante.".into());
    }

    let current_url = cdp
        .eval_js("window.location.href || ''")
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default();
    if !current_url.contains("id_activity") {
        cdp.navigate(url_actividad)?;
    }

    let doc_sin_prefijo = solo_digitos(&p.cedula);
    let doc_v_o_raw = if !p.cedula.is_empty() {
        p.cedula.trim_start_matches("V-").trim_start_matches("E-").to_string()
    } else {
        doc_sin_prefijo.clone()
    };

    let (has_doc, doc_id, ced_esc, parent_dni, child_num, parent_ref, tipo_busq, ced_busq) =
        if p.cedulado == "si" && !p.cedula.is_empty() {
            (
                "Si",
                doc_v_o_raw.clone(),
                String::new(),
                "No aplica".to_string(),
                String::new(),
                "No aplica".to_string(),
                "document_id",
                doc_v_o_raw.clone(),
            )
        } else if p.cedulado == "escolar" && !p.cedula_escolar.is_empty() {
            (
                "Cédula escolar",
                String::new(),
                p.cedula_escolar.clone(),
                "No aplica".to_string(),
                String::new(),
                "No aplica".to_string(),
                "cedula_escolar",
                p.cedula_escolar.clone(),
            )
        } else {
            let pref = if p.cedula_padre.is_empty() {
                "No aplica".to_string()
            } else {
                format!("{}1", p.cedula_padre)
            };
            (
                "No/No escolarizado",
                "No escolarizado".to_string(),
                String::new(),
                p.cedula_padre.clone(),
                "1".to_string(),
                pref.clone(),
                "parent_ref", // Paridad exacta con automatizador_web.py:159
                p.cedula_padre.clone(),
            )
        };

    // 1. Buscar participante existente en InfoApp
    let search_js = format!(
        "(() => {{ \
            const sf = document.getElementById('search_field'); \
            const qp = document.getElementById('q_participante'); \
            if (sf) sf.value = {tb}; \
            if (qp) {{ qp.value = {cb}; qp.dispatchEvent(new Event('input', {{bubbles:true}})); }} \
            const btn = document.querySelector(\"button[onclick*='codigoAJAX']\"); \
            if (btn) btn.click(); \
            else if (typeof codigoAJAX === 'function') codigoAJAX(); \
        }})()",
        tb = serde_json::to_string(tipo_busq).unwrap(),
        cb = serde_json::to_string(&ced_busq).unwrap()
    );
    let _ = cdp.eval_js(&search_js);
    thread::sleep(Duration::from_millis(900));
    cdp.wait_ajax(6);
    cdp.limpiar_overlays();

    // Detectar si existe previamente leyendo #name (regla original automatizador_web.py:183-190)
    let es_preexistente = cdp
        .eval_js("Boolean(document.getElementById('name') && document.getElementById('name').value.trim() !== '')")
        .ok()
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    let (nom_1, nom_2) = split_two_parts(&p.nombre);
    let (ape_1, ape_2) = split_two_parts(&p.apellido);
    let gender_str = if p.genero == "F" { "Mujer" } else { "Hombre" };
    let nat = if p.cedula.starts_with("E-") { "E" } else { "V" };
    let edad_calc = calcular_edad_dinamica(p);

    let payload = json!({
        "es_preexistente": es_preexistente,
        "nat": nat,
        "has_doc": has_doc,
        "doc_id": doc_id,
        "ced_esc": ced_esc,
        "parent_dni": parent_dni,
        "child_num": child_num,
        "parent_ref": parent_ref,
        "nom_1": nom_1,
        "nom_2": nom_2,
        "ape_1": ape_1,
        "ape_2": ape_2,
        "nacimiento": p.nacimiento,
        "gender": gender_str,
        "telefono": p.telefono,
        "age": edad_calc
    });

    // 2. Rellenar formulario (si no preexistente) y disparar AJAX oficial (./?action=ajax -> add_participant)
    let submit_js = format!(
        "(async () => {{ \
            const p = {payload}; \
            const set = (id, v) => {{ const e = document.getElementById(id); if (e && v !== '') {{ e.value = v; e.dispatchEvent(new Event('change', {{bubbles:true}})); }} }}; \
            const show = (id) => {{ const e = document.getElementById(id); if (e) e.style.display = 'block'; }}; \
            if (!p.es_preexistente) {{ \
                set('user_nationality', p.nat); \
                if (p.has_doc === 'Si') show('document_id_l'); \
                else if (p.has_doc === 'Cédula escolar') show('cedula_escolar_l'); \
                else {{ show('parent_dni_div'); show('child_number_div'); }} \
                set('user_has_document', p.has_doc); \
                set('document_id', p.doc_id); \
                set('cedula_escolar', p.ced_esc); \
                set('parent_dni', p.parent_dni); \
                set('child_number', p.child_num); \
                set('parent_ref', p.parent_ref); \
                set('name', p.nom_1); set('name_2', p.nom_2); \
                set('lastname', p.ape_1); set('lastname_2', p.ape_2); \
                set('user_f_nacimiento', p.nacimiento); \
                set('phone', p.telefono); \
                set('gender', p.gender); \
                set('user_comunity_type', 'No aplica'); \
                set('user_pertenece_organizacion', 'No aplica'); \
                set('user_etnia', 'No aplica'); \
                set('disability_type', 'No aplica'); \
                set('user_profesion', 'Estudiante'); \
                set('user_ocupacion', 'Estudiante'); \
            }} else if (typeof window.jQuery !== 'undefined') {{ \
                $('#user_has_document').val(p.has_doc); \
                $('#document_id').val(p.doc_id); \
                $('#cedula_escolar').val(p.ced_esc); \
                $('#parent_dni').val(p.parent_dni); \
                $('#child_number').val(p.child_num); \
                $('#parent_ref').val(p.parent_ref); \
            }} \
            if (typeof window.jQuery === 'undefined') return 'ERROR: jQuery no disponible en la página de actividad.'; \
            const domIsNew = $('#is_new').val(); \
            const isNewFlag = (domIsNew === 'false' || p.es_preexistente) ? 'false' : 'true'; \
            const idFinal = $('#id_final_user').val() || '0'; \
            return await new Promise((resolve) => {{ \
                $.ajax({{ \
                    type: 'POST', \
                    url: './?action=ajax', \
                    data: {{ \
                        function: 'add_participant', \
                        is_new: isNewFlag, \
                        id_activity: $('#id_activity').val() || '', \
                        id_final_user: idFinal, \
                        activity: $('#activity').val() || '', \
                        date_activity: $('#date_activity').val() || '', \
                        estate: $('#estate').val() || '', \
                        code_info: $('#code_info').val() || '', \
                        name: $('#name').val() || p.nom_1, \
                        name_2: $('#name_2').val() || p.nom_2, \
                        lastname: $('#lastname').val() || p.ape_1, \
                        lastname_2: $('#lastname_2').val() || p.ape_2, \
                        user_nationality: $('#user_nationality').val() || p.nat, \
                        user_has_document: p.has_doc, \
                        document_id: p.doc_id, \
                        cedula_escolar: p.ced_esc, \
                        parent_dni: p.parent_dni, \
                        child_number: p.child_num, \
                        user_f_nacimiento: $('#user_f_nacimiento').val() || p.nacimiento, \
                        gender: $('#gender').val() || p.gender, \
                        user_comunity_type: $('#user_comunity_type').val() || 'No aplica', \
                        user_pertenece_organizacion: $('#user_pertenece_organizacion').val() || 'No aplica', \
                        phone: $('#phone').val() || p.telefono, \
                        email: $('#email').val() || '', \
                        etnia: $('#user_etnia').val() || 'No aplica', \
                        line_action: $('#line_action').val() || '', \
                        report_type: $('#report_type').val() || '', \
                        disability_type: $('#disability_type').val() || 'No aplica', \
                        uid_fac: $('#uid_fac').val() || '', \
                        parent_ref: p.parent_ref, \
                        user_profesion: $('#user_profesion').val() || 'Estudiante', \
                        user_ocupacion: $('#user_ocupacion').val() || 'Estudiante', \
                        equipo_sala_comunal: $('#equipo_sala_comunal').val() || '', \
                        age: p.age \
                    }} \
                }}).done((msg) => resolve(String(msg || 'OK'))) \
                  .fail((err) => resolve('ERROR: ' + (err.statusText || 'Error AJAX'))); \
            }}); \
        }})()",
        payload = payload
    );

    let resp = cdp
        .eval_js(&submit_js)?
        .as_str()
        .unwrap_or("")
        .to_string();

    if resp.starts_with("ERROR:")
        || resp.contains("¡AVISO!:")
        || resp.contains("ATENCIÓN")
        || resp.contains("ATENCION")
    {
        return Err(resp);
    }

    // 3. Verificación real post-envío en tabla DOM (paridad automatizador_web.py:466-494)
    cdp.navigate(url_actividad)?;
    let verify_js = format!(
        "(() => {{ \
            const rows = Array.from(document.querySelectorAll('table tbody tr, .card-content table tr')); \
            const doc = {doc}.toLowerCase(); \
            const n1 = {n1}.toLowerCase(); \
            const a1 = {a1}.toLowerCase(); \
            for (const tr of rows) {{ \
                const txt = (tr.innerText || '').toLowerCase(); \
                if (doc && doc !== 'no aplica' && doc !== 'no escolarizado' && txt.includes(doc)) return true; \
                if (n1 && a1 && txt.includes(n1) && txt.includes(a1)) return true; \
            }} \
            return false; \
        }})()",
        doc = serde_json::to_string(&ced_busq).unwrap(),
        n1 = serde_json::to_string(&nom_1).unwrap(),
        a1 = serde_json::to_string(&ape_1).unwrap(),
    );
    let confirmado = cdp
        .eval_js(&verify_js)
        .ok()
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    if !confirmado {
        return Err(format!(
            "El participante {} {} no se visualizó en la tabla de InfoApp tras el envío.",
            nom_1, ape_1
        ));
    }

    Ok(())
}

fn resolve_servicio_label(codigo_o_texto: &str) -> String {
    let trimmed = codigo_o_texto.trim();
    if trimmed.is_empty() {
        return SERVICIO_POR_DEFECTO.to_string();
    }
    match trimmed {
        "uso_libre" => "Actividades de educación o aprendizaje".to_string(),
        "asesoria" => "Interacción con organizaciones gubernamentales en general".to_string(),
        "tramite" => "Gestión en el Sistema de Protección Social Patria".to_string(),
        "impresion" => "Envío o recepción de mensajes electrónicos".to_string(),
        other => other.to_string(),
    }
}

fn registrar_nuevo_usuario_perfil(
    cdp: &mut CdpClient,
    p: &Participante,
    infocentro: &InfocentroConfig,
) -> Result<(), String> {
    if p.nombre.trim().is_empty() && p.solo_cedula {
        return Err("No se puede crear perfil nuevo sin nombre y apellido.".into());
    }
    let es_cedulado = p.cedulado == "si" && !p.cedula.is_empty();
    let ced_num = p
        .cedula
        .trim_start_matches("V-")
        .trim_start_matches("E-")
        .trim()
        .to_string();
    let nat = if p.cedula.starts_with("E-") { "E" } else { "V" };
    let parent_dig = solo_digitos(&p.cedula_padre);

    if !es_cedulado && parent_dig.len() < 5 {
        return Err("Menor sin cédula de representante válida (>= 5 dígitos) para crear perfil.".into());
    }

    cdp.navigate(INFOAPP_USERFORM_URL)?;
    thread::sleep(Duration::from_millis(800));
    cdp.wait_ajax(8);

    let (nom_1, nom_2) = split_two_parts(&p.nombre);
    let (ape_1, ape_2) = split_two_parts(&p.apellido);
    let edad = calcular_edad_dinamica(p);
    let gender_str = if p.genero == "F" { "Mujer" } else { "Hombre" };
    let correo_unico = if es_cedulado {
        format!("ci{}@infocentro.gob.ve", ced_num)
    } else {
        format!("ci{}_hijo1@infocentro.gob.ve", parent_dig)
    };
    let nivel_academico = if edad <= 5 {
        "Educación preescolar"
    } else if edad <= 11 {
        "Educación primaria"
    } else if edad <= 14 {
        "Primer ciclo de secundaria"
    } else if edad <= 17 {
        "Segundo ciclo de secundaria"
    } else {
        "Educación primaria"
    };
    let situacion_laboral = if edad < 18 {
        "No trabaja"
    } else {
        "Trabajo independiente"
    };

    let payload = json!({
        "es_cedulado": es_cedulado,
        "nat": nat,
        "has_doc": if es_cedulado { "Si" } else { "No/Menor de edad" },
        "dni": if es_cedulado { ced_num } else { String::new() },
        "parent_dni": if es_cedulado { "No aplica".to_string() } else { parent_dig.clone() },
        "child_num": if es_cedulado { "0" } else { "1" },
        "parent_ref": if es_cedulado { String::new() } else { format!("{}1", parent_dig) },
        "nom_1": nom_1,
        "nom_2": nom_2,
        "ape_1": ape_1,
        "ape_2": ape_2,
        "tlf": p.telefono,
        "correo": correo_unico,
        "gender": gender_str,
        "nacimiento": if p.nacimiento.is_empty() { "2000-01-01" } else { p.nacimiento.as_str() },
        "estado_id": infocentro.estado_id,
        "direccion": infocentro.direccion,
        "nivel_academico": nivel_academico,
        "situacion_laboral": situacion_laboral
    });

    let fill_js = format!(
        "(() => {{ \
            const p = {payload}; \
            const set = (sel, v) => {{ const e = document.querySelector(sel); if (e && v !== '') {{ e.value = v; e.dispatchEvent(new Event('change', {{bubbles:true}})); }} }}; \
            set('#user_nationality', p.nat); \
            set('#user_has_document', p.has_doc); \
            if (p.es_cedulado) {{ set('#user_dni', p.dni); }} \
            else {{ set('#parent_dni', p.parent_dni); set('#child_number', p.child_num); set('#parent_ref', p.parent_ref); }} \
            set('#user_nombres', p.nom_1); \
            set(\"input[name='user_nombre_2']\", p.nom_2); \
            set('#user_apellidos', p.ape_1); \
            set(\"input[name='user_apellido_2']\", p.ape_2); \
            set('#user_telefono', p.tlf); \
            set('#user_correo', p.correo); \
            set('#user_genero', p.gender); \
            set('#user_f_nacimiento', p.nacimiento); \
            set('#user_comunity_type', 'No aplica'); \
            set('#user_etnia', 'No aplica'); \
            set('#disability_type', 'No aplica'); \
            set(\"select[name='user_pertenece_organizacion']\", 'No aplica'); \
            set(\"input[name='user_direccion']\", p.direccion); \
            set('#user_nivel_academ', p.nivel_academico); \
            set('#user_profesion', 'Sin títulos universitarios'); \
            set('#user_ocupacion', 'Estudiante'); \
            set('#user_empleado', p.situacion_laboral); \
            set('#estados', p.estado_id); \
            return Boolean(document.getElementById('userdata')); \
        }})()",
        payload = payload
    );
    let has_form = cdp
        .eval_js(&fill_js)?
        .as_bool()
        .unwrap_or(false);
    if !has_form {
        return Err("No cargó el formulario de nuevo usuario (#userdata) en InfoApp.".into());
    }

    thread::sleep(Duration::from_millis(1200));
    cdp.wait_ajax(8);

    let submit_user_js = "(() => { \
        const m = document.getElementById('municipios_1'); \
        if (m && m.options && m.options.length > 1) { m.selectedIndex = 1; m.dispatchEvent(new Event('change', {bubbles:true})); } \
        const f = document.getElementById('userdata'); \
        if (f) { f.submit(); return true; } \
        return false; \
    })()";
    let _ = cdp.eval_js(submit_user_js);
    thread::sleep(Duration::from_millis(2000));
    cdp.wait_ajax(8);
    Ok(())
}

fn registrar_persona_servicio(
    cdp: &mut CdpClient,
    p: &Participante,
    fecha: &str,
    tipo_srv: &str,
    infocentro: &InfocentroConfig,
) -> Result<(), String> {
    if p.cedula.trim().is_empty()
        && p.cedula_escolar.trim().is_empty()
        && p.cedula_padre.trim().is_empty()
    {
        return Err("Usuario sin documento propio ni de representante.".into());
    }

    let current_url = cdp
        .eval_js("window.location.href || ''")
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default();
    if !current_url.contains("view=services") {
        cdp.navigate(INFOAPP_SERVICES_URL)?;
    }

    // Paridad exacta con automatizador_web.py:825-848
    let ced_clean = p
        .cedula
        .trim_start_matches("V-")
        .trim_start_matches("E-")
        .trim()
        .to_string();
    let parent_dig = solo_digitos(&p.cedula_padre);
    let (doc_tipo, ced_busc) = if p.cedulado == "si" && !ced_clean.is_empty() {
        ("Si", ced_clean.clone())
    } else if !parent_dig.is_empty() {
        ("No", format!("{}1", parent_dig))
    } else if !p.cedula_escolar.is_empty() {
        ("No", p.cedula_escolar.clone())
    } else {
        ("No", format!("{} {}", p.nombre, p.apellido).trim().to_string())
    };

    let buscar_en_modal = |cdp: &mut CdpClient| -> Result<(String, String), String> {
        let _ = cdp.eval_js("if (typeof window.jQuery !== 'undefined') $('#image_preview').modal('show');");
        thread::sleep(Duration::from_millis(600));
        let open_and_search = format!(
            "(() => {{ \
                const hd = document.getElementById('user_has_document'); \
                const qp = document.getElementById('q_participante'); \
                if (hd) hd.value = {dt}; \
                if (qp) {{ qp.value = {cb}; qp.dispatchEvent(new Event('input', {{bubbles:true}})); }} \
                if (typeof codigoAJAX === 'function') codigoAJAX(); \
            }})()",
            dt = serde_json::to_string(doc_tipo).unwrap(),
            cb = serde_json::to_string(&ced_busc).unwrap()
        );
        let _ = cdp.eval_js(&open_and_search);
        thread::sleep(Duration::from_millis(1100));
        cdp.wait_ajax(8);

        let res = cdp.eval_js(
            "(() => ({ \
                id: document.getElementById('user_f_id') ? document.getElementById('user_f_id').value.trim() : '', \
                name: document.getElementById('name_param') ? document.getElementById('name_param').value.trim() : '' \
            }))()"
        )?;
        Ok((
            res["id"].as_str().unwrap_or("").to_string(),
            res["name"].as_str().unwrap_or("").to_string(),
        ))
    };

    let (mut user_f_id, mut name_param) = buscar_en_modal(cdp)?;
    let mut encontrado = !user_f_id.is_empty() && name_param != "No existe este usuario";

    // Auto-creación de perfil si no existe en InfoApp
    if !encontrado && !p.nombre.trim().is_empty() {
        let _ = cdp.eval_js("if (typeof window.jQuery !== 'undefined') $('#image_preview').modal('hide');");
        if registrar_nuevo_usuario_perfil(cdp, p, infocentro).is_ok() {
            cdp.navigate(INFOAPP_SERVICES_URL)?;
            let retry = buscar_en_modal(cdp)?;
            user_f_id = retry.0;
            name_param = retry.1;
            encontrado = !user_f_id.is_empty() && name_param != "No existe este usuario";
        }
    }

    if !encontrado {
        let _ = cdp.eval_js("if (typeof window.jQuery !== 'undefined') $('#image_preview').modal('hide');");
        return Err(format!("Usuario {} no registrado previamente en InfoApp.", ced_busc));
    }

    // Validación previa get_repeated_email + asignación de fecha/tipo servicio + submit
    let submit_srv = format!(
        "(async () => {{ \
            const srv = {srv}; const f = {f}; const uid = {uid}; \
            const setVal = (sel, v) => {{ const e = document.querySelector(sel); if (e) {{ e.value = v; e.dispatchEvent(new Event('change', {{bubbles:true}})); }} }}; \
            setVal('#user_tipo_servicio', srv); \
            setVal('#tipo_servicio', srv); \
            const fi = document.getElementById('user_fecha_servicio'); \
            if (fi) {{ fi.type = 'date'; fi.value = f; fi.dispatchEvent(new Event('change', {{bubbles:true}})); fi.dispatchEvent(new Event('input', {{bubbles:true}})); }} \
            const fAlt = document.querySelector(\"input[name='user_fecha_servicio']\"); \
            if (fAlt && fAlt !== fi) {{ fAlt.value = f; fAlt.dispatchEvent(new Event('change', {{bubbles:true}})); }} \
            const mail = (document.getElementById('user_correo_update') ? document.getElementById('user_correo_update').value : '') || ''; \
            if (typeof window.jQuery !== 'undefined') {{ \
                try {{ await $.ajax({{ type: 'POST', url: './?action=services_users', data: {{ function: 'get_repeated_email', id: uid, email: mail }} }}); }} catch (_) {{}} \
            }} \
            const form = document.getElementById('form'); \
            if (form) form.submit(); \
            return true; \
        }})()",
        srv = serde_json::to_string(tipo_srv).unwrap(),
        f = serde_json::to_string(fecha).unwrap(),
        uid = serde_json::to_string(&user_f_id).unwrap(),
    );
    let _ = cdp.eval_js(&submit_srv);
    thread::sleep(Duration::from_millis(2000));
    cdp.wait_ajax(8);

    // Verificación real en las primeras 15 filas de la tabla de servicios
    cdp.navigate(INFOAPP_SERVICES_URL)?;
    let (nom_1, _) = split_two_parts(&p.nombre);
    let (ape_1, _) = split_two_parts(&p.apellido);
    let verify_js = format!(
        "(() => {{ \
            const rows = Array.from(document.querySelectorAll('table tbody tr, .card-content table tr')).slice(0, 15); \
            const uid = {uid}.toLowerCase(); \
            const ced = {ced}.toLowerCase(); \
            const n1 = {n1}.toLowerCase(); \
            const a1 = {a1}.toLowerCase(); \
            for (const tr of rows) {{ \
                const txt = (tr.innerText || '').toLowerCase(); \
                if (uid.length >= 2 && txt.includes(uid)) return true; \
                if (ced.length >= 3 && txt.includes(ced)) return true; \
                if (n1 && a1 && txt.includes(n1) && txt.includes(a1)) return true; \
            }} \
            return false; \
        }})()",
        uid = serde_json::to_string(&user_f_id).unwrap(),
        ced = serde_json::to_string(&ced_busc).unwrap(),
        n1 = serde_json::to_string(&nom_1).unwrap(),
        a1 = serde_json::to_string(&ape_1).unwrap(),
    );
    let confirmado = cdp
        .eval_js(&verify_js)
        .ok()
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    if !confirmado {
        return Err(format!(
            "El servicio para {} no apareció en la tabla de InfoApp tras el envío.",
            ced_busc
        ));
    }

    Ok(())
}

// ============================================================================
// LANZADORES ASÍNCRONOS EN HILO SEPARADO (CON PROGRESO EN VIVO Y CANCELACIÓN)
// ============================================================================
pub fn iniciar_trabajo_formacion(
    manager: Arc<RpaManager>,
    browser: DetectedBrowser,
    usuario: String,
    clave: String,
    actividad: String,
    visible: bool,
    generar_ods: bool,
    participantes: Vec<Participante>,
    datos_actividad: DatosActividad,
) -> Result<(), String> {
    {
        let mut p = manager.progress.lock().unwrap();
        if p.running {
            return Err("Ya hay una carga en curso. Espera o detén el proceso actual.".into());
        }
        *p = RpaProgress {
            running: true,
            finished: false,
            tipo: "formacion".into(),
            total: participantes.len(),
            procesados: 0,
            exitosos: 0,
            fallidos: 0,
            paso_actual: format!("Abriendo {}...", browser.name),
            participante_actual: String::new(),
            logs: Vec::new(),
            planilla_generada: None,
            error_fatal: None,
        };
    }
    manager.cancel_flag.store(false, Ordering::SeqCst);

    let url_actividad = resolve_activity_url(&actividad);
    let act_id_clean = actividad.clone();

    thread::spawn(move || {
        manager.push_log("info", format!("Iniciando {} en modo automatización...", browser.name));
        let mut cdp = match CdpClient::launch_and_connect(&browser, visible) {
            Ok(c) => c,
            Err(e) => {
                let mut p = manager.progress.lock().unwrap();
                p.running = false;
                p.finished = true;
                p.error_fatal = Some(e.clone());
                p.paso_actual = "Error al abrir el navegador".into();
                drop(p);
                manager.push_log("error", e);
                return;
            }
        };

        manager.set_step("Iniciando sesión en InfoApp...");
        manager.push_log("info", format!("Autenticando cuenta {} en InfoApp...", usuario));
        if let Err(e) = realizar_login(&mut cdp, &usuario, &clave) {
            let mut p = manager.progress.lock().unwrap();
            p.running = false;
            p.finished = true;
            p.error_fatal = Some(e.clone());
            p.paso_actual = "Error de inicio de sesión".into();
            drop(p);
            manager.push_log("error", e);
            return;
        }
        manager.push_log("ok", "Sesión autenticada correctamente en InfoApp.");

        let mut exitosos_lista: Vec<Participante> = Vec::new();
        let total = participantes.len();

        for (idx, part) in participantes.iter().enumerate() {
            if manager.cancel_flag.load(Ordering::SeqCst) {
                manager.push_log("warn", "Carga detenida por el usuario.");
                break;
            }

            let full_name = format!("{} {}", part.nombre, part.apellido).trim().to_string();
            {
                let mut st = manager.progress.lock().unwrap();
                st.participante_actual = full_name.clone();
                st.paso_actual = format!("Registrando a {}...", full_name);
            }

            if part.estado == "error" || part.duplicado {
                let motivo = if part.duplicado {
                    "Omitido por duplicado".to_string()
                } else {
                    part.alertas.join(" ")
                };
                {
                    let mut st = manager.progress.lock().unwrap();
                    st.procesados += 1;
                    st.fallidos += 1;
                }
                manager.push_log("warn", format!("{} — {}", full_name, motivo));
                continue;
            }

            let mut ok = false;
            let mut last_err = String::new();
            for intento in 1..=2 {
                let _ = asegurar_sesion_cdp(&mut cdp, &usuario, &clave);
                match registrar_participante_formacion(&mut cdp, part, &url_actividad) {
                    Ok(()) => {
                        ok = true;
                        break;
                    }
                    Err(e) => {
                        last_err = e;
                        if intento == 1 {
                            thread::sleep(Duration::from_millis(700));
                        }
                    }
                }
            }

            if ok {
                exitosos_lista.push(part.clone());
                let mut st = manager.progress.lock().unwrap();
                st.procesados += 1;
                st.exitosos += 1;
                drop(st);
                guardar_checkpoint_json("formacion", &act_id_clean, idx + 1, total);
                manager.push_log("ok", format!("Cargado: {}", full_name));
            } else {
                let mut st = manager.progress.lock().unwrap();
                st.procesados += 1;
                st.fallidos += 1;
                drop(st);
                manager.push_log("error", format!("{} — {}", full_name, last_err));
            }
        }

        if !manager.cancel_flag.load(Ordering::SeqCst) {
            limpiar_checkpoint_json("formacion");
        }

        // Generar planilla oficial ODS usando los exitosos (fallback a todo el lote si 0)
        let mut planilla_out = None;
        if generar_ods && !participantes.is_empty() {
            let fuente = if exitosos_lista.is_empty() {
                &participantes
            } else {
                &exitosos_lista
            };
            let (out_name, bytes) = crate::planillas::generar_planilla_participantes(
                fuente,
                &url_actividad,
                "ods",
                &datos_actividad,
            );
            if let Some(dir) = std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(|d| d.join("Planillas")))
            {
                let _ = std::fs::create_dir_all(&dir);
                if std::fs::write(dir.join(&out_name), &bytes).is_ok() {
                    planilla_out = Some(out_name.clone());
                    manager.push_log("ok", format!("Planilla oficial guardada: Planillas/{}", out_name));
                }
            }
        }

        let mut st = manager.progress.lock().unwrap();
        st.running = false;
        st.finished = true;
        st.planilla_generada = planilla_out;
        st.paso_actual = format!(
            "Finalizado: {} exitosos, {} fallidos.",
            st.exitosos, st.fallidos
        );
    });

    Ok(())
}

pub fn iniciar_trabajo_servicios(
    manager: Arc<RpaManager>,
    browser: DetectedBrowser,
    usuario: String,
    clave: String,
    fecha: String,
    tipo_codigo: String,
    visible: bool,
    personas: Vec<Participante>,
    infocentro: InfocentroConfig,
) -> Result<(), String> {
    {
        let mut p = manager.progress.lock().unwrap();
        if p.running {
            return Err("Ya hay una carga en curso. Espera o detén el proceso actual.".into());
        }
        *p = RpaProgress {
            running: true,
            finished: false,
            tipo: "servicios".into(),
            total: personas.len(),
            procesados: 0,
            exitosos: 0,
            fallidos: 0,
            paso_actual: format!("Abriendo {}...", browser.name),
            participante_actual: String::new(),
            logs: Vec::new(),
            planilla_generada: None,
            error_fatal: None,
        };
    }
    manager.cancel_flag.store(false, Ordering::SeqCst);

    let tipo_label = resolve_servicio_label(&tipo_codigo);

    thread::spawn(move || {
        manager.push_log("info", format!("Iniciando {} para registro de servicios...", browser.name));
        let mut cdp = match CdpClient::launch_and_connect(&browser, visible) {
            Ok(c) => c,
            Err(e) => {
                let mut p = manager.progress.lock().unwrap();
                p.running = false;
                p.finished = true;
                p.error_fatal = Some(e.clone());
                p.paso_actual = "Error al abrir el navegador".into();
                drop(p);
                manager.push_log("error", e);
                return;
            }
        };

        manager.set_step("Iniciando sesión en InfoApp...");
        if let Err(e) = realizar_login(&mut cdp, &usuario, &clave) {
            let mut p = manager.progress.lock().unwrap();
            p.running = false;
            p.finished = true;
            p.error_fatal = Some(e.clone());
            p.paso_actual = "Error de inicio de sesión".into();
            drop(p);
            manager.push_log("error", e);
            return;
        }
        manager.push_log("ok", "Sesión autenticada correctamente en InfoApp.");

        let total = personas.len();
        for (idx, part) in personas.iter().enumerate() {
            if manager.cancel_flag.load(Ordering::SeqCst) {
                manager.push_log("warn", "Registro detenido por el usuario.");
                break;
            }

            let full_name = format!("{} {}", part.nombre, part.apellido).trim().to_string();
            let display = if full_name.is_empty() {
                part.cedula.clone()
            } else {
                full_name
            };
            {
                let mut st = manager.progress.lock().unwrap();
                st.participante_actual = display.clone();
                st.paso_actual = format!("Registrando servicio para {}...", display);
            }

            let mut ok = false;
            let mut last_err = String::new();
            for intento in 1..=2 {
                let _ = asegurar_sesion_cdp(&mut cdp, &usuario, &clave);
                match registrar_persona_servicio(&mut cdp, part, &fecha, &tipo_label, &infocentro) {
                    Ok(()) => {
                        ok = true;
                        break;
                    }
                    Err(e) => {
                        last_err = e;
                        if intento == 1 {
                            thread::sleep(Duration::from_millis(700));
                        }
                    }
                }
            }

            if ok {
                let mut st = manager.progress.lock().unwrap();
                st.procesados += 1;
                st.exitosos += 1;
                drop(st);
                guardar_checkpoint_json("servicios", &fecha, idx + 1, total);
                manager.push_log("ok", format!("Servicio registrado: {}", display));
            } else {
                let mut st = manager.progress.lock().unwrap();
                st.procesados += 1;
                st.fallidos += 1;
                drop(st);
                manager.push_log("error", format!("{} — {}", display, last_err));
            }
        }

        if !manager.cancel_flag.load(Ordering::SeqCst) {
            limpiar_checkpoint_json("servicios");
        }

        let mut st = manager.progress.lock().unwrap();
        st.running = false;
        st.finished = true;
        st.paso_actual = format!(
            "Finalizado: {} exitosos, {} fallidos.",
            st.exitosos, st.fallidos
        );
    });

    Ok(())
}
