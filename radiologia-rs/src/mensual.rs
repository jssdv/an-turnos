use std::collections::{BTreeMap, BTreeSet};
use std::io::{Cursor, Read};

use calamine::{Data, Reader};
use chrono::{Datelike, NaiveDate, NaiveDateTime, Timelike};

use crate::catalogo::{
    codigo, disp_srv_legacy, disp_srv_nuevo, disp_ventana, ignorar, leer_catalogo,
};
use crate::tiempo::franja;

#[derive(Debug, Clone, PartialEq)]
pub enum Celda {
    Vacia,
    Texto(String),
    Numero(f64),
    Fecha(NaiveDate),
    FechaHora(NaiveDateTime),
    Booleano(bool),
    Error(String),
}

static VACIA: Celda = Celda::Vacia;

impl Celda {
    pub fn texto(&self) -> Option<&str> {
        if let Celda::Texto(s) = self {
            Some(s.as_str())
        } else {
            None
        }
    }
    pub fn fecha(&self) -> Option<NaiveDate> {
        match self {
            Celda::Fecha(d) => Some(*d),
            Celda::FechaHora(d) => Some(d.date()),
            _ => None,
        }
    }
    pub fn numero(&self) -> Option<f64> {
        if let Celda::Numero(n) = self {
            Some(*n)
        } else {
            None
        }
    }
    pub fn minutos(&self) -> Option<i32> {
        match self {
            Celda::FechaHora(d) => Some(d.hour() as i32 * 60 + d.minute() as i32),
            // calamine entrega las 00:00 como fecha a medianoche (sin parte de hora).
            Celda::Fecha(_) => Some(0),
            _ => None,
        }
    }
    pub fn como_texto(&self) -> String {
        match self {
            Celda::Vacia => String::new(),
            Celda::Texto(s) => s.clone(),
            Celda::Numero(n) => {
                if n.fract() == 0.0 {
                    format!("{}", *n as i64)
                } else {
                    n.to_string()
                }
            }
            Celda::Fecha(d) => d.format("%d/%m/%Y").to_string(),
            Celda::FechaHora(d) => d.format("%d/%m/%Y").to_string(),
            Celda::Booleano(b) => {
                if *b {
                    "True".into()
                } else {
                    "False".into()
                }
            }
            Celda::Error(e) => e.clone(),
        }
    }
}

fn convertir(data: &Data) -> Celda {
    match data {
        Data::Empty => Celda::Vacia,
        Data::String(s) => Celda::Texto(s.clone()),
        Data::Int(i) => Celda::Numero(*i as f64),
        Data::Float(f) => Celda::Numero(*f),
        Data::Bool(b) => Celda::Booleano(*b),
        Data::Error(e) => Celda::Error(format!("{e:?}")),
        Data::DateTime(dt) => {
            if let Some(nd) = dt.as_datetime() {
                if nd.time() == chrono::NaiveTime::from_hms_opt(0, 0, 0).unwrap() {
                    Celda::Fecha(nd.date())
                } else {
                    Celda::FechaHora(nd)
                }
            } else {
                Celda::Numero(dt.as_f64())
            }
        }
        Data::DateTimeIso(s) => {
            if let Ok(d) = NaiveDate::parse_from_str(s, "%Y-%m-%d") {
                Celda::Fecha(d)
            } else if let Ok(d) = NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S") {
                Celda::FechaHora(d)
            } else {
                Celda::Texto(s.clone())
            }
        }
        Data::DurationIso(s) => Celda::Texto(s.clone()),
    }
}

#[derive(Debug, Clone)]
pub struct Hoja {
    pub nombre: String,
    fila0: usize,
    col0: usize,
    celdas: Vec<Vec<Celda>>,
}

impl Hoja {
    fn desde_range(nombre: &str, rango: &calamine::Range<Data>) -> Self {
        let (fila0, col0) = rango.start().unwrap_or((0, 0));
        let celdas = rango
            .rows()
            .map(|fila| fila.iter().map(convertir).collect())
            .collect();
        Hoja {
            nombre: nombre.to_string(),
            fila0: fila0 as usize,
            col0: col0 as usize,
            celdas,
        }
    }
    pub fn vacia(nombre: &str) -> Self {
        Hoja {
            nombre: nombre.to_string(),
            fila0: usize::MAX / 2,
            col0: usize::MAX / 2,
            celdas: vec![],
        }
    }
    /// Fila y columna 1-based; fuera de rango devuelve vacío.
    pub fn valor(&self, fila: usize, col: usize) -> &Celda {
        if fila == 0 || col == 0 || self.celdas.is_empty() {
            return &VACIA;
        }
        let r = fila - 1;
        let c = col - 1;
        if r < self.fila0 || c < self.col0 {
            return &VACIA;
        }
        let (ri, ci) = (r - self.fila0, c - self.col0);
        self.celdas
            .get(ri)
            .and_then(|f| f.get(ci))
            .unwrap_or(&VACIA)
    }

