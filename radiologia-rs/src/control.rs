//! Controles del propio cuadro mensual: totales, reglas de prueba, Chequeo y recuentos.
use std::collections::{BTreeMap, BTreeSet};

use chrono::{Duration, NaiveDate};
use serde_json::{json, Value};

use crate::analisis::filas_medicos;
use crate::catalogo::{AvisoCatalogo, CatalogoLibro};
use crate::mensual::{fechas_de_hoja, horas_codigo, Hoja, LibroMensual};

fn cifra(v: Option<f64>) -> Value {
    match v {
        None => Value::Null,
        Some(x) if x.fract() == 0.0 => json!(x as i64),
        Some(x) => json!((x * 10000.0).round() / 10000.0),
    }
}

fn num(ws: &Hoja, r: usize, c: Option<usize>) -> Option<f64> {
    c.and_then(|c| ws.valor(r, c).numero())
}

fn cabeceras(ws: &Hoja) -> BTreeMap<String, usize> {
    let mut cab = BTreeMap::new();
    for r in [2usize, 3usize] {
        for c in 1..=ws.max_col() {
            if let Some(v) = ws.valor(r, c).texto() {
                if !v.trim().is_empty() {
                    cab.insert(v.trim().to_string(), c);
                }
            }
        }
    }
    cab
}

#[derive(Clone, Debug, Default)]
pub struct Pruebas {
    pub titulo: String,
    pub ojos: Vec<(NaiveDate, String)>,
    pub ok: usize,
}

/// Tablas `prueba turg/nurg/CCC` del final de Cambios.
pub fn leer_pruebas(libro: &LibroMensual) -> BTreeMap<String, Pruebas> {
    let ws = &libro.cambios;
    let fechas = fechas_de_hoja(ws);
    let mut tablas: BTreeMap<String, Pruebas> = BTreeMap::new();
    for r in 1..=ws.max_fila() {
        let Some(tit) = ws.valor(r, 5).texto() else {
            continue;
        };
        let low = tit.trim().to_lowercase();
        if !low.starts_with("prueba ") {
            continue;
        }
        let regla = low[7..].trim().to_string();
        let mut ojos: Vec<(NaiveDate, String)> = Vec::new();
        let mut ok = 0usize;
        let mut rr = r + 1;
        while rr <= ws.max_fila() {
            let Some(nombre) = ws.valor(rr, 5).texto() else {
                break;
            };
            if nombre.trim().is_empty() || nombre.trim().to_lowercase().starts_with("prueba ") {
                break;
            }
            for (f, c) in &fechas {
                if let Some(v) = ws.valor(rr, *c).texto() {
                    match v.trim().to_uppercase().as_str() {
                        "OJO" => ojos.push((*f, nombre.trim().to_string())),
                        "OK" => ok += 1,
                        _ => {}
                    }
                }
            }
            rr += 1;
        }
        let e = tablas.entry(regla).or_insert_with(|| Pruebas {
            titulo: tit.trim().to_string(),
            ..Default::default()
        });
        e.ojos.extend(ojos);
        e.ok += ok;
    }
    tablas
}

/// Calcula las reglas del formato nuevo desde el cuadro y Nom-Hrs.
pub fn evaluar_reglas(libro: &LibroMensual) -> Vec<(String, NaiveDate, String)> {
    let ws = &libro.cambios;
    let fechas = fechas_de_hoja(ws);
    let horas = horas_codigo(libro);
    let mut out = Vec::new();
    for (nombre, r) in filas_medicos(libro) {
        let cod = |f: NaiveDate| -> String {
            fechas
                .get(&f)
                .and_then(|c| ws.valor(r, *c).texto())
                .map(|s| s.trim().to_string())
                .unwrap_or_default()
        };
        for f in fechas.keys().copied() {
            let hoy = cod(f);
            let man = cod(f + Duration::days(1));
            if matches!(hoy.as_str(), "ZURG" | "TURG/ZURG")
                && (man.starts_with('M') || man.starts_with('C'))
            {
                out.push(("turg".to_string(), f, nombre.clone()));
            }
            if hoy == "NURG" && fechas.contains_key(&(f + Duration::days(1))) && man != "LP" {
                out.push(("nurg".to_string(), f, nombre.clone()));
            }
            if fechas.contains_key(&(f + Duration::days(2))) {
                let suma: f64 = (0..3)
                    .map(|i| {
                        horas
                            .get(&cod(f + Duration::days(i)))
                            .copied()
                            .unwrap_or(0.0)
                    })
                    .sum();
                if suma >= 33.0 {
                    out.push(("ccc".to_string(), f, nombre.clone()));
                }
            }
        }
    }
    out
}

