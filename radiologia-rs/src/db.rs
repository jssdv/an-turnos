use std::path::Path;
use std::sync::Mutex;

use chrono::NaiveDate;
use rusqlite::{params, Connection};
use serde::Serialize;

use crate::tiempo::nombre_semana;

#[derive(Debug, Clone, Serialize)]
pub struct ArchivoResumen {
    pub id: i64,
    pub nombre: String,
    pub tamano: i64,
    pub subido: String,
    pub subido_por: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ArchivoContenido {
    pub nombre: String,
    pub contenido: Vec<u8>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExporteResumen {
    pub id: i64,
    pub periodo_id: i64,
    pub numero: i64,
    pub nombre_archivo: String,
    pub bytes: i64,
    pub creado: String,
    pub creado_por: Option<String>,
}

pub struct Store {
    con: Mutex<Connection>,
}

impl Store {
    pub fn abrir(ruta: &Path) -> rusqlite::Result<Self> {
        if let Some(padre) = ruta.parent() {
            let _ = std::fs::create_dir_all(padre);
        }
        let con = Connection::open(ruta)?;
        con.pragma_update(None, "journal_mode", "WAL")?;
        con.pragma_update(None, "foreign_keys", "ON")?;
        con.execute_batch(
            "CREATE TABLE IF NOT EXISTS archivo (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                nombre TEXT NOT NULL,
                contenido BLOB NOT NULL,
                subido TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
            );
            CREATE TABLE IF NOT EXISTS periodo (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                clave TEXT NOT NULL UNIQUE
            );
            CREATE TABLE IF NOT EXISTS exporte (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                periodo_id INTEGER NOT NULL REFERENCES periodo(id) ON DELETE CASCADE,
                numero INTEGER NOT NULL CHECK (numero >= 1),
                nombre_archivo TEXT NOT NULL,
                contenido BLOB NOT NULL,
                creado TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                UNIQUE (periodo_id, numero)
            );",
        )?;
        con.pragma_update(None, "user_version", 1)?;
        Ok(Store {
            con: Mutex::new(con),
        })
    }

    pub fn listar_archivos(&self) -> rusqlite::Result<Vec<ArchivoResumen>> {
        let con = self.con.lock().unwrap();
        let mut stmt = con.prepare(
            "SELECT id, nombre, length(CAST(contenido AS BLOB)), subido FROM archivo ORDER BY subido DESC, id DESC",
        )?;
        let filas = stmt.query_map([], |f| {
            Ok(ArchivoResumen {
                id: f.get(0)?,
                nombre: f.get(1)?,
                tamano: f.get(2)?,
                subido: f.get(3)?,
                subido_por: None,
            })
        })?;
        filas.collect()
    }

    pub fn archivo(&self, id: i64) -> rusqlite::Result<Option<ArchivoContenido>> {
        let con = self.con.lock().unwrap();
        let mut stmt = con.prepare("SELECT nombre, contenido FROM archivo WHERE id = ?")?;
        let mut filas = stmt.query_map(params![id], |f| {
            Ok(ArchivoContenido {
                nombre: f.get(0)?,
                contenido: f.get(1)?,
            })
        })?;
        Ok(filas.next().transpose()?)
    }

    pub fn insertar_archivo(
        &self,
        nombre: &str,
        contenido: &[u8],
    ) -> rusqlite::Result<ArchivoResumen> {
        let con = self.con.lock().unwrap();
        con.execute(
            "INSERT INTO archivo (nombre, contenido) VALUES (?, ?)",
            params![nombre, contenido],
        )?;
        let id = con.last_insert_rowid();
        let res = con.query_row(
            "SELECT id, nombre, length(CAST(contenido AS BLOB)), subido, subido_por FROM (SELECT id, nombre, contenido, subido, NULL AS subido_por FROM archivo WHERE id = ?)",
            params![id],
            |f| Ok(ArchivoResumen { id: f.get(0)?, nombre: f.get(1)?, tamano: f.get(2)?, subido: f.get(3)?, subido_por: f.get(4)? }),
        )?;
        Ok(res)
    }

    pub fn borrar_archivo(&self, id: i64) -> rusqlite::Result<bool> {
        let con = self.con.lock().unwrap();
        Ok(con.execute("DELETE FROM archivo WHERE id = ?", params![id])? > 0)
    }

    fn clave(lunes: NaiveDate) -> String {
        format!("{}/{}", lunes, lunes + chrono::Duration::days(6))
    }

    pub fn version_anterior(&self, lunes: NaiveDate) -> rusqlite::Result<Option<ArchivoContenido>> {
        let con = self.con.lock().unwrap();
        let mut stmt = con.prepare(
            "SELECT e.nombre_archivo, e.contenido FROM exporte e JOIN periodo p ON p.id = e.periodo_id
             WHERE p.clave = ? ORDER BY e.numero DESC LIMIT 1",
        )?;
        let mut filas = stmt.query_map(params![Self::clave(lunes)], |f| {
            Ok(ArchivoContenido {
                nombre: f.get(0)?,
                contenido: f.get(1)?,
            })
        })?;
        Ok(filas.next().transpose()?)
    }

    pub fn guardar_exporte(
        &self,
        lunes: NaiveDate,
        nombre_archivo: &str,
        bytes: &[u8],
    ) -> rusqlite::Result<ExporteResumen> {
        let mut con = self.con.lock().unwrap();
        let tx = con.transaction()?;
        let clave = Self::clave(lunes);
        tx.execute(
            "INSERT OR IGNORE INTO periodo (clave) VALUES (?)",
            params![clave],
        )?;
        let pid: i64 = tx.query_row(
            "SELECT id FROM periodo WHERE clave = ?",
            params![clave],
            |f| f.get(0),
        )?;
        let numero: i64 = tx.query_row(
            "SELECT COALESCE(MAX(numero), 0) + 1 FROM exporte WHERE periodo_id = ?",
            params![pid],
            |f| f.get(0),
        )?;
        tx.execute(
            "INSERT INTO exporte (periodo_id, numero, nombre_archivo, contenido) VALUES (?, ?, ?, ?)",
            params![pid, numero, nombre_archivo, bytes],
        )?;
        let id = tx.last_insert_rowid();
        let res = tx.query_row(
            "SELECT id, periodo_id, numero, nombre_archivo, length(CAST(contenido AS BLOB)), creado, NULL
             FROM exporte WHERE id = ?", params![id],
            |f| Ok(ExporteResumen {
                id: f.get(0)?, periodo_id: f.get(1)?, numero: f.get(2)?, nombre_archivo: f.get(3)?,
                bytes: f.get(4)?, creado: f.get(5)?, creado_por: f.get(6)?,
            }),
        )?;
        tx.commit()?;
        Ok(res)
    }

    pub fn exportacion(&self, lunes: NaiveDate) -> rusqlite::Result<Option<ExporteResumen>> {
        let con = self.con.lock().unwrap();
        let mut stmt = con.prepare(
            "SELECT e.id, e.periodo_id, e.numero, e.nombre_archivo, length(CAST(e.contenido AS BLOB)), e.creado, NULL
             FROM exporte e JOIN periodo p ON p.id = e.periodo_id WHERE p.clave = ? ORDER BY e.numero DESC LIMIT 1",
        )?;
        let mut filas = stmt.query_map(params![Self::clave(lunes)], |f| {
            Ok(ExporteResumen {
                id: f.get(0)?,
                periodo_id: f.get(1)?,
                numero: f.get(2)?,
                nombre_archivo: f.get(3)?,
                bytes: f.get(4)?,
                creado: f.get(5)?,
                creado_por: f.get(6)?,
            })
        })?;
        Ok(filas.next().transpose()?)
    }

    pub fn listar_exportes(&self, lunes: NaiveDate) -> rusqlite::Result<Vec<ExporteResumen>> {
        let con = self.con.lock().unwrap();
        let mut stmt = con.prepare(
            "SELECT e.id, e.periodo_id, e.numero, e.nombre_archivo, length(CAST(e.contenido AS BLOB)), e.creado, NULL
             FROM exporte e JOIN periodo p ON p.id = e.periodo_id WHERE p.clave = ? ORDER BY e.numero DESC",
        )?;
        let filas = stmt.query_map(params![Self::clave(lunes)], |f| {
            Ok(ExporteResumen {
                id: f.get(0)?,
                periodo_id: f.get(1)?,
                numero: f.get(2)?,
                nombre_archivo: f.get(3)?,
                bytes: f.get(4)?,
                creado: f.get(5)?,
                creado_por: f.get(6)?,
            })
        })?;
        filas.collect()
    }

    pub fn tomar_exporte(
        &self,
        periodo_id: i64,
        exporte_id: i64,
    ) -> rusqlite::Result<Option<(String, Vec<u8>)>> {
        let con = self.con.lock().unwrap();
        let mut stmt = con.prepare(
            "SELECT nombre_archivo, contenido FROM exporte WHERE id = ? AND periodo_id = ?",
        )?;
        let mut filas = stmt.query_map(params![exporte_id, periodo_id], |f| {
            Ok((f.get::<_, String>(0)?, f.get::<_, Vec<u8>>(1)?))
        })?;
        let Some(row) = filas.next().transpose()? else {
            return Ok(None);
        };
        con.execute("DELETE FROM exporte WHERE id = ?", params![exporte_id])?;
        Ok(Some(row))
    }
}

pub fn nombre_base(lunes: NaiveDate) -> String {
    format!("{}.xlsx", nombre_semana(lunes))
}