    /// Fija una celda existente (se usa en las pruebas de catálogo y controles).
    pub fn fijar(&mut self, fila: usize, col: usize, valor: Celda) {
        if fila == 0 || col == 0 || self.celdas.is_empty() {
            return;
        }
        let r = fila - 1;
        let c = col - 1;
        if r < self.fila0 || c < self.col0 {
            return;
        }
        let (ri, ci) = (r - self.fila0, c - self.col0);
        if let Some(celda) = self.celdas.get_mut(ri).and_then(|f| f.get_mut(ci)) {
            *celda = valor;
        }
    }
    pub fn max_fila(&self) -> usize {
        if self.celdas.is_empty() {
            0
        } else {
            self.fila0 + self.celdas.len()
        }
    }
    pub fn max_col(&self) -> usize {
        let w = self.celdas.iter().map(|f| f.len()).max().unwrap_or(0);
        if w == 0 {
            0
        } else {
            self.col0 + w
        }
    }
}

#[derive(Debug, Clone)]
pub struct ErrorPlanilla(pub String);

impl std::fmt::Display for ErrorPlanilla {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for ErrorPlanilla {}

pub type MapaDispo = BTreeMap<NaiveDate, BTreeMap<String, Vec<(String, String)>>>;

#[derive(Debug, Clone)]
pub struct LibroMensual {
    pub nuevo: bool,
    pub cambios: Hoja,
    pub nom_hrs: Hoja,
    pub horarios: Option<Hoja>,
    pub disponibilidad: Option<Hoja>,
    pub chequeo: Option<Hoja>,
}

impl LibroMensual {
    pub fn desde_bytes(bytes: &[u8]) -> Result<Self, ErrorPlanilla> {
        // Antes de que calamine materialice la cuadrícula: una celda perdida en E1048576
        // haría gigantesco el rango. Se revisan las referencias de las hojas del zip.
        let mut max_fila = 0usize;
        let mut max_col = 0usize;
        if let Ok(mut z) = zip::ZipArchive::new(Cursor::new(bytes)) {
            let mut nombres = Vec::new();
            for i in 0..z.len() {
                if let Ok(f) = z.by_index_raw(i) {
                    let n = f.name().to_string();
                    if n.starts_with("xl/worksheets/sheet") && n.ends_with(".xml") {
                        nombres.push(n);
                    }
                }
            }
            for n in nombres {
                let Ok(f) = z.by_name(&n) else {
                    continue;
                };
                let mut texto = String::new();
                let _ = f.take(30 * 1024 * 1024).read_to_string(&mut texto);
                let b = texto.as_bytes();
                let mut i = 0usize;
                while i + 3 < b.len() {
                    if &b[i..i + 3] == b"r=\"" {
                        let mut j = i + 3;
                        while j < b.len() && b[j] != b'"' {
                            j += 1;
                        }
                        if let Ok(referencia) = std::str::from_utf8(&b[i + 3..j]) {
                            let letras: String = referencia
                                .chars()
                                .take_while(|c| c.is_ascii_uppercase())
                                .collect();
                            let nums: String = referencia
                                .chars()
                                .skip(letras.len())
                                .take_while(|c| c.is_ascii_digit())
                                .collect();
                            if !letras.is_empty() && !nums.is_empty() {
                                let mut col = 0usize;
                                for ch in letras.bytes() {
                                    col = col * 26 + (ch - b'A' + 1) as usize;
                                }
                                max_col = max_col.max(col);
                                if let Ok(fila) = nums.parse::<usize>() {
                                    max_fila = max_fila.max(fila);
                                }
                            }
                        }
                        i = j;
                    }
                    i += 1;
                }
            }
        }
        if max_fila > 500 || max_col > 80 {
            return Err(ErrorPlanilla(
                "La hoja 'Cambios' usa más de 500 filas o 80 columnas: no parece un cuadro mensual. \
                 Borra las filas y columnas sobrantes en Excel y vuelve a guardar."
                    .to_string(),
            ));
        }
        let mut wb =
            calamine::open_workbook_auto_from_rs(Cursor::new(bytes.to_vec())).map_err(|_| {
                ErrorPlanilla(
                    "El archivo no es un Excel .xlsx válido (¿está protegido con contraseña?)."
                        .into(),
                )
            })?;
        let nombres = wb.sheet_names();
        let titulo = nombres
            .iter()
            .find(|s| s.to_lowercase().starts_with("cambios"))
            .cloned()
            .ok_or_else(|| {
                ErrorPlanilla("El archivo no tiene una hoja que empiece por 'Cambios'.".into())
            })?;
        let rango = wb.worksheet_range(&titulo).map_err(|_| {
            ErrorPlanilla(
                "El archivo no es un Excel .xlsx válido (¿está protegido con contraseña?).".into(),
            )
        })?;
        let cambios = Hoja::desde_range(&titulo, &rango);
        if cambios.max_fila() > 500 || cambios.max_col() > 80 {
            return Err(ErrorPlanilla(format!(
                "La hoja '{}' usa más de 500 filas o 80 columnas: no parece un cuadro mensual. \
                 Borra las filas y columnas sobrantes en Excel y vuelve a guardar.",
                titulo
            )));
        }
        let nuevo = nombres
            .iter()
            .any(|s| s.trim().to_lowercase().starts_with("disponibilidades"))
            || cambios
                .valor(2, 2)
                .texto()
                .map(|s| s.trim().eq_ignore_ascii_case("JORNADA"))
                .unwrap_or(false);
        if fechas_de_hoja(&cambios).is_empty() {
            return Err(ErrorPlanilla(format!(
                "La fila 3 de '{titulo}' no tiene fechas completas.\nEscribe la primera fecha \
                 (ej. 01/10/2026), deja =+celda_anterior+1 en las demás, usa formato 'd' y guarda en Excel."
            )));
        }
        let nom_hrs = if nombres.iter().any(|s| s == "Nom-Hrs") {
            match wb.worksheet_range("Nom-Hrs") {
                Ok(r) => Hoja::desde_range("Nom-Hrs", &r),
                Err(_) => Hoja::vacia("Nom-Hrs"),
            }
        } else {
            Hoja::vacia("Nom-Hrs")
        };
        let disponibilidad = nombres
            .iter()
            .find(|s| s.trim().to_lowercase().starts_with("disponibilidades"))
            .and_then(|n| wb.worksheet_range(n).ok())
            .map(|r| Hoja::desde_range("Disponibilidades", &r));
        let horarios = nombres
            .iter()
            .find(|s| s.trim() == "Horarios")
            .and_then(|n| wb.worksheet_range(n).ok())
            .map(|r| Hoja::desde_range("Horarios", &r));
        let chequeo = nombres
            .iter()
            .find(|s| s.trim() == "Chequeo")
            .and_then(|n| wb.worksheet_range(n).ok())
            .map(|r| Hoja::desde_range("Chequeo", &r));
        Ok(LibroMensual {
            nuevo,
            cambios,
            nom_hrs,
            horarios,
            disponibilidad,
            chequeo,
        })
    }

