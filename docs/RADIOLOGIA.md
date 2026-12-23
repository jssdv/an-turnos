# Radiología: notas de arquitectura

Área **Radiología** de An (`an/radiologia/`): convierte el cuadro mensual de radiólogos (`Asignación Radiólogos <Mes> <Año>.xlsx`,
hoja `Cambios …`) en el libro semanal (`SEMANA dd AL dd DE MES.xlsx`). Hoja de ruta hacia un sistema completo: `PROYECTO.md`.
Comandos, tests y empaquetado: `README.md` en la raíz. Ejemplos de prueba: `ejemplos/radiologia/`.

## Arquitectura
- `generar_semana.py` — núcleo del área, sin interfaz. `cargar_mensual` → `lunes_disponibles` → `construir(ws, lunes)` devuelve `(workbook, resumen, datos)`; `ruta_libre` elige `SEMANA … .xlsx`, luego `v2`, `v3`… (nunca sobrescribe). Los problemas que el usuario puede corregir lanzan `ErrorPlanilla` (el mensaje se muestra tal cual).
  - Mapeo código de turno → servicio/franja: `CODIGOS`, `FILAS_ECO`/`FILAS_CJ` (filas de la cuadrícula ECO), `SLOTS` (franjas estándar entre semana de los servicios de lectura), `IGNORAR`. Los códigos desconocidos se reportan, no se publican.
  - Las hojas de lectura se reconstruyen copiando estilos de `plantilla_semana.xlsx`; ECO es una cuadrícula fija que se llena en el sitio. Regla de disponibilidad (`linea_tiempo`): las horas sin cubrir van al médico `disp` — antes de las 7 am el del día anterior, después el del mismo día.
- `analisis.py` — funciones puras sobre el cuadro y el libro: `alertas` (reglas de descanso que replican las filas «prueba turg/nurg/CCC»; horas de la hoja `Nom-Hrs`), `equidad` (horas de la semana y totales del mes leídos de las columnas `JORNADA`, `TOTAL`, `HORAS A`, `PNTE`, `NC`, `FDS`, `D`, `Fes`), `agenda_por_medico`/`ics`/`exportar_agendas`, `comparar_libros` (diferencias con la última versión guardada de la misma semana; celdas cambiadas en amarillo + hoja `Cambios`), `revisar_cuadro` (turnos que se cruzan, nombres incompletos, códigos desconocidos con ubicación), `equidad_meses` y `html_planilla` (HTML imprimible; comparte `texto_celda`/`color_hex` con la vista previa).
- Interfaz: la app de escritorio (`paginas.py`) se retiró el 26/10/2026; la vigente es la web (`an/web/rutas_radiologia.py` + `web/src/pantallas/Radiologia*.tsx`), con las secciones Resumen, Vista previa, Alertas, Equidad y horas, Agendas y Cambios. El manual PDF conserva capturas y atajos de la app retirada.

## Formatos del cuadro mensual

El código reconoce los dos formatos (el antiguo se conserva para poder abrir cuadros de octubre de 2026 en adelante):

| | Formato anterior (hasta diciembre 2026) | Formato nuevo (enero 2027 en adelante) |
|---|---|---|
| Filas de médicos | Dos filas por médico: turno + fila `Disp` | Una fila por médico |
| Columnas A–E | Cat, ESP1, ESP2, Disponibilidad, Médico | Cat, **JORNADA**, ESP1, ESP2, Médico |
| Disponibilidad | Filas `Disp` del mes | Hoja aparte **`Disponibilidades <Mes> <Año>`** |
| Semana | Domingo anterior + lunes a domingo | Lunes a domingo; después de cada domingo hay una columna `H` con el total de horas |
| Códigos | catálogo fijo `CODIGOS` | se leen de las hojas `Horarios` y `Nom-Hrs` del propio libro (p. ej. medios turnos 7–12 y 2–7, `CURG`, `ZURG`, `C1…C6`, compuestos `MMSK/T4`) |

En el formato nuevo la hoja `Disponibilidades` tiene dos bloques (especialidades y procedimientos) y usa los códigos
`disp` (entre semana, 19:00–07:00 del día siguiente), `disp_s` (sábado, 13:00–07:00), `disp_f` (domingo/festivo, 24 h)
y `Densito` (lectura de densitometría, 7:00–19:00). La disponibilidad puede estar a nombre de **varios** médicos el mismo
día; el libro semanal la reparte por franjas reales, no por el criterio antiguo de «todo lo que falte después de las 7 am».
La densitometría pasó a ser un turno normal (`MD` mañana, `TD` tarde) y su disponibilidad se lee de la misma hoja.
`leer_mensual` devuelve, además de los campos antiguos, `disp_rangos` (ventanas por día y servicio) y `nuevo=True`.

### Catálogo y controles del libro (formato 2027)

