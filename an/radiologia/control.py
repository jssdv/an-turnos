"""Controles del propio cuadro mensual: totales, reglas de prueba, Chequeo y recuentos."""
from datetime import datetime, timedelta

from . import generar_semana as gs
from .catalogo import leer_catalogo


def _avisos_uso(ws, catalogo):
    """Códigos usados en semanas completas que no tienen horas en Nom-Hrs."""
    from datetime import timedelta

    fechas = gs.fechas_mensual(ws)
    completas = set()
    for l in gs.lunes_disponibles(ws):
        completas.update(l + timedelta(k) for k in range(7))
    usados = set()
    for _nombre, r in _filas_medicos(ws).items():
        for f, c in fechas.items():
            if f not in completas:
                continue
            v = ws.cell(r, c).value
            if isinstance(v, str):
                usados.update(x.strip() for x in v.split("/") if x.strip())
    out = []
    for p in sorted(usados):
        if p in gs.IGNORAR_NUEVO:
            continue
        if p in catalogo.codigos and p not in catalogo.horas_lab:
            out.append({"codigo": p, "tipo": "error",
                        "mensaje": f"{p} está en Horarios pero no tiene horas en Nom-Hrs."})
    return out


def _filas_medicos(ws):
    from .analisis import filas_medicos
    return filas_medicos(ws)


def _horas(ws):
    from .analisis import horas_codigo
    return horas_codigo(ws)


def _num(ws, r, c):
    v = ws.cell(r, c).value if c else None
    return v if isinstance(v, (int, float)) and not isinstance(v, bool) else None


def _cabeceras(ws):
    """Rótulos de las columnas de totales: primero fila 2 y luego fila 3 (pisa lo que corresponda)."""
    cab = {}
    for r in (2, 3):
        for c in range(1, ws.max_column + 1):
            v = ws.cell(r, c).value
            if isinstance(v, str) and v.strip():
                cab[v.strip()] = c
    return cab


def _cifra(v):
    if v is None:
        return None
    return int(v) if float(v).is_integer() else round(float(v), 4)


def leer_pruebas(ws):
    """Tablas 'prueba turg/nurg/CCC' del final de Cambios -> {regla: {'titulo', 'ojos', 'ok'}}."""
    fechas = gs.fechas_mensual(ws)
    tablas = {}
    for r in range(1, ws.max_row + 1):
        titulo = ws.cell(r, 5).value
        if not (isinstance(titulo, str) and titulo.strip().lower().startswith("prueba ")):
            continue
        regla = titulo.strip().split(None, 1)[1].strip().lower()
        ojos, ok = [], 0
        rr = r + 1
        while rr <= ws.max_row:
            nombre = ws.cell(rr, 5).value
            if not isinstance(nombre, str) or not nombre.strip() or nombre.strip().lower().startswith("prueba "):
                break
            for f, c in fechas.items():
                v = ws.cell(rr, c).value
                if isinstance(v, str):
                    if v.strip().upper() == "OJO":
                        ojos.append((f, nombre.strip()))
                    elif v.strip().upper() == "OK":
                        ok += 1
            rr += 1
        if regla in tablas:
            tablas[regla]["ojos"].extend(ojos)
            tablas[regla]["ok"] += ok
        else:
            tablas[regla] = {"titulo": titulo.strip(), "ojos": ojos, "ok": ok}
    return tablas


def evaluar_reglas(ws):
    """Calcula las reglas del formato nuevo a partir del cuadro y de Nom-Hrs."""
    fechas = gs.fechas_mensual(ws)
    horas = _horas(ws)
    filas = _filas_medicos(ws)
    fechas_ord = sorted(fechas)
    out = []
    for nombre, r in filas.items():
        def cod(f):
            c = fechas.get(f)
            if c is None:
                return ""
            v = ws.cell(r, c).value
            return v.strip() if isinstance(v, str) else ""
        for f in fechas_ord:
            hoy, man = cod(f), cod(f + timedelta(1))
            if hoy in ("ZURG", "TURG/ZURG") and man[:1] in ("M", "C"):
                out.append(("turg", f, nombre))
            if hoy == "NURG" and (f + timedelta(1)) in fechas and man != "LP":
                out.append(("nurg", f, nombre))
            if (f + timedelta(2)) in fechas:
                tres = [cod(f + timedelta(i)) for i in range(3)]
                if sum(horas.get(c, 0) for c in tres) >= 33:
                    out.append(("ccc", f, nombre))
    return out


