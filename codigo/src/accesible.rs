//! Lectores de pantalla: las ventanas de Ascua se dibujan a mano, asi que Windows no sabe que controles tienen. Aqui se los
//! cuenta con su interfaz publica de accesibilidad (UI Automation): nombre, tipo, estado, sitio y como activarlos.
//! No se carga nada hasta que un lector pregunta.

use crate::com::{Guid, Obj};
use crate::win::*;
use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tipo {
    Boton,
    Interruptor(bool),
    /// Una entre varias.
    Opcion(bool),
    Pagina(bool),
    /// De 0 a 100.
    Nivel(f64),
    /// Para escribir; lo escrito va en el nombre.
    Campo,
}

pub struct Item {
    /// Mayor que 0 y fijo para cada control de la ventana.
    pub id: i32,
    pub nombre: String,
    pub tipo: Tipo,
    /// x, y, ancho y alto en pixeles de pantalla.
    pub lugar: [f64; 4],
    pub foco: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Orden {
    Pulsar,
    Enfocar,
    Poner(f64),
}

/// De donde salen los controles de una ventana y a quien se le pide que los use.
pub struct Fuente {
    /// Nombre de la ventana y sus controles; None si ya no existe.
    pub leer: unsafe fn(HWND) -> Option<(String, Vec<Item>)>,
    pub hacer: unsafe fn(HWND, i32, Orden),
}

const IID_BASE: Guid = Guid(0, 0, 0, [0xC0, 0, 0, 0, 0, 0, 0, 0x46]);
/// En el orden de `Elemento::tablas`.
const IID: [Guid; 7] = [
    Guid(0xd6dd68d1, 0x86fd, 0x4332, [0x86, 0x66, 0x9a, 0xbe, 0xde, 0xa2, 0xd2, 0x4c]), // IRawElementProviderSimple
    Guid(0xf7063da8, 0x8359, 0x439c, [0x92, 0x97, 0xbb, 0xc5, 0x29, 0x9a, 0x7d, 0x87]), // IRawElementProviderFragment
    Guid(0x620ce2a5, 0xab8f, 0x40a9, [0x86, 0xcb, 0xde, 0x3c, 0x75, 0x59, 0x9b, 0x58]), // IRawElementProviderFragmentRoot
    Guid(0x54fcb24b, 0xe18e, 0x47a2, [0xb4, 0xd3, 0xec, 0xcb, 0xe7, 0x75, 0x99, 0xa2]), // IInvokeProvider
    Guid(0x56d00bd0, 0xc4f4, 0x433c, [0xa8, 0x36, 0x1a, 0x52, 0xa5, 0x7e, 0x08, 0x92]), // IToggleProvider
    Guid(0x2acad808, 0xb2d4, 0x452d, [0xa4, 0x07, 0x91, 0xff, 0x1a, 0xd1, 0x67, 0xb2]), // ISelectionItemProvider
    Guid(0x36dc7aef, 0x33e6, 0x4691, [0xaf, 0xe1, 0x2b, 0xe7, 0x27, 0x4b, 0x3d, 0x33]), // IRangeValueProvider
];

const NO_ESTA: i32 = 0x8004_0201_u32 as i32; // UIA_E_ELEMENTNOTAVAILABLE
const SIN_INTERFAZ: i32 = 0x8000_4002_u32 as i32;
const RAIZ_UIA: i32 = -25;

#[repr(C)]
pub struct Variante {
    vt: u16,
    res: [u16; 3],
    valor: u64,
    extra: u64,
}

impl Variante {
    const NADA: Variante = Variante { vt: 0, res: [0; 3], valor: 0, extra: 0 };
    fn de(vt: u16, valor: u64) -> Variante {
        Variante { vt, valor, ..Self::NADA }
    }
    fn entero(v: i32) -> Variante {
        Self::de(3, v as u32 as u64)
    }
    fn si(v: bool) -> Variante {
        Self::de(11, if v { 0xFFFF } else { 0 })
    }
    fn real(v: f64) -> Variante {
        Self::de(5, v.to_bits())
    }
    unsafe fn texto(s: &str) -> Variante {
        Self::de(8, SysAllocString(w(s).as_ptr()) as u64)
    }
}

/// Un control (o la ventana, con id 0) visto por UI Automation. Cada interfaz es la direccion de una de sus tablas.
#[repr(C)]
struct Elemento {
    tablas: [*const c_void; 7],
    refs: AtomicU32,
    h: HWND,
    id: i32,
    f: &'static Fuente,
}

struct Tabla<const N: usize>([*const c_void; N]);
unsafe impl<const N: usize> Sync for Tabla<N> {}

macro_rules! tabla {
    ($nombre:ident, $i:literal, $n:literal, $($f:expr),*) => {
        static $nombre: Tabla<$n> = Tabla([preguntar::<$i> as *const c_void, sumar::<$i> as *const c_void, soltar::<$i> as *const c_void, $($f as *const c_void),*]);
    };
}
tabla!(T_SIMPLE, 0, 7, opciones, patron, propiedad, anfitrion);
tabla!(T_FRAGMENTO, 1, 9, navegar, identificador, rectangulo, sin_raices, enfocar, raiz);
tabla!(T_RAIZ, 2, 5, en_punto, con_foco);
tabla!(T_PULSAR, 3, 4, pulsar);
tabla!(T_ALTERNAR, 4, 5, alternar, alternado);
tabla!(T_ELEGIR, 5, 8, elegir, elegir, no_quitar, elegido, sin_grupo);
tabla!(T_NIVEL, 6, 10, poner, nivel, editable, maximo, minimo, paso, paso);

fn nuevo(h: HWND, id: i32, f: &'static Fuente) -> Obj {
    let tablas = [T_SIMPLE.0.as_ptr(), T_FRAGMENTO.0.as_ptr(), T_RAIZ.0.as_ptr(), T_PULSAR.0.as_ptr(), T_ALTERNAR.0.as_ptr(), T_ELEGIR.0.as_ptr(), T_NIVEL.0.as_ptr()].map(|p| p as *const c_void);
    Box::into_raw(Box::new(Elemento { tablas, refs: AtomicU32::new(1), h, id, f })) as Obj
}

unsafe fn este<const I: usize>(p: Obj) -> &'static Elemento {
    &*((p as *const *const c_void).sub(I) as *const Elemento)
}

