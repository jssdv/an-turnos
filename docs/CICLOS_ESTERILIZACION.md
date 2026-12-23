# Ciclos rotativos de Esterilización (4 y 5 semanas)

[← Volver al inicio](../README.md)

Plantilla Excel para programar los turnos de Esterilización con un ciclo rotativo fijo y controlar, debajo del esquema, que la necesidad del servicio quede cubierta. Se genera a partir de los nombres y la configuración del backup de Esterilización; **contiene datos personales**, así que el `.xlsx` vive en `salidas/` (ignorada por git) y no se versiona.

## Decisión de dimensionamiento

- **Ropa (puesto 5) es deseable**, no obligatoria. No se generan horas extra.
- 13 colaboradores × 42 h/semana = **546 h/semana** disponibles.
- Necesidad obligatoria sin Ropa: **480 h/semana**.
  - Lunes–sábado (LS): 4 puestos de día (1 Lavado, 2 Autoclave, 3 Sterrad/Óxido, 4 Cuarto estéril) × 12 h + noche de Lavado y Autoclave × 12 h = **72 h**.
  - Domingo o festivo (DF): 2 puestos de día × 12 h + 2 de noche × 12 h = **48 h**.
- Quedan **66 h/semana** de holgura para Ropa/capacitación. En un ciclo de 4 semanas alcanza para cubrir 264 h de Ropa (de 288 deseables); en 5 semanas, 330 h (de 360).
- El patrón base cubre el peor caso lunes–sábado. Los festivos se detectan por fecha y reducen la necesidad a DF; cualquier excedente se muestra como sobrante y no se cuenta como falta.
- El ciclo **no planifica horas extra**: todos los colaboradores tienen 42 h exactas cada semana.

## Notación: turno + número de puesto

Cada número es el puesto: **1** Lavado, **2** Autoclave, **3** Sterrad/Óxido (apoyo en Lavado), **4** Cuarto estéril, **5** Ropa; `A` sería apoyo. Cada celda del esquema lleva su número, no una asignación anónima.

| Etiqueta | Significado |
|---|---|
| `M1` | mañana (06–12) en puesto 1 |
| `T2` | tarde (12–18) en puesto 2 |
| `M1/T2` | turno largo (06–18): mañana en puesto 1, tarde en puesto 2 |
| `M3/T3` | turno largo (06–18) entero en puesto 3 |
| `NC1` | noche (18–06) en puesto 1 |
| `L` | libre |

El turno largo del catálogo (`C`) se escribe con sus dos mitades (`M<p>/T<p>`), de modo que siempre quede claro dónde está la persona en la mañana y dónde en la tarde. Las combinaciones con `/` se cuentan en los contadores como dos mitades: un `M1/T2` cubre puesto 1 en la mañana y puesto 2 en la tarde.

## Códigos manuales fuera de patrón

Además de los turnos, una celda admite estos códigos escritos a mano. **No los asigna el patrón, no cubren ningún puesto y no los usa el solver**; se usan normalmente en lugar de un turno o en una celda libre:

| Código | Nombre | Efecto en el control |
|---|---|---|
| `VAC` | Vacaciones | Día de novedad: descuenta 6 h de la jornada esperada |
| `CAL` | Calamidad | Día de novedad: descuenta 6 h de la jornada esperada |
| `AUS` | Ausencia | Día de novedad: descuenta 6 h de la jornada esperada |
| `SUS` | Suspensión | Día de novedad: descuenta 6 h de la jornada esperada |
| `PT-6` | Pago de turno de 6 h | 6 h pagadas por banco; resta del saldo a favor del colaborador. No es hora trabajada ni cubre servicio |
| `PT-12` | Pago de turno de 12 h | 12 h pagadas por banco; resta del saldo a favor del colaborador |

Los códigos son de día completo. `PT-6` y `PT-12` son **pago de banco**, no el turno `PT-6` de 07–13 del catálogo antiguo; ese turno no se usa en los patrones.

Contadores asociados (tabla 5 del libro):
- Días por cada código y total de días de novedad; `Horas de novedad = 6 × días`.
- `Horas pagadas por banco = 6 × PT-6 + 12 × PT-12`.
- **Saldo a favor del colaborador**: se escribe a mano el saldo inicial en la columna amarilla de la tabla 5 (positivo = horas que la clínica le debe). El saldo final es `inicial − horas pagadas`; si queda negativo, la columna «Alerta saldo» lo marca. El libro no trae el saldo histórico de la app: hay que ingresarlo por persona.
- La jornada esperada de cada persona en la tabla 4 pasa a ser `42 × semanas − 6 × días de novedad`; la columna «Diferencia» muestra trabajadas − esperadas. `Dom/fest. trabajados` solo cuenta turnos reales, no códigos manuales.

## Cómo se obtuvieron los dos patrones

Se exploraron tres caminos antes de elegir este:

1. **Solo Excel, sin patrón**: las fórmulas controlan la cobertura, pero no garantizan nada si la asignación se hace a mano. Queda como capa de control, no como generador.
2. **Generar cada mes con el solver actual**: ya existe para periodos, pero no es una plantilla fija de 4/5 semanas que se pueda repetir.
3. **Elegido**: sintetizar con CP-SAT (el solver del proyecto) un ciclo de 4 y otro de 5 semanas, congelarlos como patrón y llevarlos al Excel con fórmulas de control.

