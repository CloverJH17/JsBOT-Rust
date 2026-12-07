use crate::browsers::DetectedBrowser;
use crate::config::{INFOAPP_SERVICES_URL, INFOAPP_URL};
use crate::etl::fecha_actual_ymd;
use crate::planillas::{
    generar_ods_multisheet, generar_xlsx_multisheet, FilaEstilizada, HojaPlanilla,
};
use crate::rpa::{realizar_login, CdpClient};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ActividadAuditada {
    pub id_actividad: String,
    pub fecha: String,
    pub fecha_raw: String,
    pub uid: String,
    pub info_id: String,
    pub responsable: String,
    pub linea_accion: String,
    pub tipo_reporte: String,
    pub dimensiones: String,
    pub area: String,
    pub taller: String,
    pub titulo: String,
    pub participantes: u32,
    pub part_fe: u32,
    pub part_ma: u32,
    pub productos: u32,
    pub tipo_clasificacion: String, // "formacion" | "producto" | "otra"
    pub tipo_label: String,         // "Formación" | "Producto" | "Otras Actividades"
    pub estado: String,
    pub municipio: String,
    pub parroquia: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ServicioAuditado {
    pub id: String,
    pub fecha: String,
    pub fecha_raw: String,
    pub uid: String,
    pub info_id: String,
    pub servicio: String,
    pub cedula: String,
    pub cedulado: bool,
    pub id_usuario: String,
    pub usuario: String,
    pub profesion: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ResumenFacilitador {
    pub uid: String,
    pub nombre: String,
    pub info_id: String,
    pub formaciones: usize,
    pub estudiantes: u32,
    pub productos: usize,
    pub otras: usize,
    pub total_act: usize,
    pub servicios: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ConciliacionResultado {
    pub cuadra: bool,
    pub porcentaje_cuadre: f64,
    pub dictamen: String,
    pub hallazgos: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct DiagnosticoFacilitador {
    pub salud_reporte: String, // "excelente" | "atencion_requerida"
    pub sin_participantes_count: usize,
    pub sin_participantes_titulos: Vec<String>,
    pub mensaje: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ServicioConteo {
    pub servicio: String,
    pub cantidad: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AuditoriaState {
    pub running: bool,
    pub finished: bool,
    pub paso_actual: String,
    pub criterio_label: String,
    pub modo: String,
    pub criterio: String,
    pub desde: String,
    pub hasta: String,
    pub rol_auditor: bool,
    pub motor_usado: String,
    pub generado_en: String,
    pub total_actividades: usize,
    pub total_declarado_servidor: usize,
    pub total_formaciones: usize,
    pub total_productos: usize,
    pub total_otras: usize,
    /// Participantes reales de formación (regla crítica: solo línea "formacion")
    pub total_estudiantes: u32,
    /// Alias de compatibilidad UI igual a total_estudiantes
    pub total_participantes: u32,
    pub sedes_unicas: usize,
    pub total_servicios: usize,
    pub cedulados_serv: usize,
    pub no_cedulados_serv: usize,
    pub top_servicio: String,
    pub top_servicio_count: usize,
    pub actividades: Vec<ActividadAuditada>,
    pub servicios: Vec<ServicioAuditado>,
    pub resumen_facilitadores: Vec<ResumenFacilitador>,
    pub conteo_servicios: Vec<ServicioConteo>,
    pub conciliacion: ConciliacionResultado,
    pub diagnostico: DiagnosticoFacilitador,
    pub error_fatal: Option<String>,
}

impl Default for AuditoriaState {
    fn default() -> Self {
        Self {
            running: false,
            finished: false,
            paso_actual: String::new(),
            criterio_label: String::new(),
            modo: "uid".into(),
            criterio: String::new(),
            desde: String::new(),
            hasta: String::new(),
            rol_auditor: false,
            motor_usado: String::new(),
            generado_en: String::new(),
            total_actividades: 0,
            total_declarado_servidor: 0,
            total_formaciones: 0,
            total_productos: 0,
            total_otras: 0,
            total_estudiantes: 0,
            total_participantes: 0,
            sedes_unicas: 0,
            total_servicios: 0,
            cedulados_serv: 0,
            no_cedulados_serv: 0,
            top_servicio: String::new(),
            top_servicio_count: 0,
            actividades: Vec::new(),
            servicios: Vec::new(),
            resumen_facilitadores: Vec::new(),
            conteo_servicios: Vec::new(),
            conciliacion: ConciliacionResultado {
                cuadra: true,
                porcentaje_cuadre: 100.0,
                dictamen: "SIN DATOS".into(),
                hallazgos: Vec::new(),
            },
            diagnostico: DiagnosticoFacilitador::default(),
            error_fatal: None,
        }
    }
}

pub struct AuditoriaManager {
    pub state: Mutex<AuditoriaState>,
    pub cancel_flag: AtomicBool,
}

impl AuditoriaManager {
    pub fn new() -> Self {
        Self {
            state: Mutex::new(AuditoriaState::default()),
            cancel_flag: AtomicBool::new(false),
        }
    }

    pub fn cargar_cache(&self) -> Option<AuditoriaState> {
        let loaded = cargar_cache_auditoria()?;
        let mut st = self.state.lock().unwrap();
        *st = loaded.clone();
        Some(loaded)
    }

    pub fn exportar_reporte(&self, formato: &str) -> Option<(String, Vec<u8>)> {
        let st = self.state.lock().unwrap().clone();
        if st.actividades.is_empty() && st.servicios.is_empty() {
            return None;
        }
        let (fname, bytes) = generar_archivo_auditoria(&st, formato);
        guardar_copia_reporte_local(&fname, &bytes);
        Some((fname, bytes))
    }
}

/// Clasificación matemática y cualitativa oficial de actividades de Infocentro
/// (idéntica a `motor_export_auditoria.py::clasificar_actividad_datos`)
pub fn clasificar_actividad(
    line_action: &str,
    report_type: &str,
    taller: &str,
    titulo: &str,
    prod_val: u32,
) -> (&'static str, &'static str) {
    let dims_lower = format!("{} {} {} {}", line_action, report_type, taller, titulo).to_lowercase();

    let kw_formacion = [
        "aprendizaje",
        "robótica",
        "robotica",
        "taller",
        "curso",
        "formación",
        "formacion",
        "capacitación",
        "capacitacion",
        "diplomado",
        "seminario",
        "alfabetización",
        "alfabetizacion",
        "inducción",
        "induccion",
    ];
    if kw_formacion.iter().any(|k| dims_lower.contains(k)) {
        return ("formacion", "Formación");
    }

    let kw_producto = [
        "producto",
        "contenido",
        "medios digitales",
        "comunicación",
        "comunicacion",
        "diseño",
        "audiovisual",
    ];
    if prod_val > 0 || kw_producto.iter().any(|k| dims_lower.contains(k)) {
        return ("producto", "Producto");
    }

    ("otra", "Otras Actividades")
}

fn cache_path() -> PathBuf {
    PathBuf::from("logs").join("ultima_busqueda_inspector.json")
}

pub fn guardar_cache_auditoria(st: &AuditoriaState) {
    let path = cache_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string(st) {
        let tmp = path.with_extension("json.tmp");
        if fs::write(&tmp, json).is_ok() {
            let _ = fs::rename(&tmp, &path);
        }
    }
}

pub fn cargar_cache_auditoria() -> Option<AuditoriaState> {
    let content = fs::read_to_string(cache_path()).ok()?;
    let mut st: AuditoriaState = serde_json::from_str(&content).ok()?;
    st.running = false;
    st.finished = true;
    Some(st)
}

fn sanitize_sql_text(val: &str) -> String {
    let clean = val
        .replace("--", "")
        .replace("/*", "")
        .replace("*/", "")
        .replace(';', "")
        .replace('\0', "");
    clean
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == ' ' || *c == '.' || *c == '-')
        .collect::<String>()
        .trim()
        .to_string()
}

fn sanitize_sql_code(val: &str) -> String {
    val.replace("--", "")
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect::<String>()
        .trim()
        .to_string()
}

fn validate_sql_date(val: &str) -> String {
    let s = val.trim();
    if s.len() == 10
        && s.as_bytes()[4] == b'-'
        && s.as_bytes()[7] == b'-'
        && s[..4].chars().all(|c| c.is_ascii_digit())
        && s[5..7].chars().all(|c| c.is_ascii_digit())
        && s[8..10].chars().all(|c| c.is_ascii_digit())
    {
        s.to_string()
    } else {
        String::new()
    }
}

fn limpiar_campo_csv(val: &str) -> String {
    let mut s = val.trim();
    if (s.starts_with('\'') && s.ends_with('\'')) || (s.starts_with('"') && s.ends_with('"')) {
        if s.len() >= 2 {
            s = s[1..s.len() - 1].trim();
        }
    }
    s.to_string()
}

fn format_date_dmy(date_iso: &str) -> String {
    let parts: Vec<&str> = date_iso.split('-').collect();
    if parts.len() == 3 && parts[0].len() == 4 {
        format!("{}/{}/{}", parts[2], parts[1], parts[0])
    } else {
        date_iso.to_string()
    }
}

/// Parsea el CSV pipe-delimitado (`|`) devuelto por `csv_pdo.php` para `DB_name=reports`
pub fn parsear_csv_actividades_infoapp(texto: &str) -> Vec<ActividadAuditada> {
    let mut lines = texto.lines().filter(|l| !l.trim().is_empty());
    let Some(header_line) = lines.next() else {
        return Vec::new();
    };
    let cabeceras: Vec<String> = header_line
        .split('|')
        .map(|c| limpiar_campo_csv(c).to_lowercase())
        .collect();
    if cabeceras.len() < 10 {
        return Vec::new();
    }
    let col_map: HashMap<String, usize> = cabeceras
        .iter()
        .enumerate()
        .map(|(i, n)| (n.clone(), i))
        .collect();

    let get = |row: &[&str], name: &str, def_idx: usize| -> String {
        if let Some(&idx) = col_map.get(name) {
            if let Some(v) = row.get(idx) {
                return limpiar_campo_csv(v);
            }
        }
        row.get(def_idx)
            .map(|v| limpiar_campo_csv(v))
            .unwrap_or_default()
    };

    let mut out = Vec::new();
    let mut vistos = HashSet::new();

    for line in lines {
        let cols: Vec<&str> = line.split('|').collect();
        if cols.len() < 10 {
            continue;
        }
        let act_id = get(&cols, "id", 0);
        if act_id.is_empty() || !vistos.insert(act_id.clone()) {
            continue;
        }

        let info_id_db = get(&cols, "info_id", 1);
        let code_info = get(&cols, "code_info", 4);
        let user_id = get(&cols, "user_id", 5);
        let line_action = get(&cols, "line_action", 6);
        let report_type = get(&cols, "report_type", 7);
        let estate_val = get(&cols, "estate", 11);
        let muni_val = get(&cols, "municipality", 12);
        let parish_val = get(&cols, "parish", 13);
        let title = get(&cols, "activity_title", 16);
        let date_ini = get(&cols, "date_ini", 18);

        let fe: u32 = get(&cols, "person_fe", 25).parse().unwrap_or(0);
        let ma: u32 = get(&cols, "person_ma", 26).parse().unwrap_or(0);
        let part_tot = fe + ma;

        let resp_name = get(&cols, "responsible_name", 27);
        let prod_val: u32 = get(&cols, "total_products", 41).parse().unwrap_or(0);
        let taller = get(&cols, "tipo_taller", 42);

        let dims_raw = format!("{} % {} % {}", line_action, report_type, taller);
        let dims = dims_raw.trim_matches(|c| c == ' ' || c == '%').to_string();
        let (clasif, label) =
            clasificar_actividad(&line_action, &report_type, &taller, &title, prod_val);

        out.push(ActividadAuditada {
            id_actividad: act_id.clone(),
            fecha: format_date_dmy(&date_ini),
            fecha_raw: date_ini,
            uid: user_id.clone(),
            info_id: if code_info.is_empty() {
                info_id_db
            } else {
                code_info
            },
            responsable: if resp_name.is_empty() {
                format!("UID {}", user_id)
            } else {
                resp_name
            },
            linea_accion: line_action.clone(),
            tipo_reporte: report_type.clone(),
            dimensiones: if dims.is_empty() {
                if title.is_empty() {
                    "General".into()
                } else {
                    title.clone()
                }
            } else {
                dims.clone()
            },
            area: if !report_type.is_empty() {
                report_type
            } else if !line_action.is_empty() {
                line_action
            } else {
                "General".into()
            },
            taller: if !taller.is_empty() {
                taller
            } else if !title.is_empty() {
                title.clone()
            } else {
                "Actividad Institucional".into()
            },
            titulo: if !title.is_empty() {
                title
            } else if !dims.is_empty() {
                dims
            } else {
                format!("Actividad {}", act_id)
            },
            participantes: part_tot,
            part_fe: fe,
            part_ma: ma,
            productos: prod_val,
            tipo_clasificacion: clasif.to_string(),
            tipo_label: label.to_string(),
            estado: estate_val,
            municipio: muni_val,
            parroquia: parish_val,
        });
    }

    out
}

/// Parsea el CSV pipe-delimitado (`|`) devuelto por `csv_pdo.php` para `DB_name=services_users`
pub fn parsear_csv_servicios_infoapp(texto: &str) -> Vec<ServicioAuditado> {
    let mut lines = texto.lines().filter(|l| !l.trim().is_empty());
    let Some(header_line) = lines.next() else {
        return Vec::new();
    };
    let cabeceras: Vec<String> = header_line
        .split('|')
        .map(|c| limpiar_campo_csv(c).to_lowercase())
        .collect();
    if cabeceras.len() < 8 {
        return Vec::new();
    }
    let col_map: HashMap<String, usize> = cabeceras
        .iter()
        .enumerate()
        .map(|(i, n)| (n.clone(), i))
        .collect();

    let get = |row: &[&str], name: &str, def_idx: usize| -> String {
        if let Some(&idx) = col_map.get(name) {
            if let Some(v) = row.get(idx) {
                return limpiar_campo_csv(v);
            }
        }
        row.get(def_idx)
            .map(|v| limpiar_campo_csv(v))
            .unwrap_or_default()
    };

    let mut out = Vec::new();
    let mut vistos = HashSet::new();

    for line in lines {
        let cols: Vec<&str> = line.split('|').collect();
        if cols.len() < 8 {
            continue;
        }
        let srv_id = get(&cols, "id", 0);
        if srv_id.is_empty() || !vistos.insert(srv_id.clone()) {
            continue;
        }

        let user_id = get(&cols, "user_id", 1);
        let info_id_db = get(&cols, "info_id", 2);
        let info_cod = get(&cols, "user_info_cod", 3);
        let nombres = get(&cols, "user_nombres", 4);
        let apellidos = get(&cols, "user_apellidos", 5);
        let dni = get(&cols, "user_dni", 6);
        let profesion = get(&cols, "user_profesion", 17);
        let tipo_srv = get(&cols, "user_tipo_servicio", 24);
        let fecha_srv = get(&cols, "user_fecha_servicio", 25);

        let nombre_completo = format!("{} {}", nombres, apellidos).trim().to_string();
        let cedulado = !dni.is_empty() && dni != "0" && dni.len() >= 5;
        let cedula_val = if !dni.is_empty() && dni != "0" {
            dni
        } else {
            "No cedulado".into()
        };

        out.push(ServicioAuditado {
            id: srv_id.clone(),
            fecha: format_date_dmy(&fecha_srv),
            fecha_raw: fecha_srv,
            uid: user_id.clone(),
            info_id: if info_cod.is_empty() {
                info_id_db
            } else {
                info_cod
            },
            servicio: if tipo_srv.is_empty() {
                "Servicio Comunitario".into()
            } else {
                tipo_srv
            },
            cedula: cedula_val,
            cedulado,
            id_usuario: user_id,
            usuario: if nombre_completo.is_empty() {
                format!("Usuario {}", srv_id)
            } else {
                nombre_completo
            },
            profesion: if profesion.is_empty() {
                "S/D".into()
            } else {
                profesion
            },
        });
    }

    out
}

fn normalize_fecha_to_iso(s: &str) -> Option<String> {
    let t = s.trim();
    if t.len() >= 10 {
        let p = &t[..10];
        let b = p.as_bytes();
        // YYYY-MM-DD
        if b[4] == b'-' && b[7] == b'-' && p[..4].chars().all(|c| c.is_ascii_digit()) {
            return Some(p.to_string());
        }
        // DD/MM/YYYY o DD-MM-YYYY
        if (b[2] == b'/' || b[2] == b'-')
            && (b[5] == b'/' || b[5] == b'-')
            && p[6..10].chars().all(|c| c.is_ascii_digit())
        {
            return Some(format!("{}-{}-{}", &p[6..10], &p[3..5], &p[..2]));
        }
    }
    None
}

/// 7 verificaciones antagónicas de integridad matemática y documental (`auditor_reportes.py:953-1065`)
pub fn conciliar_balance_auditoria(
    actividades: &[ActividadAuditada],
    servicios: &[ServicioAuditado],
    resumen_fac: &[ResumenFacilitador],
    total_declarado_servidor: usize,
    f_ini: &str,
    f_fin: &str,
) -> ConciliacionResultado {
    let mut hallazgos = Vec::new();
    let total_act = actividades.len();

    let total_form = actividades
        .iter()
        .filter(|a| a.tipo_clasificacion == "formacion")
        .count();
    let total_prod = actividades
        .iter()
        .filter(|a| a.tipo_clasificacion == "producto")
        .count();
    let total_otr = actividades
        .iter()
        .filter(|a| a.tipo_clasificacion == "otra")
        .count();
    let total_est: u32 = actividades
        .iter()
        .filter(|a| a.tipo_clasificacion == "formacion")
        .map(|a| a.participantes)
        .sum();
    let total_serv = servicios.len();

    // 1. Doble partida actividades
    let sum_fac_act: usize = resumen_fac.iter().map(|f| f.total_act).sum();
    if sum_fac_act != total_act {
        hallazgos.push(format!(
            "Descuadre de Actividades por facilitador: suma ({}) != total ({}).",
            sum_fac_act, total_act
        ));
    }

    // 2. Doble partida estudiantes (solo formación)
    let sum_fac_est: u32 = resumen_fac.iter().map(|f| f.estudiantes).sum();
    if sum_fac_est != total_est {
        hallazgos.push(format!(
            "Descuadre de Formados reales: suma facilitadores ({}) != total ({}).",
            sum_fac_est, total_est
        ));
    }

    // 3. Doble partida servicios
    let sum_fac_serv: usize = resumen_fac.iter().map(|f| f.servicios).sum();
    if sum_fac_serv != total_serv {
        hallazgos.push(format!(
            "Descuadre de Servicios: suma facilitadores ({}) != total ({}).",
            sum_fac_serv, total_serv
        ));
    }

    // 4. Integridad cualitativa
    if total_form + total_prod + total_otr != total_act {
        hallazgos.push(format!(
            "Descuadre cualitativo: Form({}) + Prod({}) + Otr({}) != {}.",
            total_form, total_prod, total_otr, total_act
        ));
    }

    // 5. Detección de IDs duplicados
    let mut vistos = HashSet::new();
    let mut dups = 0usize;
    for a in actividades {
        let id = a.id_actividad.trim();
        if !id.is_empty() && id != "0" && id != "-" && !vistos.insert(id.to_string()) {
            dups += 1;
        }
    }
    if dups > 0 {
        hallazgos.push(format!("Se detectaron {} ID(s) de actividad duplicados.", dups));
    }

    // 6. Fechas extemporáneas
    let ini_iso = normalize_fecha_to_iso(f_ini);
    let fin_iso = normalize_fecha_to_iso(f_fin);
    if ini_iso.is_some() || fin_iso.is_some() {
        let mut extemp = 0usize;
        for a in actividades {
            if let Some(f_iso) = normalize_fecha_to_iso(&a.fecha_raw).or_else(|| normalize_fecha_to_iso(&a.fecha)) {
                if let Some(ref i) = ini_iso {
                    if &f_iso < i {
                        extemp += 1;
                        continue;
                    }
                }
                if let Some(ref f) = fin_iso {
                    if &f_iso > f {
                        extemp += 1;
                    }
                }
            }
        }
        if extemp > 0 {
            hallazgos.push(format!(
                "{} actividad(es) fuera del rango de fechas {}..{}.",
                extemp, f_ini, f_fin
            ));
        }
    }

    // 7. Diferencia contra total declarado en el banner de InfoApp
    if total_declarado_servidor > total_act {
        hallazgos.push(format!(
            "Pérdida de extracción: InfoApp reportó {} registros pero se capturaron {}.",
            total_declarado_servidor, total_act
        ));
    }

    let cuadra = hallazgos.is_empty();
    let pct = if cuadra {
        100.0
    } else {
        (100.0 - (hallazgos.len() as f64) * 15.0).max(0.0)
    };
    let dictamen = if total_act == 0 && total_serv == 0 {
        "SIN REGISTROS".to_string()
    } else if cuadra {
        "CUADRADO (100%)".to_string()
    } else {
        format!("DISCREPANCIA ({} hallazgo(s) detectado(s))", hallazgos.len())
    };

    ConciliacionResultado {
        cuadra,
        porcentaje_cuadre: pct,
        dictamen,
        hallazgos,
    }
}

pub fn evaluar_diagnostico_facilitador(actividades: &[ActividadAuditada]) -> DiagnosticoFacilitador {
    let mut sin_part = Vec::new();
    for a in actividades {
        if a.participantes == 0 && a.tipo_clasificacion != "producto" {
            sin_part.push(format!("{} ({})", a.titulo, a.fecha));
        }
    }
    let count = sin_part.len();
    if count == 0 {
        DiagnosticoFacilitador {
            salud_reporte: "excelente".into(),
            sin_participantes_count: 0,
            sin_participantes_titulos: Vec::new(),
            mensaje: "Todas las actividades formativas/comunitarias tienen participantes o respaldo.".into(),
        }
    } else {
        DiagnosticoFacilitador {
            salud_reporte: "atencion_requerida".into(),
            sin_participantes_count: count,
            sin_participantes_titulos: sin_part.into_iter().take(10).collect(),
            mensaje: format!(
                "{} actividad(es) no-producto con 0 participantes (posibles borradores sin lista cargada).",
                count
            ),
        }
    }
}

fn consolidar_estado(
    actividades_raw: Vec<ActividadAuditada>,
    servicios: Vec<ServicioAuditado>,
    total_declarado_servidor: usize,
    modo: &str,
    criterio: &str,
    desde: &str,
    hasta: &str,
    rol_auditor: bool,
    motor_usado: &str,
) -> AuditoriaState {
    // Re-clasificar uniformemente todas las actividades
    let mut actividades = Vec::with_capacity(actividades_raw.len());
    let mut sedes = HashSet::new();
    let mut formaciones = Vec::new();
    let mut productos = Vec::new();
    let mut otras = Vec::new();

    for mut a in actividades_raw {
        let (clasif, label) = clasificar_actividad(
            &a.linea_accion,
            &a.tipo_reporte,
            &a.taller,
            &a.titulo,
            a.productos,
        );
        a.tipo_clasificacion = clasif.to_string();
        a.tipo_label = label.to_string();
        if !a.info_id.trim().is_empty() {
            sedes.insert(a.info_id.trim().to_uppercase());
        }
        match clasif {
            "formacion" => formaciones.push(a.clone()),
            "producto" => productos.push(a.clone()),
            _ => otras.push(a.clone()),
        }
        actividades.push(a);
    }

    let total_formaciones = formaciones.len();
    let total_productos = productos.len();
    let total_otras = otras.len();
    // REGLA CRÍTICA: Solo las actividades clasificadas como "formacion" suman participantes reales
    let total_estudiantes: u32 = formaciones.iter().map(|a| a.participantes).sum();

    // Agrupar resumen por facilitador
    let mut mapa_fac: BTreeMap<String, ResumenFacilitador> = BTreeMap::new();
    for a in &actividades {
        let key = if !a.uid.trim().is_empty() {
            a.uid.trim().to_string()
        } else {
            a.responsable.trim().to_string()
        };
        let entry = mapa_fac.entry(key).or_insert_with(|| ResumenFacilitador {
            uid: if a.uid.is_empty() { "S/D".into() } else { a.uid.clone() },
            nombre: if a.responsable.is_empty() {
                "Sin Nombre".into()
            } else {
                a.responsable.clone()
            },
            info_id: if a.info_id.is_empty() {
                "S/D".into()
            } else {
                a.info_id.clone()
            },
            ..Default::default()
        });
        entry.total_act += 1;
        match a.tipo_clasificacion.as_str() {
            "formacion" => {
                entry.formaciones += 1;
                entry.estudiantes += a.participantes;
            }
            "producto" => entry.productos += 1,
            _ => entry.otras += 1,
        }
    }

    // Fusión de servicios al resumen por facilitador
    let mut conteo_srv_map: HashMap<String, usize> = HashMap::new();
    let mut cedulados_serv = 0usize;
    for s in &servicios {
        if s.cedulado {
            cedulados_serv += 1;
        }
        *conteo_srv_map.entry(s.servicio.clone()).or_insert(0) += 1;

        let key = if !s.uid.trim().is_empty() {
            s.uid.trim().to_string()
        } else {
            s.info_id.trim().to_string()
        };
        let entry = mapa_fac.entry(key).or_insert_with(|| ResumenFacilitador {
            uid: if s.uid.is_empty() { "S/D".into() } else { s.uid.clone() },
            nombre: if s.uid.is_empty() {
                "Facilitador Sede".into()
            } else {
                format!("Facilitador UID {}", s.uid)
            },
            info_id: if s.info_id.is_empty() {
                "S/D".into()
            } else {
                s.info_id.clone()
            },
            ..Default::default()
        });
        entry.servicios += 1;
    }

    let resumen_facilitadores: Vec<ResumenFacilitador> = mapa_fac.into_values().collect();
    let mut conteo_servicios: Vec<ServicioConteo> = conteo_srv_map
        .into_iter()
        .map(|(servicio, cantidad)| ServicioConteo { servicio, cantidad })
        .collect();
    conteo_servicios.sort_by(|a, b| b.cantidad.cmp(&a.cantidad));

    let (top_servicio, top_servicio_count) = conteo_servicios
        .first()
        .map(|c| (c.servicio.clone(), c.cantidad))
        .unwrap_or_else(|| ("Ninguno".into(), 0));

    let total_actividades = actividades.len();
    let total_servicios = servicios.len();
    let no_cedulados_serv = total_servicios.saturating_sub(cedulados_serv);

    let conciliacion = conciliar_balance_auditoria(
        &actividades,
        &servicios,
        &resumen_facilitadores,
        total_declarado_servidor,
        desde,
        hasta,
    );
    let diagnostico = evaluar_diagnostico_facilitador(&actividades);

    let (y, m, d) = fecha_actual_ymd();
    let generado_en = format!("{:02}/{:02}/{:04}", d, m, y);

    AuditoriaState {
        running: false,
        finished: true,
        paso_actual: format!(
            "Auditoría completada: {} actividad(es), {} formados en {} aula(s), {} servicio(s).",
            total_actividades, total_estudiantes, total_formaciones, total_servicios
        ),
        criterio_label: format!(
            "{}: {} ({} a {}){}",
            modo.to_uppercase(),
            criterio,
            desde,
            hasta,
            if rol_auditor { " · Rol Auditor" } else { "" }
        ),
        modo: modo.to_string(),
        criterio: criterio.to_string(),
        desde: desde.to_string(),
        hasta: hasta.to_string(),
        rol_auditor,
        motor_usado: motor_usado.to_string(),
        generado_en,
        total_actividades,
        total_declarado_servidor: total_declarado_servidor.max(total_actividades),
        total_formaciones,
        total_productos,
        total_otras,
        total_estudiantes,
        total_participantes: total_estudiantes,
        sedes_unicas: sedes.len().max(if total_actividades > 0 || total_servicios > 0 { 1 } else { 0 }),
        total_servicios,
        cedulados_serv,
        no_cedulados_serv,
        top_servicio,
        top_servicio_count,
        actividades,
        servicios,
        resumen_facilitadores,
        conteo_servicios,
        conciliacion,
        diagnostico,
        error_fatal: None,
    }
}

pub fn generar_archivo_auditoria(st: &AuditoriaState, formato: &str) -> (String, Vec<u8>) {
    let safe_crit: String = st
        .criterio
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    let crit_part = if safe_crit.is_empty() { "consulta" } else { &safe_crit };
    let base_name = format!("Auditoria_{}_{}", st.modo, crit_part);

    if formato.eq_ignore_ascii_case("csv") {
        let mut csv = String::from("\u{FEFF}ID,Fecha,UID,Infocentro,Clasificacion,Titulo,Dimensiones,Participantes,Productos,Responsable\r\n");
        let q = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
        for a in &st.actividades {
            csv.push_str(&format!(
                "{},{},{},{},{},{},{},{},{},{}\r\n",
                q(&a.id_actividad),
                q(&a.fecha),
                q(&a.uid),
                q(&a.info_id),
                q(&a.tipo_label),
                q(&a.titulo),
                q(&a.dimensiones),
                a.participantes,
                a.productos,
                q(&a.responsable)
            ));
        }
        let bytes = csv.into_bytes();
        return (format!("{}.csv", base_name), bytes);
    }

    // Construir el libro oficial de 4 hojas (Resumen por Facilitador, Actividades, Servicios, Resumen Ejecutivo)
    let mut filas_h1 = vec![FilaEstilizada::header(vec![
        "UID".into(),
        "Facilitador / Responsable".into(),
        "Formaciones".into(),
        "Estudiantes".into(),
        "Productos".into(),
        "Otras Actividades".into(),
        "Servicios".into(),
        "Total Act.".into(),
    ])];

    let mut por_sede: BTreeMap<String, Vec<&ResumenFacilitador>> = BTreeMap::new();
    for f in &st.resumen_facilitadores {
        let sede = if f.info_id.trim().is_empty() {
            "Sin Sede / S/D".to_string()
        } else {
            f.info_id.clone()
        };
        por_sede.entry(sede).or_default().push(f);
    }

    let mut g_form = 0usize;
    let mut g_est = 0u32;
    let mut g_prod = 0usize;
    let mut g_otr = 0usize;
    let mut g_srv = 0usize;
    let mut g_act = 0usize;

    for (sede, facs) in por_sede {
        filas_h1.push(FilaEstilizada::banner(format!("INFOCENTRO: {}", sede), 8));
        let (mut s_form, mut s_est, mut s_prod, mut s_otr, mut s_srv, mut s_act) =
            (0usize, 0u32, 0usize, 0usize, 0usize, 0usize);
        for f in facs {
            filas_h1.push(FilaEstilizada::normal(vec![
                f.uid.clone(),
                f.nombre.clone(),
                f.formaciones.to_string(),
                f.estudiantes.to_string(),
                f.productos.to_string(),
                f.otras.to_string(),
                f.servicios.to_string(),
                f.total_act.to_string(),
            ]));
            s_form += f.formaciones;
            s_est += f.estudiantes;
            s_prod += f.productos;
            s_otr += f.otras;
            s_srv += f.servicios;
            s_act += f.total_act;
        }
        filas_h1.push(FilaEstilizada::subtotal(vec![
            String::new(),
            format!("Subtotal {}", sede),
            s_form.to_string(),
            s_est.to_string(),
            s_prod.to_string(),
            s_otr.to_string(),
            s_srv.to_string(),
            s_act.to_string(),
        ]));
        g_form += s_form;
        g_est += s_est;
        g_prod += s_prod;
        g_otr += s_otr;
        g_srv += s_srv;
        g_act += s_act;
    }

    filas_h1.push(FilaEstilizada::total(vec![
        String::new(),
        "TOTAL GENERAL CONSOLIDADO".into(),
        g_form.to_string(),
        g_est.to_string(),
        g_prod.to_string(),
        g_otr.to_string(),
        g_srv.to_string(),
        g_act.to_string(),
    ]));

    // Hoja 2: Actividades (11 columnas A:K, orden Formaciones -> Productos -> Otras)
    let mut filas_h2 = vec![FilaEstilizada::header(vec![
        "Fecha".into(),
        "ID InfoApp".into(),
        "UID".into(),
        "Infocentro".into(),
        "Tipo Actividad".into(),
        "Área Formativa".into(),
        "Taller Específico".into(),
        "Título Pedagógico".into(),
        "Responsable".into(),
        "Participantes".into(),
        "Productos".into(),
    ])];
    for clasif_target in ["formacion", "producto", "otra"] {
        for a in st
            .actividades
            .iter()
            .filter(|a| a.tipo_clasificacion == clasif_target)
        {
            filas_h2.push(FilaEstilizada::normal(vec![
                a.fecha.clone(),
                a.id_actividad.clone(),
                a.uid.clone(),
                a.info_id.clone(),
                a.tipo_label.clone(),
                a.area.clone(),
                a.taller.clone(),
                a.titulo.clone(),
                a.responsable.clone(),
                a.participantes.to_string(),
                a.productos.to_string(),
            ]));
        }
    }

    // Hoja 3: Servicios (8 columnas A:H)
    let mut filas_h3 = vec![FilaEstilizada::header(vec![
        "Fecha".into(),
        "UID".into(),
        "Infocentro".into(),
        "Servicio / Trámite".into(),
        "Cédula".into(),
        "ID Usuario".into(),
        "Nombre del Usuario".into(),
        "Profesión / Ocupación".into(),
    ])];
    for s in &st.servicios {
        filas_h3.push(FilaEstilizada::normal(vec![
            s.fecha.clone(),
            s.uid.clone(),
            s.info_id.clone(),
            s.servicio.clone(),
            s.cedula.clone(),
            s.id_usuario.clone(),
            s.usuario.clone(),
            s.profesion.clone(),
        ]));
    }

    // Hoja 4: Resumen Ejecutivo
    let mut filas_h4 = vec![
        FilaEstilizada::titulo(
            "INFORME OFICIAL DE AUDITORÍA E INSPECCIÓN — JsBOT".into(),
            5,
        ),
        FilaEstilizada::normal(vec![String::new(), String::new()]),
        FilaEstilizada::normal(vec!["Criterio de Auditoría".into(), st.criterio_label.clone()]),
        FilaEstilizada::normal(vec!["Motor de Extracción".into(), st.motor_usado.clone()]),
        FilaEstilizada::normal(vec![
            "Rango de Fechas Evaluado".into(),
            format!("{} al {}", st.desde, st.hasta),
        ]),
        FilaEstilizada::normal(vec!["Fecha de Generación".into(), st.generado_en.clone()]),
        FilaEstilizada::normal(vec![
            "Estado de Cuadre Matemático".into(),
            st.conciliacion.dictamen.clone(),
        ]),
        FilaEstilizada::normal(vec![String::new(), String::new()]),
        FilaEstilizada::header(vec![
            "MÉTRICA AUDITADA".into(),
            "VALOR CONSOLIDADO".into(),
        ]),
        FilaEstilizada::normal(vec![
            "Total Actividades en Plataforma".into(),
            st.total_declarado_servidor.to_string(),
        ]),
        FilaEstilizada::normal(vec![
            "Total Actividades Procesadas".into(),
            st.total_actividades.to_string(),
        ]),
        FilaEstilizada::normal(vec![
            "Formaciones Académicas".into(),
            st.total_formaciones.to_string(),
        ]),
        FilaEstilizada::normal(vec![
            "Productos Comunicacionales".into(),
            st.total_productos.to_string(),
        ]),
        FilaEstilizada::normal(vec![
            "Otras Actividades / Gestión Comunal".into(),
            st.total_otras.to_string(),
        ]),
        FilaEstilizada::total(vec![
            "Estudiantes Formados en Aula (Solo Formaciones)".into(),
            st.total_estudiantes.to_string(),
        ]),
        FilaEstilizada::normal(vec![
            "Atenciones de Servicios Brindadas".into(),
            st.total_servicios.to_string(),
        ]),
        FilaEstilizada::normal(vec![
            "Usuarios Cedulados Atendidos".into(),
            st.cedulados_serv.to_string(),
        ]),
        FilaEstilizada::normal(vec![
            "Usuarios No Cedulados Atendidos".into(),
            st.no_cedulados_serv.to_string(),
        ]),
    ];

    if !st.conciliacion.hallazgos.is_empty() {
        filas_h4.push(FilaEstilizada::normal(vec![String::new(), String::new()]));
        filas_h4.push(FilaEstilizada::header(vec![
            "OBSERVACIONES / HALLAZGOS".into(),
            "DETALLE DE AUDITORÍA".into(),
        ]));
        for (i, h) in st.conciliacion.hallazgos.iter().enumerate() {
            filas_h4.push(FilaEstilizada::normal(vec![
                format!("Hallazgo #{}", i + 1),
                h.clone(),
            ]));
        }
    }

    let hojas = vec![
        HojaPlanilla {
            nombre: "Resumen por Facilitador".into(),
            filas: filas_h1,
            anchos: vec![12.0, 34.0, 14.0, 14.0, 14.0, 18.0, 14.0, 14.0],
            freeze_row1: true,
        },
        HojaPlanilla {
            nombre: "Actividades".into(),
            filas: filas_h2,
            anchos: vec![13.0, 12.0, 10.0, 14.0, 18.0, 26.0, 26.0, 40.0, 28.0, 14.0, 12.0],
            freeze_row1: true,
        },
        HojaPlanilla {
            nombre: "Servicios".into(),
            filas: filas_h3,
            anchos: vec![13.0, 10.0, 14.0, 38.0, 16.0, 14.0, 30.0, 24.0],
            freeze_row1: true,
        },
        HojaPlanilla {
            nombre: "Resumen Ejecutivo".into(),
            filas: filas_h4,
            anchos: vec![42.0, 32.0, 14.0, 14.0, 14.0],
            freeze_row1: false,
        },
    ];

    if formato.eq_ignore_ascii_case("xlsx") {
        let bytes = generar_xlsx_multisheet(&hojas).unwrap_or_default();
        let fname = format!("{}.xlsx", base_name);
        (fname, bytes)
    } else {
        let bytes = generar_ods_multisheet(&hojas).unwrap_or_default();
        let fname = format!("{}.ods", base_name);
        (fname, bytes)
    }
}

fn guardar_copia_reporte_local(fname: &str, bytes: &[u8]) {
    let dir = PathBuf::from("Reportes_Auditoria");
    if fs::create_dir_all(&dir).is_ok() {
        let _ = fs::write(dir.join(fname), bytes);
    }
}

fn percent_encode_param(s: &str) -> String {
    let mut out = String::new();
    for b in s.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => out.push(*b as char),
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

pub fn iniciar_auditoria(
    manager: Arc<AuditoriaManager>,
    browser: DetectedBrowser,
    usuario: String,
    clave: String,
    modo: String,
    criterio: String,
    desde_in: String,
    hasta_in: String,
    modo_rapido: bool,
    rol_auditor: bool,
) -> Result<(), String> {
    let (y, m, d) = fecha_actual_ymd();
    let hoy = format!("{:04}-{:02}-{:02}", y, m, d);
    let desde = if desde_in.trim().is_empty() {
        format!("{:04}-01-01", y)
    } else {
        desde_in.trim().to_string()
    };
    let hasta = if hasta_in.trim().is_empty() {
        hoy
    } else {
        hasta_in.trim().to_string()
    };

    if !desde.is_empty() && !hasta.is_empty() && desde > hasta {
        return Err("La fecha 'Desde' no puede ser posterior a la fecha 'Hasta'.".into());
    }

    let modo_norm = match modo.trim().to_ascii_lowercase().as_str() {
        "infoid" | "info_id" => "infoid".to_string(),
        "estado" => "estado".to_string(),
        _ => "uid".to_string(),
    };

    let crit_norm = if modo_norm == "infoid" {
        criterio.trim().to_uppercase()
    } else if modo_norm == "estado" && criterio.trim().eq_ignore_ascii_case("todos") {
        String::new()
    } else {
        criterio.trim().to_string()
    };

    {
        let mut st = manager.state.lock().unwrap();
        if st.running {
            return Err("Ya hay una auditoría ejecutándose.".into());
        }
        *st = AuditoriaState {
            running: true,
            finished: false,
            paso_actual: format!(
                "Abriendo {} ({})...",
                browser.name,
                if modo_rapido { "modo rápido" } else { "ventana visible" }
            ),
            criterio_label: format!(
                "{}: {} ({} a {}){}",
                modo_norm.to_uppercase(),
                crit_norm,
                desde,
                hasta,
                if rol_auditor { " · Rol Auditor" } else { "" }
            ),
            modo: modo_norm.clone(),
            criterio: crit_norm.clone(),
            desde: desde.clone(),
            hasta: hasta.clone(),
            rol_auditor,
            ..Default::default()
        };
    }
    manager.cancel_flag.store(false, Ordering::SeqCst);

    thread::spawn(move || {
        let visible = !modo_rapido;
        let mut cdp = match CdpClient::launch_and_connect(&browser, visible) {
            Ok(c) => c,
            Err(e) => {
                let mut st = manager.state.lock().unwrap();
                st.running = false;
                st.finished = true;
                st.error_fatal = Some(e);
                st.paso_actual = "Error al iniciar navegador".into();
                return;
            }
        };

        if manager.cancel_flag.load(Ordering::SeqCst) {
            let mut st = manager.state.lock().unwrap();
            st.running = false;
            st.finished = true;
            st.paso_actual = "Auditoría cancelada por el usuario.".into();
            return;
        }

        manager.state.lock().unwrap().paso_actual = if rol_auditor {
            "Autenticando con perfil de Auditor en InfoApp...".into()
        } else {
            "Autenticando en InfoApp...".into()
        };

        if let Err(e) = realizar_login(&mut cdp, &usuario, &clave) {
            let mut st = manager.state.lock().unwrap();
            st.running = false;
            st.finished = true;
            st.error_fatal = Some(e);
            st.paso_actual = "Error de autenticación".into();
            return;
        }

        if manager.cancel_flag.load(Ordering::SeqCst) {
            let mut st = manager.state.lock().unwrap();
            st.running = false;
            st.finished = true;
            st.paso_actual = "Auditoría cancelada por el usuario.".into();
            return;
        }

        let (info_id, uid, estado) = match modo_norm.as_str() {
            "infoid" => (crit_norm.as_str(), "", ""),
            "estado" => ("", "", crit_norm.as_str()),
            _ => ("", crit_norm.as_str(), ""),
        };

        // --------------------------------------------------------------------
        // FASE 1: EXPORTACIÓN NATIVA CSV (csv_pdo.php) EN MODO RÁPIDO
        // --------------------------------------------------------------------
        let mut acts_csv: Option<Vec<ActividadAuditada>> = None;
        let mut srvs_csv: Option<Vec<ServicioAuditado>> = None;
        let mut motor_usado = "HTML Crawler".to_string();

        if modo_rapido {
            manager.state.lock().unwrap().paso_actual =
                "Consultando exportación nativa CSV (Actividades y Servicios)...".into();

            let sql_rep = build_reports_sql(info_id, uid, estado, &desde, &hasta);
            let sql_srv = build_services_sql(info_id, uid, estado, &desde, &hasta);

            let url_rep = format!(
                "https://infoapp2.infocentro.gob.ve/admin/pdf/csv_pdo.php?param_csv={}&param_sql=true&DB_name=reports",
                percent_encode_param(&sql_rep)
            );
            let url_srv = format!(
                "https://infoapp2.infocentro.gob.ve/admin/pdf/csv_pdo.php?param_csv={}&param_sql=true&DB_name=services_users",
                percent_encode_param(&sql_srv)
            );

            let js_csv = format!(
                r#"(async () => {{
                    const fetchTxt = async (u) => {{
                        try {{
                            const r = await fetch(u, {{ credentials: 'include' }});
                            if (!r.ok) return {{ ok: false, txt: '' }};
                            const txt = await r.text();
                            if (!txt || txt.includes('Fatal error') || /<html/i.test(txt)) return {{ ok: false, txt: '' }};
                            return {{ ok: true, txt }};
                        }} catch (_) {{ return {{ ok: false, txt: '' }}; }}
                    }};
                    const [rep, srv] = await Promise.all([fetchTxt({u_rep}), fetchTxt({u_srv})]);
                    return {{ rep, srv }};
                }})()"#,
                u_rep = serde_json::to_string(&url_rep).unwrap(),
                u_srv = serde_json::to_string(&url_srv).unwrap(),
            );

            if let Ok(val) = cdp.eval_js(&js_csv) {
                let rep_ok = val["rep"]["ok"].as_bool().unwrap_or(false);
                let rep_txt = val["rep"]["txt"].as_str().unwrap_or("");
                let srv_ok = val["srv"]["ok"].as_bool().unwrap_or(false);
                let srv_txt = val["srv"]["txt"].as_str().unwrap_or("");

                if rep_ok && rep_txt.contains('|') {
                    acts_csv = Some(parsear_csv_actividades_infoapp(rep_txt));
                    motor_usado = "CSV Nativo".into();
                }
                if srv_ok && (srv_txt.contains('|') || srv_txt.trim().is_empty()) {
                    srvs_csv = Some(parsear_csv_servicios_infoapp(srv_txt));
                }
            }
        }

        // --------------------------------------------------------------------
        // FASE 2: HTML CRAWLER DE RESPALDO O MODO VISUAL (ACTIVIDADES Y SERVICIOS)
        // --------------------------------------------------------------------
        let mut total_declarado = acts_csv.as_ref().map(|v| v.len()).unwrap_or(0);
        let mut actividades = acts_csv.unwrap_or_default();
        let need_html_acts = motor_usado != "CSV Nativo";

        if need_html_acts {
            let base_rep = format!(
                "{}?view=report&linea_accion=&q=&info_id={}&uid={}&estado={}&start_at={}&finish_at={}&id_act=",
                INFOAPP_URL,
                percent_encode_param(info_id),
                percent_encode_param(uid),
                percent_encode_param(estado),
                percent_encode_param(&desde),
                percent_encode_param(&hasta),
            );
            manager.state.lock().unwrap().paso_actual =
                "Extrayendo actividades desde InfoApp (view=report)...".into();
            if visible {
                let _ = cdp.navigate(&format!("{}&pag=1", base_rep));
            }
            if let Ok((decl, list)) = crawl_actividades_html(&mut cdp, &base_rep, &manager.cancel_flag) {
                total_declarado = decl;
                actividades = list;
            }
        }

        let mut servicios = srvs_csv.unwrap_or_default();
        let need_html_srvs = !modo_rapido || (servicios.is_empty() && motor_usado != "CSV Nativo");
        if need_html_srvs && !manager.cancel_flag.load(Ordering::SeqCst) {
            let base_srv = format!(
                "{}&q=&info_id={}&uid={}&user_estado={}&start_at={}&finish_at={}",
                INFOAPP_SERVICES_URL,
                percent_encode_param(info_id),
                percent_encode_param(uid),
                percent_encode_param(estado),
                percent_encode_param(&desde),
                percent_encode_param(&hasta),
            );
            manager.state.lock().unwrap().paso_actual =
                "Extrayendo servicios atendidos desde InfoApp (view=services)...".into();
            if visible {
                let _ = cdp.navigate(&format!("{}&pag=1", base_srv));
            }
            if let Ok(list) = crawl_servicios_html(&mut cdp, &base_srv, info_id, uid, &manager.cancel_flag) {
                servicios = list;
            }
        }

        if manager.cancel_flag.load(Ordering::SeqCst) {
            let mut st = manager.state.lock().unwrap();
            st.running = false;
            st.finished = true;
            st.paso_actual = "Auditoría cancelada por el usuario.".into();
            return;
        }

        drop(cdp); // Cerrar navegador limpio antes de consolidar

        let final_state = consolidar_estado(
            actividades,
            servicios,
            total_declarado,
            &modo_norm,
            &crit_norm,
            &desde,
            &hasta,
            rol_auditor,
            &motor_usado,
        );
        guardar_cache_auditoria(&final_state);

        let mut st = manager.state.lock().unwrap();
        *st = final_state;
    });

    Ok(())
}

fn build_reports_sql(info_id: &str, uid: &str, estado: &str, desde: &str, hasta: &str) -> String {
    let mut parts = Vec::new();
    if !estado.is_empty() {
        parts.push(format!("estate LIKE '%{}%'", sanitize_sql_text(estado)));
    }
    if !info_id.is_empty() {
        parts.push(format!("code_info = '{}'", sanitize_sql_code(info_id)));
    }
    if !uid.is_empty() {
        parts.push(format!("user_id = '{}'", sanitize_sql_code(uid)));
    }
    let f1 = validate_sql_date(desde);
    let f2 = validate_sql_date(hasta);
    if !f1.is_empty() && !f2.is_empty() {
        parts.push(format!("(date_ini >= '{}' AND date_ini <= '{}')", f1, f2));
    } else if !f1.is_empty() {
        parts.push(format!("date_ini >= '{}'", f1));
    } else if !f2.is_empty() {
        parts.push(format!("date_ini <= '{}'", f2));
    }
    let where_sql = if parts.is_empty() {
        "1=1".to_string()
    } else {
        parts.join(" AND ")
    };
    format!("SELECT * FROM reports WHERE {} ORDER BY date_ini DESC", where_sql)
}

fn build_services_sql(info_id: &str, uid: &str, estado: &str, desde: &str, hasta: &str) -> String {
    let mut parts = Vec::new();
    if !estado.is_empty() {
        parts.push(format!("user_estado LIKE '%{}%'", sanitize_sql_text(estado)));
    }
    if !info_id.is_empty() {
        parts.push(format!("user_info_cod = '{}'", sanitize_sql_code(info_id)));
    }
    if !uid.is_empty() {
        parts.push(format!("user_id = '{}'", sanitize_sql_code(uid)));
    }
    let f1 = validate_sql_date(desde);
    let f2 = validate_sql_date(hasta);
    if !f1.is_empty() && !f2.is_empty() {
        parts.push(format!(
            "(user_fecha_servicio >= '{}' AND user_fecha_servicio <= '{}')",
            f1, f2
        ));
    } else if !f1.is_empty() {
        parts.push(format!("user_fecha_servicio >= '{}'", f1));
    } else if !f2.is_empty() {
        parts.push(format!("user_fecha_servicio <= '{}'", f2));
    }
    let where_sql = if parts.is_empty() {
        "1=1".to_string()
    } else {
        parts.join(" AND ")
    };
    format!(
        "SELECT * FROM services_users WHERE {} ORDER BY user_fecha_servicio DESC",
        where_sql
    )
}

fn crawl_actividades_html(
    cdp: &mut CdpClient,
    base_url: &str,
    cancel_flag: &AtomicBool,
) -> Result<(usize, Vec<ActividadAuditada>), String> {
    if cancel_flag.load(Ordering::SeqCst) {
        return Ok((0, Vec::new()));
    }
    let js = format!(
        r#"(async () => {{
            const base = {base};
            const parsePage = (html) => {{
                const doc = new DOMParser().parseFromString(html, 'text/html');
                const rows = Array.from(doc.querySelectorAll('table.table-hover tr, table.table tr, table tr'));
                const out = [];
                for (let idx = 0; idx < rows.length; idx++) {{
                    const tr = rows[idx];
                    if (tr.querySelector('th')) continue;
                    const tds = tr.querySelectorAll('td');
                    if (tds.length < 4) continue;
                    const rowTxt = (tr.innerText || '').toLowerCase();
                    if (rowTxt.includes('no hay') || rowTxt.includes('no se encontraron')) continue;

                    let idAct = '';
                    let uidHref = '';
                    let infoHref = '';
                    let titHref = '';
                    let lineHref = '';
                    let repHref = '';

                    for (const a of tr.querySelectorAll("a[href]")) {{
                        const href = a.getAttribute('href') || '';
                        if (!href.includes('id_activity=') && !href.includes('participants_list') && !href.includes('products_list')) continue;
                        try {{
                            const u = new URL(href, window.location.origin);
                            const p = u.searchParams;
                            if (!idAct && p.get('id_activity')) idAct = p.get('id_activity');
                            if (!uidHref && p.get('user_id')) uidHref = p.get('user_id');
                            if (!infoHref && p.get('code_info')) infoHref = p.get('code_info');
                            if (!titHref) titHref = p.get('activity') || p.get('activity_title') || p.get('title') || '';
                            if (!lineHref && p.get('line_action')) lineHref = p.get('line_action');
                            if (!repHref && p.get('report_type')) repHref = p.get('report_type');
                        }} catch (_) {{}}
                    }}

                    const td0 = (tds[0].querySelector('span')?.innerText || tds[0].innerText || '').trim();
                    const td2 = (tds[2]?.innerText || '').replace(/\s+/g, ' ').trim();
                    const mUid = td2.match(/UID:\s*(\d+)/i);
                    const uid = uidHref || (mUid ? mUid[1] : '');
                    const mCode = td2.match(/\b([A-Z]{{3,}}\d+)\b/);
                    const info_id = infoHref || (mCode ? mCode[1] : '');
                    let resp = td2.replace(/UID:\s*\d+/gi, '').replace(/\b(Facilitador|Coordinador|Administrador)\b/gi, '');
                    if (info_id) resp = resp.replace(info_id, '');
                    resp = resp.replace(/\s+/g, ' ').trim();

                    const td3 = (tds[3]?.innerText || '').replace(/\s*\n\s*/g, ' % ').replace(/\s+/g, ' ').trim();
                    const td4 = (tds[4]?.innerText || '').replace(/\s+/g, ' ').trim();
                    const dims = [lineHref, repHref, td3].filter(Boolean).join(' % ');
                    const partsDims = dims.split('%').map(s => s.trim()).filter(Boolean);
                    const taller = partsDims.length ? partsDims[partsDims.length - 1] : (titHref || td4);
                    const area = partsDims.length >= 2 ? partsDims[partsDims.length - 2] : taller;

                    const partEl = tr.querySelector("a[href*='view=participants_list'], a.btn-info, .badge-info, a[class*='btn-info'], span[class*='badge-info']");
                    const partStr = partEl ? (partEl.innerText || '') : (tds[5]?.innerText || '');
                    const prodEl = tr.querySelector("a[href*='view=products_list'], a.btn-danger, .badge-danger, a[class*='btn-danger'], span[class*='badge-danger']");
                    const prodStr = prodEl ? (prodEl.innerText || '') : (tds[6]?.innerText || '');

                    const partNum = parseInt(((partStr || '').match(/\b(\d+)\b/) || ['0'])[0], 10) || 0;
                    const prodNum = parseInt(((prodStr || '').match(/\b(\d+)\b/) || ['0'])[0], 10) || 0;
                    const titulo = titHref || td4 || taller;
                    if (!titulo && !td0) continue;

                    out.push({{
                        id_actividad: idAct || tr.getAttribute('id') || ('ACT_' + idx + '_' + td0.replace(/[^\d]/g, '')),
                        fecha: td0,
                        fecha_raw: td0,
                        uid,
                        info_id,
                        responsable: resp || (uid ? ('UID ' + uid) : 'Facilitador'),
                        linea_accion: lineHref || td3,
                        tipo_reporte: repHref,
                        dimensiones: dims || td3,
                        area,
                        taller,
                        titulo,
                        participantes: partNum,
                        productos: prodNum
                    }});
                }}
                const mReg = html.match(/Hay\s+(\d+)\s+Registros/i);
                const decl = mReg ? (parseInt(mReg[1], 10) || 0) : out.length;
                const mPag = html.match(/dividi[oó]\s+a\s+(\d+)\s+p[aá]ginas/i);
                const totalPags = mPag ? Math.min(parseInt(mPag[1], 10) || 1, 120) : 1;
                return {{ out, decl, totalPags }};
            }};

            const r1 = await fetch(base + '&pag=1', {{ credentials: 'include' }});
            const h1 = await r1.text();
            const first = parsePage(h1);
            const seen = new Set();
            const all = [];
            const pushUnique = (arr) => {{
                for (const item of arr) {{
                    if (seen.has(item.id_actividad)) continue;
                    seen.add(item.id_actividad);
                    all.push(item);
                }}
            }};
            pushUnique(first.out);
            for (let p = 2; p <= first.totalPags; p++) {{
                const rp = await fetch(base + '&pag=' + p, {{ credentials: 'include' }});
                const hp = await rp.text();
                pushUnique(parsePage(hp).out);
            }}
            return {{ decl: first.decl || all.length, all }};
        }})()"#,
        base = serde_json::to_string(base_url).unwrap()
    );

    let val = cdp.eval_js(&js)?;
    let decl = val["decl"].as_u64().unwrap_or(0) as usize;
    let raw: Vec<ActividadAuditada> = serde_json::from_value(val["all"].clone()).unwrap_or_default();
    Ok((decl, raw))
}

