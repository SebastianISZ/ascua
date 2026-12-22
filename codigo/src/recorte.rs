//! Forma y espacio de la barra de tareas principal, sin inyectar codigo en el Explorador:
//! - recorte de la ventana (`SetWindowRgn`): bloques redondeados, y la parte que asoma cuando esta oculta;
//! - area de trabajo: con la barra oculta, su franja se cede a las ventanas maximizadas.
//! Todo es reversible: `restaurar` devuelve lo que trae Windows, y `recuperar` limpia lo que dejara un cierre forzado.

use crate::filo::Caja;
use crate::win::*;
use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, Ordering};

const AIRE: f64 = 2.0; // arriba y abajo de los bloques: los botones miden 40 de los 48 y no deben tocar la linea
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

/// Lado de la pantalla donde esta la barra, con los numeros de `posicion.rs`.
pub unsafe fn lado() -> Option<u8> {
    ventana().map(|(_, r)| lado_de(&r, GetSystemMetrics(0), GetSystemMetrics(1)))
}

fn lado_de(r: &RECT, an: i32, al: i32) -> u8 {
    use crate::posicion::*;
    match (r.right - r.left > r.bottom - r.top, (r.top + r.bottom) < al, (r.left + r.right) < an) {
        (true, true, _) => ARRIBA,
        (true, ..) => ABAJO,
        (_, _, true) => IZQUIERDA,
        _ => DERECHA,
    }
}