/// La interfaz `I` de un elemento nuevo.
unsafe fn vista(e: &Elemento, id: i32, i: usize) -> Obj {
    (nuevo(e.h, id, e.f) as *mut *const c_void).add(i) as Obj
}

unsafe extern "system" fn preguntar<const I: usize>(p: Obj, iid: *const Guid, out: *mut Obj) -> i32 {
    let e = este::<I>(p);
    let i = if *iid == IID_BASE { Some(0) } else { IID.iter().position(|g| *g == *iid) }.filter(|i| match i {
        0 | 1 => true,
        2 => e.id == 0,
        _ => e.id != 0,
    });
    let Some(i) = i else {
        *out = null_mut();
        return SIN_INTERFAZ;
    };
    e.refs.fetch_add(1, Ordering::Relaxed);
    *out = (e as *const Elemento as *const *const c_void).add(i) as Obj;
    0
}

unsafe extern "system" fn sumar<const I: usize>(p: Obj) -> u32 {
    este::<I>(p).refs.fetch_add(1, Ordering::Relaxed) + 1
}

unsafe extern "system" fn soltar<const I: usize>(p: Obj) -> u32 {
    let e = este::<I>(p);
    let n = e.refs.fetch_sub(1, Ordering::AcqRel) - 1;
    if n == 0 {
        drop(Box::from_raw(e as *const Elemento as *mut Elemento));
    }
    n
}

unsafe fn item(e: &Elemento) -> Option<Item> {
    (e.f.leer)(e.h)?.1.into_iter().find(|i| i.id == e.id)
}

unsafe extern "system" fn opciones(_: Obj, out: *mut i32) -> i32 {
    *out = 1 | 0x20; // proveedor del programa; Windows llama siempre desde el hilo de las ventanas
    0
}

unsafe extern "system" fn patron(p: Obj, cual: i32, out: *mut Obj) -> i32 {
    *out = null_mut();
    let e = este::<0>(p);
    if e.id == 0 {
        return 0;
    }
    let Some(it) = item(e) else { return NO_ESTA };
    let i = match (cual, it.tipo) {
        (10000, Tipo::Boton) => 3,
        (10015, Tipo::Interruptor(_)) => 4,
        (10010, Tipo::Opcion(_) | Tipo::Pagina(_)) => 5,
        (10003, Tipo::Nivel(_)) => 6,
        _ => return 0,
    };
    *out = vista(e, e.id, i);
    0
}