fn mensaje_regla(regla: &str) -> &'static str {
    match regla {
        "turg" => "Regla del libro (prueba turg): cenizo seguido de mañana/temprano",
        "nurg" => "Regla del libro (prueba nurg): NURG sin LP al día siguiente",
        "ccc" => "Regla del libro (prueba CCC): 33 horas o más en 3 días",
        _ => "Regla del libro",
    }
}

pub fn alertas_nuevas(libro: &LibroMensual, lunes: NaiveDate) -> Vec<(NaiveDate, String, String)> {
    let fin = lunes + Duration::days(6);
    let pruebas = leer_pruebas(libro);
    let mut out: Vec<(NaiveDate, String, String)> = Vec::new();
    if ["turg", "nurg", "ccc"]
        .iter()
        .any(|k| pruebas.contains_key(*k))
    {
        for regla in ["turg", "nurg", "ccc"] {
            if let Some(t) = pruebas.get(regla) {
                for (f, nombre) in &t.ojos {
                    if *f >= lunes && *f <= fin {
                        out.push((*f, nombre.clone(), mensaje_regla(regla).to_string()));
                    }
                }
            }
        }
    } else {
        for (regla, f, nombre) in evaluar_reglas(libro) {
            if f >= lunes && f <= fin {
                out.push((f, nombre, mensaje_regla(&regla).to_string()));
            }
        }
    }
    out.sort();
    out
}

fn conteos(
    ws: &Hoja,
    r: usize,
    lunes_list: &[NaiveDate],
    cols: &[(NaiveDate, usize)],
    fechas: &BTreeMap<NaiveDate, usize>,
) -> BTreeMap<&'static str, f64> {
    let mut cnt: BTreeMap<&'static str, f64> = BTreeMap::new();
    for k in ["NC", "Z", "M", "T", "URG", "FDS", "D", "Fes"] {
        cnt.insert(k, 0.0);
    }
    for (_, c) in cols {
        let Some(v) = ws.valor(r, *c).texto() else {
            continue;
        };
        let cod = v.trim().to_uppercase();
        if cod.is_empty() {
            continue;
        }
        if cod == "NURG" {
            *cnt.get_mut("NC").unwrap() += 1.0;
        }
        if cod.ends_with("ZURG") {
            *cnt.get_mut("Z").unwrap() += 1.0;
        }
        if cod == "MURG" || cod == "CURG" {
            *cnt.get_mut("M").unwrap() += 1.0;
        }
        if cod == "TURG" || cod == "CURG" {
            *cnt.get_mut("T").unwrap() += 1.0;
        }
        if cod.ends_with("URG") {
            *cnt.get_mut("URG").unwrap() += 1.0;
        }
        let cab = ws.valor(2, *c).texto().unwrap_or("").trim().to_string();
        let excluido = matches!(cod.as_str(), "L" | "VAC" | "INC" | "LR" | "LNR");
        if cab == "D" && !excluido {
            *cnt.get_mut("D").unwrap() += 1.0;
        }
        if cab.ends_with('F') && !excluido {
            *cnt.get_mut("Fes").unwrap() += 1.0;
        }
    }
    for l in lunes_list {
        let csab = fechas.get(&(*l + Duration::days(5)));
        let cdom = fechas.get(&(*l + Duration::days(6)));
        if let (Some(csab), Some(cdom)) = (csab, cdom) {
            let a = ws.valor(r, *csab).texto().map(str::trim);
            let b = ws.valor(r, *cdom).texto().map(str::trim);
            if a == Some("L") && b == Some("L") {
                *cnt.get_mut("FDS").unwrap() += 1.0;
            }
        }
    }
    cnt
}

