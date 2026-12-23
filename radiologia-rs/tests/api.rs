use std::path::PathBuf;
use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use radiologia_core::api::{crear_router, AppState};
use radiologia_core::db::Store;
use serde_json::Value;
use tower::ServiceExt;

const TOKEN: &str = "token-de-prueba";

fn ejemplo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("ejemplos")
        .join("radiologia")
        .join("Asignación Radiólogos Enero 2027.xlsx")
}

fn app() -> (Router, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::abrir(&dir.path().join("radiologia.db")).unwrap();
    let state = Arc::new(AppState {
        store,
        token: TOKEN.into(),
        ruta_datos: dir.path().to_path_buf(),
    });
    (crear_router(state), dir)
}

async fn pedir(
    app: &Router,
    metodo: &str,
    uri: &str,
    auth: bool,
    extras: &[(&str, &str)],
    body: Vec<u8>,
) -> (StatusCode, axum::http::HeaderMap, Vec<u8>) {
    let mut b = Request::builder().method(metodo).uri(uri);
    if auth {
        b = b.header("authorization", format!("Bearer {TOKEN}"));
    }
    for (k, v) in extras {
        b = b.header(*k, *v);
    }
    let req = b.body(Body::from(body)).unwrap();
    let resp = app.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let headers = resp.headers().clone();
    let bytes = resp
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes()
        .to_vec();
    (status, headers, bytes)
}

fn json(bytes: &[u8]) -> Value {
    serde_json::from_slice(bytes).unwrap()
}

