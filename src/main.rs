#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod auditoria;
mod browsers;
mod config;
mod etl;
mod planillas;
mod rpa;

use auditoria::AuditoriaManager;
use browsers::{
    detect_browsers, detect_system_diagnostics, test_cdp_browser, CdpTestResult, DetectedBrowser,
    SystemDiagnostics,
};
use config::{
    load_config, save_config, AppConfig, DatosActividad, InfocentroConfig, CATALOGO_SERVICIOS,
    INFOAPP_URL, LISTA_ESTADOS_VENEZUELA,
};
use rpa::RpaManager;
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const INDEX_HTML: &str = include_str!("../web/index.html");
const STYLE_CSS: &str = include_str!("../web/style.css");
const APP_JS: &str = include_str!("../web/app.js");
const ROBOT_LOGO: &[u8] = include_bytes!("../web/robot_logo.png");

struct AppState {
    startup_ms: u128,
    binary_size_kb: u64,
    diagnostics: SystemDiagnostics,
    config: Mutex<AppConfig>,
    browsers: Mutex<Vec<DetectedBrowser>>,
    rpa: Arc<RpaManager>,
    auditoria: Arc<AuditoriaManager>,
    running: AtomicBool,
}

#[derive(Deserialize)]
struct AuditoriaRequest {
    modo: String,
    criterio: String,
    desde: String,
    hasta: String,
    modo_rapido: Option<bool>,
    rol_auditor: Option<bool>,
}

#[derive(Serialize)]
struct SafeConfigView {
    pub navegador_preferido: Option<String>,
    pub modo_visible: bool,
    pub usuario_infoapp: String,
    pub has_clave_infoapp: bool,
    pub usuario_auditor: String,
    pub has_clave_auditor: bool,
    pub telefono_default: String,
    pub formacion_generar_ods: bool,
    pub servicios_incluir_tramite: bool,
    pub reportes_modo_rapido: bool,
    pub reportes_rol_auditor: bool,
    pub datos_actividad: DatosActividad,
    pub infocentro: InfocentroConfig,
}

impl From<&AppConfig> for SafeConfigView {
    fn from(c: &AppConfig) -> Self {
        Self {
            navegador_preferido: c.navegador_preferido.clone(),
            modo_visible: c.modo_visible,
            usuario_infoapp: c.usuario_infoapp.clone(),
            has_clave_infoapp: !c.clave_infoapp.is_empty(),
            usuario_auditor: c.usuario_auditor.clone(),
            has_clave_auditor: !c.clave_auditor.is_empty(),
            telefono_default: c.telefono_default.clone(),
            formacion_generar_ods: c.formacion_generar_ods,
            servicios_incluir_tramite: c.servicios_incluir_tramite,
            reportes_modo_rapido: c.reportes_modo_rapido,
            reportes_rol_auditor: c.reportes_rol_auditor,
            datos_actividad: c.datos_actividad.clone(),
            infocentro: c.infocentro.clone(),
        }
    }
}

#[derive(Deserialize)]
#[serde(default)]
#[derive(Default)]
struct ConfigUpdatePayload {
    pub navegador_preferido: Option<Option<String>>,
    pub modo_visible: Option<bool>,
    pub usuario_infoapp: Option<String>,
    pub clave_infoapp: Option<String>,
    pub usuario_auditor: Option<String>,
    pub clave_auditor: Option<String>,
    pub formacion_generar_ods: Option<bool>,
    pub servicios_incluir_tramite: Option<bool>,
    pub reportes_modo_rapido: Option<bool>,
    pub reportes_rol_auditor: Option<bool>,
    pub datos_actividad: Option<DatosActividad>,
    pub infocentro: Option<InfocentroConfig>,
}

#[derive(Serialize)]
struct StatusResponse {
    version: &'static str,
    startup_ms: u128,
    binary_size_kb: u64,
    diagnostics: SystemDiagnostics,
    config: SafeConfigView,
    browsers: Vec<DetectedBrowser>,
    catalogo_servicios: &'static [&'static str],
    estados_venezuela: &'static [&'static str],
}

#[derive(Deserialize)]
struct TestBrowserRequest {
    browser_id: String,
    visible: Option<bool>,
}

