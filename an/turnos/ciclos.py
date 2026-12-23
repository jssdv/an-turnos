"""Ciclos rotativos de Esterilización: lectura, interpretación y validación.

Los patrones son matrices inmutables halladas con CP-SAT sobre la configuración del
backup: 13 colaboradores, 42 h semanales, Ropa deseable y sin PT-6. Cada etiqueta de
una celda mezcla el turno con el número de puesto:

    M1     mañana (06-12) en el puesto 1
    T2     tarde (12-18) en el puesto 2
    M1/T2  turno largo: mañana en el puesto 1 y tarde en el puesto 2
    NC1    noche (18-06) en el puesto 1
    L      libre

Los números de puesto son los del catálogo del área (1 Lavado, 2 Autoclave,
3 Sterrad/Óxido-Apoyo en Lavado, 4 Cuarto estéril, 5 Ropa). Ropa es deseable.

Los patrones se guardan sin nombres: solo id de colaborador y etiqueta. El libro
Excel se arma con los nombres del backup en tiempo de generación.
"""
from __future__ import annotations

import json
import re
from collections import Counter, defaultdict
from dataclasses import dataclass
from datetime import date, timedelta
from pathlib import Path

from . import demanda as dem, reglas

RUTA_PATRONES = Path(__file__).with_name("patrones_esterilizacion.json")
INICIO_ANCLA = date(2026, 11, 30)  # lunes del patrón; solo fija la fase del ciclo
SEMANAS = (4, 5)
MINUTOS_TRAMO = 30
TRAMOS_DIA = 48

# Franjas horarias que cubre cada mitad, en tramos de 30 minutos desde las 00:00.
_TRAMOS = {"M": range(12, 24), "T": range(24, 36), "N": range(36, 48)}
_FIN = {"M": 24, "T": 36, "N": 48}  # fin exclusivo; la noche sigue en los tramos 0-11 del día siguiente

_RE_M = re.compile(r"^M([1-9])$")
_RE_T = re.compile(r"^T([1-9])$")
_RE_NC = re.compile(r"^NC([1-9])$")
_RE_LARGO = re.compile(r"^M([1-9])/T([1-9])$")


@dataclass(frozen=True)
class CodigoManual:
    """Código que se escribe a mano en el esquema y no forma parte del patrón rotativo."""

    codigo: str
    nombre: str
    grupo: str  # "novedad": descuenta jornada; "banco": pago de horas a favor del colaborador
    horas: int  # horas de jornada que descuenta (novedad) o que paga el banco (banco)
    descripcion: str


# Los códigos manuales no cubren ningún puesto ni los asigna el solver. Se escriben
# en la celda en lugar de un turno, por día completo (o en una celda libre).
CODIGOS_MANUALES: dict[str, CodigoManual] = {
    "VAC": CodigoManual("VAC", "Vacaciones", "novedad", 6,
                        "Vacaciones: novedad de día completo; descuenta 6 h de la jornada esperada."),
    "CAL": CodigoManual("CAL", "Calamidad", "novedad", 6,
                        "Calamidad: novedad de día completo; descuenta 6 h de la jornada esperada."),
    "AUS": CodigoManual("AUS", "Ausencia", "novedad", 6,
                        "Ausencia: novedad de día completo; descuenta 6 h de la jornada esperada."),
    "SUS": CodigoManual("SUS", "Suspensión", "novedad", 6,
                        "Suspensión: novedad de día completo; descuenta 6 h de la jornada esperada."),
    "PT-6": CodigoManual("PT-6", "Pago de turno de 6 h", "banco", 6,
                         "Pago de banco: 6 h a favor del colaborador; no es trabajo ni cubre servicio."),
    "PT-12": CodigoManual("PT-12", "Pago de turno de 12 h", "banco", 12,
                          "Pago de banco: 12 h a favor del colaborador; no es trabajo ni cubre servicio."),
}


def codigos_manuales() -> list[str]:
    """Códigos manuales fuera de patrón, en orden estable."""
    return list(CODIGOS_MANUALES)


def es_codigo_manual(etiqueta: str) -> bool:
    return etiqueta.strip().upper() in CODIGOS_MANUALES


def descripcion_codigo_manual(etiqueta: str) -> str:
    return CODIGOS_MANUALES[etiqueta.strip().upper()].descripcion


@dataclass(frozen=True)
class Mitades:
    """Puesto (1-9; 0 = no trabaja) de cada mitad del día."""

    manana: int = 0
    tarde: int = 0
    noche: int = 0

    @property
    def horas(self) -> int:
        return (6 if self.manana else 0) + (6 if self.tarde else 0) + (12 if self.noche else 0)


