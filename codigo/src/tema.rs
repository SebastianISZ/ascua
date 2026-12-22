//! Paleta de Ascua (variante 4 del logotipo: crema, naranja brasa y carbon) en modo claro y oscuro.
//! El modo sigue al de Windows (AppsUseLightTheme), que se vuelve a leer en cada tic, salvo que el usuario fije uno. Colores 0xRRGGBB.
//! Contrastes AA: texto sobre fondo 15:1 (claro) y 15:1 (oscuro); NARANJA solo para rellenos, NARANJA_TXT para texto.
#![allow(non_snake_case)]

use crate::lienzo::{rgb, Color};
use crate::win::*;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicU8, Ordering};
use std::sync::Mutex;

static OSC: AtomicBool = AtomicBool::new(false);
// La barra de tareas es de Windows: su texto sigue al modo del sistema, no al tema que se elija para Ascua.
static OSC_BARRA: AtomicBool = AtomicBool::new(false);
static ELEGIDO: AtomicU8 = AtomicU8::new(crate::config::TEMA_WINDOWS);
// Tono del fondo de pantalla: matiz (grados) y saturacion como bits de f32; TONO_ON false = sin tinte.
static TONO_ON: AtomicBool = AtomicBool::new(false);
static TONO_H: AtomicU32 = AtomicU32::new(0);
static TONO_S: AtomicU32 = AtomicU32::new(0);
static PROXIMA: AtomicU64 = AtomicU64::new(0);
static HUELLA: Mutex<String> = Mutex::new(String::new());

/// Fija el tema de Ascua (config: sincronizado, claro u oscuro). Se aplica en la siguiente llamada a `refrescar`.
pub fn elegir(t: u8) {
    ELEGIDO.store(t, Ordering::Relaxed);
}

fn decidir(elegido: u8, windows_oscuro: bool) -> bool {
    match elegido {
        crate::config::TEMA_CLARO => false,
        crate::config::TEMA_OSCURO => true,
        _ => windows_oscuro,
    }
}

