//! Núcleo de Radiología: lectura del cuadro mensual, análisis y libro semanal.

// Tipos de las filas/ventanas del cuadro y firmas con muchos parámetros: son descriptivos aquí;
// algunos lints de estilo de Clippy no aportan valor en este módulo.
#![allow(
    clippy::type_complexity,
    clippy::too_many_arguments,
    clippy::map_clone,
    clippy::ptr_arg,
    clippy::unnecessary_sort_by,
    clippy::collapsible_if,
    clippy::needless_question_mark,
    clippy::for_kv_map,
    clippy::unnecessary_get_then_check
)]

pub mod analisis;
pub mod api;
pub mod catalogo;
pub mod consulta;
pub mod control;
pub mod db;
pub mod mensual;
pub mod preview;
pub mod semana;
pub mod tiempo;

pub fn saludo() -> &'static str {
    "An Radiología"
}