#[derive(Serialize)]
struct GenericResponse {
    ok: bool,
    message: String,
}

fn open_default_browser(url: &str) {
    #[cfg(target_os = "windows")]
    {
        let mut cmd = Command::new("cmd");
        cmd.args(["/C", "start", "", url])
            .creation_flags(CREATE_NO_WINDOW);
        let _ = cmd.spawn();
    }
    #[cfg(target_os = "linux")]
    {
        if Command::new("xdg-open").arg(url).spawn().is_err()
            && Command::new("sensible-browser").arg(url).spawn().is_err()
        {
            let _ = Command::new("gio").args(["open", url]).spawn();
        }
    }
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open").arg(url).spawn();
    }
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex_str) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex_str, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn write_download(stream: &mut TcpStream, filename: &str, content_type: &str, body: &[u8]) {
    let header = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Disposition: attachment; filename=\"{}\"\r\nX-Generated-Filename: {}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\n\r\n",
        content_type,
        filename,
        filename,
        body.len()
    );
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn is_existing_jsbot_alive(port: u16) -> bool {
    if let Ok(mut stream) = TcpStream::connect(("127.0.0.1", port)) {
        let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
        let req = format!(
            "GET /api/status HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\n\r\n",
            port
        );
        if stream.write_all(req.as_bytes()).is_ok() {
            let mut buf = [0u8; 256];
            if let Ok(n) = stream.read(&mut buf) {
                let s = String::from_utf8_lossy(&buf[..n]);
                return s.contains("200 OK") && s.contains("diagnostics");
            }
        }
    }
    false
}