    pub fn desde_archivo(path: &std::path::Path) -> Result<Self, ErrorPlanilla> {
        let bytes = std::fs::read(path).map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => {
                ErrorPlanilla("No se encontró el archivo. ¿Se movió o cambió de nombre?".into())
            }
            std::io::ErrorKind::PermissionDenied => ErrorPlanilla(
                "No se pudo leer el archivo. Ciérralo en Excel e inténtalo de nuevo.".into(),
            ),
            _ => ErrorPlanilla(
                "El archivo no es un Excel .xlsx válido (¿está protegido con contraseña?).".into(),
            ),
        })?;
        Self::desde_bytes(&bytes)
    }
}

pub fn fechas_de_hoja(hoja: &Hoja) -> BTreeMap<NaiveDate, usize> {
    let mut out = BTreeMap::new();
    for c in 6..=hoja.max_col() {
        if let Some(d) = hoja.valor(3, c).fecha() {
            out.insert(d, c);
        }
    }
    out
}

pub fn lunes_disponibles(libro: &LibroMensual) -> Vec<NaiveDate> {
    let fechas = fechas_de_hoja(&libro.cambios);
    fechas
        .keys()
        .copied()
        .filter(|d| {
            if d.weekday() != chrono::Weekday::Mon {
                return false;
            }
            if libro.nuevo {
                (0..7).all(|k| fechas.contains_key(&(*d + chrono::Duration::days(k))))
            } else {
                (-1..7).all(|k| fechas.contains_key(&(*d + chrono::Duration::days(k))))
            }
        })
        .collect()
}

pub fn horas_codigo(libro: &LibroMensual) -> BTreeMap<String, f64> {
    let mut out = BTreeMap::new();
    for r in 2..=libro.nom_hrs.max_fila() {
        if let Some(c) = libro.nom_hrs.valor(r, 3).texto() {
            let c = c.trim();
            if c.is_empty() {
                continue;
            }
            let h = libro.nom_hrs.valor(r, 4).numero().unwrap_or(0.0);
            out.insert(c.to_string(), h);
        }
    }
    out
}

pub fn leer_disponibilidades(
    hoja: Option<&Hoja>,
) -> (MapaDispo, BTreeMap<String, BTreeSet<String>>) {
    let mut por_fecha: MapaDispo = BTreeMap::new();
    let mut esp_por_nombre: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let Some(hoja) = hoja else {
        return (por_fecha, esp_por_nombre);
    };
    let mut cabecera = None;
    for r in 1..=hoja.max_fila().min(12) {
        let mut cols = BTreeMap::new();
        for c in 4..=hoja.max_col() {
            if let Some(d) = hoja.valor(r, c).fecha() {
                cols.insert(c, d);
            }
        }
        if cols.len() >= 5 {
            cabecera = Some((r, cols));
            break;
        }
    }
    let Some((cab, cols)) = cabecera else {
        return (por_fecha, esp_por_nombre);
    };
    for r in (cab + 1)..=hoja.max_fila() {
        let Some(nombre) = hoja.valor(r, 3).texto() else {
            continue;
        };
        if nombre.trim().is_empty() {
            continue;
        }
        let e1 = hoja.valor(r, 1).texto().unwrap_or("").trim().to_string();
        let e2 = hoja.valor(r, 2).texto().unwrap_or("").trim().to_string();
        let srv = disp_srv_nuevo(&e2).or_else(|| disp_srv_nuevo(&e1));
        let mut valores: Vec<(usize, String)> = Vec::new();
        for (&c, _) in cols.iter() {
            if let Some(v) = hoja.valor(r, c).texto() {
                let v = v.trim();
                if disp_ventana(v).is_some() {
                    valores.push((c, v.to_string()));
                }
            }
        }
        if valores.is_empty() {
            continue;
        }
        let nombre = nombre.trim().to_string();
        let set = esp_por_nombre.entry(nombre.clone()).or_default();
        for e in [e1, e2] {
            if !e.is_empty() {
                set.insert(e);
            }
        }
        let Some(srv) = srv else {
            continue;
        };
        for (c, v) in valores {
            let fecha = cols[&c];
            por_fecha
                .entry(fecha)
                .or_default()
                .entry(srv.to_string())
                .or_default()
                .push((nombre.clone(), v));
        }
    }
    (por_fecha, esp_por_nombre)
}

