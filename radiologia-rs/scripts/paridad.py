"""Paridad Radiología Python -> Rust.

Uso (desde la raíz del repo, con openpyxl instalado):
    python radiologia-rs/scripts/paridad.py [ruta/al/radiologia-cli.exe]

Genera cada semana con el núcleo Python y con el CLI Rust, y compara los libros:
hojas, dimensiones, valores y fórmulas, combinadas, relleno, negrita, formato
numérico y validaciones de datos. También compara la vista previa JSON.
"""
import json
import subprocess
import sys
import tempfile
from datetime import date
from pathlib import Path

import openpyxl

RAIZ = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(RAIZ))
from an.radiologia import analisis as a  # noqa: E402
from an.radiologia import control as c  # noqa: E402
from an.radiologia import generar_semana as g  # noqa: E402

EXE = Path(sys.argv[1]) if len(sys.argv) > 1 else RAIZ / "radiologia-rs" / "target" / "release" / "radiologia-cli.exe"
if not EXE.exists():
    sys.exit(f"No existe el CLI Rust: {EXE}")

CASOS = [
    (RAIZ / "ejemplos" / "radiologia" / "Asignación Radiólogos Enero 2027.xlsx",
     [date(2027, 1, 4), date(2027, 1, 11), date(2027, 1, 18), date(2027, 1, 25)]),
    (RAIZ / "ejemplos" / "radiologia" / "Cuadro Octubre 2026 (prueba con fechas).xlsx",
     [date(2026, 10, 5), date(2026, 10, 12), date(2026, 10, 19), date(2026, 10, 26)]),
]


def diferencias(py, rs):
    a = openpyxl.load_workbook(py, data_only=False)
    b = openpyxl.load_workbook(rs, data_only=False)
    if a.sheetnames != b.sheetnames:
        return [("hojas", a.sheetnames, b.sheetnames)]
    out = []
    for n in a.sheetnames:
        x, y = a[n], b[n]
        if (x.max_row, x.max_column) != (y.max_row, y.max_column):
            out.append((n, "dimensiones", (x.max_row, x.max_column), (y.max_row, y.max_column)))
        if sorted(map(str, x.merged_cells.ranges)) != sorted(map(str, y.merged_cells.ranges)):
            out.append((n, "combinadas"))
        for rr in range(1, max(x.max_row, y.max_row) + 1):
            for cc in range(1, max(x.max_column, y.max_column) + 1):
                p, q = x.cell(rr, cc), y.cell(rr, cc)
                if (p.value != q.value
                        or (p.fill.fgColor.rgb, p.font.b, p.number_format)
                        != (q.fill.fgColor.rgb, q.font.b, q.number_format)):
                    out.append((n, p.coordinate, p.value, q.value, p.fill.fgColor.rgb,
                                q.fill.fgColor.rgb, p.font.b, q.font.b, p.number_format, q.number_format))
                    if len(out) > 20:
                        return out
        if len(x.data_validations.dataValidation) != len(y.data_validations.dataValidation):
            out.append((n, "validaciones", len(x.data_validations.dataValidation),
                        len(y.data_validations.dataValidation)))
    return out


def preview_py(wb, lunes):
    tema = a.paleta_tema(wb)
    return [dict(hoja=h, titulo=t, **a.hoja_a_json(wb[h], 1 if h == "Cambios" else 3, tema))
            for h, t in a.PESTANAS_PREVIA.items() if h in wb.sheetnames]


def _jsonable(v):
    return json.loads(json.dumps(v, ensure_ascii=False, default=lambda o: o.isoformat() if hasattr(o, "isoformat") else str(o)))