/// Diferencias entre las columnas calculadas del libro y nuestro cálculo.
pub fn control_totales(libro: &LibroMensual, catalogo: &CatalogoLibro) -> Vec<Value> {
    let ws = &libro.cambios;
    let horas = &catalogo.horas_lab;
    let fechas = fechas_de_hoja(ws);
    let lunes_list = crate::mensual::lunes_disponibles(libro);
    let filas = filas_medicos(libro);
    let cab = cabeceras(ws);
    let mut out: Vec<Value> = Vec::new();
    let mut semanas_completas: BTreeSet<NaiveDate> = BTreeSet::new();
    for l in &lunes_list {
        for k in 0..7 {
            semanas_completas.insert(*l + Duration::days(k));
        }
    }
    let columnas_semanas: Vec<(NaiveDate, usize)> = fechas
        .iter()
        .filter(|(f, _)| semanas_completas.contains(f))
        .map(|(f, c)| (*f, *c))
        .collect();
    let dif = |medico: &str, campo: &str, libro_v: Option<f64>, calc: Option<f64>| -> Value {
        json!({"medico": medico, "campo": campo, "libro": cifra(libro_v), "calculado": cifra(calc)})
    };
    for (nombre, r) in &filas {
        let total = num(ws, *r, cab.get("TOTAL").copied());
        let hay_h = lunes_list.iter().any(|l| {
            fechas
                .get(&(*l + Duration::days(6)))
                .map(|c| num(ws, *r, Some(c + 1)).is_some())
                .unwrap_or(false)
        });
        if total.is_none() && !hay_h {
            out.push(json!({
                "medico": nombre, "campo": "TOTALES", "libro": Value::Null, "calculado": Value::Null,
                "sin_valor": true,
                "mensaje": "El libro no trae totales calculados para este médico; revisa si faltan fórmulas o si hay que guardar desde Excel."
            }));
            continue;
        }
        for l in &lunes_list {
            let Some(cdom) = fechas.get(&(*l + Duration::days(6))) else {
                continue;
            };
            let c_h = cdom + 1;
            let es_h = ws
                .valor(2, c_h)
                .texto()
                .map(|x| x.trim() == "H")
                .unwrap_or(false)
                || ws
                    .valor(3, c_h)
                    .texto()
                    .map(|x| x.trim() == "H")
                    .unwrap_or(false);
            let libro_h = if es_h { num(ws, *r, Some(c_h)) } else { None };
            let mut calc_h = 0.0;
            for k in 0..7 {
                let f = *l + Duration::days(k);
                if let Some(v) = fechas.get(&f).and_then(|c| ws.valor(*r, *c).texto()) {
                    calc_h += horas.get(v.trim()).copied().unwrap_or(0.0);
                }
            }
            if let Some(lh) = libro_h {
                if (lh - calc_h).abs() > 0.01 {
                    out.push(dif(
                        nombre,
                        &format!("H {}", l.format("%Y-%m-%d")),
                        Some(lh),
                        Some(calc_h),
                    ));
                }
            }
        }
        let mut calc_mes = 0.0;
        for (_, c) in &columnas_semanas {
            if let Some(v) = ws.valor(*r, *c).texto() {
                calc_mes += horas.get(v.trim()).copied().unwrap_or(0.0);
            }
        }
        if let Some(t) = total {
            if (t - calc_mes).abs() > 0.01 {
                out.push(dif(nombre, "TOTAL", Some(t), Some(calc_mes)));
            }
        }
        let realizar = num(ws, *r, cab.get("REALIZAR").copied());
        let pnte = num(ws, *r, cab.get("PNTE").copied());
        let pte_ant = num(ws, *r, cab.get("PTE ANT.").copied()).unwrap_or(0.0);
        let de_horas = num(ws, *r, cab.get("DE HORAS").copied());
        let dic = num(ws, *r, cab.get("DIC").copied()).unwrap_or(0.0);
        let final_v = num(ws, *r, cab.get("FINAL").copied());
        if let (Some(rv), Some(tv), Some(pv)) = (realizar, total, pnte) {
            if (pv - (rv - tv)).abs() > 0.01 {
                out.push(dif(nombre, "PNTE", Some(pv), Some(rv - tv)));
            }
        }
        if let (Some(pv), Some(dv)) = (pnte, de_horas) {
            if (dv - (pv + pte_ant)).abs() > 0.01 {
                out.push(dif(nombre, "DE HORAS", Some(dv), Some(pv + pte_ant)));
            }
        }
        if let (Some(dv), Some(fv)) = (de_horas, final_v) {
            if (fv - (dv + dic)).abs() > 0.01 {
                out.push(dif(nombre, "FINAL", Some(fv), Some(dv + dic)));
            }
        }
        let cnt = conteos(ws, *r, &lunes_list, &columnas_semanas, &fechas);
        for campo in ["NC", "Z", "M", "T", "URG", "FDS", "D", "Fes"] {
            if let Some(lv) = num(ws, *r, cab.get(campo).copied()) {
                let cv = cnt.get(campo).copied().unwrap_or(0.0);
                if (lv - cv).abs() > 0.01 {
                    out.push(dif(nombre, campo, Some(lv), Some(cv)));
                }
            }
        }
    }
    out
}

