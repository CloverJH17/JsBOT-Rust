use crate::config::DatosActividad;
use crate::etl::{fecha_actual_ymd, Participante};
use std::io::{Cursor, Read, Write};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

static PLANTILLA_BASE_ODS: &[u8] = include_bytes!("../config/plantilla_base.ods");

pub fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c if (c as u32) < 0x20 && c != '\t' && c != '\n' && c != '\r' => {}
            c => out.push(c),
        }
    }
    out
}

fn col_letter(mut col_idx: usize) -> String {
    let mut res = String::new();
    loop {
        let rem = col_idx % 26;
        res.insert(0, (b'A' + rem as u8) as char);
        if col_idx < 26 {
            break;
        }
        col_idx = (col_idx / 26) - 1;
    }
    res
}

fn format_fecha_ddmmyyyy_hoy() -> String {
    let (y, m, d) = fecha_actual_ymd();
    format!("{:02}/{:02}/{:04}", d, m, y)
}

#[derive(Debug, Clone)]
pub struct MetadatosPlanilla {
    pub estado: String,
    pub nombre_infocentro: String,
    pub codigo_infocentro: String,
    pub nombre_facilitador: String,
    pub cedula_facilitador: String,
    pub modulo: String,
    pub contenido: String,
    pub fecha_desde: String,
    pub fecha_hasta: String,
    pub hora_inicio: String,
    pub hora_fin: String,
}

