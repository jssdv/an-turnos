use std::collections::{BTreeMap, BTreeSet};
use std::io::Cursor;

use chrono::{Datelike, Duration, NaiveDate};
use umya_spreadsheet::{
    DataValidation, DataValidationValues, Range, SequenceOfReferences, Style, Workbook, Worksheet,
};

use crate::catalogo::{fila_cj, fila_eco, HOJAS_LECTURA, PESTANAS_PREVIA};
use crate::mensual::{filas_servicio, leer_mensual, DatosSemana, ErrorPlanilla, LibroMensual};
use crate::tiempo::{nombre_semana, serial_excel, MESES};

pub const PLANTILLA: &[u8] = include_bytes!("../../an/radiologia/plantilla_semana.xlsx");

#[derive(Clone, Debug)]
pub struct Pendiente {
    pub fecha: NaiveDate,
    pub franja: String,
    pub servicio: String,
    pub tipo: String,
}

#[derive(Clone, Debug)]
pub struct ResumenLibro {
    pub festivos: Vec<NaiveDate>,
    pub desconocidos: Vec<String>,
    pub pendientes: Vec<Pendiente>,
}

pub fn cargar_plantilla() -> Result<Workbook, ErrorPlanilla> {
    umya_spreadsheet::reader::xlsx::read_reader(Cursor::new(PLANTILLA), true)
        .map_err(|e| ErrorPlanilla(format!("No se pudo abrir la plantilla semanal: {e}")))
}

pub fn construir(
    libro: &LibroMensual,
    lunes: NaiveDate,
) -> Result<(Workbook, ResumenLibro, DatosSemana), ErrorPlanilla> {
    let datos = leer_mensual(libro, lunes)?;
    let mut wb = cargar_plantilla()?;
    {
        let ws = wb
            .sheet_by_name_mut("Ecografía - ECO")
            .map_err(|e| ErrorPlanilla(format!("La plantilla no tiene la hoja de ECO: {e}")))?;
        escribir_eco(ws, &datos, lunes);
    }
    let mut pendientes: Vec<Pendiente> = Vec::new();
    for h in HOJAS_LECTURA {
        let ws = wb.sheet_by_name_mut(h.hoja).map_err(|e| {
            ErrorPlanilla(format!("La plantilla no tiene la hoja '{}': {e}", h.hoja))
        })?;
        pendientes.extend(escribir_lectura(ws, &datos, lunes, h.paneles, h.esp));
    }
    limpiar_manuales(&mut wb);
    pendientes.sort_by(|a, b| {
        (a.fecha, &a.franja, &a.servicio, &a.tipo).cmp(&(b.fecha, &b.franja, &b.servicio, &b.tipo))
    });
    let resumen = ResumenLibro {
        festivos: datos
            .dias
            .iter()
            .zip(datos.festivos.iter())
            .filter(|(_, f)| **f)
            .map(|(d, _)| *d)
            .collect(),
        desconocidos: datos.desconocidos.clone(),
        pendientes,
    };
    Ok((wb, resumen, datos))
}

pub fn a_bytes(wb: &Workbook) -> Result<Vec<u8>, ErrorPlanilla> {
    let mut buf = Vec::new();
    umya_spreadsheet::writer::xlsx::write_writer(wb, &mut buf)
        .map_err(|e| ErrorPlanilla(format!("No se pudo escribir el libro semanal: {e}")))?;
    Ok(buf)
}

pub fn col_letra(col: usize) -> String {
    let mut n = col as u32;
    let mut s = String::new();
    while n > 0 {
        let r = (n - 1) % 26;
        s.insert(0, (b'A' + r as u8) as char);
        n = (n - 1) / 26;
    }
    s
}

fn poner_texto(ws: &mut Worksheet, fila: u32, col: u32, valor: &str) {
    ws.cell_mut((col, fila)).set_value_string(valor);
}

fn poner_opcional(ws: &mut Worksheet, fila: u32, col: u32, valor: Option<&str>) {
    match valor {
        Some(v) => poner_texto(ws, fila, col, v),
        None => {
            ws.cell_mut((col, fila)).set_blank();
        }
    }
}

fn aplicar_estilo(ws: &mut Worksheet, fila: u32, col: u32, estilo: &Style) {
    ws.cell_mut((col, fila)).set_style(estilo.clone());
}

