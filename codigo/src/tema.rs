//! Paleta de Ascua en modo claro y oscuro. El acento y el tinte de las superficies salen del fondo de pantalla; sin color que
//! tomar (o con «Sin tinte») son los del logotipo: crema, naranja brasa y carbon.
//! El modo sigue al de Windows (AppsUseLightTheme), que se vuelve a leer en cada tic, salvo que el usuario fije uno. Colores 0xRRGGBB.
//! Contrastes AA: texto sobre fondo 15:1 (claro) y 15:1 (oscuro); ACENTO solo para rellenos, ACENTO_TXT para texto.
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
/// Acento, acento segundo, texto y franja, primero en claro y luego en oscuro. Se calculan al cambiar el tono, no al dibujar.
static ACENTOS: [AtomicU32; 8] = [const { AtomicU32::new(0) }; 8];
const BRASA: [Color; 8] = [NARANJA, rgb(217, 119, 6), rgb(184, 74, 14), rgb(156, 61, 8), NARANJA, rgb(217, 119, 6), rgb(255, 140, 80), rgb(255, 227, 200)];
static PROXIMA: AtomicU64 = AtomicU64::new(0);
/// Las pruebas que cambian los colores y las que comparan dibujos van de una en una.
#[cfg(test)]
pub static TURNO: Mutex<()> = Mutex::new(());
static HUELLA: Mutex<String> = Mutex::new(String::new());
/// Fondo animado que habia la ultima vez que se miro.
static VISTO: Mutex<String> = Mutex::new(String::new());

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

