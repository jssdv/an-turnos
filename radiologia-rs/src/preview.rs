use std::collections::HashSet;

use chrono::{Datelike, Duration, NaiveDate};
use serde_json::{json, Value};
use umya_spreadsheet::{Cell, CellRawValue, Color, PatternValues, Workbook, Worksheet};

use crate::catalogo::PESTANAS_PREVIA;
use crate::tiempo::{indice_dia, DIAS_LARGOS, MESES_CORTOS};

pub(crate) fn es_formato_fecha(cell: &Cell) -> bool {
    let code = cell
        .style()
        .numbering_format()
        .map(|n| n.format_code().to_lowercase())
        .unwrap_or_default();
    code.contains("yy")
        || code.contains("dd")
        || code.contains("mmmm")
        || code.contains("[$-f800]")
        || code.contains("[$-240a]")
}

fn serial_a_fecha(serial: f64) -> NaiveDate {
    let base = NaiveDate::from_ymd_opt(1899, 12, 30).unwrap();
    base + Duration::days(serial.round() as i64)
}

/// Paleta del tema de la plantilla, en el orden de índices de Excel:
/// lt1, dk1, lt2, dk2, accent1..accent6 (la misma que extrae `analisis.paleta_tema`).
const PALETA: [&str; 10] = [
    "FFFFFF", "000000", "E8E8E8", "0E2841", "156082", "E97132", "196B24", "0F9ED5", "A02B93",
    "4EA72E",
];

fn color_hex(color: &Color, _wb: &Workbook) -> Option<String> {
    let raw = color.argb_str().to_uppercase();
    let con_tema = color
        .argb_with_theme(_wb.theme())
        .into_owned()
        .to_uppercase();
    let idx = color.theme_index() as usize;
    let es_tema = idx != 0 || (con_tema != raw && !con_tema.is_empty());
    if es_tema {
        if let Some(base) = PALETA.get(idx) {
            let tint = color.tint();
            let mut out = String::from("#");
            for i in (0..6).step_by(2) {
                let c = i32::from_str_radix(&base[i..i + 2], 16).ok()? as f64;
                let v = if tint > 0.0 {
                    (c + (255.0 - c) * tint).round_ties_even() as i32
                } else {
                    (c * (1.0 + tint)).round_ties_even() as i32
                };
                out.push_str(&format!("{:02X}", v.clamp(0, 255)));
            }
            return Some(out);
        }
        // Fuera de la paleta conocida: usar lo que resuelva umya.
        let s = con_tema.trim_start_matches('#');
        if s.len() == 8 && s != "00000000" {
            return Some(format!("#{}", &s[2..]));
        }
        return None;
    }
    let s = raw.trim_start_matches('#');
    let rgb = match s.len() {
        8 => {
            if s == "00000000" || s == "FF000000" {
                return None;
            }
            &s[2..]
        }
        6 => {
            if s == "000000" {
                return None;
            }
            s
        }
        _ => return None,
    };
    Some(format!("#{rgb}"))
}

fn texto_celda(ws: &Worksheet, fila: u32, col: u32, cell: &Cell) -> String {
    if !cell.is_formula() {
        if let CellRawValue::Numeric(n) = cell.raw_value() {
            if es_formato_fecha(cell) {
                let d = serial_a_fecha(*n);
                return format!(
                    "{} {} {}",
                    DIAS_LARGOS[indice_dia(d)],
                    d.day(),
                    MESES_CORTOS[d.month0() as usize]
                );
            }
            return if n.fract() == 0.0 {
                format!("{}", *n as i64)
            } else {
                n.to_string()
            };
        }
        return match cell.raw_value() {
            CellRawValue::Empty => String::new(),
            CellRawValue::Bool(b) => {
                if *b {
                    "True".into()
                } else {
                    "False".into()
                }
            }
            CellRawValue::String(s) => s.replace("\r\n", "\n").replace('\r', "\n"),
            CellRawValue::RichText(r) => r
                .text()
                .to_string()
                .replace("\r\n", "\n")
                .replace('\r', "\n"),
            CellRawValue::Lazy(s) => s.to_string(),
            CellRawValue::Error(e) => format!("{e}"),
            CellRawValue::Numeric(n) => n.to_string(),
        };
    }
    // Las únicas fórmulas visibles están en la fila 1 de ECO: día de la semana (+ FESTIVO).
    let formula = cell.formula().to_string();
    if let Some(abajo) = ws.cell((col, fila + 1)) {
        if !abajo.is_formula() {
            if let CellRawValue::Numeric(n) = abajo.raw_value() {
                if es_formato_fecha(abajo) {
                    let d = serial_a_fecha(*n);
                    let mut s = DIAS_LARGOS[indice_dia(d)].to_uppercase();
                    if formula.contains("FESTIVO") {
                        s.push_str(" · FESTIVO");
                    }
                    return s;
                }
            }
        }
    }
    String::new()
}

