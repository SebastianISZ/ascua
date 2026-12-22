//! Volumen general mientras el mezclador esta cerrado: mantiene al dia el icono junto al reloj y atiende la rueda y el clic
//! central sobre el. Windows avisa de cada cambio (tambien de los auriculares que se conectan): no se consulta nada en bucle.
//! Los avisos llegan en un hilo de Windows y aqui solo se convierten en un mensaje para la ventana de Ascua.

use crate::audio::{activar, leer_f32, leer_i32, poner_f32, poner_i32, predeterminado, Fin, CLSID_DISPOSITIVOS, IID_DISPOSITIVOS, IID_GENERAL, SALIDA};
use crate::com::*;
use crate::win::*;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};

/// Cambio el volumen (wp 0) o la salida de sonido (wp 1).
pub const CAMBIO: u32 = WM_APP + 4;

static VENTANA: AtomicIsize = AtomicIsize::new(0);
/// Arrastrar un volumen produce cientos de avisos: mientras uno espera a ser atendido, los demas sobran.
static PENDIENTE: AtomicBool = AtomicBool::new(false);

const IID_UNKNOWN: Guid = Guid(0, 0, 0, [0xC0, 0, 0, 0, 0, 0, 0, 0x46]);
const IID_VOLUMEN: Guid = Guid(0x657804FA, 0xD6AD, 0x4496, [0x8A, 0x60, 0x35, 0x27, 0x52, 0xAF, 0x4F, 0x89]);
const IID_SALIDAS: Guid = Guid(0x7991EEC9, 0x7E89, 0x4D85, [0x83, 0x90, 0x6C, 0x70, 0x3C, 0xEC, 0x60, 0xC0]);

type Aviso = unsafe extern "system" fn(Obj, usize, usize, usize) -> i32;

/// Objeto COM sin estado que vive tanto como el programa: por eso contar referencias no hace nada.
#[repr(C)]
struct Oyente {
    tabla: &'static Tabla,
}

#[repr(C)]
struct Tabla {
    pedir: unsafe extern "system" fn(Obj, *const Guid, *mut Obj) -> i32,
    contar: [unsafe extern "system" fn(Obj) -> u32; 2],
    avisos: [Aviso; 5],
}

unsafe extern "system" fn uno(_: Obj) -> u32 {
    1
}
unsafe fn entregar(o: Obj, pedida: *const Guid, propia: &Guid, sale: *mut Obj) -> i32 {
    if sale.is_null() || pedida.is_null() {
        return 0x8000_4003u32 as i32; // E_POINTER
    }
    let bien = *pedida == IID_UNKNOWN || *pedida == *propia;
    *sale = if bien { o } else { std::ptr::null_mut() };
    if bien { 0 } else { 0x8000_4002u32 as i32 } // E_NOINTERFACE
}
unsafe extern "system" fn pedir_volumen(o: Obj, i: *const Guid, s: *mut Obj) -> i32 {
    entregar(o, i, &IID_VOLUMEN, s)
}
unsafe extern "system" fn pedir_salidas(o: Obj, i: *const Guid, s: *mut Obj) -> i32 {
    entregar(o, i, &IID_SALIDAS, s)
}
unsafe extern "system" fn nada(_: Obj, _: usize, _: usize, _: usize) -> i32 {
    0
}
unsafe extern "system" fn al_cambiar(_: Obj, _: usize, _: usize, _: usize) -> i32 {
    if !PENDIENTE.swap(true, Ordering::Relaxed) {
        PostMessageW(VENTANA.load(Ordering::Relaxed) as HWND, CAMBIO, 0, 0);
    }
    0
}
/// OnDefaultDeviceChanged(flujo, papel, id): interesa la salida (0) multimedia (1), la misma que usa el mezclador.
unsafe extern "system" fn otra_salida(_: Obj, flujo: usize, papel: usize, _: usize) -> i32 {
    if (flujo as u32, papel as u32) == (0, 1) {
        PostMessageW(VENTANA.load(Ordering::Relaxed) as HWND, CAMBIO, 1, 0);
    }
    0
}

static OYE_VOLUMEN: Oyente = Oyente { tabla: &Tabla { pedir: pedir_volumen, contar: [uno, uno], avisos: [al_cambiar, nada, nada, nada, nada] } };
static OYE_SALIDAS: Oyente = Oyente { tabla: &Tabla { pedir: pedir_salidas, contar: [uno, uno], avisos: [nada, nada, nada, otra_salida, nada] } };

unsafe fn apuntar(o: &Com, metodo_i: usize, oyente: &'static Oyente) {
    let f: unsafe extern "system" fn(Obj, *const c_void) -> i32 = std::mem::transmute(metodo(o.0, metodo_i));
    f(o.0, oyente as *const Oyente as *const c_void);
}