#[tokio::test]
async fn flujo_completo_radiologia() {
    let (app, _dir) = app();
    assert_eq!(
        pedir(&app, "GET", "/api/salud", false, &[], vec![]).await.0,
        StatusCode::OK
    );
    assert_eq!(
        pedir(&app, "GET", "/api/areas/1/archivos", false, &[], vec![])
            .await
            .0,
        StatusCode::UNAUTHORIZED
    );

    let (st, _, b) = pedir(&app, "GET", "/api/areas/1/archivos", true, &[], vec![]).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(json(&b), serde_json::json!([]));

    let datos = std::fs::read(ejemplo()).unwrap();
    let (st, _, b) = pedir(
        &app,
        "POST",
        "/api/areas/1/archivos",
        true,
        &[("x-nombre-archivo", "enero.xlsx")],
        datos.clone(),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{}", String::from_utf8_lossy(&b));
    let id = json(&b)["id"].as_i64().unwrap();
    assert_eq!(json(&b)["tamano"].as_i64().unwrap(), datos.len() as i64);

    let (st, _, b) = pedir(
        &app,
        "POST",
        "/api/areas/1/archivos",
        true,
        &[("x-nombre-archivo", "malo.txt")],
        datos.clone(),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(json(&b)["detalle"], "Sube un archivo .xlsx.");
    let (st, _, b) = pedir(
        &app,
        "POST",
        "/api/areas/1/archivos",
        true,
        &[("x-nombre-archivo", "malo.xlsx")],
        b"hola".to_vec(),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        json(&b)["detalle"],
        "El archivo no es un Excel .xlsx válido (¿está protegido con contraseña?)."
    );

    let (st, _, b) = pedir(
        &app,
        "GET",
        &format!("/api/areas/1/archivos/{id}/semanas"),
        true,
        &[],
        vec![],
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let j = json(&b);
    assert_eq!(j["hoja"], "Cambios Enero 2027");
    let lunes: Vec<&str> = j["semanas"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["lunes"].as_str().unwrap())
        .collect();
    assert_eq!(
        lunes,
        vec!["2027-01-04", "2027-01-11", "2027-01-18", "2027-01-25"]
    );

    let base = format!("/api/areas/1/archivos/{id}/semanas/2027-01-04");
    let (st, _, b) = pedir(&app, "GET", &base, true, &[], vec![]).await;
    assert_eq!(st, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
    let d = json(&b);
    assert_eq!(
        d["resumen"]["semana"],
        "Semana del 4 de enero al 10 de enero"
    );
    assert_eq!(d["resumen"]["tarjetas"][0]["valor"], 36);
    let eq = d["equidad"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["medico"] == "Meneses Payan, Carlos Armando")
        .unwrap();
    assert_eq!(
        (
            eq["jornada"].as_i64(),
            eq["mes"].as_i64(),
            eq["meta"].as_i64(),
            eq["pendiente"].as_i64()
        ),
        (Some(42), Some(65), Some(49), Some(-16))
    );
    assert!(eq["semana"].is_i64());
    assert_eq!(d["cambios"]["version_anterior"], Value::Null);
    assert!(d["agendas"]
        .as_object()
        .unwrap()
        .contains_key("Meneses Payan, Carlos Armando"));

    let (st, _, b) = pedir(&app, "GET", &format!("{base}/previa"), true, &[], vec![]).await;
    assert_eq!(st, StatusCode::OK);
    let prev = json(&b);
    assert_eq!(prev.as_array().unwrap().len(), 6);
    assert_eq!(prev[0]["titulo"], "Ecografía");

    let (st, _, _) = pedir(
        &app,
        "GET",
        &format!("/api/areas/1/archivos/{id}/semanas/2027-01-05"),
        true,
        &[],
        vec![],
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);
    let (st, _, _) = pedir(
        &app,
        "GET",
        "/api/areas/1/archivos/9999/semanas",
        true,
        &[],
        vec![],
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    let (st, _, _) = pedir(
        &app,
        "GET",
        &format!("/api/areas/2/archivos/{id}/semanas"),
        true,
        &[],
        vec![],
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    let (st, h, b) = pedir(
        &app,
        "GET",
        &format!("{base}/agenda/0.ics"),
        true,
        &[],
        vec![],
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(h["content-type"]
        .to_str()
        .unwrap()
        .starts_with("text/calendar"));
    assert!(String::from_utf8_lossy(&b).starts_with("BEGIN:VCALENDAR"));
    let (st, _, _) = pedir(
        &app,
        "GET",
        &format!("{base}/agenda/99.ics"),
        true,
        &[],
        vec![],
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    let (st, h, b) = pedir(
        &app,
        "GET",
        &format!("{base}/agendas.zip"),
        true,
        &[],
        vec![],
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(h["content-type"], "application/zip");
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(&b)).unwrap();
    assert!(z.len() >= 48);
    assert!(z.by_index(0).unwrap().name().ends_with(".ics"));

    let (st, _, b) = pedir(&app, "POST", &format!("{base}/exportes"), true, &[], vec![]).await;
    assert_eq!(st, StatusCode::CREATED, "{}", String::from_utf8_lossy(&b));
    let ex1 = json(&b);
    assert_eq!(ex1["nombre_archivo"], "SEMANA 4 AL 10 DE ENERO.xlsx");
    assert_eq!(ex1["numero"], 1);
    assert_eq!(ex1["cambios"], 0);
    let (_, _, b) = pedir(&app, "POST", &format!("{base}/exportes"), true, &[], vec![]).await;
    let ex2 = json(&b);
    assert_eq!(ex2["nombre_archivo"], "SEMANA 4 AL 10 DE ENERO v2.xlsx");
    assert_eq!(ex2["numero"], 2);

    let (st, h, book) = pedir(
        &app,
        "GET",
        &format!(
            "/api/areas/1/periodos/{}/exportes/{}/descargar",
            ex1["periodo_id"], ex1["id"]
        ),
        true,
        &[],
        vec![],
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(h["content-disposition"]
        .to_str()
        .unwrap()
        .contains("SEMANA 4 AL 10 DE ENERO.xlsx"));
    assert!(book.starts_with(b"PK"));
    // La descarga consume el exporte; queda el v2 como versión anterior.
    let (_, _, b) = pedir(&app, "GET", &base, true, &[], vec![]).await;
    let d = json(&b);
    assert_eq!(
        d["cambios"]["version_anterior"],
        "SEMANA 4 AL 10 DE ENERO v2.xlsx"
    );

    let (st, _, b) = pedir(
        &app,
        "GET",
        &format!("/api/areas/1/equidad-meses?archivos={id}"),
        true,
        &[],
        vec![],
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(json(&b)["filas"].as_array().unwrap().len(), 24);
    let (st, _, _) = pedir(
        &app,
        "GET",
        "/api/areas/1/equidad-meses?archivos=malo",
        true,
        &[],
        vec![],
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    let (st, _, _) = pedir(
        &app,
        "DELETE",
        &format!("/api/areas/1/archivos/{id}"),
        true,
        &[],
        vec![],
    )
    .await;
    assert_eq!(st, StatusCode::NO_CONTENT);
    let (_, _, b) = pedir(&app, "GET", "/api/areas/1/archivos", true, &[], vec![]).await;
    assert_eq!(json(&b), serde_json::json!([]));
}

#[tokio::test]
async fn arquiva_zip_bomba_y_cuerpo_grande() {
    let (app, _dir) = app();
    // Un xlsx válido de nombre pero con zip que descomprime a más de 10 MB.
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut buf);
        z.start_file("relleno.bin", zip::write::SimpleFileOptions::default())
            .unwrap();
        std::io::Write::write_all(&mut z, &vec![0u8; 11 * 1024 * 1024]).unwrap();
        z.finish().unwrap();
    }
    let (st, _, b) = pedir(
        &app,
        "POST",
        "/api/areas/1/archivos",
        true,
        &[("x-nombre-archivo", "bomba.xlsx")],
        buf.into_inner(),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        json(&b)["detalle"],
        "El archivo es demasiado grande al abrirlo."
    );
}
