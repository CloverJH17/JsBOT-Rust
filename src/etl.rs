use calamine::{open_workbook_auto_from_rs, Data, Reader};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::io::Cursor;
use std::time::{SystemTime, UNIX_EPOCH};

pub const TELEFONO_DEFAULT: &str = "0412-0000000";

const PARTICULAS_MENORES: &[&str] = &[
    "de", "del", "la", "las", "los", "el", "al", "y", "e", "en", "o",
];

const PREFIJOS_MOVILES_SIN_CERO: &[&str] = &["412", "414", "424", "416", "426"];

const PALABRAS_INVALIDAS_NOMBRE: &[&str] = &[
    "masculino",
    "femenino",
    "total",
    "rango",
    "edad",
    "tabla",
    "estadistica",
    "distribucion",
    "participantes",
    "resumen",
    "promedio",
    "firma",
    "observacion",
    "nota",
    "coordinac",
    "subtotal",
    "infocentro",
    "actividad",
];

const CABECERAS_IGNORADAS: &[&str] = &[
    "ente",
    "institucion",
    "encargado",
    "facilitador",
    "vocero",
    "responsable",
    "profesor",
    "docente",
    "coordinador",
    "director",
    "local",
    "habitacion",
];

const NOMBRES_MASC_EXCEPCION: &[&str] = &[
    "luis", "alexis", "denis", "boris", "chris", "elis", "elvis", "francis", "harris", "jonas",
    "josias", "isaias", "matias", "nicolas", "tobias", "tomas", "andres", "moises", "ulises",
    "jesus", "carlos", "marcos", "lucas", "elias", "cesar", "omar", "josue", "angel", "gabriel",
    "miguel", "rafael", "daniel", "samuel", "david", "jose", "juan", "pedro", "diego", "mateo",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Participante {
    pub fila_origen: usize,
    pub nombre: String,
    pub apellido: String,
    pub cedula: String,
    pub cedulado: String, // "si" | "escolar" | "sin_documento"
    pub cedula_padre: String,
    pub cedula_escolar: String,
    pub nacimiento: String, // YYYY-MM-DD
    pub edad: Option<i32>,
    pub genero: String, // "M" | "F"
    pub telefono: String,
    pub direccion: String,
    pub correo: String,
    pub nivel: String,
    pub ocupacion: String,
    pub solo_cedula: bool,
    pub estado: String, // "ok" | "advertencia" | "error"
    pub alertas: Vec<String>,
    pub duplicado: bool,
}

impl Default for Participante {
    fn default() -> Self {
        Self {
            fila_origen: 0,
            nombre: String::new(),
            apellido: String::new(),
            cedula: String::new(),
            cedulado: "sin_documento".to_string(),
            cedula_padre: String::new(),
            cedula_escolar: String::new(),
            nacimiento: String::new(),
            edad: None,
            genero: "M".to_string(),
            telefono: TELEFONO_DEFAULT.to_string(),
            direccion: String::new(),
            correo: String::new(),
            nivel: String::new(),
            ocupacion: String::new(),
            solo_cedula: false,
            estado: "ok".to_string(),
            alertas: Vec::new(),
            duplicado: false,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct EtlResumen {
    pub total: usize,
    pub validos: usize,
    pub advertencias: usize,
    pub errores: usize,
    pub duplicados: usize,
    pub sin_documento: usize,
    pub escolares: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct EtlPreviewResponse {
    pub ok: bool,
    pub archivo: String,
    pub hoja_activa: String,
    pub hojas: Vec<String>,
    pub columnas_detectadas: HashMap<String, String>,
    pub resumen: EtlResumen,
    pub participantes: Vec<Participante>,
    pub message: String,
}

#[derive(Debug, Clone)]
enum CellVal {
    Empty,
    Text(String),
    Int(i64),
    Float(f64),
    ExcelDate(f64),
}

impl CellVal {
    fn as_clean_string(&self) -> String {
        match self {
            CellVal::Empty => String::new(),
            CellVal::Text(s) => {
                let t = s.trim();
                let low = t.to_ascii_lowercase();
                if matches!(low.as_str(), "nan" | "none" | "nat" | "null") {
                    String::new()
                } else {
                    t.to_string()
                }
            }
            CellVal::Int(i) => i.to_string(),
            CellVal::Float(f) => {
                if (f.fract()).abs() < 1e-9 {
                    format!("{}", *f as i64)
                } else {
                    format!("{}", f)
                }
            }
            CellVal::ExcelDate(serial) => excel_serial_to_iso(*serial).unwrap_or_default(),
        }
    }

    fn is_empty(&self) -> bool {
        match self {
            CellVal::Empty => true,
            CellVal::Text(s) => s.trim().is_empty(),
            _ => false,
        }
    }
}

pub fn fecha_actual_ymd() -> (i32, u32, u32) {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(1_796_500_000);
    // 1970-01-01 = JDN 2440588
    let days = secs.div_euclid(86_400);
    jdn_to_ymd(2_440_588 + days)
}

/// Quita tildes/diacríticos comunes en español y normaliza a minúsculas ASCII
fn quitar_acentos_lower(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        let mapped = match ch {
            'á' | 'à' | 'ä' | 'â' | 'Á' | 'À' | 'Ä' | 'Â' => 'a',
            'é' | 'è' | 'ë' | 'ê' | 'É' | 'È' | 'Ë' | 'Ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' | 'Í' | 'Ì' | 'Ï' | 'Î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' | 'Ó' | 'Ò' | 'Ö' | 'Ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' | 'Ú' | 'Ù' | 'Ü' | 'Û' => 'u',
            'ñ' | 'Ñ' => 'n',
            c => c.to_ascii_lowercase(),
        };
        out.push(mapped);
    }
    out
}

/// Normaliza cabeceras: quita prefijos numéricos ("3.Nombres", "(1) Cédula"),
/// colapsa siglas con puntos ("C.I." -> "ci") y limpia separadores.
fn normalizar_cabecera(txt: &str) -> String {
    let s = quitar_acentos_lower(txt);
    let mut trimmed = s.trim();

    // Quitar prefijo numérico o viñeta inicial: "(1) ", "[2] ", "3.", "01.- ", "1) "
    if trimmed.starts_with('(') || trimmed.starts_with('[') {
        let close = if trimmed.starts_with('(') { ')' } else { ']' };
        if let Some(pos) = trimmed.find(close) {
            let inner = &trimmed[1..pos];
            if !inner.is_empty() && inner.chars().all(|c| c.is_ascii_digit() || c == '.' || c == '-') {
                trimmed = trimmed[pos + 1..].trim_start_matches(['.', '-', ':', ' ', '_', ')']);
            }
        }
    } else {
        let mut idx = 0usize;
        let bytes = trimmed.as_bytes();
        while idx < bytes.len() && bytes[idx].is_ascii_digit() {
            idx += 1;
        }
        if idx > 0 && idx < bytes.len() {
            let rest = &trimmed[idx..];
            if rest.starts_with('.') || rest.starts_with(')') || rest.starts_with('-') || rest.starts_with(':') || rest.starts_with('_') || rest.starts_with(' ') {
                trimmed = rest.trim_start_matches(['.', ')', '-', ':', ' ', '_']);
            }
        }
    }

    // Quitar puntos entre letras ("c.i." -> "ci", "f.n." -> "fn")
    let chars: Vec<char> = trimmed.chars().collect();
    let mut collapsed = String::with_capacity(chars.len());
    for i in 0..chars.len() {
        let c = chars[i];
        if c == '.' {
            let prev_alpha = i > 0 && chars[i - 1].is_ascii_alphabetic();
            let next_alpha = i + 1 < chars.len() && chars[i + 1].is_ascii_alphabetic();
            if prev_alpha && next_alpha {
                continue;
            }
            if prev_alpha && (i + 1 == chars.len() || !chars[i + 1].is_ascii_alphanumeric()) {
                // Punto final de sigla ("c.i.")
                continue;
            }
        }
        collapsed.push(c);
    }

    let mut clean = String::with_capacity(collapsed.len());
    let mut last_space = true;
    for ch in collapsed.chars() {
        if ch.is_ascii_alphanumeric() {
            clean.push(ch);
            last_space = false;
        } else if !last_space {
            clean.push(' ');
            last_space = true;
        }
    }
    clean.trim().to_string()
}

pub fn solo_digitos(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_digit()).collect()
}

/// Convierte número serial de Excel (1900 epoch) a YYYY-MM-DD (calendario gregoriano)
fn excel_serial_to_iso(serial: f64) -> Option<String> {
    if !(1.0..=80000.0).contains(&serial) {
        return None;
    }
    let days = serial.floor() as i64;
    let adjusted = if days >= 60 { days - 2 } else { days - 1 };
    let jdn = 2_415_021 + adjusted;
    let (y, m, d) = jdn_to_ymd(jdn);
    if (1900..=2100).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&d) {
        Some(format!("{:04}-{:02}-{:02}", y, m, d))
    } else {
        None
    }
}

fn jdn_to_ymd(jdn: i64) -> (i32, u32, u32) {
    let a = jdn + 32044;
    let b = (4 * a + 3) / 146097;
    let c = a - (146097 * b) / 4;
    let d = (4 * c + 3) / 1461;
    let e = c - (1461 * d) / 4;
    let m = (5 * e + 2) / 153;
    let day = (e - (153 * m + 2) / 5 + 1) as u32;
    let month = (m + 3 - 12 * (m / 10)) as u32;
    let year = (100 * b + d - 4800 + (m / 10)) as i32;
    (year, month, day)
}

fn parse_mes_es(token: &str) -> Option<u32> {
    match quitar_acentos_lower(token).as_str() {
        "enero" | "ene" | "jan" => Some(1),
        "febrero" | "feb" => Some(2),
        "marzo" | "mar" => Some(3),
        "abril" | "abr" | "apr" => Some(4),
        "mayo" | "may" => Some(5),
        "junio" | "jun" => Some(6),
        "julio" | "jul" => Some(7),
        "agosto" | "ago" | "aug" => Some(8),
        "septiembre" | "setiembre" | "sep" | "set" | "sept" => Some(9),
        "octubre" | "oct" => Some(10),
        "noviembre" | "nov" => Some(11),
        "diciembre" | "dic" | "dec" => Some(12),
        _ => None,
    }
}

fn resolver_anio_2_digitos(yy: i32, cedula_num: Option<u64>, anio_actual: i32) -> i32 {
    if let Some(ci) = cedula_num {
        if ci >= 26_000_000 && yy <= (anio_actual % 100) {
            return 2000 + yy;
        }
        if ci < 14_000_000 && yy >= 25 {
            return 1900 + yy;
        }
    }
    if yy <= (anio_actual % 100) {
        2000 + yy
    } else {
        1900 + yy
    }
}

fn validar_fecha(y: i32, m: u32, d: u32, anio_actual: i32) -> Option<String> {
    if !(1920..=anio_actual + 1).contains(&y) || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let max_d = match m {
        2 => {
            if (y % 4 == 0 && y % 100 != 0) || (y % 400 == 0) {
                29
            } else {
                28
            }
        }
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    if d > max_d {
        return None;
    }
    Some(format!("{:04}-{:02}-{:02}", y, m, d))
}

/// Parsea fechas desde celda nativa (serial Excel, ISO, DD/MM/YYYY, DD-MMM-YYYY, etc.)
fn limpiar_fecha(cell: &CellVal, cedula_num: Option<u64>, anio_actual: i32) -> String {
    match cell {
        CellVal::Empty => return String::new(),
        CellVal::ExcelDate(s) => return excel_serial_to_iso(*s).unwrap_or_default(),
        CellVal::Float(f) if *f > 1000.0 && *f < 80000.0 => {
            return excel_serial_to_iso(*f).unwrap_or_default();
        }
        CellVal::Int(i) if *i > 1000 && *i < 80000 => {
            return excel_serial_to_iso(*i as f64).unwrap_or_default();
        }
        _ => {}
    }

    let raw = cell.as_clean_string();
    if raw.is_empty() {
        return String::new();
    }

    if let Ok(f) = raw.replace(',', ".").parse::<f64>() {
        if f > 1000.0 && f < 80000.0 && !raw.contains('-') && !raw.contains('/') {
            if let Some(iso) = excel_serial_to_iso(f) {
                return iso;
            }
        }
    }

    let date_part = raw.split(['T', ' ']).next().unwrap_or(&raw);

    let num_tokens: Vec<&str> = date_part
        .split(['/', '-', '.'])
        .filter(|t| !t.is_empty())
        .collect();
    if num_tokens.len() == 3 {
        if let Some(m_es) = parse_mes_es(num_tokens[1]) {
            if let (Ok(d), Ok(mut y)) = (num_tokens[0].parse::<u32>(), num_tokens[2].parse::<i32>()) {
                if y < 100 {
                    y = resolver_anio_2_digitos(y, cedula_num, anio_actual);
                }
                if let Some(iso) = validar_fecha(y, m_es, d, anio_actual) {
                    return iso;
                }
            }
            // Formato YYYY-mes-DD
            if let (Ok(mut y), Ok(d)) = (num_tokens[0].parse::<i32>(), num_tokens[2].parse::<u32>()) {
                if y < 100 {
                    y = resolver_anio_2_digitos(y, cedula_num, anio_actual);
                }
                if let Some(iso) = validar_fecha(y, m_es, d, anio_actual) {
                    return iso;
                }
            }
        }

        if let (Ok(a), Ok(b), Ok(c)) = (
            num_tokens[0].parse::<i32>(),
            num_tokens[1].parse::<i32>(),
            num_tokens[2].parse::<i32>(),
        ) {
            if a >= 1900 && a <= anio_actual + 1 {
                if let Some(iso) = validar_fecha(a, b as u32, c as u32, anio_actual) {
                    return iso;
                }
            }
            let year = if c < 100 {
                resolver_anio_2_digitos(c, cedula_num, anio_actual)
            } else {
                c
            };
            if (1..=12).contains(&b) {
                if let Some(iso) = validar_fecha(year, b as u32, a as u32, anio_actual) {
                    return iso;
                }
            }
            if b > 12 && (1..=12).contains(&a) {
                if let Some(iso) = validar_fecha(year, a as u32, b as u32, anio_actual) {
                    return iso;
                }
            }
        }
    }

    let words: Vec<String> = raw
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty() && w.to_lowercase() != "de" && w.to_lowercase() != "del")
        .map(|w| w.to_string())
        .collect();
    if words.len() >= 3 {
        if let (Ok(d), Some(m), Ok(mut y)) = (
            words[0].parse::<u32>(),
            parse_mes_es(&words[1]),
            words[2].parse::<i32>(),
        ) {
            if y < 100 {
                y = resolver_anio_2_digitos(y, cedula_num, anio_actual);
            }
            if let Some(iso) = validar_fecha(y, m, d, anio_actual) {
                return iso;
            }
        }
    }

    String::new()
}

fn formatear_nombre_propio(texto: &str) -> String {
    let mut out = Vec::new();
    for (idx, word) in texto.split_whitespace().enumerate() {
        let lower = word.to_lowercase();
        if idx > 0 && PARTICULAS_MENORES.contains(&lower.as_str()) {
            out.push(lower);
        } else {
            let mut chars = lower.chars();
            if let Some(first) = chars.next() {
                let mut cap = first.to_uppercase().to_string();
                cap.push_str(chars.as_str());
                out.push(cap);
            }
        }
    }
    out.join(" ")
}

fn es_nombre_valido(nombre: &str) -> bool {
    let trimmed = nombre.trim();
    if trimmed.is_empty() {
        return false;
    }
    let no_spaces: String = trimmed.chars().filter(|c| !c.is_whitespace()).collect();
    if no_spaces.len() < 3 {
        return false;
    }
    if no_spaces.chars().all(|c| c.is_ascii_digit()) {
        return false;
    }
    let alpha_count = trimmed.chars().filter(|c| c.is_alphabetic()).count();
    if alpha_count < 2 {
        return false;
    }
    let norm = normalizar_cabecera(trimmed);
    for bad in PALABRAS_INVALIDAS_NOMBRE {
        if norm.contains(bad) {
            return false;
        }
    }
    true
}

fn separar_nombre_completo(completo: &str, apellidos_primero: bool) -> (String, String) {
    let tokens: Vec<&str> = completo.split_whitespace().collect();
    if tokens.is_empty() {
        return (String::new(), String::new());
    }
    if tokens.len() == 1 {
        return (formatear_nombre_propio(tokens[0]), String::new());
    }

    let mut bloques: Vec<String> = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        let mut bloque = tokens[i].to_string();
        while PARTICULAS_MENORES.contains(&tokens[i].to_lowercase().as_str())
            && i + 1 < tokens.len()
        {
            i += 1;
            bloque.push(' ');
            bloque.push_str(tokens[i]);
        }
        bloques.push(bloque);
        i += 1;
    }

    let mid = if bloques.len() <= 2 {
        1
    } else if bloques.len() == 3 {
        if apellidos_primero { 2 } else { 1 }
    } else {
        bloques.len() / 2
    };

    let (a, b) = bloques.split_at(mid);
    let left = formatear_nombre_propio(&a.join(" "));
    let right = formatear_nombre_propio(&b.join(" "));
    if apellidos_primero {
        (right, left)
    } else {
        (left, right)
    }
}

/// Limpia cédula venezolana o extranjera:
/// - Quita prefijo "V-" (retorna dígitos puros "12345678")
/// - Preserva prefijo "E-" ("E-84321000")
/// - Exige mínimo 5 dígitos y descarta basura ("0", "SD", "SC", "NOAPLICA")
pub fn limpiar_cedula_str(raw_in: &str) -> String {
    let mut s = raw_in.trim().to_ascii_uppercase();
    if s.is_empty() {
        return String::new();
    }
    if let Some(stripped) = s.strip_suffix(".0") {
        s = stripped.to_string();
    }
    let compacted: String = s
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '.' && *c != '-')
        .collect();
    if matches!(
        compacted.as_str(),
        "" | "0" | "000" | "SD" | "SC" | "NOAPLICA" | "NONE" | "NAN"
    ) {
        return String::new();
    }
    let es_extranjero = compacted.starts_with('E');
    let dig = solo_digitos(&compacted);
    let dig_no_zero = dig.trim_start_matches('0');
    if dig.len() < 5 || dig_no_zero.is_empty() {
        return String::new();
    }
    if es_extranjero {
        format!("E-{}", dig)
    } else {
        dig
    }
}

