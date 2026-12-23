"""Estructura del libro Excel de ciclos rotativos (sin depender de Excel ni del backup)."""
import os
import sys
from datetime import date, datetime

sys.path.insert(0, os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")))

from openpyxl import load_workbook

from an.turnos import ciclos
from an.turnos.plantilla_ciclos import generar_plantilla


def _generar(tmp_path):
    nombres = {cid: f"Persona {cid}" for cid in range(2, 15)}
    perfiles = {3: {"turnos": ("C", "M", "PT-6", "T"), "puestos": (3, 5)}}
    return generar_plantilla(tmp_path / "prueba.xlsx", nombres, perfiles=perfiles,
                             fecha_inicial=date(2026, 11, 30)), nombres


def test_libro_tiene_dos_hojas_visibles_y_datos_ocultos(tmp_path):
    ruta, _ = _generar(tmp_path)
    wb = load_workbook(ruta, data_only=False)
    assert wb.sheetnames == ["Datos", "Ciclo 5 semanas", "Ciclo 4 semanas"]
    assert wb["Datos"].sheet_state == "hidden"
    assert wb["Ciclo 5 semanas"].sheet_state == "visible"
    assert wb.active.title == "Ciclo 5 semanas"
    for nombre in ("_AnEtiquetas", "_AnFestivosFecha", "_AnFestivosTabla"):
        assert nombre in wb.defined_names
    assert len(wb._external_links) == 0


def test_esquema_fechas_personal_y_etiquetas(tmp_path):
    ruta, nombres = _generar(tmp_path)
    wb = load_workbook(ruta, data_only=False)
    for semanas in (4, 5):
        ws = wb[f"Ciclo {semanas} semanas"]
        n = 7 * semanas
        assert ws["C3"].value == datetime(2026, 11, 30)
        assert ws["C11"].value == "=$C$3"
        assert ws["D11"].value == f"=C11+1"
        assert ws["C12"].value.startswith("=IF(OR(WEEKDAY(")
        assert "COUNTIF(_AnFestivosFecha" in ws["C12"].value
        assert "VLOOKUP(" in ws["C13"].value
        patron = ciclos.cargar_patron(semanas)
        for k, cid in enumerate(sorted(patron)):
            assert ws.cell(15 + k, 2).value == nombres[cid]
            for i, etiqueta in enumerate(patron[cid]):
                assert ws.cell(15 + k, 3 + i).value == etiqueta
        # Validación de la fecha inicial + una lista por persona.
        assert len(ws.data_validations.dataValidation) == 14
        formulas = [dv.formula1 for dv in ws.data_validations.dataValidation]
        assert "=_AnEtiquetas" in formulas
        assert "=_AnEtiquetas_3" in formulas
        assert any("C3" in str(dv.sqref) for dv in ws.data_validations.dataValidation)
        assert any("C16:AD16" in str(dv.sqref) or "C16:AK16" in str(dv.sqref)
                   for dv in ws.data_validations.dataValidation if dv.formula1 == "=_AnEtiquetas_3")
        # Las fórmulas de control existen en la fila del primer día.
        assert str(ws["E31"].value).startswith("=6*MAX")
        assert str(ws["K31"].value).startswith("=IF(J31<=0")
        assert "COUNTIF(C$15:C$27" not in str(ws["E31"].value)  # usa referencias absolutas por día
        assert "COUNTIF($C$15:$C$27" in str(ws["E31"].value)
        assert "$C$15:$C$27" in str(ws["I31"].value)


def test_resumen_por_persona_y_conteo_de_combinaciones(tmp_path):
    ruta, _ = _generar(tmp_path)
    wb = load_workbook(ruta, data_only=False)
    for semanas in (4, 5):
        ws = wb[f"Ciclo {semanas} semanas"]
        valores = [c.value for c in ws[1] if c.value]
        assert f"CICLO ROTATIVO DE {semanas} SEMANAS" in valores[0]
        textos = " ".join(str(c.value) for row in ws.iter_rows() for c in row if c.value)
        assert "RESUMEN POR PERSONA" in textos
        assert "CONTEO DE COMBINACIONES VÁLIDAS" in textos
        assert "NOVEDADES, PAGOS DE BANCO Y SALDO A FAVOR" in textos
        assert "EXCEDE SALDO" in textos
        for codigo in ("VAC", "CAL", "AUS", "SUS", "PT-6", "PT-12"):
            assert codigo in textos
        # Las 41 combinaciones se cuentan en la tabla final.
        assert any(str(ws.cell(r, 1).value) == "M1/T2" and str(ws.cell(r, 2).value).startswith("Turno largo")
                   for r in range(1, ws.max_row + 1))
        assert any("Turnos+puesto en el esquema" in str(ws.cell(r, 2).value)
                   for r in range(1, ws.max_row + 1))


def test_nombres_que_no_coinciden_con_el_patron(tmp_path):
    try:
        generar_plantilla(tmp_path / "x.xlsx", {2: "Solo una persona"})
    except ValueError:
        pass
    else:
        raise AssertionError("Debe fallar si los ids no coinciden con el patrón")