fn write_response(stream: &mut TcpStream, status: &str, content_type: &str, body: &[u8]) {
    let header = format!(
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\n\r\n",
        status,
        content_type,
        body.len()
    );
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn handle_client(mut stream: TcpStream, state: Arc<AppState>) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let mut reader = BufReader::new(match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    });

    let mut request_line = String::new();
    if reader.read_line(&mut request_line).unwrap_or(0) == 0 {
        return;
    }

    let parts: Vec<&str> = request_line.split_whitespace().collect();
    if parts.len() < 2 {
        return;
    }
    let method = parts[0];
    let full_target = parts[1];
    let path = full_target.split('?').next().unwrap_or("/");

    let mut content_length: usize = 0;
    let mut header_filename = String::new();
    let mut header_sheet = String::new();
    let mut header_activity = String::new();
    let mut header_fecha = String::new();
    let mut header_tipo = String::new();
    let mut header_visible = String::new();
    let mut header_format = String::new();
    let mut header_gen_ods = String::new();
    let mut header_tramite = String::new();
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" || line == "\n" {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            if k.eq_ignore_ascii_case("content-length") {
                content_length = v.trim().parse().unwrap_or(0);
            } else if k.eq_ignore_ascii_case("x-filename") {
                header_filename = percent_decode(v.trim());
            } else if k.eq_ignore_ascii_case("x-sheet") {
                header_sheet = percent_decode(v.trim());
            } else if k.eq_ignore_ascii_case("x-activity") {
                header_activity = percent_decode(v.trim());
            } else if k.eq_ignore_ascii_case("x-fecha") {
                header_fecha = percent_decode(v.trim());
            } else if k.eq_ignore_ascii_case("x-tipo") {
                header_tipo = percent_decode(v.trim());
            } else if k.eq_ignore_ascii_case("x-visible") {
                header_visible = v.trim().to_string();
            } else if k.eq_ignore_ascii_case("x-format") {
                header_format = v.trim().to_string();
            } else if k.eq_ignore_ascii_case("x-gen-ods") {
                header_gen_ods = v.trim().to_string();
            } else if k.eq_ignore_ascii_case("x-tramite") {
                header_tramite = v.trim().to_string();
            }
        }
    }

    let mut body = vec![0u8; content_length.min(15 * 1024 * 1024)];
    if !body.is_empty() {
        let _ = reader.read_exact(&mut body);
    }

    match (method, path) {
        ("GET", "/") => write_response(
            &mut stream,
            "200 OK",
            "text/html; charset=utf-8",
            INDEX_HTML.as_bytes(),
        ),
        ("GET", "/style.css") => write_response(
            &mut stream,
            "200 OK",
            "text/css; charset=utf-8",
            STYLE_CSS.as_bytes(),
        ),
        ("GET", "/app.js") => write_response(
            &mut stream,
            "200 OK",
            "application/javascript; charset=utf-8",
            APP_JS.as_bytes(),
        ),
        ("GET", "/robot_logo.png") => write_response(&mut stream, "200 OK", "image/png", ROBOT_LOGO),
        ("GET", "/api/status") => {
            let cfg = state.config.lock().unwrap().clone();
            let browsers = state.browsers.lock().unwrap().clone();
            let resp = StatusResponse {
                version: env!("CARGO_PKG_VERSION"),
                startup_ms: state.startup_ms,
                binary_size_kb: state.binary_size_kb,
                diagnostics: state.diagnostics.clone(),
                config: SafeConfigView::from(&cfg),
                browsers,
                catalogo_servicios: CATALOGO_SERVICIOS,
                estados_venezuela: LISTA_ESTADOS_VENEZUELA,
            };
            let json = serde_json::to_vec(&resp).unwrap_or_default();
            write_response(&mut stream, "200 OK", "application/json", &json);
        }
        ("GET", "/api/config") => {
            let cfg = state.config.lock().unwrap().clone();
            let json = serde_json::to_vec(&SafeConfigView::from(&cfg)).unwrap_or_default();
            write_response(&mut stream, "200 OK", "application/json", &json);
        }
        ("POST", "/api/browsers/rescan") => {
            let detected = detect_browsers();
            *state.browsers.lock().unwrap() = detected.clone();
            let json = serde_json::to_vec(&detected).unwrap_or_default();
            write_response(&mut stream, "200 OK", "application/json", &json);
        }
        ("POST", "/api/config") => match serde_json::from_slice::<ConfigUpdatePayload>(&body) {
            Ok(upd) => {
                let mut merged = state.config.lock().unwrap().clone();
                if let Some(nav) = upd.navegador_preferido {
                    merged.navegador_preferido = nav;
                }
                if let Some(v) = upd.modo_visible {
                    merged.modo_visible = v;
                }
                if let Some(u) = upd.usuario_infoapp {
                    merged.usuario_infoapp = u;
                }
                if let Some(c) = upd.clave_infoapp {
                    if !c.is_empty() {
                        merged.clave_infoapp = c;
                    }
                }
                if let Some(ua) = upd.usuario_auditor {
                    merged.usuario_auditor = ua;
                }
                if let Some(ca) = upd.clave_auditor {
                    if !ca.is_empty() {
                        merged.clave_auditor = ca;
                    }
                }
                if let Some(g) = upd.formacion_generar_ods {
                    merged.formacion_generar_ods = g;
                }
                if let Some(t) = upd.servicios_incluir_tramite {
                    merged.servicios_incluir_tramite = t;
                }
                if let Some(r) = upd.reportes_modo_rapido {
                    merged.reportes_modo_rapido = r;
                }
                if let Some(ra) = upd.reportes_rol_auditor {
                    merged.reportes_rol_auditor = ra;
                }
                if let Some(da) = upd.datos_actividad {
                    merged.datos_actividad = da;
                }
                if let Some(ic) = upd.infocentro {
                    merged.infocentro = ic;
                }

                match save_config(&merged) {
                    Ok(()) => {
                        *state.config.lock().unwrap() = merged;
                        let json = serde_json::to_vec(&GenericResponse {
                            ok: true,
                            message: "Datos guardados correctamente en este equipo.".into(),
                        })
                        .unwrap_or_default();
                        write_response(&mut stream, "200 OK", "application/json", &json);
                    }
                    Err(e) => {
                        let json = serde_json::to_vec(&GenericResponse {
                            ok: false,
                            message: e,
                        })
                        .unwrap_or_default();
                        write_response(
                            &mut stream,
                            "500 Internal Server Error",
                            "application/json",
                            &json,
                        );
                    }
                }
            }
            Err(e) => {
                let json = serde_json::to_vec(&GenericResponse {
                    ok: false,
                    message: format!("JSON inválido: {}", e),
                })
                .unwrap_or_default();
                write_response(&mut stream, "400 Bad Request", "application/json", &json);
            }
        },
        ("POST", "/api/test-browser") => match serde_json::from_slice::<TestBrowserRequest>(&body) {
            Ok(req) => {
                let browsers = state.browsers.lock().unwrap().clone();
                let cfg = state.config.lock().unwrap().clone();
                let result = match browsers.into_iter().find(|b| b.id == req.browser_id) {
                    Some(target) => {
                        let visible = req.visible.unwrap_or(cfg.modo_visible);
                        test_cdp_browser(&target, INFOAPP_URL, visible)
                    }
                    None => CdpTestResult {
                        ok: false,
                        browser_name: req.browser_id,
                        cdp_port: 0,
                        browser_version: None,
                        websocket_url: None,
                        message: "No se encontró el navegador seleccionado.".into(),
                    },
                };
                let json = serde_json::to_vec(&result).unwrap_or_default();
                write_response(&mut stream, "200 OK", "application/json", &json);
            }
            Err(e) => {
                let json = serde_json::to_vec(&GenericResponse {
                    ok: false,
                    message: format!("JSON inválido: {}", e),
                })
                .unwrap_or_default();
                write_response(&mut stream, "400 Bad Request", "application/json", &json);
            }
        },
        ("POST", "/api/etl/preview") => {
            let fname = if header_filename.is_empty() {
                "archivo.xlsx".to_string()
            } else {
                header_filename
            };
            let sheet_opt = if header_sheet.is_empty() {
                None
            } else {
                Some(header_sheet.as_str())
            };
            let result = if full_target.contains("modo=servicios") {
                etl::normalizar_personas_servicios_bytes(&fname, &body)
            } else {
                etl::procesar_archivo_bytes(&fname, &body, sheet_opt)
            };
            let json = serde_json::to_vec(&result).unwrap_or_default();
            write_response(&mut stream, "200 OK", "application/json", &json);
        }
        ("POST", "/api/rpa/formacion") => {
            let cfg = state.config.lock().unwrap().clone();
            let browsers = state.browsers.lock().unwrap().clone();
            let resp = if cfg.usuario_infoapp.trim().is_empty() || cfg.clave_infoapp.is_empty() {
                GenericResponse {
                    ok: false,
                    message: "Guarda primero tu usuario y contraseña en la pestaña Credenciales.".into(),
                }
            } else if header_activity.is_empty() {
                GenericResponse {
                    ok: false,
                    message: "Indica el código o enlace de la actividad.".into(),
                }
            } else {
                let target_browser = cfg
                    .navegador_preferido
                    .as_deref()
                    .and_then(|id| browsers.iter().find(|b| b.id == id))
                    .or_else(|| browsers.iter().find(|b| b.cdp_supported))
                    .cloned();
                match target_browser {
                    None => GenericResponse {
                        ok: false,
                        message: "No se detectó un navegador compatible en este equipo.".into(),
                    },
                    Some(br) => {
                        let fname = if header_filename.is_empty() { "listado.xlsx" } else { &header_filename };
                        let sheet_opt = if header_sheet.is_empty() { None } else { Some(header_sheet.as_str()) };
                        let etl_res = etl::procesar_archivo_bytes(fname, &body, sheet_opt);
                        if !etl_res.ok || etl_res.participantes.is_empty() {
                            GenericResponse {
                                ok: false,
                                message: "No se encontraron participantes válidos en el archivo.".into(),
                            }
                        } else {
                            let visible = if header_visible.is_empty() {
                                cfg.modo_visible
                            } else {
                                header_visible == "true"
                            };
                            let gen_ods = if header_gen_ods.is_empty() {
                                cfg.formacion_generar_ods
                            } else {
                                header_gen_ods == "true"
                            };
                            match rpa::iniciar_trabajo_formacion(
                                Arc::clone(&state.rpa),
                                br,
                                cfg.usuario_infoapp,
                                cfg.clave_infoapp,
                                header_activity,
                                visible,
                                gen_ods,
                                etl_res.participantes,
                                cfg.datos_actividad,
                            ) {
                                Ok(()) => GenericResponse {
                                    ok: true,
                                    message: "Carga de formación iniciada.".into(),
                                },
                                Err(e) => GenericResponse { ok: false, message: e },
                            }
                        }
                    }
                }
            };
            let json = serde_json::to_vec(&resp).unwrap_or_default();
            write_response(&mut stream, "200 OK", "application/json", &json);
        }
        ("POST", "/api/rpa/servicios") => {
            let _ = header_tramite;
            let cfg = state.config.lock().unwrap().clone();
            let browsers = state.browsers.lock().unwrap().clone();
            let resp = if cfg.usuario_infoapp.trim().is_empty() || cfg.clave_infoapp.is_empty() {
                GenericResponse {
                    ok: false,
                    message: "Guarda primero tu usuario y contraseña en la pestaña Credenciales.".into(),
                }
            } else {
                let target_browser = cfg
                    .navegador_preferido
                    .as_deref()
                    .and_then(|id| browsers.iter().find(|b| b.id == id))
                    .or_else(|| browsers.iter().find(|b| b.cdp_supported))
                    .cloned();
                match target_browser {
                    None => GenericResponse {
                        ok: false,
                        message: "No se detectó un navegador compatible en este equipo.".into(),
                    },
                    Some(br) => {
                        let fname = if header_filename.is_empty() { "usuarios.xlsx" } else { &header_filename };
                        let etl_res = etl::normalizar_personas_servicios_bytes(fname, &body);
                        if !etl_res.ok || etl_res.participantes.is_empty() {
                            GenericResponse {
                                ok: false,
                                message: "No se encontraron usuarios con documento válido en el archivo.".into(),
                            }
                        } else {
                            let visible = if header_visible.is_empty() {
                                cfg.modo_visible
                            } else {
                                header_visible == "true"
                            };
                            match rpa::iniciar_trabajo_servicios(
                                Arc::clone(&state.rpa),
                                br,
                                cfg.usuario_infoapp,
                                cfg.clave_infoapp,
                                header_fecha,
                                header_tipo,
                                visible,
                                etl_res.participantes,
                                cfg.infocentro,
                            ) {
                                Ok(()) => GenericResponse {
                                    ok: true,
                                    message: "Registro de servicios iniciado.".into(),
                                },
                                Err(e) => GenericResponse { ok: false, message: e },
                            }
                        }
                    }
                }
            };
            let json = serde_json::to_vec(&resp).unwrap_or_default();
            write_response(&mut stream, "200 OK", "application/json", &json);
        }
        ("GET", "/api/rpa/status") => {
            let snap = state.rpa.progress.lock().unwrap().clone();
            let json = serde_json::to_vec(&snap).unwrap_or_default();
            write_response(&mut stream, "200 OK", "application/json", &json);
        }
        ("POST", "/api/planillas/generar") => {
            let cfg = state.config.lock().unwrap().clone();
            let fname = if header_filename.is_empty() {
                "archivo.xlsx".to_string()
            } else {
                header_filename
            };
            let fmt = if header_format.is_empty() { "ods" } else { &header_format };
            let act = if header_activity.is_empty() { "general" } else { &header_activity };
            let sheet_opt = if header_sheet.is_empty() { None } else { Some(header_sheet.as_str()) };
            let etl_res = etl::procesar_archivo_bytes(&fname, &body, sheet_opt);
            if !etl_res.ok || etl_res.participantes.is_empty() {
                let json = serde_json::to_vec(&GenericResponse {
                    ok: false,
                    message: "No se encontraron participantes válidos para generar la planilla.".into(),
                })
                .unwrap_or_default();
                write_response(&mut stream, "400 Bad Request", "application/json", &json);
            } else {
                let (out_name, bytes) = planillas::generar_planilla_participantes(
                    &etl_res.participantes,
                    act,
                    fmt,
                    &cfg.datos_actividad,
                );
                if let Some(dir) = std::env::current_exe()
                    .ok()
                    .and_then(|p| p.parent().map(|d| d.join("Planillas")))
                {
                    let _ = std::fs::create_dir_all(&dir);
                    let _ = std::fs::write(dir.join(&out_name), &bytes);
                }
                let mime = if fmt.eq_ignore_ascii_case("xlsx") {
                    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
                } else {
                    "application/vnd.oasis.opendocument.spreadsheet"
                };
                write_download(&mut stream, &out_name, mime, &bytes);
            }
        }
        ("POST", "/api/auditoria/ejecutar") => {
            match serde_json::from_slice::<AuditoriaRequest>(&body) {
                Ok(req) => {
                    let cfg = state.config.lock().unwrap().clone();
                    let browsers = state.browsers.lock().unwrap().clone();
                    let rol_aud = req.rol_auditor.unwrap_or(cfg.reportes_rol_auditor);
                    let (auth_user, auth_pass) = if rol_aud
                        && !cfg.usuario_auditor.trim().is_empty()
                        && !cfg.clave_auditor.is_empty()
                    {
                        (cfg.usuario_auditor.clone(), cfg.clave_auditor.clone())
                    } else {
                        (cfg.usuario_infoapp.clone(), cfg.clave_infoapp.clone())
                    };

                    let resp = if auth_user.trim().is_empty() || auth_pass.is_empty() {
                        GenericResponse {
                            ok: false,
                            message: "Guarda primero tu usuario y contraseña en Credenciales.".into(),
                        }
                    } else {
                        let br = cfg
                            .navegador_preferido
                            .as_deref()
                            .and_then(|id| browsers.iter().find(|b| b.id == id))
                            .or_else(|| browsers.iter().find(|b| b.cdp_supported))
                            .cloned();
                        match br {
                            None => GenericResponse {
                                ok: false,
                                message: "No se detectó un navegador compatible.".into(),
                            },
                            Some(browser) => match auditoria::iniciar_auditoria(
                                Arc::clone(&state.auditoria),
                                browser,
                                auth_user,
                                auth_pass,
                                req.modo,
                                req.criterio,
                                req.desde,
                                req.hasta,
                                req.modo_rapido.unwrap_or(cfg.reportes_modo_rapido),
                                rol_aud,
                            ) {
                                Ok(()) => GenericResponse {
                                    ok: true,
                                    message: "Auditoría iniciada.".into(),
                                },
                                Err(e) => GenericResponse { ok: false, message: e },
                            },
                        }
                    };
                    let json = serde_json::to_vec(&resp).unwrap_or_default();
                    write_response(&mut stream, "200 OK", "application/json", &json);
                }
                Err(e) => {
                    let json = serde_json::to_vec(&GenericResponse {
                        ok: false,
                        message: format!("Parámetros inválidos: {}", e),
                    })
                    .unwrap_or_default();
                    write_response(&mut stream, "400 Bad Request", "application/json", &json);
                }
            }
        }
        ("GET", "/api/auditoria/status") => {
            let snap = state.auditoria.state.lock().unwrap().clone();
            let json = serde_json::to_vec(&snap).unwrap_or_default();
            write_response(&mut stream, "200 OK", "application/json", &json);
        }
        ("GET", "/api/auditoria/cache") => {
            match state.auditoria.cargar_cache() {
                Some(snap) => {
                    let json = serde_json::to_vec(&snap).unwrap_or_default();
                    write_response(&mut stream, "200 OK", "application/json", &json);
                }
                None => {
                    let json = serde_json::to_vec(&GenericResponse {
                        ok: false,
                        message: "No hay una consulta previa guardada en caché.".into(),
                    })
                    .unwrap_or_default();
                    write_response(&mut stream, "404 Not Found", "application/json", &json);
                }
            }
        }
        ("GET", "/api/auditoria/export") => {
            let fmt = if full_target.contains("format=xlsx") {
                "xlsx"
            } else if full_target.contains("format=csv") {
                "csv"
            } else {
                "ods"
            };
            match state.auditoria.exportar_reporte(fmt) {
                Some((out_name, bytes)) => {
                    let mime = match fmt {
                        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
                        "csv" => "text/csv; charset=utf-8",
                        _ => "application/vnd.oasis.opendocument.spreadsheet",
                    };
                    write_download(&mut stream, &out_name, mime, &bytes);
                }
                None => {
                    let json = serde_json::to_vec(&GenericResponse {
                        ok: false,
                        message: "No hay resultados de auditoría para exportar todavía.".into(),
                    })
                    .unwrap_or_default();
                    write_response(&mut stream, "404 Not Found", "application/json", &json);
                }
            }
        }
        ("POST", "/api/auditoria/cancel") => {
            state.auditoria.cancel_flag.store(true, Ordering::SeqCst);
            let json = serde_json::to_vec(&GenericResponse {
                ok: true,
                message: "Cancelando auditoría...".into(),
            })
            .unwrap_or_default();
            write_response(&mut stream, "200 OK", "application/json", &json);
        }
        ("GET", "/api/planillas/archivo") => {
            let name_raw = full_target
                .split("name=")
                .nth(1)
                .unwrap_or("")
                .split('&')
                .next()
                .unwrap_or("");
            let safe_name: String = percent_decode(name_raw)
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
                .collect();
            let path = std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(|d| d.join("Planillas").join(&safe_name)));
            if let Some(p) = path {
                if p.is_file() {
                    if let Ok(bytes) = std::fs::read(&p) {
                        let mime = if safe_name.ends_with(".xlsx") {
                            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
                        } else {
                            "application/vnd.oasis.opendocument.spreadsheet"
                        };
                        write_download(&mut stream, &safe_name, mime, &bytes);
                        return;
                    }
                }
            }
            write_response(&mut stream, "404 Not Found", "text/plain", b"Planilla no encontrada");
        }
        ("POST", "/api/rpa/cancel") => {
            state.rpa.cancel_flag.store(true, Ordering::SeqCst);
            let json = serde_json::to_vec(&GenericResponse {
                ok: true,
                message: "Deteniendo proceso...".into(),
            })
            .unwrap_or_default();
            write_response(&mut stream, "200 OK", "application/json", &json);
        }
        ("POST", "/api/shutdown") => {
            let json = serde_json::to_vec(&GenericResponse {
                ok: true,
                message: "JsBOT detenido correctamente. Ya puedes cerrar esta pestaña.".into(),
            })
            .unwrap_or_default();
            write_response(&mut stream, "200 OK", "application/json", &json);
            state.running.store(false, Ordering::SeqCst);
        }
        _ => write_response(
            &mut stream,
            "404 Not Found",
            "text/plain; charset=utf-8",
            b"Not Found",
        ),
    }
}

