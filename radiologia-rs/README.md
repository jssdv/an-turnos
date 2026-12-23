# An Radiología (Rust)

Ejecutable standalone de Radiología para Windows: importa el cuadro mensual, genera el libro
semanal y ofrece Resumen, Vista previa, Alertas, Equidad, Agendas y Cambios sin Python ni Node.
Solo cubre Radiología; Turnos y Esterilización siguen en la app Python.

## Compilar

Requiere Rust estable (con MSVC Build Tools en Windows) y Node solo para la interfaz:

```powershell
cd web
npm ci
npm run build:radiologia      # deja web/dist-radiologia (se embebe en el ejecutable)
cd ..\radiologia-rs
cargo build --release
```

El resultado es `radiologia-rs/target/release/AnRadiologia.exe` (y `radiologia-cli.exe`).
La interfaz se construye aparte y se embebe al compilar Rust; si se cambia la UI hay que repetir
`npm run build:radiologia` antes de `cargo build`.

## Usar

Doble clic en `AnRadiologia.exe`. Queda un icono en la bandeja de Windows (Abrir / Salir), abre el
navegador en una URL local con token, levanta el servidor solo en `127.0.0.1` (puerto efímero) y
guarda los datos en `%LOCALAPPDATA%\AnRadiologia\radiologia.db` y `radiologia.log`.

Para pruebas o uso controlado:

```powershell
AnRadiologia.exe --puerto 8080 --sin-navegador --sin-bandeja --token miprueba
# o en otra carpeta de datos
$env:AN_RADIOLOGIA_DATOS = "C:\temp\radiologia-datos"
```

El CLI auxiliar sirve para generar/analizar una semana y para la paridad:

```powershell
radiologia-cli.exe semanas "..\ejemplos\radiologia\Asignación Radiólogos Enero 2027.xlsx"
radiologia-cli.exe generar "..\ejemplos\radiologia\Asignación Radiólogos Enero 2027.xlsx" 2027-01-04 salida.xlsx
radiologia-cli.exe detalle "..\ejemplos\radiologia\Asignación Radiólogos Enero 2027.xlsx" 2027-01-04 detalle.json
radiologia-cli.exe previa  ... previa.json
```

## Pruebas

```powershell
cargo test
cargo fmt --check
cargo clippy --all-targets -- -D warnings
# Paridad de libros y vista previa contra el núcleo Python (requiere openpyxl):
python scripts/paridad.py target/release/radiologia-cli.exe
```

La paridad se comprueba con las cuatro semanas de enero de 2027 y las cuatro de octubre de 2026:
hojas, dimensiones, valores/fórmulas, combinadas, relleno, negrita, formato numérico,
validaciones, vista previa JSON y detalle de la semana (incluido `control`). El código Python de
`an/radiologia` sigue siendo la referencia y no se modifica desde este directorio.

## Estructura

- `src/mensual.rs`: lectura del `.xlsx` con `calamine` (formatos 2026 y 2027) y disponibilidad.
- `src/catalogo.rs`: catálogo fijo del formato anterior y, para 2027, catálogo dinámico leído de
  `Horarios` + `Nom-Hrs` con sus avisos. `assets/codigos.json` queda como referencia histórica.
- `src/control.rs`: totales del libro, reglas `prueba turg/nurg/CCC`, hoja `Chequeo` y recuentos.
- `src/semana.rs`: edición de `plantilla_semana.xlsx` con `umya-spreadsheet`.
- `src/analisis.rs`: alertas, revisión, equidad, agendas/ICS, comparación de versiones.
- `src/preview.rs`: JSON de la vista previa.
- `src/db.rs`: SQLite (`rusqlite`, WAL) con archivos, periodos y exportes.
- `src/api.rs`: Axum, los mismos paths/JSON que la pantalla React.
- `src/main.rs`: servidor local, canje de token y apertura del navegador.

La descarga de un exporte lo borra (comportamiento de un solo uso heredado de la app Python).