fn crawl_servicios_html(
    cdp: &mut CdpClient,
    base_url: &str,
    default_info_id: &str,
    default_uid: &str,
    cancel_flag: &AtomicBool,
) -> Result<Vec<ServicioAuditado>, String> {
    if cancel_flag.load(Ordering::SeqCst) {
        return Ok(Vec::new());
    }
    let js = format!(
        r#"(async () => {{
            const base = {base};
            const defInfo = {def_info};
            const defUid = {def_uid};
            const parsePage = (html) => {{
                const doc = new DOMParser().parseFromString(html, 'text/html');
                const rows = Array.from(doc.querySelectorAll('table.table-bordered tr, table.table-hover tr, table tr'));
                const out = [];
                for (let idx = 0; idx < rows.length; idx++) {{
                    const tr = rows[idx];
                    if (tr.querySelector('th')) continue;
                    const tds = tr.querySelectorAll('td');
                    if (tds.length < 10) continue;
                    const uid = (tds[0].innerText || '').trim() || defUid;
                    const fecha = (tds[1].innerText || '').trim();
                    const info_id = (tds[3].innerText || '').trim() || defInfo;
                    const servicio = (tds[5].innerText || '').trim() || 'Servicio Comunitario';
                    const cedula = (tds[6].innerText || '').trim() || 'No cedulado';
                    const id_usuario = (tds[7].innerText || '').trim();
                    const usuario = (tds[8].innerText || '').trim();
                    const profesion = (tds[9].innerText || '').trim() || 'S/D';
                    const cedulado = cedula !== '' && cedula.toLowerCase() !== 'no cedulado' && cedula !== '0';
                    out.push({{
                        id: tr.getAttribute('id') || ('SRV_' + idx + '_' + fecha + '_' + id_usuario),
                        fecha,
                        fecha_raw: fecha,
                        uid,
                        info_id,
                        servicio,
                        cedula,
                        cedulado,
                        id_usuario,
                        usuario,
                        profesion
                    }});
                }}
                const mPag = html.match(/dividi[oó]\s+a\s+(\d+)\s+p[aá]ginas/i);
                const totalPags = mPag ? Math.min(parseInt(mPag[1], 10) || 1, 100) : 1;
                return {{ out, totalPags }};
            }};

            const r1 = await fetch(base + '&pag=1', {{ credentials: 'include' }});
            const h1 = await r1.text();
            const first = parsePage(h1);
            const all = [...first.out];
            for (let p = 2; p <= first.totalPags; p++) {{
                const rp = await fetch(base + '&pag=' + p, {{ credentials: 'include' }});
                const hp = await rp.text();
                all.push(...parsePage(hp).out);
            }}
            return all;
        }})()"#,
        base = serde_json::to_string(base_url).unwrap(),
        def_info = serde_json::to_string(default_info_id).unwrap(),
        def_uid = serde_json::to_string(default_uid).unwrap(),
    );

    let val = cdp.eval_js(&js)?;
    let list: Vec<ServicioAuditado> = serde_json::from_value(val).unwrap_or_default();
    Ok(list)
}

