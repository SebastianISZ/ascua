//! Forma y espacio de la barra de tareas principal, sin inyectar codigo en el Explorador:
//! - recorte de la ventana (`SetWindowRgn`): bloques redondeados, y la parte que asoma cuando esta oculta;
//! - area de trabajo: con la barra oculta, su franja se cede a las ventanas maximizadas.
//! Todo es reversible: `restaurar` devuelve lo que trae Windows, y `recuperar` limpia lo que dejara un cierre forzado.

use crate::win::*;
use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, Ordering};

const AIRE: f64 = 4.0; // arriba y abajo de los bloques
pub const RADIO: f64 = 10.0;

static RECORTADA: AtomicBool = AtomicBool::new(false);
static CEDIDA: AtomicBool = AtomicBool::new(false);

unsafe fn ventana() -> Option<(HWND, RECT)> {
    let h = FindWindowW(w("Shell_TrayWnd").as_ptr(), std::ptr::null());
    let mut r = RECT::default();
    (!h.is_null() && GetWindowRect(h, &mut r) != 0).then_some((h, r))
}

/// La barra principal, solo si esta horizontal y entera en pantalla (no la esta escondiendo Windows).
pub unsafe fn barra() -> Option<(HWND, RECT)> {
    ventana().filter(|(_, r)| r.right - r.left > r.bottom - r.top && r.top >= 0 && r.bottom <= GetSystemMetrics(1))
}

/// Aplica una region solo si la ventana no la tiene ya (el Explorador puede quitarla). Toma posesion de `r`.
unsafe fn poner(h: HWND, r: HGDIOBJ) {
    let actual = CreateRectRgn(0, 0, 0, 0);
    let igual = GetWindowRgn(h, actual) != 0 && EqualRgn(actual, r) != 0;
    DeleteObject(actual);
    if igual || SetWindowRgn(h, r, 1) == 0 {
        DeleteObject(r); // si se aplico, la region ya es de Windows
    }
}

/// Filas (inicial, final) y diametro de las esquinas de los bloques en el estilo `modo`, en una barra de `alto` px.
/// En Pestanas el bloque sobresale por el lado de la pantalla, asi solo se redondea el de dentro.
fn caja(modo: u8, alto: i32, s: f64, arriba: bool) -> (i32, i32, i32) {
    let px = |v: f64| (v * s).round() as i32;
    let (y0, y1, d) = (px(AIRE), alto - px(AIRE), px(2.0 * RADIO));
    match (modo, arriba) {
        (crate::barra::PILDORAS, _) => (y0, y1, y1 - y0),
        (crate::barra::PESTANAS, true) => (-d, y1, d),
        (crate::barra::PESTANAS, false) => (y0, alto + d, d),
        _ => (y0, y1, d),
    }
}

/// Recorta la barra en `bloques` (vacio: entera) con la forma del estilo `modo` y deja ver la fraccion `asoma` desde su borde de la pantalla.
pub unsafe fn aplicar(h: HWND, r: &RECT, modo: u8, bloques: &[(i32, i32)], s: f64, asoma: f64) {
    let (ancho, alto) = (r.right - r.left, r.bottom - r.top);
    let total = if bloques.is_empty() { CreateRectRgn(0, 0, ancho, alto) } else { CreateRectRgn(0, 0, 0, 0) };
    let (y0, y1, d) = caja(modo, alto, s, arriba(r));
    for (x0, x1) in bloques {
        let b = CreateRoundRectRgn(*x0, y0, x1 + 1, y1 + 1, d, d); // Windows no incluye el ultimo pixel
        CombineRgn(total, total, b, RGN_OR);
        DeleteObject(b);
    }
    if asoma < 1.0 {
        let v = (alto as f64 * asoma.max(0.0)).round() as i32;
        let c = if arriba(r) { CreateRectRgn(0, 0, ancho, v) } else { CreateRectRgn(0, alto - v, ancho, alto) };
        CombineRgn(total, total, c, RGN_AND);
        DeleteObject(c);
    }
    RECORTADA.store(true, Ordering::Relaxed);
    poner(h, total);
}

pub fn arriba(r: &RECT) -> bool {
    r.top <= 0
}

/// Limites superior e inferior del area de trabajo segun la barra este oculta (`libre`) o reserve su franja.
fn limites(a: &RECT, barra: &RECT, alto_pantalla: i32, libre: bool) -> (i32, i32) {
    match (arriba(barra), libre) {
        (true, true) => (0, a.bottom),
        (true, false) => (barra.bottom, a.bottom),
        (false, true) => (a.top, alto_pantalla),
        (false, false) => (a.top, barra.top),
    }
}

/// Nuevos bordes de una ventana maximizada al cambiar el area (conserva el marco que sobresale). None si no la llenaba.
fn estirar(v: &RECT, antes: (i32, i32), nueva: (i32, i32)) -> Option<(i32, i32)> {
    let (a, b) = (v.top - antes.0, v.bottom - antes.1);
    ((-40..=0).contains(&a) && (0..=40).contains(&b)).then_some((nueva.0 + a, nueva.1 + b))
}

