#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! AnRadiologia: servidor local para Windows (se abre en el navegador del sistema).
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use radiologia_core::api::{crear_router, AppState};
use radiologia_core::db::Store;
use tokio::net::TcpListener;
use uuid::Uuid;

fn ruta_datos() -> PathBuf {
    if let Ok(v) = std::env::var("AN_RADIOLOGIA_DATOS") {
        if !v.trim().is_empty() {
            return PathBuf::from(v);
        }
    }
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local").join("share")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("AnRadiologia")
}

fn abrir_navegador(url: &str) {
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(url).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos", unix)))]
    {
        let _ = url;
    }
}

#[cfg(target_os = "windows")]
fn iniciar_bandeja(
    url: String,
    salir: tokio::sync::oneshot::Sender<()>,
) -> Option<std::thread::JoinHandle<()>> {
    use std::time::Duration;
    use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{Icon, TrayIconBuilder};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, PeekMessageW, TranslateMessage, MSG, PM_REMOVE,
    };

    Some(std::thread::spawn(move || {
        let abrir = MenuItem::with_id("abrir", "Abrir An Radiología", true, None);
        let separador = PredefinedMenuItem::separator();
        let salir_item = MenuItem::with_id("salir", "Salir", true, None);
        let menu = Menu::new();
        if menu
            .append_items(&[&abrir, &separador, &salir_item])
            .is_err()
        {
            return;
        }
        // Icono sencillo 32x32: cuadrado redondeado azul con una «R» blanca dibujada por píxeles.
        let (w, h) = (32u32, 32u32);
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        let mut poner = |x: i32, y: i32, c: [u8; 4]| {
            if x >= 0 && y >= 0 && x < w as i32 && y < h as i32 {
                let i = ((y as u32 * w + x as u32) * 4) as usize;
                rgba[i..i + 4].copy_from_slice(&c);
            }
        };
        for y in 0..32 {
            for x in 0..32 {
                let borde = x < 3 || y < 3 || x > 28 || y > 28;
                if borde {
                    continue;
                }
                poner(x, y, [0x15, 0x60, 0x82, 0xFF]);
            }
        }
        let blanco = [0xFF, 0xFF, 0xFF, 0xFF];
        for y in 8..24 {
            for x in 10..13 {
                poner(x, y, blanco);
            }
            for x in 10..19 {
                if y < 16 {
                    poner(x, y, blanco);
                }
            }
            for x in 18..20 {
                if y < 16 {
                    poner(x, y, blanco);
                }
            }
            for x in 10..21 {
                if y == 15 || y == 16 {
                    poner(x, y, blanco);
                }
            }
            for (x, yy) in [(17, y), (18, y), (19, y)] {
                if y > 15 && yy <= 23 {
                    poner(x, yy, blanco);
                }
            }
        }
        let Ok(icono) = Icon::from_rgba(rgba, w, h) else {
            return;
        };
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("An Radiología")
            .with_icon(icono)
            .build();
        let Ok(_tray) = tray else {
            return;
        };
        let receptor = MenuEvent::receiver();
        let mut msg: MSG = unsafe { std::mem::zeroed() };
        loop {
            unsafe {
                while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            while let Ok(ev) = receptor.try_recv() {
                if ev.id == *abrir.id() {
                    abrir_navegador(&url);
                } else if ev.id == *salir_item.id() {
                    let _ = salir.send(());
                    return;
                }
            }
            std::thread::sleep(Duration::from_millis(40));
        }
    }))
}

#[tokio::main]
async fn main() {
    let mut puerto: u16 = 0;
    let mut navegar = true;
    let mut token_fijo: Option<String> = None;
    let mut bandeja = true;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--puerto" => puerto = args.next().and_then(|x| x.parse().ok()).unwrap_or(0),
            "--sin-navegador" => navegar = false,
            "--sin-bandeja" => bandeja = false,
            "--token" => token_fijo = args.next(),
            "--version" => {
                println!("AnRadiologia {}", env!("CARGO_PKG_VERSION"));
                return;
            }
            "--ayuda" | "--help" | "-h" => {
                println!("AnRadiologia — uso: AnRadiologia.exe [--puerto 0] [--sin-navegador]\nDatos: %LOCALAPPDATA%\\AnRadiologia (o AN_RADIOLOGIA_DATOS)");
                return;
            }
            _ => {}
        }
    }
    let dir = ruta_datos();
    if let Err(e) = std::fs::create_dir_all(&dir) {
        eprintln!(
            "No se pudo crear la carpeta de datos {}: {e}",
            dir.display()
        );
        return;
    }
    let _guard = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .with_writer(tracing_appender::rolling::never(&dir, "radiologia.log"))
        .try_init();
    let store = match Store::abrir(&dir.join("radiologia.db")) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("No se pudo abrir la base de datos: {e}");
            tracing::error!("No se pudo abrir la base de datos: {e}");
            return;
        }
    };
    let token = token_fijo
        .unwrap_or_else(|| format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple()));
    let state = Arc::new(AppState {
        store,
        token: token.clone(),
        ruta_datos: dir.clone(),
    });
    let app = crear_router(state);
    let listener = match TcpListener::bind(("127.0.0.1", puerto)).await {
        Ok(l) => l,
        Err(e) => {
            eprintln!("No se pudo abrir el puerto local: {e}");
            return;
        }
    };
    let addr: SocketAddr = listener.local_addr().expect("dirección local");
    let url = format!("http://127.0.0.1:{}/?token={}", addr.port(), token);
    println!("AnRadiologia escuchando en {}", addr);
    println!("ABRIR: {url}");
    tracing::info!(
        "AnRadiologia en http://127.0.0.1:{} (datos en {})",
        addr.port(),
        dir.display()
    );
    if navegar {
        abrir_navegador(&url);
    }
    #[cfg(target_os = "windows")]
    let mut rx: Option<tokio::sync::oneshot::Receiver<()>> = None;
    #[cfg(target_os = "windows")]
    if bandeja {
        let (tx, r) = tokio::sync::oneshot::channel();
        let _hilo = iniciar_bandeja(url.clone(), tx);
        rx = Some(r);
    }
    let apagado = async move {
        #[cfg(target_os = "windows")]
        if let Some(mut r) = rx {
            tokio::select! {
                _ = tokio::signal::ctrl_c() => {},
                _ = &mut r => {},
            }
        } else {
            let _ = tokio::signal::ctrl_c().await;
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = tokio::signal::ctrl_c().await;
            let _ = bandeja;
        }
        tracing::info!("Cerrando AnRadiologia");
        tokio::time::sleep(Duration::from_millis(80)).await;
    };
    if let Err(e) = axum::serve(listener, app)
        .with_graceful_shutdown(apagado)
        .await
    {
        eprintln!("El servidor local se detuvo: {e}");
        tracing::error!("El servidor local se detuvo: {e}");
    }
}
