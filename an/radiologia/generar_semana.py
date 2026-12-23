"""Genera la planilla semanal de radiología a partir del cuadro mensual.

Uso:
    python3 generar_semana.py "<cuadro mensual>.xlsx" 2026-10-12 [salida.xlsx]

Lee la hoja "Cambios ..." del cuadro mensual (valores calculados; el archivo
debe estar guardado por Excel) y llena una copia de plantilla_semana.xlsx.
Contingencia, vacaciones, asignación de estudios y notas se llenan a mano.
"""
import sys
from copy import copy
from datetime import date, datetime, timedelta
from pathlib import Path

import openpyxl
from an.nucleo.xlsx import poner_texto
from openpyxl.worksheet.datavalidation import DataValidation

PLANTILLA = Path(__file__).with_name("plantilla_semana.xlsx")


MAX_FILAS, MAX_COLUMNAS = 500, 80  # el cuadro real usa ~230 filas y ~57 columnas


class ErrorPlanilla(Exception):
    """Problema del cuadro mensual que el usuario puede corregir; el mensaje va tal cual a pantalla."""
MESES = ["ENERO", "FEBRERO", "MARZO", "ABRIL", "MAYO", "JUNIO", "JULIO",
         "AGOSTO", "SEPTIEMBRE", "OCTUBRE", "NOVIEMBRE", "DICIEMBRE"]

M, T = (7, 13), (13, 19)
# código -> (servicio, [(inicio, fin), ...], remoto)
CODIGOS = {
    "MURG": ("URG", [(6, 14)], False), "TURG": ("URG", [(14, 22)], False),
    "NURG": ("URG", [(22, 30)], False),
    "MPM": ("PM", [M], False), "TPM": ("PM", [(13, 17)], False),
    "CPM": ("PM", [(7, 11), (13, 17)], False),
    "MCJ": ("CJ1", [M], False), "CJ#": ("CJ1", [(7, 11), (13, 17)], False),
    "MCJ#": ("CJ1", [(7, 11)], False), "TCJ#": ("CJ1", [(13, 17)], False),
    "MJ#": ("CJ1", [(7, 11)], False), "TJ#": ("CJ1", [(13, 17)], False),
    "CJ2": ("CJ2", [(7, 11), (13, 17)], False),
    "MCJ2": ("CJ2", [(7, 11)], False), "TCJ2": ("CJ2", [(13, 17)], False),
    "MN": ("NEURO", [M], False), "TN": ("NEURO", [T], False),
    "CN": ("NEURO", [M, T], False),
    "MNR": ("NEURO", [M], True), "TNR": ("NEURO", [T], True),
    "CNR": ("NEURO", [M, T], True), "TN8R": ("NEURO", [(14, 22)], True),
    "TN8": ("NEURO", [(14, 22)], False),
    "MMSK": ("MSK", [M], False), "TMSK": ("MSK", [T], False),
    "CMSK": ("MSK", [M, T], False), "MMSKR": ("MSK", [M], True),
    "TMSKR": ("MSK", [T], True), "CMSKR": ("MSK", [M, T], True),
    "TK8": ("MSK", [(13, 21)], False), "TK8R": ("MSK", [(13, 21)], True),
    "MA": ("ABD", [M], False), "TA": ("ABD", [T], False),
    "CA": ("ABD", [M, T], False), "MAR": ("ABD", [M], True),
    "TAR": ("ABD", [T], True),
    "MT": ("TORAX", [M], False), "TT": ("TORAX", [T], False),
    "CT": ("TORAX", [M, T], False),
    "MC": ("CARDIO", [M], False), "TC": ("CARDIO", [T], False),
    "MM": ("MAMA", [M], False), "TM": ("MAMA", [T], False),
    "CM": ("MAMA", [M, T], False),
    "MD": ("DENSITO", [M], False), "TD": ("DENSITO", [T], False),
    "DENSITO": ("DENSITO", [(7, 19)], False),
}
# Ecógrafos de sede principal: M#, T#, C# y los de Torre A
for _n, _srv in [("1", "ECO1"), ("2", "ECO2"), ("3", "ECO3"), ("4", "ECO4"),
                 ("5", "ECO5"), ("6", "ECO6"), ("TA1", "ECO1"), ("TA2", "ECO6")]:
    CODIGOS["M" + _n] = (_srv, [M], False)
    CODIGOS["T" + _n] = (_srv, [T], False)
    CODIGOS["C" + _n] = (_srv, [M, T], False)
# Códigos que no se publican en la semanal
IGNORAR = {"L", "LP", "VAC", "INC", "INC6", "INC12", "INC.", "LNR", "LR", "HC",
           "HN", "HC&N", "Z", "PTV", "PTV12", "PT6", "CAP4", "DF", "MDX", "TDX"}
# ESP2 de las filas "Disp" -> servicio
DISP_SRV = {"NEURO": "NEURO", "MSK": "MSK", "MAMA": "MAMA", "ABDOMEN": "ABD",
            "CARDIO": "CARDIO", "TORAX": "TORAX", "PROCED": "PROCED"}