pub fn hoja_a_json(wb: &Workbook, ws: &Worksheet, col_ini: usize) -> Value {
    let max_row = ws.highest_row();
    let max_col = ws.highest_column();
    let mut tapadas: HashSet<(u32, u32)> = HashSet::new();
    for r in ws.merge_cells() {
        if let (Some(sr), Some(er), Some(sc), Some(ec)) = (
            r.coordinate_start_row().map(|x| x.num()),
            r.coordinate_end_row().map(|x| x.num()),
            r.coordinate_start_col().map(|x| x.num()),
            r.coordinate_end_col().map(|x| x.num()),
        ) {
            for rr in sr..=er {
                for cc in sc..=ec {
                    if rr != sr || cc != sc {
                        tapadas.insert((rr, cc));
                    }
                }
            }
        }
    }
    let mut filas: Vec<Value> = Vec::new();
    if max_col as usize >= col_ini {
        for r in 1..=max_row {
            let mut fila: Vec<Value> = Vec::new();
            for c in (col_ini as u32)..=max_col {
                if tapadas.contains(&(r, c)) {
                    fila.push(json!({"texto": "", "fondo": Value::Null, "negrita": false, "color": Value::Null}));
                    continue;
                }
                let cell = match ws.cell((c, r)) {
                    Some(x) => x,
                    None => {
                        fila.push(json!({"texto": "", "fondo": Value::Null, "negrita": false, "color": Value::Null}));
                        continue;
                    }
                };
                let texto = texto_celda(ws, r, c, cell);
                let style = cell.style();
                let fondo = style
                    .fill()
                    .and_then(|f| f.pattern_fill())
                    .filter(|pf| matches!(pf.pattern_type(), PatternValues::Solid))
                    .and_then(|pf| pf.foreground_color())
                    .and_then(|co| color_hex(co, wb));
                let (negrita, color) = match style.font() {
                    Some(f) => (f.bold(), color_hex(f.color(), wb)),
                    None => (false, None),
                };
                fila.push(json!({
                    "texto": texto,
                    "fondo": fondo,
                    "negrita": negrita,
                    "color": color,
                }));
            }
            filas.push(Value::Array(fila));
        }
    }
    let mut fusiones: Vec<Value> = Vec::new();
    for r in ws.merge_cells() {
        let (sr, er, sc, ec) = match (
            r.coordinate_start_row().map(|x| x.num()),
            r.coordinate_end_row().map(|x| x.num()),
            r.coordinate_start_col().map(|x| x.num()),
            r.coordinate_end_col().map(|x| x.num()),
        ) {
            (Some(a), Some(b), Some(c), Some(d)) => (a, b, c, d),
            _ => continue,
        };
        if sc as usize >= col_ini {
            fusiones.push(json!([
                sr - 1,
                sc as usize - col_ini,
                er - sr + 1,
                ec - sc + 1
            ]));
        }
    }
    json!({"filas": filas, "fusiones": fusiones})
}

pub fn previa(wb: &Workbook) -> Vec<Value> {
    let mut out = Vec::new();
    for (hoja, titulo) in PESTANAS_PREVIA {
        if let Ok(ws) = wb.sheet_by_name(hoja) {
            let col_ini = if *hoja == "Cambios" { 1 } else { 3 };
            let mut obj = hoja_a_json(wb, ws, col_ini);
            if let Value::Object(map) = &mut obj {
                map.insert("hoja".into(), json!(hoja));
                map.insert("titulo".into(), json!(titulo));
            }
            out.push(obj);
        }
    }
    out
}
