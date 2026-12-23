use chrono::{Datelike, Duration, NaiveDate, Weekday};

pub const MESES: [&str; 12] = [
    "ENERO",
    "FEBRERO",
    "MARZO",
    "ABRIL",
    "MAYO",
    "JUNIO",
    "JULIO",
    "AGOSTO",
    "SEPTIEMBRE",
    "OCTUBRE",
    "NOVIEMBRE",
    "DICIEMBRE",
];
pub const MESES_CORTOS: [&str; 12] = [
    "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic",
];
pub const MESES_LARGOS: [&str; 12] = [
    "enero",
    "febrero",
    "marzo",
    "abril",
    "mayo",
    "junio",
    "julio",
    "agosto",
    "septiembre",
    "octubre",
    "noviembre",
    "diciembre",
];
pub const DIAS: [&str; 7] = ["Lun", "Mar", "Mié", "Jue", "Vie", "Sáb", "Dom"];
pub const DIAS_LARGOS: [&str; 7] = [
    "lunes",
    "martes",
    "miércoles",
    "jueves",
    "viernes",
    "sábado",
    "domingo",
];

/// Mismo formato que la app: 7 -> "7:00 am", 0 -> "12:00 am", >=24 -> "11:59 pm".
pub fn hora(h: i32) -> String {
    if h >= 24 {
        return "11:59 pm".to_string();
    }
    let h12 = (h - 1).rem_euclid(12) + 1;
    let ampm = if h < 12 { "am" } else { "pm" };
    format!("{h12}:00 {ampm}")
}

pub fn franja(a: i32, b: i32) -> String {
    format!("{} - {}", hora(a), hora(b))
}

pub fn indice_dia(d: NaiveDate) -> usize {
    d.weekday().num_days_from_monday() as usize
}

pub fn nombre_semana(lunes: NaiveDate) -> String {
    let dom = lunes + Duration::days(6);
    format!(
        "SEMANA {} AL {} DE {}",
        lunes.day(),
        dom.day(),
        MESES[dom.month0() as usize]
    )
}

pub fn semana_texto(lunes: NaiveDate) -> String {
    let dom = lunes + Duration::days(6);
    let ini = if lunes.month() == dom.month() {
        format!("{}", lunes.day())
    } else {
        format!("{} {}", lunes.day(), MESES_CORTOS[lunes.month0() as usize])
    };
    format!(
        "{ini} – {} {} {}",
        dom.day(),
        MESES_CORTOS[dom.month0() as usize],
        dom.year()
    )
}

pub fn semana_por_defecto(lunes: &[NaiveDate], hoy: NaiveDate) -> NaiveDate {
    let esta = hoy - Duration::days(indice_dia(hoy) as i64);
    lunes
        .iter()
        .copied()
        .find(|l| *l >= esta)
        .unwrap_or_else(|| *lunes.last().expect("sin lunes"))
}

pub fn fecha_corta(f: NaiveDate) -> String {
    format!("{} {:02}/{:02}", DIAS[indice_dia(f)], f.day(), f.month())
}

/// Nombre del archivo de semana con sufijo v2, v3… evitando los ya usados.
pub fn ruta_libre(existentes: &[String], lunes: NaiveDate) -> String {
    let base = nombre_semana(lunes);
    let primero = format!("{base}.xlsx");
    if !existentes.iter().any(|n| n == &primero) {
        return primero;
    }
    let mut n = 2;
    loop {
        let nombre = format!("{base} v{n}.xlsx");
        if !existentes.iter().any(|x| x == &nombre) {
            return nombre;
        }
        n += 1;
    }
}

/// Fecha de Excel (1900) para escribir como número con estilo de fecha.
pub fn serial_excel(fecha: NaiveDate) -> f64 {
    let base = NaiveDate::from_ymd_opt(1899, 12, 30).unwrap();
    (fecha - base).num_days() as f64
}

pub fn lunes_de_semana(d: NaiveDate) -> NaiveDate {
    d - Duration::days(indice_dia(d) as i64)
}

pub fn es_fin_de_semana(d: NaiveDate) -> bool {
    matches!(d.weekday(), Weekday::Sat | Weekday::Sun)
}