def alertas_nuevas(ws, lunes):
    """[(fecha, médico, regla)] de la semana: primero las tablas del libro y si no, el cálculo."""
    fin = lunes + timedelta(6)
    pruebas = leer_pruebas(ws)
    mensajes = {
        "turg": "Regla del libro (prueba turg): cenizo seguido de mañana/temprano",
        "nurg": "Regla del libro (prueba nurg): NURG sin LP al día siguiente",
        "ccc": "Regla del libro (prueba CCC): 33 horas o más en 3 días",
    }
    if any(k in pruebas for k in ("turg", "nurg", "ccc")):
        out = []
        for regla in ("turg", "nurg", "ccc"):
            for f, nombre in pruebas.get(regla, {}).get("ojos", []):
                if lunes <= f <= fin:
                    out.append((f, nombre, mensajes[regla]))
        return sorted(out)
    out = []
    for regla, f, nombre in evaluar_reglas(ws):
        if lunes <= f <= fin:
            out.append((f, nombre, mensajes[regla]))
    return sorted(out)


def _conteos(ws, r, fechas_semanas, columnas_por_dia, fechas):
    """Recuentos del mes con las mismas definiciones que las fórmulas del libro."""
    filas = []
    for c in columnas_por_dia:
        v = ws.cell(r, c).value
        filas.append(v.strip() if isinstance(v, str) else "")
    excluidos_d = {"L", "VAC", "INC", "LR", "LNR"}

    # Columnas de fechas de semanas completas, en orden (lunes..domingo repetido).
    cols = list(columnas_por_dia)
    cnt = {"NC": 0, "Z": 0, "M": 0, "T": 0, "URG": 0, "FDS": 0, "D": 0, "Fes": 0}
    for c in cols:
        v = ws.cell(r, c).value
        cod = v.strip().upper() if isinstance(v, str) else ""
        if not cod:
            continue
        if cod == "NURG":
            cnt["NC"] += 1
        if cod.endswith("ZURG"):
            cnt["Z"] += 1
        if cod in ("MURG", "CURG"):
            cnt["M"] += 1
        if cod in ("TURG", "CURG"):
            cnt["T"] += 1
        if cod.endswith("URG"):
            cnt["URG"] += 1
        cab = str(ws.cell(2, c).value or "").strip()
        if cab == "D" and cod not in excluidos_d:
            cnt["D"] += 1
        if cab.endswith("F") and cod not in excluidos_d:
            cnt["Fes"] += 1
    for lunes in fechas_semanas:
        csab = None
        cdom = None
        for f, c in fechas.items():
            if f == lunes + timedelta(5):
                csab = c
            if f == lunes + timedelta(6):
                cdom = c
        if csab and cdom:
            a = ws.cell(r, csab).value
            b = ws.cell(r, cdom).value
            if isinstance(a, str) and isinstance(b, str) and a.strip() == "L" and b.strip() == "L":
                cnt["FDS"] += 1
    return cnt


