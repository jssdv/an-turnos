use std::collections::{BTreeMap, BTreeSet};

use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, Timelike};
use serde::Serialize;
use serde_json::{json, Value};

use crate::catalogo::{servicio, COBERTURA};
use crate::mensual::{
    fechas_de_hoja, horas_codigo, leer_disponibilidades, DatosSemana, LibroMensual,
};
use crate::tiempo::{fecha_corta, hora, DIAS, MESES_LARGOS};
use umya_spreadsheet::{Cell, CellRawValue, Workbook};

fn ser_opt_num<S: serde::Serializer>(v: &Option<f64>, s: S) -> Result<S::Ok, S::Error> {
    match v {
        Some(x) if x.fract() == 0.0 => s.serialize_i64(*x as i64),
        Some(x) => s.serialize_f64(*x),
        None => s.serialize_none(),
    }
}

fn ser_num<S: serde::Serializer>(v: &f64, s: S) -> Result<S::Ok, S::Error> {
    if v.fract() == 0.0 {
        s.serialize_i64(*v as i64)
    } else {
        s.serialize_f64(*v)
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Equidad {
    pub medico: String,
    #[serde(serialize_with = "ser_opt_num")]
    pub semana: Option<f64>,
    #[serde(serialize_with = "ser_opt_num")]
    pub jornada: Option<f64>,
    #[serde(serialize_with = "ser_opt_num")]
    pub mes: Option<f64>,
    #[serde(serialize_with = "ser_opt_num")]
    pub meta: Option<f64>,
    #[serde(serialize_with = "ser_opt_num")]
    pub pendiente: Option<f64>,
    #[serde(serialize_with = "ser_opt_num")]
    pub noches: Option<f64>,
    #[serde(serialize_with = "ser_opt_num")]
    pub findes_libres: Option<f64>,
    #[serde(serialize_with = "ser_opt_num")]
    pub domingos: Option<f64>,
    #[serde(serialize_with = "ser_opt_num")]
    pub festivos: Option<f64>,
    #[serde(serialize_with = "ser_num")]
    pub disponibilidades: f64,
    #[serde(serialize_with = "ser_opt_num")]
    pub pte_ant: Option<f64>,
    #[serde(serialize_with = "ser_opt_num")]
    pub de_horas: Option<f64>,
    #[serde(serialize_with = "ser_opt_num")]
    pub dic: Option<f64>,
    #[serde(rename = "final", serialize_with = "ser_opt_num")]
    pub final_: Option<f64>,
    #[serde(serialize_with = "ser_opt_num")]
    pub z: Option<f64>,
    #[serde(serialize_with = "ser_opt_num")]
    pub m: Option<f64>,
    #[serde(serialize_with = "ser_opt_num")]
    pub t: Option<f64>,
    #[serde(serialize_with = "ser_opt_num")]
    pub urg: Option<f64>,
}

#[derive(Clone, Debug, Serialize)]
pub struct EquidadMesesFila {
    pub medico: String,
    pub meses: Vec<String>,
    #[serde(serialize_with = "ser_opt_num")]
    pub mes: Option<f64>,
    #[serde(serialize_with = "ser_opt_num")]
    pub meta: Option<f64>,
    #[serde(serialize_with = "ser_opt_num")]
    pub pendiente: Option<f64>,
    #[serde(serialize_with = "ser_opt_num")]
    pub noches: Option<f64>,
    #[serde(serialize_with = "ser_opt_num")]
    pub domingos: Option<f64>,
    #[serde(serialize_with = "ser_opt_num")]
    pub festivos: Option<f64>,
    #[serde(serialize_with = "ser_opt_num")]
    pub findes_libres: Option<f64>,
    #[serde(serialize_with = "ser_opt_num")]
    pub disponibilidades: Option<f64>,
    #[serde(serialize_with = "ser_opt_num")]
    pub pte_ant: Option<f64>,
    #[serde(serialize_with = "ser_opt_num")]
    pub de_horas: Option<f64>,
    #[serde(serialize_with = "ser_opt_num")]
    pub dic: Option<f64>,
    #[serde(rename = "final", serialize_with = "ser_opt_num")]
    pub final_: Option<f64>,
    #[serde(serialize_with = "ser_opt_num")]
    pub z: Option<f64>,
    #[serde(serialize_with = "ser_opt_num")]
    pub m: Option<f64>,
    #[serde(serialize_with = "ser_opt_num")]
    pub t: Option<f64>,
    #[serde(serialize_with = "ser_opt_num")]
    pub urg: Option<f64>,
}

#[derive(Clone, Debug)]
pub struct Evento {
    pub inicio: NaiveDateTime,
    pub fin: Option<NaiveDateTime>,
    pub descripcion: String,
}

/// [(nombre, fila principal)] en el orden del cuadro; en el formato nuevo la tabla termina
/// en la primera fila vacía. El orden importa para la tabla de equidad.
pub fn filas_medicos(libro: &LibroMensual) -> Vec<(String, usize)> {
    let ws = &libro.cambios;
    let mut filas: Vec<(String, usize)> = Vec::new();
    let mut vistos: BTreeSet<String> = BTreeSet::new();
    if libro.nuevo {
        for r in 4..=ws.max_fila() {
            let Some(n) = ws.valor(r, 5).texto() else {
                break;
            };
            if n.trim().is_empty() {
                break;
            }
            if vistos.insert(n.trim().to_string()) {
                filas.push((n.trim().to_string(), r));
            }
        }
        return filas;
    }
    for r in 4..=ws.max_fila() {
        let Some(n) = ws.valor(r, 5).texto() else {
            continue;
        };
        if n.starts_with("CONTINGENCIA") {
            break;
        }
        let n = n.trim();
        if !n.is_empty()
            && !ws
                .valor(r, 4)
                .texto()
                .map(|s| s.trim().eq_ignore_ascii_case("disp"))
                .unwrap_or(false)
        {
            if vistos.insert(n.to_string()) {
                filas.push((n.to_string(), r));
            }
        }
    }
    filas
}

fn empieza_mc(s: &str) -> bool {
    s.starts_with('M') || s.starts_with('C')
}

/// Reglas de descanso del mensual para la semana: [(fecha, médico, mensaje)].
pub fn alertas(libro: &LibroMensual, lunes: NaiveDate) -> Vec<(NaiveDate, String, String)> {
    if libro.nuevo {
        return crate::control::alertas_nuevas(libro, lunes);
    }
    let fechas = fechas_de_hoja(&libro.cambios);
    let horas = horas_codigo(libro);
    let mut out: Vec<(NaiveDate, String, String)> = Vec::new();
    for (nombre, r) in filas_medicos(libro) {
        let cod = |f: NaiveDate| -> String {
            fechas
                .get(&f)
                .and_then(|c| libro.cambios.valor(r, *c).texto())
                .map(|s| s.trim().to_string())
                .unwrap_or_default()
        };
        for k in 0..7i64 {
            let f = lunes + Duration::days(k);
            let hoy = cod(f);
            let man = cod(f + Duration::days(1));
            if hoy == "TURG" && empieza_mc(&man) {
                out.push((
                    f,
                    nombre.clone(),
                    format!("TURG seguido de {man} al día siguiente"),
                ));
            }
            if hoy == "NURG" && fechas.contains_key(&(f + Duration::days(1))) && man != "LP" {
                let sigue = if man.is_empty() {
                    "vacío".to_string()
                } else {
                    man.clone()
                };
                out.push((
                    f,
                    nombre.clone(),
                    format!("NURG sin libre posturno (sigue {sigue})"),
                ));
            }
            let tres = [
                cod(f),
                cod(f + Duration::days(1)),
                cod(f + Duration::days(2)),
            ];
            let suma: f64 = tres
                .iter()
                .map(|c| horas.get(c).copied().unwrap_or(0.0))
                .sum();
            if suma >= 36.0 {
                out.push((
                    f,
                    nombre.clone(),
                    format!("36 horas en 3 días ({})", tres.join(" · ")),
                ));
            }
            if hoy.starts_with('T')
                && hoy != "TURG"
                && horas.get(&hoy).copied().unwrap_or(0.0) == 8.0
                && empieza_mc(&man)
            {
                out.push((
                    f,
                    nombre.clone(),
                    format!("Tarde de 8h ({hoy}) seguida de {man}"),
                ));
            }
        }
    }
    out.sort();
    out
}

/// Problemas del cuadro en la semana: [(fecha o None, médico, problema)].
pub fn revisar_cuadro(datos: &DatosSemana) -> Vec<(Option<NaiveDate>, String, String)> {
    let mut out: Vec<(Option<NaiveDate>, String, String)> = Vec::new();
    let mut tramos: BTreeMap<String, Vec<(i32, i32, String, NaiveDate)>> = BTreeMap::new();
    for (k, dia) in datos.dias.iter().enumerate() {
        for t in &datos.turnos[k + 1] {
            if t.servicio == "DENSITO" {
                continue;
            }
            tramos.entry(t.nombre.clone()).or_default().push((
                k as i32 * 24 + t.inicio,
                k as i32 * 24 + t.fin,
                t.servicio.clone(),
                *dia,
            ));
        }
    }
    for (n, ts) in tramos.iter_mut() {
        ts.sort();
        for par in ts.windows(2) {
            let (a1, b1, s1, _) = &par[0];
            let (a2, b2, s2, d2) = &par[1];
            if a2 < b1 && s1 != s2 {
                out.push((
                    Some(*d2),
                    n.clone(),
                    format!(
                        "Se cruzan {} ({} - {}) y {} ({} - {})",
                        servicio(s1),
                        hora(a1 % 24),
                        hora(b1 % 24),
                        servicio(s2),
                        hora(a2 % 24),
                        hora(b2 % 24)
                    ),
                ));
            }
        }
    }
    let mut en_semana: BTreeSet<String> = tramos.keys().cloned().collect();
    for d in &datos.densito {
        en_semana.extend(d.iter().cloned());
    }
    for d in &datos.disp {
        for n in d.values() {
            if !n.contains(" / ") {
                en_semana.insert(n.clone());
            }
        }
    }
    for d in &datos.disp_rangos {
        for ventanas in d.values() {
            for (_, _, n) in ventanas {
                en_semana.insert(n.clone());
            }
        }
    }
    for n in en_semana {
        if n.ends_with('…') || n.ends_with("...") || !n.contains(',') {
            out.push((
                None,
                n,
                "Nombre incompleto en el cuadro (se publica tal cual)".to_string(),
            ));
        }
    }
    for (cod, donde) in &datos.desconocidos_detalle {
        for (n, f) in donde {
            out.push((
                Some(*f),
                n.clone(),
                format!("Código «{cod}» no reconocido: no aparece en la planilla"),
            ));
        }
    }
    out.sort_by(|a, b| {
        (a.0.unwrap_or(NaiveDate::MIN), &a.1).cmp(&(b.0.unwrap_or(NaiveDate::MIN), &b.1))
    });
    out
}

pub fn equidad(libro: &LibroMensual, lunes: Option<NaiveDate>) -> Vec<Equidad> {
    let ws = &libro.cambios;
    let fechas = fechas_de_hoja(ws);
    let horas = horas_codigo(libro);
    let nuevo = libro.nuevo;
    let mut cab: BTreeMap<String, usize> = BTreeMap::new();
    for c in 1..=ws.max_col() {
        if let Some(v) = ws.valor(2, c).texto() {
            if !v.trim().is_empty() {
                cab.insert(v.trim().to_string(), c);
            }
        }
    }
    if nuevo {
        for etiqueta in [
            "TOTAL", "REALIZAR", "PNTE", "PTE ANT.", "DE HORAS", "DIC", "FINAL",
        ] {
            if !cab.contains_key(etiqueta) {
                for c in 1..=ws.max_col() {
                    if ws
                        .valor(3, c)
                        .texto()
                        .map(|v| v.trim() == etiqueta)
                        .unwrap_or(false)
                    {
                        cab.insert(etiqueta.to_string(), c);
                        break;
                    }
                }
            }
        }
    }
    let mut conteo_mes: BTreeMap<u32, usize> = BTreeMap::new();
    for f in fechas.keys() {
        *conteo_mes.entry(f.month()).or_insert(0) += 1;
    }
    let mes = conteo_mes
        .iter()
        .max_by_key(|(_, n)| **n)
        .map(|(m, _)| *m)
        .unwrap_or(1);
    let mut filas_disp: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    let mut dias_disp: BTreeMap<String, BTreeSet<NaiveDate>> = BTreeMap::new();
    if !nuevo {
        for r in 4..=ws.max_fila() {
            if let Some(n) = ws.valor(r, 5).texto() {
                if ws
                    .valor(r, 4)
                    .texto()
                    .map(|s| s.trim().eq_ignore_ascii_case("disp"))
                    .unwrap_or(false)
                {
                    filas_disp.entry(n.trim().to_string()).or_default().push(r);
                }
            }
        }
    } else {
        let (por_fecha, _) = leer_disponibilidades(libro.disponibilidad.as_ref());
        for (d, mapa) in &por_fecha {
            if d.month() != mes {
                continue;
            }
            for lista in mapa.values() {
                for (nombre_disp, codigo) in lista {
                    if matches!(codigo.as_str(), "disp" | "disp_s" | "disp_f") {
                        dias_disp
                            .entry(nombre_disp.trim().to_string())
                            .or_default()
                            .insert(*d);
                    }
                }
            }
        }
    }
    let num = |r: usize, col: &str| -> Option<f64> {
        cab.get(col).and_then(|c| ws.valor(r, *c).numero())
    };
    let mut out = Vec::new();
    for (nombre, r) in filas_medicos(libro) {
        let semana = lunes.map(|l| {
            (0..7i64)
                .filter_map(|k| fechas.get(&(l + Duration::days(k))).map(|c| *c))
                .map(|c| {
                    let code = ws.valor(r, c).texto().unwrap_or("").trim().to_string();
                    horas.get(&code).copied().unwrap_or(0.0)
                })
                .sum::<f64>()
        });
        let disp = if nuevo {
            dias_disp.get(nombre.trim()).map(|s| s.len()).unwrap_or(0) as f64
        } else {
            let mut n = 0usize;
            if let Some(filas) = filas_disp.get(&nombre) {
                for rr in filas {
                    for (f, c) in &fechas {
                        if f.month() == mes
                            && ws
                                .valor(*rr, *c)
                                .texto()
                                .map(|s| s.trim().eq_ignore_ascii_case("disp"))
                                .unwrap_or(false)
                        {
                            n += 1;
                        }
                    }
                }
            }
            n as f64
        };
        let meta = if cab.contains_key("HORAS A") {
            num(r, "HORAS A")
        } else {
            num(r, "REALIZAR")
        };
        out.push(Equidad {
            medico: nombre,
            semana,
            jornada: num(r, "JORNADA"),
            mes: num(r, "TOTAL"),
            meta,
            pendiente: num(r, "PNTE"),
            noches: num(r, "NC"),
            findes_libres: num(r, "FDS"),
            domingos: num(r, "D"),
            festivos: num(r, "Fes"),
            disponibilidades: disp,
            pte_ant: num(r, "PTE ANT."),
            de_horas: num(r, "DE HORAS"),
            dic: num(r, "DIC"),
            final_: num(r, "FINAL"),
            z: num(r, "Z"),
            m: num(r, "M"),
            t: num(r, "T"),
            urg: num(r, "URG"),
        });
    }
    out
}

pub fn etiqueta_mes(libro: &LibroMensual) -> String {
    libro.cambios.nombre.replace("Cambios ", "")
}

pub fn equidad_meses(libros: &[(String, &LibroMensual)]) -> Vec<EquidadMesesFila> {
    let mut acum: BTreeMap<String, EquidadMesesFila> = BTreeMap::new();
    for (etiqueta, libro) in libros {
        for e in equidad(libro, None) {
            let fila = acum
                .entry(e.medico.clone())
                .or_insert_with(|| EquidadMesesFila {
                    medico: e.medico.clone(),
                    meses: Vec::new(),
                    mes: None,
                    meta: None,
                    pendiente: None,
                    noches: None,
                    domingos: None,
                    festivos: None,
                    findes_libres: None,
                    disponibilidades: None,
                    pte_ant: None,
                    de_horas: None,
                    dic: None,
                    final_: None,
                    z: None,
                    m: None,
                    t: None,
                    urg: None,
                });
            fila.meses.push(etiqueta.clone());
            let suma = |campo: &mut Option<f64>, valor: Option<f64>| {
                if let Some(v) = valor {
                    *campo = Some(campo.unwrap_or(0.0) + v);
                }
            };
            suma(&mut fila.mes, e.mes);
            suma(&mut fila.meta, e.meta);
            suma(&mut fila.pendiente, e.pendiente);
            suma(&mut fila.noches, e.noches);
            suma(&mut fila.domingos, e.domingos);
            suma(&mut fila.festivos, e.festivos);
            suma(&mut fila.findes_libres, e.findes_libres);
            suma(&mut fila.disponibilidades, Some(e.disponibilidades));
            suma(&mut fila.pte_ant, e.pte_ant);
            suma(&mut fila.de_horas, e.de_horas);
            suma(&mut fila.dic, e.dic);
            suma(&mut fila.final_, e.final_);
            suma(&mut fila.z, e.z);
            suma(&mut fila.m, e.m);
            suma(&mut fila.t, e.t);
            suma(&mut fila.urg, e.urg);
        }
    }
    acum.into_values().collect()
}

fn unir(tramos: &mut Vec<(i32, i32)>) -> Vec<(i32, i32)> {
    tramos.sort();
    let mut out: Vec<(i32, i32)> = Vec::new();
    for (a, b) in tramos.iter().copied() {
        if let Some(last) = out.last_mut() {
            if last.1 == a {
                last.1 = b;
                continue;
            }
        }
        out.push((a, b));
    }
    out
}

pub fn agenda_por_medico(datos: &DatosSemana) -> BTreeMap<String, Vec<Evento>> {
    let mut eventos: BTreeMap<String, Vec<Evento>> = BTreeMap::new();
    let nuevo = datos.nuevo;
    for k in 0..7usize {
        let dia = datos.dias[k];
        let i = k + 1;
        let base = dia.and_hms_opt(0, 0, 0).unwrap();
        let mut tramos: BTreeMap<(String, String, bool), Vec<(i32, i32)>> = BTreeMap::new();
        for t in &datos.turnos[i] {
            tramos
                .entry((t.nombre.clone(), t.servicio.clone(), t.remoto))
                .or_default()
                .push((t.inicio, t.fin));
        }
        for ((n, srv, rem), mut ts) in tramos {
            for (a, b) in unir(&mut ts) {
                let desc = format!("{}{}", servicio(&srv), if rem { " (remoto)" } else { "" });
                eventos.entry(n.clone()).or_default().push(Evento {
                    inicio: base + Duration::hours(a as i64),
                    fin: Some(base + Duration::hours(b as i64)),
                    descripcion: desc,
                });
            }
        }
        if nuevo {
            for (srv, ventanas) in &datos.disp_rangos[i] {
                for (a, b, n) in ventanas {
                    let desc = format!("Disponibilidad {}", servicio(srv));
                    let ev = if *a == 0 && *b == 24 {
                        Evento {
                            inicio: base,
                            fin: None,
                            descripcion: desc,
                        }
                    } else {
                        Evento {
                            inicio: base + Duration::hours(*a as i64),
                            fin: Some(base + Duration::hours(*b as i64)),
                            descripcion: desc,
                        }
                    };
                    eventos.entry(n.clone()).or_default().push(ev);
                }
            }
        } else {
            for n in &datos.densito[i] {
                eventos.entry(n.clone()).or_default().push(Evento {
                    inicio: base + Duration::hours(7),
                    fin: Some(base + Duration::hours(19)),
                    descripcion: servicio("DENSITO"),
                });
            }
            for (srv, n) in &datos.disp[i] {
                eventos.entry(n.clone()).or_default().push(Evento {
                    inicio: base,
                    fin: None,
                    descripcion: format!("Disponibilidad {}", servicio(srv)),
                });
            }
        }
    }
    for ev in eventos.values_mut() {
        ev.sort_by(|a, b| {
            (a.inicio, a.fin.is_some(), &a.descripcion).cmp(&(
                b.inicio,
                b.fin.is_some(),
                &b.descripcion,
            ))
        });
    }
    eventos
}

pub fn texto_agenda(nombre: &str, eventos: &[Evento], lunes: NaiveDate) -> String {
    let mut lineas = vec![format!(
        "Turnos de {nombre} · semana del {}",
        lunes.format("%d/%m/%Y")
    )];
    for e in eventos {
        let cuando = match e.fin {
            None => "todo el día".to_string(),
            Some(fin) => {
                let mut s = format!(
                    "{} - {}",
                    hora(e.inicio.hour() as i32),
                    hora(fin.hour() as i32)
                );
                if fin.date() > e.inicio.date() {
                    s.push_str(" (día siguiente)");
                }
                s
            }
        };
        lineas.push(format!(
            "• {}: {cuando} — {}",
            fecha_corta(e.inicio.date()),
            e.descripcion
        ));
    }
    lineas.join("\n")
}

fn escapar_ics(t: &str) -> String {
    t.replace('\\', "\\\\")
        .replace(',', "\\,")
        .replace(';', "\\;")
}

pub fn ics(nombre: &str, eventos: &[Evento]) -> String {
    let ahora = chrono::Local::now().format("%Y%m%dT%H%M%S").to_string();
    let uid: String = nombre
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == '_')
        .collect();
    let mut lineas: Vec<String> = vec![
        "BEGIN:VCALENDAR".into(),
        "VERSION:2.0".into(),
        "PRODID:-//Planilla Semanal//ES".into(),
        "CALSCALE:GREGORIAN".into(),
    ];
    for (k, e) in eventos.iter().enumerate() {
        lineas.push("BEGIN:VEVENT".into());
        lineas.push(format!(
            "UID:{}-{k}-{uid}@planilla",
            e.inicio.format("%Y%m%dT%H%M")
        ));
        lineas.push(format!("DTSTAMP:{ahora}"));
        lineas.push(format!("SUMMARY:{}", escapar_ics(&e.descripcion)));
        match e.fin {
            None => {
                lineas.push(format!("DTSTART;VALUE=DATE:{}", e.inicio.format("%Y%m%d")));
                lineas.push(format!(
                    "DTEND;VALUE=DATE:{}",
                    (e.inicio + Duration::days(1)).format("%Y%m%d")
                ));
            }
            Some(fin) => {
                lineas.push(format!("DTSTART:{}", e.inicio.format("%Y%m%dT%H%M%S")));
                lineas.push(format!("DTEND:{}", fin.format("%Y%m%dT%H%M%S")));
            }
        }
        lineas.push("END:VEVENT".into());
    }
    lineas.push("END:VCALENDAR".into());
    let mut s = lineas.join("\r\n");
    s.push_str("\r\n");
    s
}

pub fn nombre_archivo(nombre: &str) -> String {
    nombre
        .chars()
        .filter(|c| !matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
        .collect::<String>()
        .trim()
        .to_string()
}

pub fn resumen_semana(
    lunes: NaiveDate,
    datos: &DatosSemana,
    resumen: &crate::semana::ResumenLibro,
    alertas: &[(NaiveDate, String, String)],
    revision: &[(Option<NaiveDate>, String, String)],
    n_agendas: usize,
    version_anterior: Option<&str>,
    cambios: Option<usize>,
    control: Option<&Value>,
) -> Value {
    let dom = lunes + Duration::days(6);
    let pend = &resumen.pendientes;
    let cruces: Vec<_> = revision
        .iter()
        .filter(|r| r.2.starts_with("Se cruzan"))
        .collect();
    let mut servicios: Vec<String> = pend.iter().map(|p| servicio(&p.servicio)).collect();
    servicios.sort();
    servicios.dedup();
    let fest = &resumen.festivos;
    let (camb_valor, camb_nivel, camb_detalle): (Value, &str, String) = match version_anterior {
        None => (json!("—"), "info", "Aún no hay versión guardada".into()),
        Some(v) => {
            let n = cambios.unwrap_or(0);
            (
                json!(n),
                if n > 0 { "warn" } else { "ok" },
                format!("vs. «{v}»"),
            )
        }
    };
    let card = |titulo: &str, valor: Value, nivel: &str, detalle: String| -> Value {
        json!({"titulo": titulo, "valor": valor, "nivel": nivel, "detalle": detalle})
    };
    let mut tarjetas = vec![
        card(
            "Franjas sin médico",
            json!(pend.len()),
            if pend.is_empty() { "ok" } else { "warn" },
            if servicios.is_empty() {
                "Todo cubierto".into()
            } else {
                servicios
                    .iter()
                    .take(4)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(", ")
            },
        ),
        card(
            "Alertas de descanso",
            json!(alertas.len()),
            if alertas.is_empty() { "ok" } else { "warn" },
            if alertas.is_empty() {
                "Sin alertas".into()
            } else {
                let medicos: BTreeSet<&str> = alertas.iter().map(|a| a.1.as_str()).collect();
                format!("{} médico(s)", medicos.len())
            },
        ),
        card(
            "Problemas en el cuadro",
            json!(revision.len()),
            if !cruces.is_empty() {
                "error"
            } else if revision.is_empty() {
                "ok"
            } else {
                "warn"
            },
            if !cruces.is_empty() {
                format!("{} cruce(s) de turnos", cruces.len())
            } else if revision.is_empty() {
                "Sin problemas".into()
            } else {
                "Revisar".into()
            },
        ),
        card(
            "Cambios desde la última versión",
            camb_valor,
            camb_nivel,
            camb_detalle,
        ),
        card(
            "Médicos con turnos",
            json!(n_agendas),
            "info",
            "Ver agendas".into(),
        ),
        card(
            "Festivos",
            json!(fest.len()),
            "info",
            if fest.is_empty() {
                "Ninguno".into()
            } else {
                fest.iter()
                    .map(|f| fecha_corta(*f))
                    .collect::<Vec<_>>()
                    .join(", ")
            },
        ),
    ];
    let mut n_control = 0usize;
    if let Some(c) = control {
        let count = |k: &str| {
            c.get(k)
                .and_then(|v| v.as_array())
                .map(|a| a.len())
                .unwrap_or(0)
        };
        n_control = count("catalogo") + count("totales") + count("discrepancias_reglas");
        tarjetas.push(card(
            "Control del libro",
            json!(n_control),
            if n_control == 0 { "ok" } else { "warn" },
            if n_control == 0 {
                "Sin diferencias".into()
            } else {
                format!("{n_control} hallazgo(s)")
            },
        ));
    }
    let mut cobertura = Vec::new();
    for srv in COBERTURA {
        let mut dias = Vec::new();
        for (k, dia) in datos.dias.iter().enumerate() {
            let i = k + 1;
            let n = if *srv == "DENSITO" {
                datos.densito[i].iter().collect::<BTreeSet<_>>().len()
            } else {
                datos.turnos[i]
                    .iter()
                    .filter(|t| t.servicio == *srv)
                    .map(|t| &t.nombre)
                    .collect::<BTreeSet<_>>()
                    .len()
            };
            let faltan: Vec<String> = pend
                .iter()
                .filter(|p| p.servicio == *srv && p.fecha == *dia)
                .map(|p| p.franja.clone())
                .collect();
            dias.push(json!({"n": n, "faltan": faltan}));
        }
        cobertura.push(json!({"servicio": servicio(srv), "dias": dias}));
    }
    let mut partes = Vec::new();
    if !cruces.is_empty() {
        partes.push(format!(
            "{} turno(s) que se cruzan en el cuadro",
            cruces.len()
        ));
    }
    if !resumen.desconocidos.is_empty() {
        partes.push(format!(
            "códigos no reconocidos (no se publican): {}",
            resumen.desconocidos.join(", ")
        ));
    }
    if n_control > 0 {
        partes.push(format!("{n_control} hallazgo(s) de control en el libro"));
    }
    let aviso = if partes.is_empty() {
        String::new()
    } else {
        format!("Revisa antes de publicar: {}.", partes.join("; "))
    };
    json!({
        "semana": format!("Semana del {} de {} al {} de {}", lunes.day(), MESES_LARGOS[lunes.month0() as usize], dom.day(), MESES_LARGOS[dom.month0() as usize]),
        "tarjetas": tarjetas,
        "cobertura": cobertura,
        "dias": DIAS,
        "aviso": aviso,
    })
}

// ------------------------------------------------------------- comparación de versiones

type ClaveAsignacion = (usize, String, String, usize);

fn es_fecha_umya(cell: &Cell) -> bool {
    if cell.is_formula() {
        return cell.formula().starts_with('+');
    }
    if let CellRawValue::Numeric(_) = cell.raw_value() {
        crate::preview::es_formato_fecha(cell)
    } else {
        false
    }
}

fn valor_asignacion(cell: &Cell) -> Option<String> {
    if cell.is_formula() {
        return Some(format!("={}", cell.formula()));
    }
    match cell.raw_value() {
        CellRawValue::Empty => None,
        CellRawValue::Numeric(n) => Some(if n.fract() == 0.0 {
            format!("{}", *n as i64)
        } else {
            n.to_string()
        }),
        CellRawValue::Bool(b) => Some(if *b { "True".into() } else { "False".into() }),
        CellRawValue::String(s) => Some(s.to_string()),
        CellRawValue::RichText(r) => Some(r.text().to_string()),
        CellRawValue::Lazy(s) => Some(s.to_string()),
        CellRawValue::Error(e) => Some(format!("{e}")),
    }
}

fn coord_celda(col: usize, fila: usize) -> String {
    format!("{}{}", crate::semana::col_letra(col), fila)
}

/// {clave legible: (valor, coordenada, hoja)} de las celdas con nombres del libro semanal.
pub fn asignaciones(
    wb: &Workbook,
) -> std::collections::BTreeMap<ClaveAsignacion, (Option<String>, String, String)> {
    let mut out: std::collections::BTreeMap<ClaveAsignacion, (Option<String>, String, String)> =
        std::collections::BTreeMap::new();
    if let Ok(eco) = wb.sheet_by_name("Ecografía - ECO") {
        let mut puesto = String::new();
        for r in 3..=34usize {
            let v4 = eco
                .cell((4, r as u32))
                .map(|c| c.value().to_string())
                .unwrap_or_default();
            let v3 = eco
                .cell((3, r as u32))
                .map(|c| c.value().to_string())
                .unwrap_or_default();
            if !v4.is_empty() {
                puesto = v4;
            } else if !v3.is_empty() {
                puesto = v3;
            }
            let etiqueta_cell = eco
                .cell((5, r as u32))
                .map(|c| c.value().to_string())
                .unwrap_or_default();
            let etiqueta = format!("{puesto} {etiqueta_cell}")
                .replace('\n', " ")
                .replace('\r', "")
                .trim()
                .to_string();
            for k in 0..7usize {
                let col = 6 + k;
                let cell = eco.cell((col as u32, r as u32));
                let valor = cell.and_then(valor_asignacion);
                out.insert(
                    (k, "Ecografía".to_string(), etiqueta.clone(), 0),
                    (valor, coord_celda(col, r), "Ecografía - ECO".to_string()),
                );
            }
        }
    }
    for h in crate::catalogo::HOJAS_LECTURA {
        let Ok(ws) = wb.sheet_by_name(h.hoja) else {
            continue;
        };
        for col in [3usize, 7usize] {
            let titulo = ws
                .cell((col as u32, 3u32))
                .map(|c| c.value().to_string())
                .unwrap_or_default();
            if titulo.is_empty() {
                continue;
            }
            let mut dia: i32 = -1;
            let mut vistos: std::collections::BTreeMap<(i32, String, String), usize> =
                std::collections::BTreeMap::new();
            let maxr = ws.highest_row();
            for r in 4..=maxr {
                let Some(vcell) = ws.cell((col as u32, r)) else {
                    continue;
                };
                let es_fecha = es_fecha_umya(vcell);
                if es_fecha {
                    dia += 1;
                    continue;
                }
                let v_txt = valor_asignacion(vcell);
                let sig = ws.cell(((col + 1) as u32, r)).and_then(valor_asignacion);
                if dia < 0 || (v_txt.is_none() && sig.is_none()) {
                    continue;
                }
                let etiqueta = ws
                    .cell(((col + 2) as u32, r))
                    .map(|c| c.value().to_string())
                    .unwrap_or_default();
                let base_txt = format!(
                    "{} {}",
                    v_txt.clone().unwrap_or_else(|| "None".into()),
                    etiqueta
                )
                .trim()
                .to_string();
                let base = (dia, titulo.clone(), base_txt);
                let n = vistos
                    .entry(base.clone())
                    .and_modify(|x| *x += 1)
                    .or_insert(1);
                let sufijo = if *n > 1 { *n } else { 0 };
                let valor = ws.cell(((col + 1) as u32, r)).and_then(valor_asignacion);
                out.insert(
                    (base.0 as usize, base.1.clone(), base.2.clone(), sufijo),
                    (valor, coord_celda(col + 1, r as usize), h.hoja.to_string()),
                );
            }
        }
    }
    out
}

/// Marca en amarillo las celdas cambiadas de `nuevo` y devuelve [texto del cambio].
pub fn comparar_libros(viejo: &Workbook, nuevo: &mut Workbook, lunes: NaiveDate) -> Vec<String> {
    let a = asignaciones(viejo);
    let b = asignaciones(nuevo);
    let mut claves: BTreeSet<ClaveAsignacion> = BTreeSet::new();
    claves.extend(a.keys().cloned());
    claves.extend(b.keys().cloned());
    let mut cambios = Vec::new();
    for clave in claves {
        let antes = a.get(&clave).and_then(|x| x.0.clone());
        let despues = b.get(&clave).and_then(|x| x.0.clone());
        if antes == despues {
            continue;
        }
        cambios.push(format!(
            "{} · {} · {}: {} → {}",
            fecha_corta(lunes + Duration::days(clave.0 as i64)),
            clave.1.clone(),
            clave.2.clone(),
            antes.unwrap_or_else(|| "(vacío)".into()),
            despues.clone().unwrap_or_else(|| "(vacío)".into()),
        ));
        if let Some((_, coord, hoja)) = b.get(&clave) {
            if let Ok(ws) = nuevo.sheet_by_name_mut(hoja) {
                let mut s = ws.style(coord.as_str()).clone();
                s.set_background_color_solid("FFFFF59D");
                let coord = coord.clone();
                ws.cell_mut(coord.as_str()).set_style(s);
            }
        }
    }
    if !cambios.is_empty() {
        nuevo.new_sheet("Cambios").expect("crear hoja Cambios");
        // new_sheet la agrega al final; se mueve al principio como en la app Python.
        nuevo.sheet_collection_mut().rotate_right(1);
        let ws = nuevo.sheet_by_name_mut("Cambios").unwrap();
        ws.cell_mut("A1")
            .set_value_string("Cambios respecto a la versión anterior");
        {
            let style = ws.style_mut("A1");
            let mut font = style.font().cloned().unwrap_or_default();
            font.set_bold(true);
            font.set_size(13.0);
            style.set_font(font);
        }
        for (k, t) in cambios.iter().enumerate() {
            ws.cell_mut(((1u32), (k as u32 + 3))).set_value_string(t);
        }
        ws.column_dimension_mut("A").set_width(110.0);
        let _ = ws;
    }
    cambios
}
