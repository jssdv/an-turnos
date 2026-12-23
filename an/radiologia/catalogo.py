"""Catálogo de turnos leído del propio cuadro mensual (formato 2027).

`Horarios` manda en los tramos y en el servicio; `Nom-Hrs` manda en las horas
que se usan para equidad y alertas. Las diferencias entre ambos se reportan
como avisos en vez de corregirse en silencio.
"""
from dataclasses import dataclass, field
from datetime import datetime, time


@dataclass
class Codigo:
    srv: str
    tramos: list
    remoto: bool
    grupo: str = ""
    descripcion: str = ""
    nota: str = ""
    horas_horario: float | None = None


@dataclass
class Catalogo:
    codigos: dict = field(default_factory=dict)
    horas_lab: dict = field(default_factory=dict)
    nom_hrs: dict = field(default_factory=dict)
    avisos: list = field(default_factory=list)


def _minutos(v):
    if isinstance(v, (time, datetime)):
        return v.hour * 60 + v.minute
    return None


def _hora(h):
    return f"{int(h) // 60:02d}:{int(h) % 60:02d}"


def _horas(v):
    if isinstance(v, (int, float)) and not isinstance(v, bool):
        return float(v)
    return None


def _servicio_de(grupo, codigo):
    """Grupo/código de Horarios -> servicio interno (el mismo que usan las hojas semanales)."""
    g = str(grupo or "").strip()
    if g == "NEURO":
        return "NEURO"
    if g == "MAMA":
        return "MAMA" if codigo in ("CM", "MM", "TM") else "ECO2"
    if g == "DENSITO":
        return "DENSITO"
    if g == "ABDOMEN":
        return "ABD" if codigo in ("CA", "MA", "TA") else "ECO3"
    if g == "MSK":
        return "MSK" if codigo in ("CMSK", "MMSK", "TMSK", "CMSKR", "MMSKR", "TMSKR") else "ECO4"
    if g == "PROCEDIMIENTOS":
        return "ECO5"
    if g == "TORAX":
        return "TORAX"
    if g == "CARDIO":
        return "CARDIO"
    if g == "ECOGRAFIA URGENCIAS":
        return "URG"
    if g == "ECOGRAFIA MIXTA":
        if codigo in ("C1", "M1", "T1", "MTA1", "TTA1", "CTA1"):
            return "ECO1"
        if codigo in ("C6", "M6", "T6", "MTA2", "TTA2", "CTA2"):
            return "ECO6"
        if codigo in ("CJ#", "MCJ#", "TCJ#", "MCJ", "MJ#", "TJ#"):
            return "CJ1"
        if codigo in ("MPM", "TPM", "CPM"):
            return "PM"
        return None
    if g == "IMAGEN DE LA MUJER":
        if codigo in ("MCJ2", "TCJ2", "CJ2"):
            return "CJ2"
        if codigo == "TPM":
            return "PM"
        if codigo in ("MDX", "TDX"):
            return "IGNORAR"
        return None
    if g == "HISTEROS":
        return "IGNORAR"
    return None


