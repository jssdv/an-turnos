use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

#[derive(Debug, Clone, Deserialize)]
pub struct DefCodigo {
    pub srv: String,
    pub tramos: Vec<[i32; 2]>,
    pub remoto: bool,
}

struct Catalogos {
    legacy: HashMap<String, DefCodigo>,
    nuevo: HashMap<String, DefCodigo>,
}

fn catalogos() -> &'static Catalogos {
    static C: OnceLock<Catalogos> = OnceLock::new();
    C.get_or_init(|| {
        let raw: HashMap<String, HashMap<String, DefCodigo>> =
            serde_json::from_str(include_str!("../assets/codigos.json")).expect("codigos.json");
        Catalogos {
            legacy: raw["legacy"].clone(),
            nuevo: raw["nuevo"].clone(),
        }
    })
}

pub fn codigo(nuevo: bool, cod: &str) -> Option<&'static DefCodigo> {
    if nuevo {
        catalogos().nuevo.get(cod)
    } else {
        catalogos().legacy.get(cod)
    }
}

pub fn ignorar(nuevo: bool) -> &'static HashSet<&'static str> {
    static LEGACY: OnceLock<HashSet<&'static str>> = OnceLock::new();
    static NUEVO: OnceLock<HashSet<&'static str>> = OnceLock::new();
    if nuevo {
        NUEVO.get_or_init(|| {
            let mut s: HashSet<&'static str> = LEGACY
                .get_or_init(|| base_ignorar().into_iter().collect())
                .clone();
            s.extend(["INC10", "LIC", "LR.", "MDX", "TDX"]);
            s
        })
    } else {
        LEGACY.get_or_init(|| base_ignorar().into_iter().collect())
    }
}

fn base_ignorar() -> Vec<&'static str> {
    vec![
        "L", "LP", "VAC", "INC", "INC6", "INC12", "INC.", "LNR", "LR", "HC", "HN", "HC&N", "Z",
        "PTV", "PTV12", "PT6", "CAP4", "DF", "MDX", "TDX",
    ]
}

pub fn disp_srv_legacy(esp: &str) -> Option<&'static str> {
    match esp {
        "NEURO" => Some("NEURO"),
        "MSK" => Some("MSK"),
        "MAMA" => Some("MAMA"),
        "ABDOMEN" => Some("ABD"),
        "CARDIO" => Some("CARDIO"),
        "TORAX" => Some("TORAX"),
        "PROCED" => Some("PROCED"),
        _ => None,
    }
}

pub fn disp_srv_nuevo(esp: &str) -> Option<&'static str> {
    match esp {
        "NEURO" => Some("NEURO"),
        "MSK" => Some("MSK"),
        "ABDOMEN" => Some("ABD"),
        "DENSITO" => Some("DENSITO"),
        "PROCED" => Some("PROCED"),
        _ => None,
    }
}

/// Código de disponibilidad -> (inicio, fin) en horas; fin > 24 continúa al día siguiente.
pub fn disp_ventana(codigo: &str) -> Option<(i32, i32)> {
    match codigo {
        "disp" => Some((19, 31)),
        "disp_s" => Some((13, 31)),
        "disp_f" => Some((0, 24)),
        "Densito" => Some((7, 19)),
        _ => None,
    }
}

pub struct Panel {
    pub col: usize,
    pub srv: &'static str,
    pub fila_turno: usize,
    pub fila_disp: usize,
    pub celda_remoto: &'static str,
}

pub struct HojaLectura {
    pub hoja: &'static str,
    pub paneles: &'static [Panel],
    pub esp: &'static [&'static str],
}