pub struct Vigia {
    general: Option<Com>,
    dispositivos: Com,
    _fin: Fin, // el ultimo: COM se cierra despues de soltar los objetos
}

impl Vigia {
    pub unsafe fn nueva(h: HWND) -> Option<Vigia> {
        VENTANA.store(h as isize, Ordering::Relaxed);
        let fin = Fin::abrir();
        let dispositivos = crear(&CLSID_DISPOSITIVOS, &IID_DISPOSITIVOS, 23)?;
        apuntar(&dispositivos, 6, &OYE_SALIDAS);
        let mut v = Vigia { general: None, dispositivos, _fin: fin };
        v.conectar();
        Some(v)
    }

    /// Escucha la salida de sonido predeterminada de ahora.
    pub unsafe fn conectar(&mut self) {
        self.soltar();
        self.general = predeterminado(&self.dispositivos, SALIDA).and_then(|d| activar(&d, &IID_GENERAL));
        if let Some(g) = self.general.as_ref() {
            apuntar(g, 3, &OYE_VOLUMEN);
        }
    }

    unsafe fn soltar(&mut self) {
        if let Some(g) = self.general.take() {
            apuntar(&g, 4, &OYE_VOLUMEN);
        }
    }

    /// Volumen y silencio de ahora; None si no hay salida de sonido.
    pub unsafe fn estado(&self) -> Option<(f32, bool)> {
        PENDIENTE.store(false, Ordering::Relaxed);
        self.general.as_ref().map(|g| (leer_f32(g, 9), leer_i32(g, 15) == Some(1)))
    }

    /// Sube o baja; subir un volumen silenciado le devuelve el sonido.
    pub unsafe fn mover(&self, d: f32) {
        let (Some(g), Some((v, mudo))) = (self.general.as_ref(), self.estado()) else { return };
        if mudo && d > 0.0 {
            poner_i32(g, 14, 0);
        }
        poner_f32(g, 7, ((v + d) * 100.0).round() / 100.0);
    }

    pub unsafe fn alternar_mudo(&self) {
        if let (Some(g), Some((_, mudo))) = (self.general.as_ref(), self.estado()) {
            poner_i32(g, 14, !mudo as i32);
        }
    }
}

impl Drop for Vigia {
    fn drop(&mut self) {
        unsafe {
            self.soltar();
            apuntar(&self.dispositivos, 7, &OYE_SALIDAS);
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_oyentes_solo_responden_a_lo_que_son() {
        unsafe {
            let o = &OYE_VOLUMEN as *const Oyente as Obj;
            let mut s: Obj = std::ptr::null_mut();
            let pedir: unsafe extern "system" fn(Obj, *const Guid, *mut Obj) -> i32 = std::mem::transmute(metodo(o, 0));
            assert!(pedir(o, &IID_VOLUMEN, &mut s) == 0 && s == o);
            assert!(pedir(o, &IID_UNKNOWN, &mut s) == 0 && s == o);
            assert!(pedir(o, &IID_SALIDAS, &mut s) < 0 && s.is_null());
            assert!(pedir(o, &IID_VOLUMEN, std::ptr::null_mut()) < 0);
        }
    }

    /// Con el sonido real: mueve el volumen un 2 %, comprueba el aviso y lo deja como estaba.
    /// `cargo test --release -- --ignored --nocapture avisa_del_volumen_real`
    #[test]
    #[ignore]
    fn avisa_del_volumen_real() {
        unsafe {
            let h = CreateWindowExW(0, w("STATIC").as_ptr(), w("").as_ptr(), 0, 0, 0, 1, 1, -3isize as HWND, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
            let v = Vigia::nueva(h).expect("sonido");
            let (antes, mudo) = v.estado().expect("salida");
            let d = if antes > 0.5 { -0.02 } else { 0.02 };
            poner_f32(v.general.as_ref().unwrap(), 7, antes + d);
            let mut m: MSG = std::mem::zeroed();
            let t = GetTickCount64();
            while GetMessageW(&mut m, h, 0, 0) > 0 && m.message != CAMBIO && GetTickCount64() - t < 3000 {}
            let ahora = v.estado().unwrap().0;
            poner_f32(v.general.as_ref().unwrap(), 7, antes);
            println!("antes {antes:.2} ahora {ahora:.2} mudo {mudo}, aviso en {} ms", GetTickCount64() - t);
            assert!(m.message == CAMBIO && (ahora - antes - d).abs() < 0.011);
            assert!((v.estado().unwrap().0 - antes).abs() < 0.011);
            drop(v);
            DestroyWindow(h);
        }
    }
}