fn escribir_eco(ws: &mut Worksheet, datos: &DatosSemana, lunes: NaiveDate) {
    // umya: la tupla de coordenada es (columna, fila).
    let blanco = ws.style((7u32, 7u32)).clone();
    let gris = ws.style((6u32, 7u32)).clone();
    let mut filas_nombres: BTreeSet<usize> = BTreeSet::new();
    for r in [
        3usize, 4, 5, 7, 8, 9, 10, 11, 12, 13, 14, 18, 19, 20, 21, 23, 24, 26, 27, 28, 29, 30, 31,
    ] {
        filas_nombres.insert(r);
    }
    // Las filas de nombres son las mismas que usa la cuadrícula (ECO + CJ).
    let _ = &filas_nombres;
    if datos.nuevo {
        ws.cell_mut("C1")
            .set_value_string(format!("{} - ECOGRAFIA", MESES[lunes.month0() as usize]));
        for (celda, texto) in [
            ("E3", "7:00 am - 1:00 pm"),
            ("E4", "1:00 pm - 7:00 pm"),
            ("E5", "7:00 pm - 7:00 am"),
            ("E7", "7:00 am - 12:00 pm"),
            ("E8", "2:00 pm - 7:00 pm"),
            ("E9", "7:00 am - 12:00 pm"),
            ("E10", "2:00 pm - 7:00 pm"),
            ("E11", "7:00 am - 12:00 pm"),
            ("E12", "2:00 pm - 7:00 pm"),
            ("E13", "7:00 am - 12:00 pm"),
            ("E14", "2:00 pm - 7:00 pm"),
            ("E18", "7:00 am - 12:00 pm"),
            ("E19", "2:00 pm - 7:00 pm"),
            ("E20", "7:00 am - 12:00 pm"),
            ("E21", "2:00 pm - 7:00 pm"),
            ("E23", "7:00 am - 1:00 pm"),
            ("E24", "2:00 pm - 5:00 pm"),
            ("E26", "7:00 am - 12:00 pm"),
            ("E29", "7:00 am - 12:00 pm"),
            ("E31", "2:00 pm - 5:00 pm"),
        ] {
            ws.cell_mut(celda).set_value_string(texto);
        }
    }
    for r in 3..=34u32 {
        for c in 6..=12u32 {
            ws.cell_mut((c, r)).set_blank();
        }
    }
    let maxr = ws.highest_row();
    for r in 1..=maxr {
        ws.cell_mut((2u32, r)).set_blank();
    }
    let nombres: Vec<String> = datos.nombres_esp.keys().cloned().collect();
    for (k, n) in nombres.iter().enumerate() {
        poner_texto(ws, k as u32 + 1, 2, n);
    }
    ws.cell_mut("F2").set_value_number(serial_excel(lunes));
    for d in 0..7usize {
        let col = (6 + d) as u32;
        let letra = col_letra(col as usize);
        let formula = if datos.festivos[d] {
            format!("TEXT({letra}2,\"dddd\")&\" FESTIVO\"")
        } else {
            format!("+{letra}2")
        };
        ws.cell_mut((col, 1u32)).set_formula(formula);
        let mut celdas: BTreeMap<usize, Vec<String>> = BTreeMap::new();
        for t in &datos.turnos[d + 1] {
            let fila = if t.servicio == "CJ1" || t.servicio == "CJ2" {
                fila_cj(datos.nuevo, &t.servicio, t.inicio, t.fin)
            } else {
                fila_eco(datos.nuevo, &t.servicio, t.inicio)
            };
            if let Some(f) = fila {
                celdas.entry(f).or_default().push(t.nombre.clone());
            }
        }
        if let Some(p) = datos.disp[d + 1].get("PROCED") {
            celdas.insert(16, vec![p.clone()]);
        }
        for (fila, ns) in celdas {
            let mut unicos: Vec<String> = Vec::new();
            for n in ns {
                if !unicos.contains(&n) {
                    unicos.push(n);
                }
            }
            poner_texto(ws, fila as u32, col, &unicos.join(" / "));
        }
        for &fila in &filas_nombres {
            let tiene = ws
                .cell((col, fila as u32))
                .map(|c| !c.value().is_empty())
                .unwrap_or(false);
            let estilo = if tiene { &blanco } else { &gris };
            aplicar_estilo(ws, fila as u32, col, estilo);
        }
    }
}

fn limpiar_manuales(wb: &mut Workbook) {
    if let Ok(vac) = wb.sheet_by_name_mut("VACACIONES") {
        let maxr = vac.highest_row();
        for r in 3..=maxr {
            for c in 2..=4u32 {
                vac.cell_mut((c, r)).set_blank();
            }
        }
    }
    if let Ok(est) = wb.sheet_by_name_mut("Asignación de estudios") {
        for r in [6u32, 7, 8, 9, 14, 15, 19, 20, 24, 25] {
            for c in 4..=7u32 {
                est.cell_mut((c, r)).set_blank();
            }
        }
        est.cell_mut("B14").set_blank();
    }
}

#[derive(Clone)]
struct Estilos {
    fecha: Style,
    turno: [Style; 3],
    disp: [Style; 3],
    remoto: Style,
}

fn estilos(
    ws: &Worksheet,
    col: u32,
    fila_turno: u32,
    fila_disp: u32,
    celda_remoto: &str,
) -> Estilos {
    let s = |fila: u32, dc: u32| ws.style((col + dc, fila)).clone();
    Estilos {
        fecha: s(5, 0),
        turno: [s(fila_turno, 0), s(fila_turno, 1), s(fila_turno, 2)],
        disp: [s(fila_disp, 0), s(fila_disp, 1), s(fila_disp, 2)],
        remoto: ws.style(celda_remoto).clone(),
    }
}

