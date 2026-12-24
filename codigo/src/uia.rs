//! Posicion de los botones de la barra de tareas, leida con la interfaz de accesibilidad de Windows (UI Automation).
//! Es la via publica con la que un lector de pantalla recorre la barra: solo lee, no inyecta nada en el Explorador.
//! Corre en un hilo propio: si el Explorador se bloquea, Ascua sigue respondiendo.

use crate::com::*;
use crate::win::*;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};

const CLSID_UIA: Guid = Guid(0xff48dba4, 0x60ef, 0x4201, [0xaa, 0x87, 0x54, 0x10, 0x3e, 0xef, 0x59, 0x4e]);
const IID_UIA: Guid = Guid(0x30cbe57d, 0xd9d0, 0x452a, [0xab, 0x13, 0x7a, 0xc5, 0xac, 0x48, 0x25, 0xee]);

#[repr(C)]
struct Variante {
    vt: u16,
    res: [u16; 3],
    valor: i64,
    extra: i64,
}

const P_RECTANGULO: i32 = 30001;
const P_TIPO: i32 = 30003;
/// Tipos de control que se buscan: los botones de la barra y los elementos de una lista (los iconos del escritorio).
pub const BOTON: i64 = 50000;
pub const ELEMENTO: i64 = 50007;
const DESCENDIENTES: i32 = 4;

struct Uia {
    // El orden importa: primero se sueltan los objetos que dependen de `raiz`.
    cache: Com,
    botones: Com,
    raiz: Com,
}

impl Uia {
    unsafe fn nueva(tipo: i64) -> Option<Uia> {
        let raiz = crear(&CLSID_UIA, &IID_UIA, 1)?;
        let mut p: Obj = std::ptr::null_mut();
        let f: unsafe extern "system" fn(Obj, *mut Obj) -> i32 = std::mem::transmute(metodo(raiz.0, 20)); // CreateCacheRequest
        let cache = obj(f(raiz.0, &mut p), p)?;
        let f: unsafe extern "system" fn(Obj, i32) -> i32 = std::mem::transmute(metodo(cache.0, 3)); // AddProperty
        if f(cache.0, P_RECTANGULO) < 0 {
            return None;
        }
        p = std::ptr::null_mut();
        let v = Variante { vt: 3, res: [0; 3], valor: tipo, extra: 0 };
        let f: unsafe extern "system" fn(Obj, i32, *const Variante, *mut Obj) -> i32 = std::mem::transmute(metodo(raiz.0, 23)); // CreatePropertyCondition
        let botones = obj(f(raiz.0, P_TIPO, &v, &mut p), p)?;
        Some(Uia { cache, botones, raiz })
    }

    /// Rectangulo (pixeles de pantalla) de cada control de la ventana `h`.
    unsafe fn leer(&self, h: HWND) -> Option<Vec<RECT>> {
        let mut p: Obj = std::ptr::null_mut();
        let f: unsafe extern "system" fn(Obj, HWND, *mut Obj) -> i32 = std::mem::transmute(metodo(self.raiz.0, 6)); // ElementFromHandle
        let barra = obj(f(self.raiz.0, h, &mut p), p)?;
        p = std::ptr::null_mut();
        let f: unsafe extern "system" fn(Obj, i32, Obj, Obj, *mut Obj) -> i32 = std::mem::transmute(metodo(barra.0, 8)); // FindAllBuildCache
        let lista = obj(f(barra.0, DESCENDIENTES, self.botones.0, self.cache.0, &mut p), p)?;
        let mut n = 0i32;
        let f: unsafe extern "system" fn(Obj, *mut i32) -> i32 = std::mem::transmute(metodo(lista.0, 3)); // get_Length
        if f(lista.0, &mut n) < 0 {
            return None;
        }
        let uno: unsafe extern "system" fn(Obj, i32, *mut Obj) -> i32 = std::mem::transmute(metodo(lista.0, 4)); // GetElement
        let mut v = Vec::new();
        for i in 0..n.clamp(0, 512) {
            p = std::ptr::null_mut();
            let Some(e) = obj(uno(lista.0, i, &mut p), p) else { continue };
            let mut r = RECT::default();
            let f: unsafe extern "system" fn(Obj, *mut RECT) -> i32 = std::mem::transmute(metodo(e.0, 75)); // get_CachedBoundingRectangle
            if f(e.0, &mut r) >= 0 && r.right > r.left && r.bottom > r.top {
                v.push(r);
            }
        }
        Some(v)
    }
}

