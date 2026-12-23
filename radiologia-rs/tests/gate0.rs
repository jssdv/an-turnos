use calamine::Reader;
use std::path::Path;

#[test]
fn gate_roundtrip_template_and_read_example() {
    let template = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("an")
        .join("radiologia")
        .join("plantilla_semana.xlsx");
    let libro = umya_spreadsheet::reader::xlsx::read(&template).unwrap();
    assert!(libro.sheet_by_name("Lectura - Neuro").is_ok());
    let out = std::env::temp_dir().join("radiologia_gate_roundtrip.xlsx");
    umya_spreadsheet::writer::xlsx::write(&libro, &out).unwrap();
    let releido = umya_spreadsheet::reader::xlsx::read(&out).unwrap();
    assert!(releido.sheet_by_name("Ecografía - ECO").is_ok());
    drop(out);
}

#[test]
fn gate_read_example_with_calamine() {
    let ejemplo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("ejemplos")
        .join("radiologia")
        .join("Asignación Radiólogos Enero 2027.xlsx");
    let mut wb = calamine::open_workbook_auto(&ejemplo).unwrap();
    let hojas = wb.sheet_names();
    assert!(hojas.contains(&"Cambios Enero 2027".to_string()));
    let rango = wb.worksheet_range("Cambios Enero 2027").unwrap();
    println!(
        "start {:?} rows {} cols {}",
        rango.start(),
        rango.height(),
        rango.width()
    );
}