/// Vuelve a leer el modo de Windows. Devuelve true si cambio el aspecto de Ascua o de la barra.
pub fn refrescar() -> bool {
    let barra_oscura = windows_oscuro("SystemUsesLightTheme");
    let mut cambio = OSC_BARRA.swap(barra_oscura, Ordering::Relaxed) != barra_oscura;
    let nuevo = decidir(ELEGIDO.load(Ordering::Relaxed), windows_oscuro("AppsUseLightTheme"));
    cambio |= OSC.swap(nuevo, Ordering::Relaxed) != nuevo;
    // El fondo de pantalla se revisa como mucho cada 8 s (o cada 45 s si no hay motor animado) y solo se relee si cambio.
    let ahora = unsafe { GetTickCount64() };
    if ahora >= PROXIMA.load(Ordering::Relaxed) {
        cambio |= leer_fondo();
        let intervalo = if HUELLA.lock().ok().is_some_and(|h| h.starts_with("motor")) { 8000 } else { 45_000 };
        PROXIMA.store(ahora + intervalo, Ordering::Relaxed);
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

/// true si un color RGB (0..255) tiene luminancia relativa oscura (< 0.5).
pub fn es_color_oscuro((r, g, b): (u32, u32, u32)) -> bool {
    (0.2126 * r as f64 + 0.7152 * g as f64 + 0.0722 * b as f64) / 255.0 < 0.5
}

/// Obliga a releer el tono en la proxima llamada a `refrescar` (tras cambiarlo en la ventana de gestion).
pub fn releer() {
    PROXIMA.store(0, Ordering::Relaxed);
    HUELLA.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

/// Si Wallpaper Engine esta abierto, devuelve la huella del fondo activo (`motor|<archivo>`) o `motor` si no se puede leer
/// su configuracion. Asi cada fondo animado fija su primer color y solo se relee al cambiar de fondo o al llamar a `releer()`.
fn motor_de_fondos() -> Option<String> {
    let pid = pid_motor_de_fondos()?;
    let id = ruta_proceso(pid)
        .and_then(|exe| std::path::Path::new(&exe).parent().map(|d| d.join("config.json")))
        .and_then(|cfg| leer_fondo_wallpaper_engine(&cfg));
    Some(match id {
        Some(f) => format!("motor|{f}"),
        None => "motor".into(),
    })
}

fn pid_motor_de_fondos() -> Option<u32> {
    unsafe {
        let snap = CreateToolhelp32Snapshot(2, 0); // TH32CS_SNAPPROCESS
        if snap.is_null() || snap as isize == -1 {
            return None;
        }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut pid = None;
        let mut ok = Process32FirstW(snap, &mut e);
        while ok != 0 {
            let n = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(0);
            let nombre = String::from_utf16_lossy(&e.szExeFile[..n]).to_lowercase();
            if nombre == "wallpaper32.exe" || nombre == "wallpaper64.exe" {
                pid = Some(e.th32ProcessID);
                break;
            }
            ok = Process32NextW(snap, &mut e);
        }
        CloseHandle(snap);
        pid
    }
}

fn ruta_proceso(pid: u32) -> Option<String> {
    unsafe {
        let h = OpenProcess(0x1000, 0, pid); // PROCESS_QUERY_LIMITED_INFORMATION
        if h.is_null() {
            return None;
        }
        let mut buf = [0u16; 1024];
        let mut tam = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut tam);
        CloseHandle(h);
        (ok != 0 && tam > 0).then(|| String::from_utf16_lossy(&buf[..tam as usize]))
    }
}

/// Lee el fondo activo de `config.json` de Wallpaper Engine (solo lectura, con tope de tamano).
fn leer_fondo_wallpaper_engine(ruta: &std::path::Path) -> Option<String> {
    const MAX_JSON: u64 = 512 * 1024;
    if std::fs::metadata(ruta).ok()?.len() > MAX_JSON {
        return None;
    }
    let texto = std::fs::read_to_string(ruta).ok()?;
    extraer_fondo_motor(&texto)
}

/// Saca la primera ruta `"file"` dentro del bloque `"selectedwallpapers"` sin dependencias externas.
fn extraer_fondo_motor(json: &str) -> Option<String> {
    let (_, resto) = json.split_once("\"selectedwallpapers\"")?;
    let inicio = resto.find('{')?;
    let bloque = &resto[inicio..];
    // Limite del objeto `selectedwallpapers` contando llaves para no leer claves fuera de el.
    let mut prof = 0usize;
    let mut fin = bloque.len();
    for (i, c) in bloque.char_indices() {
        match c {
            '{' => prof += 1,
            '}' => {
                prof = prof.saturating_sub(1);
                if prof == 0 {
                    fin = i + 1;
                    break;
                }
            }
            _ => {}
        }
    }
    let (_, despues_file) = bloque[..fin].split_once("\"file\"")?;
    let (_, despues_dos_puntos) = despues_file.split_once(':')?;
    let s = despues_dos_puntos.trim_start();
    let mut chars = s.chars();
    if chars.next()? != '"' {
        return None;
    }
    let mut out = String::new();
    while let Some(c) = chars.next() {
        if out.len() >= 512 {
            return None;
        }
        match c {
            '"' => return (!out.is_empty()).then_some(out),
            '\\' => match chars.next()? {
                '\\' => out.push('\\'),
                '"' => out.push('"'),
                '/' => out.push('/'),
                otro => out.push(otro),
            },
            otro if !otro.is_control() => out.push(otro),
            _ => return None,
        }
    }
    None
}

/// Tono de la interfaz: el que indique el usuario (`tono=` en ascua.cfg, color o imagen), si no el fondo de pantalla de
/// Windows. Con Wallpaper Engine abierto, fija el primer color que detecta del escritorio y no vuelve a cambiarlo salvo al releer.
/// De la imagen solo queda un color. Todo es local: no se guarda ni se envia nada.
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
            if let Some(huella) = motor_de_fondos() {
                // Con fondo animado se fija el primer color valido de cada fondo; si cambia de fondo o se llama a `releer()`, se vuelve a tomar.
                // Al cambiar de fondo, el motor apunta el nuevo antes de ensenarlo: se espera un turno o se fijaria el color del anterior.
                let antes = HUELLA.lock().unwrap_or_else(|e| e.into_inner()).clone();
                let mut visto = VISTO.lock().unwrap_or_else(|e| e.into_inner());
                if !debe_muestrear_motor(&antes, &visto, &huella) {
                    *visto = huella;
                    return false;
                }
                let archivo = crate::config::carpeta().join("colores.txt");
                let guardados = std::fs::read_to_string(&archivo).unwrap_or_default();
                // El primer color de cada fondo se guarda: reiniciar no lo cambia, aunque el video vaya por otra parte.
                let t = match guardado(&guardados, &huella) {
                    Some(t) => Some(t),
                    None => {
                        let Some(t) = (unsafe { muestrear_escritorio() }) else {
                            return false;
                        };
                        // Sin saber que fondo es (`motor` a secas) o sin color (aun cargando) no se guarda nada.
                        if let Some(t) = t.filter(|_| huella.starts_with("motor|")) {
                            // Si no se puede escribir, el color vale mientras Ascua siga abierta.
                            // Aparte y luego se renombra: un corte a medias no deja el archivo roto.
                            let tmp = archivo.with_extension("tmp");
                            let _ = std::fs::write(&tmp, anotar(&guardados, &huella, t)).and_then(|_| std::fs::rename(&tmp, &archivo));
                        }
                        t
                    }
                };
                *HUELLA.lock().unwrap_or_else(|e| e.into_inner()) = huella;
                return poner_tono(t);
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

/// Fondos cuyo color se recuerda; al pasar de ahi se olvida el mas antiguo.
const RECORDADOS: usize = 64;

/// El color guardado de `huella`. Cada linea: matiz, saturacion y fondo, separados por tabuladores; las rotas se ignoran.
fn guardado(texto: &str, huella: &str) -> Option<(f64, f64)> {
    texto.lines().find_map(|l| {
        let mut p = l.splitn(3, '\t');
        let (h, s): (f64, f64) = (p.next()?.parse().ok()?, p.next()?.parse().ok()?);
        (p.next()? == huella && (0.0..360.0).contains(&h) && (0.0..=1.0).contains(&s)).then_some((h, s))
    })
}

/// `texto` con el color de `huella` al final.
fn anotar(texto: &str, huella: &str, (h, s): (f64, f64)) -> String {
    let mut v: Vec<&str> = texto.lines().filter(|l| l.splitn(3, '\t').nth(2).is_some_and(|f| f != huella)).collect();
    v.drain(..v.len().saturating_sub(RECORDADOS - 1));
    let nueva = format!("{h}\t{s}\t{huella}");
    v.push(&nueva);
    v.join("\n") + "\n"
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
                let mut px = Vec::with_capacity(48 * 27);
                for (j, i) in (0..27u32).flat_map(|j| (0..48u32).map(move |i| (j, i))) {
                    let mut argb = 0u32;
                    if GdipBitmapGetPixel(bmp, ((i * 2 + 1) as u64 * ancho as u64 / 96) as i32, ((j * 2 + 1) as u64 * alto as u64 / 54) as i32, &mut argb) == 0 {
                        px.push(argb);
                    }
                }
                tono = dominante(&px);
            }
            GdipDisposeImage(bmp);
        }
        GdiplusShutdown(token);
        tono
    }
}