fn url_decode_simple(s: &str) -> String {
    let mut bytes = Vec::with_capacity(s.len());
    let raw = s.as_bytes();
    let mut i = 0;
    while i < raw.len() {
        if raw[i] == b'+' {
            bytes.push(b' ');
            i += 1;
        } else if raw[i] == b'%' && i + 2 < raw.len() {
            if let Ok(hex) = std::str::from_utf8(&raw[i + 1..i + 3]) {
                if let Ok(b) = u8::from_str_radix(hex, 16) {
                    bytes.push(b);
                    i += 3;
                    continue;
                }
            }
            bytes.push(raw[i]);
            i += 1;
        } else {
            bytes.push(raw[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

pub fn parsear_metadatos_url(url_o_id: &str, base: &DatosActividad) -> MetadatosPlanilla {
    let hoy = format_fecha_ddmmyyyy_hoy();
    let mut meta = MetadatosPlanilla {
        estado: if base.estado.trim().is_empty() { "Yaracuy".into() } else { base.estado.clone() },
        nombre_infocentro: if base.nombre_infocentro.trim().is_empty() { "Infocentro UNEFA".into() } else { base.nombre_infocentro.clone() },
        codigo_infocentro: if base.codigo_infocentro.trim().is_empty() { "NRYAR24".into() } else { base.codigo_infocentro.clone() },
        nombre_facilitador: base.nombre_facilitador.clone(),
        cedula_facilitador: base.cedula_facilitador.clone(),
        modulo: if base.modulo.trim().is_empty() { "Robótica".into() } else { base.modulo.clone() },
        contenido: if base.contenido.trim().is_empty() { "Plan Vacacional".into() } else { base.contenido.clone() },
        fecha_desde: hoy.clone(),
        fecha_hasta: hoy,
        hora_inicio: if base.hora_inicio.trim().is_empty() { "09:00 am".into() } else { base.hora_inicio.clone() },
        hora_fin: if base.hora_fin.trim().is_empty() { "12:00 pm".into() } else { base.hora_fin.clone() },
    };

    if let Some((_, query)) = url_o_id.split_once('?') {
        for pair in query.split('&') {
            if let Some((k, v)) = pair.split_once('=') {
                let val = url_decode_simple(v).trim().to_string();
                if val.is_empty() {
                    continue;
                }
                match k {
                    "estate" => meta.estado = val,
                    "code_info" => meta.codigo_infocentro = val,
                    "line_action" => meta.modulo = val,
                    "activity" => meta.contenido = val,
                    "date_activity" => {
                        let norm = val.replace('-', "/");
                        if let Some((a, b)) = norm.split_once('/') {
                            if norm.matches('/').count() >= 2 && a.len() <= 4 && !norm.contains(" / ") {
                                meta.fecha_desde = norm.clone();
                                meta.fecha_hasta = norm;
                            } else {
                                meta.fecha_desde = a.trim().to_string();
                                meta.fecha_hasta = b.trim().to_string();
                            }
                        } else {
                            meta.fecha_desde = norm.clone();
                            meta.fecha_hasta = norm;
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    meta
}

fn documento_oficial(p: &Participante) -> String {
    if p.cedulado == "si" && !p.cedula.is_empty() {
        p.cedula.clone()
    } else if !p.cedula_escolar.is_empty() || p.cedulado == "escolar" {
        if !p.cedula_escolar.is_empty() {
            format!("CE{}", p.cedula_escolar)
        } else if !p.cedula_padre.is_empty() {
            format!("S/C (Rep: {})", p.cedula_padre)
        } else {
            "S/C".to_string()
        }
    } else if !p.cedula_padre.is_empty() {
        format!("S/C (Rep: {})", p.cedula_padre)
    } else {
        "S/C".to_string()
    }
}

fn nivel_oficial(p: &Participante) -> String {
    if !p.nivel.trim().is_empty() {
        return p.nivel.clone();
    }
    if p.edad.unwrap_or(12) >= 12 {
        "Educación Media General".to_string()
    } else {
        "Educación Básica".to_string()
    }
}

/// Genera la Planilla Oficial ODS inyectando los metadatos y participantes directamente en
/// `config/plantilla_base.ods` (preservando cintillo oficial PNG, estilos, encabezados y nota legal).
pub fn generar_planilla_oficial_ods(
    participantes: &[Participante],
    url_o_id: &str,
    datos: &DatosActividad,
) -> Result<Vec<u8>, String> {
    let plantilla_disk = std::path::Path::new("config/plantilla_base.ods");
    let template_bytes: Vec<u8> = if plantilla_disk.exists() {
        std::fs::read(plantilla_disk).unwrap_or_else(|_| PLANTILLA_BASE_ODS.to_vec())
    } else {
        PLANTILLA_BASE_ODS.to_vec()
    };

    let meta = parsear_metadatos_url(url_o_id, datos);
    let mut archive = ZipArchive::new(Cursor::new(&template_bytes))
        .map_err(|e| format!("Plantilla ODS inválida: {}", e))?;

    let mut content_xml = String::new();
    {
        let mut entry = archive
            .by_name("content.xml")
            .map_err(|e| format!("Falta content.xml en plantilla ODS: {}", e))?;
        entry
            .read_to_string(&mut content_xml)
            .map_err(|e| format!("Error leyendo content.xml: {}", e))?;
    }

    // 1. Reemplazo exacto de las 11 ranuras de metadatos en las filas 3..5
    let replacements = [
        (
            "<text:p>Estado:* Yaracuy</text:p>",
            format!("<text:p>Estado:* {}</text:p>", xml_escape(&meta.estado)),
        ),
        (
            "<text:p>Nombre del Infocentro: Felix Pifano</text:p>",
            format!(
                "<text:p>Nombre del Infocentro: {}</text:p>",
                xml_escape(&meta.nombre_infocentro)
            ),
        ),
        (
            "<text:p>Código: Yar23</text:p>",
            format!("<text:p>Código: {}</text:p>", xml_escape(&meta.codigo_infocentro)),
        ),
        (
            "<text:p>Nombres y apellidos del facilitador (a): Cesar Luis Camacho Montes</text:p>",
            format!(
                "<text:p>Nombres y apellidos del facilitador (a): {}</text:p>",
                xml_escape(&meta.nombre_facilitador)
            ),
        ),
        (
            "<text:p>Contenido a desarrollar: Iniciación a la Robótica</text:p>",
            format!(
                "<text:p>Contenido a desarrollar: {}</text:p>",
                xml_escape(&meta.contenido)
            ),
        ),
        (
            "<text:p>Cedula de identidad: 29.745.775</text:p>",
            format!(
                "<text:p>Cedula de identidad: {}</text:p>",
                xml_escape(&meta.cedula_facilitador)
            ),
        ),
        (
            "<text:p>Modulo de formación: Robótica</text:p>",
            format!(
                "<text:p>Modulo de formación: {}</text:p>",
                xml_escape(&meta.modulo)
            ),
        ),
        (
            "<text:p>Desde:* </text:p>",
            format!("<text:p>Desde:* {}</text:p>", xml_escape(&meta.fecha_desde)),
        ),
        (
            "<text:p>Hasta:*</text:p>",
            format!("<text:p>Hasta:* {}</text:p>", xml_escape(&meta.fecha_hasta)),
        ),
        (
            "<text:p>Hora de inicio: 9:00 am </text:p>",
            format!("<text:p>Hora de inicio: {}</text:p>", xml_escape(&meta.hora_inicio)),
        ),
        (
            "<text:p>Hora de fin:*</text:p>",
            format!("<text:p>Hora de fin:* {}</text:p>", xml_escape(&meta.hora_fin)),
        ),
    ];

    for (from, to) in replacements {
        content_xml = content_xml.replacen(from, &to, 1);
    }

    // 2. Localizar bloque de filas plantilla 8..17 y reemplazar con N participantes
    let start_marker =
        r#"<table:table-row table:style-name="ro1"><table:table-cell table:style-name="ce1" office:value-type="float" office:value="1""#;
    let end_marker =
        r#"<table:table-row table:style-name="ro1"><table:table-cell/><table:table-cell table:style-name="ce5""#;

    let start_idx = content_xml
        .find(start_marker)
        .ok_or_else(|| "No se encontró el bloque de inicio de participantes en plantilla ODS".to_string())?;
    let end_idx = content_xml
        .find(end_marker)
        .ok_or_else(|| "No se encontró el bloque de pie de página en plantilla ODS".to_string())?;

    let validos: Vec<&Participante> = participantes.iter().filter(|p| !p.duplicado).collect();
    let mut rows_xml = String::with_capacity(validos.len() * 1400);

    for (idx, p) in validos.iter().enumerate() {
        let corr = idx + 1;
        let full_name = format!("{} {}", p.nombre.trim(), p.apellido.trim()).trim().to_string();
        let doc = documento_oficial(p);
        let dir = if p.direccion.trim().is_empty() {
            "San Felipe".to_string()
        } else {
            p.direccion.clone()
        };
        let correo = if p.correo.trim().is_empty() {
            "---".to_string()
        } else {
            p.correo.clone()
        };
        let tlf = if p.telefono.trim().is_empty() {
            crate::etl::TELEFONO_DEFAULT.to_string()
        } else {
            p.telefono.clone()
        };
        let nivel = nivel_oficial(p);
        let ocup = if p.ocupacion.trim().is_empty() {
            "Estudiante".to_string()
        } else {
            p.ocupacion.clone()
        };
        let gen = if p.genero.eq_ignore_ascii_case("F") { "F" } else { "M" };

        rows_xml.push_str(&format!(
            r#"<table:table-row table:style-name="ro1"><table:table-cell table:style-name="ce1" office:value-type="float" office:value="{corr}" calcext:value-type="float"><text:p>{corr}</text:p></table:table-cell><table:table-cell table:style-name="ce2" table:number-columns-spanned="2" table:number-rows-spanned="1" office:value-type="string" calcext:value-type="string"><text:p>{nombre}</text:p></table:table-cell><table:covered-table-cell table:style-name="ce8"/><table:table-cell table:style-name="ce1" office:value-type="string" calcext:value-type="string"><text:p>{doc}</text:p></table:table-cell><table:table-cell table:style-name="ce11" office:value-type="string" calcext:value-type="string"><text:p>{nac}</text:p></table:table-cell><table:table-cell table:style-name="ce1" office:value-type="string" calcext:value-type="string"><text:p>{gen}</text:p></table:table-cell><table:table-cell table:style-name="ce1" office:value-type="string" calcext:value-type="string"><text:p>{dir}</text:p></table:table-cell><table:table-cell table:style-name="ce1" office:value-type="string" calcext:value-type="string"><text:p>{correo}</text:p></table:table-cell><table:table-cell table:style-name="ce1" office:value-type="string" calcext:value-type="string"><text:p>{tlf}</text:p></table:table-cell><table:table-cell table:style-name="ce1" office:value-type="string" calcext:value-type="string"><text:p>{nivel}</text:p></table:table-cell><table:table-cell table:style-name="ce1" office:value-type="string" calcext:value-type="string"><text:p>{ocup}</text:p></table:table-cell><table:table-cell table:style-name="ce1" office:value-type="string" calcext:value-type="string"><text:p/></table:table-cell><table:table-cell table:style-name="ce14" table:number-columns-repeated="2"/><table:table-cell table:number-columns-repeated="1010"/></table:table-row>"#,
            corr = corr,
            nombre = xml_escape(&full_name),
            doc = xml_escape(&doc),
            nac = xml_escape(&p.nacimiento),
            gen = gen,
            dir = xml_escape(&dir),
            correo = xml_escape(&correo),
            tlf = xml_escape(&tlf),
            nivel = xml_escape(&nivel),
            ocup = xml_escape(&ocup),
        ));
    }

    let mut new_content = String::with_capacity(content_xml.len() + rows_xml.len());
    new_content.push_str(&content_xml[..start_idx]);
    new_content.push_str(&rows_xml);
    new_content.push_str(&content_xml[end_idx..]);

    // 3. Ajustar límite de 1.048.576 filas para compatibilidad con Microsoft Excel
    if validos.len() > 10 {
        let delta = validos.len() - 10;
        let orig_rep = 1_047_575usize;
        let new_rep = orig_rep.saturating_sub(delta).max(1);
        new_content = new_content.replacen(
            &format!("table:number-rows-repeated=\"{}\"", orig_rep),
            &format!("table:number-rows-repeated=\"{}\"", new_rep),
            1,
        );
    }

    // 4. Reempaquetar ZIP preservando mimetype STORED primero y archivos multimedia intactos
    let mut out_buf = Cursor::new(Vec::new());
    {
        let mut writer = ZipWriter::new(&mut out_buf);
        let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        let deflated = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

        // Escribir mimetype primero (estándar ODF)
        if let Ok(mut mime_entry) = archive.by_name("mimetype") {
            let mut buf = Vec::new();
            let _ = mime_entry.read_to_end(&mut buf);
            writer.start_file("mimetype", stored).map_err(|e| e.to_string())?;
            writer.write_all(&buf).map_err(|e| e.to_string())?;
        }

        let len = archive.len();
        for i in 0..len {
            let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
            let name = entry.name().map_err(|e| e.to_string())?.to_string();
            if name == "mimetype" {
                continue;
            }
            if entry.is_dir() {
                let _ = writer.add_directory(&name, stored);
                continue;
            }
            if name == "content.xml" {
                writer.start_file(&name, deflated).map_err(|e| e.to_string())?;
                writer.write_all(new_content.as_bytes()).map_err(|e| e.to_string())?;
            } else {
                let mut buf = Vec::with_capacity(entry.size() as usize);
                entry.read_to_end(&mut buf).map_err(|e| e.to_string())?;
                let opts = if name.ends_with(".png") || name.ends_with(".jpg") {
                    stored
                } else {
                    deflated
                };
                writer.start_file(&name, opts).map_err(|e| e.to_string())?;
                writer.write_all(&buf).map_err(|e| e.to_string())?;
            }
        }
        writer.finish().map_err(|e| e.to_string())?;
    }

    Ok(out_buf.into_inner())
}

/// Planilla Oficial XLSX fiel al formato institucional (`Planilla de Inscripción`, 12 cols,
/// celdas combinadas, bordes, anchos oficiales y nota legal)
pub fn generar_planilla_oficial_xlsx(
    participantes: &[Participante],
    url_o_id: &str,
    datos: &DatosActividad,
) -> Result<Vec<u8>, String> {
    let meta = parsear_metadatos_url(url_o_id, datos);
    let hoy = format_fecha_ddmmyyyy_hoy();
    let validos: Vec<&Participante> = participantes.iter().filter(|p| !p.duplicado).collect();

    let content_types = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-officedocument.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>
  <Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>
  <Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/>
</Types>"#;

    let rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/>
</Relationships>"#;

    let workbook = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
  <sheets><sheet name="Planilla de Inscripción" sheetId="1" r:id="rId1"/></sheets>
</workbook>"#;

    let wb_rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/>
  <Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>
</Relationships>"#;

    // Estilos: 0=Normal, 1=Titulo (#002060 14pt B), 2=Seccion (#E9EDF4 + #002060 B),
    // 3=Meta (borde fino), 4=HeaderTabla (#D9E1F2 B + borde), 5=CeldaTabla (borde fino), 6=NotaLegal (#F2F2F2 8pt I)
    let styles = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
  <fonts count="5">
    <font><sz val="10"/><name val="Calibri"/></font>
    <font><b/><sz val="14"/><color rgb="FF002060"/><name val="Calibri"/></font>
    <font><b/><sz val="10"/><color rgb="FF002060"/><name val="Calibri"/></font>
    <font><b/><sz val="10"/><name val="Calibri"/></font>
    <font><i/><sz val="8"/><color rgb="FF333333"/><name val="Calibri"/></font>
  </fonts>
  <fills count="5">
    <fill><patternFill patternType="none"/></fill>
    <fill><patternFill patternType="gray125"/></fill>
    <fill><patternFill patternType="solid"><fgColor rgb="FFE9EDF4"/></patternFill></fill>
    <fill><patternFill patternType="solid"><fgColor rgb="FFD9E1F2"/></patternFill></fill>
    <fill><patternFill patternType="solid"><fgColor rgb="FFF2F2F2"/></patternFill></fill>
  </fills>
  <borders count="2">
    <border><left/><right/><top/><bottom/><diagonal/></border>
    <border>
      <left style="thin"><color rgb="FF7F7F7F"/></left>
      <right style="thin"><color rgb="FF7F7F7F"/></right>
      <top style="thin"><color rgb="FF7F7F7F"/></top>
      <bottom style="thin"><color rgb="FF7F7F7F"/></bottom>
      <diagonal/>
    </border>
  </borders>
  <cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs>
  <cellXfs count="7">
    <xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/>
    <xf numFmtId="0" fontId="1" fillId="0" borderId="0" xfId="0" applyFont="1" applyAlignment="1"><alignment vertical="center"/></xf>
    <xf numFmtId="0" fontId="2" fillId="2" borderId="1" xfId="0" applyFont="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center"/></xf>
    <xf numFmtId="0" fontId="0" fillId="0" borderId="1" xfId="0" applyBorder="1" applyAlignment="1"><alignment vertical="center" wrapText="1"/></xf>
    <xf numFmtId="0" fontId="3" fillId="3" borderId="1" xfId="0" applyFont="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center" wrapText="1"/></xf>
    <xf numFmtId="0" fontId="0" fillId="0" borderId="1" xfId="0" applyBorder="1" applyAlignment="1"><alignment vertical="center"/></xf>
    <xf numFmtId="0" fontId="4" fillId="4" borderId="1" xfId="0" applyFont="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center"/></xf>
  </cellXfs>
</styleSheet>"#;

    let widths = [6.0, 20.0, 20.0, 16.0, 14.0, 8.0, 22.0, 22.0, 16.0, 24.0, 16.0, 18.0];
    let mut cols_xml = String::from("<cols>");
    for (i, w) in widths.iter().enumerate() {
        cols_xml.push_str(&format!(
            "<col min=\"{}\" max=\"{}\" width=\"{}\" customWidth=\"1\"/>",
            i + 1,
            i + 1,
            w
        ));
    }
    cols_xml.push_str("</cols>");

    let inline_cell = |col_idx: usize, row_num: usize, s: usize, val: &str| -> String {
        format!(
            "<c r=\"{}{}\" t=\"inlineStr\" s=\"{}\"><is><t>{}</t></is></c>",
            col_letter(col_idx),
            row_num,
            s,
            xml_escape(val)
        )
    };

    let mut rows = String::new();
    let mut merges = vec![
        "A2:E2".to_string(),
        "I2:L2".to_string(),
        "A3:L3".to_string(),
        "A4:C4".to_string(),
        "D4:F4".to_string(),
        "G4:L4".to_string(),
        "A5:C5".to_string(),
        "D5:F5".to_string(),
        "G5:L5".to_string(),
        "A6:C6".to_string(),
        "G6:L6".to_string(),
        "A7:L7".to_string(),
        "B8:C8".to_string(),
    ];

    // Row 2: Título y fecha
    rows.push_str("<row r=\"2\" ht=\"24\" customHeight=\"1\">");
    rows.push_str(&inline_cell(0, 2, 1, "Planilla de Inscripción — PLANILLA OFICIAL"));
    rows.push_str(&inline_cell(8, 2, 3, &format!("Fecha: {}", hoy)));
    rows.push_str("</row>");

    // Row 3: Sección proceso formativo
    rows.push_str("<row r=\"3\" ht=\"20\" customHeight=\"1\">");
    for c in 0..12 {
        let v = if c == 0 { "INFORMACIÓN GENERAL DEL PROCESO FORMATIVO" } else { "" };
        rows.push_str(&inline_cell(c, 3, 2, v));
    }
    rows.push_str("</row>");

    // Row 4
    rows.push_str("<row r=\"4\" ht=\"20\" customHeight=\"1\">");
    rows.push_str(&inline_cell(0, 4, 3, &format!("Estado:* {}", meta.estado)));
    rows.push_str(&inline_cell(3, 4, 3, &format!("Nombre del Infocentro: {}", meta.nombre_infocentro)));
    rows.push_str(&inline_cell(6, 4, 3, &format!("Código: {}", meta.codigo_infocentro)));
    rows.push_str("</row>");

    // Row 5
    rows.push_str("<row r=\"5\" ht=\"22\" customHeight=\"1\">");
    rows.push_str(&inline_cell(0, 5, 3, &format!("Facilitador(a): {}", meta.nombre_facilitador)));
    rows.push_str(&inline_cell(3, 5, 3, &format!("Contenido: {}", meta.contenido)));
    rows.push_str(&inline_cell(6, 5, 3, &format!("Cédula de Identidad: {}", meta.cedula_facilitador)));
    rows.push_str("</row>");

    // Row 6
    rows.push_str("<row r=\"6\" ht=\"20\" customHeight=\"1\">");
    rows.push_str(&inline_cell(0, 6, 3, &format!("Módulo de formación: {}", meta.modulo)));
    rows.push_str(&inline_cell(3, 6, 3, &format!("Desde:* {}", meta.fecha_desde)));
    rows.push_str(&inline_cell(4, 6, 3, &format!("Hasta:* {}", meta.fecha_hasta)));
    rows.push_str(&inline_cell(5, 6, 3, &format!("Inicio: {}", meta.hora_inicio)));
    rows.push_str(&inline_cell(6, 6, 3, &format!("Hora de fin:* {}", meta.hora_fin)));
    rows.push_str("</row>");

    // Row 7: Sección participantes
    rows.push_str("<row r=\"7\" ht=\"20\" customHeight=\"1\">");
    for c in 0..12 {
        let v = if c == 0 { "DATOS DE LOS PARTICIPANTES" } else { "" };
        rows.push_str(&inline_cell(c, 7, 2, v));
    }
    rows.push_str("</row>");

    // Row 8: Cabecera tabla
    let headers = [
        (0, "N.º"),
        (1, "Nombres y Apellidos*"),
        (2, ""),
        (3, "Cedula *"),
        (4, "FechaDeNacimiento*"),
        (5, "Sexo(M/F)*"),
        (6, "Dirección*"),
        (7, "Correo Electrónico*"),
        (8, "Teléfono (s)*"),
        (9, "Nivel deInstitución*"),
        (10, "Ocupación*"),
        (11, "Firma*"),
    ];
    rows.push_str("<row r=\"8\" ht=\"26\" customHeight=\"1\">");
    for (c, h) in headers {
        rows.push_str(&inline_cell(c, 8, 4, h));
    }
    rows.push_str("</row>");

    for (idx, p) in validos.iter().enumerate() {
        let r = idx + 9;
        merges.push(format!("B{r}:C{r}"));
        let full_name = format!("{} {}", p.nombre.trim(), p.apellido.trim()).trim().to_string();
        let doc = documento_oficial(p);
        let dir = if p.direccion.trim().is_empty() { "San Felipe" } else { p.direccion.trim() };
        let correo = if p.correo.trim().is_empty() { "---" } else { p.correo.trim() };
        let tlf = if p.telefono.trim().is_empty() { crate::etl::TELEFONO_DEFAULT } else { p.telefono.trim() };
        let nivel = nivel_oficial(p);
        let ocup = if p.ocupacion.trim().is_empty() { "Estudiante" } else { p.ocupacion.trim() };
        let gen = if p.genero.eq_ignore_ascii_case("F") { "F" } else { "M" };

        rows.push_str(&format!("<row r=\"{r}\" ht=\"20\" customHeight=\"1\">"));
        rows.push_str(&format!("<c r=\"A{r}\" s=\"5\"><v>{}</v></c>", idx + 1));
        rows.push_str(&inline_cell(1, r, 5, &full_name));
        rows.push_str(&inline_cell(2, r, 5, ""));
        rows.push_str(&inline_cell(3, r, 5, &doc));
        rows.push_str(&inline_cell(4, r, 5, &p.nacimiento));
        rows.push_str(&inline_cell(5, r, 5, gen));
        rows.push_str(&inline_cell(6, r, 5, dir));
        rows.push_str(&inline_cell(7, r, 5, correo));
        rows.push_str(&inline_cell(8, r, 5, tlf));
        rows.push_str(&inline_cell(9, r, 5, &nivel));
        rows.push_str(&inline_cell(10, r, 5, ocup));
        rows.push_str(&inline_cell(11, r, 5, ""));
        rows.push_str("</row>");
    }

    let foot_r = validos.len() + 9;
    merges.push(format!("A{foot_r}:L{foot_r}"));
    rows.push_str(&format!("<row r=\"{foot_r}\" ht=\"22\" customHeight=\"1\">"));
    for c in 0..12 {
        let v = if c == 0 {
            "Nota: Para ser llenado con letra Imprenta, sin enmiendas ni tachaduras / Documento soporte que debe reposar en los archivos del Infocentro."
        } else {
            ""
        };
        rows.push_str(&inline_cell(c, foot_r, 6, v));
    }
    rows.push_str("</row>");

    let merges_xml: String = merges
        .iter()
        .map(|m| format!("<mergeCell ref=\"{}\"/>", m))
        .collect::<Vec<_>>()
        .join("");

    let sheet_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
  {cols_xml}
  <sheetData>{rows}</sheetData>
  <mergeCells count="{mcount}">{merges_xml}</mergeCells>
</worksheet>"#,
        cols_xml = cols_xml,
        rows = rows,
        mcount = merges.len(),
        merges_xml = merges_xml,
    );

    write_zip_entries(&[
        ("[Content_Types].xml", content_types.as_bytes()),
        ("_rels/.rels", rels.as_bytes()),
        ("xl/workbook.xml", workbook.as_bytes()),
        ("xl/_rels/workbook.xml.rels", wb_rels.as_bytes()),
        ("xl/styles.xml", styles.as_bytes()),
        ("xl/worksheets/sheet1.xml", sheet_xml.as_bytes()),
    ])
}

// ============================================================================
// GENERADOR MULTI-HOJA ESTILIZADO (PARA LIBRO OFICIAL DE AUDITORÍA DE 4 HOJAS)
// ============================================================================
#[derive(Debug, Clone, Copy)]
pub enum TipoFila {
    Normal,
    Header,
    Banner,
    Subtotal,
    Total,
    Titulo,
}

#[derive(Debug, Clone)]
pub struct FilaEstilizada {
    pub tipo: TipoFila,
    pub celdas: Vec<String>,
    pub combinar_todas: bool,
}

impl FilaEstilizada {
    pub fn normal(celdas: Vec<String>) -> Self {
        Self { tipo: TipoFila::Normal, celdas, combinar_todas: false }
    }
    pub fn header(celdas: Vec<String>) -> Self {
        Self { tipo: TipoFila::Header, celdas, combinar_todas: false }
    }
    pub fn banner(texto: String, ancho: usize) -> Self {
        let mut celdas = vec![texto];
        celdas.resize(ancho, String::new());
        Self { tipo: TipoFila::Banner, celdas, combinar_todas: true }
    }
    pub fn subtotal(celdas: Vec<String>) -> Self {
        Self { tipo: TipoFila::Subtotal, celdas, combinar_todas: false }
    }
    pub fn total(celdas: Vec<String>) -> Self {
        Self { tipo: TipoFila::Total, celdas, combinar_todas: false }
    }
    pub fn titulo(texto: String, ancho: usize) -> Self {
        let mut celdas = vec![texto];
        celdas.resize(ancho, String::new());
        Self { tipo: TipoFila::Titulo, celdas, combinar_todas: true }
    }
}

#[derive(Debug, Clone)]
pub struct HojaPlanilla {
    pub nombre: String,
    pub filas: Vec<FilaEstilizada>,
    pub anchos: Vec<f64>,
    pub freeze_row1: bool,
}

fn write_zip_entries(entries: &[(&str, &[u8])]) -> Result<Vec<u8>, String> {
    let mut out = Cursor::new(Vec::new());
    {
        let mut writer = ZipWriter::new(&mut out);
        let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        let deflated = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        for &(name, data) in entries {
            let opts = if name == "mimetype" { stored } else { deflated };
            writer.start_file(name, opts).map_err(|e| e.to_string())?;
            writer.write_all(data).map_err(|e| e.to_string())?;
        }
        writer.finish().map_err(|e| e.to_string())?;
    }
    Ok(out.into_inner())
}

fn try_parse_num(s: &str) -> Option<f64> {
    if s.is_empty() || s.starts_with('0') && s.len() > 1 && !s.contains('.') {
        return None;
    }
    if s.chars().all(|c| c.is_ascii_digit()) {
        return s.parse::<f64>().ok();
    }
    None
}

pub fn generar_ods_multisheet(hojas: &[HojaPlanilla]) -> Result<Vec<u8>, String> {
    let mimetype = b"application/vnd.oasis.opendocument.spreadsheet";
    let manifest = r#"<?xml version="1.0" encoding="UTF-8"?>
<manifest:manifest xmlns:manifest="urn:oasis:names:tc:opendocument:xmlns:manifest:1.0" manifest:version="1.2">
  <manifest:file-entry manifest:full-path="/" manifest:version="1.2" manifest:media-type="application/vnd.oasis.opendocument.spreadsheet"/>
  <manifest:file-entry manifest:full-path="content.xml" manifest:media-type="text/xml"/>
  <manifest:file-entry manifest:full-path="styles.xml" manifest:media-type="text/xml"/>
</manifest:manifest>"#;

    let styles = r#"<?xml version="1.0" encoding="UTF-8"?>
<office:document-styles xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0"
  xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0"
  xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0"
  office:version="1.2">
  <office:styles/>
</office:document-styles>"#;

    let mut tables_xml = String::new();
    for hoja in hojas {
        tables_xml.push_str(&format!("<table:table table:name=\"{}\">", xml_escape(&hoja.nombre)));
        for fila in &hoja.filas {
            tables_xml.push_str("<table:table-row>");
            let style = match fila.tipo {
                TipoFila::Header => "ce_hdr",
                TipoFila::Banner => "ce_ban",
                TipoFila::Subtotal => "ce_sub",
                TipoFila::Total => "ce_tot",
                TipoFila::Titulo => "ce_tit",
                TipoFila::Normal => "ce_nrm",
            };
            if fila.combinar_todas && fila.celdas.len() > 1 {
                let txt = fila.celdas.first().map(String::as_str).unwrap_or("");
                tables_xml.push_str(&format!(
                    "<table:table-cell table:style-name=\"{style}\" table:number-columns-spanned=\"{span}\" table:number-rows-spanned=\"1\" office:value-type=\"string\"><text:p>{val}</text:p></table:table-cell>",
                    style = style,
                    span = fila.celdas.len(),
                    val = xml_escape(txt),
                ));
                tables_xml.push_str(&format!(
                    "<table:covered-table-cell table:number-columns-repeated=\"{}\"/>",
                    fila.celdas.len() - 1
                ));
            } else {
                for val in &fila.celdas {
                    if let Some(num) = try_parse_num(val) {
                        if !matches!(fila.tipo, TipoFila::Header) {
                            tables_xml.push_str(&format!(
                                "<table:table-cell table:style-name=\"{style}\" office:value-type=\"float\" office:value=\"{num}\"><text:p>{val}</text:p></table:table-cell>",
                                style = style,
                                num = num,
                                val = xml_escape(val),
                            ));
                            continue;
                        }
                    }
                    tables_xml.push_str(&format!(
                        "<table:table-cell table:style-name=\"{style}\" office:value-type=\"string\"><text:p>{val}</text:p></table:table-cell>",
                        style = style,
                        val = xml_escape(val),
                    ));
                }
            }
            tables_xml.push_str("</table:table-row>");
        }
        tables_xml.push_str("</table:table>");
    }

    let content = format!(
        r##"<?xml version="1.0" encoding="UTF-8"?>
<office:document-content xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0"
  xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0"
  xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0"
  xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0"
  xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0"
  office:version="1.2">
  <office:automatic-styles>
    <style:style style:name="ce_hdr" style:family="table-cell">
      <style:table-cell-properties fo:background-color="#1F4E78" fo:border="0.05pt solid #1F4E78"/>
      <style:text-properties fo:color="#FFFFFF" fo:font-weight="bold" fo:font-size="11pt" fo:font-family="Calibri"/>
    </style:style>
    <style:style style:name="ce_ban" style:family="table-cell">
      <style:table-cell-properties fo:background-color="#D9E1F2" fo:border="0.05pt solid #D9D9D9"/>
      <style:text-properties fo:color="#1F4E78" fo:font-weight="bold" fo:font-size="11pt" fo:font-family="Calibri"/>
    </style:style>
    <style:style style:name="ce_sub" style:family="table-cell">
      <style:table-cell-properties fo:background-color="#F2F2F2" fo:border-top="0.05pt solid #1F4E78" fo:border-bottom="0.12pt solid #1F4E78"/>
      <style:text-properties fo:color="#1F4E78" fo:font-weight="bold" fo:font-size="10pt" fo:font-family="Calibri"/>
    </style:style>
    <style:style style:name="ce_tot" style:family="table-cell">
      <style:table-cell-properties fo:background-color="#E2EFDA" fo:border-top="0.05pt solid #1F4E78" fo:border-bottom="0.15pt double #1F4E78"/>
      <style:text-properties fo:color="#1F4E78" fo:font-weight="bold" fo:font-size="10pt" fo:font-family="Calibri"/>
    </style:style>
    <style:style style:name="ce_tit" style:family="table-cell">
      <style:table-cell-properties fo:background-color="#FFFFFF"/>
      <style:text-properties fo:color="#1F4E78" fo:font-weight="bold" fo:font-size="14pt" fo:font-family="Calibri"/>
    </style:style>
    <style:style style:name="ce_nrm" style:family="table-cell">
      <style:table-cell-properties fo:border="0.05pt solid #D9D9D9"/>
      <style:text-properties fo:font-size="10pt" fo:font-family="Calibri"/>
    </style:style>
  </office:automatic-styles>
  <office:body>
    <office:spreadsheet>
      {tables_xml}
    </office:spreadsheet>
  </office:body>
</office:document-content>"##
    );

    write_zip_entries(&[
        ("mimetype", mimetype),
        ("META-INF/manifest.xml", manifest.as_bytes()),
        ("styles.xml", styles.as_bytes()),
        ("content.xml", content.as_bytes()),
    ])
}

pub fn generar_xlsx_multisheet(hojas: &[HojaPlanilla]) -> Result<Vec<u8>, String> {
    let mut overrides = String::new();
    let mut wb_sheets = String::new();
    let mut wb_rels = String::new();
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();

    for (i, h) in hojas.iter().enumerate() {
        let idx = i + 1;
        overrides.push_str(&format!(
            "  <Override PartName=\"/xl/worksheets/sheet{idx}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/>\n"
        ));
        wb_sheets.push_str(&format!(
            "<sheet name=\"{}\" sheetId=\"{idx}\" r:id=\"rId{idx}\"/>",
            xml_escape(&h.nombre),
        ));
        wb_rels.push_str(&format!(
            "  <Relationship Id=\"rId{idx}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet{idx}.xml\"/>\n"
        ));
    }
    let styles_rid = hojas.len() + 1;

    let content_types = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-officedocument.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>
{overrides}  <Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/>
</Types>"#
    );

    let rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/>
</Relationships>"#;

    let workbook = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
  <sheets>{wb_sheets}</sheets>
</workbook>"#
    );

    let wb_rels_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
{wb_rels}  <Relationship Id="rId{styles_rid}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>
</Relationships>"#
    );

    // Estilos: 0=Normal, 1=Header (#1F4E78 B blanco), 2=Banner (#D9E1F2 #1F4E78 B),
    // 3=Subtotal (#F2F2F2 B), 4=Total (#E2EFDA B), 5=Titulo (14pt B #1F4E78)
    let styles = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
  <fonts count="4">
    <font><sz val="10"/><name val="Calibri"/></font>
    <font><b/><sz val="11"/><color rgb="FFFFFFFF"/><name val="Calibri"/></font>
    <font><b/><sz val="10"/><color rgb="FF1F4E78"/><name val="Calibri"/></font>
    <font><b/><sz val="14"/><color rgb="FF1F4E78"/><name val="Calibri"/></font>
  </fonts>
  <fills count="6">
    <fill><patternFill patternType="none"/></fill>
    <fill><patternFill patternType="gray125"/></fill>
    <fill><patternFill patternType="solid"><fgColor rgb="FF1F4E78"/></patternFill></fill>
    <fill><patternFill patternType="solid"><fgColor rgb="FFD9E1F2"/></patternFill></fill>
    <fill><patternFill patternType="solid"><fgColor rgb="FFF2F2F2"/></patternFill></fill>
    <fill><patternFill patternType="solid"><fgColor rgb="FFE2EFDA"/></patternFill></fill>
  </fills>
  <borders count="3">
    <border><left/><right/><top/><bottom/><diagonal/></border>
    <border>
      <left style="thin"><color rgb="FFD9D9D9"/></left>
      <right style="thin"><color rgb="FFD9D9D9"/></right>
      <top style="thin"><color rgb="FFD9D9D9"/></top>
      <bottom style="thin"><color rgb="FFD9D9D9"/></bottom>
      <diagonal/>
    </border>
    <border>
      <left style="thin"><color rgb="FFD9D9D9"/></left>
      <right style="thin"><color rgb="FFD9D9D9"/></right>
      <top style="thin"><color rgb="FF1F4E78"/></top>
      <bottom style="double"><color rgb="FF1F4E78"/></bottom>
      <diagonal/>
    </border>
  </borders>
  <cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs>
  <cellXfs count="6">
    <xf numFmtId="0" fontId="0" fillId="0" borderId="1" xfId="0" applyBorder="1" applyAlignment="1"><alignment vertical="center"/></xf>
    <xf numFmtId="0" fontId="1" fillId="2" borderId="1" xfId="0" applyFont="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center" wrapText="1"/></xf>
    <xf numFmtId="0" fontId="2" fillId="3" borderId="1" xfId="0" applyFont="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment horizontal="left" vertical="center"/></xf>
    <xf numFmtId="0" fontId="2" fillId="4" borderId="2" xfId="0" applyFont="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment vertical="center"/></xf>
    <xf numFmtId="0" fontId="2" fillId="5" borderId="2" xfId="0" applyFont="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment vertical="center"/></xf>
    <xf numFmtId="0" fontId="3" fillId="0" borderId="0" xfId="0" applyFont="1" applyAlignment="1"><alignment horizontal="center" vertical="center"/></xf>
  </cellXfs>
</styleSheet>"#;

    files.push(("[Content_Types].xml".into(), content_types.into_bytes()));
    files.push(("_rels/.rels".into(), rels.as_bytes().to_vec()));
    files.push(("xl/workbook.xml".into(), workbook.into_bytes()));
    files.push(("xl/_rels/workbook.xml.rels".into(), wb_rels_xml.into_bytes()));
    files.push(("xl/styles.xml".into(), styles.as_bytes().to_vec()));

    for (i, h) in hojas.iter().enumerate() {
        let mut sheet_rows = String::new();
        let mut merges = Vec::new();
        let max_cols = h.filas.iter().map(|f| f.celdas.len()).max().unwrap_or(1);

        let mut cols_xml = String::new();
        if !h.anchos.is_empty() {
            cols_xml.push_str("<cols>");
            for (ci, w) in h.anchos.iter().enumerate() {
                cols_xml.push_str(&format!(
                    "<col min=\"{}\" max=\"{}\" width=\"{:.1}\" customWidth=\"1\"/>",
                    ci + 1,
                    ci + 1,
                    w
                ));
            }
            cols_xml.push_str("</cols>");
        }

        for (r_idx, fila) in h.filas.iter().enumerate() {
            let row_num = r_idx + 1;
            let style_idx = match fila.tipo {
                TipoFila::Normal => 0,
                TipoFila::Header => 1,
                TipoFila::Banner => 2,
                TipoFila::Subtotal => 3,
                TipoFila::Total => 4,
                TipoFila::Titulo => 5,
            };
            let ht = match fila.tipo {
                TipoFila::Header | TipoFila::Titulo => 28,
                TipoFila::Total => 26,
                TipoFila::Banner => 24,
                TipoFila::Subtotal => 22,
                TipoFila::Normal => 20,
            };
            if fila.combinar_todas && fila.celdas.len() > 1 {
                merges.push(format!(
                    "A{row_num}:{}{row_num}",
                    col_letter(fila.celdas.len() - 1)
                ));
            }
            sheet_rows.push_str(&format!("<row r=\"{row_num}\" ht=\"{ht}\" customHeight=\"1\">"));
            for (c_idx, val) in fila.celdas.iter().enumerate() {
                let cref = format!("{}{}", col_letter(c_idx), row_num);
                if !matches!(fila.tipo, TipoFila::Header) {
                    if let Some(num) = try_parse_num(val) {
                        sheet_rows.push_str(&format!(
                            "<c r=\"{cref}\" s=\"{style_idx}\"><v>{num}</v></c>"
                        ));
                        continue;
                    }
                }
                sheet_rows.push_str(&format!(
                    "<c r=\"{cref}\" t=\"inlineStr\" s=\"{style_idx}\"><is><t>{}</t></is></c>",
                    xml_escape(val)
                ));
            }
            sheet_rows.push_str("</row>");
        }

        let sheet_views = if h.freeze_row1 {
            "<sheetViews><sheetView workbookViewId=\"0\"><pane ySplit=\"1\" topLeftCell=\"A2\" activePane=\"bottomLeft\" state=\"frozen\"/></sheetView></sheetViews>"
        } else {
            ""
        };
        let auto_filter = if h.freeze_row1 && !h.filas.is_empty() && max_cols > 0 {
            format!(
                "<autoFilter ref=\"A1:{}{}\"/>",
                col_letter(max_cols - 1),
                h.filas.len()
            )
        } else {
            String::new()
        };
        let merges_xml = if merges.is_empty() {
            String::new()
        } else {
            let items: String = merges
                .iter()
                .map(|m| format!("<mergeCell ref=\"{m}\"/>"))
                .collect::<Vec<_>>()
                .join("");
            format!("<mergeCells count=\"{}\">{items}</mergeCells>", merges.len())
        };

        let sheet_xml = format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
  {sheet_views}
  {cols_xml}
  <sheetData>{sheet_rows}</sheetData>
  {auto_filter}
  {merges_xml}
</worksheet>"#
        );
        files.push((format!("xl/worksheets/sheet{}.xml", i + 1), sheet_xml.into_bytes()));
    }

    let refs: Vec<(&str, &[u8])> = files.iter().map(|(n, d)| (n.as_str(), d.as_slice())).collect();
    write_zip_entries(&refs)
}

pub fn generar_planilla_participantes(
    participantes: &[Participante],
    url_o_id: &str,
    formato: &str,
    datos: &DatosActividad,
) -> (String, Vec<u8>) {
    let raw_id = crate::config::extract_activity_id(url_o_id);
    let safe_id: String = raw_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    let suffix = if safe_id.is_empty() { "general" } else { &safe_id };

    if formato.eq_ignore_ascii_case("xlsx") {
        let bytes = generar_planilla_oficial_xlsx(participantes, url_o_id, datos)
            .unwrap_or_default();
        (format!("Planilla_Participantes_Actividad_{}.xlsx", suffix), bytes)
    } else {
        let bytes = generar_planilla_oficial_ods(participantes, url_o_id, datos)
            .unwrap_or_default();
        (format!("Planilla_Participantes_Actividad_{}.ods", suffix), bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use calamine::{open_workbook_auto_from_rs, Reader};

    fn sample_participante(idx: usize) -> Participante {
        Participante {
            fila_origen: idx + 1,
            nombre: format!("María{}", idx),
            apellido: "Gómez".into(),
            cedula: format!("3122233{}", idx),
            cedulado: "si".into(),
            nacimiento: "2008-09-05".into(),
            edad: Some(18),
            genero: "F".into(),
            telefono: "0414-9998877".into(),
            estado: "ok".into(),
            ..Default::default()
        }
    }

    #[test]
    fn plantilla_oficial_ods_con_15_participantes_preserva_logo_y_es_leible() {
        let parts: Vec<Participante> = (1..=15).map(sample_participante).collect();
        let datos = DatosActividad {
            estado: "Yaracuy".into(),
            nombre_infocentro: "Infocentro Prueba".into(),
            codigo_infocentro: "NRYAR24".into(),
            nombre_facilitador: "Jair Hernandez".into(),
            cedula_facilitador: "30.348.783".into(),
            modulo: "Robótica".into(),
            contenido: "Arduino Básico".into(),
            hora_inicio: "09:00 am".into(),
            hora_fin: "12:00 pm".into(),
        };

        let (fname, bytes) =
            generar_planilla_participantes(&parts, "14250", "ods", &datos);
        assert_eq!(fname, "Planilla_Participantes_Actividad_14250.ods");

        // Verificar que conserva el cintillo PNG oficial y ajusta filas 1047575 - 5 = 1047570
        let mut archive = ZipArchive::new(Cursor::new(&bytes)).expect("ZIP válido");
        assert!(archive
            .by_name("Pictures/1000000100000674000001111467AA38.png")
            .is_ok());
        let mut content = String::new();
        archive
            .by_name("content.xml")
            .unwrap()
            .read_to_string(&mut content)
            .unwrap();
        assert!(content.contains("Infocentro Prueba"));
        assert!(content.contains("Jair Hernandez"));
        assert!(content.contains("table:number-rows-repeated=\"1047570\""));

        // Verificar que calamine lee todas las filas oficiales (participantes desde fila índice 8)
        let mut wb = open_workbook_auto_from_rs(Cursor::new(bytes)).expect("ODS válido");
        let range = wb.worksheet_range("Hoja 1").expect("Hoja 1");
        assert_eq!(range.get_value((8, 1)).unwrap().to_string(), "María1 Gómez");
        assert_eq!(range.get_value((8, 3)).unwrap().to_string(), "31222331");
        assert_eq!(range.get_value((22, 1)).unwrap().to_string(), "María15 Gómez");
    }

    #[test]
    fn plantilla_oficial_xlsx_es_leible_por_calamine() {
        let parts = vec![sample_participante(1)];
        let datos = DatosActividad::default();
        let (fname, bytes) =
            generar_planilla_participantes(&parts, "14250", "xlsx", &datos);
        assert_eq!(fname, "Planilla_Participantes_Actividad_14250.xlsx");
        let mut wb = open_workbook_auto_from_rs(Cursor::new(bytes)).expect("XLSX válido");
        let range = wb
            .worksheet_range("Planilla de Inscripción")
            .expect("Hoja Planilla de Inscripción");
        assert_eq!(range.get_value((8, 1)).unwrap().to_string(), "María1 Gómez");
        assert_eq!(range.get_value((8, 8)).unwrap().to_string(), "0414-9998877");
    }

    #[test]
    fn multisheet_auditoria_ods_y_xlsx_4_hojas() {
        let hojas = vec![
            HojaPlanilla {
                nombre: "Resumen por Facilitador".into(),
                filas: vec![
                    FilaEstilizada::header(vec!["UID".into(), "Facilitador".into(), "Estudiantes".into()]),
                    FilaEstilizada::banner("INFOCENTRO: NRYAR24".into(), 3),
                    FilaEstilizada::normal(vec!["1325".into(), "Jair".into(), "42".into()]),
                    FilaEstilizada::total(vec!["".into(), "TOTAL GENERAL CONSOLIDADO".into(), "42".into()]),
                ],
                anchos: vec![12.0, 30.0, 14.0],
                freeze_row1: true,
            },
            HojaPlanilla {
                nombre: "Actividades".into(),
                filas: vec![FilaEstilizada::header(vec!["ID".into()])],
                anchos: vec![14.0],
                freeze_row1: true,
            },
            HojaPlanilla {
                nombre: "Servicios".into(),
                filas: vec![FilaEstilizada::header(vec!["Fecha".into()])],
                anchos: vec![14.0],
                freeze_row1: true,
            },
            HojaPlanilla {
                nombre: "Resumen Ejecutivo".into(),
                filas: vec![FilaEstilizada::titulo("INFORME OFICIAL".into(), 2)],
                anchos: vec![30.0, 20.0],
                freeze_row1: false,
            },
        ];

        let ods = generar_ods_multisheet(&hojas).unwrap();
        let wb_ods = open_workbook_auto_from_rs(Cursor::new(ods)).unwrap();
        assert_eq!(wb_ods.sheet_names().len(), 4);

        let xlsx = generar_xlsx_multisheet(&hojas).unwrap();
        let wb_xlsx = open_workbook_auto_from_rs(Cursor::new(xlsx)).unwrap();
        assert_eq!(wb_xlsx.sheet_names().len(), 4);
    }
}