pub fn ventanas_dia(por_fecha: &MapaDispo, fecha: NaiveDate, srv: &str) -> Vec<(i32, i32, String)> {
    let mut out: Vec<(i32, i32, String)> = Vec::new();
    if let Some(mapa) = por_fecha.get(&fecha) {
        if let Some(lista) = mapa.get(srv) {
            for (nombre, codigo) in lista {
                if let Some((a, b)) = disp_ventana(codigo) {
                    if b <= 24 {
                        out.push((a, b, nombre.clone()));
                    } else {
                        out.push((a, 24, nombre.clone()));
                    }
                }
            }
        }
    }
    if let Some(mapa) = por_fecha.get(&(fecha - chrono::Duration::days(1))) {
        if let Some(lista) = mapa.get(srv) {
            for (nombre, codigo) in lista {
                if let Some((_, b)) = disp_ventana(codigo) {
                    if b > 24 {
                        out.push((0, b - 24, nombre.clone()));
                    }
                }
            }
        }
    }
    let mut por_nombre: BTreeMap<String, Vec<(i32, i32)>> = BTreeMap::new();
    for (a, b, n) in out {
        por_nombre.entry(n).or_default().push((a, b));
    }
    let mut unidas: Vec<(i32, i32, String)> = Vec::new();
    for (nombre, mut tramos) in por_nombre {
        tramos.sort();
        let mut actual: Option<(i32, i32)> = None;
        for (a, b) in tramos {
            match actual {
                Some((x, y)) if a <= y => actual = Some((x, y.max(b))),
                Some((x, y)) => {
                    unidas.push((x, y, nombre.clone()));
                    actual = Some((a, b));
                }
                None => actual = Some((a, b)),
            }
        }
        if let Some((x, y)) = actual {
            unidas.push((x, y, nombre.clone()));
        }
    }
    unidas.sort_by(|x, y| (x.0, x.1, &x.2).cmp(&(y.0, y.1, &y.2)));
    unidas
}

#[derive(Debug, Clone)]
pub struct Turno {
    pub servicio: String,
    pub inicio: i32,
    pub fin: i32,
    pub remoto: bool,
    pub nombre: String,
}

#[derive(Debug, Clone)]
pub struct DatosSemana {
    pub nuevo: bool,
    /// 8 posiciones: domingo anterior (0) + lunes a domingo (1..7).
    pub turnos: Vec<Vec<Turno>>,
    pub disp: Vec<BTreeMap<String, String>>,
    pub disp_rangos: Vec<BTreeMap<String, Vec<(i32, i32, String)>>>,
    pub densito: Vec<Vec<String>>,
    pub festivos: Vec<bool>,
    pub nombres_esp: BTreeMap<String, BTreeSet<String>>,
    pub desconocidos: Vec<String>,
    pub desconocidos_detalle: BTreeMap<String, Vec<(String, NaiveDate)>>,
    pub dias: Vec<NaiveDate>,
    pub catalogo: crate::catalogo::CatalogoLibro,
}

fn norm_codigo(v: &str) -> String {
    let v = v.trim();
    if v.eq_ignore_ascii_case("densito") {
        "DENSITO".to_string()
    } else {
        v.to_string()
    }
}

pub fn leer_mensual(libro: &LibroMensual, lunes: NaiveDate) -> Result<DatosSemana, ErrorPlanilla> {
    if libro.nuevo {
        leer_mensual_nuevo(libro, lunes)
    } else {
        leer_mensual_legacy(libro, lunes)
    }
}