/// Color de lo que se ve en el escritorio, aunque este tapado. None si Windows no lo entrega (pantalla bloqueada, por ejemplo).
unsafe fn muestrear_escritorio() -> Option<Option<(f64, f64)>> {
    let h = FindWindowW(w("Progman").as_ptr(), std::ptr::null());
    let mut r = RECT::default();
    if h.is_null() || GetWindowRect(h, &mut r) == 0 {
        return None;
    }
    let (an, al) = (r.right - r.left, r.bottom - r.top);
    if !(64..=16_384).contains(&an) || !(64..=16_384).contains(&al) {
        return None;
    }
    let mut foto = crate::lienzo::Lienzo::nuevo(an, al, 1.0)?;
    if PrintWindow(h, foto.dc(), 2) == 0 {
        return None; // 2: PW_RENDERFULLCONTENT, tambien lo que dibuja la tarjeta grafica
    }
    GdiFlush();
    let px: Vec<u32> = (0..27).flat_map(|j| (0..48).map(move |i| (i, j))).flat_map(|(i, j)| foto.copiar(((i * 2 + 1) * an / 96) as f64, ((j * 2 + 1) * al / 54) as f64, 1.0, 1.0)).collect();
    px.iter().any(|p| p & 0xFF_FFFF != 0).then(|| dominante(&px))
}

/// Color medio desde el que un fondo deja de ser gris: un logotipo vivo sobre negro ocupa poco, pero es lo que se ve.
const MINIMO: f64 = 0.02;