fn limpiar_cedula(cell: &CellVal) -> String {
    limpiar_cedula_str(&cell.as_clean_string())
}

pub fn limpiar_telefono_str(raw: &str, default_phone: &str) -> String {
    let mut s = raw.trim().to_string();
    if let Some(stripped) = s.strip_suffix(".0") {
        s = stripped.to_string();
    }
    let mut d = solo_digitos(&s);
    if d.starts_with("58") && (d.len() == 12 || d.len() == 13) {
        d = format!("0{}", &d[2..]);
    }
    if d.len() == 10 && (PREFIJOS_MOVILES_SIN_CERO.iter().any(|p| d.starts_with(p)) || d.starts_with('2')) {
        d = format!("0{}", d);
    }
    if d.len() == 11 && (d.starts_with("04") || d.starts_with("02")) {
        return format!("{}-{}", &d[..4], &d[4..11]);
    }
    if default_phone.is_empty() {
        TELEFONO_DEFAULT.to_string()
    } else {
        default_phone.to_string()
    }
}

fn limpiar_telefono(cell: &CellVal) -> String {
    limpiar_telefono_str(&cell.as_clean_string(), TELEFONO_DEFAULT)
}

fn limpiar_genero(cell: &CellVal, primer_nombre: &str) -> String {
    let norm = quitar_acentos_lower(&cell.as_clean_string());
    let upper = norm.trim().to_ascii_uppercase();
    // Revisar femenino primero ("MUJER", "MADRE", "MAMA" empiezan con M)
    if !upper.is_empty() {
        if upper.starts_with('F')
            || upper.starts_with("MUJ")
            || upper.starts_with("HEMB")
            || upper.starts_with('W')
            || upper.starts_with("GIRL")
            || upper.starts_with("NINA")
            || upper.starts_with("MADR")
            || upper.starts_with("MAMA")
            || upper.contains("FEM")
            || upper.contains("MUJER")
            || upper.contains("HEMBRA")
        {
            return "F".to_string();
        }
        if upper.starts_with('M')
            || upper.starts_with('V')
            || upper.starts_with("HOMB")
            || upper.starts_with("BOY")
            || upper.starts_with("NINO")
            || upper.starts_with("VAR")
            || upper.starts_with("CAB")
            || upper.starts_with("PADR")
            || upper.starts_with("PAPA")
            || upper.contains("MASC")
            || upper.contains("MARCUL")
            || upper.contains("MACUL")
            || upper.contains("HOMBRE")
            || upper.contains("VARON")
        {
            return "M".to_string();
        }
    }

    let p_nom = quitar_acentos_lower(primer_nombre.split_whitespace().next().unwrap_or(""));
    if p_nom.is_empty() {
        return "M".to_string();
    }
    if NOMBRES_MASC_EXCEPCION.contains(&p_nom.as_str()) {
        "M".to_string()
    } else if p_nom.ends_with('a')
        || p_nom.ends_with("eth")
        || p_nom.ends_with("bel")
    {
        "F".to_string()
    } else {
        "M".to_string()
    }
}