def control_totales(ws, catalogo=None):
    """Diferencias entre las columnas calculadas del libro y nuestro cálculo."""
    if catalogo is None:
        catalogo = leer_catalogo(ws.parent, gs.IGNORAR_NUEVO)
    horas = catalogo.horas_lab
    fechas = gs.fechas_mensual(ws)
    lunes_list = gs.lunes_disponibles(ws)
    filas = _filas_medicos(ws)
    cab = _cabeceras(ws)
    out = []

    def dis(medico, campo, libro, calculado):
        out.append({"medico": medico, "campo": campo, "libro": _cifra(libro),
                    "calculado": _cifra(calculado)})

    semanas_completas = set()
    for l in lunes_list:
        semanas_completas.update(l + timedelta(k) for k in range(7))
    columnas_semanas = [c for f, c in sorted(fechas.items()) if f in semanas_completas]
    fechas_por_col = {c: f for f, c in fechas.items()}
    for nombre, r in filas.items():
        total = _num(ws, r, cab.get("TOTAL"))
        hay_h = any(_num(ws, r, c) is not None for c in [fechas[l + timedelta(6)] + 1 for l in lunes_list if (l + timedelta(6)) in fechas])
        if total is None and not hay_h:
            out.append({"medico": nombre, "campo": "TOTALES", "libro": None, "calculado": None,
                        "sin_valor": True,
                        "mensaje": "El libro no trae totales calculados para este médico; revisa si faltan fórmulas o si hay que guardar desde Excel."})
            continue
        # H de cada semana (la columna justo después del domingo).
        h_sum = 0.0
        h_num = True
        for l in lunes_list:
            dom = l + timedelta(6)
            cdom = fechas.get(dom)
            if cdom is None:
                continue
            cH = cdom + 1
            libro_h = _num(ws, r, cH) if str(ws.cell(2, cH).value or "").strip() == "H" or str(ws.cell(3, cH).value or "").strip() == "H" else None
            calc_h = 0.0
            for k in range(7):
                f = l + timedelta(k)
                v = ws.cell(r, fechas[f]).value if f in fechas else None
                if isinstance(v, str):
                    calc_h += horas.get(v.strip(), 0)
            if libro_h is not None:
                h_sum += libro_h
                if abs(libro_h - calc_h) > 0.01:
                    dis(nombre, f"H {l:%Y-%m-%d}", libro_h, calc_h)
        # Suma propia de todas las semanas completas (equivale a AP en las fórmulas de enero).
        calc_mes = 0.0
        for c in columnas_semanas:
            v = ws.cell(r, c).value
            if isinstance(v, str):
                calc_mes += horas.get(v.strip(), 0)
        if total is not None and abs(total - calc_mes) > 0.01:
            dis(nombre, "TOTAL", total, calc_mes)
        # Identidades entre columnas calculadas por el libro.
        realizar = _num(ws, r, cab.get("REALIZAR"))
        pnte = _num(ws, r, cab.get("PNTE"))
        pte_ant = _num(ws, r, cab.get("PTE ANT."))
        de_horas = _num(ws, r, cab.get("DE HORAS"))
        dic = _num(ws, r, cab.get("DIC")) or 0.0
        final = _num(ws, r, cab.get("FINAL"))
        if None not in (realizar, total, pnte) and abs(pnte - (realizar - total)) > 0.01:
            dis(nombre, "PNTE", pnte, realizar - total)
        if None not in (pnte, de_horas) and abs(de_horas - (pnte + (pte_ant or 0.0))) > 0.01:
            dis(nombre, "DE HORAS", de_horas, pnte + (pte_ant or 0.0))
        if None not in (de_horas, final) and abs(final - (de_horas + dic)) > 0.01:
            dis(nombre, "FINAL", final, de_horas + dic)
        # Conteos de turnos y fines de semana.
        try:
            cnt = _conteos(ws, r, lunes_list, columnas_semanas, fechas)
        except Exception:
            cnt = {}
        for campo in ("NC", "Z", "M", "T", "URG", "FDS", "D", "Fes"):
            libro = _num(ws, r, cab.get(campo))
            if libro is not None and abs(libro - cnt.get(campo, 0)) > 0.01:
                dis(nombre, campo, libro, cnt.get(campo, 0))
    return out


