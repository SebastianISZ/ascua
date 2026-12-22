//! Estilo de la barra de tareas: aplica a las ventanas de la barra el efecto de composicion de Windows
//! (transparente, vidrio o solido), igual que hacen otras herramientas de personalizacion. No inyecta codigo
//! en el Explorador: solo llama a `SetWindowCompositionAttribute` sobre sus ventanas, y es reversible.
//! Si Ascua se cierra de forma limpia se restaura el aspecto original; si se mata el proceso, el efecto dura
//! hasta que el Explorador se reinicie (con islas u ocultar, lo devuelve antes `guardia.rs`).

use crate::win::*;
use std::ffi::c_void;
use std::sync::atomic::{AtomicU8, Ordering};

pub const NORMAL: u8 = 0;
pub const TRANSPARENTE: u8 = 1;
pub const VIDRIO: u8 = 2;
pub const SOLIDO: u8 = 3;
/// Desde aqui, estilos que recortan la barra (`recorte.rs`); en lo demas equivalen a Transparente.
pub const ISLAS: u8 = 4;
/// Bloques con los extremos redondos.
pub const PILDORAS: u8 = 5;
/// Una sola pieza separada de los bordes de la pantalla.
pub const FLOTANTE: u8 = 6;
/// Bloques pegados al borde de la pantalla.
pub const PESTANAS: u8 = 7;
pub use crate::config::ESTILOS;

pub fn recortada(modo: u8) -> bool {
    modo >= ISLAS
}

/// true si la barra se parte segun donde esten sus botones (hay que leerlos).
pub fn en_bloques(modo: u8) -> bool {
    recortada(modo) && modo != FLOTANTE
}

static APLICADO: AtomicU8 = AtomicU8::new(0);

#[repr(C)]
struct Accent {
    estado: i32,
    flags: i32,
    color: u32,
    anim: i32,
}

#[repr(C)]
struct Datos {
    atributo: u32,
    puntero: *mut c_void,
    tam: usize,
}

unsafe fn poner(h: HWND, estado: i32, color: u32) {
    // Funcion no documentada: si un Windows futuro la quita, la barra se queda como es y lo demas sigue.
    static HAY: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !*HAY.get_or_init(|| existe("user32.dll", "SetWindowCompositionAttribute")) {
        return;
    }
    let mut a = Accent { estado, flags: 2, color, anim: 0 };
    let mut d = Datos { atributo: 19, puntero: &mut a as *mut Accent as *mut c_void, tam: std::mem::size_of::<Accent>() };
    SetWindowCompositionAttribute(h, &mut d as *mut Datos as *mut c_void);
}

/// Ventanas de barra de tareas: la principal y las de los otros monitores.
unsafe fn barras() -> Vec<HWND> {
    let mut v = Vec::new();
    let p = FindWindowW(w("Shell_TrayWnd").as_ptr(), std::ptr::null());
    if !p.is_null() {
        v.push(p);
    }
    let clase = w("Shell_SecondaryTrayWnd");
    let mut h: HWND = std::ptr::null_mut();
    for _ in 0..8 {
        h = FindWindowExW(std::ptr::null_mut(), h, clase.as_ptr(), std::ptr::null());
        if h.is_null() {
            break;
        }
        v.push(h);
    }
    v
}

/// Aplica el modo elegido. Con `NORMAL` solo restaura si antes se habia cambiado algo.
/// Se llama en cada tic: el Explorador deshace el efecto al abrir el menu Inicio o cambiar de escritorio.
pub unsafe fn aplicar(modo: u8) {
    let modo = if recortada(modo) { TRANSPARENTE } else { modo };
    let previo = APLICADO.swap(modo, Ordering::Relaxed);
    if modo == NORMAL && previo == NORMAL {
        return;
    }
    let (r, g, b) = crate::tema::color_barra();
    let bgr = (b << 16) | (g << 8) | r;
    let (estado, color) = match modo {
        TRANSPARENTE => (2, 0u32),
        VIDRIO => (4, (0x66 << 24) | bgr),
        SOLIDO => (1, (0xF2 << 24) | bgr),
        _ => (0, 0),
    };
    for h in barras() {
        poner(h, estado, color);
    }
}

pub use crate::config::OPACIDAD;
static NIVEL: AtomicU8 = AtomicU8::new(0);

/// Con cada nivel de transparencia, lo que se ve de la propia barra y la fuerza de la placa de color que va debajo (`filo.rs`).
/// La barra queda tan tenue porque sus iconos los pone `nitidez.rs`; entre las dos suman la opacidad de `OPACIDAD`.
pub const PLACA: [(u8, u8); 4] = [(255, 0), (77, 202), (56, 157), (38, 105)];

/// Deja ver lo que hay detras de la barra. El «transparente» de Windows casi no se nota en Windows 11: lo tapa el fondo que
/// dibuja la propia barra. Esto es una propiedad normal de la ventana y se quita igual de facil.
/// `placa`: debajo va la placa de color de `filo.rs`; sin ella la barra lleva toda la opacidad.
pub unsafe fn opacidad(nivel: u8, placa: bool) {
    let nivel = nivel.min(OPACIDAD.len() as u8 - 1);
    let clave = nivel | (placa as u8) << 4;
    let previo = NIVEL.swap(clave, Ordering::Relaxed);
    if nivel == 0 {
        if previo & 15 != 0 {
            opaca();
        }
        return;
    }
    for h in barras() {
        let ex = GetWindowLongW(h, GWL_EXSTYLE);
        let falta = ex as u32 & WS_EX_LAYERED == 0; // barra nueva: el Explorador se reinicio o se conecto un monitor
        if falta {
            SetWindowLongW(h, GWL_EXSTYLE, ex | WS_EX_LAYERED as i32);
        }
        if falta || clave != previo {
            SetLayeredWindowAttributes(h, 0, if placa { PLACA[nivel as usize].0 } else { OPACIDAD[nivel as usize] }, 2); // LWA_ALPHA
        }
    }
}

/// Quita la transparencia de las barras que la tengan (tambien la que dejara un cierre forzado). La barra de Windows nunca es
/// una ventana en capas por su cuenta.
pub unsafe fn opaca() {
    for h in barras() {
        let ex = GetWindowLongW(h, GWL_EXSTYLE);
        if ex as u32 & WS_EX_LAYERED != 0 {
            SetLayeredWindowAttributes(h, 0, 255, 2);
            SetWindowLongW(h, GWL_EXSTYLE, ex & !(WS_EX_LAYERED as i32));
        }
    }
}

/// Devuelve la barra a su aspecto original (al cerrar Ascua).
pub unsafe fn restaurar() {
    opacidad(0, false);
    if APLICADO.load(Ordering::Relaxed) != NORMAL {
        aplicar(NORMAL);
    }
}

/// Lo mismo desde el guardian, que no sabe que modo habia puesto Ascua.
pub unsafe fn recuperar() {
    opaca();
    for h in barras() {
        poner(h, 0, 0);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_barra_y_su_placa_suman_la_transparencia_elegida() {
        for (total, (barra, placa)) in OPACIDAD.iter().zip(PLACA) {
            let (a, p) = (barra as f64 / 255.0, placa as f64 / 255.0);
            assert!((1.0 - (1.0 - a) * (1.0 - p) - *total as f64 / 255.0).abs() < 0.01, "{total}");
        }
    }
}
