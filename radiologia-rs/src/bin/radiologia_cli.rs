use std::path::PathBuf;
use std::process::ExitCode;

use chrono::NaiveDate;
use radiologia_core::mensual::{lunes_disponibles, LibroMensual};
use radiologia_core::semana::{a_bytes, construir, ResumenLibro};

fn uso() -> ! {
    eprintln!(
        "Uso:\n  radiologia-cli semanas <mensual.xlsx>\n  radiologia-cli generar <mensual.xlsx> <AAAA-MM-DD lunes> [salida.xlsx]\n  radiologia-cli resumen <mensual.xlsx> <AAAA-MM-DD lunes>"
    );
    std::process::exit(2);
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 2 {
        uso();
    }
    let ruta = PathBuf::from(&args[1]);
    let libro = match LibroMensual::desde_archivo(&ruta) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(1);
        }
    };
    match args[0].as_str() {
        "semanas" => {
            for l in lunes_disponibles(&libro) {
                println!("{}", l.format("%Y-%m-%d"));
            }
        }
        "generar" => {
            if args.len() < 3 {
                uso();
            }
            let lunes = match NaiveDate::parse_from_str(&args[2], "%Y-%m-%d") {
                Ok(d) => d,
                Err(_) => {
                    eprintln!("La fecha debe ser un lunes (AAAA-MM-DD).");
                    return ExitCode::from(2);
                }
            };
            if !lunes_disponibles(&libro).contains(&lunes) {
                eprintln!("La fecha debe ser un lunes del cuadro.");
                return ExitCode::from(2);
            }
            let (wb, resumen, _) = match construir(&libro, lunes) {
                Ok(x) => x,
                Err(e) => {
                    eprintln!("{e}");
                    return ExitCode::from(1);
                }
            };
            let salida = args.get(3).map(PathBuf::from).unwrap_or_else(|| {
                let nombre = radiologia_core::tiempo::nombre_semana(lunes);
                ruta.parent()
                    .unwrap_or(std::path::Path::new("."))
                    .join(format!("{nombre}.xlsx"))
            });
            match a_bytes(&wb) {
                Ok(bytes) => {
                    if let Err(e) = std::fs::write(&salida, bytes) {
                        eprintln!("No se pudo guardar {}: {e}", salida.display());
                        return ExitCode::from(1);
                    }
                    imprimir_resumen(&resumen);
                    println!("{}", salida.display());
                }
                Err(e) => {
                    eprintln!("{e}");
                    return ExitCode::from(1);
                }
            }
        }
        "resumen" => {
            if args.len() < 3 {
                uso();
            }
            let lunes = match NaiveDate::parse_from_str(&args[2], "%Y-%m-%d") {
                Ok(d) => d,
                Err(_) => {
                    eprintln!("La fecha debe ser un lunes (AAAA-MM-DD).");
                    return ExitCode::from(2);
                }
            };
            match construir(&libro, lunes) {
                Ok((_, resumen, _)) => {
                    imprimir_resumen(&resumen);
                    println!(
                        "{}",
                        serde_json::to_string(&json_resumen(&resumen)).unwrap()
                    );
                }
                Err(e) => {
                    eprintln!("{e}");
                    return ExitCode::from(1);
                }
            }
        }
        "previa" => {
            if args.len() < 3 {
                uso();
            }
            let lunes = match NaiveDate::parse_from_str(&args[2], "%Y-%m-%d") {
                Ok(d) => d,
                Err(_) => {
                    eprintln!("La fecha debe ser un lunes (AAAA-MM-DD).");
                    return ExitCode::from(2);
                }
            };
            match construir(&libro, lunes) {
                Ok((wb, _, _)) => {
                    let json =
                        serde_json::to_string(&radiologia_core::preview::previa(&wb)).unwrap();
                    match args.get(3) {
                        Some(p) => std::fs::write(p, json).unwrap(),
                        None => println!("{json}"),
                    }
                }
                Err(e) => {
                    eprintln!("{e}");
                    return ExitCode::from(1);
                }
            }
        }
        "detalle" => {
            if args.len() < 3 {
                uso();
            }
            let lunes = match NaiveDate::parse_from_str(&args[2], "%Y-%m-%d") {
                Ok(d) => d,
                Err(_) => {
                    eprintln!("La fecha debe ser un lunes (AAAA-MM-DD).");
                    return ExitCode::from(2);
                }
            };
            match radiologia_core::consulta::calcular(&libro, lunes, None) {
                Ok(calc) => {
                    let json = serde_json::to_string(&radiologia_core::consulta::detalle_json(
                        &libro, lunes, &calc,
                    ))
                    .unwrap();
                    match args.get(3) {
                        Some(p) => std::fs::write(p, json).unwrap(),
                        None => println!("{json}"),
                    }
                }
                Err(e) => {
                    eprintln!("{e}");
                    return ExitCode::from(1);
                }
            }
        }
        _ => uso(),
    }
    ExitCode::SUCCESS
}

fn imprimir_resumen(r: &ResumenLibro) {
    if !r.desconocidos.is_empty() {
        eprintln!(
            "Aviso: códigos sin mapear (no se publican): {}",
            r.desconocidos.join(", ")
        );
    }
    eprintln!("Franjas sin médico: {}", r.pendientes.len());
}

fn json_resumen(r: &ResumenLibro) -> serde_json::Value {
    serde_json::json!({
        "festivos": r.festivos.iter().map(|d| d.format("%Y-%m-%d").to_string()).collect::<Vec<_>>(),
        "desconocidos": r.desconocidos,
        "pendientes": r.pendientes.len(),
    })
}