def interpretar(etiqueta: str) -> Mitades:
    """Devuelve las mitades de una etiqueta válida. Lanza ValueError si no lo es."""
    e = etiqueta.strip().upper()
    if e == "L":
        return Mitades()
    if (m := _RE_M.match(e)):
        return Mitades(manana=int(m.group(1)))
    if (m := _RE_T.match(e)):
        return Mitades(tarde=int(m.group(1)))
    if (m := _RE_NC.match(e)):
        return Mitades(noche=int(m.group(1)))
    if (m := _RE_LARGO.match(e)):
        return Mitades(manana=int(m.group(1)), tarde=int(m.group(2)))
    raise ValueError(f"Etiqueta de turno+puesto no reconocida: {etiqueta!r}")


def codigo_turno(etiqueta: str) -> str:
    """Código del catálogo de turnos que corresponde a una etiqueta (para `reglas.validar`)."""
    m = interpretar(etiqueta)
    if m.noche:
        return "NC"
    if m.manana and m.tarde:
        return "C"
    if m.manana:
        return "M"
    if m.tarde:
        return "T"
    return "L"


def etiquetas_validas(puestos=range(1, 6)) -> list[str]:
    """Todas las etiquetas que se pueden escribir en la plantilla, en orden estable."""
    puestos = list(puestos)
    out = ["L"]
    out += [f"M{p}" for p in puestos]
    out += [f"T{p}" for p in puestos]
    out += [f"NC{p}" for p in puestos]
    out += [f"M{a}/T{b}" for a in puestos for b in puestos]
    return out


def descripcion_etiqueta(etiqueta: str) -> str:
    """Texto corto para la tabla de combinaciones de la hoja."""
    m = interpretar(etiqueta)
    if etiqueta == "L":
        return "Libre"
    if m.noche:
        return f"Noche (18-06) en puesto {m.noche}"
    if m.manana and m.tarde:
        if m.manana == m.tarde:
            return f"Turno largo (06-18), puesto {m.manana} todo el día"
        return f"Turno largo: mañana en puesto {m.manana}, tarde en puesto {m.tarde}"
    if m.manana:
        return f"Mañana (06-12) en puesto {m.manana}"
    return f"Tarde (12-18) en puesto {m.tarde}"


def cargar_documento(ruta: Path | str | None = None) -> dict:
    return json.loads(Path(ruta or RUTA_PATRONES).read_text(encoding="utf-8"))


def cargar_patron(semanas: int, ruta: Path | str | None = None) -> dict[int, list[str]]:
    """{colab_id: [etiquetas de 7*semanas días desde un lunes]}."""
    doc = cargar_documento(ruta)
    try:
        datos = doc["patrones"][str(semanas)]["colaboradores"]
    except KeyError as e:  # pragma: no cover - archivo interno
        raise ValueError(f"No hay patrón para {semanas} semanas") from e
    return {int(cid): list(etiquetas) for cid, etiquetas in sorted(datos.items(), key=lambda x: int(x[0]))}


def resumen_patron(ctx, semanas: int, patron: dict[int, list[str]] | None = None) -> dict:
    """Resumen verificable de un patrón: horas, noches, libres, faltantes y Ropa.

    `faltantes_h` es la suma de persona-hora obligatoria sin cubrir por puesto y
    tramo de 30 min en una vuelta completa (el borde se evalúa con la noche del
    último día). `ropa_h` es la parte deseable (puesto 5) efectivamente cubierta.
    """
    patron = patron or cargar_patron(semanas)
    fechas = [INICIO_ANCLA + timedelta(days=i) for i in range(7 * semanas)]
    ids = [p.id for p in ctx.colabs if p.en_solver]
    faltan = 0.0
    ropa = 0.0
    for i, f in enumerate(fechas):
        cubierto = _cobertura_dia(ctx, patron, fechas, i)
        req = dem.demanda_por_puesto(ctx, f, con_ayer=True)
        for qid, (obl, des) in req.items():
            for t in range(TRAMOS_DIA):
                if cubierto[qid][t] < obl[t]:
                    faltan += (obl[t] - cubierto[qid][t]) * 0.5
                if des[t]:
                    ropa += min(cubierto[qid][t], obl[t] + des[t]) * 0.5 - min(cubierto[qid][t], obl[t]) * 0.5
    por_persona = {}
    for cid in ids:
        filas = patron[cid]
        horas = [sum(interpretar(filas[w * 7 + k]).horas for k in range(7)) for w in range(semanas)]
        por_persona[cid] = {
            "horas_semana": horas,
            "total": sum(horas),
            "noches": sum(1 for e in filas if interpretar(e).noche),
            "libres": sum(1 for e in filas if e == "L"),
            "etiquetas": dict(Counter(filas)),
        }
    return {"semanas": semanas, "faltantes_h": faltan, "ropa_h": ropa, "por_persona": por_persona,
            "etiquetas": dict(Counter(e for filas in patron.values() for e in filas))}


