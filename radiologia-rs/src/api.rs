use std::collections::HashMap;
use std::io::{Cursor, Write};
use std::path::PathBuf;
use std::sync::Arc;

use axum::body::to_bytes;
use axum::extract::{Path, Query, Request, State};
use axum::http::header::{CONTENT_DISPOSITION, CONTENT_TYPE, LOCATION, SET_COOKIE};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use chrono::NaiveDate;
use percent_encoding::{percent_decode_str, utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};
use rust_embed::RustEmbed;
use serde::Serialize;
use serde_json::{json, Value};

use crate::analisis;
use crate::consulta;
use crate::db::Store;
use crate::mensual::{lunes_disponibles, LibroMensual};
use crate::preview;
use crate::semana;
use crate::tiempo::{nombre_semana, ruta_libre, semana_por_defecto, semana_texto};

pub const MAX_ARCHIVO: usize = 10 * 1024 * 1024;
pub const MAX_DESCOMPRIMIDO: u64 = 10 * 1024 * 1024;
const XLSX: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";

#[derive(RustEmbed)]
#[folder = "../web/dist-radiologia"]
struct Activos;

pub struct AppState {
    pub store: Store,
    pub token: String,
    pub ruta_datos: PathBuf,
}

pub struct ApiError {
    pub status: StatusCode,
    pub mensaje: String,
}

impl ApiError {
    pub fn nuevo(status: u16, mensaje: impl Into<String>) -> Self {
        ApiError {
            status: StatusCode::from_u16(status).unwrap_or(StatusCode::BAD_REQUEST),
            mensaje: mensaje.into(),
        }
    }
    fn unprocessable(msg: impl Into<String>) -> Self {
        Self::nuevo(422, msg)
    }
    fn not_found(msg: impl Into<String>) -> Self {
        Self::nuevo(404, msg)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status, Json(json!({"detalle": self.mensaje}))).into_response()
    }
}

type ApiResult = Result<Response, ApiError>;

fn ok<T: Serialize>(v: &T) -> ApiResult {
    Ok(Json(v).into_response())
}

fn exigir_area(area: i64) -> Result<(), ApiError> {
    if area == 1 {
        Ok(())
    } else {
        Err(ApiError::not_found("Área no encontrada"))
    }
}

fn cargar_libro(state: &AppState, id: i64) -> Result<(LibroMensual, Option<String>), ApiError> {
    let archivo = state
        .store
        .archivo(id)
        .map_err(err500)?
        .ok_or_else(|| ApiError::not_found("Archivo no encontrado"))?;
    let libro =
        LibroMensual::desde_bytes(&archivo.contenido).map_err(|e| ApiError::unprocessable(e.0))?;
    Ok((libro, Some(archivo.nombre)))
}

fn err500(e: impl std::fmt::Display) -> ApiError {
    ApiError::nuevo(500, format!("Error interno: {e}"))
}

fn lunes_valido(libro: &LibroMensual, texto: &str) -> Result<NaiveDate, ApiError> {
    let lunes = NaiveDate::parse_from_str(texto, "%Y-%m-%d").ok();
    match lunes {
        Some(l) if lunes_disponibles(libro).contains(&l) => Ok(l),
        _ => Err(ApiError::unprocessable(
            "La fecha debe ser un lunes del cuadro.",
        )),
    }
}

fn nombre_limpio(nombre: &str) -> String {
    let base = nombre.rsplit(['/', '\\']).next().unwrap_or(nombre).trim();
    base.chars().take(120).collect()
}

fn validar_xlsx(nombre: &str, datos: &[u8]) -> Result<String, ApiError> {
    let limpio = nombre_limpio(nombre);
    if !limpio.to_lowercase().ends_with(".xlsx") {
        return Err(ApiError::unprocessable("Sube un archivo .xlsx."));
    }
    if datos.len() > MAX_ARCHIVO {
        return Err(ApiError::nuevo(413, "El archivo pasa de 10 MB."));
    }
    if let Ok(mut z) = zip::ZipArchive::new(Cursor::new(datos)) {
        let mut total: u64 = 0;
        for i in 0..z.len() {
            if let Ok(f) = z.by_index_raw(i) {
                total = total.saturating_add(f.size());
            }
        }
        if total > MAX_DESCOMPRIMIDO {
            return Err(ApiError::unprocessable(
                "El archivo es demasiado grande al abrirlo.",
            ));
        }
    }
    let libro = LibroMensual::desde_bytes(datos).map_err(|e| ApiError::unprocessable(e.0))?;
    if lunes_disponibles(&libro).is_empty() {
        return Err(ApiError::unprocessable(
            "El cuadro no tiene ninguna semana completa (lunes a domingo).",
        ));
    }
    Ok(limpio)
}