# Hoja ECO: (servicio, inicio) -> fila
FILAS_ECO = {("URG", 6): 3, ("URG", 14): 4, ("URG", 22): 5,
             ("ECO2", 7): 7, ("ECO2", 13): 8, ("ECO3", 7): 9, ("ECO3", 13): 10,
             ("ECO4", 7): 11, ("ECO4", 13): 12, ("ECO5", 7): 13, ("ECO5", 13): 14,
             ("ECO1", 7): 18, ("ECO1", 13): 19, ("ECO6", 7): 20, ("ECO6", 13): 21,
             ("PM", 7): 23, ("PM", 13): 24}
FILAS_CJ = {"CJ1": {(7, 13): 26, (7, 11): 27, (13, 17): 28},
            "CJ2": {(7, 13): 29, (7, 11): 30, (13, 17): 31}}

# ---------------------------------------------------------------- formato 2027
# El cuadro de enero de 2027 cambió de forma: una fila por médico (sin filas «Disp»),
# la jornada en la columna B, la disponibilidad en una hoja aparte y horarios nuevos.
# Se conservan las tablas del formato anterior para poder seguir leyendo los cuadros viejos.
CODIGOS_NUEVO = {
    "MURG": ("URG", [(7, 13)], False), "TURG": ("URG", [(13, 19)], False),
    "CURG": ("URG", [(7, 12), (13, 19)], False), "ZURG": ("URG", [(19, 24)], False),
    "NURG": ("URG", [(19, 31)], False),
    "MPM": ("PM", [(7, 13)], False), "TPM": ("PM", [(14, 17)], False),
    "CPM": ("PM", [(7, 11), (13, 17)], False),
    "CJ#": ("CJ1", [(7, 11), (13, 17)], False), "MCJ#": ("CJ1", [(7, 11)], False),
    "TCJ#": ("CJ1", [(13, 17)], False), "MCJ": ("CJ1", [(7, 12)], False),
    "MJ#": ("CJ1", [(7, 11)], False), "TJ#": ("CJ1", [(13, 17)], False),
    "MCJ2": ("CJ2", [(7, 12)], False), "TCJ2": ("CJ2", [(14, 17)], False),
    "CJ2": ("CJ2", [(7, 11), (13, 17)], False),
    "MN": ("NEURO", [(7, 13)], False), "TN": ("NEURO", [(13, 19)], False),
    "CN": ("NEURO", [(7, 19)], False), "MNR": ("NEURO", [(7, 13)], True),
    "TNR": ("NEURO", [(13, 19)], True), "CNR": ("NEURO", [(7, 19)], True),
    "TN8R": ("NEURO", [(14, 22)], True), "TN8": ("NEURO", [(14, 22)], False),
    "TN7R": ("NEURO", [(13, 20)], True), "MN8": ("NEURO", [(7, 15)], False),
    "MN8R": ("NEURO", [(7, 15)], True),
    "MMSK": ("MSK", [(7, 13)], False), "TMSK": ("MSK", [(13, 19)], False),
    "CMSK": ("MSK", [(7, 19)], False), "MMSKR": ("MSK", [(7, 13)], True),
    "TMSKR": ("MSK", [(13, 19)], True), "CMSKR": ("MSK", [(7, 19)], True),
    "TK8": ("MSK", [(13, 21)], False), "TK8R": ("MSK", [(13, 21)], True),
    "MK8": ("MSK", [(7, 15)], False), "MK8R": ("MSK", [(7, 15)], True),
    "MA": ("ABD", [(7, 13)], False), "TA": ("ABD", [(13, 19)], False),
    "CA": ("ABD", [(7, 19)], False), "MAR": ("ABD", [(7, 13)], True),
    "TAR": ("ABD", [(13, 19)], True), "MA8": ("ABD", [(7, 15)], False),
    "TA8": ("ABD", [(13, 21)], False),
    "MT": ("TORAX", [(7, 13)], False), "TT": ("TORAX", [(13, 19)], False),
    "CT": ("TORAX", [(7, 19)], False),
    "MC": ("CARDIO", [(7, 13)], False), "TC": ("CARDIO", [(13, 19)], False),
    "MM": ("MAMA", [(7, 13)], False), "TM": ("MAMA", [(13, 19)], False),
    "CM": ("MAMA", [(7, 19)], False),
    "MD": ("DENSITO", [(7, 13)], False), "TD": ("DENSITO", [(13, 19)], False),
    "DENSITO": ("DENSITO", [(7, 19)], False),
}
# Ecógrafos 1 a 6 (incluida Torre A): mañana 7-12, tarde 2-7, corrido con pausa 12-2.
for _n in range(1, 7):
    CODIGOS_NUEVO[f"M{_n}"] = (f"ECO{_n}", [(7, 12)], False)
    CODIGOS_NUEVO[f"T{_n}"] = (f"ECO{_n}", [(14, 19)], False)
    CODIGOS_NUEVO[f"C{_n}"] = (f"ECO{_n}", [(7, 12), (14, 19)], False)
for _n, _srv in [("TA1", "ECO1"), ("TA2", "ECO6")]:
    CODIGOS_NUEVO["M" + _n] = (_srv, [(7, 12)], False)
    CODIGOS_NUEVO["T" + _n] = (_srv, [(14, 19)], False)
    CODIGOS_NUEVO["C" + _n] = (_srv, [(7, 12), (14, 19)], False)