const PANEL_NEURO: &[Panel] = &[Panel {
    col: 3,
    srv: "NEURO",
    fila_turno: 7,
    fila_disp: 6,
    celda_remoto: "E17",
}];
const PANEL_MSK: &[Panel] = &[Panel {
    col: 3,
    srv: "MSK",
    fila_turno: 13,
    fila_disp: 12,
    celda_remoto: "E26",
}];
const PANEL_ABD: &[Panel] = &[Panel {
    col: 3,
    srv: "ABD",
    fila_turno: 13,
    fila_disp: 12,
    celda_remoto: "E26",
}];
const PANEL_TORAX: &[Panel] = &[
    Panel {
        col: 3,
        srv: "TORAX",
        fila_turno: 13,
        fila_disp: 12,
        celda_remoto: "E15",
    },
    Panel {
        col: 7,
        srv: "CARDIO",
        fila_turno: 12,
        fila_disp: 13,
        celda_remoto: "E15",
    },
];
const PANEL_MAMA: &[Panel] = &[
    Panel {
        col: 3,
        srv: "MAMA",
        fila_turno: 10,
        fila_disp: 6,
        celda_remoto: "E6",
    },
    Panel {
        col: 7,
        srv: "DENSITO",
        fila_turno: 6,
        fila_disp: 6,
        celda_remoto: "E6",
    },
];

pub const HOJAS_LECTURA: &[HojaLectura] = &[
    HojaLectura {
        hoja: "Lectura - Neuro",
        paneles: PANEL_NEURO,
        esp: &["NEURO"],
    },
    HojaLectura {
        hoja: "Lectura - MSK",
        paneles: PANEL_MSK,
        esp: &["MSK"],
    },
    HojaLectura {
        hoja: "Lectura - Abdomen",
        paneles: PANEL_ABD,
        esp: &["ABDOMEN"],
    },
    HojaLectura {
        hoja: "Lectura - CARDIO-TORAX AMBULATO",
        paneles: PANEL_TORAX,
        esp: &["CARDIO", "TORAX"],
    },
    HojaLectura {
        hoja: "Lectura - Mamografia-Densitomet",
        paneles: PANEL_MAMA,
        esp: &["MAMA", "DENSITO"],
    },
];

pub fn servicio(nombre: &str) -> String {
    let s = match nombre {
        "URG" => "Ecografía Urgencias",
        "ECO1" => "Ecógrafo 1 (Mixto)",
        "ECO2" => "Ecógrafo 2 (Mama)",
        "ECO3" => "Ecógrafo 3 (Abdomen)",
        "ECO4" => "Ecógrafo 4 (MSK)",
        "ECO5" => "Ecógrafo 5 (Procedimientos)",
        "ECO6" => "Ecógrafo 6 (Mixto)",
        "PM" => "Ecografía Pacific Mall",
        "CJ1" => "Ecografía Ciudad Jardín 1",
        "CJ2" => "Ecografía Ciudad Jardín 2",
        "NEURO" => "Lectura Neuro",
        "MSK" => "Lectura MSK",
        "ABD" => "Lectura Abdomen",
        "TORAX" => "Lectura Tórax",
        "CARDIO" => "Lectura Corazón",
        "MAMA" => "Lectura Mamografía",
        "DENSITO" => "Lectura Densitometría",
        "PROCED" => "Procedimientos",
        otro => return otro.to_string(),
    };
    s.to_string()
}

pub const COBERTURA: &[&str] = &[
    "URG", "ECO1", "ECO2", "ECO3", "ECO4", "ECO5", "PM", "CJ1", "CJ2", "NEURO", "MSK", "ABD",
    "TORAX", "CARDIO", "MAMA", "DENSITO",
];

pub const PESTANAS_PREVIA: &[(&str, &str)] = &[
    ("Ecografía - ECO", "Ecografía"),
    ("Lectura - Neuro", "Neuro"),
    ("Lectura - MSK", "MSK"),
    ("Lectura - Abdomen", "Abdomen"),
    ("Lectura - CARDIO-TORAX AMBULATO", "Tórax y Corazón"),
    ("Lectura - Mamografia-Densitomet", "Mamografía y Densito"),
    ("Cambios", "Cambios"),
];

