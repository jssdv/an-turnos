"""Pruebas de los ciclos rotativos de Esterilización (patrones, etiquetas y cobertura)."""
import os
import sys
from copy import deepcopy

sys.path.insert(0, os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")))

from an.turnos import ciclos, demanda as dem
from an.turnos.dominio import Colaborador, Contexto, Demanda, Puesto, Turno


def contexto_prueba() -> Contexto:
    """Contexto sintético (sin nombres reales) equivalente a la configuración del backup."""
    puestos = {
        1: Puesto(1, 1, "Lavado"), 2: Puesto(2, 2, "Autoclave"), 3: Puesto(3, 3, "Sterrad"),
        4: Puesto(4, 4, "Cuarto estéril"), 5: Puesto(5, 5, "Ropa"),
    }
    demandas = []
    for q in (1, 2):  # Lavado y Autoclave: 24 h todos los días
        for tipo in ("LS", "DF"):
            demandas.append(Demanda(q, tipo, 360, 1080, 1, True))
            demandas.append(Demanda(q, tipo, 1080, 360, 1, True))
    for q in (3, 4):  # Sterrad y Cuarto estéril: 06-18 de lunes a sábado
        demandas.append(Demanda(q, "LS", 360, 1080, 1, True))
    demandas.append(Demanda(5, "LS", 360, 1080, 1, False))  # Ropa: deseable
    turnos = {
        "M": Turno("M", "Mañana", 360, 720, cubre=("M",)),
        "T": Turno("T", "Tarde", 720, 1080, cubre=("T",)),
        "C": Turno("C", "Corrido", 360, 1080, cubre=("M", "T")),
        "NC": Turno("NC", "Noche", 1080, 360, cubre=("N",)),
    }
    cols = []
    for cid in range(2, 15):
        if cid == 3:  # la persona con restricciones del backup: sin noches, puestos 3 y 5
            cols.append(Colaborador(cid, f"Persona {cid}", permitidos=("C", "M", "PT-6", "T"),
                                    puestos_permitidos=(3, 5)))
        else:
            cols.append(Colaborador(cid, f"Persona {cid}"))
    return Contexto(turnos, cols, [], dem.cobertura_derivada(demandas), {}, 1, 2, 1, 2, 2, 2,
                    puestos, demandas, [], True, 42, 2, 1, 2)


def test_todas_las_etiquetas_validas_se_interpretan():
    etiquetas = ciclos.etiquetas_validas()
    assert len(etiquetas) == 41  # L + 15 medias + 25 combinaciones M/T
    assert len(set(etiquetas)) == 41
    for e in etiquetas:
        m = ciclos.interpretar(e)
        assert m.horas in (0, 6, 12)
    assert ciclos.interpretar("M1/T2") == ciclos.Mitades(manana=1, tarde=2)
    assert ciclos.codigo_turno("M1/T2") == "C"
    assert ciclos.codigo_turno("NC1") == "NC"
    assert ciclos.codigo_turno("L") == "L"


def test_etiqueta_invalida():
    try:
        ciclos.interpretar("C1")
    except ValueError:
        pass
    else:
        raise AssertionError("C1 no es una etiqueta válida en la plantilla")


def test_codigos_manuales_fuera_de_patron():
    assert ciclos.codigos_manuales() == ["VAC", "CAL", "AUS", "SUS", "PT-6", "PT-12"]
    for cod in ("VAC", "CAL", "AUS", "SUS"):
        cm = ciclos.CODIGOS_MANUALES[cod]
        assert cm.grupo == "novedad" and cm.horas == 6
    assert ciclos.CODIGOS_MANUALES["PT-6"].horas == 6
    assert ciclos.CODIGOS_MANUALES["PT-12"].horas == 12
    assert all(cod not in ciclos.etiquetas_validas() for cod in ciclos.codigos_manuales())
    assert ciclos.es_codigo_manual("VAC") and not ciclos.es_codigo_manual("M1")


def test_patrones_completos_satisfacen_cobertura_y_reglas():
    ctx = contexto_prueba()
    for semanas, total_h, ropa_h in ((4, 168, 264), (5, 210, 330)):
        pat = ciclos.cargar_patron(semanas)
        assert ciclos.validar_ciclo(ctx, semanas, pat) == []
        resumen = ciclos.resumen_patron(ctx, semanas, pat)
        assert resumen["faltantes_h"] == 0
        assert resumen["ropa_h"] == ropa_h
        for cid, datos in resumen["por_persona"].items():
            assert datos["horas_semana"] == [42] * semanas, (semanas, cid, datos["horas_semana"])
            assert datos["total"] == total_h
        # La noche está repartida entre los 12 que pueden hacerla.
        noches = [d["noches"] for cid, d in resumen["por_persona"].items() if cid != 3]
        assert min(noches) >= 4 and max(noches) <= (7 if semanas == 5 else 6)


def test_validar_detecta_un_hueco():
    ctx = contexto_prueba()
    pat = deepcopy(ciclos.cargar_patron(4))
    assert ciclos.validar_ciclo(ctx, 4, pat) == []
    pat[2] = ["L"] * 28  # una persona ausente todo el ciclo: deben aparecer huecos
    errores = ciclos.validar_ciclo(ctx, 4, pat)
    assert errores and any("cobertura" in e for e in errores)


def test_validar_respeta_turnos_y_puestos_permitidos():
    ctx = contexto_prueba()
    pat = deepcopy(ciclos.cargar_patron(4))
    # La persona 3 no puede hacer noches y solo puede ocupar los puestos 3 y 5.
    pat[3][0] = "NC1"
    pat[3][1] = "M1"
    errores = ciclos.validar_ciclo(ctx, 4, pat)
    assert any("turno NC no permitido" in e for e in errores)
    assert any("puesto 1 no permitido" in e for e in errores)


def test_validar_detecta_ruptura_de_descanso():
    ctx = contexto_prueba()
    pat = deepcopy(ciclos.cargar_patron(4))
    # Buscar un libre que siga a una noche y cambiarlo por una mañana.
    for i in range(28):
        cids = [cid for cid in pat if pat[cid][i - 1].startswith("NC") and pat[cid][i] == "L"]
        if cids:
            pat[cids[0]][i] = "M3"
            break
    else:  # pragma: no cover
        raise AssertionError("El patrón de prueba debería tener un libre después de noche")
    errores = ciclos.validar_ciclo(ctx, 4, pat)
    assert any("reglas:" in e for e in errores)


def test_validar_exige_lunes():
    from datetime import date
    try:
        ciclos.validar_ciclo(contexto_prueba(), 4, inicio=date(2026, 12, 1))
    except ValueError:
        pass
    else:
        raise AssertionError("Un ciclo debe empezar lunes")
