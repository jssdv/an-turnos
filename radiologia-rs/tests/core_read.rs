use std::path::PathBuf;

use chrono::{Datelike, Duration, NaiveDate};
use radiologia_core::{catalogo, mensual, tiempo};

fn ejemplo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("ejemplos")
        .join("radiologia")
        .join("Asignación Radiólogos Enero 2027.xlsx")
}

fn octubre() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("ejemplos")
        .join("radiologia")
        .join("Cuadro Octubre 2026 (prueba con fechas).xlsx")
}

fn fecha(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

#[test]
fn enero_2027_se_lee_como_formato_nuevo() {
    let libro = mensual::LibroMensual::desde_archivo(&ejemplo()).unwrap();
    assert!(libro.nuevo);
    assert_eq!(libro.cambios.nombre, "Cambios Enero 2027");
    assert_eq!(
        mensual::lunes_disponibles(&libro),
        vec![
            fecha(2027, 1, 4),
            fecha(2027, 1, 11),
            fecha(2027, 1, 18),
            fecha(2027, 1, 25)
        ]
    );
    let fechas = mensual::fechas_de_hoja(&libro.cambios);
    assert!(fechas.contains_key(&fecha(2027, 1, 4)));
    assert_eq!(fechas[&fecha(2027, 1, 11)], 18);
    for lunes in mensual::lunes_disponibles(&libro) {
        let d = mensual::leer_mensual(&libro, lunes).unwrap();
        assert!(d.nuevo);
        assert!(d.desconocidos.is_empty(), "{:?}", d.desconocidos);
        assert_eq!(
            d.dias,
            (0..7)
                .map(|k| lunes + Duration::days(k))
                .collect::<Vec<_>>()
        );
        let festivos = d.festivos.iter().filter(|x| **x).count();
        assert_eq!(festivos, usize::from(lunes == fecha(2027, 1, 11)));
    }
}

#[test]
fn enero_2027_turnos_y_disponibilidad() {
    let libro = mensual::LibroMensual::desde_archivo(&ejemplo()).unwrap();
    let d = mensual::leer_mensual(&libro, fecha(2027, 1, 4)).unwrap();
    let lunes = &d.turnos[1];
    assert!(lunes.iter().any(|t| t.servicio == "NEURO"
        && t.inicio == 7
        && t.fin == 19
        && t.nombre == "Meneses Payan, Carlos Armando"));
    assert!(lunes.iter().any(|t| t.servicio == "URG"
        && t.inicio == 7
        && t.fin == 12
        && t.nombre == "Buritica Saucedo, Jaime Humberto"));
    assert!(lunes.iter().any(|t| t.servicio == "URG"
        && t.inicio == 19
        && t.fin == 31
        && t.nombre == "Santacruz Carmen, Sebastián"));
    let jueves = &d.turnos[4];
    assert!(jueves
        .iter()
        .any(|t| t.servicio == "DENSITO" && t.inicio == 7 && t.fin == 13));
    assert!(jueves.iter().any(|t| t.servicio == "MSK"
        && t.inicio == 7
        && t.fin == 13
        && t.nombre == "Muñoz Burbano, Sandra Patricia"));
    assert!(jueves.iter().any(|t| t.servicio == "ECO4"
        && t.inicio == 14
        && t.fin == 19
        && t.nombre == "Muñoz Burbano, Sandra Patricia"));
    let r = &d.disp_rangos[1]["NEURO"];
    assert!(r.contains(&(19, 24, "Muñoz Insignares, Alejandro".into())));
    assert!(d.disp_rangos[2]["NEURO"].contains(&(0, 7, "Muñoz Insignares, Alejandro".into())));
    let sab = &d.disp_rangos[6]["NEURO"];
    assert!(sab.contains(&(13, 24, "Contreras Motta, Luis Alvaro".into())));
    assert!(!sab.iter().any(|(a, _, _)| (7..13).contains(a)));
    assert!(d.disp_rangos[7]["NEURO"].contains(&(0, 24, "Contreras Motta, Luis Alvaro".into())));
    assert!(d.disp_rangos[1]["DENSITO"].contains(&(7, 19, "Rojas Pedraza, Lina Katherine".into())));
    assert!(d.disp[1].contains_key("PROCED"));
}

#[test]
fn octubre_2026_sigue_siendo_formato_antiguo() {
    let libro = mensual::LibroMensual::desde_archivo(&octubre()).unwrap();
    assert!(!libro.nuevo);
    assert_eq!(
        mensual::lunes_disponibles(&libro),
        vec![
            fecha(2026, 10, 5),
            fecha(2026, 10, 12),
            fecha(2026, 10, 19),
            fecha(2026, 10, 26)
        ]
    );
    let d = mensual::leer_mensual(&libro, fecha(2026, 10, 12)).unwrap();
    assert_eq!(d.festivos.iter().filter(|x| **x).count(), 1);
    assert!(d.turnos[1]
        .iter()
        .any(|t| t.nombre.starts_with("Muñoz Insignares")));
    // Formato y helpers.
    assert_eq!(
        tiempo::nombre_semana(fecha(2027, 1, 4)),
        "SEMANA 4 AL 10 DE ENERO"
    );
    assert_eq!(tiempo::franja(19, 24), "7:00 pm - 11:59 pm");
    assert_eq!(tiempo::franja(7, 12), "7:00 am - 12:00 pm");
    assert_eq!(
        tiempo::semana_texto(fecha(2026, 10, 12)),
        "12 – 18 oct 2026"
    );
    assert!(catalogo::codigo(true, "CURG").is_some());
    assert!(catalogo::codigo(false, "MURG").is_some());
}

#[test]
fn muestra_filas_de_neuro_sin_inventar_disponibilidad() {
    let libro = mensual::LibroMensual::desde_archivo(&ejemplo()).unwrap();
    let d = mensual::leer_mensual(&libro, fecha(2027, 1, 4)).unwrap();
    let sabado = mensual::filas_servicio(&d, "NEURO", 5);
    assert_eq!(sabado[0].0, "12:00 am - 7:00 am");
    assert_eq!(sabado[0].1.as_deref(), Some("Contreras Motta, Luis Alvaro"));
    assert_eq!(sabado[1].0, "7:00 am - 1:00 pm");
    assert_eq!(sabado[1].1.as_deref(), Some("Muñoz Insignares, Alejandro"));
    assert_eq!(sabado[2].0, "1:00 pm - 11:59 pm");
    assert_eq!(sabado[2].3, "disp");
    let domingo = mensual::filas_servicio(&d, "NEURO", 6);
    assert_eq!(domingo.len(), 1);
    assert_eq!(domingo[0].3, "disp");
    let jueves = mensual::filas_servicio(&d, "DENSITO", 3);
    assert_eq!(jueves.len(), 2);
    assert_eq!(jueves[0].0, "7:00 am - 1:00 pm");
    assert_eq!(jueves[1].1.as_deref(), Some("Forero…"));
    let _ = Datelike::weekday(&fecha(2027, 1, 4));
}