El patrón de turnos se obtuvo con `an/turnos/solver.py`: 28 y 35 días desde un lunes, tope duro de 42 h por persona y semana, cobertura obligatoria dura, Ropa como demanda deseable, descanso de 12 h, libre tras noche, libres semanales, fines de semana libres y topes de noches/corridos. Luego se asignaron los puestos por mitades de 6 h respetando los puestos permitidos de cada persona y buscando reparto entre puestos. En particular, la persona restringida del backup no hace noches y solo puede ocupar puestos 3 y 5; se prefirió el 3 como su puesto base.

Para que el ciclo pueda repetirse sin choques, se comprobó **dos vueltas seguidas** con `reglas.validar` y la cobertura por puesto en tramos de 30 min, incluyendo la noche que cruza de la última semana a la primera. Los patrones finales se guardan en `an/turnos/patrones_esterilizacion.json` (solo ids y etiquetas, sin nombres).

| Patrón | Días | Horas/persona | Horas obligatorias cubiertas | Faltan h | Noches (personas habilitadas) | Ropa deseable cubierta |
|---|---|---|---|---|---|---|
| 4 semanas | 28 | 168 | 100 % | 0 | 4–5 | 264 / 288 h (calendario base) |
| 5 semanas | 35 | 210 | 100 % | 0 | 5–6 | 330 / 360 h (calendario base) |

«Calendario base» = sin festivos entre semana; con festivos la necesidad de Ropa deseable baja porque esos días son DF.

No se usa `PT-6` en los patrones para que todas las asignaciones queden en mitades M/T exactas. Los códigos manuales no alteran el patrón; para añadir un turno nuevo que sí cubra servicio sigue haciendo falta tocar el catálogo, la cobertura y volver a sintetizar.

## El libro

`salidas/Esquema_turnos_rotativos_Esterilizacion.xlsx`:

- **Dos hojas visibles**: `Ciclo 5 semanas` y `Ciclo 4 semanas`.
- **Selector de fecha inicial**: celda amarilla `C3` de cada hoja. Debe ser lunes entre 2025 y 2035 (validación de datos). Las fechas de los 28/35 días, el tipo LS/DF y el nombre del festivo son fórmulas; el patrón de turnos y puestos es fijo.
- **Esquema**: 13 filas con nombres del backup y columnas por día; cada celda con etiqueta turno+puesto. Lista de validación por fila (la persona restringida solo ve sus combinaciones permitidas).
- **Contadores debajo** (con fórmulas que responden a ediciones manuales):
  1. Cobertura obligatoria por día, puesto y franja: faltan horas de Lavado, Autoclave, Sterrad y Cuarto estéril; Ropa deseable se muestra aparte. El cálculo por mitades equivale a la comprobación por tramos de 30 min porque los turnos permitidos caen exactos en M (06–12), T (12–18) y NC (18–06).
  2. Contadores por día: cuántos M, T, largos `M/T`, NC, libres, días de novedad y días de pago de banco.
  3. Resumen semanal: requeridas, cubiertas, faltantes y Ropa.
  4. Resumen por persona: horas por semana, total, máximo, noches, domingos/festivos trabajados, libres, días con puesto 5, alerta de 42 h, horas esperadas (42×semanas − 6×días de novedad) y diferencia trabajadas − esperadas.
  5. Novedades, pagos de banco y saldo a favor: conteo de VAC/CAL/AUS/SUS/PT-6/PT-12, horas de novedad, horas pagadas, saldo inicial editable, saldo final y alerta de saldo.
  6. Conteo de las 41 combinaciones válidas turno+puesto (sin códigos manuales; los códigos manuales van en la tabla 5).
- Hoja oculta `Datos`: personal, turnos, puestos, etiquetas válidas, festivos de Colombia (2024–2037, con `dominio.festivos()`) y listas filtradas para validaciones.
- Sin macros ni enlaces externos. Se comprobó con Excel: recalcula sin celdas de error, cambiar la fecha a otro lunes actualiza fechas/festivos/tipos, un lunes festivo se marca DF y reemplazar un turno obligatorio por `L` hace aparecer `FALTA` en la tabla del puesto correspondiente.

### Límites

- El ciclo base supone **personal completo**. Vacaciones, calamidades, ausencias o suspensiones se anotan con sus códigos `VAC`/`CAL`/`AUS`/`SUS` en la celda; si el cambio deja un puesto sin cubrir, la cobertura lo marcará como FALTA. No reemplaza automáticamente a la persona ausente.
- El saldo a favor inicial no viene de la base: es un dato de entrada amarillo en la tabla 5. Los pagos PT-6/PT-12 solo restan de ese saldo en este libro; no escriben en el banco de horas de la app.
- La asignación es a nivel de turno y puesto; la subasignación horaria dentro de un mismo puesto (pausas, relevos) no se modela aquí.
- El patrón es específico para esta configuración (13 personas, demanda y restricciones del backup del 27/11/2026). Si cambia el personal o la demanda, hay que volver a sintetizar y actualizar el JSON.

## Regenerar el libro

```powershell
.venv\Scripts\python.exe checks/generar_plantilla_ciclos.py
```

Por defecto lee `..\db backup` (solo lectura) y escribe en `salidas\Esquema_turnos_rotativos_Esterilizacion.xlsx`. Opciones: `--backup <carpeta>`, `--salida <archivo.xlsx>`, `--fecha-inicial AAAA-MM-DD` (lunes).

## Pruebas

- `tests/turnos/test_ciclos.py`: interpretación de etiquetas, catálogo de códigos manuales, cobertura y reglas de los dos patrones, permisos, detección de huecos y descanso roto.
- `tests/turnos/test_plantilla_ciclos.py`: estructura del libro, fórmulas clave, validaciones, personal, códigos manuales y conteo de combinaciones.
- La verificación de recálculo en Excel (COM) es local, no de CI (CI corre en Linux sin Excel).
