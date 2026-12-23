"""Libro Excel de los ciclos rotativos de Esterilización.

Dos hojas visibles (5 y 4 semanas) con selector de fecha inicial, el esquema de
asignaciones «turno+puesto» y contadores por puesto/tramo de 30 min debajo.
Una hoja oculta `Datos` guarda las listas, festivos y etiquetas para las
validaciones. No hay macros: todo lo que cambia con la fecha son fórmulas.

La API pública es `generar_plantilla(ruta, nombres, perfiles=...)`.
"""
from __future__ import annotations

from datetime import date
from pathlib import Path

from openpyxl import Workbook
from openpyxl.formatting.rule import FormulaRule
from openpyxl.styles import Alignment, Border, Font, PatternFill, Side
from openpyxl.utils import get_column_letter
from openpyxl.workbook.defined_name import DefinedName
from openpyxl.worksheet.datavalidation import DataValidation

from . import ciclos
from .dominio import festivos

# ----- estilos -----------------------------------------------------------------------------
AZUL = "1F3864"
AZUL_CLARO = "D9E2F3"
GRIS_CLARO = "F2F2F2"
AMARILLO = "FFF2CC"
VERDE = "E2EFDA"
ROJO_FONDO = "F4CCCC"
NARANJA = "FCE4D6"
MORADO = "E4D9F1"
AZUL_TURNO = "DDEBF7"
BLANCO = "FFFFFF"
GRIS_TURNO = "EDEDED"

BORDE = Border(*([Side(style="thin", color="BFBFBF")] * 4))
BORDE_FUERTE = Border(*([Side(style="medium", color="8497B0")] * 4))
FUENTE = "Aptos"

# El patrón viene en días desde un lunes. Las fechas del libro se apoyan en este ancla
# solo para los encabezados (la fecha elegida mueve todo).
DIAS = ["LUN", "MAR", "MIÉ", "JUE", "VIE", "SÁB", "DOM"]
NOMBRE_PUESTO = {1: "Lavado", 2: "Autoclave", 3: "Sterrad / Óxido (apoyo en Lavado)", 4: "Cuarto estéril", 5: "Ropa"}
COLOR_TIPO = {"M": "FFF2CC", "T": "DDEBF7", "C": "E2EFDA", "NC": "D9D2E9", "L": GRIS_TURNO}
# Filas de la parte superior de cada hoja visible
F_TITULO = 1
F_INSTRUCCIONES = 2
F_INICIO = 3
F_FIN = 4
F_LEYENDA = 5
F_NOTACION = 6
F_ESTADO = 7
F_SEMANA = 9
F_DIA = 10
F_FECHA = 11
F_TIPO = 12
F_FESTIVO = 13
F_CAB_PERSONAS = 14
F_PERSONAS = 15


def _fill(color: str) -> PatternFill:
    return PatternFill("solid", fgColor=color, bgColor=color)


def _borde(cell, fuerte: bool = False) -> None:
    cell.border = BORDE_FUERTE if fuerte else BORDE


def _texto(cell, valor, *, negrita=False, tam=10, color="000000", fill=None, centro=False, wrap=False, borde=False):
    cell.value = valor
    cell.font = Font(name=FUENTE, size=tam, bold=negrita, color=color)
    if fill:
        cell.fill = _fill(fill)
    cell.alignment = Alignment(horizontal="center" if centro else "left", vertical="center", wrap_text=wrap)
    if borde:
        _borde(cell)
    return cell


def _titulo_seccion(ws, fila, texto, ultima_col):
    ws.merge_cells(start_row=fila, start_column=1, end_row=fila, end_column=max(11, ultima_col))
    c = ws.cell(fila, 1, texto)
    c.font = Font(name=FUENTE, size=12, bold=True, color=AZUL)
    c.alignment = Alignment(vertical="center")
    ws.row_dimensions[fila].height = 22


def _cabecera_tabla(ws, fila, textos, ancho):
    for j, t in enumerate(textos, start=1):
        c = ws.cell(fila, j, t)
        c.font = Font(name=FUENTE, size=9, bold=True, color=BLANCO)
        c.fill = _fill(AZUL)
        c.alignment = Alignment(horizontal="center", vertical="center", wrap_text=True)
        c.border = BORDE
        if j <= len(textos):
            pass
    ws.row_dimensions[fila].height = 30
    return fila