IGNORAR_NUEVO = IGNORAR | {"INC10", "LIC", "LR.", "MDX", "TDX"}
# ESP2 de la hoja «Disponibilidades» (y ESP1 si hiciera falta) -> servicio interno
DISP_SRV_NUEVO = {"NEURO": "NEURO", "MSK": "MSK", "ABDOMEN": "ABD",
                  "DENSITO": "DENSITO", "PROCED": "PROCED"}
# Código de disponibilidad -> (inicio, fin) en horas; si fin > 24 continúa al día siguiente.
DISP_VENTANAS = {"disp": (19, 31), "disp_s": (13, 31), "disp_f": (0, 24), "Densito": (7, 19)}
# Filas de la cuadrícula ECO para los horarios nuevos (inicio en horas -> fila).
FILAS_ECO_NUEVO = {("URG", 7): 3, ("URG", 13): 4, ("URG", 19): 5,
                   ("ECO2", 7): 7, ("ECO2", 14): 8, ("ECO3", 7): 9, ("ECO3", 14): 10,
                   ("ECO4", 7): 11, ("ECO4", 14): 12, ("ECO5", 7): 13, ("ECO5", 14): 14,
                   ("ECO1", 7): 18, ("ECO1", 14): 19, ("ECO6", 7): 20, ("ECO6", 14): 21,
                   ("PM", 7): 23, ("PM", 14): 24, ("PM", 13): 24}
FILAS_CJ_NUEVO = {"CJ1": {(7, 12): 26, (7, 11): 27, (13, 17): 28},
                  "CJ2": {(7, 12): 29, (7, 11): 30, (13, 17): 31, (14, 17): 31}}


def es_nuevo(ws):
    """True para el formato 2027 en adelante (hoja «Disponibilidades» o JORNADA en B2)."""
    wb = ws.parent
    return (any(str(s).strip().lower().startswith("disponibilidades") for s in wb.sheetnames)
            or str(ws.cell(2, 2).value or "").strip().upper() == "JORNADA")


def hora(h):
    if h >= 24:
        return "11:59 pm"
    return f"{(h - 1) % 12 + 1}:00 {'am' if h < 12 else 'pm'}"


def franja(a, b):
    return f"{hora(a)} - {hora(b)}"


def norm_codigo(v):
    v = v.strip()
    return "DENSITO" if v.lower() == "densito" else v


# ---------------------------------------------------------------- lectura mensual
def cargar_mensual(ruta):
    """Hoja "Cambios ..." del cuadro mensual, con los valores calculados por Excel."""
    try:
        wb = openpyxl.load_workbook(ruta, data_only=True)
    except FileNotFoundError as e:
        raise ErrorPlanilla("No se encontró el archivo. ¿Se movió o cambió de nombre?") from e
    except PermissionError as e:
        raise ErrorPlanilla("No se pudo leer el archivo. Ciérralo en Excel e inténtalo de nuevo.") from e
    except Exception as e:
        raise ErrorPlanilla("El archivo no es un Excel .xlsx válido (¿está protegido con contraseña?).") from e
    ws = next((s for s in wb if s.title.lower().startswith("cambios")), None)
    if ws is None:
        raise ErrorPlanilla("El archivo no tiene una hoja que empiece por 'Cambios'.")
    if ws.max_row > MAX_FILAS or ws.max_column > MAX_COLUMNAS:  # una celda perdida en E1048576 haría recorrer un millón de filas
        raise ErrorPlanilla(f"La hoja '{ws.title}' usa más de {MAX_FILAS} filas o {MAX_COLUMNAS} columnas: no parece un cuadro mensual. "
                            "Borra las filas y columnas sobrantes en Excel y vuelve a guardar.")
    if not fechas_mensual(ws):
        raise ErrorPlanilla(
            f"La fila 3 de '{ws.title}' no tiene fechas completas.\nEscribe la primera fecha "
            "(ej. 01/10/2026), deja =+celda_anterior+1 en las demás, usa formato 'd' y guarda en Excel.")
    return ws


def fechas_mensual(ws):
    """{fecha: columna} de la fila 3 (fechas completas; con formato "d" se ven como el día)."""
    return {ws.cell(3, c).value.date(): c for c in range(6, ws.max_column + 1)
            if isinstance(ws.cell(3, c).value, datetime)}


def lunes_disponibles(ws):
    """Lunes con su domingo anterior y los 7 días de la semana en el cuadro."""
    f = fechas_mensual(ws)
    if es_nuevo(ws):
        # Formato 2027: semanas de lunes a domingo, sin columna del domingo anterior.
        return [d for d in sorted(f) if d.weekday() == 0
                and all(d + timedelta(k) in f for k in range(7))]
    return [d for d in sorted(f) if d.weekday() == 0
            and all(d + timedelta(k) in f for k in range(-1, 7))]