/// El color que mas se nota: el matiz con mas peso, contando mas lo vivo que lo gris, lo negro o lo blanco. Un promedio
/// de toda la imagen daria casi siempre un marron o un gris que no esta en ella. None si la imagen no tiene color.
fn dominante(px: &[u32]) -> Option<(f64, f64)> {
    const CAJAS: usize = 24;
    let mut cajas = [[0.0f64; 4]; CAJAS]; // peso, seno, coseno y saturacion
    for p in px {
        let (h, s, l) = a_hsl(((p >> 16) & 255) as f64 / 255.0, ((p >> 8) & 255) as f64 / 255.0, (p & 255) as f64 / 255.0);
        let peso = s * (1.0 - (2.0 * l - 1.0).abs()); // la distancia entre el canal mayor y el menor
        let c = &mut cajas[(h / 360.0 * CAJAS as f64) as usize % CAJAS];
        let a = h.to_radians();
        for (v, x) in c.iter_mut().zip([1.0, a.sin(), a.cos(), s]) {
            *v += peso * x;
        }
    }
    if cajas.iter().map(|c| c[0]).sum::<f64>() < MINIMO * px.len().max(1) as f64 {
        return None;
    }
    let junto = |i: usize, k: usize| [CAJAS - 1, 0, 1].iter().map(|d| cajas[(i + d) % CAJAS][k]).sum::<f64>();
    let i = (0..CAJAS).max_by(|a, b| junto(*a, 0).total_cmp(&junto(*b, 0)))?;
    Some((junto(i, 1).atan2(junto(i, 2)).to_degrees().rem_euclid(360.0), (junto(i, 3) / junto(i, 0)).clamp(0.0, 1.0)))
}

fn tono_actual() -> Option<(f64, f64)> {
    TONO_ON.load(Ordering::Relaxed).then(|| (f32::from_bits(TONO_H.load(Ordering::Relaxed)) as f64, f32::from_bits(TONO_S.load(Ordering::Relaxed)) as f64))
}

/// `antes`: fondo cuyo color se fijo; `visto`: el de la ultima vez que se miro.
fn debe_muestrear_motor(antes: &str, visto: &str, ahora: &str) -> bool {
    antes != ahora && (!antes.starts_with("motor") || visto == ahora)
}