fn escribir_lectura(
    ws: &mut Worksheet,
    datos: &DatosSemana,
    lunes: NaiveDate,
    paneles: &[crate::catalogo::Panel],
    esp: &[&str],
) -> Vec<Pendiente> {
    let est: BTreeMap<u32, Estilos> = paneles
        .iter()
        .map(|p| {
            (
                p.col as u32,
                estilos(
                    ws,
                    p.col as u32,
                    p.fila_turno as u32,
                    p.fila_disp as u32,
                    p.celda_remoto,
                ),
            )
        })
        .collect();
    // Descombinar solo las filas >= 4; las cabeceras de la plantilla se conservan.
    ws.merge_cells_mut()
        .retain(|r| r.coordinate_start_row().map(|x| x.num()).unwrap_or(0) < 4);
    let maxr = ws.highest_row();
    if maxr >= 4 {
        ws.remove_row(4, maxr);
    }
    for r in 1..=3u32 {
        ws.cell_mut((1u32, r)).set_blank();
    }
    let mut nombres: Vec<String> = datos
        .nombres_esp
        .iter()
        .filter(|(_, e)| e.iter().any(|x| esp.contains(&x.as_str())))
        .map(|(n, _)| n.clone())
        .collect();
    nombres.sort();
    for (k, n) in nombres.iter().enumerate() {
        poner_texto(ws, k as u32 + 1, 1, n);
    }
    let mut fila: u32 = 5;
    let mut celdas_nombre: Vec<String> = Vec::new();
    let mut pendientes: Vec<Pendiente> = Vec::new();
    for d in 0..7usize {
        let bloques: Vec<(
            usize,
            Vec<(String, Option<String>, Option<String>, &'static str)>,
        )> = paneles
            .iter()
            .map(|p| (p.col, filas_servicio(datos, p.srv, d)))
            .collect();
        for (col, filas) in &bloques {
            let colu = *col as u32;
            let fecha = lunes + Duration::days(d as i64);
            ws.cell_mut((colu, fila))
                .set_value_number(serial_excel(fecha));
            aplicar_estilo(ws, fila, colu, &est[&colu].fecha);
            ws.add_merge_cells(format!(
                "{}{}:{}{}",
                col_letra(*col),
                fila,
                col_letra(col + 2),
                fila
            ));
            for (k, (fr, nombre, etiqueta, tipo)) in filas.iter().enumerate() {
                let row = fila + 1 + k as u32;
                let base = if *tipo == "disp" {
                    &est[&colu].disp
                } else {
                    &est[&colu].turno
                };
                let valores: [Option<&str>; 3] =
                    [Some(fr.as_str()), nombre.as_deref(), etiqueta.as_deref()];
                for (j, valor) in valores.iter().enumerate() {
                    poner_opcional(ws, row, colu + j as u32, *valor);
                    aplicar_estilo(ws, row, colu + j as u32, &base[j]);
                }
                if *tipo == "remoto" {
                    aplicar_estilo(ws, row, colu + 2, &est[&colu].remoto);
                }
                let coord = format!("{}{}", col_letra(col + 1), row);
                celdas_nombre.push(coord);
                if nombre.is_none() {
                    let srv = paneles
                        .iter()
                        .find(|p| p.col == *col)
                        .map(|p| p.srv)
                        .unwrap_or("");
                    pendientes.push(Pendiente {
                        fecha,
                        franja: fr.clone(),
                        servicio: srv.to_string(),
                        tipo: if *tipo == "disp" {
                            "disp".into()
                        } else {
                            tipo.to_string()
                        },
                    });
                }
            }
        }
        let maxlen = bloques.iter().map(|(_, f)| f.len()).max().unwrap_or(0);
        fila += 1 + maxlen as u32 + 1;
    }
    // Validación de nombres: una lista con los nombres de la columna A.
    let formula = format!("$A$1:$A${}", nombres.len().max(1));
    let mut dv = DataValidation::default();
    dv.set_type(DataValidationValues::List);
    dv.set_allow_blank(true);
    dv.set_formula1(formula);
    let mut sq = SequenceOfReferences::default();
    for c in &celdas_nombre {
        let mut r = Range::default();
        r.set_range(c.clone());
        sq.add_range_collection(r);
    }
    dv.set_sequence_of_references(sq);
    ws.remove_data_validations();
    let mut dvs = umya_spreadsheet::DataValidations::default();
    dvs.add_data_validation_list(dv);
    ws.set_data_validations(dvs);
    pendientes
}

/// Nombres de las pestañas que se muestran en la vista previa, en el orden de la app.
pub fn pestanas_previa() -> &'static [(&'static str, &'static str)] {
    PESTANAS_PREVIA
}

pub fn etiqueta_semana(lunes: NaiveDate) -> String {
    nombre_semana(lunes)
}