fn leer_mensual_legacy(
    libro: &LibroMensual,
    lunes: NaiveDate,
) -> Result<DatosSemana, ErrorPlanilla> {
    let fechas = fechas_de_hoja(&libro.cambios);
    let semana: Vec<NaiveDate> = (-1..7).map(|d| lunes + chrono::Duration::days(d)).collect();
    let faltan: Vec<String> = semana
        .iter()
        .filter(|f| !fechas.contains_key(f))
        .map(|f| f.format("%d/%m/%Y").to_string())
        .collect();
    if !faltan.is_empty() {
        return Err(ErrorPlanilla(format!(
            "'{}' no tiene columnas para: {}",
            libro.cambios.nombre,
            faltan.join(", ")
        )));
    }
    let mut turnos: Vec<Vec<Turno>> = vec![Vec::new(); 8];
    let mut disp: Vec<BTreeMap<String, String>> = vec![BTreeMap::new(); 8];
    let mut densito: Vec<Vec<String>> = vec![Vec::new(); 8];
    let mut desconocidos: BTreeMap<String, Vec<(String, NaiveDate)>> = BTreeMap::new();
    let mut nombres_esp: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for r in 4..=libro.cambios.max_fila() {
        let Some(nombre) = libro.cambios.valor(r, 5).texto() else {
            continue;
        };
        if nombre.starts_with("CONTINGENCIA") {
            break;
        }
        let nombre = nombre.trim();
        if nombre.is_empty() {
            continue;
        }
        let esp = [
            libro
                .cambios
                .valor(r, 2)
                .texto()
                .unwrap_or("")
                .trim()
                .to_string(),
            libro
                .cambios
                .valor(r, 3)
                .texto()
                .unwrap_or("")
                .trim()
                .to_string(),
        ];
        let entry = nombres_esp.entry(nombre.to_string()).or_default();
        for e in esp.iter().filter(|e| !e.is_empty()) {
            entry.insert(e.clone());
        }
        let es_disp = libro
            .cambios
            .valor(r, 4)
            .texto()
            .map(|s| s.trim().eq_ignore_ascii_case("disp"))
            .unwrap_or(false);
        let srv_disp = disp_srv_legacy(libro.cambios.valor(r, 3).texto().unwrap_or("").trim());
        for (d, c) in semana.iter().enumerate() {
            let Some(v) = libro.cambios.valor(r, fechas[c]).texto() else {
                continue;
            };
            for p in v.split('/').map(norm_codigo) {
                if p.eq_ignore_ascii_case("disp") {
                    if es_disp {
                        if let Some(srv) = srv_disp {
                            disp[d].insert(srv.to_string(), nombre.to_string());
                        }
                    }
                } else if let Some(def) = codigo(false, &p) {
                    if def.srv == "DENSITO" {
                        if !densito[d].iter().any(|x| x == nombre) {
                            densito[d].push(nombre.to_string());
                        }
                        continue;
                    }
                    for t in &def.tramos {
                        turnos[d].push(Turno {
                            servicio: def.srv.clone(),
                            inicio: t[0],
                            fin: t[1],
                            remoto: def.remoto,
                            nombre: nombre.to_string(),
                        });
                    }
                } else if !p.is_empty() && !ignorar(false).contains(p.as_str()) && d > 0 {
                    desconocidos
                        .entry(p)
                        .or_default()
                        .push((nombre.to_string(), semana[d]));
                }
            }
        }
    }
    let mut festivos = Vec::with_capacity(7);
    for c in &semana[1..] {
        let es = libro
            .cambios
            .valor(2, fechas[c])
            .texto()
            .map(|s| s.trim().ends_with('F'))
            .unwrap_or(false);
        festivos.push(es);
    }
    Ok(DatosSemana {
        nuevo: false,
        turnos,
        disp,
        disp_rangos: vec![BTreeMap::new(); 8],
        densito,
        festivos,
        nombres_esp,
        desconocidos: desconocidos.keys().cloned().collect(),
        desconocidos_detalle: desconocidos,
        dias: semana[1..].to_vec(),
        catalogo: crate::catalogo::CatalogoLibro::default(),
    })
}