unsafe extern "system" fn propiedad(p: Obj, cual: i32, out: *mut Variante) -> i32 {
    out.write(Variante::NADA);
    let e = este::<0>(p);
    let Some((ventana, items)) = (e.f.leer)(e.h) else { return NO_ESTA };
    if e.id == 0 {
        if cual == 30005 {
            out.write(Variante::texto(&ventana));
        }
        return 0; // lo demas de la ventana lo sabe Windows
    }
    let Some(it) = items.into_iter().find(|i| i.id == e.id) else { return NO_ESTA };
    out.write(match cual {
        30003 => Variante::entero(match it.tipo {
            Tipo::Boton => 50000,
            Tipo::Interruptor(_) => 50002,
            Tipo::Opcion(_) => 50013,
            Tipo::Pagina(_) => 50019,
            Tipo::Nivel(_) => 50015,
            Tipo::Campo => 50004,
        }),
        30005 => Variante::texto(&it.nombre),
        30008 => Variante::si(it.foco),
        30009 | 30010 | 30016 | 30017 => Variante::si(true),
        30011 => Variante::texto(&it.id.to_string()),
        _ => return 0,
    });
    0
}

unsafe extern "system" fn anfitrion(p: Obj, out: *mut Obj) -> i32 {
    *out = null_mut();
    let e = este::<0>(p);
    if e.id == 0 { UiaHostProviderFromHwnd(e.h, out) } else { 0 }
}

unsafe extern "system" fn navegar(p: Obj, hacia: i32, out: *mut Obj) -> i32 {
    *out = null_mut();
    let e = este::<1>(p);
    let Some((_, items)) = (e.f.leer)(e.h) else { return NO_ESTA };
    let lugar = items.iter().position(|i| i.id == e.id);
    let otro = match (hacia, e.id == 0) {
        (0, false) => {
            *out = vista(e, 0, 1);
            return 0;
        }
        (1, false) => lugar.map(|i| i + 1),
        (2, false) => lugar.and_then(|i| i.checked_sub(1)),
        (3, true) => Some(0),
        (4, true) => items.len().checked_sub(1),
        _ => None,
    };
    if let Some(i) = otro.and_then(|i| items.get(i)) {
        *out = vista(e, i.id, 1);
    }
    0
}

unsafe extern "system" fn identificador(p: Obj, out: *mut Obj) -> i32 {
    *out = null_mut();
    let e = este::<1>(p);
    if e.id != 0 {
        let lista = SafeArrayCreateVector(3, 0, 2);
        for (i, v) in [3, e.id].into_iter().enumerate() {
            SafeArrayPutElement(lista, &(i as i32), &v as *const i32 as *const c_void);
        }
        *out = lista;
    }
    0
}

unsafe extern "system" fn rectangulo(p: Obj, out: *mut [f64; 4]) -> i32 {
    out.write([0.0; 4]);
    let e = este::<1>(p);
    if e.id != 0 {
        let Some(it) = item(e) else { return NO_ESTA };
        out.write(it.lugar);
    }
    0
}

unsafe extern "system" fn sin_raices(_: Obj, out: *mut Obj) -> i32 {
    *out = null_mut();
    0
}

unsafe extern "system" fn enfocar(p: Obj) -> i32 {
    ordenar(este::<1>(p), Orden::Enfocar)
}

unsafe extern "system" fn raiz(p: Obj, out: *mut Obj) -> i32 {
    *out = vista(este::<1>(p), 0, 2);
    0
}

unsafe extern "system" fn en_punto(p: Obj, x: f64, y: f64, out: *mut Obj) -> i32 {
    *out = null_mut();
    let e = este::<2>(p);
    let Some((_, items)) = (e.f.leer)(e.h) else { return NO_ESTA };
    if let Some(i) = items.iter().rev().find(|i| x >= i.lugar[0] && x < i.lugar[0] + i.lugar[2] && y >= i.lugar[1] && y < i.lugar[1] + i.lugar[3]) {
        *out = vista(e, i.id, 1);
    }
    0
}

unsafe extern "system" fn con_foco(p: Obj, out: *mut Obj) -> i32 {
    *out = null_mut();
    let e = este::<2>(p);
    let Some((_, items)) = (e.f.leer)(e.h) else { return NO_ESTA };
    if let Some(i) = items.iter().find(|i| i.foco) {
        *out = vista(e, i.id, 1);
    }
    0
}

unsafe fn ordenar(e: &Elemento, o: Orden) -> i32 {
    if e.id == 0 {
        return 0;
    }
    if item(e).is_none() {
        return NO_ESTA;
    }
    (e.f.hacer)(e.h, e.id, o);
    0
}

unsafe extern "system" fn pulsar(p: Obj) -> i32 {
    ordenar(este::<3>(p), Orden::Pulsar)
}