/// La barra a la vista y entera, este en el lado que este.
pub unsafe fn entera() -> Option<(HWND, RECT)> {
    ventana().filter(|(_, r)| r.left >= 0 && r.top >= 0 && r.right <= GetSystemMetrics(0) && r.bottom <= GetSystemMetrics(1))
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

/// Filas y radio de las esquinas de los bloques en el estilo `modo`, en una barra de `alto` px.
/// En Pestanas el bloque sobresale por el lado de la pantalla, asi solo se redondea el de dentro.
pub fn caja(modo: u8, alto: i32, s: f64, arriba: bool) -> Caja {
    let px = |v: f64| (v * s).round() as i32;
    let (y0, y1, d) = (px(AIRE), alto - px(AIRE), px(2.0 * RADIO));
    let (y0, y1, d) = match (modo, arriba) {
        (crate::barra::PILDORAS, _) => (y0, y1, y1 - y0),
        (crate::barra::PESTANAS, true) => (-d, y1, d),
        (crate::barra::PESTANAS, false) => (y0, alto + d, d),
        _ => (y0, y1, d),
    };
    Caja { y0, y1, radio: d as f64 / 2.0 }
}

/// Recorta la barra en `bloques` (vacio: entera) con la forma del estilo `modo` y deja ver la fraccion `asoma` desde su borde de la pantalla.
pub unsafe fn aplicar(h: HWND, r: &RECT, modo: u8, bloques: &[(i32, i32)], s: f64, asoma: f64) {
    let (ancho, alto) = (r.right - r.left, r.bottom - r.top);
    let total = if bloques.is_empty() { CreateRectRgn(0, 0, ancho, alto) } else { CreateRectRgn(0, 0, 0, 0) };
    // Solo lo de dentro de la linea: el borde y sus curvas los dibuja `filo.rs`, suavizados.
    for p in caja(modo, alto, s, arriba(r)).enteros(bloques, alto, grosor(s)) {
        let b = CreateRectRgn(p.left, p.top, p.right, p.bottom);
        CombineRgn(total, total, b, RGN_OR);
        DeleteObject(b);
    }
    if asoma < 1.0 {
        let c = asomado(r, asoma);
        CombineRgn(total, total, c, RGN_AND);
        DeleteObject(c);
    }
    RECORTADA.store(true, Ordering::Relaxed);
    poner(h, total);
}

/// La parte de la franja que se ve cuando asoma la fraccion `asoma`.
unsafe fn asomado(r: &RECT, asoma: f64) -> HGDIOBJ {
    let (ancho, alto) = (r.right - r.left, r.bottom - r.top);
    let v = (alto as f64 * asoma.clamp(0.0, 1.0)).round() as i32;
    if arriba(r) { CreateRectRgn(0, 0, ancho, v) } else { CreateRectRgn(0, alto - v, ancho, alto) }
}

/// Lo que Ascua dibuja sobre la barra y debajo de ella asoma a la vez que ella.
pub unsafe fn acompasar(h: HWND, r: &RECT, asoma: f64) {
    poner(h, asomado(r, asoma));
}

/// Grosor del borde en px: siempre un numero entero, para que los lados rectos queden nitidos.
pub fn grosor(s: f64) -> i32 {
    (s.round() as i32).max(1)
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

/// Donde tiene que quedar una ventana que la barra taparia: (arriba, abajo). None si ya se puede coger por su titulo.
/// `area`: lo que deja libre la barra; `llena`: maximizada.
fn destapar(v: &RECT, barra: &RECT, area: &RECT, llena: bool) -> Option<(i32, i32)> {
    let (alto, hueco, sobra) = (v.bottom - v.top, area.bottom - area.top, 10);
    if v.left >= barra.right || v.right <= barra.left || alto <= 0 {
        return None;
    }
    let nueva = if llena {
        let m = (area.left - v.left).clamp(0, 40); // el marco de una maximizada sobresale igual por los cuatro lados
        (area.top - m, area.bottom + m)
    } else if arriba(barra) {
        if v.top >= area.top || v.bottom <= barra.top {
            return None;
        }
        // La que llegaba hasta abajo (acoplada a un lado) se encoge; las demas bajan enteras.
        let llega = alto > hueco || (v.bottom - area.bottom).abs() <= sobra;
        (area.top, if llega { v.bottom.max(area.top + 80) } else { area.top + alto })
    } else if v.top <= area.top && v.bottom > area.bottom + sobra && v.bottom <= barra.bottom + sobra {
        (v.top, area.bottom + (v.bottom - barra.bottom).max(0)) // acoplada a un lado, de arriba abajo
    } else if v.top > barra.top - 24 && v.top < barra.bottom {
        (area.bottom - alto.min(hueco), area.bottom) // el titulo quedo detras de la barra
    } else {
        return None;
    };
    (nueva != (v.top, v.bottom)).then_some(nueva)
}

/// true si `h` es una ventana de programa normal, de las que se cogen por su titulo: ni juegos a pantalla completa, ni
/// paneles flotantes, ni piezas de Windows.
unsafe fn de_programa(h: HWND, v: &mut RECT) -> bool {
    let (e, ex) = (GetWindowLongW(h, GWL_STYLE) as u32, GetWindowLongW(h, GWL_EXSTYLE) as u32);
    if IsWindowVisible(h) == 0 || IsIconic(h) != 0 || ex & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) != 0 || GetWindowRect(h, v) == 0 {
        return false;
    }
    let (marco, titulo) = (e & WS_THICKFRAME != 0, e & WS_CAPTION == WS_CAPTION);
    let completa = v.left <= 0 && v.top <= 0 && v.right >= GetSystemMetrics(0) && v.bottom >= GetSystemMetrics(1);
    let centro = (v.top + v.bottom) / 2; // en otra pantalla, encima o debajo de esta, la barra no le afecta
    (marco || titulo && !completa) && centro > 0 && centro < GetSystemMetrics(1)
}

unsafe fn sacar(h: HWND, barra: &RECT, area: &RECT) {
    let mut v = RECT::default();
    if de_programa(h, &mut v) {
        if let Some((t, b)) = destapar(&v, barra, area, IsZoomed(h) != 0) {
            SetWindowPos(h, null_mut(), v.left, t, v.right - v.left, b - t, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
        }
    }
}

/// Con la barra fija, saca de debajo de ella la ventana `h` si su titulo quedo tapado (programas que recuerdan donde estaban
/// cuando la barra se ocultaba). No hace nada mientras se arrastra ni con la franja cedida.
pub unsafe fn rescatar(h: HWND) {
    if h.is_null() || CEDIDA.load(Ordering::Relaxed) || GetAsyncKeyState(1) as u16 & 0x8000 != 0 {
        return;
    }
    let (Some((_, r)), mut a) = (barra(), RECT::default()) else { return };
    if SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut a as *mut RECT as *mut c_void, 0) != 0 && (a.top, a.bottom) == limites(&a, &r, GetSystemMetrics(1), false) {
        sacar(h, &r, &a);
    }
}

/// Recorre las ventanas de arriba abajo.
unsafe fn cada_ventana(mut f: impl FnMut(HWND)) {
    let mut h = GetTopWindow(null_mut());
    let mut limite = 4000; // defensa ante listas de ventanas corruptas o ciclicas
    while !h.is_null() && limite > 0 {
        limite -= 1;
        let sig = GetWindow(h, GW_HWNDNEXT);
        f(h);
        h = sig;
    }
}

/// Cede la franja de la barra a las ventanas, o se la devuelve. Sin aviso general: con el, el Explorador lo deshace.
/// Por eso las ventanas que llenaban el area se estiran aqui, y al devolverla ninguna queda detras de la barra.
pub unsafe fn ceder(barra: &RECT, libre: bool) {
    if !CEDIDA.swap(libre, Ordering::Relaxed) && !libre {
        return;
    }
    let mut a = RECT::default();
    if SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut a as *mut RECT as *mut c_void, 0) == 0 {
        return;
    }
    let (antes, nueva) = ((a.top, a.bottom), limites(&a, barra, GetSystemMetrics(1), libre));
    (a.top, a.bottom) = nueva;
    if antes != nueva && SystemParametersInfoW(SPI_SETWORKAREA, 0, &mut a as *mut RECT as *mut c_void, 0) == 0 {
        return;
    }
    if !libre {
        // Aunque Windows ya hubiera devuelto la franja por su cuenta: las ventanas siguen donde estaban.
        return cada_ventana(|h| sacar(h, barra, &a));
    }
    if antes == nueva {
        return;
    }
    cada_ventana(|h| {
        let mut v = RECT::default();
        if (IsZoomed(h) != 0 && IsWindowVisible(h) != 0 && IsIconic(h) == 0 && GetWindowRect(h, &mut v) != 0 || de_programa(h, &mut v)) && v.left < a.right && v.right > a.left {
            if let Some((t, b)) = estirar(&v, antes, nueva) {
                SetWindowPos(h, null_mut(), v.left, t, v.right - v.left, b - t, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
            }
        }
    });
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

/// Si Ascua se cerro a la fuerza con la barra recortada u oculta, la deja como la trae Windows. `franja`: devolver tambien su
/// espacio (no al arrancar con la barra oculta: se volveria a ceder enseguida y las ventanas darian un salto).
pub unsafe fn recuperar(franja: bool) {
    if barra().is_some() && !oculta_de_windows() {
        RECORTADA.store(true, Ordering::Relaxed);
        CEDIDA.store(franja, Ordering::Relaxed);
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
    fn se_sabe_en_que_lado_esta_la_barra() {
        let l = |left, top, right, bottom| lado_de(&RECT { left, top, right, bottom }, 1920, 1080);
        assert_eq!([l(0, 1032, 1920, 1080), l(0, 0, 1920, 48), l(0, 0, 48, 1080), l(1872, 0, 1920, 1080), l(0, -46, 1920, 2)], [0, 1, 2, 3, 1]);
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
        assert_eq!(caja(ISLAS, 48, 1.0, true), Caja { y0: 2, y1: 46, radio: 10.0 });
        assert_eq!(caja(FLOTANTE, 60, 1.25, false), Caja { y0: 3, y1: 57, radio: 12.5 });
        assert_eq!(caja(PILDORAS, 48, 1.0, true), Caja { y0: 2, y1: 46, radio: 22.0 }); // semicirculo completo
        for arriba in [true, false] {
            // Pegada a la pantalla por su lado y con aire por el otro.
            let Caja { y0, y1, radio } = caja(PESTANAS, 48, 1.0, arriba);
            let radio = radio as i32;
            assert_eq!((y0 + radio <= 0, y1 - radio >= 48), (arriba, !arriba));
            assert_eq!(if arriba { 48 - y1 } else { y0 }, 2);
        }
    }

    /// Lo que le paso al usuario: al fijar la barra, un programa sin maximizar se quedo con el titulo detras y sin salida.
    #[test]
    fn al_fijar_la_barra_ninguna_ventana_queda_detras() {
        let (sup, area) = (r(0, 0, 1920, 48), r(0, 48, 1920, 1080));
        assert_eq!(destapar(&r(300, 0, 1300, 700), &sup, &area, false), Some((48, 748)));
        assert_eq!(destapar(&r(300, 30, 1300, 1000), &sup, &area, false), Some((48, 1018)));
        assert_eq!(destapar(&r(-7, 0, 967, 1087), &sup, &area, false), Some((48, 1087))); // acoplada a la izquierda
        assert_eq!(destapar(&r(-8, -8, 1928, 1088), &sup, &area, true), Some((40, 1088)));
        assert_eq!(destapar(&r(0, 0, 1920, 1080), &sup, &area, true), Some((48, 1080)));
        for bien in [r(300, 48, 1300, 700), r(300, 900, 1300, 1500), r(2000, 0, 2500, 700)] {
            assert_eq!(destapar(&bien, &sup, &area, false), None);
        }
        assert_eq!(destapar(&r(-8, 40, 1928, 1088), &sup, &area, true), None);
        // Y con la barra abajo.
        let (inf, area) = (r(0, 1032, 1920, 1080), r(0, 0, 1920, 1032));
        assert_eq!(destapar(&r(300, 1030, 1300, 1500), &inf, &area, false), Some((562, 1032)));
        assert_eq!(destapar(&r(-7, 0, 967, 1087), &inf, &area, false), Some((0, 1039)));
        assert_eq!(destapar(&r(-8, -8, 1928, 1088), &inf, &area, true), Some((-8, 1040)));
        assert_eq!(destapar(&r(300, 500, 1300, 1060), &inf, &area, false), None); // el titulo se ve: se deja donde esta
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
