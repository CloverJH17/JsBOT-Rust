use serde::Serialize;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Serialize)]
pub struct DetectedBrowser {
    pub id: String,
    pub name: String,
    pub path: String,
    pub engine: String,
    pub cdp_supported: bool,
    pub recommended: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct OfficeSuite {
    pub name: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SystemDiagnostics {
    pub os: &'static str,
    pub arch: &'static str,
    pub hostname: String,
    pub username: String,
    pub cpu_cores: usize,
    pub office_suites: Vec<OfficeSuite>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CdpTestResult {
    pub ok: bool,
    pub browser_name: String,
    pub cdp_port: u16,
    pub browser_version: Option<String>,
    pub websocket_url: Option<String>,
    pub message: String,
}

/// Detecta características básicas del equipo y suites ofimáticas instaladas (LibreOffice / Excel)
pub fn detect_system_diagnostics() -> SystemDiagnostics {
    let hostname = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "Equipo Local".into());

    let username = std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .unwrap_or_else(|_| "Usuario".into());

    let cpu_cores = thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);

    let mut office_suites = Vec::new();

    #[cfg(target_os = "windows")]
    {
        let pf = std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".into());
        let pf86 =
            std::env::var("ProgramFiles(x86)").unwrap_or_else(|_| r"C:\Program Files (x86)".into());

        let office_candidates: Vec<(&str, Vec<PathBuf>)> = vec![
            (
                "LibreOffice Calc",
                vec![
                    PathBuf::from(&pf).join(r"LibreOffice\program\soffice.exe"),
                    PathBuf::from(&pf86).join(r"LibreOffice\program\soffice.exe"),
                ],
            ),
            (
                "Microsoft Excel",
                vec![
                    PathBuf::from(&pf).join(r"Microsoft Office\root\Office16\EXCEL.EXE"),
                    PathBuf::from(&pf86).join(r"Microsoft Office\root\Office16\EXCEL.EXE"),
                    PathBuf::from(&pf).join(r"Microsoft Office\Office16\EXCEL.EXE"),
                    PathBuf::from(&pf86).join(r"Microsoft Office\Office15\EXCEL.EXE"),
                ],
            ),
        ];

        for (name, paths) in office_candidates {
            if let Some(existing) = paths.into_iter().find(|p| p.is_file()) {
                office_suites.push(OfficeSuite {
                    name: name.to_string(),
                    path: existing.to_string_lossy().to_string(),
                });
            }
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        use std::path::Path;
        let office_candidates = vec![
            ("LibreOffice Calc", vec!["/usr/bin/libreoffice", "/usr/bin/soffice"]),
            ("OnlyOffice", vec!["/usr/bin/onlyoffice-desktopeditors"]),
        ];
        for (name, paths) in office_candidates {
            if let Some(existing) = paths.into_iter().map(Path::new).find(|p| p.is_file()) {
                office_suites.push(OfficeSuite {
                    name: name.to_string(),
                    path: existing.to_string_lossy().to_string(),
                });
            }
        }
    }

    SystemDiagnostics {
        os: std::env::consts::OS,
        arch: std::env::consts::ARCH,
        hostname,
        username,
        cpu_cores,
        office_suites,
    }
}

/// Detecta navegadores ya instalados en el sistema (Windows y Linux 32/64 bits)
/// sin descargar ningún binario adicional.
pub fn detect_browsers() -> Vec<DetectedBrowser> {
    let mut found = Vec::new();

    #[cfg(target_os = "windows")]
    {
        let program_files =
            std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".into());
        let program_files_x86 = std::env::var("ProgramFiles(x86)")
            .unwrap_or_else(|_| r"C:\Program Files (x86)".into());
        let local_app_data = std::env::var("LOCALAPPDATA").unwrap_or_default();

        let candidates: Vec<(&str, &str, &str, bool, Vec<PathBuf>)> = vec![
            (
                "edge",
                "Microsoft Edge",
                "Chromium",
                true,
                vec![
                    PathBuf::from(&program_files_x86).join(r"Microsoft\Edge\Application\msedge.exe"),
                    PathBuf::from(&program_files).join(r"Microsoft\Edge\Application\msedge.exe"),
                    PathBuf::from(&local_app_data).join(r"Microsoft\Edge\Application\msedge.exe"),
                ],
            ),
            (
                "chrome",
                "Google Chrome",
                "Chromium",
                true,
                vec![
                    PathBuf::from(&program_files).join(r"Google\Chrome\Application\chrome.exe"),
                    PathBuf::from(&program_files_x86).join(r"Google\Chrome\Application\chrome.exe"),
                    PathBuf::from(&local_app_data).join(r"Google\Chrome\Application\chrome.exe"),
                ],
            ),
            (
                "brave",
                "Brave Browser",
                "Chromium",
                true,
                vec![
                    PathBuf::from(&program_files)
                        .join(r"BraveSoftware\Brave-Browser\Application\brave.exe"),
                    PathBuf::from(&program_files_x86)
                        .join(r"BraveSoftware\Brave-Browser\Application\brave.exe"),
                    PathBuf::from(&local_app_data)
                        .join(r"BraveSoftware\Brave-Browser\Application\brave.exe"),
                ],
            ),
            (
                "opera",
                "Opera",
                "Chromium",
                true,
                vec![
                    PathBuf::from(&local_app_data).join(r"Programs\Opera\opera.exe"),
                    PathBuf::from(&local_app_data).join(r"Programs\Opera GX\opera.exe"),
                    PathBuf::from(&program_files).join(r"Opera\opera.exe"),
                ],
            ),
            (
                "vivaldi",
                "Vivaldi",
                "Chromium",
                true,
                vec![
                    PathBuf::from(&local_app_data).join(r"Vivaldi\Application\vivaldi.exe"),
                    PathBuf::from(&program_files).join(r"Vivaldi\Application\vivaldi.exe"),
                ],
            ),
            (
                "firefox",
                "Mozilla Firefox",
                "Gecko",
                false,
                vec![
                    PathBuf::from(&program_files).join(r"Mozilla Firefox\firefox.exe"),
                    PathBuf::from(&program_files_x86).join(r"Mozilla Firefox\firefox.exe"),
                    PathBuf::from(&local_app_data).join(r"Mozilla Firefox\firefox.exe"),
                ],
            ),
        ];

        for (id, name, engine, cdp, paths) in candidates {
            if let Some(existing) = paths.into_iter().find(|p| p.is_file()) {
                found.push(DetectedBrowser {
                    id: id.to_string(),
                    name: name.to_string(),
                    path: existing.to_string_lossy().to_string(),
                    engine: engine.to_string(),
                    cdp_supported: cdp,
                    recommended: false,
                });
            }
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        use std::path::Path;
        let path_dirs: Vec<PathBuf> = std::env::var("PATH")
            .unwrap_or_default()
            .split(':')
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .collect();

        let find_linux_bin = |explicit: &[&str], names: &[&str]| -> Option<PathBuf> {
            if let Some(p) = explicit.iter().map(Path::new).find(|p| p.is_file()) {
                return Some(p.to_path_buf());
            }
            for dir in &path_dirs {
                for n in names {
                    let cand = dir.join(n);
                    if cand.is_file() {
                        return Some(cand);
                    }
                }
            }
            None
        };

        let candidates: Vec<(&str, &str, &str, bool, Vec<&str>, Vec<&str>)> = vec![
            (
                "chromium",
                "Chromium",
                "Chromium",
                true,
                vec!["/usr/bin/chromium", "/usr/bin/chromium-browser", "/snap/bin/chromium"],
                vec!["chromium", "chromium-browser"],
            ),
            (
                "chrome",
                "Google Chrome",
                "Chromium",
                true,
                vec!["/usr/bin/google-chrome", "/usr/bin/google-chrome-stable"],
                vec!["google-chrome", "google-chrome-stable"],
            ),
            (
                "edge",
                "Microsoft Edge",
                "Chromium",
                true,
                vec!["/usr/bin/microsoft-edge", "/usr/bin/microsoft-edge-stable"],
                vec!["microsoft-edge", "microsoft-edge-stable"],
            ),
            (
                "brave",
                "Brave Browser",
                "Chromium",
                true,
                vec!["/usr/bin/brave-browser", "/usr/bin/brave", "/snap/bin/brave"],
                vec!["brave-browser", "brave"],
            ),
            (
                "opera",
                "Opera",
                "Chromium",
                true,
                vec!["/usr/bin/opera", "/snap/bin/opera"],
                vec!["opera"],
            ),
            (
                "vivaldi",
                "Vivaldi",
                "Chromium",
                true,
                vec!["/usr/bin/vivaldi", "/usr/bin/vivaldi-stable"],
                vec!["vivaldi", "vivaldi-stable"],
            ),
            (
                "firefox",
                "Mozilla Firefox",
                "Gecko",
                false,
                vec!["/usr/bin/firefox", "/usr/bin/firefox-esr", "/snap/bin/firefox"],
                vec!["firefox", "firefox-esr"],
            ),
        ];

        for (id, name, engine, cdp, paths, bin_names) in candidates {
            if let Some(existing) = find_linux_bin(&paths, &bin_names) {
                found.push(DetectedBrowser {
                    id: id.to_string(),
                    name: name.to_string(),
                    path: existing.to_string_lossy().to_string(),
                    engine: engine.to_string(),
                    cdp_supported: cdp,
                    recommended: false,
                });
            }
        }
    }

    if let Some(first_cdp) = found.iter_mut().find(|b| b.cdp_supported) {
        first_cdp.recommended = true;
    }

    found
}

fn find_free_port() -> Result<u16, String> {
    let listener = TcpListener::bind("127.0.0.1:0")
        .map_err(|e| format!("No se pudo reservar puerto local: {}", e))?;
    let port = listener
        .local_addr()
        .map_err(|e| format!("Error leyendo puerto: {}", e))?
        .port();
    Ok(port)
}

fn query_cdp_version(port: u16) -> Option<serde_json::Value> {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).ok()?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let req = format!(
        "GET /json/version HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\n\r\n",
        port
    );
    stream.write_all(req.as_bytes()).ok()?;

    let mut buf = Vec::new();
    let _ = stream.read_to_end(&mut buf);
    let raw = String::from_utf8_lossy(&buf);
    let body = raw.split("\r\n\r\n").nth(1)?;
    serde_json::from_str(body).ok()
}

pub fn test_cdp_browser(browser: &DetectedBrowser, url: &str, visible: bool) -> CdpTestResult {
    if !browser.cdp_supported {
        return CdpTestResult {
            ok: false,
            browser_name: browser.name.clone(),
            cdp_port: 0,
            browser_version: None,
            websocket_url: None,
            message: format!(
                "{} usa motor {}. Para control directo sin drivers externos (CDP), selecciona Edge, Chrome, Brave, Opera o Chromium.",
                browser.name, browser.engine
            ),
        };
    }

    let port = match find_free_port() {
        Ok(p) => p,
        Err(e) => {
            return CdpTestResult {
                ok: false,
                browser_name: browser.name.clone(),
                cdp_port: 0,
                browser_version: None,
                websocket_url: None,
                message: e,
            };
        }
    };

    let profile_dir = std::env::temp_dir().join(format!("jsbot_cdp_profile_{}", port));
    let _ = std::fs::create_dir_all(&profile_dir);

    let mut cmd = Command::new(&browser.path);
    cmd.arg(format!("--remote-debugging-port={}", port))
        .arg(format!("--user-data-dir={}", profile_dir.display()))
        .arg("--no-first-run")
        .arg("--no-default-browser-check")
        .arg("--disable-popup-blocking")
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    #[cfg(target_os = "windows")]
    {
        if !visible {
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
    }
    #[cfg(target_os = "linux")]
    {
        cmd.arg("--no-sandbox").arg("--disable-dev-shm-usage");
    }

    if !visible {
        cmd.arg("--headless=new");
    }

    let target_url = if url.trim().is_empty() {
        "about:blank"
    } else {
        url.trim()
    };
    cmd.arg(target_url);

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            return CdpTestResult {
                ok: false,
                browser_name: browser.name.clone(),
                cdp_port: port,
                browser_version: None,
                websocket_url: None,
                message: format!("No se pudo lanzar {}: {}", browser.name, e),
            };
        }
    };

    let mut info = None;
    for _ in 0..30 {
        thread::sleep(Duration::from_millis(200));
        if let Some(json) = query_cdp_version(port) {
            info = Some(json);
            break;
        }
    }

    if !visible {
        let _ = child.kill();
    }

    if let Some(json) = info {
        let version = json
            .get("Browser")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        let ws_url = json
            .get("webSocketDebuggerUrl")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());

        CdpTestResult {
            ok: true,
            browser_name: browser.name.clone(),
            cdp_port: port,
            browser_version: version,
            websocket_url: ws_url,
            message: format!(
                "Conexión CDP exitosa con {} en puerto {} (cero descargas externas).",
                browser.name, port
            ),
        }
    } else {
        let _ = child.kill();
        CdpTestResult {
            ok: false,
            browser_name: browser.name.clone(),
            cdp_port: port,
            browser_version: None,
            websocket_url: None,
            message: format!(
                "{} se inició, pero no respondió en el puerto CDP {} tras 6 segundos.",
                browser.name, port
            ),
        }
    }
}