class _Datos:
    """Escribe la hoja oculta y registra los nombres definidos que usarán las fórmulas."""

    def __init__(self, wb, perfiles: dict[int, dict] | None = None):
        self.wb = wb
        self.ws = wb.create_sheet("Datos")
        self.ws.sheet_state = "hidden"
        self.ws.sheet_view.showGridLines = False
        self.nombres = {}  # nombre definido -> rango
        self.perfil_rango = {}  # perfil (clave hash) -> nombre de rango
        self.restricciones = perfiles or {}
        self._construir()

    def definir(self, nombre, ref):
        self.nombres[nombre] = ref
        self.wb.defined_names.add(DefinedName(nombre, attr_text=ref))

    def _construir(self):
        ws = self.ws
        ws.column_dimensions["A"].width = 18
        ws.column_dimensions["B"].width = 52
        for col in "CDEFGH":
            ws.column_dimensions[col].width = 16

        _texto(ws["A1"], "DATOS DE LA PLANTILLA · ESTERILIZACIÓN", negrita=True, tam=13, color=AZUL)
        ws["A2"] = "Hoja auxiliar (oculta). Las listas se usan en las validaciones de las hojas visibles."
        ws["A2"].font = Font(name=FUENTE, size=9, italic=True, color="666666")

        # ---- Personal -------------------------------------------------------------------
        fila = 4
        _texto(ws.cell(fila, 1), "Personal del backup", negrita=True, color=AZUL)
        fila += 1
        for j, t in enumerate(["N°", "Nombre", "id", "Turnos permitidos", "Puestos permitidos"], start=1):
            _texto(ws.cell(fila, j), t, negrita=True, tam=9, fill=AZUL_CLARO, borde=True)
        self.perfil_rango = {}
        perfiles_por_persona = {}
        for n, (cid, nombre) in enumerate(sorted(self.restricciones.get("_nombres", {}).items()), start=1):
            fila += 1
            p = self.restricciones.get(cid, {})
            turnos = p.get("turnos")
            puestos = p.get("puestos")
            _texto(ws.cell(fila, 1), n, centro=True, borde=True)
            _texto(ws.cell(fila, 2), nombre, borde=True)
            _texto(ws.cell(fila, 3), cid, centro=True, borde=True)
            _texto(ws.cell(fila, 4), "todos" if turnos is None else ", ".join(turnos), borde=True)
            _texto(ws.cell(fila, 5), "todos" if puestos is None else ", ".join(str(x) for x in puestos), borde=True)
        fin_personal = fila

        # ---- Turnos ---------------------------------------------------------------------
        fila = fin_personal + 2
        _texto(ws.cell(fila, 1), "Turnos que cubren servicio (mitades M/T y noches NC)", negrita=True, color=AZUL)
        fila += 1
        for j, t in enumerate(["Código", "Nombre", "Inicio", "Fin", "Horas (h)", "Nota"], start=1):
            _texto(ws.cell(fila, j), t, negrita=True, tam=9, fill=AZUL_CLARO, borde=True)
        turnos_doc = [
            ("M", "Mañana", "06:00", "12:00", 6, "Solo mañana"),
            ("T", "Tarde", "12:00", "18:00", 6, "Solo tarde"),
            ("C", "Corrido", "06:00", "18:00", 12, "Se escribe M<p>/T<p>"),
            ("NC", "Noche corrida", "18:00", "06:00", 12, "Cubre 18-06"),
        ]
        for t in turnos_doc:
            fila += 1
            for j, v in enumerate(t, start=1):
                _texto(ws.cell(fila, j), v, borde=True, centro=j != 2 and j != 6)
        # ---- Puestos --------------------------------------------------------------------
        fila += 2
        _texto(ws.cell(fila, 1), "Puestos", negrita=True, color=AZUL)
        fila += 1
        for j, t in enumerate(["Número", "Nombre", "id del backup"], start=1):
            _texto(ws.cell(fila, j), t, negrita=True, tam=9, fill=AZUL_CLARO, borde=True)
        for n in range(1, 6):
            fila += 1
            _texto(ws.cell(fila, 1), n, centro=True, borde=True)
            _texto(ws.cell(fila, 2), NOMBRE_PUESTO[n], borde=True)
            _texto(ws.cell(fila, 3), n, centro=True, borde=True)

        # ---- Etiquetas válidas ----------------------------------------------------------
        fila += 2
        _texto(ws.cell(fila, 1), "Etiquetas válidas (turno + puesto)", negrita=True, color=AZUL)
        fila += 1
        for j, t in enumerate(["Etiqueta", "Mañana", "Tarde", "Noche", "Horas (h)", "Descripción"], start=1):
            _texto(ws.cell(fila, j), t, negrita=True, tam=9, fill=AZUL_CLARO, borde=True)
        inicio_etiquetas = fila + 1
        for etiqueta in ciclos.etiquetas_validas():
            fila += 1
            m = ciclos.interpretar(etiqueta)
            _texto(ws.cell(fila, 1), etiqueta, centro=True, borde=True)
            _texto(ws.cell(fila, 2), m.manana or "", centro=True, borde=True)
            _texto(ws.cell(fila, 3), m.tarde or "", centro=True, borde=True)
            _texto(ws.cell(fila, 4), m.noche or "", centro=True, borde=True)
            _texto(ws.cell(fila, 5), m.horas, centro=True, borde=True)
            _texto(ws.cell(fila, 6), ciclos.descripcion_etiqueta(etiqueta), borde=True)
        fin_etiquetas = fila
        self.definir("_AnEtiquetasTabla", f"Datos!$A${inicio_etiquetas}:$F${fin_etiquetas}")
        self._etiquetas_validas = list(ciclos.etiquetas_validas())

        # ---- Códigos manuales fuera de patrón -------------------------------------------
        fila += 2
        _texto(ws.cell(fila, 1), "Códigos manuales fuera de patrón (no cubren servicio)", negrita=True, color=AZUL)
        fila += 1
        for j, t in enumerate(["Código", "Nombre", "Grupo", "Horas que cuenta", "Descripción"], start=1):
            _texto(ws.cell(fila, j), t, negrita=True, tam=9, fill=AZUL_CLARO, borde=True)
        inicio_manual = fila + 1
        for cod, cm in ciclos.CODIGOS_MANUALES.items():
            fila += 1
            _texto(ws.cell(fila, 1), cod, negrita=True, centro=True, borde=True)
            _texto(ws.cell(fila, 2), cm.nombre, borde=True)
            _texto(ws.cell(fila, 3), "Novedad" if cm.grupo == "novedad" else "Pago banco", centro=True, borde=True)
            _texto(ws.cell(fila, 4), cm.horas, centro=True, borde=True)
            _texto(ws.cell(fila, 5), cm.descripcion, borde=True, tam=9)
        self.definir("_AnCodigosManuales", f"Datos!$A${inicio_manual}:$A${fila}")
        self.definir("_AnCodigosManualesTabla", f"Datos!$A${inicio_manual}:$E${fila}")
        self._etiquetas_manuales = list(ciclos.CODIGOS_MANUALES)
        self._todas_etiquetas = self._etiquetas_validas + self._etiquetas_manuales

        # Lista combinada para la validación de las celdas del esquema
        fila += 2
        _texto(ws.cell(fila, 1), "Lista combinada para validación (turnos + códigos manuales)", negrita=True, color=AZUL)
        fila += 1
        for j, t in enumerate(["Etiqueta", "Descripción"], start=1):
            _texto(ws.cell(fila, j), t, negrita=True, tam=9, fill=AZUL_CLARO, borde=True)
        inicio_todas = fila + 1
        for e in self._todas_etiquetas:
            fila += 1
            _texto(ws.cell(fila, 1), e, centro=True, borde=True)
            _texto(ws.cell(fila, 2), self._descripcion(e), borde=True, tam=9)
        self.definir("_AnEtiquetas", f"Datos!$A${inicio_todas}:$A${fila}")

        # Listas restringidas por persona (p. ej. la persona sin noches y con puestos 3 y 5)
        self.validacion_por_persona = {}
        for cid, p in self.restricciones.get("_personas", {}).items():
            permitidos = self._filtrar_etiquetas(p.get("turnos"), p.get("puestos"))
            if len(permitidos) == len(self._todas_etiquetas):
                self.validacion_por_persona[cid] = "_AnEtiquetas"
                continue
            clave = (p.get("turnos"), p.get("puestos"))
            if clave not in self.perfil_rango:
                nombre = f"_AnEtiquetas_{cid}"
                fila += 2
                _texto(ws.cell(fila, 1), f"Etiquetas permitidas para {p.get('nombre', cid)}", negrita=True, color=AZUL)
                fila += 1
                for j, t in enumerate(["Etiqueta", "Descripción"], start=1):
                    _texto(ws.cell(fila, j), t, negrita=True, tam=9, fill=AZUL_CLARO, borde=True)
                ini = fila + 1
                for e in permitidos:
                    fila += 1
                    _texto(ws.cell(fila, 1), e, centro=True, borde=True)
                    _texto(ws.cell(fila, 2), self._descripcion(e), borde=True, tam=9)
                self.definir(nombre, f"Datos!$A${ini}:$A${fila}")
                self.perfil_rango[clave] = nombre
            self.validacion_por_persona[cid] = self.perfil_rango[clave]

        # ---- Festivos -------------------------------------------------------------------
        fila += 2
        _texto(ws.cell(fila, 1), "Festivos de Colombia (Ley Emiliani)", negrita=True, color=AZUL)
        fila += 1
        for j, t in enumerate(["Fecha", "Nombre"], start=1):
            _texto(ws.cell(fila, j), t, negrita=True, tam=9, fill=AZUL_CLARO, borde=True)
        ini_fest = fila + 1
        todos = []
        for anio in range(2024, 2038):
            todos.extend(sorted(festivos(anio).items()))
        for f, nombre in todos:
            fila += 1
            c = ws.cell(fila, 1, f)
            c.number_format = "DD/MM/YYYY"
            c.font = Font(name=FUENTE, size=9)
            _texto(ws.cell(fila, 2), nombre, tam=9)
        fin_fest = fila
        self.definir("_AnFestivosFecha", f"Datos!$A${ini_fest}:$A${fin_fest}")
        self.definir("_AnFestivosTabla", f"Datos!$A${ini_fest}:$B${fin_fest}")

        # ---- Notas de origen ------------------------------------------------------------
        fila += 2
        _texto(ws.cell(fila, 1), "Origen y decisiones", negrita=True, color=AZUL)
        notas = [
            "Patrones sintetizados con CP-SAT sobre el backup de Esterilización del 27/11/2026 (13 colaboradores, 42 h/semana).",
            "Ropa (puesto 5) es deseable: no se cuenta como necesidad obligatoria ni genera horas extra.",
            "El ciclo se diseñó para el peor caso lunes-sábado; los festivos se detectan por fecha y bajan la necesidad a DF.",
            "Los códigos manuales VAC, CAL, AUS, SUS, PT-6 y PT-12 no están en el patrón ni cubren servicio; se escriben a mano en la celda.",
            "PT-6 y PT-12 son pagos de banco (6 y 12 h a favor del colaborador), no el turno PT-6 del catálogo antiguo.",
            "La plantilla supone personal completo. Una novedad se marca en la celda con su código; si deja un puesto sin cubrir, el contador lo muestra como FALTA.",
        ]
        for n in notas:
            fila += 1
            ws.cell(fila, 1, n).font = Font(name=FUENTE, size=9, color="666666")
        ws.freeze_panes = None

    def _filtrar_etiquetas(self, turnos, puestos):
        """Etiquetas que respetan los turnos permitidos (códigos de catálogo) y los puestos (números)."""
        if turnos is None and puestos is None:
            return list(self._todas_etiquetas)
        permitidos_t = None if turnos is None else set(turnos)
        permitidos_p = None if puestos is None else set(puestos)
        out = []
        for e in self._etiquetas_validas:
            m = ciclos.interpretar(e)
            if m.manana or m.tarde or m.noche:
                cod = ciclos.codigo_turno(e)
                if permitidos_t is not None and cod not in permitidos_t:
                    continue
                nums = {x for x in (m.manana, m.tarde, m.noche) if x}
                if permitidos_p is not None and not nums <= permitidos_p:
                    continue
            out.append(e)
        out.extend(self._etiquetas_manuales)  # las novedades/pagos no dependen del turno ni del puesto
        return out

    @staticmethod
    def _descripcion(etiqueta: str) -> str:
        if ciclos.es_codigo_manual(etiqueta):
            return ciclos.descripcion_codigo_manual(etiqueta)
        return ciclos.descripcion_etiqueta(etiqueta)