/// true si Windows tiene en modo oscuro lo que indica `valor`. Sin dato o con error: claro.
fn windows_oscuro(valor: &str) -> bool {
    let mut v: u32 = 1;
    let mut tam: u32 = 4;
    let sub = w("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
    let val = w(valor);
    let r = unsafe { RegGetValueW(0x8000_0001, sub.as_ptr(), val.as_ptr(), 0x10, std::ptr::null_mut(), &mut v as *mut u32 as *mut std::ffi::c_void, &mut tam) };
    r == 0 && v == 0
}

/// true si Ascua se dibuja en oscuro.
pub fn oscuro() -> bool {
    OSC.load(Ordering::Relaxed)
}

/// Vuelve a leer el modo de Windows. Devuelve true si cambio el aspecto de Ascua.
pub fn refrescar() -> bool {
    OSC_BARRA.store(windows_oscuro("SystemUsesLightTheme"), Ordering::Relaxed);
    let nuevo = decidir(ELEGIDO.load(Ordering::Relaxed), windows_oscuro("AppsUseLightTheme"));
    let mut cambio = OSC.swap(nuevo, Ordering::Relaxed) != nuevo;
    // El fondo de pantalla se revisa como mucho cada 8 s y solo se vuelve a leer si cambio el archivo.
    let ahora = unsafe { GetTickCount64() };
    if ahora >= PROXIMA.load(Ordering::Relaxed) {
        PROXIMA.store(ahora + 8000, Ordering::Relaxed);
        cambio |= leer_fondo();
    }
    cambio
}

/// Color base de la barra de tareas: el tono elegido con la luminosidad de una superficie oscura o clara, o la superficie neutra.
pub fn color_barra() -> (u32, u32, u32) {
    let oscuro = OSC_BARRA.load(Ordering::Relaxed);
    let (r, g, b) = if TONO_ON.load(Ordering::Relaxed) {
        let h = f32::from_bits(TONO_H.load(Ordering::Relaxed)) as f64;
        let s = (f32::from_bits(TONO_S.load(Ordering::Relaxed)) as f64).clamp(0.25, 0.6);
        de_hsl(h, s, if oscuro { 0.14 } else { 0.88 })
    } else if oscuro {
        (24.0 / 255.0, 20.0 / 255.0, 17.0 / 255.0)
    } else {
        (1.0, 244.0 / 255.0, 228.0 / 255.0)
    };
    let c = |x: f64| ((x * 255.0).round() as u32).min(255);
    (c(r), c(g), c(b))
}

/// true si la barra de tareas de Windows esta en modo oscuro.
pub fn barra_oscura() -> bool {
    OSC_BARRA.load(Ordering::Relaxed)
}

/// Obliga a releer el tono en la proxima llamada a `refrescar` (tras cambiarlo en la ventana de gestion).
pub fn releer() {
    PROXIMA.store(0, Ordering::Relaxed);
    HUELLA.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

/// true si Wallpaper Engine esta abierto: Windows sigue informando de una imagen fija que no es la que se ve.
fn motor_de_fondos() -> bool {
    unsafe {
        let snap = CreateToolhelp32Snapshot(2, 0); // TH32CS_SNAPPROCESS
        if snap.is_null() || snap as isize == -1 {
            return false;
        }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut hallado = false;
        let mut ok = Process32FirstW(snap, &mut e);
        while ok != 0 {
            let n = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(0);
            let nombre = String::from_utf16_lossy(&e.szExeFile[..n]).to_lowercase();
            if nombre == "wallpaper32.exe" || nombre == "wallpaper64.exe" {
                hallado = true;
                break;
            }
            ok = Process32NextW(snap, &mut e);
        }
        CloseHandle(snap);
        hallado
    }
}

/// Tono de la interfaz: el que indique el usuario (`tono=` en ascua.cfg, color o imagen), si no el fondo de pantalla de
/// Windows (muestra de 12 x 12 puntos con GDI+). Con Wallpaper Engine abierto y sin tono indicado no se tine nada.
/// Todo es local: no se guarda ni se envia nada.
fn leer_fondo() -> bool {
    let manual = crate::config::tono();
    if manual.as_deref() == Some("none") {
        return poner_tono(None);
    }
    if let Some(m) = &manual {
        let h = m.trim_start_matches('#');
        if h.len() == 6 {
            if let Ok(v) = u32::from_str_radix(h, 16) {
                let (mt, st, _) = a_hsl(((v >> 16) & 255) as f64 / 255.0, ((v >> 8) & 255) as f64 / 255.0, (v & 255) as f64 / 255.0);
                HUELLA.lock().unwrap_or_else(|e| e.into_inner()).clear(); // al volver a una imagen hay que releerla
                return poner_tono(Some((mt, st.max(0.25))));
            }
        }
    }
    let ruta = match manual {
        Some(m) => m,
        None => {
            if motor_de_fondos() {
                let mut hu = HUELLA.lock().unwrap_or_else(|e| e.into_inner());
                if *hu != "motor" {
                    *hu = "motor".to_string();
                    drop(hu);
                    return poner_tono(None);
                }
                return false;
            }
            unsafe {
                let mut buf = [0u16; 520];
                if SystemParametersInfoW(0x73, 520, buf.as_mut_ptr() as *mut std::ffi::c_void, 0) == 0 {
                    return false;
                }
                let n = buf.iter().position(|c| *c == 0).unwrap_or(0);
                if n == 0 {
                    HUELLA.lock().unwrap_or_else(|e| e.into_inner()).clear(); // fondo liso: la misma imagen puede volver
                    return poner_tono(None);
                }
                String::from_utf16_lossy(&buf[..n])
            }
        }
    };
    let mod_ms = std::fs::metadata(&ruta).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis());
    let huella = format!("{ruta}|{mod_ms}");
    {
        let mut h = HUELLA.lock().unwrap_or_else(|e| e.into_inner());
        if *h == huella {
            return false;
        }
        *h = huella;
    }
    poner_tono(muestrear_imagen(&ruta))
}

fn muestrear_imagen(ruta: &str) -> Option<(f64, f64)> {
    unsafe {
        let w: Vec<u16> = ruta.encode_utf16().chain(std::iter::once(0)).collect();
        let mut token = 0usize;
        let entrada = GdiplusStartupInput { version: 1, callback: 0, sin_hilo: 0, sin_codecs: 0 };
        if GdiplusStartup(&mut token, &entrada, std::ptr::null_mut()) != 0 {
            return None;
        }
        let mut tono = None;
        let mut bmp: *mut std::ffi::c_void = std::ptr::null_mut();
        if GdipCreateBitmapFromFile(w.as_ptr(), &mut bmp) == 0 && !bmp.is_null() {
            let (mut ancho, mut alto) = (0u32, 0u32);
            GdipGetImageWidth(bmp, &mut ancho);
            GdipGetImageHeight(bmp, &mut alto);
            if ancho > 0 && alto > 0 {
                let (mut sr, mut sg, mut sb, mut k) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
                for j in 0..12u32 {
                    for i in 0..12u32 {
                        let mut argb = 0u32;
                        if GdipBitmapGetPixel(bmp, ((i * 2 + 1) * ancho / 24) as i32, ((j * 2 + 1) * alto / 24) as i32, &mut argb) == 0 {
                            sr += ((argb >> 16) & 255) as f64;
                            sg += ((argb >> 8) & 255) as f64;
                            sb += (argb & 255) as f64;
                            k += 1.0;
                        }
                    }
                }
                if k > 0.0 {
                    let (h, s, _) = a_hsl(sr / k / 255.0, sg / k / 255.0, sb / k / 255.0);
                    if s >= 0.08 {
                        tono = Some((h, s)); // imagen casi gris: sin tinte
                    }
                }
            }
            GdipDisposeImage(bmp);
        }
        GdiplusShutdown(token);
        tono
    }
}
fn poner_tono(t: Option<(f64, f64)>) -> bool {
    let (on, h, s) = match t {
        Some((h, s)) => (true, h as f32, s as f32),
        None => (false, 0.0, 0.0),
    };
    let antes = (TONO_ON.load(Ordering::Relaxed), TONO_H.load(Ordering::Relaxed), TONO_S.load(Ordering::Relaxed));
    TONO_ON.store(on, Ordering::Relaxed);
    TONO_H.store(h.to_bits(), Ordering::Relaxed);
    TONO_S.store(s.to_bits(), Ordering::Relaxed);
    antes != (on, h.to_bits(), s.to_bits())
}

fn a_hsl(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    let l = (mx + mn) / 2.0;
    if mx == mn {
        return (0.0, 0.0, l);
    }
    let d = mx - mn;
    let s = if l > 0.5 { d / (2.0 - mx - mn) } else { d / (mx + mn) };
    let h = if mx == r { (g - b) / d + if g < b { 6.0 } else { 0.0 } } else if mx == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
    (h * 60.0, s, l)
}

fn de_hsl(h: f64, s: f64, l: f64) -> (f64, f64, f64) {
    let q = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
    let p = 2.0 * l - q;
    let f = |t: f64| {
        let t = t.rem_euclid(1.0);
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    (f(h / 360.0 + 1.0 / 3.0), f(h / 360.0), f(h / 360.0 - 1.0 / 3.0))
}

/// Mezcla un 20 % del tono del fondo de pantalla (mismo matiz, luminosidad de la superficie) en una superficie.
fn tinte(base: Color) -> Color {
    if !TONO_ON.load(Ordering::Relaxed) {
        return base;
    }
    let h = f32::from_bits(TONO_H.load(Ordering::Relaxed)) as f64;
    let s = (f32::from_bits(TONO_S.load(Ordering::Relaxed)) as f64).clamp(0.25, 0.6);
    let (r, g, b) = (((base >> 16) & 255) as f64 / 255.0, ((base >> 8) & 255) as f64 / 255.0, (base & 255) as f64 / 255.0);
    let (_, _, l) = a_hsl(r, g, b);
    let (tr, tg, tb) = de_hsl(h, s, l);
    let m = |x: f64, y: f64| (((x * 0.8 + y * 0.2) * 255.0).round() as u32).min(255);
    (m(r, tr) << 16) | (m(g, tg) << 8) | m(b, tb)
}

fn c(claro: Color, osc: Color) -> Color {
    if oscuro() {
        osc
    } else {
        claro
    }
}

/// Acota la luz de lo que se ve detras del vidrio (en oscuro no pasa de un tope, en claro no baja de otro) conservando su
/// color: asi el vidrio puede ser mucho mas transparente sin que el texto deje de leerse. La luz se mide como la percibe el
/// ojo: un rojo puro ilumina bastante mas de lo que dicen sus numeros.
pub fn templar(f: [f32; 3]) -> [f32; 3] {
    let l = 255.0 * (0.2126 * (f[0] / 255.0).powf(2.2) + 0.7152 * (f[1] / 255.0).powf(2.2) + 0.0722 * (f[2] / 255.0).powf(2.2)).powf(1.0 / 2.2);
    if oscuro() {
        let k = if l > 84.0 { 84.0 / l } else { 1.0 };
        f.map(|v| v * k)
    } else {
        let k = if l < 214.0 { (214.0 - l) / (255.0 - l) } else { 0.0 };
        f.map(|v| v + (255.0 - v) * k)
    }
}

pub const NARANJA: Color = rgb(242, 107, 29);
pub const AMBAR: Color = rgb(217, 119, 6);
pub const BLANCO: Color = rgb(255, 255, 255);
pub const CARBON_FIJO: Color = rgb(29, 24, 20);
pub const OSCURO: Color = CARBON_FIJO;

pub fn FONDO() -> Color {
    tinte(c(rgb(255, 244, 228), rgb(24, 20, 17)))
}
pub fn LATERAL() -> Color {
    tinte(c(rgb(251, 233, 208), rgb(18, 15, 13)))
}
pub fn TARJ() -> Color {
    tinte(c(rgb(255, 251, 243), rgb(34, 29, 25)))
}
pub fn BORDE() -> Color {
    tinte(c(rgb(226, 208, 184), rgb(70, 60, 51)))
}
pub fn PISTA() -> Color {
    tinte(c(rgb(236, 224, 205), rgb(58, 50, 43)))
}
pub fn TRAZO() -> Color {
    c(rgb(154, 138, 120), rgb(104, 93, 82))
}
/// Tinta: carbon en claro, crema en oscuro (superposiciones, anillo de foco).
pub fn CARBON() -> Color {
    c(rgb(29, 24, 20), rgb(255, 244, 228))
}
pub fn TEXTO() -> Color {
    c(rgb(29, 24, 20), rgb(255, 244, 228))
}
pub fn SEC() -> Color {
    c(rgb(94, 81, 68), rgb(205, 191, 172))
}
pub fn TENUE() -> Color {
    c(rgb(112, 98, 83), rgb(163, 149, 131))
}
pub fn NARANJA_TXT() -> Color {
    c(rgb(184, 74, 14), rgb(255, 140, 80))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_tema_elegido_manda_sobre_windows() {
        use crate::config::*;
        assert_eq!([false, true].map(|w| decidir(TEMA_WINDOWS, w)), [false, true]);
        assert_eq!([false, true].map(|w| decidir(TEMA_CLARO, w)), [false, false]);
        assert_eq!([false, true].map(|w| decidir(TEMA_OSCURO, w)), [true, true]);
    }

    fn contraste(a: Color, b: Color) -> f64 {
        let l = |c: Color| {
            let f = |v: u32| {
                let x = v as f64 / 255.0;
                if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
            };
            0.2126 * f((c >> 16) & 255) + 0.7152 * f((c >> 8) & 255) + 0.0722 * f(c & 255)
        };
        let (x, y) = (l(a), l(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    /// WCAG AA (4,5:1) de todos los textos sobre todas las superficies, en claro y oscuro y con cada tono del selector.
    #[test]
    fn los_textos_se_leen_en_los_dos_temas_y_con_todos_los_tonos() {
        let mut tonos = vec![None];
        for (_, hex) in crate::config::TONOS {
            let v = u32::from_str_radix(&hex[1..], 16).unwrap();
            let (h, s, _) = a_hsl(((v >> 16) & 255) as f64 / 255.0, ((v >> 8) & 255) as f64 / 255.0, (v & 255) as f64 / 255.0);
            tonos.push(Some((h, s.max(0.25))));
        }
        for osc in [false, true] {
            OSC.store(osc, Ordering::Relaxed);
            for t in &tonos {
                poner_tono(*t);
                let naranja = contraste(NARANJA_TXT(), TARJ());
                assert!(naranja >= 4.5, "naranja sobre tarjeta, oscuro {osc}, tono {t:?}: {naranja:.2}");
                for (n, f) in [("fondo", FONDO()), ("lateral", LATERAL()), ("tarjeta", TARJ())] {
                    for (m, x) in [("texto", TEXTO()), ("secundario", SEC()), ("tenue", TENUE())] {
                        let k = contraste(x, f);
                        assert!(k >= 4.5, "{m} sobre {n}, oscuro {osc}, tono {t:?}: {k:.2}");
                    }
                }
                // Mezclador translucido: se lee aunque detras haya una ventana blanca o negra.
                // Desplegable y gestion llevan ademas texto tenue y una capa de tarjeta o de barra lateral.
                for (a, textos) in [(crate::mezclador::CRISTAL, vec![("texto", TEXTO()), ("secundario", SEC())]), (crate::gestion::VIDRIO, vec![("texto", TEXTO()), ("secundario", SEC()), ("tenue", TENUE())])] {
                let mezcla = |f: Color, d: [f32; 3]| (0..3).fold(0, |s, i| s << 8 | (((f >> (16 - 8 * i)) & 255) as f64 * a + d[i as usize] as f64 * (1.0 - a)).round() as u32);
                // Las ocho esquinas del cubo de color: negro, blanco y los seis colores puros.
                // Y el punto medio de cada pareja: entre dos celdas de la foto el color se interpola ya templado.
                let esquina = |k: u32| templar([0, 1, 2].map(|i| (k >> i & 1) as f32 * 255.0));
                let medios = (0..64u32).map(|k| (esquina(k >> 3), esquina(k & 7))).map(|(p, q)| [0, 1, 2].map(|i| (p[i] + q[i]) / 2.0));
                for (d, f) in medios.flat_map(|d| [FONDO(), TARJ()].map(|f| (d, f))) {
                    for (m, x) in &textos {
                        let k = contraste(*x, mezcla(f, d));
                        assert!(k >= 4.5, "{m} sobre cristal al {a}, detras {d:?}, oscuro {osc}, tono {t:?}: {k:.2}");
                    }
                }
                }
            }
        }
        poner_tono(None);
        OSC.store(false, Ordering::Relaxed);
    }
}