fn cookies(headers: &HeaderMap) -> String {
    headers
        .get("cookie")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string()
}

fn autorizado(state: &AppState, headers: &HeaderMap) -> bool {
    let c = cookies(headers);
    if c.split(';')
        .any(|x| x.trim() == format!("rad_token={}", state.token))
    {
        return true;
    }
    if let Some(v) = headers.get("authorization").and_then(|v| v.to_str().ok()) {
        if v == format!("Bearer {}", state.token) {
            return true;
        }
    }
    headers.get("x-rad-token").and_then(|v| v.to_str().ok()) == Some(state.token.as_str())
}

async fn exigir_sesion(State(state): State<Arc<AppState>>, req: Request, next: Next) -> Response {
    if !autorizado(&state, req.headers()) {
        return ApiError::nuevo(401, "Sesión no válida.").into_response();
    }
    if !matches!(*req.method(), Method::GET | Method::HEAD | Method::OPTIONS) {
        if let Some(origin) = req.headers().get("origin").and_then(|v| v.to_str().ok()) {
            let host = req
                .headers()
                .get("host")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("");
            let esperado = format!("http://{host}");
            let esperado_local =
                format!("http://localhost:{}", host.rsplit(':').next().unwrap_or(""));
            if origin != esperado && origin != esperado_local {
                return ApiError::nuevo(403, "Origen no permitido.").into_response();
            }
        }
    }
    next.run(req).await
}

// ------------------------------------------------------------------ handlers

async fn salud() -> Json<Value> {
    Json(json!({"ok": true, "app": "AnRadiologia", "version": env!("CARGO_PKG_VERSION")}))
}

async fn listar_archivos(State(state): State<Arc<AppState>>, Path(area): Path<i64>) -> ApiResult {
    exigir_area(area)?;
    let filas = state.store.listar_archivos().map_err(err500)?;
    ok(&filas)
}

async fn subir_archivo(
    State(state): State<Arc<AppState>>,
    Path(area): Path<i64>,
    req: Request,
) -> ApiResult {
    exigir_area(area)?;
    let nombre = req
        .headers()
        .get("x-nombre-archivo")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let nombre = percent_decode_str(nombre).decode_utf8_lossy().to_string();
    let body = req.into_body();
    let bytes = match to_bytes(body, MAX_ARCHIVO + 1024).await {
        Ok(b) => b,
        Err(_) => return Err(ApiError::nuevo(413, "El archivo pasa de 10 MB.")),
    };
    let limpio = validar_xlsx(&nombre, &bytes)?;
    let fila = state
        .store
        .insertar_archivo(&limpio, &bytes)
        .map_err(err500)?;
    Ok((StatusCode::CREATED, Json(fila)).into_response())
}