def leer_catalogo(wb, ignorados=()):
    """Lee Horarios y Nom-Hrs del libro mensual. Devuelve un `Catalogo` con sus avisos."""
    avisos = []

    def aviso(codigo, tipo, mensaje):
        avisos.append({"codigo": codigo, "tipo": tipo, "mensaje": mensaje})

    hojas = wb.sheetnames
    if "Horarios" not in hojas or "Nom-Hrs" not in hojas:
        return Catalogo(avisos=[{"codigo": "", "tipo": "error",
                                 "mensaje": "El cuadro no tiene las hojas 'Horarios' y 'Nom-Hrs'."}])
    h = wb["Horarios"]
    nh = wb["Nom-Hrs"]

    # Nom-Hrs: se leen las cuatro columnas descriptivas, no solo las horas.
    nom = {}
    horas_lab = {}
    for r in range(2, nh.max_row + 1):
        c = nh.cell(r, 3).value
        if not isinstance(c, str) or not c.strip():
            continue
        codigo = c.strip()
        info = {
            "desc": str(nh.cell(r, 1).value or "").strip(),
            "desc2": str(nh.cell(r, 2).value or "").strip(),
            "horas": _horas(nh.cell(r, 4).value),
        }
        if codigo in nom and nom[codigo]["horas"] != info["horas"]:
            aviso(codigo, "error",
                  f"Nom-Hrs define dos veces {codigo} con horas distintas "
                  f"({nom[codigo]['horas']} y {info['horas']}); se usa la primera.")
            continue
        nom.setdefault(codigo, info)
        if info["horas"] is not None:
            if codigo in horas_lab and horas_lab[codigo] != info["horas"]:
                aviso(codigo, "error", f"Nom-Hrs define dos veces {codigo} con horas distintas.")
            horas_lab.setdefault(codigo, info["horas"])

    codigos = {}
    grupos = set()
    grupo_actual = ""
    for r in range(2, h.max_row + 1):
        g = h.cell(r, 1).value
        if isinstance(g, str) and g.strip():
            grupo_actual = g.strip()
        codigo = h.cell(r, 2).value
        if not isinstance(codigo, str) or not codigo.strip():
            continue
        codigo = codigo.strip()
        descripcion = str(h.cell(r, 3).value or "").strip()
        nota = str(h.cell(r, 9).value or "").strip()
        grupos.add(grupo_actual)
        hrs = _horas(h.cell(r, 8).value)
        srv = _servicio_de(grupo_actual, codigo)

        d, e, f, gg = [h.cell(r, c).value for c in range(4, 8)]
        md, me, mf, mg = _minutos(d), _minutos(e), _minutos(f), _minutos(gg)
        tramos = []
        if md is not None and me is not None and mf is not None and mg is not None:
            # Turno partido: D-E y F-G (p. ej. C1: 7-12 y 14-19).
            for a, b in ((md, me), (mf, mg)):
                if b <= a:
                    b += 24 * 60
                tramos.append((int(a / 60), int(b / 60)))
        elif md is not None and mf is not None:
            if mf <= md:
                mf += 24 * 60
            tramos.append((int(md / 60), int(mf / 60)))
        duracion = sum(b - a for a, b in tramos)
        if hrs is not None and tramos and abs(duracion - hrs) > 0.01:
            if len(tramos) == 1 and md is not None:
                # La hora fin del Excel no cuadra con Cantidad Horas (TC, MCJ):
                # se usa el inicio y la duración que declara el propio libro.
                tramos = [(int(md / 60), int(md / 60 + hrs))]
                aviso(codigo, "correccion",
                      f"Horarios: la hora fin de {codigo} no cuadra con Cantidad Horas "
                      f"({hrs:g} h); se usa {_hora(md)}–{_hora(md + hrs * 60)}.")
            elif hrs == 0 and not tramos:
                pass
            else:
                aviso(codigo, "error",
                      f"Horarios: {codigo} declara {duracion:g} h en sus tramos pero "
                      f"Cantidad Horas dice {hrs:g}.")
        elif (md is None or mf is None) and hrs not in (None, 0):
            aviso(codigo, "error",
                  f"Horarios: no se pudo leer la hora de inicio/fin de {codigo}; "
                  f"se reporta para revisar.")
        if codigo not in ignorados and srv is None:
            aviso(codigo, "error",
                  f"Horarios: no se reconoce el grupo '{grupo_actual}' del código {codigo}.")
        if srv in (None, "IGNORAR"):
            continue
        remoto = "remoto" in descripcion.lower() or codigo.endswith("R")
        nuevo = Codigo(srv=srv, tramos=tramos, remoto=remoto, grupo=grupo_actual,
                       descripcion=descripcion, nota=nota, horas_horario=hrs)
        viejo = codigos.get(codigo)
        if viejo is None:
            codigos[codigo] = nuevo
        elif (viejo.srv, viejo.tramos) != (nuevo.srv, nuevo.tramos):
            aviso(codigo, "error", f"Horarios define dos veces {codigo} con horarios distintos; se usa la primera.")

    # Contraste de horas en los códigos base (los compuestos pueden incluir pausas o
    # solapes que el libro calcula a mano; se usan las horas de Nom-Hrs).
    for codigo, c in codigos.items():
        if "/" in codigo or c.horas_horario is None or codigo not in horas_lab:
            continue
        if abs(c.horas_horario - horas_lab[codigo]) > 0.01:
            aviso(codigo, "error",
                  f"{codigo}: Horarios dice {c.horas_horario:g} h y Nom-Hrs {horas_lab[codigo]:g} h.")
    return Catalogo(codigos=codigos, horas_lab=horas_lab, nom_hrs=nom, avisos=avisos)
