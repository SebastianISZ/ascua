//! Lo minimo para usar objetos COM de Windows sin dependencias: identificadores, tabla de metodos y liberacion.

use crate::win::CoCreateInstance;
use std::ffi::c_void;

pub type Obj = *mut c_void;

#[repr(C)]
#[derive(PartialEq)]
pub struct Guid(pub u32, pub u16, pub u16, pub [u8; 8]);

impl Guid {
    pub fn ptr(&self) -> *const c_void {
        self as *const Guid as *const c_void
    }
}

/// Objeto COM: se suelta solo.
pub struct Com(pub Obj);
impl Drop for Com {
    fn drop(&mut self) {
        unsafe {
            let f: unsafe extern "system" fn(Obj) -> u32 = std::mem::transmute(metodo(self.0, 2));
            f(self.0);
        }
    }
}

/// Direccion del metodo `i` de la tabla del objeto (0 QueryInterface, 1 AddRef, 2 Release).
pub unsafe fn metodo(o: Obj, i: usize) -> *const c_void {
    *(*(o as *const *const *const c_void)).add(i)
}

/// Resultado de una llamada que devuelve un objeto: None si fallo.
pub fn obj(r: i32, p: Obj) -> Option<Com> {
    (r >= 0 && !p.is_null()).then(|| Com(p))
}

/// Crea un objeto de Windows; `contexto` 1 dentro del proceso, 23 cualquiera.
pub unsafe fn crear(clase: &Guid, interfaz: &Guid, contexto: u32) -> Option<Com> {
    let mut p: Obj = std::ptr::null_mut();
    let r = CoCreateInstance(clase.ptr(), std::ptr::null_mut(), contexto, interfaz.ptr(), &mut p);
    obj(r, p)
}

/// El mismo objeto visto con otra interfaz.
pub unsafe fn como(o: &Com, interfaz: &Guid) -> Option<Com> {
    let mut p: Obj = std::ptr::null_mut();
    let f: unsafe extern "system" fn(Obj, *const c_void, *mut Obj) -> i32 = std::mem::transmute(metodo(o.0, 0));
    obj(f(o.0, interfaz.ptr(), &mut p), p)
}