def _cobertura_dia(ctx, patron, fechas, i) -> dict[int, list[int]]:
    """Cuerpo de la comprobación por puesto/tramo; separado para que también lo usen las pruebas."""
    salida = defaultdict(lambda: [0] * TRAMOS_DIA)
    for cid, etiquetas in patron.items():
        i = i % len(etiquetas)
        m = interpretar(etiquetas[i])
        if m.manana:
            for t in _TRAMOS["M"]:
                salida[m.manana][t] += 1
        if m.tarde:
            for t in _TRAMOS["T"]:
                salida[m.tarde][t] += 1
        if m.noche:
            for t in _TRAMOS["N"]:
                salida[m.noche][t] += 1
        if i:
            m_ant = interpretar(etiquetas[i - 1])
        else:
            m_ant = interpretar(etiquetas[-1])  # noche del último día que entra al primero
        if m_ant.noche:
            for t in range(0, 12):
                salida[m_ant.noche][t] += 1
    return salida


def validar_ciclo(ctx, semanas: int, patron: dict[int, list[str]] | None = None,
                  inicio: date | None = None) -> list[str]:
    """Valida el patrón como ciclo indefinido y devuelve una lista de problemas.

    - Forma: 13 personas × 7*semanas etiquetas.
    - Permisos: turnos y puestos permitidos de cada colaborador.
    - Reglas: `reglas.validar` sobre dos vueltas seguidas (descansos, noches, libres…).
    - Cobertura obligatoria por puesto y tramo de 30 min, incluyendo la noche que
      cruza medianoche y el borde de la última semana con la primera.
    """
    patron = patron or cargar_patron(semanas)
    inicio = inicio or INICIO_ANCLA
    if inicio.weekday() != 0:
        raise ValueError("El inicio de un ciclo debe ser lunes.")
    n = 7 * semanas
    errores: list[str] = []
    activos = [p for p in ctx.colabs if p.en_solver]
    if set(patron) != {p.id for p in activos}:
        errores.append(f"El patrón trae {sorted(patron)}; se esperaban {sorted(p.id for p in activos)}.")
    for p in activos:
        etiquetas = patron.get(p.id, [])
        if len(etiquetas) != n:
            errores.append(f"{p.id}: {len(etiquetas)} etiquetas, se esperaban {n}.")
            continue
        permitidos_puesto = None if p.puestos_permitidos is None else {
            ctx.puestos[q].numero for q in p.puestos_permitidos if q in ctx.puestos}
        for i, e in enumerate(etiquetas):
            try:
                m = interpretar(e)
            except ValueError as err:
                errores.append(f"{p.id} día {i + 1}: {err}")
                continue
            cod = codigo_turno(e)
            if cod != "L" and p.permitidos is not None and cod not in p.permitidos:
                errores.append(f"{p.id} día {i + 1}: turno {cod} no permitido ({e}).")
            for num in (m.manana, m.tarde, m.noche):
                if num and permitidos_puesto is not None and num not in permitidos_puesto:
                    errores.append(f"{p.id} día {i + 1}: puesto {num} no permitido ({e}).")
    if errores:
        return errores

    # Reglas del núcleo sobre dos vueltas seguidas; el borde se evalúa con la última
    # noche del ciclo anterior. Los días son reales, con sus domingos y festivos.
    fechas = [inicio + timedelta(days=i) for i in range(2 * n)]
    cuadro = {}
    for p in activos:
        for i in range(2 * n):
            cuadro[p.id, fechas[i]] = codigo_turno(patron[p.id][i % n])
    previo = {}
    for p in activos:
        previo[p.id, inicio - timedelta(days=1)] = codigo_turno(patron[p.id][-1])
    for a in reglas.validar(ctx, cuadro, fechas, fijos=set(), previo=previo):
        errores.append(f"reglas: {a.nivel}: {a.fecha or ''} {a.colab_id or ''} {a.texto}".replace("  ", " "))
    # Cobertura por puesto y tramo en la segunda vuelta (todos los días ya tienen ayer).
    for i in range(n, 2 * n):
        f = fechas[i]
        cubierto = _cobertura_dia(ctx, patron, fechas, i)
        req = dem.demanda_por_puesto(ctx, f, con_ayer=True)
        for qid, (obl, _des) in req.items():
            faltan = sum(max(0, obl[t] - cubierto[qid][t]) for t in range(TRAMOS_DIA))
            if faltan:
                errores.append(f"cobertura: {f.isoformat()} puesto {qid}: faltan {faltan} tramos de 30 min.")
    return errores