/// Cede la franja de la barra a las ventanas, o se la devuelve. Sin aviso general: con el, el Explorador lo deshace.
/// Por eso las ventanas ya maximizadas se estiran aqui.
pub unsafe fn ceder(barra: &RECT, libre: bool) {
    if !CEDIDA.swap(libre, Ordering::Relaxed) && !libre {
        return;
    }
    let mut a = RECT::default();
    if SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut a as *mut RECT as *mut c_void, 0) == 0 {
        return;
    }
    let (antes, nueva) = ((a.top, a.bottom), limites(&a, barra, GetSystemMetrics(1), libre));
    if antes == nueva {
        return;
    }
    (a.top, a.bottom) = nueva;
    if SystemParametersInfoW(SPI_SETWORKAREA, 0, &mut a as *mut RECT as *mut c_void, 0) == 0 {
        return;
    }
    let mut h = GetTopWindow(null_mut());
    let mut limite = 4000; // defensa ante listas de ventanas corruptas o ciclicas
    while !h.is_null() && limite > 0 {
        limite -= 1;
        let mut v = RECT::default();
        if IsZoomed(h) != 0 && IsWindowVisible(h) != 0 && IsIconic(h) == 0 && GetWindowRect(h, &mut v) != 0 && v.left < a.right && v.right > a.left {
            if let Some((t, b)) = estirar(&v, antes, nueva) {
                SetWindowPos(h, null_mut(), v.left, t, v.right - v.left, b - t, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
            }
        }
        h = GetWindow(h, GW_HWNDNEXT);
    }
}

/// Devuelve la barra a su rectangulo completo y su franja reservada. Segura de llamar siempre: solo actua si se cambio.
pub fn restaurar() {
    unsafe {
        let (recortada, cedida) = (RECORTADA.swap(false, Ordering::Relaxed), CEDIDA.load(Ordering::Relaxed));
        if let Some((h, r)) = ventana().filter(|_| recortada || cedida) {
            poner(h, CreateRectRgn(0, 0, r.right - r.left, r.bottom - r.top));
            ceder(&r, false);
        }
    }
}

/// Al arrancar: si Ascua se cerro a la fuerza con la barra recortada u oculta, la deja como la trae Windows.
pub unsafe fn recuperar() {
    if barra().is_some() && !oculta_de_windows() {
        RECORTADA.store(true, Ordering::Relaxed);
        CEDIDA.store(true, Ordering::Relaxed);
        restaurar();
    }
}

/// true si Windows ya la oculta por su cuenta (solo lo permite con la barra abajo).
pub unsafe fn oculta_de_windows() -> bool {
    let mut d = APPBARDATA { cbSize: std::mem::size_of::<APPBARDATA>() as u32, hWnd: null_mut(), uCallbackMessage: 0, uEdge: 0, rc: RECT::default(), lParam: 0 };
    SHAppBarMessage(4, &mut d) & 1 != 0 // ABM_GETSTATE, ABS_AUTOHIDE
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const fn r(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
        RECT { left, top, right, bottom }
    }

    #[test]
    fn el_area_se_cede_y_vuelve_a_su_sitio() {
        let (sup, inf) = (r(0, 0, 1920, 48), r(0, 1032, 1920, 1080));
        assert_eq!(limites(&r(0, 48, 1920, 1080), &sup, 1080, true), (0, 1080));
        assert_eq!(limites(&r(0, 0, 1920, 1080), &sup, 1080, false), (48, 1080));
        assert_eq!(limites(&r(0, 0, 1920, 1032), &inf, 1080, true), (0, 1080));
        assert_eq!(limites(&r(0, 0, 1920, 1080), &inf, 1080, false), (0, 1032));
    }

    #[test]
    fn cada_estilo_tiene_su_forma() {
        use crate::barra::*;
        assert_eq!(caja(ISLAS, 48, 1.0, true), (4, 44, 20));
        assert_eq!(caja(FLOTANTE, 60, 1.25, false), (5, 55, 25));
        assert_eq!(caja(PILDORAS, 48, 1.0, true), (4, 44, 40)); // semicirculo completo
        for arriba in [true, false] {
            // Pegada a la pantalla por su lado y con aire por el otro.
            let (y0, y1, d) = caja(PESTANAS, 48, 1.0, arriba);
            assert_eq!((y0 + d / 2 <= 0, y1 - d / 2 >= 48), (arriba, !arriba));
            assert_eq!(if arriba { 48 - y1 } else { y0 }, 4);
        }
    }

    #[test]
    fn solo_se_estiran_las_ventanas_que_llenaban_el_area() {
        let (con, sin) = ((48, 1080), (0, 1080));
        assert_eq!(estirar(&r(-8, 40, 1928, 1088), con, sin), Some((-8, 1088)));
        assert_eq!(estirar(&r(-8, -8, 1928, 1088), sin, con), Some((40, 1088)));
        assert_eq!(estirar(&r(0, 48, 1920, 1080), con, sin), Some((0, 1080)));
        assert_eq!(estirar(&r(100, 200, 900, 700), con, sin), None);
    }
}