unsafe extern "system" fn alternar(p: Obj) -> i32 {
    ordenar(este::<4>(p), Orden::Pulsar)
}

unsafe extern "system" fn alternado(p: Obj, out: *mut i32) -> i32 {
    let Some(it) = item(este::<4>(p)) else { return NO_ESTA };
    *out = (it.tipo == Tipo::Interruptor(true)) as i32;
    0
}

unsafe extern "system" fn elegir(p: Obj) -> i32 {
    ordenar(este::<5>(p), Orden::Pulsar)
}

unsafe extern "system" fn no_quitar(_: Obj) -> i32 {
    0x8013_1509_u32 as i32 // UIA_E_INVALIDOPERATION: siempre hay una elegida
}

unsafe extern "system" fn elegido(p: Obj, out: *mut BOOL) -> i32 {
    let Some(it) = item(este::<5>(p)) else { return NO_ESTA };
    *out = matches!(it.tipo, Tipo::Opcion(true) | Tipo::Pagina(true)) as BOOL;
    0
}

unsafe extern "system" fn sin_grupo(_: Obj, out: *mut Obj) -> i32 {
    *out = null_mut();
    0
}

unsafe extern "system" fn poner(p: Obj, v: f64) -> i32 {
    ordenar(este::<6>(p), Orden::Poner(if v.is_finite() { v.clamp(0.0, 100.0) } else { return 0x8007_0057_u32 as i32 }))
}

unsafe extern "system" fn nivel(p: Obj, out: *mut f64) -> i32 {
    let Some(it) = item(este::<6>(p)) else { return NO_ESTA };
    *out = if let Tipo::Nivel(v) = it.tipo { v } else { 0.0 };
    0
}

unsafe extern "system" fn editable(_: Obj, out: *mut BOOL) -> i32 {
    *out = 0; // no es de solo lectura
    0
}

unsafe extern "system" fn maximo(_: Obj, out: *mut f64) -> i32 {
    *out = 100.0;
    0
}

unsafe extern "system" fn minimo(_: Obj, out: *mut f64) -> i32 {
    *out = 0.0;
    0
}

unsafe extern "system" fn paso(_: Obj, out: *mut f64) -> i32 {
    *out = 2.0;
    0
}

/// true desde que un lector pregunto por primera vez.
static USADO: AtomicBool = AtomicBool::new(false);

/// Respuesta a WM_GETOBJECT; None si no preguntan por esta interfaz.
pub unsafe fn responder(h: HWND, wp: usize, lp: isize, f: &'static Fuente) -> Option<isize> {
    if lp as i32 != RAIZ_UIA {
        return None;
    }
    if !USADO.swap(true, Ordering::Relaxed) {
        OleInitialize(null_mut()); // las llamadas del lector entran por COM en este hilo
    }
    let r = nuevo(h, 0, f);
    let v = UiaReturnRawElementProvider(h, wp, lp, r);
    soltar::<0>(r);
    Some(v)
}

/// La ventana se destruye: Windows suelta lo que guardaba de ella.
pub unsafe fn olvidar(h: HWND) {
    if USADO.load(Ordering::Relaxed) {
        UiaReturnRawElementProvider(h, 0, 0, null_mut());
    }
}

/// Cuenta que el foco del teclado paso al control `id`.
pub unsafe fn foco(h: HWND, id: i32, f: &'static Fuente) {
    avisar(h, id, f, |p, _| UiaRaiseAutomationEvent(p, 20005));
}

/// Cuenta que se uso el control `id`: el lector dice como quedo.
pub unsafe fn cambio(h: HWND, id: i32, f: &'static Fuente) {
    avisar(h, id, f, |p, i| {
        // Un VARIANT por valor viaja como puntero a una copia.
        let dato = |que: i32, antes: Variante, ahora: Variante| UiaRaiseAutomationPropertyChangedEvent(p, que, &antes as *const Variante as *const c_void, &ahora as *const Variante as *const c_void);
        match i.tipo {
            Tipo::Interruptor(v) => dato(30086, Variante::entero(!v as i32), Variante::entero(v as i32)),
            Tipo::Nivel(v) => dato(30047, Variante::NADA, Variante::real(v)),
            Tipo::Opcion(true) | Tipo::Pagina(true) => UiaRaiseAutomationEvent(p, 20012),
            _ => 0,
        }
    });
}

