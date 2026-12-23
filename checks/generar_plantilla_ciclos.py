"""Genera la plantilla Excel de ciclos rotativos de Esterilización.

Uso:
    .venv\\Scripts\\python.exe checks/generar_plantilla_ciclos.py
    .venv\\Scripts\\python.exe checks/generar_plantilla_ciclos.py --backup "..\\db backup" --salida salidas\\archivo.xlsx

Lee el backup en solo lectura (`immutable=1`) para tomar los nombres, los turnos y
puestos permitidos. El libro resultante contiene datos personales: vive en
`salidas/` (excluida de git) y no se versiona.
"""
from __future__ import annotations

import argparse
import json
import sqlite3
from datetime import date
from pathlib import Path

from an.turnos.plantilla_ciclos import generar_plantilla


def leer_backup(carpeta: Path) -> tuple[dict[int, str], dict[int, dict]]:
    """Lee nombres y restricciones del área de Esterilización sin modificar el backup."""
    carpeta = Path(carpeta).resolve()
    an = carpeta / "an.db"
    con = sqlite3.connect(an.as_uri() + "?immutable=1", uri=True)
    con.row_factory = sqlite3.Row
    try:
        areas = [dict(r) for r in con.execute("SELECT id, nombre, tipo FROM area WHERE tipo='turnos' ORDER BY id")]
        if not areas:
            raise SystemExit(f"No hay un área de turnos en {an}")
        # Preferir la que se llame Esterilización; si no, la primera.
        area = next((a for a in areas if "esteril" in (a["nombre"] or "").lower()), areas[0])
        area_id = area["id"]
    finally:
        con.close()
    area_db = carpeta / f"area_{area_id}.db"
    if not area_db.exists():
        raise SystemExit(f"No existe {area_db}")
    con = sqlite3.connect(area_db.as_uri() + "?immutable=1", uri=True)
    con.row_factory = sqlite3.Row
    try:
        personas = con.execute("SELECT id, nombre, permitidos, activo FROM colaborador WHERE activo=1 ORDER BY id").fetchall()
        nums = {r["id"]: r["numero"] for r in con.execute("SELECT id, numero FROM puesto")}
        por_persona = {}
        for r in con.execute("SELECT colab_id, puesto_id FROM persona_puesto ORDER BY colab_id, puesto_id"):
            por_persona.setdefault(r["colab_id"], []).append(r["puesto_id"])
        nombres = {r["id"]: r["nombre"] for r in personas}
        perfiles = {}
        for r in personas:
            turnos = None if r["permitidos"] is None else tuple(json.loads(r["permitidos"]))
            ids = por_persona.get(r["id"])
            puestos = None if ids is None else tuple(nums[q] for q in ids if q in nums)
            perfiles[r["id"]] = {"turnos": turnos, "puestos": puestos}
    finally:
        con.close()
    return nombres, perfiles


def main() -> None:
    raiz = Path(__file__).resolve().parents[1]
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--backup", type=Path, default=raiz.parent / "db backup", help="Carpeta con an.db y area_1.db")
    ap.add_argument("--salida", type=Path, default=raiz / "salidas" / "Esquema_turnos_rotativos_Esterilizacion.xlsx")
    ap.add_argument("--fecha-inicial", type=date.fromisoformat, default=date(2026, 11, 30),
                    help="Fecha inicial del ciclo (lunes). Por defecto el inicio del periodo del backup.")
    args = ap.parse_args()
    if args.fecha_inicial.weekday() != 0:
        raise SystemExit("La fecha inicial debe ser lunes.")
    nombres, perfiles = leer_backup(args.backup)
    ruta = generar_plantilla(args.salida, nombres, perfiles=perfiles, fecha_inicial=args.fecha_inicial)
    print(f"Generado: {ruta}")
    print(f"  {len(nombres)} colaboradores, ciclo de 5 y 4 semanas, fecha inicial {args.fecha_inicial.isoformat()}")
    print("Recuerda: contiene nombres reales; no subir a git.")


if __name__ == "__main__":
    main()