def _leer_disponibilidades(wb):
    """Hoja «Disponibilidades …» del formato 2027.

    Devuelve ({fecha: {servicio: [(nombre, código)]}}, {nombre: especificidades}).
    La hoja tiene dos bloques (especialidades y procedimientos) con las mismas columnas de fecha.
    """
    hoja = next((wb[s] for s in wb.sheetnames if str(s).strip().lower().startswith("disponibilidades")), None)
    if hoja is None:
        return {}, {}
    cabecera, cols = None, {}
    for r in range(1, min(hoja.max_row, 12) + 1):
        candidatas = {c: hoja.cell(r, c).value.date() for c in range(4, hoja.max_column + 1)
                      if isinstance(hoja.cell(r, c).value, datetime)}
        if len(candidatas) >= 5:
            cabecera, cols = r, candidatas
            break
    if cabecera is None:
        return {}, {}
    por_fecha, esp_por_nombre = {}, {}
    for r in range(cabecera + 1, hoja.max_row + 1):
        nombre = hoja.cell(r, 3).value
        if not isinstance(nombre, str) or not nombre.strip():
            continue
        e1 = str(hoja.cell(r, 1).value or "").strip()
        e2 = str(hoja.cell(r, 2).value or "").strip()
        srv = DISP_SRV_NUEVO.get(e2) or DISP_SRV_NUEVO.get(e1)
        valores = [(c, hoja.cell(r, c).value) for c in cols]
        valores = [(c, v.strip()) for c, v in valores if isinstance(v, str) and v.strip() in DISP_VENTANAS]
        if not valores:
            continue  # leyendas, filas sin disponibilidad
        esp_por_nombre.setdefault(nombre.strip(), set()).update(x for x in (e1, e2) if x)
        if srv is None:
            continue
        for c, v in valores:
            por_fecha.setdefault(cols[c], {}).setdefault(srv, []).append((nombre.strip(), v))
    return por_fecha, esp_por_nombre


def _ventanas_dia(por_fecha, fecha, srv):
    """[(inicio, fin, nombre)] de disponibilidad ya recortadas al día `fecha` (horas 0..24)."""
    out = []
    for nombre, codigo in por_fecha.get(fecha, {}).get(srv, []):
        a, b = DISP_VENTANAS[codigo]
        if b <= 24:
            out.append((a, b, nombre))
        else:
            out.append((a, 24, nombre))  # el resto del turno se agrega al día siguiente
    for nombre, codigo in por_fecha.get(fecha - timedelta(1), {}).get(srv, []):
        a, b = DISP_VENTANAS[codigo]
        if b > 24:
            out.append((0, b - 24, nombre))
    # Unir ventanas del mismo médico que se tocan o se superponen (p. ej. disp_s del sábado
    # que sigue el domingo con disp_f: la disponibilidad del domingo es una sola de 24 h).
    por_nombre = {}
    for a, b, nombre in out:
        por_nombre.setdefault(nombre, []).append((a, b))
    unidas = []
    for nombre, tramos in por_nombre.items():
        tramos.sort()
        for a, b in tramos:
            if unidas and unidas[-1][2] == nombre and a <= unidas[-1][1]:
                unidas[-1] = (unidas[-1][0], max(unidas[-1][1], b), nombre)
            else:
                unidas.append((a, b, nombre))
    return sorted(unidas, key=lambda x: (x[0], x[1], x[2]))


def _leer_mensual_nuevo(ws, lunes):
    """Formato 2027: una fila por médico, jornada en B, ESP1/ESP2 en C/D y hoja Disponibilidades."""
    from .catalogo import leer_catalogo

    catalogo = leer_catalogo(ws.parent, IGNORAR_NUEVO)
    if not catalogo.codigos:
        error = next((a["mensaje"] for a in catalogo.avisos if a["tipo"] == "error"), "")
        raise ErrorPlanilla(error or "La hoja 'Horarios' no tiene turnos legibles.")
    fechas = fechas_mensual(ws)
    semana = [lunes + timedelta(d) for d in range(-1, 7)]
    turnos = [[] for _ in range(8)]
    disp = [dict() for _ in range(8)]
    disp_rangos = [dict() for _ in range(8)]
    densito = [[] for _ in range(8)]
    desconocidos = {}
    nombres_esp = {}
    por_fecha, esp_av = _leer_disponibilidades(ws.parent)
    for r in range(4, ws.max_row + 1):
        nombre = ws.cell(r, 5).value
        if not isinstance(nombre, str) or not nombre.strip():
            break  # fin de la tabla de médicos (después vienen las tablas de chequeo)
        nombre = nombre.strip()
        esp = {str(ws.cell(r, 3).value or "").strip(), str(ws.cell(r, 4).value or "").strip()}
        nombres_esp.setdefault(nombre, set()).update(e for e in esp if e)
        for i, d in enumerate(semana):
            c = fechas.get(d)
            if c is None:
                continue
            v = ws.cell(r, c).value
            if not isinstance(v, str):
                continue
            for p in map(norm_codigo, v.split("/")):
                if not p or p in IGNORAR_NUEVO:
                    continue
                if p in catalogo.codigos:
                    c = catalogo.codigos[p]
                    for a, b in c.tramos:
                        turnos[i].append((c.srv, a, b, c.remoto, nombre))
                    if c.srv == "DENSITO" and nombre not in densito[i]:
                        densito[i].append(nombre)
                elif i:  # el domingo anterior es índice 0: no se reporta
                    desconocidos.setdefault(p, []).append((nombre, semana[i]))
    for nombre, esp in esp_av.items():
        nombres_esp.setdefault(nombre, set()).update(esp)
    for i, d in enumerate(semana):
        servicios = set(por_fecha.get(d, {})) | set(por_fecha.get(d - timedelta(1), {}))
        for srv in servicios:
            ventanas = _ventanas_dia(por_fecha, d, srv)
            if not ventanas:
                continue
            disp_rangos[i][srv] = ventanas
            if srv != "DENSITO":
                nombres = list(dict.fromkeys(n for _, _, n in ventanas))
                disp[i][srv] = " / ".join(nombres)
    festivos = []
    for d in semana[1:]:
        c = fechas.get(d)
        festivos.append(bool(c and str(ws.cell(2, c).value or "").strip().endswith("F")))
    return dict(turnos=turnos, disp=disp, disp_rangos=disp_rangos, densito=densito,
                festivos=festivos, nombres_esp=nombres_esp, desconocidos=sorted(desconocidos),
                dias=semana[1:], desconocidos_detalle=desconocidos, nuevo=True, catalogo=catalogo)


