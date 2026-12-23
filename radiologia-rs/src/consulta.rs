use std::collections::BTreeMap;
use std::io::Cursor;

use chrono::NaiveDate;
use serde_json::{json, Value};
use umya_spreadsheet::Workbook;

use crate::analisis::{
    agenda_por_medico, alertas, comparar_libros, equidad, resumen_semana, revisar_cuadro,
    texto_agenda, Evento,
};
use crate::mensual::{ErrorPlanilla, LibroMensual};
use crate::semana::{construir, ResumenLibro};
use crate::tiempo::fecha_corta;

pub struct Calculo {
    pub wb: Workbook,
    pub resumen: ResumenLibro,
    pub datos: crate::mensual::DatosSemana,
    pub previa_nombre: Option<String>,
    pub cambios: Option<Vec<String>>,
}

pub fn cargar_wb(bytes: &[u8]) -> Result<Workbook, ErrorPlanilla> {
    umya_spreadsheet::reader::xlsx::read_reader(Cursor::new(bytes.to_vec()), true).map_err(|e| {
        ErrorPlanilla(format!(
            "No se pudo leer una versión guardada del libro: {e}"
        ))
    })
}

pub fn calcular(
    libro: &LibroMensual,
    lunes: NaiveDate,
    version_anterior: Option<(&str, &[u8])>,
) -> Result<Calculo, ErrorPlanilla> {
    let (mut wb, resumen, datos) = construir(libro, lunes)?;
    let mut cambios = None;
    let mut previa_nombre = None;
    if let Some((nombre, bytes)) = version_anterior {
        let viejo = cargar_wb(bytes)?;
        cambios = Some(comparar_libros(&viejo, &mut wb, lunes));
        previa_nombre = Some(nombre.to_string());
    }
    Ok(Calculo {
        wb,
        resumen,
        datos,
        previa_nombre,
        cambios,
    })
}

pub fn que_falta(tipo: &str) -> &'static str {
    match tipo {
        "disp" => "Disponibilidad sin asignar",
        "turno" => "Turno sin médico",
        "remoto" => "Remoto sin médico",
        _ => "",
    }
}

pub fn detalle_json(libro: &LibroMensual, lunes: NaiveDate, calc: &Calculo) -> Value {
    let alertas_sem = alertas(libro, lunes);
    let revision = revisar_cuadro(&calc.datos);
    let agendas = agenda_por_medico(&calc.datos);
    let equidad_sem = equidad(libro, Some(lunes));
    let control_val = if libro.nuevo {
        crate::control::control_semana(libro, lunes)
    } else {
        crate::control::control_vacio()
    };
    let mut resumen = resumen_semana(
        lunes,
        &calc.datos,
        &calc.resumen,
        &alertas_sem,
        &revision,
        agendas.len(),
        calc.previa_nombre.as_deref(),
        calc.cambios.as_ref().map(|c| c.len()),
        if libro.nuevo {
            Some(&control_val)
        } else {
            None
        },
    );
    if let Value::Object(map) = &mut resumen {
        map.insert(
            "festivos".into(),
            json!(calc
                .resumen
                .festivos
                .iter()
                .map(|d| d.format("%Y-%m-%d").to_string())
                .collect::<Vec<_>>()),
        );
    }
    let revision_json: Vec<Value> = revision
        .iter()
        .map(|(f, m, t)| {
            json!({
                "fecha": f.map(|x| x.format("%Y-%m-%d").to_string()),
                "corta": f.map(fecha_corta).unwrap_or_else(|| "Toda la semana".to_string()),
                "medico": m,
                "problema": t,
            })
        })
        .collect();
    let descanso_json: Vec<Value> = alertas_sem
        .iter()
        .map(|(f, m, t)| {
            json!({
                "fecha": f.format("%Y-%m-%d").to_string(),
                "corta": fecha_corta(*f),
                "medico": m,
                "regla": t,
            })
        })
        .collect();
    let pendientes_json: Vec<Value> = calc
        .resumen
        .pendientes
        .iter()
        .map(|p| {
            json!({
                "fecha": p.fecha.format("%Y-%m-%d").to_string(),
                "corta": fecha_corta(p.fecha),
                "servicio": crate::catalogo::servicio(&p.servicio),
                "franja": p.franja,
                "que": que_falta(&p.tipo),
            })
        })
        .collect();
    let agendas_json: BTreeMap<String, String> = agendas
        .iter()
        .map(|(n, ev)| (n.clone(), texto_agenda(n, ev, lunes)))
        .collect();
    json!({
        "resumen": resumen,
        "alertas": {
            "revision": revision_json,
            "descanso": descanso_json,
            "pendientes": pendientes_json,
        },
        "equidad": equidad_sem,
        "agendas": agendas_json,
        "cambios": {
            "version_anterior": calc.previa_nombre,
            "lista": calc.cambios.clone().unwrap_or_default(),
        },
        "control": control_val,
    })
}

pub fn agendas_por_nombre(calc: &Calculo) -> BTreeMap<String, Vec<Evento>> {
    agenda_por_medico(&calc.datos)
}