pub fn generar_cedula_escolar(fecha_nac_iso: &str, cedula_padre: &str) -> String {
    let padre = solo_digitos(cedula_padre);
    if padre.is_empty() || padre.trim_start_matches('0').is_empty() || padre.len() < 5 {
        return String::new();
    }
    let aa = if fecha_nac_iso.len() >= 4 && fecha_nac_iso[2..4].chars().all(|c| c.is_ascii_digit()) {
        &fecha_nac_iso[2..4]
    } else {
        "00"
    };
    let padre_8 = format!("{:0>8}", padre);
    format!("1{}{}", aa, padre_8)
}

/// Decodifica bytes UTF-8 (con o sin BOM) o cae automáticamente a Windows-1252 / Latin-1
fn decodificar_texto(bytes: &[u8]) -> String {
    let slice = if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        &bytes[3..]
    } else {
        bytes
    };
    if let Ok(s) = std::str::from_utf8(slice) {
        return s.to_string();
    }
    slice.iter().map(|&b| b as char).collect()
}

fn detectar_delimitador(texto: &str) -> char {
    let sample: Vec<&str> = texto
        .lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .take(15)
        .collect();
    let candidates = [';', ',', '\t', '|'];
    let mut best = ',';
    let mut best_score = 0usize;
    for sep in candidates {
        let total: usize = sample.iter().map(|l| l.matches(sep).count()).sum();
        if total > best_score {
            best_score = total;
            best = sep;
        }
    }
    best
}