def leer_mensual(ws, lunes):
    if es_nuevo(ws):
        return _leer_mensual_nuevo(ws, lunes)
    fechas = fechas_mensual(ws)
    semana = [lunes + timedelta(d) for d in range(-1, 7)]  # domingo anterior + lunes..domingo
    faltan = [f.strftime("%d/%m/%Y") for f in semana if f not in fechas]
    if faltan:
        raise ErrorPlanilla(f"'{ws.title}' no tiene columnas para: {', '.join(faltan)}")
    dias = [fechas[f] for f in semana]
    festivos = [str(ws.cell(2, c).value).endswith("F") for c in dias[1:]]

    turnos = [[] for _ in range(8)]  # (servicio, inicio, fin, remoto, nombre)
    disp = [dict() for _ in range(8)]
    densito = [[] for _ in range(8)]
    desconocidos = {}  # código -> [(médico, fecha)]
    nombres_esp = {}
    for r in range(4, ws.max_row + 1):
        nombre = ws.cell(r, 5).value
        if isinstance(nombre, str) and nombre.startswith("CONTINGENCIA"):
            break  # debajo solo hay contingencia y filas de control
        if not isinstance(nombre, str) or not nombre.strip():
            continue
        nombre = nombre.strip()
        esp = {str(ws.cell(r, 2).value or "").strip(), str(ws.cell(r, 3).value or "").strip()}
        nombres_esp.setdefault(nombre, set()).update(esp)
        es_disp = str(ws.cell(r, 4).value or "").strip().lower() == "disp"
        srv_disp = DISP_SRV.get(str(ws.cell(r, 3).value or "").strip())
        for d, c in enumerate(dias):
            v = ws.cell(r, c).value
            if not isinstance(v, str):
                continue
            for p in map(norm_codigo, v.split("/")):
                if p.lower() == "disp":
                    if es_disp and srv_disp:
                        disp[d][srv_disp] = nombre
                elif p in CODIGOS:
                    srv, tramos, rem = CODIGOS[p]
                    if srv == "DENSITO":
                        if nombre not in densito[d]:
                            densito[d].append(nombre)
                        continue
                    for a, b in tramos:
                        turnos[d].append((srv, a, b, rem, nombre))
                elif p and p not in IGNORAR:
                    if d:  # d=0 es el domingo anterior
                        desconocidos.setdefault(p, []).append((nombre, semana[d]))
    return dict(turnos=turnos, disp=disp, densito=densito, festivos=festivos,
                nombres_esp=nombres_esp, desconocidos=sorted(desconocidos), dias=semana[1:],
                desconocidos_detalle=desconocidos)


# ---------------------------------------------------------------- reglas de lectura
def linea_tiempo(turnos, slots, disp_ant, disp_hoy, dia_completo):
    """Filas (inicio, texto franja, nombre, etiqueta, tipo) de un servicio en un día.

    turnos: [(inicio, fin, remoto, nombre)]; slots: franjas estándar que se
    muestran vacías si nadie las cubre. Los huecos sin turno van a
    disponibilidad: hasta las 7 am el del día anterior, después el del día.
    """
    if not turnos and not slots and (disp_ant is None or disp_hoy is None or disp_ant == disp_hoy):
        return [(dia_completo[0], disp_hoy or disp_ant, dia_completo[1], "disp")]
    filas = []
    for a, b, rem, n in sorted(turnos):
        filas.append(((2 if rem else 1, a), franja(a, b), n, "Remoto" if rem else None,
                      "remoto" if rem else "turno"))
    for a, b, rem in slots:
        if not any(t[0] == a and t[1] == b and (t[2] or not rem) for t in turnos):
            filas.append(((2 if rem else 1, a), franja(a, b), None, "Remoto" if rem else None,
                          "remoto" if rem else "turno"))
    # huecos de 0 a 24
    cubiertos = sorted((a, min(b, 24)) for a, b, _, _ in turnos)
    huecos, t0 = [], 0
    for a, b in cubiertos:
        if a > t0:
            huecos.append((t0, a))
        t0 = max(t0, b)
    if t0 < 24:
        huecos.append((t0, 24))
    tramos = []
    for a, b in huecos:
        if a < 7 < b:
            tramos += [(a, 7, disp_ant), (7, b, disp_hoy)]
        else:
            tramos.append((a, b, disp_ant if b <= 7 else disp_hoy))
    unidos = []
    for a, b, n in tramos:
        if unidos and unidos[-1][1] == a and unidos[-1][2] == n:
            unidos[-1] = (unidos[-1][0], b, n)
        else:
            unidos.append((a, b, n))
    for a, b, n in unidos:
        filas.append(((0 if a == 0 else 3, a), franja(a, b), n, "Disponibilidad", "disp"))
    return [f[1:] for f in sorted(filas, key=lambda f: f[0])]