fn leer_mensual_nuevo(
    libro: &LibroMensual,
    lunes: NaiveDate,
) -> Result<DatosSemana, ErrorPlanilla> {
    let catalogo = leer_catalogo(libro, ignorar(true));
    if catalogo.codigos.is_empty() {
        let error = catalogo
            .avisos
            .iter()
            .find(|a| a.tipo == "error")
            .map(|a| a.mensaje.clone())
            .unwrap_or_else(|| "La hoja 'Horarios' no tiene turnos legibles.".to_string());
        return Err(ErrorPlanilla(error));
    }
    let fechas = fechas_de_hoja(&libro.cambios);
    let semana: Vec<NaiveDate> = (-1..7).map(|d| lunes + chrono::Duration::days(d)).collect();
    let mut turnos: Vec<Vec<Turno>> = vec![Vec::new(); 8];
    let mut disp: Vec<BTreeMap<String, String>> = vec![BTreeMap::new(); 8];
    let mut disp_rangos: Vec<BTreeMap<String, Vec<(i32, i32, String)>>> = vec![BTreeMap::new(); 8];
    let mut densito: Vec<Vec<String>> = vec![Vec::new(); 8];
    let mut desconocido_detalle: BTreeMap<String, Vec<(String, NaiveDate)>> = BTreeMap::new();
    let mut nombres_esp: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let (por_fecha, esp_av) = leer_disponibilidades(libro.disponibilidad.as_ref());
    for r in 4..=libro.cambios.max_fila() {
        let Some(nombre) = libro.cambios.valor(r, 5).texto() else {
            break;
        };
        if nombre.trim().is_empty() {
            break;
        }
        let nombre = nombre.trim().to_string();
        let entry = nombres_esp.entry(nombre.clone()).or_default();
        for c in [3usize, 4usize] {
            if let Some(e) = libro.cambios.valor(r, c).texto() {
                if !e.trim().is_empty() {
                    entry.insert(e.trim().to_string());
                }
            }
        }
        for (i, d) in semana.iter().enumerate() {
            let Some(c) = fechas.get(d) else {
                continue;
            };
            let Some(v) = libro.cambios.valor(r, *c).texto() else {
                continue;
            };
            for p in v.split('/').map(norm_codigo) {
                if p.is_empty() || ignorar(true).contains(p.as_str()) {
                    continue;
                }
                if let Some(def) = catalogo.codigos.get(&p) {
                    for t in &def.tramos {
                        turnos[i].push(Turno {
                            servicio: def.srv.clone(),
                            inicio: t.0,
                            fin: t.1,
                            remoto: def.remoto,
                            nombre: nombre.clone(),
                        });
                    }
                    if def.srv == "DENSITO" && !densito[i].iter().any(|x| x == &nombre) {
                        densito[i].push(nombre.clone());
                    }
                } else if i > 0 {
                    desconocido_detalle
                        .entry(p)
                        .or_default()
                        .push((nombre.clone(), semana[i]));
                }
            }
        }
    }
    for (nombre, esp) in esp_av {
        nombres_esp.entry(nombre).or_default().extend(esp);
    }
    for (i, d) in semana.iter().enumerate() {
        let mut servicios: BTreeSet<String> = BTreeSet::new();
        if let Some(m) = por_fecha.get(d) {
            servicios.extend(m.keys().cloned());
        }
        if let Some(m) = por_fecha.get(&(*d - chrono::Duration::days(1))) {
            servicios.extend(m.keys().cloned());
        }
        for srv in servicios {
            let ventanas = ventanas_dia(&por_fecha, *d, &srv);
            if ventanas.is_empty() {
                continue;
            }
            if srv != "DENSITO" {
                let mut nombres: Vec<String> = Vec::new();
                for (_, _, n) in &ventanas {
                    if !nombres.contains(n) {
                        nombres.push(n.clone());
                    }
                }
                disp[i].insert(srv.clone(), nombres.join(" / "));
            }
            disp_rangos[i].insert(srv, ventanas);
        }
    }
    let mut festivos = Vec::with_capacity(7);
    for d in &semana[1..] {
        let es = fechas
            .get(d)
            .and_then(|c| libro.cambios.valor(2, *c).texto())
            .map(|s| s.trim().ends_with('F'))
            .unwrap_or(false);
        festivos.push(es);
    }
    Ok(DatosSemana {
        nuevo: true,
        turnos,
        disp,
        disp_rangos,
        densito,
        festivos,
        nombres_esp,
        desconocidos: desconocido_detalle.keys().cloned().collect(),
        desconocidos_detalle: desconocido_detalle,
        dias: semana[1..].to_vec(),
        catalogo,
    })
}

// --------------------------------------------------------------- filas del día

pub fn linea_legacy(
    turnos: &[(i32, i32, bool, String)],
    slots: &[(i32, i32, bool)],
    disp_ant: Option<&str>,
    disp_hoy: Option<&str>,
    dia_completo: (&str, &str),
) -> Vec<(String, Option<String>, Option<String>, &'static str)> {
    if turnos.is_empty()
        && slots.is_empty()
        && (disp_ant.is_none() || disp_hoy.is_none() || disp_ant == disp_hoy)
    {
        return vec![(
            dia_completo.0.to_string(),
            disp_hoy.or(disp_ant).map(str::to_string),
            Some(dia_completo.1.to_string()),
            "disp",
        )];
    }
    let mut filas: Vec<(
        (i32, i32),
        String,
        Option<String>,
        Option<String>,
        &'static str,
    )> = Vec::new();
    let mut ordenados = turnos.to_vec();
    ordenados.sort_by(|x, y| (x.0, x.1, &x.3).cmp(&(y.0, y.1, &y.3)));
    for (a, b, rem, n) in &ordenados {
        filas.push((
            (if *rem { 2 } else { 1 }, *a),
            franja(*a, *b),
            Some(n.clone()),
            if *rem { Some("Remoto".into()) } else { None },
            if *rem { "remoto" } else { "turno" },
        ));
    }
    for (a, b, rem) in slots {
        let cubierto = turnos
            .iter()
            .any(|(ta, tb, trem, _)| ta == a && tb == b && (*trem || !*rem));
        if !cubierto {
            filas.push((
                (if *rem { 2 } else { 1 }, *a),
                franja(*a, *b),
                None,
                if *rem { Some("Remoto".into()) } else { None },
                if *rem { "remoto" } else { "turno" },
            ));
        }
    }
    let mut cubiertos: Vec<(i32, i32)> = turnos
        .iter()
        .map(|(a, b, _, _)| (*a, (*b).min(24)))
        .collect();
    cubiertos.sort();
    let mut huecos: Vec<(i32, i32)> = Vec::new();
    let mut t0 = 0;
    for (a, b) in cubiertos {
        if a > t0 {
            huecos.push((t0, a));
        }
        t0 = t0.max(b);
    }
    if t0 < 24 {
        huecos.push((t0, 24));
    }
    let mut tramos: Vec<(i32, i32, Option<String>)> = Vec::new();
    for (a, b) in huecos {
        if a < 7 && 7 < b {
            tramos.push((a, 7, disp_ant.map(str::to_string)));
            tramos.push((7, b, disp_hoy.map(str::to_string)));
        } else {
            let n = if b <= 7 { disp_ant } else { disp_hoy };
            tramos.push((a, b, n.map(str::to_string)));
        }
    }
    let mut unidos: Vec<(i32, i32, Option<String>)> = Vec::new();
    for (a, b, n) in tramos {
        if let Some(last) = unidos.last_mut() {
            if last.1 == a && last.2 == n {
                last.1 = b;
                continue;
            }
        }
        unidos.push((a, b, n));
    }
    for (a, b, n) in unidos {
        filas.push((
            (if a == 0 { 0 } else { 3 }, a),
            franja(a, b),
            n,
            Some("Disponibilidad".into()),
            "disp",
        ));
    }
    filas.sort_by(|x, y| x.0.cmp(&y.0));
    filas
        .into_iter()
        .map(|(_, fr, n, et, t)| (fr, n, et, t))
        .collect()
}