fn parse_csv_line(line: &str, sep: char) -> Vec<CellVal> {
    let mut cells = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '"' {
            if in_quotes && chars.peek() == Some(&'"') {
                cur.push('"');
                chars.next();
            } else {
                in_quotes = !in_quotes;
            }
        } else if c == sep && !in_quotes {
            let trimmed = cur.trim().to_string();
            cells.push(if trimmed.is_empty() {
                CellVal::Empty
            } else {
                CellVal::Text(trimmed)
            });
            cur.clear();
        } else {
            cur.push(c);
        }
    }
    let trimmed = cur.trim().to_string();
    cells.push(if trimmed.is_empty() {
        CellVal::Empty
    } else {
        CellVal::Text(trimmed)
    });
    cells
}

fn clasificar_cabecera(col_norm: &str) -> Option<&'static str> {
    if col_norm.is_empty() {
        return None;
    }
    // Comparación por palabra exacta (\b) para que "representante" no choque con "ente"
    if col_norm
        .split_whitespace()
        .any(|w| CABECERAS_IGNORADAS.contains(&w))
    {
        return None;
    }

    let es_rep = col_norm.contains("representante")
        || col_norm
            .split_whitespace()
            .any(|w| matches!(w, "representante" | "padre" | "madre" | "tutor" | "rep" | "parent"));

    if es_rep {
        if col_norm.contains("cedula")
            || col_norm == "ci"
            || col_norm.split_whitespace().any(|w| w == "ci")
            || col_norm.contains("doc")
            || col_norm.contains("dni")
            || col_norm.contains("parent")
        {
            return Some("cedula_padre");
        }
        return None;
    }

    // 2. Cédula del alumno
    if col_norm == "ci"
        || col_norm == "dni"
        || col_norm == "documento"
        || col_norm == "identidad"
        || col_norm == "document id"
        || col_norm.starts_with("cedula")
        || col_norm.contains("cedula")
        || col_norm.contains("identificacion")
        || col_norm.starts_with("ci ")
        || col_norm.split_whitespace().any(|w| w == "ci")
    {
        return Some("cedula_alumno");
    }

    // 3. Fecha de nacimiento
    if col_norm.contains("nac")
        || col_norm.contains("birth")
        || col_norm == "dob"
        || col_norm == "f nac"
        || col_norm == "fn"
        || col_norm == "fecha"
    {
        return Some("nacimiento");
    }

    // 4. Teléfono
    if col_norm.contains("telef")
        || col_norm.contains("celul")
        || col_norm.contains("movil")
        || col_norm == "tlf"
        || col_norm == "phone"
        || col_norm == "contacto"
    {
        return Some("telefono");
    }

    // 5. Nombre y Apellido juntos
    if (col_norm.contains("nombre") && col_norm.contains("apellido"))
        || col_norm == "full name"
        || col_norm == "participante"
        || col_norm == "estudiante"
        || col_norm == "alumno"
        || col_norm == "usuario"
    {
        return Some("nombre_y_apellido");
    }

    // 6. Nombre separado
    if col_norm == "nombre"
        || col_norm == "nombres"
        || col_norm == "nom"
        || col_norm == "name"
        || col_norm.starts_with("primer nombre")
        || col_norm.starts_with("nombre ")
        || col_norm.starts_with("nombres ")
    {
        return Some("nombre");
    }

    // 7. Apellido separado
    if col_norm == "apellido"
        || col_norm == "apellidos"
        || col_norm == "ape"
        || col_norm == "lastname"
        || col_norm == "surname"
        || col_norm.starts_with("primer apellido")
        || col_norm.starts_with("apellido ")
        || col_norm.starts_with("apellidos ")
    {
        return Some("apellido");
    }

    // 8. Edad
    if col_norm == "edad" || col_norm == "age" || col_norm == "anos" || col_norm.starts_with("edad ") {
        return Some("edad");
    }

    // 9. Género
    if col_norm.contains("genero") || col_norm.contains("sexo") || col_norm == "gender" || col_norm == "sex" {
        return Some("genero");
    }

    None
}

