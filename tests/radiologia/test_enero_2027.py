"""Formato 2027 del cuadro mensual: una fila por médico, hoja Disponibilidades y horarios nuevos."""
from datetime import date, timedelta
from io import BytesIO
from pathlib import Path

import openpyxl
import pytest

from an.radiologia import analisis as a
from an.radiologia import generar_semana as g

RAIZ = Path(__file__).resolve().parents[2]
ENERO = RAIZ / "ejemplos" / "radiologia" / "Asignación Radiólogos Enero 2027.xlsx"
LUNES = [date(2027, 1, 4), date(2027, 1, 11), date(2027, 1, 18), date(2027, 1, 25)]


@pytest.fixture(scope="module")
def ws():
    return g.cargar_mensual(ENERO)


def test_detecta_formato_y_semanas(ws):
    assert g.es_nuevo(ws)
    assert g.lunes_disponibles(ws) == LUNES


def test_lee_todos_los_lunes_sin_desconocidos(ws):
    for lunes in LUNES:
        datos = g.leer_mensual(ws, lunes)
        assert datos["nuevo"] is True
        assert datos["dias"] == [lunes + timedelta(k) for k in range(7)]
        assert datos["desconocidos"] == [], datos["desconocidos"]
        assert len(datos["turnos"]) == 8
    # El «H» de cada semana es un total de horas, no un día.
    f = g.fechas_mensual(ws)
    assert date(2027, 1, 4) in f


def test_festivos_marcados_con_f_en_la_fila_2(ws):
    festivos = {l: g.leer_mensual(ws, l)["festivos"] for l in LUNES}
    assert festivos[date(2027, 1, 11)] == [True, False, False, False, False, False, False]
    assert not any(festivos[date(2027, 1, 4)])
    assert not any(festivos[date(2027, 1, 18)])
    assert not any(festivos[date(2027, 1, 25)])


def test_codigos_nuevos_y_horarios(ws):
    d = g.leer_mensual(ws, date(2027, 1, 4))
    lunes, martes, miercoles, jueves = d["turnos"][1:5]
    # Lectura corrida 7-19 (antes eran 7-13 / 13-19).
    assert ("NEURO", 7, 19, False, "Meneses Payan, Carlos Armando") in lunes
    # Densitometría ahora es un turno de media jornada.
    assert ("DENSITO", 7, 13, False, "Rojas Pedraza, Lina Katherine") in jueves
    # Código compuesto «mañana de lectura + tarde de ecografía».
    assert any(s == "MSK" and a_ == 7 and b == 13 and n == "Muñoz Burbano, Sandra Patricia"
               for s, a_, b, r, n in jueves)
    assert any(s == "ECO4" and a_ == 14 and b == 19 and n == "Muñoz Burbano, Sandra Patricia"
               for s, a_, b, r, n in jueves)
    # Urgencias: corrido con pausa y cenizo.
    assert ("URG", 7, 12, False, "Buritica Saucedo, Jaime Humberto") in lunes
    assert ("URG", 13, 19, False, "Buritica Saucedo, Jaime Humberto") in lunes
    assert ("URG", 19, 24, False, "Ardila Camacho, Wilkinson Yabir") in lunes
    # La noche cruza la medianoche (19 a 31 = 7 am del día siguiente).
    assert ("URG", 19, 31, False, "Santacruz Carmen, Sebastián") in lunes


def test_disponibilidad_de_la_hoja_aparte(ws):
    d = g.leer_mensual(ws, date(2027, 1, 4))
    # Lunes: Muñoz Insignares está de disponibilidad de Neuro de 7 pm a medianoche...
    assert (19, 24, "Muñoz Insignares, Alejandro") in d["disp_rangos"][1]["NEURO"]
    # ...y esa misma disponibilidad cubre hasta las 7 am del martes.
    assert (0, 7, "Muñoz Insignares, Alejandro") in d["disp_rangos"][2]["NEURO"]
    # El sábado la disponibilidad empieza a la 1 pm (no toda la mañana).
    assert (13, 24, "Contreras Motta, Luis Alvaro") in d["disp_rangos"][6]["NEURO"]
    assert not any(7 <= a_ < 13 for a_, b, n in d["disp_rangos"][6]["NEURO"])
    # Y el domingo es de 24 horas.
    assert (0, 24, "Contreras Motta, Luis Alvaro") in d["disp_rangos"][7]["NEURO"]
    # «Densito» es disponibilidad de densitometría, no un turno.
    assert (7, 19, "Rojas Pedraza, Lina Katherine") in d["disp_rangos"][1]["DENSITO"]
    # Procedimientos se alimenta de su bloque de la hoja Disponibilidades.
    assert "PROCED" in d["disp"][1]