/// Filas de la cuadrícula ECO (inicio en horas -> fila).
pub fn fila_eco(nuevo: bool, srv: &str, inicio: i32) -> Option<usize> {
    if nuevo {
        match (srv, inicio) {
            ("URG", 7) => Some(3),
            ("URG", 13) => Some(4),
            ("URG", 19) => Some(5),
            ("ECO2", 7) => Some(7),
            ("ECO2", 14) => Some(8),
            ("ECO3", 7) => Some(9),
            ("ECO3", 14) => Some(10),
            ("ECO4", 7) => Some(11),
            ("ECO4", 14) => Some(12),
            ("ECO5", 7) => Some(13),
            ("ECO5", 14) => Some(14),
            ("ECO1", 7) => Some(18),
            ("ECO1", 14) => Some(19),
            ("ECO6", 7) => Some(20),
            ("ECO6", 14) => Some(21),
            ("PM", 7) => Some(23),
            ("PM", 14) => Some(24),
            ("PM", 13) => Some(24),
            _ => None,
        }
    } else {
        match (srv, inicio) {
            ("URG", 6) => Some(3),
            ("URG", 14) => Some(4),
            ("URG", 22) => Some(5),
            ("ECO2", 7) => Some(7),
            ("ECO2", 13) => Some(8),
            ("ECO3", 7) => Some(9),
            ("ECO3", 13) => Some(10),
            ("ECO4", 7) => Some(11),
            ("ECO4", 13) => Some(12),
            ("ECO5", 7) => Some(13),
            ("ECO5", 13) => Some(14),
            ("ECO1", 7) => Some(18),
            ("ECO1", 13) => Some(19),
            ("ECO6", 7) => Some(20),
            ("ECO6", 13) => Some(21),
            ("PM", 7) => Some(23),
            ("PM", 13) => Some(24),
            _ => None,
        }
    }
}

pub fn fila_cj(nuevo: bool, srv: &str, a: i32, b: i32) -> Option<usize> {
    if nuevo {
        match (srv, a, b) {
            ("CJ1", 7, 12) => Some(26),
            ("CJ1", 7, 11) => Some(27),
            ("CJ1", 13, 17) => Some(28),
            ("CJ2", 7, 12) => Some(29),
            ("CJ2", 7, 11) => Some(30),
            ("CJ2", 13, 17) | ("CJ2", 14, 17) => Some(31),
            _ => None,
        }
    } else {
        match (srv, a, b) {
            ("CJ1", 7, 13) => Some(26),
            ("CJ1", 7, 11) => Some(27),
            ("CJ1", 13, 17) => Some(28),
            ("CJ2", 7, 13) => Some(29),
            ("CJ2", 7, 11) => Some(30),
            ("CJ2", 13, 17) => Some(31),
            _ => None,
        }
    }
}

/// Filas por servicio del formato antiguo (las que mostraba `linea_tiempo` aun vacías).
pub fn slots_legacy(srv: &str) -> Option<Vec<(i32, i32, bool)>> {
    match srv {
        "NEURO" => Some(vec![
            (7, 13, false),
            (13, 19, false),
            (7, 13, true),
            (14, 22, true),
        ]),
        "MSK" => Some(vec![(7, 13, false), (13, 21, false)]),
        "ABD" => Some(vec![(7, 13, false), (13, 19, false)]),
        "TORAX" => Some(vec![(7, 13, false), (13, 19, false)]),
        _ => None,
    }
}

// ------------------------------------------------------------- catálogo del libro (2027)

use crate::mensual::LibroMensual;
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct AvisoCatalogo {
    pub codigo: String,
    pub tipo: String,
    pub mensaje: String,
}

#[derive(Clone, Debug, Default)]
pub struct InfoNomHrs {
    pub desc: String,
    pub desc2: String,
    pub horas: Option<f64>,
}

#[derive(Clone, Debug)]
pub struct CodigoHorario {
    pub srv: String,
    pub tramos: Vec<(i32, i32)>,
    pub remoto: bool,
    pub grupo: String,
    pub descripcion: String,
    pub nota: String,
    pub horas_horario: Option<f64>,
}

#[derive(Clone, Debug, Default)]
pub struct CatalogoLibro {
    pub codigos: std::collections::BTreeMap<String, CodigoHorario>,
    pub horas_lab: std::collections::BTreeMap<String, f64>,
    pub nom_hrs: std::collections::BTreeMap<String, InfoNomHrs>,
    pub avisos: Vec<AvisoCatalogo>,
}