fn detectar_columnas(matriz: &[Vec<CellVal>], anio_actual: i32) -> (usize, HashMap<String, usize>, bool) {
    let mut mejor_fila = 0usize;
    let mut mejor_mapa: HashMap<String, usize> = HashMap::new();
    let mut apellidos_primero = false;

    for (r_idx, row) in matriz.iter().take(25).enumerate() {
        let mut mapa: HashMap<String, usize> = HashMap::new();
        let mut ape_first = false;
        for (c_idx, cell) in row.iter().enumerate() {
            let norm = normalizar_cabecera(&cell.as_clean_string());
            if let Some(clave) = clasificar_cabecera(&norm) {
                if clave == "nombre_y_apellido" && norm.starts_with("apellido") {
                    ape_first = true;
                }
                mapa.entry(clave.to_string()).or_insert(c_idx);
            }
        }
        if mapa.contains_key("nombre") && mapa.contains_key("apellido") {
            mapa.remove("nombre_y_apellido");
        }
        if mapa.len() > mejor_mapa.len() {
            mejor_mapa = mapa;
            mejor_fila = r_idx;
            apellidos_primero = ape_first;
        }
    }

    let data_start = if mejor_mapa.len() >= 2 {
        mejor_fila + 1
    } else {
        mejor_mapa.clear();
        0
    };

    let max_cols = matriz.iter().map(|r| r.len()).max().unwrap_or(0);
    let usados: HashSet<usize> = mejor_mapa.values().copied().collect();

    for col in 0..max_cols {
        if usados.contains(&col) {
            continue;
        }
        let mut n_ced = 0usize;
        let mut n_tlf = 0usize;
        let mut n_fecha = 0usize;
        let mut n_gen = 0usize;
        let mut n_texto_nombre = 0usize;
        let mut total_non_empty = 0usize;

        for row in matriz.iter().skip(data_start).take(30) {
            let Some(cell) = row.get(col) else { continue };
            if cell.is_empty() {
                continue;
            }
            total_non_empty += 1;
            let s = cell.as_clean_string();
            let dig = solo_digitos(&s);

            if dig.len() >= 10
                && (dig.starts_with("04")
                    || dig.starts_with("02")
                    || PREFIJOS_MOVILES_SIN_CERO.iter().any(|p| dig.starts_with(p)))
            {
                n_tlf += 1;
            } else if (6..=9).contains(&dig.len()) && !s.contains('/') && !s.contains('-') {
                n_ced += 1;
            } else if !limpiar_fecha(cell, None, anio_actual).is_empty() {
                n_fecha += 1;
            } else {
                let low = quitar_acentos_lower(&s);
                if matches!(low.as_str(), "m" | "f" | "masculino" | "femenino") {
                    n_gen += 1;
                } else if s.split_whitespace().count() >= 2 && es_nombre_valido(&s) {
                    n_texto_nombre += 1;
                }
            }
        }

        if total_non_empty == 0 {
            continue;
        }
        let thr = (total_non_empty + 1) / 2;
        if n_tlf >= thr && !mejor_mapa.contains_key("telefono") {
            mejor_mapa.insert("telefono".into(), col);
        } else if n_ced >= thr && !mejor_mapa.contains_key("cedula_alumno") {
            mejor_mapa.insert("cedula_alumno".into(), col);
        } else if n_fecha >= thr && !mejor_mapa.contains_key("nacimiento") {
            mejor_mapa.insert("nacimiento".into(), col);
        } else if n_gen >= thr && !mejor_mapa.contains_key("genero") {
            mejor_mapa.insert("genero".into(), col);
        } else if n_texto_nombre >= thr
            && !mejor_mapa.contains_key("nombre")
            && !mejor_mapa.contains_key("nombre_y_apellido")
        {
            mejor_mapa.insert("nombre_y_apellido".into(), col);
        }
    }

    (data_start, mejor_mapa, apellidos_primero)
}

fn calamine_to_cell(d: &Data) -> CellVal {
    match d {
        Data::Empty => CellVal::Empty,
        Data::String(s) => CellVal::Text(s.clone()),
        Data::Int(i) => CellVal::Int(*i),
        Data::Float(f) => CellVal::Float(*f),
        Data::DateTime(dt) => CellVal::ExcelDate(dt.as_f64()),
        Data::DateTimeIso(s) | Data::DurationIso(s) => CellVal::Text(s.clone()),
        Data::Bool(b) => CellVal::Text(if *b { "SI" } else { "NO" }.into()),
        Data::Error(_) => CellVal::Empty,
    }
}

fn generar_clave_dedup(p: &Participante) -> String {
    let nom_key: String = quitar_acentos_lower(p.nombre.split_whitespace().next().unwrap_or(""))
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    if !p.cedula.is_empty() {
        format!("ci:{}", p.cedula)
    } else if !p.cedula_escolar.is_empty() || p.cedulado == "escolar" {
        format!("ce:{}_{}", p.cedula_escolar, nom_key)
    } else if !p.cedula_padre.is_empty() {
        format!("rep:{}_{}", p.cedula_padre, nom_key)
    } else {
        format!(
            "nm:{}_{}_{}",
            normalizar_cabecera(&p.nombre),
            normalizar_cabecera(&p.apellido),
            p.nacimiento
        )
    }
}

pub fn recalcular_resumen(participantes: &[Participante]) -> EtlResumen {
    EtlResumen {
        total: participantes.len(),
        validos: participantes.iter().filter(|p| p.estado == "ok").count(),
        advertencias: participantes.iter().filter(|p| p.estado == "advertencia").count(),
        errores: participantes.iter().filter(|p| p.estado == "error").count(),
        duplicados: participantes.iter().filter(|p| p.duplicado).count(),
        sin_documento: participantes.iter().filter(|p| p.cedulado == "sin_documento").count(),
        escolares: participantes.iter().filter(|p| p.cedulado == "escolar").count(),
    }
}