pub fn leer_chequeo(libro: &LibroMensual, lunes: NaiveDate) -> Value {
    let Some(ws) = &libro.chequeo else {
        return Value::Null;
    };
    let mut cols: BTreeMap<NaiveDate, usize> = BTreeMap::new();
    for c in 2..=ws.max_col() {
        if let Some(d) = ws.valor(2, c).fecha() {
            if d >= lunes && d <= lunes + Duration::days(6) {
                cols.insert(d, c);
            }
        }
    }
    let mut filas = Vec::new();
    for r in 3..=ws.max_fila() {
        let Some(cod) = ws.valor(r, 1).texto() else {
            continue;
        };
        let cod = cod.trim();
        if cod.is_empty() || cod.to_uppercase().starts_with("CHEQUEO") {
            continue;
        }
        let mut marcas = Vec::new();
        for (f, c) in &cols {
            if let Some(v) = ws.valor(r, *c).texto() {
                if !v.trim().is_empty() {
                    marcas.push(
                        json!({"fecha": f.format("%Y-%m-%d").to_string(), "marca": v.trim()}),
                    );
                }
            }
        }
        if !marcas.is_empty() {
            filas.push(json!({"codigo": cod, "marcas": marcas}));
        }
    }
    json!({"filas": filas})
}

pub fn leer_chequeo_cobertura(libro: &LibroMensual, lunes: NaiveDate) -> Vec<Value> {
    let ws = &libro.cambios;
    let fechas = fechas_de_hoja(ws);
    let cols: Vec<(NaiveDate, usize)> = fechas
        .iter()
        .filter(|(f, _)| **f >= lunes && **f <= lunes + Duration::days(6))
        .map(|(f, c)| (*f, *c))
        .collect();
    let mut out = Vec::new();
    let mut etiqueta = String::new();
    for r in 30..=ws.max_fila() {
        if let Some(v) = ws.valor(r, 5).texto() {
            if v.trim().to_lowercase().starts_with("prueba ") {
                break;
            }
            if !v.trim().is_empty() {
                etiqueta = v.trim().to_string();
            }
        }
        if etiqueta.is_empty() {
            continue;
        }
        if !cols.iter().any(|(_, c)| ws.valor(r, *c).numero().is_some()) {
            continue;
        }
        let valores: Vec<Value> = cols
            .iter()
            .map(|(_, c)| cifra(ws.valor(r, *c).numero()))
            .collect();
        if valores.iter().all(|v| v.is_null()) {
            continue;
        }
        out.push(json!({"fila": r, "etiqueta": etiqueta, "valores": valores}));
    }
    out
}