#[cfg(test)]
mod tests {
    use super::*;
    use calamine::Reader;

    #[test]
    fn clasificacion_precedencia_y_participantes_solo_formacion() {
        let a_form = ActividadAuditada {
            id_actividad: "1".into(),
            fecha: "05/03/2026".into(),
            fecha_raw: "2026-03-05".into(),
            uid: "1325".into(),
            info_id: "NRYAR24".into(),
            responsable: "Jair".into(),
            linea_accion: "Comunidades de Aprendizaje".into(),
            titulo: "Taller de Diseño Audiovisual".into(),
            participantes: 20,
            productos: 2, // Aunque tiene productos > 0, Formación tiene prioridad 1
            ..Default::default()
        };
        let a_prod = ActividadAuditada {
            id_actividad: "2".into(),
            fecha: "06/03/2026".into(),
            fecha_raw: "2026-03-06".into(),
            uid: "1325".into(),
            info_id: "NRYAR24".into(),
            responsable: "Jair".into(),
            linea_accion: "Comunicación Popular".into(),
            titulo: "Microaudiovisual comunitario".into(),
            participantes: 15, // NO debe sumarse a total_estudiantes
            productos: 3,
            ..Default::default()
        };
        let a_otra = ActividadAuditada {
            id_actividad: "3".into(),
            fecha: "07/03/2026".into(),
            fecha_raw: "2026-03-07".into(),
            uid: "1325".into(),
            info_id: "NRYAR24".into(),
            responsable: "Jair".into(),
            linea_accion: "Gestión Administrativa".into(),
            titulo: "Mantenimiento e Inventario".into(),
            participantes: 5, // NO debe sumarse a total_estudiantes
            productos: 0,
            ..Default::default()
        };

        let st = consolidar_estado(
            vec![a_form, a_prod, a_otra],
            vec![ServicioAuditado {
                id: "s1".into(),
                fecha: "07/03/2026".into(),
                uid: "1325".into(),
                info_id: "NRYAR24".into(),
                servicio: "Actividades de educación o aprendizaje".into(),
                cedula: "30348783".into(),
                cedulado: true,
                usuario: "Carlos".into(),
                ..Default::default()
            }],
            3,
            "uid",
            "1325",
            "2026-01-01",
            "2026-12-31",
            false,
            "Test",
        );

        assert_eq!(st.total_actividades, 3);
        assert_eq!(st.total_formaciones, 1);
        assert_eq!(st.total_productos, 1);
        assert_eq!(st.total_otras, 1);
        // REGLA CRÍTICA: solo los 20 de Formación, NO 20 + 15 + 5 = 40
        assert_eq!(st.total_estudiantes, 20);
        assert_eq!(st.total_participantes, 20);
        assert_eq!(st.total_servicios, 1);
        assert!(st.conciliacion.cuadra);
        assert_eq!(st.conciliacion.porcentaje_cuadre, 100.0);

        let (fname, ods_bytes) = generar_archivo_auditoria(&st, "ods");
        assert!(fname.ends_with(".ods"));
        let wb = calamine::open_workbook_auto_from_rs(std::io::Cursor::new(ods_bytes)).unwrap();
        assert_eq!(wb.sheet_names().len(), 4);
    }