fn procesar_matriz(
    matriz: &[Vec<CellVal>],
    claves_vistas: &mut HashSet<String>,
) -> (HashMap<String, String>, Vec<Participante>) {
    let (hoy_y, hoy_m, hoy_d) = fecha_actual_ymd();
    let (data_start, mapa, apellidos_primero) = detectar_columnas(matriz, hoy_y);

    let mut columnas_detectadas = HashMap::new();
    for (k, &idx) in &mapa {
        let titulo = if data_start > 0 {
            matriz[data_start - 1]
                .get(idx)
                .map(|c| c.as_clean_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| format!("Columna {}", idx + 1))
        } else {
            format!("Columna {} (auto)", idx + 1)
        };
        columnas_detectadas.insert(k.clone(), titulo);
    }

    let mut participantes = Vec::new();
    for (offset, row) in matriz.iter().skip(data_start).enumerate() {
        let fila_origen = data_start + offset + 1;
        let get_cell = |key: &str| -> &CellVal {
            mapa.get(key)
                .and_then(|&c| row.get(c))
                .unwrap_or(&CellVal::Empty)
        };

        let (mut nombre, mut apellido) = if mapa.contains_key("nombre") || mapa.contains_key("apellido") {
            let raw_n = get_cell("nombre").as_clean_string();
            let raw_a = get_cell("apellido").as_clean_string();
            let combined = format!("{} {}", raw_n, raw_a);
            if !es_nombre_valido(&combined) {
                continue;
            }
            let n = formatear_nombre_propio(&raw_n);
            let a = formatear_nombre_propio(&raw_a);
            if !n.is_empty() && a.is_empty() && n.split_whitespace().count() >= 2 && !mapa.contains_key("apellido") {
                separar_nombre_completo(&n, false)
            } else {
                (n, a)
            }
        } else {
            let raw_full = get_cell("nombre_y_apellido").as_clean_string();
            if !es_nombre_valido(&raw_full) {
                continue;
            }
            separar_nombre_completo(&raw_full, apellidos_primero)
        };

        if !es_nombre_valido(&nombre) && !es_nombre_valido(&apellido) {
            continue;
        }
        if !es_nombre_valido(&nombre) {
            nombre = String::new();
        }
        if !es_nombre_valido(&apellido) {
            apellido = String::new();
        }

        let mut ced_alumno = limpiar_cedula(get_cell("cedula_alumno"));
        let mut ced_padre = limpiar_cedula(get_cell("cedula_padre"));
        let mut telefono = limpiar_telefono(get_cell("telefono"));

        let ced_raw_digits = solo_digitos(&get_cell("cedula_alumno").as_clean_string());
        let es_tlf_en_ced = ced_raw_digits.len() >= 10
            && (ced_raw_digits.starts_with("04")
                || PREFIJOS_MOVILES_SIN_CERO
                    .iter()
                    .any(|p| ced_raw_digits.starts_with(p)));

        let mut alertas = Vec::new();
        if es_tlf_en_ced {
            if telefono == TELEFONO_DEFAULT {
                telefono = limpiar_telefono(get_cell("cedula_alumno"));
            }
            ced_alumno.clear();
            alertas.push("Se rescató un número de teléfono escrito en la columna de cédula.".into());
        }

        let ced_num_opt = solo_digitos(&ced_alumno).parse::<u64>().ok();
        let mut nacimiento = limpiar_fecha(get_cell("nacimiento"), ced_num_opt, hoy_y);
        let mut edad: Option<i32> = get_cell("edad")
            .as_clean_string()
            .chars()
            .filter(|c| c.is_ascii_digit())
            .collect::<String>()
            .parse::<i32>()
            .ok()
            .filter(|&e| (1..=110).contains(&e));

        if edad.is_none() && nacimiento.len() == 10 {
            if let (Ok(by), Ok(bm), Ok(bd)) = (
                nacimiento[..4].parse::<i32>(),
                nacimiento[5..7].parse::<u32>(),
                nacimiento[8..10].parse::<u32>(),
            ) {
                let mut calc = hoy_y - by;
                if (hoy_m, hoy_d) < (bm, bd) {
                    calc -= 1;
                }
                if (0..=110).contains(&calc) {
                    edad = Some(calc);
                }
            }
        }

        if nacimiento.len() == 10 {
            if let Ok(by) = nacimiento[..4].parse::<i32>() {
                if by >= hoy_y - 1 {
                    if let Some(e) = edad {
                        if e >= 3 {
                            nacimiento = format!("{:04}{}", hoy_y - e, &nacimiento[4..]);
                            alertas.push("Fecha corregida automáticamente usando la edad registrada.".into());
                        }
                    }
                }
            }
        }

        let mut ced_escolar_previa = String::new();
        let ced_digitos = solo_digitos(&ced_alumno);
        if !ced_alumno.starts_with("E-") && ced_digitos.len() >= 10 {
            ced_escolar_previa = ced_digitos.clone();
            ced_alumno.clear();
        }

        let es_ce_truncada = !ced_alumno.is_empty()
            && !ced_alumno.starts_with("E-")
            && (4..=6).contains(&ced_digitos.len())
            && ["120", "118", "119", "121", "122", "123", "124"]
                .iter()
                .any(|p| ced_digitos.starts_with(p));
        if es_ce_truncada {
            ced_alumno.clear();
        }

        let birth_year = nacimiento.get(..4).and_then(|s| s.parse::<i32>().ok());
        if !ced_alumno.starts_with("E-") {
            if let Ok(val_num) = ced_alumno.parse::<u64>() {
                if val_num < 30_000_000
                    && (edad.map(|e| e < 10).unwrap_or(false)
                        || birth_year.map(|y| y >= 2015).unwrap_or(false))
                {
                    if solo_digitos(&ced_padre).len() < 5 {
                        ced_padre = val_num.to_string();
                    }
                    ced_alumno.clear();
                    alertas.push("Cédula de adulto en menor reclasificada como representante (cédula escolar).".into());
                }
            }
        }

        let padre_digitos = solo_digitos(&ced_padre);
        let (cedulado, cedula_escolar, cedula_padre_final) = if !ced_alumno.is_empty() {
            ("si".to_string(), String::new(), String::new())
        } else if !ced_escolar_previa.is_empty() {
            ("escolar".to_string(), ced_escolar_previa, ced_padre)
        } else if es_ce_truncada {
            let ce = if padre_digitos.len() >= 5 {
                generar_cedula_escolar(&nacimiento, &padre_digitos)
            } else {
                String::new()
            };
            ("escolar".to_string(), ce, padre_digitos)
        } else if padre_digitos.len() >= 5 {
            let ce = generar_cedula_escolar(&nacimiento, &padre_digitos);
            ("escolar".to_string(), ce, padre_digitos)
        } else {
            ("sin_documento".to_string(), String::new(), String::new())
        };

        if !ced_alumno.starts_with("E-") {
            if let (Ok(ci_val), Some(by)) = (ced_alumno.parse::<u64>(), birth_year) {
                if ci_val >= 28_000_000 && by < 1995 {
                    alertas.push(format!(
                        "Incoherencia: cédula joven ({}) con fecha de nacimiento antigua ({}).",
                        ci_val, by
                    ));
                } else if ci_val < 12_000_000 && by > 1985 {
                    alertas.push(format!(
                        "Incoherencia: cédula antigua ({}) con fecha de nacimiento muy reciente ({}).",
                        ci_val, by
                    ));
                }
            }
        }

        if let Some(by) = birth_year {
            if by < 1920 || by > hoy_y - 3 {
                alertas.push(format!("Fecha de nacimiento fuera de rango ({}).", nacimiento));
            }
        } else {
            alertas.push("Falta la fecha de nacimiento.".into());
        }

        if nombre.is_empty() || apellido.is_empty() {
            alertas.push("Falta nombre o apellido.".into());
        }
        if cedulado == "sin_documento" {
            alertas.push("Sin cédula propia ni de representante.".into());
        }

        let genero = limpiar_genero(get_cell("genero"), &nombre);
        let mut p = Participante {
            fila_origen,
            nombre,
            apellido,
            cedula: ced_alumno,
            cedulado,
            cedula_padre: cedula_padre_final,
            cedula_escolar,
            nacimiento,
            edad,
            genero,
            telefono,
            direccion: String::new(),
            correo: String::new(),
            nivel: String::new(),
            ocupacion: String::new(),
            solo_cedula: false,
            estado: String::new(),
            alertas,
            duplicado: false,
        };

        let clave = generar_clave_dedup(&p);
        let duplicado = !claves_vistas.insert(clave);
        p.duplicado = duplicado;
        if duplicado {
            p.alertas.push("Participante duplicado en el listado.".into());
        }

        let tiene_error = p.nombre.is_empty()
            || p.apellido.is_empty()
            || p.cedulado == "sin_documento"
            || p.alertas
                .iter()
                .any(|a| a.starts_with("Incoherencia:") || a.contains("fuera de rango"));
        p.estado = if tiene_error {
            "error".to_string()
        } else if !p.alertas.is_empty() {
            "advertencia".to_string()
        } else {
            "ok".to_string()
        };

        participantes.push(p);
    }

    (columnas_detectadas, participantes)
}