fn servicio_horario(grupo: &str, codigo: &str) -> Option<&'static str> {
    let g = grupo.trim();
    match g {
        "NEURO" => Some("NEURO"),
        "MAMA" => Some(if matches!(codigo, "CM" | "MM" | "TM") {
            "MAMA"
        } else {
            "ECO2"
        }),
        "DENSITO" => Some("DENSITO"),
        "ABDOMEN" => Some(if matches!(codigo, "CA" | "MA" | "TA") {
            "ABD"
        } else {
            "ECO3"
        }),
        "MSK" => Some(
            if matches!(
                codigo,
                "CMSK" | "MMSK" | "TMSK" | "CMSKR" | "MMSKR" | "TMSKR"
            ) {
                "MSK"
            } else {
                "ECO4"
            },
        ),
        "PROCEDIMIENTOS" => Some("ECO5"),
        "TORAX" => Some("TORAX"),
        "CARDIO" => Some("CARDIO"),
        "ECOGRAFIA URGENCIAS" => Some("URG"),
        "ECOGRAFIA MIXTA" => match codigo {
            "C1" | "M1" | "T1" | "MTA1" | "TTA1" | "CTA1" => Some("ECO1"),
            "C6" | "M6" | "T6" | "MTA2" | "TTA2" | "CTA2" => Some("ECO6"),
            "CJ#" | "MCJ#" | "TCJ#" | "MCJ" | "MJ#" | "TJ#" => Some("CJ1"),
            "MPM" | "TPM" | "CPM" => Some("PM"),
            _ => None,
        },
        "IMAGEN DE LA MUJER" => match codigo {
            "MCJ2" | "TCJ2" | "CJ2" => Some("CJ2"),
            "TPM" => Some("PM"),
            "MDX" | "TDX" => Some("IGNORAR"),
            _ => None,
        },
        "HISTEROS" => Some("IGNORAR"),
        _ => None,
    }
}

fn hora_cat(min: i32) -> String {
    format!("{:02}:{:02}", min / 60, min % 60)
}

pub fn aviso(cat: &mut CatalogoLibro, codigo: &str, tipo: &str, mensaje: String) {
    cat.avisos.push(AvisoCatalogo {
        codigo: codigo.to_string(),
        tipo: tipo.to_string(),
        mensaje,
    });
}