async fn borrar_archivo(
    State(state): State<Arc<AppState>>,
    Path((area, id)): Path<(i64, i64)>,
) -> ApiResult {
    exigir_area(area)?;
    let borrado = state.store.borrar_archivo(id).map_err(err500)?;
    if !borrado {
        return Err(ApiError::not_found("Archivo no encontrado"));
    }
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn semanas(
    State(state): State<Arc<AppState>>,
    Path((area, id)): Path<(i64, i64)>,
) -> ApiResult {
    exigir_area(area)?;
    let (libro, _) = cargar_libro(&state, id)?;
    let lunes = lunes_disponibles(&libro);
    let hoy = chrono::Local::now().date_naive();
    let defecto = semana_por_defecto(&lunes, hoy);
    let obj = json!({
        "hoja": libro.cambios.nombre,
        "semanas": lunes.iter().map(|l| json!({"lunes": l.format("%Y-%m-%d").to_string(), "etiqueta": semana_texto(*l)})).collect::<Vec<_>>(),
        "defecto": defecto.format("%Y-%m-%d").to_string(),
    });
    ok(&obj)
}

async fn semana(
    State(state): State<Arc<AppState>>,
    Path((area, id, texto)): Path<(i64, i64, String)>,
) -> ApiResult {
    exigir_area(area)?;
    let (libro, _) = cargar_libro(&state, id)?;
    let lunes = lunes_valido(&libro, &texto)?;
    let previa = state.store.version_anterior(lunes).map_err(err500)?;
    let calc = consulta::calcular(
        &libro,
        lunes,
        previa
            .as_ref()
            .map(|p| (p.nombre.as_str(), p.contenido.as_slice())),
    )
    .map_err(|e| ApiError::unprocessable(e.0))?;
    let detalle = consulta::detalle_json(&libro, lunes, &calc);
    ok(&detalle)
}

async fn previa(
    State(state): State<Arc<AppState>>,
    Path((area, id, texto)): Path<(i64, i64, String)>,
) -> ApiResult {
    exigir_area(area)?;
    let (libro, _) = cargar_libro(&state, id)?;
    let lunes = lunes_valido(&libro, &texto)?;
    let previa = state.store.version_anterior(lunes).map_err(err500)?;
    let calc = consulta::calcular(
        &libro,
        lunes,
        previa
            .as_ref()
            .map(|p| (p.nombre.as_str(), p.contenido.as_slice())),
    )
    .map_err(|e| ApiError::unprocessable(e.0))?;
    ok(&preview::previa(&calc.wb))
}

async fn equidad_meses(
    State(state): State<Arc<AppState>>,
    Path(area): Path<i64>,
    Query(q): Query<HashMap<String, String>>,
) -> ApiResult {
    exigir_area(area)?;
    let texto = q.get("archivos").cloned().unwrap_or_default();
    let mut ids: Vec<i64> = Vec::new();
    for x in texto.split(',').filter(|x| !x.trim().is_empty()) {
        match x.trim().parse::<i64>() {
            Ok(v) => {
                if !ids.contains(&v) {
                    ids.push(v);
                }
            }
            Err(_) => {
                return Err(ApiError::unprocessable(
                    "Indica los cuadros como una lista de números separados por comas.",
                ))
            }
        }
    }
    if ids.is_empty() || ids.len() > 12 {
        return Err(ApiError::unprocessable("Elige entre 1 y 12 cuadros."));
    }
    let mut libros: Vec<(String, LibroMensual)> = Vec::new();
    let mut fallidos: Vec<String> = Vec::new();
    let mut vistos = 0usize;
    for id in ids {
        let Some(archivo) = state.store.archivo(id).map_err(err500)? else {
            continue;
        };
        vistos += 1;
        match LibroMensual::desde_bytes(&archivo.contenido) {
            Ok(l) => {
                let etiqueta = l.cambios.nombre.replace("Cambios ", "");
                libros.push((etiqueta, l));
            }
            Err(_) => fallidos.push(archivo.nombre),
        }
    }
    if vistos == 0 {
        return Err(ApiError::not_found("Archivo no encontrado"));
    }
    let refs: Vec<(String, &LibroMensual)> = libros.iter().map(|(e, l)| (e.clone(), l)).collect();
    let filas = analisis::equidad_meses(&refs);
    ok(
        &json!({"meses": libros.iter().map(|(e, _)| e.clone()).collect::<Vec<_>>(), "fallidos": fallidos, "filas": filas}),
    )
}

fn adjunto(nombre: &str) -> String {
    const COMILLAS: &AsciiSet = &NON_ALPHANUMERIC
        .remove(b'-')
        .remove(b'.')
        .remove(b'_')
        .remove(b'~');
    let ascii: String = nombre
        .chars()
        .filter(|c| c.is_ascii())
        .filter(|c| *c != '"')
        .collect();
    let codificado = utf8_percent_encode(nombre, COMILLAS).to_string();
    format!("attachment; filename=\"{ascii}\"; filename*=UTF-8''{codificado}")
}

async fn agenda_ics(
    State(state): State<Arc<AppState>>,
    Path((area, id, texto, archivo)): Path<(i64, i64, String, String)>,
) -> ApiResult {
    exigir_area(area)?;
    let indice = archivo
        .strip_suffix(".ics")
        .and_then(|x| x.parse::<i64>().ok())
        .ok_or_else(|| ApiError::not_found("Ese médico no tiene turnos esa semana"))?;
    let (libro, _) = cargar_libro(&state, id)?;
    let lunes = lunes_valido(&libro, &texto)?;
    let calc = semana::construir(&libro, lunes).map_err(|e| ApiError::unprocessable(e.0))?;
    let agendas = analisis::agenda_por_medico(&calc.2);
    let nombre = agendas
        .keys()
        .nth(indice as usize)
        .ok_or_else(|| ApiError::not_found("Ese médico no tiene turnos esa semana"))?
        .clone();
    let ev = &agendas[&nombre];
    let contenido = analisis::ics(&nombre, ev).into_bytes();
    let archivo = format!("{}.ics", analisis::nombre_archivo(&nombre));
    Ok(respuesta_descarga(
        contenido,
        "text/calendar; charset=utf-8",
        &archivo,
    ))
}

async fn agendas_zip(
    State(state): State<Arc<AppState>>,
    Path((area, id, texto)): Path<(i64, i64, String)>,
) -> ApiResult {
    exigir_area(area)?;
    let (libro, _) = cargar_libro(&state, id)?;
    let lunes = lunes_valido(&libro, &texto)?;
    let calc = semana::construir(&libro, lunes).map_err(|e| ApiError::unprocessable(e.0))?;
    let agendas = analisis::agenda_por_medico(&calc.2);
    let mut buf = Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut buf);
        let opt = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        for (nombre, ev) in &agendas {
            let base = analisis::nombre_archivo(nombre);
            z.start_file(format!("{base}.ics"), opt).map_err(err500)?;
            z.write_all(analisis::ics(nombre, ev).as_bytes())
                .map_err(err500)?;
            z.start_file(format!("{base}.txt"), opt).map_err(err500)?;
            z.write_all(analisis::texto_agenda(nombre, ev, lunes).as_bytes())
                .map_err(err500)?;
        }
        z.finish().map_err(err500)?;
    }
    let nombre = format!("Agendas {}.zip", nombre_semana(lunes));
    Ok(respuesta_descarga(
        buf.into_inner(),
        "application/zip",
        &nombre,
    ))
}