SLOTS = {"NEURO": [(7, 13, False), (13, 19, False), (7, 13, True), (14, 22, True)],
         "MSK": [(7, 13, False), (13, 21, False)],
         "ABD": [(7, 13, False), (13, 19, False)],
         "TORAX": [(7, 13, False), (13, 19, False)]}
DIA_COMPLETO = {"TORAX": ("Disponibilidad", "Disponibilidad Torax")}
DIA_COMPLETO_DEF = ("12:00 am - 11:59 pm (24h)", "Disponibilidad")


def _linea_con_ventanas(turnos, ventanas, dia_completo=None, limite=(0, 24)):
    """Filas de un día: turnos, y para lo que queda libre, las ventanas de disponibilidad.

    turnos: [(inicio, fin, remoto, nombre)]; ventanas: [(inicio, fin, nombre)] en horas 0..24.
    Lo que no tiene ni turno ni ventana queda como fila sin nombre (pendiente).
    """
    filas = []
    for a, b, rem, n in sorted(turnos):
        filas.append((a, (franja(a, b), n, "Remoto" if rem else None, "remoto" if rem else "turno")))
    lo, hi = limite
    cubierto = sorted((max(lo, a), min(hi, b)) for a, b, _, _ in turnos if b > lo and a < hi)
    huecos, cursor = [], lo
    for a, b in cubierto:
        if a > cursor:
            huecos.append((cursor, a))
        cursor = max(cursor, b)
    if cursor < hi:
        huecos.append((cursor, hi))
    for ga, gb in huecos:
        puntos = {ga, gb}
        for wa, wb, _ in ventanas:
            if wb <= ga or wa >= gb:
                continue
            puntos.add(max(ga, wa))
            puntos.add(min(gb, wb))
        puntos = sorted(x for x in puntos if ga <= x <= gb)
        tramos = []
        for p, q in zip(puntos, puntos[1:]):
            if q <= p:
                continue
            nombres = tuple(dict.fromkeys(n for wa, wb, n in ventanas if wa <= p and wb >= q))
            if tramos and tramos[-1][1] == p and tramos[-1][2] == nombres:
                tramos[-1] = (tramos[-1][0], q, nombres)
            else:
                tramos.append((p, q, nombres))
        for p, q, nombres in tramos:
            if nombres:
                filas.append((p, (franja(p, q), " / ".join(nombres), "Disponibilidad", "disp")))
            elif dia_completo and p == 0 and q == 24:
                filas.append((p, (dia_completo[0], None, dia_completo[1], "disp")))
            else:
                filas.append((p, (franja(p, q), None, "Disponibilidad", "disp")))
    filas.sort(key=lambda x: (x[0], 0 if x[1][3] != "disp" else 1))
    return [f[1] for f in filas]


def _filas_servicio_nuevo(datos, srv, d):
    i = d + 1
    habil = d < 5 and not datos["festivos"][d]
    turnos = [(a, b, rem, n) for s, a, b, rem, n in datos["turnos"][i] if s == srv]
    ventanas = [(a, b, n) for a, b, n in datos.get("disp_rangos", [{}] * 8)[i].get(srv, [])]
    if srv in ("NEURO", "MSK", "ABD", "TORAX"):
        return _linea_con_ventanas(turnos, ventanas, DIA_COMPLETO.get(srv, DIA_COMPLETO_DEF))
    if srv == "CARDIO":
        filas = [(franja(a, b), n, "CORAZON", "turno") for a, b, _, n in sorted(turnos)]
        return filas + [("Disponibilidad", datos["disp"][i].get(srv), "Disponibilidad Corazon", "disp")]
    if srv == "MAMA":
        filas = [(franja(a, b), n, None, "turno") for a, b, _, n in sorted(turnos)]
        if habil:
            for a, b in (M, T):
                if not any(t[0] == a and t[1] == b for t in turnos):
                    filas.append((franja(a, b), None, None, "turno"))
            filas.sort(key=lambda f: f[0] != franja(*M))
        if datos["disp"][i].get(srv) or not habil:
            filas.append(("Disponibilidad", datos["disp"][i].get(srv), "Disponibilidad Resonancia Mama", "disp"))
        return filas
    if srv == "DENSITO":
        return _linea_con_ventanas(turnos, ventanas, None, (7, 19))
    raise ValueError(srv)