def detalle_py(ws, lunes):
    """El mismo JSON que devuelve GET .../semanas/{lunes} (sin versión anterior)."""
    wb, resumen, datos = g.construir(ws, lunes)
    alertas, revision = a.alertas(ws, lunes), a.revisar_cuadro(datos)
    agendas = a.agenda_por_medico(datos)
    control = c.control_semana(ws, lunes, datos) if datos.get("nuevo") else {
        "catalogo": [], "totales": [], "reglas_libro": {"turg": [], "nurg": [], "ccc": []},
        "discrepancias_reglas": [], "chequeo": None, "chequeo_cobertura": []}
    corta = a.fecha_corta
    que = {"disp": "Disponibilidad sin asignar", "turno": "Turno sin médico", "remoto": "Remoto sin médico"}
    detail = dict(
        resumen=dict(a.resumen_semana(lunes, datos, resumen, alertas, revision, len(agendas), None, None,
                                      control=control if datos.get("nuevo") else None),
                     festivos=resumen["festivos"]),
        alertas=dict(
            revision=[dict(fecha=f, corta=corta(f) if f else "Toda la semana", medico=m, problema=t)
                      for f, m, t in revision],
            descanso=[dict(fecha=f, corta=corta(f), medico=m, regla=t) for f, m, t in alertas],
            pendientes=[dict(fecha=f, corta=corta(f), servicio=a.SERVICIOS.get(s, s), franja=fr, que=que[t])
                        for f, fr, s, t in resumen["pendientes"]]),
        equidad=a.equidad(ws, lunes),
        agendas={n: a.texto_agenda(n, ev, lunes) for n, ev in agendas.items()},
        cambios=dict(version_anterior=None, lista=[]),
        control=control,
    )
    return _jsonable(detail)


def detalle_igual(x, y):
    if isinstance(x, bool) or isinstance(y, bool):
        return x == y
    if isinstance(x, (int, float)) and isinstance(y, (int, float)):
        return float(x) == float(y)
    if isinstance(x, dict) and isinstance(y, dict):
        return x.keys() == y.keys() and all(detalle_igual(x[k], y[k]) for k in x)
    if isinstance(x, list) and isinstance(y, list):
        return len(x) == len(y) and all(detalle_igual(p, q) for p, q in zip(x, y))
    return x == y


def main():
    fallos = 0
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        for src, lunes in CASOS:
            ws = g.cargar_mensual(src)
            for l in lunes:
                py = tmp / "py.xlsx"
                rs = tmp / "rs.xlsx"
                wb, _, _ = g.construir(ws, l)
                wb.save(py)
                r = subprocess.run([str(EXE), "generar", str(src), l.isoformat(), str(rs)],
                                   capture_output=True, text=True, encoding="utf-8", errors="replace")
                if r.returncode != 0:
                    print("FALLO Rust generó:", src.name, l, r.stderr)
                    fallos += 1
                    continue
                d = diferencias(py, rs)
                if d:
                    print("FALLO libro:", src.name, l, d[:3])
                    fallos += 1
                else:
                    print("OK libro", src.name[:28], l)
                # La vista previa con Cambios solo aplica si hay versión anterior; aquí se compara sin ella.
                jp = tmp / "previa.json"
                r = subprocess.run([str(EXE), "previa", str(src), l.isoformat(), str(jp)],
                                   capture_output=True, text=True, encoding="utf-8", errors="replace")
                if r.returncode != 0:
                    print("FALLO previa:", src.name, l, r.stderr)
                    fallos += 1
                    continue
                rs_previa = json.loads(jp.read_text(encoding="utf-8"))
                py_previa = preview_py(wb, l)
                igual = len(rs_previa) == len(py_previa) and all(
                    x["hoja"] == y["hoja"] and x["titulo"] == y["titulo"]
                    and x["filas"] == y["filas"]
                    and sorted(map(tuple, x["fusiones"])) == sorted(map(tuple, y["fusiones"]))
                    for x, y in zip(rs_previa, py_previa)
                )
                if not igual:
                    print("FALLO previa:", src.name, l)
                    fallos += 1
                else:
                    print("OK previa", src.name[:28], l)
                # Detalle de la semana: incluye control, equidad ampliada y reglas del libro.
                jd = tmp / "detalle.json"
                r = subprocess.run([str(EXE), "detalle", str(src), l.isoformat(), str(jd)],
                                   capture_output=True, text=True, encoding="utf-8", errors="replace")
                if r.returncode != 0:
                    print("FALLO detalle Rust:", src.name, l, r.stderr)
                    fallos += 1
                    continue
                rs_detalle = json.loads(jd.read_text(encoding="utf-8"))
                if not detalle_igual(rs_detalle, detalle_py(ws, l)):
                    print("FALLO detalle JSON:", src.name, l)
                    fallos += 1
                else:
                    print("OK detalle", src.name[:28], l)
    if fallos:
        sys.exit(f"{fallos} comparaciones fallaron")
    print("Paridad Radiología OK")


if __name__ == "__main__":
    main()