fn respuesta_descarga(contenido: Vec<u8>, tipo: &str, nombre: &str) -> Response {
    let mut resp = Response::new(axum::body::Body::from(contenido));
    resp.headers_mut().insert(
        CONTENT_TYPE,
        HeaderValue::from_str(tipo).unwrap_or(HeaderValue::from_static("application/octet-stream")),
    );
    if let Ok(v) = HeaderValue::from_str(&adjunto(nombre)) {
        resp.headers_mut().insert(CONTENT_DISPOSITION, v);
    }
    resp
}

async fn exportar_libro(
    State(state): State<Arc<AppState>>,
    Path((area, id, texto)): Path<(i64, i64, String)>,
) -> ApiResult {
    exigir_area(area)?;
    let (libro, _) = cargar_libro(&state, id)?;
    let lunes = lunes_valido(&libro, &texto)?;
    let previa = state.store.version_anterior(lunes).map_err(err500)?;
    let calc = consulta::calcular(
        &libro,
        lunes,
        previa
            .as_ref()
            .map(|p| (p.nombre.as_str(), p.contenido.as_slice())),
    )
    .map_err(|e| ApiError::unprocessable(e.0))?;
    let bytes = semana::a_bytes(&calc.wb).map_err(|e| ApiError::unprocessable(e.0))?;
    let existentes: Vec<String> = state
        .store
        .listar_exportes(lunes)
        .map_err(err500)?
        .into_iter()
        .map(|e| e.nombre_archivo)
        .collect();
    let nombre = ruta_libre(&existentes, lunes);
    let res = state
        .store
        .guardar_exporte(lunes, &nombre, &bytes)
        .map_err(err500)?;
    let mut v = serde_json::to_value(&res).map_err(err500)?;
    if let Some(obj) = v.as_object_mut() {
        obj.insert(
            "cambios".into(),
            json!(calc.cambios.as_ref().map(|c| c.len()).unwrap_or(0)),
        );
    }
    Ok((StatusCode::CREATED, Json(v)).into_response())
}

async fn exportes_semana(
    State(state): State<Arc<AppState>>,
    Path((area, id, texto)): Path<(i64, i64, String)>,
) -> ApiResult {
    exigir_area(area)?;
    let (libro, _) = cargar_libro(&state, id)?;
    let lunes = lunes_valido(&libro, &texto)?;
    let filas = state.store.listar_exportes(lunes).map_err(err500)?;
    ok(&filas)
}