def test_dia_con_disponibilidad_no_marca_falso_faltante(ws):
    d = g.leer_mensual(ws, date(2027, 1, 4))
    # El jueves 7 de enero Neuro está cubierto por CN de Ramsey y por la disp de Contreras.
    filas = g.filas_servicio(d, "NEURO", 3)
    nombres = [(fr, n) for fr, n, et, t in filas]
    assert ("7:00 am - 7:00 pm", "Ramirez Mejía, Nestor Julián") in nombres
    assert ("7:00 pm - 11:59 pm", "Contreras Motta, Luis Alvaro") in nombres
    # El sábado, sin turno de tarde, la disponibilidad empieza a la 1 pm y no se inventa la mañana.
    sabado = g.filas_servicio(d, "NEURO", 5)
    assert [f[1] for f in sabado if f[3] == "disp"] == ["Contreras Motta, Luis Alvaro", "Contreras Motta, Luis Alvaro"]
    assert sabado[0][0] == "12:00 am - 7:00 am"


def test_alertas_revision_y_equidad(ws):
    lunes = date(2027, 1, 4)
    d = g.leer_mensual(ws, lunes)
    revision = a.revisar_cuadro(d)
    assert not any("no reconocido" in t for _, _, t in revision)
    assert any("Nombre incompleto" in t for _, _, t in revision)  # Forero… en Disponibilidades
    eq = {e["medico"]: e for e in a.equidad(ws, lunes)}
    meneses = eq["Meneses Payan, Carlos Armando"]
    assert (meneses["jornada"], meneses["mes"], meneses["meta"], meneses["pendiente"]) == (42, 65, 49, -16)
    assert meneses["semana"] == 30
    munoz = eq["Muñoz Insignares, Alejandro"]
    assert munoz["semana"] == 47
    assert munoz["disponibilidades"] == 8
    # «Varios meses» usa la misma lectura nueva.
    varios = {e["medico"]: e for e in a.equidad_meses([("Enero 2027", ws)])}
    assert varios["Meneses Payan, Carlos Armando"]["mes"] == 65


def test_construye_libro_semanal_con_plantilla_nueva(ws):
    lunes = date(2027, 1, 4)
    wb, resumen, datos = g.construir(ws, lunes)
    assert resumen["desconocidos"] == []
    assert resumen["festivos"] == []
    eco = wb["Ecografía - ECO"]
    assert eco["C1"].value == "ENERO - ECOGRAFIA"
    assert eco["E18"].value == "7:00 am - 12:00 pm"
    assert eco["E19"].value == "2:00 pm - 7:00 pm"
    # El lunes de urgencias: mañana, 1-7 pm y turno de noche.
    assert eco["F3"].value and eco["F4"].value and eco["F5"].value
    assert eco["F23"].value == "Arias Cadena, Paula Andrea"  # Pacific Mall, 7 am
    assert eco["F16"].value == "Silva González, Wilmar Mauricio"  # disponibilidad de procedimientos
    # Densitometría con médico asignado en la mañana y disponibilidad el resto.
    dens = "Lectura - Mamografia-Densitomet"
    textos = [c.value for row in wb[dens].iter_rows() for c in row if isinstance(c.value, str)]
    assert "Rojas Pedraza, Lina Katherine" in textos and "Forero…" in textos
    assert any("1:00 pm - 7:00 pm" == c.value for row in wb[dens].iter_rows() for c in row)
    # El libro en memoria se puede guardar y volver a abrir.
    buf = BytesIO()
    wb.save(buf)
    assert "Lectura - Neuro" in openpyxl.load_workbook(BytesIO(buf.getvalue())).sheetnames
    # Todas las semanas construyen.
    for otro in LUNES[1:]:
        wb2, res2, _ = g.construir(ws, otro)
        assert res2["desconocidos"] == []
        assert res2["festivos"] == ([date(2027, 1, 11)] if otro == date(2027, 1, 11) else [])


def test_agendas_nuevas_con_franjas_de_disponibilidad(ws):
    datos = g.leer_mensual(ws, date(2027, 1, 4))
    agendas = a.agenda_por_medico(datos)
    munoz = agendas["Muñoz Insignares, Alejandro"]
    assert (date(2027, 1, 4), 7, 19, "Lectura Neuro") in [(e[0].date(), e[0].hour, e[1].hour, e[2]) for e in munoz]
    assert any(e[2] == "Disponibilidad Lectura Neuro" and e[0].hour == 19 for e in munoz)
    texto = a.texto_agenda("Muñoz Insignares, Alejandro", munoz, date(2027, 1, 4))
    assert "Disponibilidad Lectura Neuro" in texto and "día siguiente" in texto
    assert a.ics("Muñoz", munoz).count("BEGIN:VEVENT") == len(munoz)