fn main() {
    let t0 = Instant::now();
    let args: Vec<String> = std::env::args().collect();
    let no_open = args.iter().any(|a| a == "--no-open");

    let mut cfg = load_config();
    let detected = detect_browsers();
    let diagnostics = detect_system_diagnostics();

    if cfg.navegador_preferido.is_none() {
        cfg.navegador_preferido = detected
            .iter()
            .find(|b| b.recommended)
            .or_else(|| detected.first())
            .map(|b| b.id.clone());
    }

    let binary_size_kb = std::env::current_exe()
        .ok()
        .and_then(|p| std::fs::metadata(p).ok())
        .map(|m| m.len() / 1024)
        .unwrap_or(0);

    // Blindaje de instancia única: si ya hay un JsBOT activo en 7878, abrir esa ventana y salir
    let listener = match TcpListener::bind("127.0.0.1:7878") {
        Ok(l) => l,
        Err(_) => {
            if !no_open && is_existing_jsbot_alive(7878) {
                open_default_browser("http://127.0.0.1:7878");
                return;
            }
            TcpListener::bind("127.0.0.1:0").expect("No se pudo abrir un puerto local")
        }
    };
    listener
        .set_nonblocking(true)
        .expect("No se pudo configurar el listener");

    let port = listener.local_addr().unwrap().port();
    let url = format!("http://127.0.0.1:{}", port);
    let startup_ms = t0.elapsed().as_millis();

    let state = Arc::new(AppState {
        startup_ms,
        binary_size_kb,
        diagnostics,
        config: Mutex::new(cfg),
        browsers: Mutex::new(detected),
        rpa: Arc::new(RpaManager::new()),
        auditoria: Arc::new(AuditoriaManager::new()),
        running: AtomicBool::new(true),
    });

    if !no_open {
        open_default_browser(&url);
    }

    while state.running.load(Ordering::SeqCst) {
        match listener.accept() {
            Ok((stream, _)) => {
                let _ = stream.set_nonblocking(false);
                let st = Arc::clone(&state);
                thread::spawn(move || handle_client(stream, st));
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(25));
            }
            Err(_) => break,
        }
    }
}