/// Luz de un color como la percibe el ojo, de 0 a 1 (la que usan las normas de contraste).
pub fn luz(c: Color) -> f64 {
    let f = |v: u32| {
        let x = (v & 255) as f64 / 255.0;
        if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * f(c >> 16) + 0.7152 * f(c >> 8) + 0.0722 * f(c)
}

/// El matiz y la saturacion pedidos con la luz `y`: asi un acento se lee igual de bien sea del color que sea.
fn con_luz(h: f64, s: f64, y: f64) -> Color {
    let color = |l: f64| {
        let (r, g, b) = de_hsl(h, s, l);
        [r, g, b].iter().fold(0, |t, v| t << 8 | ((v * 255.0).round() as u32).min(255))
    };
    let (mut a, mut b) = (0.0, 1.0);
    for _ in 0..12 {
        let m = (a + b) / 2.0;
        if luz(color(m)) < y { a = m } else { b = m }
    }
    color(b)
}

/// Los ocho acentos de un tono, cada uno con la luz del naranja de Ascua al que sustituye.
fn acentos(t: Option<(f64, f64)>) -> [Color; 8] {
    let Some((h, s)) = t else { return BRASA };
    let s = (s * 1.3).clamp(0.45, 0.85);
    // Un amarillo con la luz del naranja es un verde oliva: sobre oscuro se le deja brillar mas.
    let sol = (1.0 - (h - 58.0).abs() / 34.0).max(0.0);
    std::array::from_fn(|i| {
        let y = luz(BRASA[i]) + if i == 4 || i == 5 { 0.22 * sol } else { 0.0 };
        con_luz(if i % 4 == 1 { h + 14.0 } else { h }, s, y)
    })
}

fn acento(i: usize) -> Color {
    match ACENTOS[i + if oscuro() { 4 } else { 0 }].load(Ordering::Relaxed) {
        0 => BRASA[i + if oscuro() { 4 } else { 0 }],
        c => c,
    }
}

fn poner_tono(t: Option<(f64, f64)>) -> bool {
    ACENTOS.iter().zip(acentos(t)).for_each(|(a, c)| a.store(c, Ordering::Relaxed));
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

/// La superficie con el matiz del fondo de pantalla y su misma luz: apenas tenida en oscuro, algo mas en claro, donde el
/// color se nota menos.
fn tinte(base: Color) -> Color {
    let Some((h, s)) = tono_actual() else { return base };
    let y = luz(base);
    con_luz(h, s.clamp(0.25, 0.6) * if y < 0.2 { 0.4 } else { 0.9 }, y)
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
        let k = if l > 82.0 { 82.0 / l } else { 1.0 };
        f.map(|v| v * k)
    } else {
        let k = if l < 214.0 { (214.0 - l) / (255.0 - l) } else { 0.0 };
        f.map(|v| v + (255.0 - v) * k)
    }
}

/// Naranja de la marca: el logotipo y los avisos de carga no cambian con el fondo.
pub const NARANJA: Color = rgb(242, 107, 29);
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
/// Rellenos: botones, interruptores y lo elegido.
pub fn ACENTO() -> Color {
    acento(0)
}
/// Un matiz vecino, para degradados y brillos.
pub fn ACENTO_2() -> Color {
    acento(1)
}
pub fn ACENTO_TXT() -> Color {
    acento(2)
}
/// Microfono en uso y en silencio: siempre acompanados de un texto o de otra forma, no solo del color.
pub fn USO() -> Color {
    c(rgb(21, 110, 54), rgb(74, 222, 128))
}
pub fn MUDO() -> Color {
    c(rgb(176, 26, 26), rgb(250, 128, 128))
}
/// Franja sobre una barra del acento.
pub fn FRANJA() -> Color {
    acento(3)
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
        let (x, y) = (luz(a), luz(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    #[test]
    fn el_color_dominante_es_el_que_se_nota() {
        // El fondo real que lo descubrio: un logotipo magenta y naranja en medio de una pantalla negra.
        let mut px = vec![0xFF00_0000; 960];
        px.extend(vec![0xFFC0_20B0; 28]);
        px.extend(vec![0xFFE0_9040; 12]);
        let (h, _) = dominante(&px).unwrap();
        assert!((h - 306.0).abs() < 4.0, "{h}");
        let mut px = vec![0xFF20_2020; 700]; // casi todo gris oscuro
        px.extend(vec![0xFF2A_A8B8; 200]);
        px.extend(vec![0xFFC0_4030; 60]);
        let (h, s) = dominante(&px).unwrap();
        assert!((h - 187.0).abs() < 3.0 && s > 0.5, "{h} {s}");
        // Los rojos estan a los dos lados del 0: no se promedian a turquesa.
        let (h, _) = dominante(&[vec![0xFFE0_2030; 50], vec![0xFFE0_3020; 50]].concat()).unwrap();
        assert!(h < 10.0 || h > 350.0, "{h}");
        assert!(dominante(&[0xFF80_8080; 100]).is_none() && dominante(&[]).is_none() && dominante(&[0xFF00_0000; 9]).is_none());
    }

    #[test]
    fn el_fondo_animado_solo_muestrea_antes_de_fijarse_o_al_cambiar_de_fondo() {
        assert!(debe_muestrear_motor("", "", "motor|a.mp4"));
        assert!(debe_muestrear_motor("C:\\fondo.jpg|123", "", "motor|a.mp4"));
        assert!(!debe_muestrear_motor("motor|a.mp4", "motor|a.mp4", "motor|b.mp4"), "aun no se ve el nuevo");
        assert!(debe_muestrear_motor("motor|a.mp4", "motor|b.mp4", "motor|b.mp4"));
        assert!(!debe_muestrear_motor("motor|a.mp4", "motor|a.mp4", "motor|a.mp4"));
        assert!(!debe_muestrear_motor("motor", "motor", "motor"));
    }

    /// Lo que pidio el usuario: cada fondo animado se queda con su primer color, tambien al reiniciar.
    #[test]
    fn cada_fondo_recuerda_su_color() {
        let uno = anotar("", "motor|a.mp4", (210.0, 0.5));
        let dos = anotar(&uno, "motor|b.mp4", (30.25, 1.0));
        assert_eq!((guardado(&dos, "motor|a.mp4"), guardado(&dos, "motor|b.mp4"), guardado(&dos, "motor|c.mp4")), (Some((210.0, 0.5)), Some((30.25, 1.0)), None));
        assert_eq!(anotar(&dos, "motor|a.mp4", (1.0, 0.5)).lines().count(), 2, "no se repite");
        for roto in ["", "x\ty\tmotor|a.mp4", "400\t0.5\tmotor|a.mp4", "10\tNaN\tmotor|a.mp4", "10\t0.5"] {
            assert_eq!(guardado(roto, "motor|a.mp4"), None, "{roto:?}");
        }
        let muchos = (0..200).fold(String::new(), |t, i| anotar(&t, &format!("motor|{i}"), (1.0, 0.5)));
        assert_eq!((muchos.lines().count(), guardado(&muchos, "motor|199"), guardado(&muchos, "motor|0")), (RECORDADOS, Some((1.0, 0.5)), None));
    }

    #[test]
    fn extrae_el_fondo_activo_de_wallpaper_engine() {
        let j = r#"{"other":{"file":"malo.mp4"},"usuario":{"general":{"wallpaperconfig":{"selectedwallpapers":{"Monitor0":{"file":"C:/fondos/azul.mp4"}}}}}}"#;
        assert_eq!(extraer_fondo_motor(j).as_deref(), Some("C:/fondos/azul.mp4"));
        let sin = r#"{"selectedwallpapers":{},"after":{"file":"fuera.mp4"}}"#;
        assert_eq!(extraer_fondo_motor(sin), None);
        let esc = r#"{"selectedwallpapers":{"Monitor0":{"file":"C:\\fondos\\a\/b.mp4"}}}"#;
        assert_eq!(extraer_fondo_motor(esc).as_deref(), Some("C:\\fondos\\a/b.mp4"));
        assert_eq!(extraer_fondo_motor(""), None);
    }

    /// El color de ahora del escritorio, aunque este tapado: `cargo test --release -- --ignored --nocapture color_del_escritorio`
    #[test]
    #[ignore = "depende del fondo de pantalla"]
    fn color_del_escritorio() {
        let i = std::time::Instant::now();
        let t = unsafe { muestrear_escritorio() }.expect("escritorio");
        println!("{t:?} en {:.0} ms; acentos {:X?}", i.elapsed().as_secs_f64() * 1000.0, acentos(t));
    }

    /// WCAG AA (4,5:1) de todos los textos sobre todas las superficies, en claro y oscuro y con cada tono del selector.
    #[test]
    fn los_textos_se_leen_en_los_dos_temas_y_con_todos_los_tonos() {
        let _turno = TURNO.lock().unwrap_or_else(|e| e.into_inner());
        let mut tonos = vec![None];
        for (_, hex) in crate::config::TONOS {
            let v = u32::from_str_radix(&hex[1..], 16).unwrap();
            let (h, s, _) = a_hsl(((v >> 16) & 255) as f64 / 255.0, ((v >> 8) & 255) as f64 / 255.0, (v & 255) as f64 / 255.0);
            tonos.push(Some((h, s.max(0.25))));
        }
        // Y los que puede dar cualquier fondo de pantalla.
        tonos.extend((0..36).flat_map(|k| [0.05, 1.0].map(|s| Some((k as f64 * 10.0, s)))));
        for osc in [false, true] {
            OSC.store(osc, Ordering::Relaxed);
            for t in &tonos {
                poner_tono(*t);
                for (n, a, b) in [("texto de acento en tarjeta", ACENTO_TXT(), TARJ()), ("boton", CARBON_FIJO, ACENTO())] {
                    let k = contraste(a, b);
                    assert!(k >= 4.5, "{n}, oscuro {osc}, tono {t:?}: {k:.2}");
                }
                for (n, f) in [("fondo", FONDO()), ("lateral", LATERAL()), ("tarjeta", TARJ())] {
                    for (m, x) in [("texto", TEXTO()), ("secundario", SEC()), ("tenue", TENUE()), ("en uso", USO()), ("en silencio", MUDO())] {
                        let k = contraste(x, f);
                        assert!(k >= 4.5, "{m} sobre {n}, oscuro {osc}, tono {t:?}: {k:.2}");
                    }
                }
                // Mezclador translucido: se lee aunque detras haya una ventana blanca o negra.
                // Desplegable y gestion llevan ademas texto tenue y una capa de tarjeta o de barra lateral.
                for (a, textos) in [(crate::mezclador::CRISTAL, vec![("texto", TEXTO()), ("secundario", SEC()), ("en silencio", MUDO())]), (crate::gestion::VIDRIO, vec![("texto", TEXTO()), ("secundario", SEC()), ("tenue", TENUE())])] {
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