fn avisos_uso(libro: &LibroMensual, catalogo: &CatalogoLibro) -> Vec<AvisoCatalogo> {
    let fechas = fechas_de_hoja(&libro.cambios);
    let mut completas = BTreeSet::new();
    for l in crate::mensual::lunes_disponibles(libro) {
        for k in 0..7 {
            completas.insert(l + Duration::days(k));
        }
    }
    let mut usados = BTreeSet::new();
    for (_, r) in filas_medicos(libro) {
        for (f, c) in &fechas {
            if !completas.contains(f) {
                continue;
            }
            if let Some(v) = libro.cambios.valor(r, *c).texto() {
                for p in v.split('/') {
                    if !p.trim().is_empty() {
                        usados.insert(p.trim().to_string());
                    }
                }
            }
        }
    }
    let mut out = Vec::new();
    for p in usados {
        if crate::catalogo::ignorar(true).contains(p.as_str()) {
            continue;
        }
        if catalogo.codigos.contains_key(&p) && !catalogo.horas_lab.contains_key(&p) {
            out.push(AvisoCatalogo {
                codigo: p.clone(),
                tipo: "error".into(),
                mensaje: format!("{p} está en Horarios pero no tiene horas en Nom-Hrs."),
            });
        }
    }
    out
}

pub fn control_semana(libro: &LibroMensual, lunes: NaiveDate) -> Value {
    let datos = crate::mensual::leer_mensual(libro, lunes).unwrap_or_else(|_| {
        crate::mensual::DatosSemana {
            nuevo: true,
            turnos: vec![vec![]; 8],
            disp: vec![Default::default(); 8],
            disp_rangos: vec![Default::default(); 8],
            densito: vec![vec![]; 8],
            festivos: vec![false; 7],
            nombres_esp: Default::default(),
            desconocidos: vec![],
            desconocidos_detalle: Default::default(),
            dias: vec![],
            catalogo: Default::default(),
        }
    });
    let fin = lunes + Duration::days(6);
    let pruebas = leer_pruebas(libro);
    let mut reglas_libro: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for regla in ["turg", "nurg", "ccc"] {
        let mut arr = Vec::new();
        if let Some(t) = pruebas.get(regla) {
            for (f, nombre) in &t.ojos {
                if *f >= lunes && *f <= fin {
                    arr.push(json!({"fecha": f.format("%Y-%m-%d").to_string(), "medico": nombre}));
                }
            }
        }
        reglas_libro.insert(regla.to_string(), arr);
    }
    let calculadas: BTreeSet<(String, NaiveDate, String)> = evaluar_reglas(libro)
        .into_iter()
        .filter(|(_, f, _)| *f >= lunes && *f <= fin)
        .collect();
    let mut del_libro: BTreeSet<(String, NaiveDate, String)> = BTreeSet::new();
    for regla in ["turg", "nurg", "ccc"] {
        if let Some(t) = pruebas.get(regla) {
            for (f, nombre) in &t.ojos {
                if *f >= lunes && *f <= fin {
                    del_libro.insert((regla.to_string(), *f, nombre.clone()));
                }
            }
        }
    }
    let mut discrepancias = Vec::new();
    for (regla, f, nombre) in calculadas.union(&del_libro) {
        let en_libro = del_libro.contains(&(regla.clone(), *f, nombre.clone()));
        let en_calc = calculadas.contains(&(regla.clone(), *f, nombre.clone()));
        if en_libro != en_calc {
            discrepancias.push(json!({
                "fecha": f.format("%Y-%m-%d").to_string(), "medico": nombre, "regla": regla,
                "libro": if en_libro { "OJO" } else { "OK" },
                "calculado": if en_calc { "OJO" } else { "OK" },
            }));
        }
    }
    let mut avisos = datos.catalogo.avisos.clone();
    avisos.extend(avisos_uso(libro, &datos.catalogo));
    let catalogo_json = serde_json::to_value(&avisos).unwrap_or_else(|_| json!([]));
    let mut reglas_obj = serde_json::Map::new();
    for (k, v) in reglas_libro {
        reglas_obj.insert(k, Value::Array(v));
    }
    json!({
        "catalogo": catalogo_json,
        "totales": control_totales(libro, &datos.catalogo),
        "reglas_libro": Value::Object(reglas_obj),
        "discrepancias_reglas": discrepancias,
        "chequeo": leer_chequeo(libro, lunes),
        "chequeo_cobertura": leer_chequeo_cobertura(libro, lunes),
    })
}

pub fn control_vacio() -> Value {
    json!({
        "catalogo": [],
        "totales": [],
        "reglas_libro": {"turg": [], "nurg": [], "ccc": []},
        "discrepancias_reglas": [],
        "chequeo": Value::Null,
        "chequeo_cobertura": [],
    })
}