/// Parsea archivos `.txt` de cédulas sueltas o pares `CI, Nombre` (`procesar_archivo_texto` original)
fn procesar_txt_libre(filename: &str, texto: &str) -> EtlPreviewResponse {
    let mut participantes = Vec::new();
    let mut claves_vistas = HashSet::new();

    for (idx, raw_line) in texto.lines().enumerate() {
        let linea = raw_line.trim();
        if linea.is_empty() || linea.starts_with('#') {
            continue;
        }
        let partes: Vec<&str> = linea
            .split(|c| c == ',' || c == ';' || c == '\t' || c == '|')
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .collect();
        if partes.is_empty() {
            continue;
        }
        let mut ced = limpiar_cedula_str(partes[0]);
        let mut nom_raw = String::new();
        if ced.is_empty() && partes.len() > 1 {
            ced = limpiar_cedula_str(partes[1]);
            nom_raw = partes[0].to_string();
        } else if partes.len() > 1 {
            nom_raw = partes[1].to_string();
        }
        if ced.is_empty() {
            continue;
        }

        let solo_cedula = nom_raw.trim().is_empty();
        let (nombre, apellido) = if solo_cedula {
            (String::new(), String::new())
        } else {
            separar_nombre_completo(&nom_raw, false)
        };

        let mut p = Participante {
            fila_origen: idx + 1,
            nombre,
            apellido,
            cedula: ced,
            cedulado: "si".to_string(),
            cedula_padre: String::new(),
            cedula_escolar: String::new(),
            nacimiento: "2000-01-01".to_string(),
            edad: Some(25),
            genero: "M".to_string(),
            telefono: TELEFONO_DEFAULT.to_string(),
            solo_cedula,
            estado: "ok".to_string(),
            ..Default::default()
        };
        let clave = generar_clave_dedup(&p);
        p.duplicado = !claves_vistas.insert(clave);
        if p.duplicado {
            p.alertas.push("Participante duplicado en el listado.".into());
            p.estado = "advertencia".to_string();
        }
        participantes.push(p);
    }

    let resumen = recalcular_resumen(&participantes);
    let mut cols = HashMap::new();
    cols.insert("cedula_alumno".into(), "Texto (Cédula)".into());
    EtlPreviewResponse {
        ok: true,
        archivo: filename.to_string(),
        hoja_activa: "Texto".into(),
        hojas: vec!["Texto".into()],
        columnas_detectadas: cols,
        resumen,
        participantes,
        message: "Listado TXT procesado correctamente.".into(),
    }
}

pub fn procesar_archivo_bytes(
    filename: &str,
    bytes: &[u8],
    hoja_solicitada: Option<&str>,
) -> EtlPreviewResponse {
    let ext = filename
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();

    if matches!(ext.as_str(), "xlsx" | "xls" | "ods" | "xlsb") {
        let cursor = Cursor::new(bytes);
        let mut wb = match open_workbook_auto_from_rs(cursor) {
            Ok(w) => w,
            Err(e) => {
                return EtlPreviewResponse {
                    ok: false,
                    archivo: filename.to_string(),
                    hoja_activa: String::new(),
                    hojas: vec![],
                    columnas_detectadas: HashMap::new(),
                    resumen: recalcular_resumen(&[]),
                    participantes: vec![],
                    message: format!("No se pudo leer la hoja de cálculo: {}", e),
                };
            }
        };

        let sheets = wb.sheet_names().to_vec();
        let sheets_to_read: Vec<String> = match hoja_solicitada.map(str::trim).filter(|s| !s.is_empty() && *s != "__ALL__") {
            Some(req) => {
                if let Some(found) = sheets.iter().find(|s| s.as_str() == req) {
                    vec![found.clone()]
                } else {
                    sheets.clone()
                }
            }
            None => sheets.clone(),
        };

        let hoja_activa = if sheets_to_read.len() > 1 {
            format!("Todas las hojas ({})", sheets_to_read.len())
        } else {
            sheets_to_read.first().cloned().unwrap_or_default()
        };

        let mut all_participants = Vec::new();
        let mut cols_combined = HashMap::new();
        let mut claves_vistas = HashSet::new();

        for sheet_name in &sheets_to_read {
            let Ok(range) = wb.worksheet_range(sheet_name) else {
                continue;
            };
            let rows: Vec<Vec<CellVal>> = range
                .rows()
                .map(|r| r.iter().map(calamine_to_cell).collect())
                .collect();
            let (cols, part) = procesar_matriz(&rows, &mut claves_vistas);
            if cols_combined.is_empty() {
                cols_combined = cols;
            }
            all_participants.extend(part);
        }

        let resumen = recalcular_resumen(&all_participants);
        return EtlPreviewResponse {
            ok: true,
            archivo: filename.to_string(),
            hoja_activa,
            hojas: sheets,
            columnas_detectadas: cols_combined,
            resumen,
            participantes: all_participants,
            message: "Archivo procesado y validado correctamente.".into(),
        };
    }

    let text = decodificar_texto(bytes);
    if ext == "txt" {
        let sep = detectar_delimitador(&text);
        let rows: Vec<Vec<CellVal>> = text
            .lines()
            .filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'))
            .map(|l| parse_csv_line(l, sep))
            .collect();
        let (hoy_y, _, _) = fecha_actual_ymd();
        let (data_start, _, _) = detectar_columnas(&rows, hoy_y);
        if data_start == 0 {
            let txt_res = procesar_txt_libre(filename, &text);
            if !txt_res.participantes.is_empty() {
                return txt_res;
            }
        }
    }

    let sep = detectar_delimitador(&text);
    let rows: Vec<Vec<CellVal>> = text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| parse_csv_line(l, sep))
        .collect();

    let mut claves_vistas = HashSet::new();
    let (cols, participantes) = procesar_matriz(&rows, &mut claves_vistas);

    let resumen = recalcular_resumen(&participantes);
    EtlPreviewResponse {
        ok: true,
        archivo: filename.to_string(),
        hoja_activa: "Texto".into(),
        hojas: vec!["Texto".into()],
        columnas_detectadas: cols,
        resumen,
        participantes,
        message: "Archivo procesado y validado correctamente.".into(),
    }
}