def leer_chequeo(wb, lunes):
    """Marcas manuales de la hoja Chequeo para la semana (se muestran tal cual)."""
    if "Chequeo" not in wb.sheetnames:
        return None
    ws = wb["Chequeo"]
    fechas = {}
    for c in range(2, ws.max_column + 1):
        v = ws.cell(2, c).value
        if isinstance(v, datetime):
            fechas[v.date()] = c
    cols = {f: c for f, c in fechas.items() if lunes <= f <= lunes + timedelta(6)}
    filas = []
    for r in range(3, ws.max_row + 1):
        cod = ws.cell(r, 1).value
        if not isinstance(cod, str) or not cod.strip() or cod.strip().upper().startswith("CHEQUEO"):
            continue
        marcas = []
        for f in sorted(cols):
            v = ws.cell(r, cols[f]).value
            if v is not None:
                marcas.append({"fecha": f.isoformat(), "marca": str(v).strip()})
        if marcas:
            filas.append({"codigo": cod.strip(), "marcas": marcas})
    return {"filas": filas}


def leer_chequeo_cobertura(ws, lunes):
    """Recuentos diarios de las tablas de chequeo inferiores (solo referencia; no son alertas)."""
    fechas = gs.fechas_mensual(ws)
    cols = [(f, c) for f, c in sorted(fechas.items()) if lunes <= f <= lunes + timedelta(6)]
    out = []
    etiqueta = ""
    for r in range(30, ws.max_row + 1):
        v = ws.cell(r, 5).value
        if isinstance(v, str) and v.strip().lower().startswith("prueba "):
            break
        if isinstance(v, str) and v.strip():
            etiqueta = v.strip()
        if not etiqueta or not any(isinstance(ws.cell(r, c).value, (int, float)) for _, c in cols):
            continue
        valores = [ws.cell(r, c).value for _, c in cols]
        if all(v is None for v in valores):
            continue
        out.append({"fila": r, "etiqueta": etiqueta, "valores": [_cifra(v) for v in valores]})
    return out


def control_semana(ws, lunes, datos=None):
    """Paquete `control` para la API: catálogo, totales, reglas del libro, Chequeo y recuentos."""
    from datetime import timedelta

    if datos is None:
        datos = gs.leer_mensual(ws, lunes)
    cat = datos.get("catalogo") or leer_catalogo(ws.parent, gs.IGNORAR_NUEVO)
    fin = lunes + timedelta(6)
    pruebas = leer_pruebas(ws)
    reglas_libro = {k: [] for k in ("turg", "nurg", "ccc")}
    for regla in reglas_libro:
        for f, nombre in pruebas.get(regla, {}).get("ojos", []):
            if lunes <= f <= fin:
                reglas_libro[regla].append({"fecha": f.isoformat(), "medico": nombre})
    calculadas = {(regla, f, nombre) for regla, f, nombre in evaluar_reglas(ws) if lunes <= f <= fin}
    del_libro = {(regla, f, nombre) for regla, v in pruebas.items() if regla in reglas_libro
                 for f, nombre in v.get("ojos", []) if lunes <= f <= fin}
    discrepancias = []
    for regla, f, nombre in sorted(calculadas | del_libro, key=lambda x: (x[1], x[2], x[0])):
        if (regla, f, nombre) not in del_libro or (regla, f, nombre) not in calculadas:
            discrepancias.append({
                "fecha": f.isoformat(), "medico": nombre, "regla": regla,
                "libro": "OJO" if (regla, f, nombre) in del_libro else "OK",
                "calculado": "OJO" if (regla, f, nombre) in calculadas else "OK",
            })
    return {
        "catalogo": cat.avisos + _avisos_uso(ws, cat),
        "totales": control_totales(ws, cat),
        "reglas_libro": reglas_libro,
        "discrepancias_reglas": discrepancias,
        "chequeo": leer_chequeo(ws.parent, lunes),
        "chequeo_cobertura": leer_chequeo_cobertura(ws, lunes),
    }
