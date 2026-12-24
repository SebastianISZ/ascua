//! Canal entre el ayudante elevado (`ascua-placa.exe`, que lee el chip de la placa ASUS) y Ascua, que no es
//! administrador: 24 bytes de memoria compartida en un solo sentido. El ayudante no acepta ordenes por ella.
//! Cualquier proceso de la sesion podria crear un mapeo con el mismo nombre: por eso las cifras se validan.

use std::ffi::c_void;

const NOMBRE: &str = "Local\\AscuaPlaca1";
const MAGIC: u32 = 0x3150_4341; // "ACP1"
const CADUCA_MS: u64 = 6000;
const TAM: usize = std::mem::size_of::<Canal>();

#[repr(C)]
#[derive(Clone, Copy)]
struct Canal {
    magic: u32,
    temp_decimas: u32,
    rpm: u32,
    _reserva: u32,
    tic: u64,
}

/// 0 = sin dato.
#[derive(Default, Debug, Clone, Copy, PartialEq)]
pub struct Lectura {
    pub cpu_temp: f64,
    pub cpu_rpm: f64,
}

#[link(name = "kernel32")]
extern "system" {
    fn OpenFileMappingW(acceso: u32, hereda: i32, nombre: *const u16) -> *mut c_void;
    fn CreateFileMappingW(f: isize, attr: *const c_void, proteccion: u32, alto: u32, bajo: u32, nombre: *const u16) -> *mut c_void;
    fn MapViewOfFile(h: *mut c_void, acceso: u32, alto: u32, bajo: u32, bytes: usize) -> *mut c_void;
    fn UnmapViewOfFile(base: *const c_void) -> i32;
    fn CloseHandle(h: *mut c_void) -> i32;
    fn GetLastError() -> u32;
    fn GetTickCount64() -> u64;
}

fn nombre() -> Vec<u16> {
    NOMBRE.encode_utf16().chain(std::iter::once(0)).collect()
}

fn interpretar(c: Canal, ahora: u64) -> Lectura {
    if c.magic != MAGIC || ahora.saturating_sub(c.tic) > CADUCA_MS {
        return Lectura::default();
    }
    Lectura {
        cpu_temp: if (10..=1250).contains(&c.temp_decimas) { c.temp_decimas as f64 / 10.0 } else { 0.0 },
        cpu_rpm: if c.rpm <= 20_000 { c.rpm as f64 } else { 0.0 },
    }
}

#[allow(dead_code)] // lo usa Ascua; el ayudante solo escribe
pub fn leer() -> Lectura {
    unsafe {
        let h = OpenFileMappingW(0x0004, 0, nombre().as_ptr()); // FILE_MAP_READ
        if h.is_null() {
            return Lectura::default();
        }
        let p = MapViewOfFile(h, 0x0004, 0, 0, TAM);
        let r = if p.is_null() { Lectura::default() } else { interpretar(std::ptr::read_volatile(p as *const Canal), GetTickCount64()) };
        if !p.is_null() {
            UnmapViewOfFile(p);
        }
        CloseHandle(h);
        r
    }
}

/// Lado que publica: guarda el handle y la vista y los libera en `Drop`.
#[allow(dead_code)] // solo lo usa ascua-placa
pub struct Escritor {
    ptr: *mut Canal,
    handle: *mut c_void,
}

#[allow(dead_code)]
impl Escritor {
    /// None si ya hay otro ayudante publicando.
    pub fn crear() -> Option<Escritor> {
        unsafe {
            let h = CreateFileMappingW(-1, std::ptr::null(), 0x04, 0, TAM as u32, nombre().as_ptr()); // PAGE_READWRITE
            if h.is_null() {
                return None;
            }
            if GetLastError() == 183 {
                CloseHandle(h);
                return None;
            }
            let p = MapViewOfFile(h, 0x0002, 0, 0, TAM); // FILE_MAP_WRITE
            if p.is_null() {
                CloseHandle(h);
                None
            } else {
                Some(Escritor { ptr: p as *mut Canal, handle: h })
            }
        }
    }

    pub fn publicar(&self, temp: f64, rpm: f64) {
        unsafe {
            let c = Canal { magic: MAGIC, temp_decimas: (temp * 10.0).round() as u32, rpm: rpm as u32, _reserva: 0, tic: GetTickCount64() };
            std::ptr::write_volatile(self.ptr, c);
        }
    }
}

impl Drop for Escritor {
    fn drop(&mut self) {
        unsafe {
            if !self.ptr.is_null() {
                UnmapViewOfFile(self.ptr as *const c_void);
            }
            if !self.handle.is_null() {
                CloseHandle(self.handle);
            }
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn descarta_datos_viejos_ajenos_o_imposibles() {
        let bueno = Canal { magic: MAGIC, temp_decimas: 485, rpm: 1448, _reserva: 0, tic: 10_000 };
        assert_eq!(interpretar(bueno, 11_000), Lectura { cpu_temp: 48.5, cpu_rpm: 1448.0 });
        assert_eq!(interpretar(bueno, 30_000), Lectura::default());
        assert_eq!(interpretar(Canal { magic: 1, ..bueno }, 11_000), Lectura::default());
        assert_eq!(interpretar(Canal { temp_decimas: 9000, rpm: 99_999, ..bueno }, 11_000), Lectura::default());
        assert_eq!(TAM, 24);
    }
}
