"""API de Radiología con el cuadro nuevo (enero 2027): hoja Disponibilidades y horarios nuevos."""
import os
import sys
sys.path.insert(0, os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")))
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from pathlib import Path
from urllib.parse import quote

from fixtura_api import ORIGEN, entorno, segunda_area

RAIZ = Path(__file__).resolve().parents[2]
ENERO = RAIZ / "ejemplos" / "radiologia" / "Asignación Radiólogos Enero 2027.xlsx"
CABECERAS = {"Origin": ORIGEN, "Content-Type": "application/octet-stream"}


def _con_area(e):
    area = segunda_area(e, "Radiología", "radiologia")
    e.su.execute("INSERT INTO usuario_area (usuario_id, area_id, permiso, clinica_id) VALUES (%s, %s, %s, %s)",
                 (e.us["editor@a.co"], area, "editar", e.cl["A"]))
    e.su.commit()
    return area


def _subir(cli, area, datos, nombre="Asignación Radiólogos Enero 2027.xlsx"):
    return cli.post(f"/api/areas/{area}/archivos", content=datos,
                    headers={**CABECERAS, "X-Nombre-Archivo": quote(nombre)})


def test_sube_y_analiza_enero_2027():
    with entorno() as e:
        area = _con_area(e)
        cli = e.cliente()
        e.entrar(cli, "editor@a.co")
        datos = ENERO.read_bytes()
        r = _subir(cli, area, datos)
        assert r.status_code == 201, r.text
        id_ = r.json()["id"]
        s = cli.get(f"/api/areas/{area}/archivos/{id_}/semanas").json()
        assert s["hoja"] == "Cambios Enero 2027"
        assert [x["lunes"] for x in s["semanas"]] == ["2027-01-04", "2027-01-11", "2027-01-18", "2027-01-25"]
        assert s["defecto"] in {"2027-01-04", "2027-01-11", "2027-01-18", "2027-01-25"}

        d = cli.get(f"/api/areas/{area}/archivos/{id_}/semanas/2027-01-04")
        assert d.status_code == 200, d.text
        d = d.json()
        assert d["resumen"]["semana"] == "Semana del 4 de enero al 10 de enero"
        assert not any("no reconocido" in a["problema"] for a in d["alertas"]["revision"])
        eq = next(x for x in d["equidad"] if x["medico"] == "Meneses Payan, Carlos Armando")
        assert (eq["jornada"], eq["mes"], eq["meta"], eq["pendiente"]) == (42, 65, 49, -16)
        assert "Meneses Payan, Carlos Armando" in d["agendas"]
        assert d["cambios"]["version_anterior"] is None

        h = cli.get(f"/api/areas/{area}/equidad-meses?archivos={id_}")
        assert h.status_code == 200
        filas = {x["medico"]: x for x in h.json()["filas"]}
        assert filas["Meneses Payan, Carlos Armando"]["mes"] == 65

        # La vista previa incluye las hojas nuevas con los horarios nuevos.
        prev = cli.get(f"/api/areas/{area}/archivos/{id_}/semanas/2027-01-04/previa").json()
        assert prev[0]["titulo"] == "Ecografía"
        textos = [c["texto"] for fila in prev[0]["filas"] for c in fila]
        assert "ENERO - ECOGRAFIA" in textos and "7:00 am - 12:00 pm" in textos

        # El libro se guarda y numera sin sobrescribir.
        x = cli.post(f"/api/areas/{area}/archivos/{id_}/semanas/2027-01-04/exportes", headers={"Origin": ORIGEN})
        assert x.status_code == 201, x.text
        assert x.json()["nombre_archivo"] == "SEMANA 4 AL 10 DE ENERO.xlsx"
