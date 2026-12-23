use std::path::PathBuf;

use chrono::NaiveDate;
use radiologia_core::{analisis, consulta, mensual, preview, semana};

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

fn f(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

#[test]
fn alertas_revision_equidad_y_resumen_enero() {
    let libro = mensual::LibroMensual::desde_archivo(&ejemplo()).unwrap();
    let lunes = f(2027, 1, 4);
    let (wb, resumen, datos) = semana::construir(&libro, lunes).unwrap();
    let alertas = analisis::alertas(&libro, lunes);
    assert!(
        alertas.is_empty(),
        "las tablas del libro de enero dan 0 OJO"
    );
    let revision = analisis::revisar_cuadro(&datos);
    assert_eq!(revision.len(), 1);
    assert!(revision[0].2.contains("Nombre incompleto"));
    assert_eq!(resumen.pendientes.len(), 36);
    let eq = analisis::equidad(&libro, Some(lunes));
    let m = eq
        .iter()
        .find(|e| e.medico == "Meneses Payan, Carlos Armando")
        .unwrap();
    assert_eq!(
        (m.jornada, m.mes, m.meta, m.pendiente, m.semana),
        (Some(42.0), Some(65.0), Some(49.0), Some(-16.0), Some(30.0))
    );
    let mu = eq
        .iter()
        .find(|e| e.medico == "Muñoz Insignares, Alejandro")
        .unwrap();
    assert_eq!((mu.semana, mu.disponibilidades), (Some(47.0), 8.0));
    let ag = analisis::agenda_por_medico(&datos);
    assert_eq!(ag.len(), 26);
    let texto = analisis::texto_agenda(
        "Muñoz Insignares, Alejandro",
        &ag["Muñoz Insignares, Alejandro"],
        lunes,
    );
    assert!(texto.contains("Disponibilidad Lectura Neuro") && texto.contains("día siguiente"));
    assert!(analisis::ics("Muñoz", &ag["Muñoz Insignares, Alejandro"]).contains("BEGIN:VCALENDAR"));
    let res = analisis::resumen_semana(
        lunes,
        &datos,
        &resumen,
        &alertas,
        &revision,
        ag.len(),
        None,
        None,
        None,
    );
    assert_eq!(res["semana"], "Semana del 4 de enero al 10 de enero");
    assert_eq!(res["tarjetas"][0]["valor"], 36);
    assert_eq!(res["tarjetas"][3]["valor"], "—");
    assert!(res["tarjetas"]
        .as_array()
        .unwrap()
        .iter()
        .any(|t| t["titulo"] == "Festivos"));
    let _ = wb;
}

#[test]
fn detalle_json_y_previa_enero() {
    let libro = mensual::LibroMensual::desde_archivo(&ejemplo()).unwrap();
    let lunes = f(2027, 1, 4);
    let calc = consulta::calcular(&libro, lunes, None).unwrap();
    let detalle = consulta::detalle_json(&libro, lunes, &calc);
    assert!(detalle["alertas"]["descanso"]
        .as_array()
        .unwrap()
        .is_empty());
    assert_eq!(
        detalle["control"]["discrepancias_reglas"]
            .as_array()
            .unwrap()
            .len(),
        0
    );
    assert_eq!(
        detalle["control"]["reglas_libro"]["turg"]
            .as_array()
            .unwrap()
            .len(),
        0
    );
    assert_eq!(detalle["equidad"].as_array().unwrap().len(), 24);
    assert_eq!(
        detalle["cambios"]["version_anterior"],
        serde_json::Value::Null
    );
    assert_eq!(detalle["resumen"]["festivos"], serde_json::json!([]));
    let prev = preview::previa(&calc.wb);
    assert_eq!(prev.len(), 6);
    assert_eq!(prev[0]["titulo"], "Ecografía");
    let textos: Vec<&str> = prev[0]["filas"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|f| f.as_array().unwrap().iter())
        .filter_map(|c| c["texto"].as_str())
        .collect();
    assert!(textos.contains(&"ENERO - ECOGRAFIA"));
    assert!(textos.contains(&"7:00 am - 12:00 pm"));
    assert!(textos.contains(&"lunes 4 ene"));
}

#[test]
fn comparar_libro_contra_version_anterior() {
    let libro = mensual::LibroMensual::desde_archivo(&ejemplo()).unwrap();
    let lunes = f(2027, 1, 4);
    let (viejo, _, _) = semana::construir(&libro, lunes).unwrap();
    let (mut nuevo, _, _) = semana::construir(&libro, lunes).unwrap();
    // Editar una celda de nombres del libro nuevo (columna F = lunes).
    nuevo
        .sheet_by_name_mut("Ecografía - ECO")
        .unwrap()
        .cell_mut("F3")
        .set_value_string("Otro, Médico");
    let cambios = analisis::comparar_libros(&viejo, &mut nuevo, lunes);
    assert_eq!(cambios.len(), 1);
    assert!(cambios[0].contains("Otro, Médico"));
    assert!(cambios[0].contains("Lun 04/01"));
    assert!(nuevo.sheet_by_name("Cambios").is_ok());
    assert_eq!(nuevo.sheet_collection()[0].name(), "Cambios");
    // El cambio quedó marcado; el preview de Cambios lo incluye.
    let prev = preview::previa(&nuevo);
    assert_eq!(prev.last().unwrap()["titulo"], "Cambios");
    // Comparar el mismo libro contra sí mismo no produce cambios.
    let mut igual = semana::construir(&libro, lunes).unwrap().0;
    let mut base = semana::construir(&libro, lunes).unwrap().0;
    assert!(analisis::comparar_libros(&base, &mut igual, lunes).is_empty());
    let _ = &mut base;
}

#[test]
fn formato_antiguo_octubre_sigue_funcionando() {
    let libro = mensual::LibroMensual::desde_archivo(&octubre()).unwrap();
    let lunes = f(2026, 10, 12);
    let (_, resumen, datos) = semana::construir(&libro, lunes).unwrap();
    assert!(mensual::leer_mensual(&libro, lunes)
        .unwrap()
        .desconocidos
        .is_empty());
    assert_eq!(resumen.festivos, vec![lunes]);
    assert!(!datos.nuevo);
    // Los datos del mes que ya probaba la suite Python.
    let eq = analisis::equidad(&libro, Some(lunes));
    let meneses = eq.iter().find(|e| e.medico.starts_with("Meneses")).unwrap();
    assert_eq!((meneses.mes, meneses.jornada), (Some(151.0), Some(42.0)));
    let alertas = analisis::alertas(&libro, lunes);
    assert!(alertas
        .iter()
        .any(|a| a.2.contains("36 horas") && a.1.starts_with("Silva")));
    let ag = analisis::agenda_por_medico(&datos);
    let ramirez = &ag["Ramirez Mejía, Nestor Julián"];
    assert_eq!(
        ramirez
            .iter()
            .filter(|e| e.descripcion == "Lectura Neuro (remoto)")
            .count(),
        3
    );
    let prev = preview::previa(&semana::construir(&libro, lunes).unwrap().0);
    assert_eq!(prev.len(), 6);
}