async fn descargar(
    State(state): State<Arc<AppState>>,
    Path((area, periodo_id, exporte_id)): Path<(i64, i64, i64)>,
) -> ApiResult {
    exigir_area(area)?;
    let Some((nombre, contenido)) = state
        .store
        .tomar_exporte(periodo_id, exporte_id)
        .map_err(err500)?
    else {
        return Err(ApiError::not_found("Exporte no encontrado"));
    };
    Ok(respuesta_descarga(contenido, XLSX, &nombre))
}

// ------------------------------------------------------------------ estáticos y sesión

fn respuesta_indice() -> Response {
    match Activos::get("radiologia.html") {
        Some(f) => {
            let mut r = Response::new(axum::body::Body::from(f.data.into_owned()));
            r.headers_mut().insert(
                CONTENT_TYPE,
                HeaderValue::from_static("text/html; charset=utf-8"),
            );
            r
        }
        None => (
            StatusCode::SERVICE_UNAVAILABLE,
            "La interfaz no está incluida en este binario.",
        )
            .into_response(),
    }
}

async fn raiz(
    State(state): State<Arc<AppState>>,
    Query(q): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Response {
    if let Some(t) = q.get("token") {
        if t == &state.token {
            let cookie = format!(
                "rad_token={}; HttpOnly; SameSite=Strict; Path=/",
                state.token
            );
            let mut r = Response::new(axum::body::Body::empty());
            *r.status_mut() = StatusCode::SEE_OTHER;
            r.headers_mut()
                .insert(LOCATION, HeaderValue::from_static("/radiologia/resumen"));
            if let Ok(v) = HeaderValue::from_str(&cookie) {
                r.headers_mut().insert(SET_COOKIE, v);
            }
            return r;
        }
    }
    if autorizado(&state, &headers.clone()) {
        let mut r = Response::new(axum::body::Body::empty());
        *r.status_mut() = StatusCode::SEE_OTHER;
        r.headers_mut()
            .insert(LOCATION, HeaderValue::from_static("/radiologia/resumen"));
        return r;
    }
    respuesta_indice()
}

async fn estatico(State(_state): State<Arc<AppState>>, uri: axum::http::Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    if path.starts_with("api/") {
        return ApiError::not_found("No encontrado").into_response();
    }
    if !path.is_empty() && !path.contains("..") {
        if let Some(f) = Activos::get(path) {
            let tipo = mime_guess::from_path(path)
                .first_or_octet_stream()
                .to_string();
            let mut r = Response::new(axum::body::Body::from(f.data.into_owned()));
            r.headers_mut().insert(
                CONTENT_TYPE,
                HeaderValue::from_str(&tipo)
                    .unwrap_or(HeaderValue::from_static("application/octet-stream")),
            );
            return r;
        }
    }
    respuesta_indice()
}

pub fn crear_router(state: Arc<AppState>) -> Router {
    let api = Router::new()
        .route(
            "/areas/{area}/archivos",
            get(listar_archivos).post(subir_archivo),
        )
        .route(
            "/areas/{area}/archivos/{id}",
            axum::routing::delete(borrar_archivo),
        )
        .route("/areas/{area}/archivos/{id}/semanas", get(semanas))
        .route("/areas/{area}/archivos/{id}/semanas/{lunes}", get(semana))
        .route(
            "/areas/{area}/archivos/{id}/semanas/{lunes}/previa",
            get(previa),
        )
        .route("/areas/{area}/equidad-meses", get(equidad_meses))
        .route(
            "/areas/{area}/archivos/{id}/semanas/{lunes}/agenda/{archivo}",
            get(agenda_ics),
        )
        .route(
            "/areas/{area}/archivos/{id}/semanas/{lunes}/agendas.zip",
            get(agendas_zip),
        )
        .route(
            "/areas/{area}/archivos/{id}/semanas/{lunes}/exportes",
            get(exportes_semana).post(exportar_libro),
        )
        .route(
            "/areas/{area}/periodos/{periodo_id}/exportes/{exporte_id}/descargar",
            get(descargar),
        )
        .layer(middleware::from_fn_with_state(state.clone(), exigir_sesion));
    Router::new()
        .route("/api/salud", get(salud))
        .nest("/api", api)
        .route("/", get(raiz))
        .fallback(estatico)
        .layer(axum::extract::DefaultBodyLimit::max(MAX_ARCHIVO + 1024))
        .with_state(state)
}