def filas_servicio(datos, srv, d):
    """Filas del día d (0=lunes) para un panel de lectura."""
    if datos.get("nuevo"):
        return _filas_servicio_nuevo(datos, srv, d)
    i = d + 1  # índice con domingo anterior en 0
    habil = d < 5 and not datos["festivos"][d]
    turnos = [(a, b, rem, n) for s, a, b, rem, n in datos["turnos"][i] if s == srv]
    disp_hoy = datos["disp"][i].get(srv)
    if srv in SLOTS:
        return linea_tiempo(turnos, SLOTS[srv] if habil else [],
                            datos["disp"][i - 1].get(srv), disp_hoy,
                            DIA_COMPLETO.get(srv, DIA_COMPLETO_DEF))
    if srv == "CARDIO":
        filas = [(franja(a, b), n, "CORAZON", "turno") for a, b, _, n in sorted(turnos)]
        return filas + [("Disponibilidad", disp_hoy, "Disponibilidad Corazon", "disp")]
    if srv == "MAMA":
        filas = [(franja(a, b), n, None, "turno") for a, b, _, n in sorted(turnos)]
        if habil:
            for a, b in (M, T):
                if not any(t[0] == a and t[1] == b for t in turnos):
                    filas.append((franja(a, b), None, None, "turno"))
            filas.sort(key=lambda f: f[0] != franja(*M))
        if disp_hoy or not habil:
            filas.append(("Disponibilidad", disp_hoy, "Disponibilidad Resonancia Mama", "disp"))
        return filas
    if srv == "DENSITO":
        return [("7:00 am - 7:00 pm", " / ".join(datos["densito"][i]) or None, None, "turno")]
    raise ValueError(srv)


# ---------------------------------------------------------------- escritura
def estilos(ws, col, fila_turno, fila_disp, celda_remoto):
    """Copia los estilos de la plantilla para un panel que empieza en `col`."""
    def s(r, dc=0):
        return copy(ws.cell(r, col + dc)._style)
    return {"fecha": s(5), "turno": [s(fila_turno, k) for k in range(3)],
            "disp": [s(fila_disp, k) for k in range(3)],
            "remoto": copy(ws[celda_remoto]._style)}


HOJAS_LECTURA = {
    # hoja: [(columna, servicio, fila turno normal, fila disp, celda "Remoto")], ESP del listado
    "Lectura - Neuro": ([(3, "NEURO", 7, 6, "E17")], {"NEURO"}),
    "Lectura - MSK": ([(3, "MSK", 13, 12, "E26")], {"MSK"}),
    "Lectura - Abdomen": ([(3, "ABD", 13, 12, "E26")], {"ABDOMEN"}),
    "Lectura - CARDIO-TORAX AMBULATO": ([(3, "TORAX", 13, 12, "E15"), (7, "CARDIO", 12, 13, "E15")],
                                        {"CARDIO", "TORAX"}),
    "Lectura - Mamografia-Densitomet": ([(3, "MAMA", 10, 6, "E6"), (7, "DENSITO", 6, 6, "E6")],
                                        {"MAMA", "DENSITO"}),
}


def escribir_lectura(ws, datos, lunes, paneles, esp):
    """Reescribe la hoja; devuelve [(fecha, franja, servicio, tipo)] de filas sin nombre."""
    est = {col: estilos(ws, col, ft, fd, rem) for col, _, ft, fd, rem in paneles}
    for rng in [r for r in ws.merged_cells.ranges if r.min_row >= 4]:
        ws.unmerge_cells(str(rng))
    ws.delete_rows(4, ws.max_row)
    for r in range(1, 4):
        ws.cell(r, 1).value = None
    nombres = sorted(n for n, e in datos["nombres_esp"].items() if e & esp)
    for k, n in enumerate(nombres, 1):
        poner_texto(ws.cell(k, 1), n)

    fila, celdas_nombre, pendientes = 5, [], []
    for d in range(7):
        bloques = [(col, filas_servicio(datos, srv, d)) for col, srv, *_ in paneles]
        for col, filas in bloques:
            c = ws.cell(fila, col, datetime.combine(lunes + timedelta(d), datetime.min.time()))
            c._style = copy(est[col]["fecha"])
            ws.merge_cells(start_row=fila, start_column=col, end_row=fila, end_column=col + 2)
            for k, (fr, nombre, etiqueta, tipo) in enumerate(filas, fila + 1):
                base = est[col]["disp" if tipo == "disp" else "turno"]
                for j, v in enumerate((fr, nombre, etiqueta)):
                    cel = poner_texto(ws.cell(k, col + j), v)
                    cel._style = copy(base[j])
                if tipo == "remoto":
                    ws.cell(k, col + 2)._style = copy(est[col]["remoto"])
                celdas_nombre.append(ws.cell(k, col + 1).coordinate)
                if not nombre:
                    srv = next(p[1] for p in paneles if p[0] == col)
                    pendientes.append((lunes + timedelta(d), fr, srv, tipo))
        fila += 1 + max(len(f) for _, f in bloques) + 1

    ws.data_validations.dataValidation = []
    dv = DataValidation(type="list", formula1=f"$A$1:$A${max(len(nombres), 1)}", allow_blank=True)
    for cel in celdas_nombre:
        dv.add(cel)
    ws.add_data_validation(dv)
    return pendientes