/// Paridad con `normalizar_personas_servicios`: lee todas las hojas, descarta huérfanos sin documento y deduplica
pub fn normalizar_personas_servicios_bytes(filename: &str, bytes: &[u8]) -> EtlPreviewResponse {
    let mut res = procesar_archivo_bytes(filename, bytes, None);
    if !res.ok {
        return res;
    }
    res.participantes.retain(|p| {
        !p.duplicado
            && (!p.cedula.is_empty() || !p.cedula_escolar.is_empty() || !p.cedula_padre.is_empty())
    });
    res.resumen = recalcular_resumen(&res.participantes);
    res
}

#[allow(dead_code)]
pub fn asignar_tutor_a_huerfano(p: &mut Participante, cedula_tutor: &str) {
    let dig = solo_digitos(&limpiar_cedula_str(cedula_tutor));
    if dig.len() < 5 {
        return;
    }
    p.cedula_padre = dig.clone();
    p.cedulado = "escolar".to_string();
    p.cedula_escolar = generar_cedula_escolar(&p.nacimiento, &dig);
    p.alertas.retain(|a| !a.contains("Sin cédula"));
    p.estado = if p.nombre.is_empty() || p.apellido.is_empty() {
        "error".to_string()
    } else if !p.alertas.is_empty() {
        "advertencia".to_string()
    } else {
        "ok".to_string()
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detecta_incoherencia_cedula_30m_con_fecha_vieja() {
        let csv = "Nombre y Apellido;Cedula;Fecha de Nacimiento;Telefono;Genero\n\
                   Juan Perez;V-30.456.789;15/03/1965;04125551234;M\n\
                   Maria de los Angeles Gomez;31123456;12/05/08;4149998877;F\n";
        let res = procesar_archivo_bytes("prueba.csv", csv.as_bytes(), None);
        assert!(res.ok);
        assert_eq!(res.participantes.len(), 2);

        let p1 = &res.participantes[0];
        assert_eq!(p1.estado, "error");
        assert!(p1.alertas.iter().any(|a| a.contains("Incoherencia")));

        let p2 = &res.participantes[1];
        assert_eq!(p2.nacimiento, "2008-05-12");
        assert_eq!(p2.telefono, "0414-9998877");
        assert_eq!(p2.estado, "ok");
    }

    #[test]
    fn rescata_telefono_en_cedula_y_filtra_filas_basura() {
        let csv = "Nombres y Apellidos;C.I.;Nacimiento\n\
                   TOTAL GENERAL;;\n\
                   TOTALES PARTICIPANTES;;\n\
                   COORDINACION GENERAL;;\n\
                   Carlos Rivas;04161234567;10/08/2005\n";
        let res = procesar_archivo_bytes("sucio.csv", csv.as_bytes(), None);
        assert_eq!(res.participantes.len(), 1);
        assert_eq!(res.participantes[0].telefono, "0416-1234567");
        assert_eq!(res.participantes[0].cedulado, "sin_documento");
    }

    #[test]
    fn paridad_cabeceras_numeradas_extranjero_representante_y_gemelos() {
        let csv = "3.Nombres;4.Apellidos;5.C.I.;6.CI Representante;7.Nacimiento;8.Genero\n\
                   Ana Maria;Perez;E-84321000;;15/03/2000;Madre\n\
                   Luisito;Gomez;;20123456;10/04/2016;M\n\
                   Carlitos;Gomez;;20123456;10/04/2016;M\n";
        let res = procesar_archivo_bytes("paridad.csv", csv.as_bytes(), None);
        assert!(res.ok);
        assert_eq!(res.participantes.len(), 3);

        // Extranjera + genero Madre -> F
        assert_eq!(res.participantes[0].cedula, "E-84321000");
        assert_eq!(res.participantes[0].genero, "F");

        // Gemelos con misma cédula escolar no deben marcarse duplicados
        assert_eq!(res.participantes[1].cedulado, "escolar");
        assert_eq!(res.participantes[1].cedula_escolar, "11620123456");
        assert_eq!(res.participantes[2].cedula_escolar, "11620123456");
        assert!(!res.participantes[1].duplicado);
        assert!(!res.participantes[2].duplicado);
    }

    #[test]
    fn asigna_tutor_a_huerfano_calcula_cedula_escolar() {
        let mut p = Participante {
            nombre: "Pedrito".into(),
            apellido: "Perez".into(),
            nacimiento: "2017-05-10".into(),
            cedulado: "sin_documento".into(),
            estado: "error".into(),
            alertas: vec!["Sin cédula propia ni de representante.".into()],
            ..Default::default()
        };
        asignar_tutor_a_huerfano(&mut p, "V-20.123.456");
        assert_eq!(p.cedulado, "escolar");
        assert_eq!(p.cedula_padre, "20123456");
        assert_eq!(p.cedula_escolar, "11720123456");
        assert_eq!(p.estado, "ok");
    }

    #[test]
    fn formula_cedula_escolar_sin_fecha_y_txt_solo_cedulas() {
        assert_eq!(generar_cedula_escolar("", "30348783"), "10030348783");
        let txt = "# comentario\n30348783\n25123456, Maria Perez\n";
        let res = procesar_archivo_bytes("lista.txt", txt.as_bytes(), None);
        assert_eq!(res.participantes.len(), 2);
        assert!(res.participantes[0].solo_cedula);
        assert_eq!(res.participantes[0].cedula, "30348783");
        assert_eq!(res.participantes[1].nombre, "Maria");
    }
}