    #[test]
    fn parsea_csv_pipe_actividades_y_servicios() {
        let mut h_rep: Vec<String> = (0..45).map(|i| format!("col_{}", i)).collect();
        h_rep[0] = "id".into();
        h_rep[4] = "code_info".into();
        h_rep[5] = "user_id".into();
        h_rep[6] = "line_action".into();
        h_rep[7] = "report_type".into();
        h_rep[16] = "activity_title".into();
        h_rep[18] = "date_ini".into();
        h_rep[25] = "person_fe".into();
        h_rep[26] = "person_ma".into();
        h_rep[27] = "responsible_name".into();
        h_rep[41] = "total_products".into();
        h_rep[42] = "tipo_taller".into();

        let mut r_rep = vec!["".to_string(); 45];
        r_rep[0] = "5001".into();
        r_rep[4] = "NRYAR24".into();
        r_rep[5] = "1325".into();
        r_rep[6] = "Comunidades de aprendizaje".into();
        r_rep[7] = "Robótica".into();
        r_rep[16] = "Taller Arduino".into();
        r_rep[18] = "2026-09-18".into();
        r_rep[25] = "7".into();
        r_rep[26] = "5".into();
        r_rep[27] = "Jair Hernandez".into();
        r_rep[41] = "0".into();
        r_rep[42] = "Taller".into();

        let csv_rep = format!("{}\n{}\n", h_rep.join("|"), r_rep.join("|"));
        let acts = parsear_csv_actividades_infoapp(&csv_rep);
        assert_eq!(acts.len(), 1);
        assert_eq!(acts[0].participantes, 12);
        assert_eq!(acts[0].fecha, "18/09/2026");
        assert_eq!(acts[0].tipo_clasificacion, "formacion");
    }
}