pub type Lectura = Option<Vec<RECT>>;

/// Hilo que lee una ventana (la barra, el escritorio) cuando se le pide y avisa a la ventana `avisar` con el mensaje `msg` si algo cambio.
/// Al soltarlo, el hilo termina solo (no se espera por el).
pub struct Vigia {
    tx: Sender<usize>,
    datos: Arc<Mutex<Lectura>>,
    epoca: Arc<AtomicU64>,
}

impl Vigia {
    pub fn nuevo(avisar: HWND, msg: u32, tipo: i64) -> Vigia {
        let (tx, rx) = channel::<usize>();
        let datos: Arc<Mutex<Lectura>> = Arc::new(Mutex::new(None));
        let epoca: Arc<AtomicU64> = Arc::new(AtomicU64::new(0));
        let (salida, ep_hilo, avisar) = (datos.clone(), epoca.clone(), avisar as usize);
        let _ = std::thread::Builder::new().name("barra".into()).spawn(move || unsafe {
            if CoInitializeEx(std::ptr::null_mut(), 0) < 0 {
                return;
            }
            {
                let uia = Uia::nueva(tipo);
                while let Ok(mut h) = rx.recv() {
                    while let Ok(otro) = rx.try_recv() {
                        h = otro; // varias peticiones juntas: basta con una lectura
                    }
                    let ep = ep_hilo.load(Ordering::Acquire);
                    let nueva = uia.as_ref().and_then(|u| u.leer(h as HWND));
                    if ep_hilo.load(Ordering::Acquire) != ep {
                        continue; // la barra cambio de lado mientras leiamos: descartar coordenadas viejas
                    }
                    let cambio = salida.lock().map_or(false, |mut d| {
                        let c = *d != nueva;
                        *d = nueva;
                        c
                    });
                    if cambio {
                        PostMessageW(avisar as HWND, msg, 0, 0);
                    }
                }
            }
            CoUninitialize();
        });
        Vigia { tx, datos, epoca }
    }

    pub fn pedir(&self, barra: HWND) {
        let _ = self.tx.send(barra as usize);
    }

    pub fn lectura(&self) -> Lectura {
        self.datos.lock().ok().and_then(|d| d.clone())
    }

    /// Borra la ultima lectura e invalida cualquier lectura en vuelo para no aplicar botones de otra orientacion.
    pub fn limpiar(&self) {
        self.epoca.fetch_add(1, Ordering::Release);
        if let Ok(mut d) = self.datos.lock() {
            *d = None;
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Los iconos del escritorio como los ve el Mirador: `cargo test --release -- --ignored --nocapture iconos_del_escritorio`
    #[test]
    #[ignore = "lee el escritorio real"]
    fn iconos_del_escritorio() {
        unsafe {
            assert!(CoInitializeEx(std::ptr::null_mut(), 0) >= 0);
            let l = crate::lista_de_iconos().expect("lista");
            let todo = Uia::nueva(ELEMENTO).and_then(|u| u.leer(l));
            println!("iconos: {todo:?}");
        }
    }

    /// Diagnostico con la barra real: `cargo test --release -- --ignored --nocapture botones`
    #[test]
    #[ignore]
    fn botones_de_la_barra_real() {
        unsafe {
            assert!(CoInitializeEx(std::ptr::null_mut(), 0) >= 0);
            let u = Uia::nueva(BOTON).expect("UI Automation");
            let h = FindWindowW(w("Shell_TrayWnd").as_ptr(), std::ptr::null());
            let v = u.leer(h).expect("lectura");
            println!("{} botones: {v:?}", v.len());
            assert!(!v.is_empty() && v.iter().all(|b| b.left < b.right));
            let t = std::time::Instant::now();
            (0..20).for_each(|_| drop(u.leer(h)));
            println!("media por lectura: {:.2} ms", t.elapsed().as_secs_f64() * 50.0);
        }
    }
}
