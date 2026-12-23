use std::path::PathBuf;

use chrono::NaiveDate;
use radiologia_core::{analisis, catalogo, control, mensual};

fn ejemplo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("ejemplos")
        .join("radiologia")
        .join("Asignación Radiólogos Enero 2027.xlsx")
}

fn f(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

#[test]
fn catalogo_y_control_del_libro_de_enero() {
    let libro = mensual::LibroMensual::desde_archivo(&ejemplo()).unwrap();
    let cat = catalogo::leer_catalogo(&libro, catalogo::ignorar(true));
    assert_eq!(cat.codigos["TC"].tramos, vec![(13, 19)]);
    assert_eq!(cat.codigos["MCJ"].tramos, vec![(7, 12)]);
    assert!(cat
        .avisos
        .iter()
        .any(|a| a.codigo == "TC" && a.tipo == "correccion"));
    assert!(cat
        .avisos
        .iter()
        .any(|a| a.codigo == "MDX" && a.tipo == "error"));
    let valor = control::control_semana(&libro, f(2027, 1, 4));
    assert_eq!(valor["catalogo"].as_array().unwrap().len(), 3);
    assert_eq!(valor["totales"].as_array().unwrap().len(), 1);
    assert_eq!(valor["totales"][0]["sin_valor"], true);
    assert_eq!(valor["reglas_libro"]["turg"].as_array().unwrap().len(), 0);
    assert_eq!(valor["discrepancias_reglas"].as_array().unwrap().len(), 0);
    assert_eq!(valor["chequeo"]["filas"].as_array().unwrap().len(), 3);
    assert!(!valor["chequeo_cobertura"].as_array().unwrap().is_empty());
}

#[test]
fn codigo_agregado_a_horarios_se_lee_sin_cambiar_codigo() {
    let mut libro = mensual::LibroMensual::desde_archivo(&ejemplo()).unwrap();
    let h = libro.horarios.as_mut().unwrap();
    for r in 2..=h.max_fila() {
        if h.valor(r, 2).texto().map(|s| s.trim()) == Some("TC") {
            h.fijar(r, 2, mensual::Celda::Texto("TXX".into()));
        }
    }
    for r in 2..=libro.nom_hrs.max_fila() {
        if libro.nom_hrs.valor(r, 3).texto().map(|s| s.trim()) == Some("TC") {
            libro
                .nom_hrs
                .fijar(r, 3, mensual::Celda::Texto("TXX".into()));
        }
    }
    let fechas = mensual::fechas_de_hoja(&libro.cambios);
    for r in 4..=27 {
        for c in fechas.values() {
            if let Some(v) = libro.cambios.valor(r, *c).texto() {
                if v.contains("TC") {
                    let nuevo = v
                        .split('/')
                        .map(|p| if p.trim() == "TC" { "TXX" } else { p })
                        .collect::<Vec<_>>()
                        .join("/");
                    libro.cambios.fijar(r, *c, mensual::Celda::Texto(nuevo));
                }
            }
        }
    }
    let cat = catalogo::leer_catalogo(&libro, catalogo::ignorar(true));
    assert!(cat.codigos.contains_key("TXX") && !cat.codigos.contains_key("TC"));
    assert_eq!(cat.codigos["TXX"].srv, "CARDIO");
    let datos = mensual::leer_mensual(&libro, f(2027, 1, 4)).unwrap();
    assert!(datos.desconocidos.is_empty());
    assert!(datos.turnos[1].iter().any(|t| t.servicio == "CARDIO"));
}

#[test]
fn diferencia_de_h_y_ojo_del_libro_se_reportan() {
    let mut libro = mensual::LibroMensual::desde_archivo(&ejemplo()).unwrap();
    let fechas = mensual::fechas_de_hoja(&libro.cambios);
    let c_h = fechas[&f(2027, 1, 10)] + 1;
    let original = libro.cambios.valor(4, c_h).numero().unwrap();
    libro
        .cambios
        .fijar(4, c_h, mensual::Celda::Numero(original + 1.0));
    let cat = catalogo::leer_catalogo(&libro, catalogo::ignorar(true));
    let difs = control::control_totales(&libro, &cat);
    assert!(difs.iter().any(|d| d["campo"] == "H 2027-01-04"));

    let mut libro = mensual::LibroMensual::desde_archivo(&ejemplo()).unwrap();
    let fechas = mensual::fechas_de_hoja(&libro.cambios);
    let c_fecha = fechas[&f(2027, 1, 4)];
    let tabla = (1..=libro.cambios.max_fila())
        .find(|r| {
            libro
                .cambios
                .valor(*r, 5)
                .texto()
                .map(|s| s.trim().to_lowercase())
                == Some("prueba turg".to_string())
        })
        .unwrap();
    libro
        .cambios
        .fijar(tabla + 1, c_fecha, mensual::Celda::Texto("OJO".into()));
    let alertas = analisis::alertas(&libro, f(2027, 1, 4));
    assert!(alertas.iter().any(|a| a.2.contains("prueba turg")));
    let valor = control::control_semana(&libro, f(2027, 1, 4));
    assert_eq!(valor["reglas_libro"]["turg"].as_array().unwrap().len(), 1);
    assert_eq!(valor["discrepancias_reglas"][0]["libro"], "OJO");
    assert_eq!(valor["discrepancias_reglas"][0]["calculado"], "OK");
}