unsafe fn avisar(h: HWND, id: i32, f: &'static Fuente, que: impl Fn(Obj, &Item) -> i32) {
    if !USADO.load(Ordering::Relaxed) || UiaClientsAreListening() == 0 {
        return;
    }
    if let Some(i) = (f.leer)(h).and_then(|v| v.1.into_iter().find(|i| i.id == id)) {
        let p = nuevo(h, id, f);
        que(p, &i);
        soltar::<0>(p);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::com::{metodo, Com};

    unsafe fn leer(h: HWND) -> Option<(String, Vec<Item>)> {
        (h as usize == 7).then(|| {
            let i = |id, tipo| Item { id, nombre: format!("n{id}"), tipo, lugar: [id as f64 * 100.0, 0.0, 50.0, 20.0], foco: id == 2 };
            ("Ventana".into(), vec![i(1, Tipo::Boton), i(2, Tipo::Interruptor(true)), i(3, Tipo::Nivel(40.0))])
        })
    }
    static HECHO: std::sync::Mutex<Vec<(i32, Orden)>> = std::sync::Mutex::new(Vec::new());
    unsafe fn hacer(_: HWND, id: i32, o: Orden) {
        HECHO.lock().unwrap().push((id, o));
    }
    static F: Fuente = Fuente { leer, hacer };

    unsafe fn como(o: &Com, i: usize) -> Option<Com> {
        crate::com::como(o, &IID[i])
    }
    unsafe fn ir(o: &Com, hacia: i32) -> Option<Com> {
        let mut p = null_mut();
        let f: unsafe extern "system" fn(Obj, i32, *mut Obj) -> i32 = std::mem::transmute(metodo(o.0, 3));
        crate::com::obj(f(o.0, hacia, &mut p), p)
    }
    unsafe fn dato(o: &Com, cual: i32) -> Variante {
        let mut v = Variante::NADA;
        let s = como(o, 0).unwrap();
        let f: unsafe extern "system" fn(Obj, i32, *mut Variante) -> i32 = std::mem::transmute(metodo(s.0, 5));
        assert_eq!(f(s.0, cual, &mut v), 0);
        v
    }

    #[test]
    fn se_recorre_y_se_usa_como_lo_haria_un_lector() {
        unsafe {
            let r = Com(nuevo(7 as HWND, 0, &F));
            let raiz = como(&r, 1).unwrap();
            assert!(como(&raiz, 2).is_some() && como(&raiz, 3).is_none());
            let mut v = vec![ir(&raiz, 3).unwrap()];
            while let Some(s) = ir(v.last().unwrap(), 1) {
                v.push(s);
            }
            assert_eq!(v.iter().map(|o| dato(o, 30003).valor).collect::<Vec<_>>(), [50000, 50002, 50015]);
            assert_eq!(v.iter().map(|o| dato(o, 30008).valor).collect::<Vec<_>>(), [0, 0xFFFF, 0]);
            assert!(ir(&v[0], 2).is_none() && dato(&ir(&v[1], 2).unwrap(), 30003).valor == 50000 && como(&ir(&v[1], 0).unwrap(), 2).is_some());
            // Solo ofrece lo que cada control sabe hacer.
            let patron = |o: &Com, cual| {
                let mut p = null_mut();
                let s = como(o, 0).unwrap();
                let f: unsafe extern "system" fn(Obj, i32, *mut Obj) -> i32 = std::mem::transmute(metodo(s.0, 4));
                crate::com::obj(f(s.0, cual, &mut p), p)
            };
            assert!(patron(&v[0], 10015).is_none() && patron(&v[1], 10000).is_none());
            let f: unsafe extern "system" fn(Obj) -> i32 = std::mem::transmute(metodo(patron(&v[1], 10015).unwrap().0, 3));
            assert_eq!(f(patron(&v[1], 10015).unwrap().0), 0);
            let n = patron(&v[2], 10003).unwrap();
            let f: unsafe extern "system" fn(Obj, f64) -> i32 = std::mem::transmute(metodo(n.0, 3));
            assert!(f(n.0, 250.0) == 0 && f(n.0, f64::NAN) != 0);
            assert_eq!(*HECHO.lock().unwrap(), [(2, Orden::Pulsar), (3, Orden::Poner(100.0))]);
            // Una ventana que ya no esta lo dice, no falla.
            let muerta = Com(nuevo(8 as HWND, 1, &F));
            let mut x = Variante::NADA;
            let f: unsafe extern "system" fn(Obj, i32, *mut Variante) -> i32 = std::mem::transmute(metodo(muerta.0, 5));
            assert_eq!(f(muerta.0, 30005, &mut x), NO_ESTA);
        }
    }
}