def escribir_eco(ws, datos, lunes):
    # Celdas de nombres: blancas si tienen médico, gris si quedan vacías (la plantilla traía las
    # marcas de la semana con que se hizo; así no se arrastran a otras semanas)
    blanco, gris = copy(ws["G7"]._style), copy(ws["F7"]._style)
    filas_eco = FILAS_ECO_NUEVO if datos.get("nuevo") else FILAS_ECO
    filas_cj = FILAS_CJ_NUEVO if datos.get("nuevo") else FILAS_CJ
    filas_nombres = set(filas_eco.values()) | {f for d in filas_cj.values() for f in d.values()}
    if datos.get("nuevo"):
        # La plantilla venía con los horarios de octubre; el formato 2027 usa medios turnos
        # de 7-12 y 2-7 (con pausa de 12 a 2), urgencias corridas y cenizo.
        ws["C1"] = f"{MESES[lunes.month - 1]} - ECOGRAFIA"
        for celda, texto in {
            "E3": "7:00 am - 1:00 pm", "E4": "1:00 pm - 7:00 pm", "E5": "7:00 pm - 7:00 am",
            "E7": "7:00 am - 12:00 pm", "E8": "2:00 pm - 7:00 pm",
            "E9": "7:00 am - 12:00 pm", "E10": "2:00 pm - 7:00 pm",
            "E11": "7:00 am - 12:00 pm", "E12": "2:00 pm - 7:00 pm",
            "E13": "7:00 am - 12:00 pm", "E14": "2:00 pm - 7:00 pm",
            "E18": "7:00 am - 12:00 pm", "E19": "2:00 pm - 7:00 pm",
            "E20": "7:00 am - 12:00 pm", "E21": "2:00 pm - 7:00 pm",
            "E23": "7:00 am - 1:00 pm", "E24": "2:00 pm - 5:00 pm",
            "E26": "7:00 am - 12:00 pm", "E29": "7:00 am - 12:00 pm", "E31": "2:00 pm - 5:00 pm",
        }.items():
            ws[celda] = texto
    for r in range(3, 35):
        for c in range(6, 13):
            ws.cell(r, c).value = None
    for r in range(1, ws.max_row + 1):
        ws.cell(r, 2).value = None
    for k, n in enumerate(sorted(datos["nombres_esp"]), 1):
        poner_texto(ws.cell(k, 2), n)

    ws["F2"] = datetime.combine(lunes, datetime.min.time())
    for d in range(7):
        col = 6 + d
        letra = ws.cell(2, col).column_letter
        ws.cell(1, col).value = (f'=TEXT({letra}2,"dddd")&" FESTIVO"' if datos["festivos"][d]
                                 else f"=+{letra}2")
        celdas = {}
        for srv, a, b, _, n in datos["turnos"][d + 1]:
            fila = filas_cj[srv].get((a, b)) if srv in filas_cj else filas_eco.get((srv, a))
            if fila:
                celdas.setdefault(fila, []).append(n)
        if datos["disp"][d + 1].get("PROCED"):
            celdas[16] = [datos["disp"][d + 1]["PROCED"]]
        for fila, ns in celdas.items():
            poner_texto(ws.cell(fila, col), " / ".join(dict.fromkeys(ns)))
        for fila in filas_nombres:
            ws.cell(fila, col)._style = copy(blanco if ws.cell(fila, col).value else gris)


def limpiar_manuales(wb):
    vac = wb["VACACIONES"]
    for r in range(3, vac.max_row + 1):
        for c in range(2, 5):
            vac.cell(r, c).value = None
    est = wb["Asignación de estudios"]
    for r in (6, 7, 8, 9, 14, 15, 19, 20, 24, 25):
        for c in range(4, 8):
            est.cell(r, c).value = None
    est["B14"] = None


def construir(ws, lunes):
    """Planilla semanal en memoria + resumen (festivos, códigos desconocidos, filas sin nombre)."""
    datos = leer_mensual(ws, lunes)
    wb = openpyxl.load_workbook(PLANTILLA)
    escribir_eco(wb["Ecografía - ECO"], datos, lunes)
    pendientes = []
    for hoja, (paneles, esp) in HOJAS_LECTURA.items():
        pendientes += escribir_lectura(wb[hoja], datos, lunes, paneles, esp)
    limpiar_manuales(wb)
    resumen = dict(festivos=[f for f, es in zip(datos["dias"], datos["festivos"]) if es],
                   desconocidos=datos["desconocidos"], pendientes=sorted(pendientes))
    return wb, resumen, datos


def nombre_semana(lunes):
    dom = lunes + timedelta(6)
    return f"SEMANA {lunes.day} AL {dom.day} DE {MESES[dom.month - 1]}"


def ruta_libre(carpeta, lunes):
    """Primera ruta que no existe: SEMANA ....xlsx, luego ... v2.xlsx, v3..."""
    base = Path(carpeta) / nombre_semana(lunes)
    ruta, n = base.with_suffix(".xlsx"), 2
    while ruta.exists():
        ruta, n = base.with_name(f"{base.name} v{n}.xlsx"), n + 1
    return ruta


def generar(mensual, lunes, salida=None):
    wb, resumen, _ = construir(cargar_mensual(mensual), lunes)
    salida = salida or ruta_libre(Path(mensual).parent, lunes)
    wb.save(salida)
    return salida, resumen


if __name__ == "__main__":
    if len(sys.argv) not in (3, 4):
        sys.exit(__doc__)
    lunes = date.fromisoformat(sys.argv[2])
    if lunes.weekday() != 0:
        sys.exit("La fecha debe ser un lunes.")
    try:
        salida, resumen = generar(sys.argv[1], lunes, sys.argv[3] if len(sys.argv) == 4 else None)
    except ErrorPlanilla as e:
        sys.exit(str(e))
    if resumen["desconocidos"]:
        print("Aviso: códigos sin mapear (no se publican):", ", ".join(resumen["desconocidos"]))
    print("Generado:", salida)