def _hoja_ciclo(wb, semanas: int, patron: dict[int, list[str]], nombres: dict[int, str],
                datos: _Datos, fecha_inicial: date):
    ws = wb.create_sheet(f"Ciclo {semanas} semanas")
    ws.sheet_view.showGridLines = False
    ws.sheet_view.zoomScale = 80
    ws.sheet_properties.tabColor = AZUL if semanas == 5 else "2E75B6"
    n = 7 * semanas
    col0 = 3
    ultima = col0 + n - 1
    letra_final = get_column_letter(ultima)
    ids = sorted(patron)
    n_personas = len(ids)
    f_pers0 = F_PERSONAS
    f_pers1 = f_pers0 + n_personas - 1

    ws.column_dimensions["A"].width = 11
    ws.column_dimensions["B"].width = 30
    for i in range(n):
        ws.column_dimensions[get_column_letter(col0 + i)].width = 9.5
    ws.column_dimensions["C"].width = 14  # fecha inicial completa en C3

    # Título y cabecera
    ws.merge_cells(start_row=F_TITULO, start_column=1, end_row=F_TITULO, end_column=ultima)
    c = ws.cell(F_TITULO, 1, f"AN · ESTERILIZACIÓN · CICLO ROTATIVO DE {semanas} SEMANAS")
    c.font = Font(name=FUENTE, size=16, bold=True, color=BLANCO)
    c.fill = _fill(AZUL)
    c.alignment = Alignment(vertical="center", indent=1)
    ws.row_dimensions[F_TITULO].height = 30
    ws.merge_cells(start_row=F_INSTRUCCIONES, start_column=1, end_row=F_INSTRUCCIONES, end_column=ultima)
    c = ws.cell(F_INSTRUCCIONES, 1,
                "Cambia solo la fecha inicial (celda amarilla C3): debe ser un lunes. El patrón de turnos y puestos no cambia; "
                "sí cambian las fechas, los festivos y los contadores de abajo. Cada celda lleva turno + puesto (p. ej. M1/T2). "
                "También se pueden escribir códigos manuales: VAC, CAL, AUS, SUS, PT-6, PT-12.")
    c.font = Font(name=FUENTE, size=9, italic=True, color="444444")
    c.alignment = Alignment(vertical="center", wrap_text=True)
    ws.row_dimensions[F_INSTRUCCIONES].height = 24

    ws.merge_cells(start_row=F_INICIO, start_column=1, end_row=F_INICIO, end_column=2)
    _texto(ws.cell(F_INICIO, 1), "Fecha inicial (lunes) →", negrita=True, tam=10, fill=AMARILLO, borde=True)
    ws.cell(F_INICIO, 1).alignment = Alignment(horizontal="right", vertical="center")
    c = ws.cell(F_INICIO, 3, fecha_inicial)
    c.number_format = "DD/MM/YYYY"
    c.fill = _fill(AMARILLO)
    c.font = Font(name=FUENTE, size=12, bold=True, color="000000")
    c.alignment = Alignment(horizontal="center", vertical="center")
    c.border = BORDE_FUERTE
    dv_fecha = DataValidation(
        type="custom",
        formula1='AND(ISNUMBER(C3),WEEKDAY(C3,2)=1,C3>=DATE(2025,1,1),C3<=DATE(2035,12,31))',
        allow_blank=False, showErrorMessage=True, errorTitle="Fecha inicial no válida",
        error="Escribe un lunes entre el 01/01/2025 y el 31/12/2035.",
        showInputMessage=True, promptTitle="Fecha inicial", prompt="Escribe un lunes. El ciclo empieza ese día.",
    )
    ws.add_data_validation(dv_fecha)
    dv_fecha.add(ws.cell(F_INICIO, 3))
    ws.cell(F_INICIO, 4, "◀ editable").font = Font(name=FUENTE, size=9, italic=True, color="7F6000")
    ws.merge_cells(start_row=F_INICIO, start_column=6, end_row=F_INICIO, end_column=15)
    aviso = ws.cell(F_INICIO, 6,
                    f'=IF(AND(ISNUMBER(C3),WEEKDAY(C3,2)=1,C3>=DATE(2025,1,1),C3<=DATE(2035,12,31)),"","⚠ Fecha no válida: escribe un lunes entre 2025 y 2035")')
    aviso.font = Font(name=FUENTE, size=10, bold=True, color="C00000")
    aviso.alignment = Alignment(vertical="center")

    ws.merge_cells(start_row=F_FIN, start_column=1, end_row=F_FIN, end_column=2)
    _texto(ws.cell(F_FIN, 1), "Fin del ciclo", negrita=True, fill=GRIS_CLARO, borde=True)
    c = ws.cell(F_FIN, 3, f"=$C$3+{n - 1}")
    c.number_format = "DD/MM/YY"
    c.font = Font(name=FUENTE, size=10, bold=True)
    c.alignment = Alignment(horizontal="center")
    _texto(ws.cell(F_FIN, 5), "Próximo inicio", negrita=True, fill=GRIS_CLARO, borde=True)
    c = ws.cell(F_FIN, 7, f"=$C$3+{n}")
    c.number_format = "DD/MM/YY"
    c.font = Font(name=FUENTE, size=10, bold=True)
    c.alignment = Alignment(horizontal="center")
    ws.merge_cells(start_row=F_FIN, start_column=9, end_row=F_FIN, end_column=15)
    _texto(ws.cell(F_FIN, 9), f"Ciclo de {semanas} semanas · 13 colaboradores · 42 h/semana", tam=9, color="666666")

    ws.merge_cells(start_row=F_LEYENDA, start_column=1, end_row=F_LEYENDA, end_column=ultima)
    c = ws.cell(F_LEYENDA, 1,
                "PUESTOS  ·  1 Lavado  ·  2 Autoclave  ·  3 Sterrad / Óxido (apoyo en Lavado)  ·  4 Cuarto estéril  ·  5 Ropa (deseable)")
    c.font = Font(name=FUENTE, size=9, bold=True, color=AZUL)
    c.alignment = Alignment(vertical="center")
    ws.merge_cells(start_row=F_NOTACION, start_column=1, end_row=F_NOTACION, end_column=ultima)
    c = ws.cell(F_NOTACION, 1,
                "NOTACIÓN  ·  M1 = mañana (06-12) en puesto 1  ·  T2 = tarde (12-18) en puesto 2  ·  "
                "M1/T2 = turno largo (06-18): mañana en puesto 1 y tarde en puesto 2  ·  NC1 = noche (18-06) en puesto 1  ·  L = libre  ·  "
                "Manuales: VAC, CAL, AUS, SUS = novedad (−6 h/día); PT-6, PT-12 = pago de banco (6/12 h, resta saldo)")
    c.font = Font(name=FUENTE, size=9, italic=True, color="444444")
    c.alignment = Alignment(vertical="center", wrap_text=True)
    ws.row_dimensions[F_NOTACION].height = 32

    # Estado general (se llena cuando existe la tabla de control)
    _texto(ws.cell(F_ESTADO, 1), "Estado del ciclo", negrita=True, tam=10)
    ws.merge_cells(start_row=F_ESTADO, start_column=1, end_row=F_ESTADO, end_column=2)
    c = ws.cell(F_ESTADO, 3, "")
    c.font = Font(name=FUENTE, size=10, bold=True)

    # Encabezado de calendario
    for w in range(semanas):
        a, b = col0 + 7 * w, col0 + 7 * w + 6
        ws.merge_cells(start_row=F_SEMANA, start_column=a, end_row=F_SEMANA, end_column=b)
        c = ws.cell(F_SEMANA, a, f"SEMANA {w + 1}")
        c.font = Font(name=FUENTE, size=10, bold=True, color=BLANCO)
        c.fill = _fill(AZUL if w % 2 == 0 else "2E75B6")
        c.alignment = Alignment(horizontal="center", vertical="center")
        for cc in range(a, b + 1):
            ws.cell(F_SEMANA, cc).border = BORDE
    for i in range(n):
        letra = get_column_letter(col0 + i)
        _texto(ws.cell(F_DIA, col0 + i), DIAS[i % 7], negrita=True, tam=9, fill=AZUL_CLARO, centro=True, borde=True)
        c = ws.cell(F_FECHA, col0 + i, "=$C$3" if i == 0 else f"={get_column_letter(col0 + i - 1)}{F_FECHA}+1")
        c.number_format = "DD/MM"
        c.font = Font(name=FUENTE, size=10, bold=True)
        c.alignment = Alignment(horizontal="center")
        c.border = BORDE
        c = ws.cell(F_TIPO, col0 + i, f'=IF(OR(WEEKDAY({letra}{F_FECHA},2)=7,COUNTIF(_AnFestivosFecha,{letra}{F_FECHA})>0),"DF","LS")')
        c.font = Font(name=FUENTE, size=9, bold=True)
        c.alignment = Alignment(horizontal="center")
        c.border = BORDE
        c = ws.cell(F_FESTIVO, col0 + i, f'=IFERROR(VLOOKUP({letra}{F_FECHA},_AnFestivosTabla,2,FALSE),"")')
        c.font = Font(name=FUENTE, size=7, italic=True, color="666666")
        c.alignment = Alignment(horizontal="center", vertical="center", wrap_text=True)
        c.border = BORDE
    ws.row_dimensions[F_FESTIVO].height = 26
    # Semáforo de tipo: LS azul, DF naranja (solo formato)
    for i in range(n):
        letra = get_column_letter(col0 + i)
        ws.conditional_formatting.add(
            f"{letra}{F_TIPO}",
            FormulaRule(formula=[f'{letra}{F_TIPO}="DF"'], fill=_fill(NARANJA), stopIfTrue=True),
        )

    # Cabecera de personas
    for j, t in {1: "N°", 2: "Colaborador"}.items():
        _texto(ws.cell(F_CAB_PERSONAS, j), t, negrita=True, tam=10, color=BLANCO, fill=AZUL, borde=True, centro=j == 1)
    for i in range(n):
        c = ws.cell(F_CAB_PERSONAS, col0 + i, None)
        c.fill = _fill(AZUL)
        c.border = BORDE

    # Cuerpo del esquema
    for k, cid in enumerate(ids):
        fila = f_pers0 + k
        _texto(ws.cell(fila, 1), k + 1, centro=True, tam=9, borde=True)
        _texto(ws.cell(fila, 2), nombres[cid], negrita=False, tam=10, borde=True)
        etiquetas = patron[cid]
        for i, e in enumerate(etiquetas):
            m = ciclos.interpretar(e)
            c = ws.cell(fila, col0 + i, e)
            c.font = Font(name=FUENTE, size=10, bold=(e != "L"))
            c.alignment = Alignment(horizontal="center", vertical="center")
            c.border = BORDE
            # Color estático de partida; las reglas condicionales de abajo lo mantienen al editar.
            c.fill = _fill(COLOR_TIPO[ciclos.codigo_turno(e)])
            c.number_format = "@"
        ws.row_dimensions[fila].height = 20

    # Validación de etiquetas por fila (la fila de personal restringido usa su lista filtrada)
    for k, cid in enumerate(ids):
        fila = f_pers0 + k
        nombre_rango = datos.validacion_por_persona.get(cid, "_AnEtiquetas")
        dv = DataValidation(type="list", formula1=f"={nombre_rango}", allow_blank=False,
                            showErrorMessage=True, errorTitle="Etiqueta no válida",
                            error="Escribe una etiqueta turno+puesto permitida para esta persona (ver hoja Datos).",
                            promptTitle="Turno y puesto", prompt="Elige M1, T2, M1/T2, NC1 o L.")
        dv.showInputMessage = False
        ws.add_data_validation(dv)
        dv.add(f"{get_column_letter(col0)}{fila}:{letra_final}{fila}")

    # Colores condicionales para que sigan la etiqueta si se edita a mano
    rango_grid = f"{get_column_letter(col0)}{f_pers0}:{letra_final}{f_pers1}"
    pri = get_column_letter(col0)
    # El orden importa: primero ramas exactas, luego prefijos; usar fórmulas relativas a la esquina del rango.
    esquina = f"{pri}{f_pers0}"
    ws.conditional_formatting.add(rango_grid, FormulaRule(formula=[f"{esquina}=\"L\""], fill=_fill(GRIS_TURNO), stopIfTrue=True))
    ws.conditional_formatting.add(rango_grid, FormulaRule(formula=[f'ISNUMBER(SEARCH("/",{esquina}))'], fill=_fill("E2EFDA"), stopIfTrue=True))
    ws.conditional_formatting.add(rango_grid, FormulaRule(formula=[f'LEFT({esquina},2)="NC"'], fill=_fill("D9D2E9"), stopIfTrue=True))
    ws.conditional_formatting.add(rango_grid, FormulaRule(formula=[f'LEFT({esquina},1)="M"'], fill=_fill("FFF2CC"), stopIfTrue=True))
    ws.conditional_formatting.add(rango_grid, FormulaRule(formula=[f'LEFT({esquina},1)="T"'], fill=_fill("DDEBF7"), stopIfTrue=True))

    # ---- Tabla 1: control de cobertura obligatoria por día y puesto ------------------
    fila = f_pers1 + 2
    _titulo_seccion(ws, fila, "1 · CONTROL DE COBERTURA OBLIGATORIA POR DÍA Y PUESTO — horas sin cubrir (tramo de 30 min)", ultima)
    fila += 1
    _cabecera_tabla(ws, fila, ["Fecha", "Sem.", "Tipo", "Req. h",
                                     "Falta P1 Lavado", "Falta P2 Autoclave", "Falta P3 Sterrad/Óxido",
                                     "Falta P4 Cuarto estéril", "Ropa cubierta h (deseable)", "Total faltan h", "Estado"], ultima)
    f_control0 = fila + 1
    for i in range(n):
        r = f_control0 + i
        dcol = get_column_letter(col0 + i)
        rng = f"${dcol}${f_pers0}:${dcol}${f_pers1}"
        c = ws.cell(r, 1, f"={dcol}${F_FECHA}")
        c.number_format = "DD/MM/YYYY"
        _texto(ws.cell(r, 2), i // 7 + 1, centro=True, borde=True)
        ws.cell(r, 3, f"={dcol}${F_TIPO}")
        ws.cell(r, 4, f'=IF($C{r}="LS",72,48)')
        ws.cell(r, 5, f'=6*MAX(0,1-COUNTIF({rng},"*M1*"))+6*MAX(0,1-COUNTIF({rng},"*T1*"))+12*MAX(0,1-COUNTIF({rng},"*NC1*"))')
        ws.cell(r, 6, f'=6*MAX(0,1-COUNTIF({rng},"*M2*"))+6*MAX(0,1-COUNTIF({rng},"*T2*"))+12*MAX(0,1-COUNTIF({rng},"*NC2*"))')
        ws.cell(r, 7, f'=IF($C{r}="LS",6*MAX(0,1-COUNTIF({rng},"*M3*"))+6*MAX(0,1-COUNTIF({rng},"*T3*")),0)')
        ws.cell(r, 8, f'=IF($C{r}="LS",6*MAX(0,1-COUNTIF({rng},"*M4*"))+6*MAX(0,1-COUNTIF({rng},"*T4*")),0)')
        ws.cell(r, 9, f'=IF($C{r}="LS",6*MIN(1,COUNTIF({rng},"*M5*"))+6*MIN(1,COUNTIF({rng},"*T5*")),0)')
        ws.cell(r, 10, f"=SUM(E{r}:H{r})")
        ws.cell(r, 11, f'=IF(J{r}<=0,"OK","FALTA")')
        for j in range(1, 12):
            c = ws.cell(r, j)
            c.border = BORDE
            c.font = Font(name=FUENTE, size=9)
            if j == 1:
                c.alignment = Alignment(horizontal="center")
            elif j >= 4:
                c.alignment = Alignment(horizontal="center")
                c.number_format = "0.0"
        _texto(ws.cell(r, 3), ws.cell(r, 3).value, centro=True, tam=9, borde=True)
        ws.cell(r, 3).alignment = Alignment(horizontal="center")
    f_control1 = f_control0 + n - 1
    # totales de la tabla
    r_tot = f_control1 + 1
    _texto(ws.cell(r_tot, 1), "TOTAL", negrita=True, borde=True, fill=GRIS_CLARO)
    for j in range(2, 12):
        c = ws.cell(r_tot, j)
        c.border = BORDE
        c.fill = _fill(GRIS_CLARO)
        c.font = Font(name=FUENTE, size=9, bold=True)
        if j in (4, 5, 6, 7, 8, 9, 10):
            c.value = f"=SUM({get_column_letter(j)}{f_control0}:{get_column_letter(j)}{f_control1})"
            c.number_format = "0.0"
            c.alignment = Alignment(horizontal="center")
        elif j == 11:
            c.value = f'=IF(J{r_tot}<=0,"OK","FALTA")'
            c.alignment = Alignment(horizontal="center")
    ws.conditional_formatting.add(f"K{f_control0}:K{r_tot}", FormulaRule(formula=[f'LEFT(K{f_control0},5)="FALTA"'], fill=_fill(ROJO_FONDO), stopIfTrue=True))
    ws.conditional_formatting.add(f"K{f_control0}:K{r_tot}", FormulaRule(formula=[f'K{f_control0}="OK"'], fill=_fill(VERDE), stopIfTrue=True))

    # Estado general, ahora que sabemos dónde está la tabla
    c = ws.cell(F_ESTADO, 3, f'=IF(COUNTIF($K${f_control0}:$K${f_control1},"FALTA*")=0,"✔ Cobertura obligatoria completa","✘ REVISAR: hay faltantes")')
    c.font = Font(name=FUENTE, size=11, bold=True, color="006100")
    ws.conditional_formatting.add(f"C{F_ESTADO}", FormulaRule(formula=[f'LEFT(C{F_ESTADO},1)="✘"'], font=Font(color="C00000", bold=True)))

    # ---- Tabla 2: contadores de turnos por día ---------------------------------------
    fila = r_tot + 2
    _titulo_seccion(ws, fila, "2 · CONTADORES DE TURNOS Y CÓDIGOS MANUALES POR DÍA (cuenta de etiquetas en el esquema)", ultima)
    fila += 1
    _cabecera_tabla(ws, fila, ["Fecha", "M (solo mañana)", "T (solo tarde)", "Largos M/T", "NC (noche)", "Libres",
                                     "Total con turno", "Novedades (días)", "Pago banco (días)"], ultima)
    f_turnos0 = fila + 1
    for i in range(n):
        r = f_turnos0 + i
        dcol = get_column_letter(col0 + i)
        rng = f"${dcol}${f_pers0}:${dcol}${f_pers1}"
        ws.cell(r, 1, f"={dcol}${F_FECHA}").number_format = "DD/MM/YYYY"
        ws.cell(r, 2, f'=COUNTIF({rng},"M?")')
        ws.cell(r, 3, f'=COUNTIF({rng},"T?")')
        ws.cell(r, 4, f'=COUNTIF({rng},"*/*")')
        ws.cell(r, 5, f'=COUNTIF({rng},"NC*")')
        ws.cell(r, 6, f'=COUNTIF({rng},"L")')
        ws.cell(r, 7, f"=B{r}+C{r}+D{r}+E{r}")
        ws.cell(r, 8, f'=COUNTIF({rng},"VAC")+COUNTIF({rng},"CAL")+COUNTIF({rng},"AUS")+COUNTIF({rng},"SUS")')
        ws.cell(r, 9, f'=COUNTIF({rng},"PT-6")+COUNTIF({rng},"PT-12")')
        for j in range(1, 10):
            c = ws.cell(r, j)
            c.border = BORDE
            c.font = Font(name=FUENTE, size=9)
            c.alignment = Alignment(horizontal="center")
    f_turnos1 = f_turnos0 + n - 1
    r_tot2 = f_turnos1 + 1
    _texto(ws.cell(r_tot2, 1), "TOTAL", negrita=True, borde=True, fill=GRIS_CLARO)
    for j in range(2, 10):
        c = ws.cell(r_tot2, j, f"=SUM({get_column_letter(j)}{f_turnos0}:{get_column_letter(j)}{f_turnos1})")
        c.border = BORDE
        c.fill = _fill(GRIS_CLARO)
        c.font = Font(name=FUENTE, size=9, bold=True)
        c.alignment = Alignment(horizontal="center")

    # ---- Tabla 3: resumen semanal -----------------------------------------------------
    fila = r_tot2 + 2
    _titulo_seccion(ws, fila, "3 · RESUMEN SEMANAL", ultima)
    fila += 1
    _cabecera_tabla(ws, fila, ["Semana", "Req. h", "Cubiertas h", "Faltan h", "Ropa h (deseable)", "Estado"], ultima)
    f_sem0 = fila + 1
    for w in range(semanas):
        r = f_sem0 + w
        a, b = f_control0 + 7 * w, f_control0 + 7 * w + 6
        _texto(ws.cell(r, 1), f"Semana {w + 1}", borde=True)
        ws.cell(r, 2, f"=SUM(D{a}:D{b})")
        ws.cell(r, 3, f"=B{r}-D{r}")
        ws.cell(r, 4, f"=SUM(J{a}:J{b})")
        ws.cell(r, 5, f"=SUM(I{a}:I{b})")
        ws.cell(r, 6, f'=IF(D{r}<=0,"OK","FALTA")')
        for j in range(1, 7):
            c = ws.cell(r, j)
            c.border = BORDE
            c.font = Font(name=FUENTE, size=9)
            c.alignment = Alignment(horizontal="center")
            if 2 <= j <= 5:
                c.number_format = "0.0"
    f_sem1 = f_sem0 + semanas - 1
    r_tot3 = f_sem1 + 1
    _texto(ws.cell(r_tot3, 1), "TOTAL", negrita=True, borde=True, fill=GRIS_CLARO)
    for j in range(2, 6):
        c = ws.cell(r_tot3, j, f"=SUM({get_column_letter(j)}{f_sem0}:{get_column_letter(j)}{f_sem1})")
        c.border = BORDE
        c.fill = _fill(GRIS_CLARO)
        c.font = Font(name=FUENTE, size=9, bold=True)
        c.alignment = Alignment(horizontal="center")
        c.number_format = "0.0"
    ws.cell(r_tot3, 6, f'=IF(D{r_tot3}<=0,"OK","FALTA")').alignment = Alignment(horizontal="center")
    ws.cell(r_tot3, 6).border = BORDE
    ws.conditional_formatting.add(f"F{f_sem0}:F{r_tot3}", FormulaRule(formula=[f'LEFT(F{f_sem0},5)="FALTA"'], fill=_fill(ROJO_FONDO), stopIfTrue=True))
    ws.conditional_formatting.add(f"F{f_sem0}:F{r_tot3}", FormulaRule(formula=[f'F{f_sem0}="OK"'], fill=_fill(VERDE), stopIfTrue=True))

    # ---- Tabla 4: resumen por persona --------------------------------------------------
    fila = r_tot3 + 2
    _titulo_seccion(ws, fila, "4 · RESUMEN POR PERSONA (el patrón está calculado para 42 h por semana; cada novedad descuenta 6 h)", ultima)
    fila += 1
    cab = ["N°", "Colaborador"] + [f"Semana {w + 1} (h)" for w in range(semanas)] + \
          ["Total h", "Máx. semana", "Noches", "Dom/fest. trabajados", "Libres", "Días con puesto 5", "Alerta",
           "Horas esperadas", "Diferencia h (trab − esperado)"]
    _cabecera_tabla(ws, fila, cab, ultima)
    f_res0 = fila + 1
    col_total = 3 + semanas
    col_max = col_total + 1
    col_noches = col_max + 1
    col_df = col_noches + 1
    col_libres = col_df + 1
    col_ropa = col_libres + 1
    col_alerta = col_ropa + 1
    col_esperadas = col_alerta + 1
    col_dif = col_esperadas + 1
    for k, cid in enumerate(ids):
        r = f_res0 + k
        fr = f_pers0 + k
        _texto(ws.cell(r, 1), k + 1, centro=True, borde=True, tam=9)
        _texto(ws.cell(r, 2), nombres[cid], borde=True, tam=10)
        for w in range(semanas):
            a = get_column_letter(col0 + 7 * w)
            b = get_column_letter(col0 + 7 * w + 6)
            rng = f"{a}{fr}:{b}{fr}"
            c = ws.cell(r, 3 + w,
                        f'=COUNTIF({rng},"*/*")*12+COUNTIF({rng},"NC*")*12+(COUNTIF({rng},"M?")+COUNTIF({rng},"T?"))*6')
            c.number_format = "0.0"
        ws.cell(r, col_total, f"=SUM(C{r}:{get_column_letter(2 + semanas)}{r})").number_format = "0.0"
        ws.cell(r, col_max, f"=MAX(C{r}:{get_column_letter(2 + semanas)}{r})").number_format = "0.0"
        ws.cell(r, col_noches, f'=COUNTIF($C${fr}:${letra_final}${fr},"NC*")')
        ws.cell(r, col_df,
                f'=SUMPRODUCT(($C${F_TIPO}:${letra_final}${F_TIPO}="DF")*(((LEFT($C${fr}:${letra_final}${fr},1)="M")'
                f'+(LEFT($C${fr}:${letra_final}${fr},1)="T")+(LEFT($C${fr}:${letra_final}${fr},2)="NC")'
                f'+(ISNUMBER(SEARCH("/",$C${fr}:${letra_final}${fr}))))>0))')
        ws.cell(r, col_libres, f'=COUNTIF($C${fr}:${letra_final}${fr},"L")')
        ws.cell(r, col_ropa, f'=COUNTIF($C${fr}:${letra_final}${fr},"*5*")')
        ws.cell(r, col_alerta, f'=IF({get_column_letter(col_max)}{r}>42,"EXCEDE 42 h","OK")')
        ws.cell(r, col_esperadas,
                f'=42*{semanas}-6*(COUNTIF($C${fr}:${letra_final}${fr},"VAC")+COUNTIF($C${fr}:${letra_final}${fr},"CAL")'
                f'+COUNTIF($C${fr}:${letra_final}${fr},"AUS")+COUNTIF($C${fr}:${letra_final}${fr},"SUS"))')
        ws.cell(r, col_dif, f"={get_column_letter(col_total)}{r}-{get_column_letter(col_esperadas)}{r}")
        for j in (col_esperadas, col_dif):
            ws.cell(r, j).number_format = "0.0"
        for j in range(1, col_dif + 1):
            c = ws.cell(r, j)
            c.border = BORDE
            if j > 2:
                c.font = Font(name=FUENTE, size=9)
                c.alignment = Alignment(horizontal="center")
        ws.cell(r, col_alerta).font = Font(name=FUENTE, size=9, bold=True)
    f_res1 = f_res0 + n_personas - 1
    ws.conditional_formatting.add(f"{get_column_letter(col_alerta)}{f_res0}:{get_column_letter(col_alerta)}{f_res1}",
                                   FormulaRule(formula=[f'LEFT({get_column_letter(col_alerta)}{f_res0},6)="EXCEDE"'],
                                               fill=_fill(ROJO_FONDO), stopIfTrue=True))
    ws.conditional_formatting.add(f"{get_column_letter(col_alerta)}{f_res0}:{get_column_letter(col_alerta)}{f_res1}",
                                   FormulaRule(formula=[f'{get_column_letter(col_alerta)}{f_res0}="OK"'],
                                               fill=_fill(VERDE), stopIfTrue=True))

    # ---- Tabla 5: novedades, pagos de banco y saldo a favor ---------------------------
    fila = f_res1 + 2
    _titulo_seccion(ws, fila, "5 · NOVEDADES, PAGOS DE BANCO Y SALDO A FAVOR POR PERSONA", ultima)
    fila += 1
    _cabecera_tabla(ws, fila, ["N°", "Colaborador", "VAC", "CAL", "AUS", "SUS", "Días novedad",
                                     "Horas de novedad", "PT-6", "PT-12", "Horas pagadas por banco",
                                     "Saldo a favor inicial (h) *", "Saldo a favor final (h)", "Alerta saldo"], ultima)
    f_nov0 = fila + 1
    for k, cid in enumerate(ids):
        r = f_nov0 + k
        fr = f_pers0 + k
        rng = f"$C${fr}:${letra_final}${fr}"
        _texto(ws.cell(r, 1), k + 1, centro=True, borde=True, tam=9)
        _texto(ws.cell(r, 2), nombres[cid], borde=True, tam=10)
        for j, cod in enumerate(("VAC", "CAL", "AUS", "SUS", "PT-6", "PT-12")):
            col = 3 + j if j < 4 else 9 + (j - 4)
            ws.cell(r, col, f'=COUNTIF({rng},"{cod}")')
        ws.cell(r, 7, f"=SUM(C{r}:F{r})")
        ws.cell(r, 8, f"=6*G{r}")
        ws.cell(r, 11, f"=6*I{r}+12*J{r}")
        ws.cell(r, 12, 0.0)
        ws.cell(r, 13, f"=L{r}-K{r}")
        ws.cell(r, 14, f'=IF(M{r}<0,"EXCEDE SALDO","OK")')
        for j in range(1, 15):
            c = ws.cell(r, j)
            c.border = BORDE
            if j > 2:
                c.font = Font(name=FUENTE, size=9, bold=(j in (14,)))
                c.alignment = Alignment(horizontal="center")
                if j != 14:
                    c.number_format = "0.0"
        ws.cell(r, 12).fill = _fill(AMARILLO)
        ws.cell(r, 12).font = Font(name=FUENTE, size=9, bold=True)
        ws.cell(r, 14).font = Font(name=FUENTE, size=9, bold=True)
    f_nov1 = f_nov0 + n_personas - 1
    r_tot_nov = f_nov1 + 1
    _texto(ws.cell(r_tot_nov, 1), "TOTAL", negrita=True, borde=True, fill=GRIS_CLARO)
    for j in range(3, 14):
        c = ws.cell(r_tot_nov, j, f"=SUM({get_column_letter(j)}{f_nov0}:{get_column_letter(j)}{f_nov1})")
        c.border = BORDE
        c.fill = _fill(GRIS_CLARO)
        c.font = Font(name=FUENTE, size=9, bold=True)
        c.alignment = Alignment(horizontal="center")
        c.number_format = "0.0"
    ws.cell(r_tot_nov, 14).border = BORDE
    ws.cell(r_tot_nov, 14).fill = _fill(GRIS_CLARO)
    f_nota_nov = r_tot_nov + 1
    ws.merge_cells(start_row=f_nota_nov, start_column=1, end_row=f_nota_nov, end_column=ultima)
    c = ws.cell(f_nota_nov, 1,
                "Saldo a favor positivo = horas que la clínica le debe al colaborador. Escribe el saldo inicial en la columna amarilla; "
                "cada PT-6 o PT-12 lo reduce. Las novedades (VAC/CAL/AUS/SUS) descuentan 6 h de la jornada esperada; los PT no son horas trabajadas.")
    c.font = Font(name=FUENTE, size=9, italic=True, color="7F6000")
    c.alignment = Alignment(vertical="center", wrap_text=True)
    ws.conditional_formatting.add(f"N{f_nov0}:N{f_nov1}",
                                   FormulaRule(formula=[f'LEFT(N{f_nov0},6)="EXCEDE"'], fill=_fill(ROJO_FONDO), stopIfTrue=True))
    ws.conditional_formatting.add(f"N{f_nov0}:N{f_nov1}",
                                   FormulaRule(formula=[f'N{f_nov0}="OK"'], fill=_fill(VERDE), stopIfTrue=True))

    # ---- Tabla 6: conteo de todas las combinaciones válidas turno+puesto ---------------
    fila = f_nota_nov + 2
    _titulo_seccion(ws, fila, "6 · CONTEO DE COMBINACIONES VÁLIDAS (turno + puesto) EN EL ESQUEMA", ultima)
    fila += 1
    _cabecera_tabla(ws, fila, ["Etiqueta", "Significado", "Veces en el ciclo", "Horas por vez"], ultima)
    f_comb0 = fila + 1
    grid_abs = f"$C${f_pers0}:${letra_final}${f_pers1}"
    for j, e in enumerate(ciclos.etiquetas_validas()):
        r = f_comb0 + j
        _texto(ws.cell(r, 1), e, negrita=True, centro=True, borde=True)
        _texto(ws.cell(r, 2), ciclos.descripcion_etiqueta(e), borde=True, tam=9)
        ws.cell(r, 3, f'=COUNTIF({grid_abs},A{r})')
        ws.cell(r, 4, ciclos.interpretar(e).horas)
        for jj in range(3, 5):
            c = ws.cell(r, jj)
            c.border = BORDE
            c.font = Font(name=FUENTE, size=9)
            c.alignment = Alignment(horizontal="center")
    f_comb1 = f_comb0 + len(ciclos.etiquetas_validas()) - 1
    r_tot5 = f_comb1 + 1
    _texto(ws.cell(r_tot5, 1), "TOTAL", negrita=True, borde=True, fill=GRIS_CLARO)
    ws.cell(r_tot5, 3, f"=SUM(C{f_comb0}:C{f_comb1})").font = Font(name=FUENTE, size=9, bold=True)
    ws.cell(r_tot5, 3).alignment = Alignment(horizontal="center")
    ws.cell(r_tot5, 3).border = BORDE
    ws.cell(r_tot5, 2,
            f"Turnos+puesto en el esquema: {n_personas * n} celdas si no hay códigos manuales; "
            f"cada VAC/CAL/AUS/SUS/PT-6/PT-12 reemplaza una y se cuenta en la tabla 5.").font = Font(name=FUENTE, size=9, italic=True)
    ws.cell(r_tot5, 2).alignment = Alignment(horizontal="left")

    # ---- Notas de uso -----------------------------------------------------------------
    fila = r_tot5 + 2
    _titulo_seccion(ws, fila, "CÓMO USAR ESTA HOJA", ultima)
    notas = [
        "1. Cambia la fecha inicial en C3 (fondo amarillo). Solo se aceptan lunes entre 2025 y 2035. El resto de fechas se recalcula.",
        "2. El patrón rotativo es fijo: si cambias la fecha, se desplaza el calendario y se recalculan los festivos; no cambia la asignación.",
        "3. Cada celda indica turno + puesto: M1/T2 = mañana en puesto 1 y tarde en puesto 2; NC1 = noche completa en puesto 1; L = libre.",
        "4. La tabla 1 controla la cobertura obligatoria por puesto y franja (0 h faltantes = OK). Ropa (puesto 5) es deseable y no se cuenta como falta.",
        "5. Códigos manuales fuera de patrón: VAC (vacaciones), CAL (calamidad), AUS (ausencia), SUS (suspensión), PT-6 y PT-12 (pago de banco). "
        "Se escriben en la celda, no cubren servicio y se cuentan en la tabla 5. No los asigna el patrón.",
        "6. VAC/CAL/AUS/SUS descuentan 6 h de la jornada esperada (tabla 4). PT-6 y PT-12 suman 6/12 h pagadas por banco y restan del saldo a favor; "
        "el saldo inicial se escribe en la columna amarilla de la tabla 5.",
        "7. El ciclo no planifica horas extra: 13 colaboradores suman 42 h cada semana si están completos. Si una novedad deja un puesto sin cubrir, "
        "la cobertura lo marca como FALTA; coloca el turno que lo reemplace o ajusta manualmente.",
    ]
    for txt in notas:
        fila += 1
        ws.merge_cells(start_row=fila, start_column=1, end_row=fila, end_column=ultima)
        c = ws.cell(fila, 1, txt)
        c.font = Font(name=FUENTE, size=9, color="444444")
        c.alignment = Alignment(vertical="center", wrap_text=True)
        ws.row_dimensions[fila].height = 18

    ws.freeze_panes = f"C{F_PERSONAS}"
    ws.auto_filter.ref = None
    ws.print_options.horizontalCentered = True
    ws.page_setup.orientation = "landscape"
    ws.page_setup.fitToWidth = 1
    ws.sheet_properties.pageSetUpPr.fitToPage = True
    return ws


def generar_plantilla(ruta_salida: str | Path, nombres: dict[int, str], *,
                      perfiles: dict[int, dict] | None = None,
                      fecha_inicial: date = date(2026, 11, 30)) -> Path:
    """Genera el libro. `nombres`: id -> nombre; `perfiles`: id -> {turnos: lista|None, puestos: números|None}."""
    ruta = Path(ruta_salida)
    ruta.parent.mkdir(parents=True, exist_ok=True)
    perf = {"_nombres": nombres, "_personas": {}}
    for cid, nombre in nombres.items():
        p = (perfiles or {}).get(cid, {})
        perf["_personas"][cid] = {"nombre": nombre, "turnos": p.get("turnos"), "puestos": p.get("puestos")}
    wb = Workbook()
    wb.remove(wb.active)
    datos = _Datos(wb, perf)
    for semanas in (5, 4):
        patron = ciclos.cargar_patron(semanas)
        if set(patron) != set(nombres):
            raise ValueError(f"Los nombres no coinciden con los ids del patrón de {semanas} semanas: {sorted(patron)} vs {sorted(nombres)}")
        _hoja_ciclo(wb, semanas, patron, nombres, datos, fecha_inicial)
    # Dejar activa la hoja de 5 semanas
    wb.active = wb.sheetnames.index("Ciclo 5 semanas")
    wb.calculation.calcMode = "auto"
    wb.calculation.fullCalcOnLoad = True
    wb.save(ruta)
    return ruta
