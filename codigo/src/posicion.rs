//! Lado de la pantalla donde va la barra de tareas. Desde Windows 11 26300 se puede elegir en Configuracion; aqui se usa el
//! mismo ajuste que esa pagina, asi que la barra se mueve al momento y sin reiniciar el Explorador. Escribir solo en el
//! registro no la mueve. Si este Windows no trae el ajuste, Ascua no lo ofrece.

use crate::audio::Fin;
use crate::com::{como, metodo, obj, Com, Guid, Obj};
use crate::win::*;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};
use std::time::Duration;

pub const ABAJO: u8 = 0;
pub const ARRIBA: u8 = 1;
pub const IZQUIERDA: u8 = 2;
pub const DERECHA: u8 = 3;

const DLL: &str = "SettingsHandlers_DesktopTaskbar.dll";
const AJUSTE: &str = "SystemSettings_DesktopTaskbar_Lo";
const IID_AJUSTE: Guid = Guid(0x40C037CC, 0xD8BF, 0x489E, [0x86, 0x97, 0xD6, 0x6B, 0xAA, 0x32, 0x21, 0xBF]);
const IID_VALORES: Guid = Guid(0x629BDBC8, 0xD932, 0x4FF4, [0x96, 0xB9, 0x8D, 0x96, 0xC5, 0xC1, 0xE8, 0x58]);
const IID_VALOR: Guid = Guid(0x4BD682DD, 0x7554, 0x40E9, [0x9A, 0x9B, 0x82, 0x65, 0x4E, 0xDE, 0x7E, 0x62]);

/// Texto de Windows (HSTRING) que se suelta solo.
struct Texto(Obj);
impl Texto {
    unsafe fn de(s: &str) -> Option<Texto> {
        let (t, mut h) = (w(s), null_mut());
        (WindowsCreateString(t.as_ptr(), t.len() as u32 - 1, &mut h) >= 0).then_some(Texto(h))
    }
}
impl Drop for Texto {
    fn drop(&mut self) {
        unsafe { WindowsDeleteString(self.0) };
    }
}

unsafe fn ajuste() -> Option<Com> {
    let h = LoadLibraryExW(w(DLL).as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
    if h.is_null() {
        return None;
    }
    let f = GetProcAddress(h, b"GetSetting\0".as_ptr());
    if f.is_null() {
        return None;
    }
    let f: unsafe extern "system" fn(Obj, *mut Obj, Obj) -> i32 = std::mem::transmute(f);
    let mut p: Obj = null_mut();
    let cual = Texto::de(AJUSTE)?;
    // Lo que devuelve se comprueba: es una interfaz interna y otra version de Windows podria traer otra.
    let a = como(&obj(f(cual.0, &mut p, null_mut()), p)?, &IID_AJUSTE)?;
    // El ajuste se carga por su cuenta: en vez de esperar 400 ms fijos, preguntamos cada 50 ms hasta 600 ms.
    for _ in 0..12 {
        if leer(&a).is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Some(a)
}

unsafe fn leer(a: &Com) -> Option<i32> {
    let (clave, mut p, mut v) = (Texto::de("Value")?, null_mut(), -1);
    let f: unsafe extern "system" fn(Obj, Obj, *mut Obj) -> i32 = std::mem::transmute(metodo(a.0, 13));
    let valor = como(&obj(f(a.0, clave.0, &mut p), p)?, &IID_VALOR)?;
    let f: unsafe extern "system" fn(Obj, *mut i32) -> i32 = std::mem::transmute(metodo(valor.0, 11));
    (f(valor.0, &mut v) >= 0 && (0..4).contains(&v)).then_some(v)
}

unsafe fn escribir(a: &Com, lado: u8) -> bool {
    let Some((clase, clave)) = Texto::de("Windows.Foundation.PropertyValue").zip(Texto::de("Value")) else { return false };
    let (mut p, mut v, mut r): (Obj, Obj, i32) = (null_mut(), null_mut(), 0);
    let Some(fabrica) = obj(RoGetActivationFactory(clase.0, IID_VALORES.ptr(), &mut p), p) else { return false };
    let f: unsafe extern "system" fn(Obj, i32, *mut Obj) -> i32 = std::mem::transmute(metodo(fabrica.0, 10));
    let Some(valor) = obj(f(fabrica.0, lado as i32, &mut v), v) else { return false };
    let f: unsafe extern "system" fn(Obj, Obj, Obj, *mut i32) -> i32 = std::mem::transmute(metodo(a.0, 14));
    f(a.0, clave.0, valor.0, &mut r) >= 0
}

/// 0 sin mirar, 1 mirando, 2 se puede, 3 no se puede.
static ESTADO: AtomicU8 = AtomicU8::new(0);

/// true si este Windows deja elegir el lado; None mientras se averigua (la primera vez, medio segundo en otro hilo).
pub fn disponible() -> Option<bool> {
    if ESTADO.compare_exchange(0, 1, Ordering::Relaxed, Ordering::Relaxed).is_ok() {
        std::thread::spawn(|| unsafe {
            let _fin = Fin::libre();
            let si = ajuste().and_then(|a| leer(&a)).is_some();
            ESTADO.store(if si { 2 } else { 3 }, Ordering::Relaxed);
        });
    }
    match ESTADO.load(Ordering::Relaxed) {
        2 => Some(true),
        3 => Some(false),
        _ => None,
    }
}

/// Turno del ultimo cambio de lado pedido: un hilo antiguo nunca pisa una eleccion mas reciente.
static TURNO: AtomicU64 = AtomicU64::new(0);

/// Lleva la barra a ese lado, en otro hilo.
pub fn poner(lado: u8) {
    let mio = TURNO.fetch_add(1, Ordering::AcqRel) + 1;
    std::thread::spawn(move || unsafe {
        let _fin = Fin::libre();
        let Some(a) = ajuste() else { return };
        if TURNO.load(Ordering::Acquire) != mio {
            return; // el usuario pidio otro lado mientras cargaba
        }
        if leer(&a).is_some_and(|v| v != lado as i32) {
            escribir(&a, lado);
            std::thread::sleep(Duration::from_millis(1500)); // que termine de moverla antes de soltar el ajuste
        }
    });
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Lleva la barra al lado `ASCUA_LADO` (0 a 3) como lo haria Configuracion, para probar a Ascua con ella en cada lado.
    #[test]
    #[ignore = "mueve la barra de verdad"]
    fn mover_real() {
        let Some(lado) = std::env::var("ASCUA_LADO").ok().and_then(|v| v.parse::<u8>().ok()).filter(|l| *l <= DERECHA) else { return };
        unsafe {
            let _fin = Fin::libre();
            let a = ajuste().expect("este Windows no deja mover la barra");
            assert!(escribir(&a, lado));
            std::thread::sleep(Duration::from_millis(1500));
            println!("lado: {:?}", crate::recorte::lado());
        }
    }

    /// Solo lee; con `ASCUA_ESCRIBIR=1` escribe ademas el mismo valor que ya tiene: `cargo test --release -- --ignored --nocapture posicion_real`
    #[test]
    #[ignore = "depende de la version de Windows"]
    fn posicion_real() {
        unsafe {
            let _fin = Fin::libre();
            let a = ajuste().expect("este Windows no deja mover la barra");
            let v = leer(&a).expect("sin valor");
            println!("lado: {v}, ventana: {:?}", crate::recorte::lado());
            assert_eq!(Some(v as u8), crate::recorte::lado());
            assert!(std::env::var("ASCUA_ESCRIBIR").is_err() || escribir(&a, v as u8), "no acepta el valor que ya tiene");
        }
    }
}