pub fn linea_con_ventanas(
    turnos: &[(i32, i32, bool, String)],
    ventanas: &[(i32, i32, String)],
    dia_completo: Option<(&str, &str)>,
    limite: (i32, i32),
) -> Vec<(String, Option<String>, Option<String>, &'static str)> {
    let mut filas: Vec<(i32, (String, Option<String>, Option<String>, &'static str))> = Vec::new();
    let mut ordenados = turnos.to_vec();
    ordenados.sort_by(|x, y| (x.0, x.1, x.2, &x.3).cmp(&(y.0, y.1, y.2, &y.3)));
    for (a, b, rem, n) in &ordenados {
        let etiqueta = if *rem { Some("Remoto".into()) } else { None };
        filas.push((
            *a,
            (
                franja(*a, *b),
                Some(n.clone()),
                etiqueta,
                if *rem { "remoto" } else { "turno" },
            ),
        ));
    }
    let (lo, hi) = limite;
    let mut cubierto: Vec<(i32, i32)> = turnos
        .iter()
        .filter(|(a, b, _, _)| *b > lo && *a < hi)
        .map(|(a, b, _, _)| ((*a).max(lo), (*b).min(hi)))
        .collect();
    cubierto.sort();
    let mut huecos: Vec<(i32, i32)> = Vec::new();
    let mut cursor = lo;
    for (a, b) in cubierto {
        if a > cursor {
            huecos.push((cursor, a));
        }
        cursor = cursor.max(b);
    }
    if cursor < hi {
        huecos.push((cursor, hi));
    }
    for (ga, gb) in huecos {
        let mut puntos: Vec<i32> = vec![ga, gb];
        for (wa, wb, _) in ventanas {
            if *wb <= ga || *wa >= gb {
                continue;
            }
            puntos.push((*wa).max(ga));
            puntos.push((*wb).min(gb));
        }
        puntos.sort();
        puntos.dedup();
        let mut tramos: Vec<(i32, i32, Vec<String>)> = Vec::new();
        for par in puntos.windows(2) {
            let (p, q) = (par[0], par[1]);
            if q <= p {
                continue;
            }
            let mut nombres: Vec<String> = Vec::new();
            for (wa, wb, n) in ventanas {
                if *wa <= p && *wb >= q && !nombres.contains(n) {
                    nombres.push(n.clone());
                }
            }
            if let Some(last) = tramos.last_mut() {
                if last.1 == p && last.2 == nombres {
                    last.1 = q;
                    continue;
                }
            }
            tramos.push((p, q, nombres));
        }
        for (p, q, nombres) in tramos {
            if !nombres.is_empty() {
                filas.push((
                    p,
                    (
                        franja(p, q),
                        Some(nombres.join(" / ")),
                        Some("Disponibilidad".into()),
                        "disp",
                    ),
                ));
            } else if let Some((texto, etiqueta)) = dia_completo {
                if p == 0 && q == 24 {
                    filas.push((
                        p,
                        (texto.to_string(), None, Some(etiqueta.to_string()), "disp"),
                    ));
                } else {
                    filas.push((
                        p,
                        (franja(p, q), None, Some("Disponibilidad".into()), "disp"),
                    ));
                }
            } else {
                filas.push((
                    p,
                    (franja(p, q), None, Some("Disponibilidad".into()), "disp"),
                ));
            }
        }
    }
    filas.sort_by(|x, y| {
        (x.0, if x.1 .3 != "disp" { 0 } else { 1 })
            .cmp(&(y.0, if y.1 .3 != "disp" { 0 } else { 1 }))
    });
    filas.into_iter().map(|(_, f)| f).collect()
}

pub const DIA_COMPLETO_DEF: (&str, &str) = ("12:00 am - 11:59 pm (24h)", "Disponibilidad");

pub fn filas_servicio(
    datos: &DatosSemana,
    srv: &str,
    d: usize,
) -> Vec<(String, Option<String>, Option<String>, &'static str)> {
    if datos.nuevo {
        return filas_servicio_nuevo(datos, srv, d);
    }
    let i = d + 1;
    let habil = d < 5 && !datos.festivos[d];
    let turnos: Vec<(i32, i32, bool, String)> = datos.turnos[i]
        .iter()
        .filter(|t| t.servicio == srv)
        .map(|t| (t.inicio, t.fin, t.remoto, t.nombre.clone()))
        .collect();
    let disp_hoy = datos.disp[i].get(srv).cloned();
    if let Some(slots) = catalogo_slots(srv) {
        let slots_dia: Vec<(i32, i32, bool)> = if habil { slots } else { vec![] };
        return linea_legacy(
            &turnos,
            &slots_dia,
            datos.disp[i - 1].get(srv).map(|s| s.as_str()),
            disp_hoy.as_deref(),
            dia_completo(srv),
        );
    }
    if srv == "CARDIO" {
        let mut filas: Vec<(String, Option<String>, Option<String>, &'static str)> = turnos
            .iter()
            .map(|(a, b, _, n)| {
                (
                    franja(*a, *b),
                    Some(n.clone()),
                    Some("CORAZON".into()),
                    "turno",
                )
            })
            .collect();
        filas.push((
            "Disponibilidad".into(),
            disp_hoy,
            Some("Disponibilidad Corazon".into()),
            "disp",
        ));
        return filas;
    }
    if srv == "MAMA" {
        let mut filas: Vec<(String, Option<String>, Option<String>, &'static str)> = turnos
            .iter()
            .map(|(a, b, _, n)| (franja(*a, *b), Some(n.clone()), None, "turno"))
            .collect();
        if habil {
            for (a, b) in [(7, 13), (13, 19)] {
                if !turnos.iter().any(|(ta, tb, _, _)| *ta == a && *tb == b) {
                    filas.push((franja(a, b), None, None, "turno"));
                }
            }
            // En Python el sort es estable por esta clave: la mañana primero.
            filas.sort_by_key(|f| f.0 != franja(7, 13));
        }
        if disp_hoy.is_some() || !habil {
            filas.push((
                "Disponibilidad".into(),
                disp_hoy,
                Some("Disponibilidad Resonancia Mama".into()),
                "disp",
            ));
        }
        return filas;
    }
    if srv == "DENSITO" {
        let nombres = if datos.densito[i].is_empty() {
            None
        } else {
            Some(datos.densito[i].join(" / "))
        };
        return vec![("7:00 am - 7:00 pm".into(), nombres, None, "turno")];
    }
    Vec::new()
}

fn catalogo_slots(srv: &str) -> Option<Vec<(i32, i32, bool)>> {
    crate::catalogo::slots_legacy(srv)
}

fn dia_completo(srv: &str) -> (&'static str, &'static str) {
    if srv == "TORAX" {
        ("Disponibilidad", "Disponibilidad Torax")
    } else {
        DIA_COMPLETO_DEF
    }
}

fn filas_servicio_nuevo(
    datos: &DatosSemana,
    srv: &str,
    d: usize,
) -> Vec<(String, Option<String>, Option<String>, &'static str)> {
    let i = d + 1;
    let habil = d < 5 && !datos.festivos[d];
    let turnos: Vec<(i32, i32, bool, String)> = datos.turnos[i]
        .iter()
        .filter(|t| t.servicio == srv)
        .map(|t| (t.inicio, t.fin, t.remoto, t.nombre.clone()))
        .collect();
    let ventanas = datos.disp_rangos[i].get(srv).cloned().unwrap_or_default();
    if matches!(srv, "NEURO" | "MSK" | "ABD" | "TORAX") {
        let dc = dia_completo(srv);
        return linea_con_ventanas(&turnos, &ventanas, Some(dc), (0, 24));
    }
    if srv == "CARDIO" {
        let mut filas: Vec<(String, Option<String>, Option<String>, &'static str)> = turnos
            .iter()
            .map(|(a, b, _, n)| {
                (
                    franja(*a, *b),
                    Some(n.clone()),
                    Some("CORAZON".into()),
                    "turno",
                )
            })
            .collect();
        filas.push((
            "Disponibilidad".into(),
            datos.disp[i].get(srv).cloned(),
            Some("Disponibilidad Corazon".into()),
            "disp",
        ));
        return filas;
    }
    if srv == "MAMA" {
        let mut filas: Vec<(String, Option<String>, Option<String>, &'static str)> = turnos
            .iter()
            .map(|(a, b, _, n)| (franja(*a, *b), Some(n.clone()), None, "turno"))
            .collect();
        if habil {
            for (a, b) in [(7, 13), (13, 19)] {
                if !turnos.iter().any(|(ta, tb, _, _)| *ta == a && *tb == b) {
                    filas.push((franja(a, b), None, None, "turno"));
                }
            }
            filas.sort_by_key(|f| f.0 != franja(7, 13));
        }
        if datos.disp[i].get(srv).is_some() || !habil {
            filas.push((
                "Disponibilidad".into(),
                datos.disp[i].get(srv).cloned(),
                Some("Disponibilidad Resonancia Mama".into()),
                "disp",
            ));
        }
        return filas;
    }
    if srv == "DENSITO" {
        return linea_con_ventanas(&turnos, &ventanas, None, (7, 19));
    }
    Vec::new()
}