/// Lee `Horarios` + `Nom-Hrs` del libro y devuelve el catálogo vigente con sus avisos.
pub fn leer_catalogo(libro: &LibroMensual, ignorados: &HashSet<&str>) -> CatalogoLibro {
    let mut cat = CatalogoLibro::default();
    let Some(h) = &libro.horarios else {
        aviso(
            &mut cat,
            "",
            "error",
            "El cuadro no tiene las hojas 'Horarios' y 'Nom-Hrs'.".into(),
        );
        return cat;
    };
    let nh = &libro.nom_hrs;
    for r in 2..=nh.max_fila() {
        let Some(c) = nh.valor(r, 3).texto() else {
            continue;
        };
        let codigo = c.trim().to_string();
        if codigo.is_empty() {
            continue;
        }
        let info = InfoNomHrs {
            desc: nh.valor(r, 1).texto().unwrap_or("").trim().to_string(),
            desc2: nh.valor(r, 2).texto().unwrap_or("").trim().to_string(),
            horas: nh.valor(r, 4).numero(),
        };
        if let Some(viejo) = cat.nom_hrs.get(&codigo) {
            let viejo_horas = viejo.horas;
            if viejo_horas != info.horas {
                aviso(&mut cat, &codigo, "error", format!(
                            "Nom-Hrs define dos veces {codigo} con horas distintas ({} y {}); se usa la primera.",
                            viejo_horas.map(|x| format!("{x}")).unwrap_or_else(|| "None".into()),
                    info.horas.map(|x| format!("{x}")).unwrap_or_else(|| "None".into()),
                ));
                continue;
            }
        } else {
            cat.nom_hrs.insert(codigo.clone(), info.clone());
            if let Some(horas) = info.horas {
                cat.horas_lab.insert(codigo.clone(), horas);
            }
        }
    }
    let mut grupo_actual = String::new();
    for r in 2..=h.max_fila() {
        if let Some(g) = h.valor(r, 1).texto() {
            if !g.trim().is_empty() {
                grupo_actual = g.trim().to_string();
            }
        }
        let Some(c) = h.valor(r, 2).texto() else {
            continue;
        };
        let codigo = c.trim().to_string();
        if codigo.is_empty() {
            continue;
        }
        let descripcion = h.valor(r, 3).texto().unwrap_or("").trim().to_string();
        let nota = h.valor(r, 9).texto().unwrap_or("").trim().to_string();
        let hrs = h.valor(r, 8).numero();
        let srv = servicio_horario(&grupo_actual, &codigo);
        let md = h.valor(r, 4).minutos();
        let me = h.valor(r, 5).minutos();
        let mf = h.valor(r, 6).minutos();
        let mg = h.valor(r, 7).minutos();
        let mut tramos: Vec<(i32, i32)> = Vec::new();
        if let (Some(md), Some(me), Some(mf), Some(mg)) = (md, me, mf, mg) {
            for (a, mut b) in [(md, me), (mf, mg)] {
                if b <= a {
                    b += 24 * 60;
                }
                tramos.push((a / 60, b / 60));
            }
        } else if let (Some(md), Some(mut mf)) = (md, mf) {
            if mf <= md {
                mf += 24 * 60;
            }
            tramos.push((md / 60, mf / 60));
        }
        let duracion: f64 = tramos.iter().map(|(a, b)| (b - a) as f64).sum();
        if let Some(hrs) = hrs {
            if !tramos.is_empty() && (duracion - hrs).abs() > 0.01 {
                let corregible = if tramos.len() == 1 { md } else { None };
                if let Some(md) = corregible {
                    tramos = vec![(md / 60, md / 60 + hrs as i32)];
                    aviso(&mut cat, &codigo, "correccion", format!(
                        "Horarios: la hora fin de {codigo} no cuadra con Cantidad Horas ({hrs} h); se usa {}–{}.",
                        hora_cat(md), hora_cat(md + hrs as i32 * 60)
                    ));
                } else {
                    aviso(&mut cat, &codigo, "error", format!(
                        "Horarios: {codigo} declara {duracion} h en sus tramos pero Cantidad Horas dice {hrs}."
                    ));
                }
            } else if md.is_none() || mf.is_none() {
                if hrs != 0.0 {
                    aviso(&mut cat, &codigo, "error",
                          format!("Horarios: no se pudo leer la hora de inicio/fin de {codigo}; se reporta para revisar."));
                }
            }
        } else if hrs.is_none() && (md.is_none() || mf.is_none()) {
            // sin horas ni tiempos legibles: no se reporta (p. ej. LP)
        }
        if !ignorados.contains(codigo.as_str()) && srv.is_none() {
            aviso(
                &mut cat,
                &codigo,
                "error",
                format!("Horarios: no se reconoce el grupo '{grupo_actual}' del código {codigo}."),
            );
        }
        let Some(srv) = srv else {
            continue;
        };
        if srv == "IGNORAR" {
            continue;
        }
        let remoto = descripcion.to_lowercase().contains("remoto") || codigo.ends_with('R');
        let nuevo = CodigoHorario {
            srv: srv.to_string(),
            tramos,
            remoto,
            grupo: grupo_actual.clone(),
            descripcion,
            nota,
            horas_horario: hrs,
        };
        if let Some(viejo) = cat.codigos.get(&codigo) {
            if viejo.srv != nuevo.srv || viejo.tramos != nuevo.tramos {
                aviso(&mut cat, &codigo, "error",
                      format!("Horarios define dos veces {codigo} con horarios distintos; se usa la primera."));
            }
        } else {
            cat.codigos.insert(codigo, nuevo);
        }
    }
    let codigos: Vec<String> = cat.codigos.keys().cloned().collect();
    for codigo in codigos {
        if codigo.contains('/') {
            continue;
        }
        let Some(c) = cat.codigos.get(&codigo) else {
            continue;
        };
        let Some(hh) = c.horas_horario else {
            continue;
        };
        let Some(&horas_lab) = cat.horas_lab.get(&codigo) else {
            continue;
        };
        if (hh - horas_lab).abs() > 0.01 {
            aviso(
                &mut cat,
                &codigo,
                "error",
                format!("{codigo}: Horarios dice {hh} h y Nom-Hrs {horas_lab} h."),
            );
        }
    }
    cat
}