- **Catálogo dinámico.** Al abrir un libro nuevo se leen `Horarios` (grupo, descripción, tramos inicio/fin, `Cantidad Horas`, nota) y `Nom-Hrs` (`DESCP`, `DESCP2`, `TURNO`, `HORAS LAB`). El catálogo fijo ya no decide el horario del formato 2027. Si la hora fin de una fila no cuadra con `Cantidad Horas`, se usa el inicio y la duración declarada por el propio libro y queda una observación (`TC` 13–19 y `MCJ` 7–12 en el ejemplo de enero). Las celdas de hora ilegibles, los grupos desconocidos, los códigos duplicados con horarios distintos y los códigos usados sin horas en `Nom-Hrs` se reportan en `control.catalogo`.
- **Totales.** La API y la pantalla comparan el cálculo propio con las columnas del libro: `H` semanal, `TOTAL`, `PNTE`, `DE HORAS`, `FINAL` (identidades con `REALIZAR`, `PTE ANT.` y `DIC`) y los contadores `NC`, `Z`, `M`, `T`, `URG`, `FDS`, `D` y `Fes`. Solo se listan diferencias en `control.totales`. Una celda sin valor cacheado se reporta como «sin valor» y no se inventa una diferencia. La tabla de equidad muestra también `PTE ANT.`, `DE HORAS`, `DIC`, `FINAL`, `Z`, `M`, `T` y `URG`.
- **Reglas de prueba.** Para el formato 2027, las alertas de descanso salen de las celdas `OJO` de las tablas `prueba turg`, `prueba nurg` y `prueba CCC` al final de `Cambios`. Las reglas equivalentes que se usan para contrastar son: `turg` = hoy `ZURG` o `TURG/ZURG` y al día siguiente un código que empieza por `M` o `C`; `nurg` = hoy `NURG` y al día siguiente distinto de `LP`; `ccc` = suma de las horas de `Nom-Hrs` de tres días consecutivos ≥ 33. Si el libro y el cálculo no coinciden, se lista en `control.discrepancias_reglas`. El formato anterior conserva sus reglas y su catálogo congelados.
- **Chequeo y recuentos.** La hoja visible `Chequeo` se muestra tal cual (filas `M1/M3/M4`, fechas y marcas `*`, `✔`, `X`) en `control.chequeo`; no tiene leyenda ni fórmulas, así que no se interpreta como regla. La hoja oculta `temporal chequeo` (con fechas de diciembre) no se lee. Los recuentos diarios de las tablas inferiores de `Cambios` se devuelven como `control.chequeo_cobertura` solo como referencia: sus columnas de horas usan constantes antiguas (p. ej. ×8) y no generan alertas.
- Las reglas `turg/nurg/CCC` del formato nuevo siguen la fórmula del propio libro; por eso en enero de 2027 las tablas dan 0 `OJO` y ya no se emiten las 4 alertas antiguas de `TURG → mañana`, que correspondían al horario del formato anterior.

## Ejecutable Rust para Windows

`radiologia-rs/` es un ejecutable standalone de Radiología (solo este área) pensado para Windows:
lee los mismos formatos, genera el mismo libro semanal y sirve la misma pantalla React embebida
(construida en `web/dist-radiologia`). No necesita Python ni Node instalados.

- Comandos y pruebas: [`radiologia-rs/README.md`](../radiologia-rs/README.md).
- Entrada: `AnRadiologia.exe` (servidor Axum en `127.0.0.1`, datos en `%LOCALAPPDATA%\AnRadiologia`).
  La primera vez abre el navegador con un token de sesión; no tiene login ni usuarios.
- El núcleo Python de `an/radiologia/` se conserva como referencia y oráculo de paridad. Las pruebas
  `cargo test` y `radiologia-rs/scripts/paridad.py` comparan las cuatro semanas de enero de 2027 y
  las cuatro de octubre de 2026 celda a celda (valores, fórmulas, combinadas, estilos y vista previa).
- El empaquetado Windows se hace en `.github/workflows/radiologia-rust.yml` y produce
  `AnRadiologia-windows.zip`.

## Requisitos del cuadro mensual / reglas acordadas
- La fila 3 de `Cambios …` debe tener fechas completas (formato `d`); las semanas se emparejan por fecha exacta, nunca por número de día. Los valores se leen con `data_only=True`: el cuadro debe haberlo guardado Excel (los archivos guardados por openpyxl no traen valores de fórmulas).
- Contingencia, vacaciones, asignación de estudios y notas libres quedan en blanco (manual); nombres completos en todas partes; densitometría incluye domingo; `Z` y hemodinamia no se publican.
- Conservar nombres de hojas, encabezados y etiquetas en español tal como están escritos. `~$…xlsx` son archivos de bloqueo de Excel: se ignoran.
