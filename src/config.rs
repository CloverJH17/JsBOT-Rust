use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

/// URLs oficiales de InfoApp (bloqueadas en compilación; no editables por el usuario final)
pub const INFOAPP_URL: &str = "https://infoapp2.infocentro.gob.ve/admin/index.php";
pub const INFOAPP_SERVICES_URL: &str = "https://infoapp2.infocentro.gob.ve/admin/index.php?view=services";
pub const INFOAPP_USERFORM_URL: &str = "https://infoapp2.infocentro.gob.ve/index.php?view=userform_new&new=1";

/// Catálogo oficial de los 19 servicios / trámites de InfoApp (`config/config_servicios.json`)
pub const SERVICIO_POR_DEFECTO: &str = "Actividades de educación o aprendizaje";
pub const CATALOGO_SERVICIOS: &[&str] = &[
    "Gestión en el Sistema de Protección Social Patria",
    "Actividades de educación o aprendizaje",
    "Operaciones bancarias por Internet",
    "Interacción con organizaciones gubernamentales en general",
    "Préstamo de espacios del Infocentro",
    "Descarga de películas, imágenes y música, programas de televisión o videos, programas de radio o música",
    "Interacción y producción de contenidos en redes sociales y medios digitales de comunicación",
    "Envío o recepción de mensajes electrónicos",
    "Lectura o descarga de periódicos, revistas en línea o libros electrónicos",
    "Obtención de información sobre organizaciones gubernamentales en general",
    "Obtención de información relacionada con la salud o con servicios médicos",
    "Compra o pedido de bienes y servicios",
    "Descarga de programas informáticos",
    "Llamadas telefónicas a través del Protocolo de Internet",
    "Publicación de información o de mensajes instantáneos",
    "Registro/Actualización enmarcados en las Políticas de Gobierno",
    "Uso o descarga de video juegos",
    "Reunión Sede Central",
    "Visita Sede Central",
];

/// Las 26 entidades federales usadas en el selector estadal
pub const LISTA_ESTADOS_VENEZUELA: &[&str] = &[
    "Amazonas",
    "Anzoátegui",
    "Apure",
    "Aragua",
    "Barinas",
    "Bolívar",
    "Carabobo",
    "Cojedes",
    "Delta Amacuro",
    "Dependencias Federales",
    "Distrito Capital",
    "Falcón",
    "Guárico",
    "Guayana Esequiba",
    "La Guaira",
    "Lara",
    "Mérida",
    "Miranda",
    "Monagas",
    "Nueva Esparta",
    "Portuguesa",
    "Sucre",
    "Táchira",
    "Trujillo",
    "Yaracuy",
    "Zulia",
];

pub fn resolve_activity_url(input: &str) -> String {
    let trimmed = input.trim();
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        trimmed.to_string()
    } else {
        let digits: String = trimmed.chars().filter(|c| c.is_ascii_digit()).collect();
        format!(
            "https://infoapp2.infocentro.gob.ve/admin/index.php?r=activity/create&id_activity={}",
            digits
        )
    }
}

pub fn extract_activity_id(input: &str) -> String {
    let trimmed = input.trim();
    let lower = trimmed.to_ascii_lowercase();
    if let Some(pos) = lower.find("id_activity=") {
        let rest = &trimmed[pos + "id_activity=".len()..];
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        if !digits.is_empty() {
            return digits;
        }
    }
    let digits: String = trimmed.chars().filter(|c| c.is_ascii_digit()).collect();
    if !digits.is_empty() {
        digits
    } else {
        "general".to_string()
    }
}

fn default_true() -> bool {
    true
}

fn default_phone() -> String {
    "0412-0000000".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct InfocentroConfig {
    pub user_id: String,
    pub code_info: String,
    pub estado_nombre: String,
    pub estado_id: String,
    pub municipio_nombre: String,
    pub municipio_id: String,
    pub direccion: String,
}

impl Default for InfocentroConfig {
    fn default() -> Self {
        Self {
            user_id: "1325".to_string(),
            code_info: "NRYAR24".to_string(),
            estado_nombre: "Yaracuy".to_string(),
            estado_id: "22".to_string(),
            municipio_nombre: "San Felipe".to_string(),
            municipio_id: "1".to_string(),
            direccion: "Av. principal El Jovito, Antigua Sede Del Inan".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct DatosActividad {
    pub estado: String,
    pub nombre_infocentro: String,
    pub codigo_infocentro: String,
    pub nombre_facilitador: String,
    pub cedula_facilitador: String,
    pub modulo: String,
    pub contenido: String,
    pub hora_inicio: String,
    pub hora_fin: String,
}

impl Default for DatosActividad {
    fn default() -> Self {
        Self {
            estado: "Yaracuy".to_string(),
            nombre_infocentro: "Infocentro UNEFA".to_string(),
            codigo_infocentro: "NRYAR24".to_string(),
            nombre_facilitador: String::new(),
            cedula_facilitador: String::new(),
            modulo: "Robótica".to_string(),
            contenido: "Plan Vacacional".to_string(),
            hora_inicio: "09:00 am".to_string(),
            hora_fin: "12:00 pm".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub navegador_preferido: Option<String>,
    #[serde(default = "default_true")]
    pub modo_visible: bool,
    pub usuario_infoapp: String,
    pub clave_infoapp: String,
    pub usuario_auditor: String,
    pub clave_auditor: String,
    #[serde(default = "default_phone")]
    pub telefono_default: String,
    #[serde(default = "default_true")]
    pub formacion_generar_ods: bool,
    #[serde(default = "default_true")]
    pub servicios_incluir_tramite: bool,
    #[serde(default = "default_true")]
    pub reportes_modo_rapido: bool,
    pub reportes_rol_auditor: bool,
    pub datos_actividad: DatosActividad,
    pub infocentro: InfocentroConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            navegador_preferido: None,
            modo_visible: true,
            usuario_infoapp: String::new(),
            clave_infoapp: String::new(),
            usuario_auditor: String::new(),
            clave_auditor: String::new(),
            telefono_default: default_phone(),
            formacion_generar_ods: true,
            servicios_incluir_tramite: true,
            reportes_modo_rapido: true,
            reportes_rol_auditor: false,
            datos_actividad: DatosActividad::default(),
            infocentro: InfocentroConfig::default(),
        }
    }
}

pub fn config_path() -> PathBuf {
    let base = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("jsbot_config.json")
}

pub fn load_config() -> AppConfig {
    let path = config_path();
    if let Ok(content) = fs::read_to_string(&path) {
        if let Ok(cfg) = serde_json::from_str::<AppConfig>(&content) {
            return cfg;
        }
    }
    AppConfig::default()
}

pub fn save_config(cfg: &AppConfig) -> Result<(), String> {
    let path = config_path();
    let json = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    fs::write(&path, json).map_err(|e| format!("No se pudo guardar la configuración: {}", e))
}
