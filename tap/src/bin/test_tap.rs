//! Cargador de prueba TAP: aplica o restaura estilos XAML en StartMenuExperienceHost / SearchHost
//! midiendo latencia real y verificando estabilidad del proceso.

#[path = "../com.rs"]
mod com;

use com::*;
use std::ffi::c_void;

type Hwnd = *mut c_void;
type FnInitXaml = unsafe extern "system" fn(*const u16, u32, *const u16, *const u16, Guid, *const u16) -> HResult;

#[link(name = "user32")]
extern "system" {
    fn FindWindowW(clase: *const u16, titulo: *const u16) -> Hwnd;
    fn GetWindowThreadProcessId(hwnd: Hwnd, pid: *mut u32) -> u32;
}

#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryW(nombre: *const u16) -> *mut c_void;
    fn GetProcAddress(modulo: *mut c_void, nombre: *const u8) -> *const c_void;
    fn FreeLibrary(modulo: *mut c_void) -> i32;
}

fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn pid_explorer() -> Option<u32> {
    unsafe {
        let h = FindWindowW(w("Shell_TrayWnd").as_ptr(), std::ptr::null());
        if h.is_null() {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, &mut pid);
        (pid != 0).then_some(pid)
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let es_custom = args.len() >= 3 && args[1] == "--pid";
    let pid_antes = if es_custom {
        args[2].parse::<u32>().expect("PID invalido")
    } else {
        pid_explorer().unwrap_or_else(|| {
            eprintln!("No se encontro Shell_TrayWnd (explorer.exe).");
            std::process::exit(1);
        })
    };
    let modo = args.get(3).map(|s| s.as_str()).unwrap_or("leer");
    let exe = std::env::current_exe().expect("current_exe");
    let dll_src = exe.parent().expect("parent").join("ascua_tap.dll");
    if !dll_src.exists() {
        eprintln!("No existe {}", dll_src.display());
        std::process::exit(1);
    }

    // Reutilizamos una sola copia fija en %TEMP%\ascua_tap_live.dll si existe y coincide en tamano,
    // o creamos una copia limpia si cambio el binario.
    let dll = std::env::temp_dir().join(format!("ascua_tap_{}.dll", std::process::id()));
    std::fs::copy(&dll_src, &dll).expect("copiar ascua_tap.dll a TEMP");
    let log = std::env::temp_dir().join("ascua-tap.log");
    let cmd = std::path::PathBuf::from(format!("{}.cmd", dll.display()));
    let _ = std::fs::write(&log, "");
    let _ = std::fs::write(&cmd, modo);
    if es_custom {
        let _ = std::process::Command::new("icacls").args([dll.to_string_lossy().as_ref(), "/grant", "*S-1-15-2-1:(RX)"]).output();
        let _ = std::process::Command::new("icacls").args([log.to_string_lossy().as_ref(), "/grant", "*S-1-15-2-1:(M)"]).output();
        let _ = std::process::Command::new("icacls").args([cmd.to_string_lossy().as_ref(), "/grant", "*S-1-15-2-1:(R)"]).output();
    }

    println!("Objetivo: PID={pid_antes} (modo={modo})");
    let t0 = std::time::Instant::now();

    unsafe {
        let xaml = LoadLibraryW(w("C:\\Windows\\System32\\Windows.UI.Xaml.dll").as_ptr());
        if xaml.is_null() {
            eprintln!("No se pudo cargar Windows.UI.Xaml.dll");
            std::process::exit(1);
        }
        let ptr = GetProcAddress(xaml, b"InitializeXamlDiagnosticsEx\0".as_ptr());
        if ptr.is_null() {
            FreeLibrary(xaml);
            eprintln!("InitializeXamlDiagnosticsEx no encontrada");
            std::process::exit(1);
        }
        let init: FnInitXaml = std::mem::transmute(ptr);
        let dll_w = w(&dll.to_string_lossy());

        let mut ok_ep = None;
        for i in 1..=8u32 {
            let ep = format!("VisualDiagConnection{i}");
            let ep_w = w(&ep);
            let hr = init(ep_w.as_ptr(), pid_antes, std::ptr::null(), dll_w.as_ptr(), CLSID_ASCUA_TAP, std::ptr::null());
            if hr >= 0 {
                println!("  {ep} -> hr=0x{:08X} ({} ms)", hr as u32, t0.elapsed().as_millis());
                ok_ep = Some(ep);
                break;
            }
        }
        FreeLibrary(xaml);

        if ok_ep.is_none() {
            eprintln!("No se logro conectar a ningun VisualDiagConnection1..8.");
            let _ = std::fs::remove_file(&cmd);
            std::process::exit(2);
        }
    }

    std::thread::sleep(std::time::Duration::from_millis(320));
    let _ = std::fs::remove_file(&cmd);
    if !es_custom {
        let pid_despues = pid_explorer();
        println!("PID explorer.exe tras 320ms: {:?} (igual={})", pid_despues, pid_despues == Some(pid_antes));
    }

    if let Ok(txt) = std::fs::read_to_string(&log) {
        let lineas: Vec<&str> = txt.lines().collect();
        if !lineas.is_empty() {
            println!("--- {} ({} lineas) ---", log.display(), lineas.len());
            for l in lineas.iter().take(40) {
                println!("{l}");
            }
        }
    }
}
