"""Catálogo dinámico, totales y validaciones que trae el libro de enero 2027."""
from datetime import date

import openpyxl

from an.radiologia import analisis as a
from an.radiologia import control as c
from an.radiologia import generar_semana as g
from an.radiologia.catalogo import leer_catalogo
from pathlib import Path

ENERO = Path(__file__).resolve().parents[2] / "ejemplos" / "radiologia" / "Asignación Radiólogos Enero 2027.xlsx"
LUNES = date(2027, 1, 4)


def _wb():
    return openpyxl.load_workbook(ENERO, data_only=True)


def test_catalogo_dinamico_lee_horarios_y_nomhrs():
    wb = _wb()
    cat = leer_catalogo(wb, g.IGNORAR_NUEVO)
    assert {"TC", "MCJ", "MURG", "ZURG", "TURG/ZURG"} <= set(cat.codigos)
    assert cat.codigos["TC"].tramos == [(13, 19)]
    assert cat.codigos["MCJ"].tramos == [(7, 12)]
    assert cat.codigos["TURG/ZURG"].remoto is False
    assert any(x["codigo"] == "TC" and x["tipo"] == "correccion" for x in cat.avisos)
    assert any(x["codigo"] == "MCJ" and x["tipo"] == "correccion" for x in cat.avisos)
    assert any(x["codigo"] == "MDX" and x["tipo"] == "error" for x in cat.avisos)
    # Los códigos usados en semanas completas tienen horas en Nom-Hrs.
    ws = wb["Cambios Enero 2027"]
    assert all("no tiene horas" not in x["mensaje"] for x in c.control_semana(ws, LUNES, g.leer_mensual(ws, LUNES))["catalogo"])


def test_un_codigo_agregado_a_horarios_se_lee_sin_tocar_el_programa():
    wb = _wb()
    h, nh, ws = wb["Horarios"], wb["Nom-Hrs"], wb["Cambios Enero 2027"]
    for r in range(2, h.max_row + 1):
        if h.cell(r, 2).value == "TC":
            h.cell(r, 2).value = "TXX"
    for r in range(2, nh.max_row + 1):
        if nh.cell(r, 3).value == "TC":
            nh.cell(r, 3).value = "TXX"
    for r in range(4, 28):
        for cel in ws[r]:
            if isinstance(cel.value, str) and "TC" in cel.value:
                cel.value = "/".join("TXX" if p.strip() == "TC" else p for p in cel.value.split("/"))
    cat = leer_catalogo(wb, g.IGNORAR_NUEVO)
    assert "TXX" in cat.codigos and "TC" not in cat.codigos
    assert cat.codigos["TXX"].srv == "CARDIO"
    datos = g.leer_mensual(ws, LUNES)
    assert datos["desconocidos"] == []
    assert any(srv == "CARDIO" for srv, *_ in datos["turnos"][1])


def test_falta_hora_en_nomhrs_se_convierte_en_aviso():
    wb = _wb()
    h, nh, ws = wb["Horarios"], wb["Nom-Hrs"], wb["Cambios Enero 2027"]
    for r in range(2, nh.max_row + 1):
        if nh.cell(r, 3).value == "TC":
            nh.cell(r, 4).value = None
    datos = g.leer_mensual(ws, LUNES)
    control = c.control_semana(ws, LUNES, datos)
    assert any(x["codigo"] == "TC" and "no tiene horas en Nom-Hrs" in x["mensaje"] for x in control["catalogo"])


def test_control_enero_totales_reglas_y_chequeo():
    ws = g.cargar_mensual(ENERO)
    control = c.control_semana(ws, LUNES, g.leer_mensual(ws, LUNES))
    assert len(control["catalogo"]) == 3
    assert len(control["totales"]) == 1 and control["totales"][0]["sin_valor"] is True
    assert control["reglas_libro"] == {"turg": [], "nurg": [], "ccc": []}
    assert control["discrepancias_reglas"] == []
    assert [x["codigo"] for x in control["chequeo"]["filas"]] == ["M1", "M3", "M4"]
    assert all(marca["marca"] in {"*", "✔", "X"} for f in control["chequeo"]["filas"] for marca in f["marcas"])
    assert any(x["etiqueta"] == "E1" for x in control["chequeo_cobertura"])


def test_diferencia_de_h_semanal_se_reporta():
    ws = g.cargar_mensual(ENERO)
    fechas = g.fechas_mensual(ws)
    # La columna H está justo después del domingo 10; se altera solo el valor cacheado.
    cH = fechas[date(2027, 1, 10)] + 1
    r = 4
    original = ws.cell(r, cH).value
    ws.cell(r, cH).value = original + 1
    cat = leer_catalogo(ws.parent, g.IGNORAR_NUEVO)
    difs = c.control_totales(ws, cat)
    assert any(x["campo"] == "H 2027-01-04" and x["libro"] == original + 1 for x in difs)


def test_ojo_de_la_tabla_del_libro_manda_y_marca_discrepancia():
    ws = g.cargar_mensual(ENERO)
    filas = a.filas_medicos(ws)
    cFecha = g.fechas_mensual(ws)[LUNES]
    tabla = next(r for r in range(1, ws.max_row + 1)
                 if str(ws.cell(r, 5).value or "").strip().lower() == "prueba turg")
    ws.cell(tabla + 1, cFecha).value = "OJO"
    pruebas = c.leer_pruebas(ws)
    assert any(f == LUNES and m == next(iter(filas)) for f, m in pruebas["turg"]["ojos"])
    alertas = a.alertas(ws, LUNES)
    assert any(x[0] == LUNES and "prueba turg" in x[2] for x in alertas)
    control = c.control_semana(ws, LUNES, g.leer_mensual(ws, LUNES))
    assert len(control["reglas_libro"]["turg"]) == 1
    assert control["discrepancias_reglas"][0]["libro"] == "OJO"
    assert control["discrepancias_reglas"][0]["calculado"] == "OK"
