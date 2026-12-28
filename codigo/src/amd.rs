//! Temperatura del procesador en las APU AMD por ADL, la biblioteca publica que instala el controlador grafico
//! (`atiadlxx.dll`): sin administrador, sin controladores propios y sin otros programas.
//! Numero de sensor segun `ADL_PMLOG_SENSORS` del SDK de AMD (adl_defines.h, licencia MIT).
//! Medido contra HWiNFO en un Ryzen 5 5600GT (60 muestras): sigue la media de los nucleos (error medio 3,5 C),
//! no la Tctl, que marca de 13 a 17 C mas. Por eso el panel la rotula "nucleos".

use crate::win::{FreeLibrary, GetProcAddress, LoadLibraryExW, HANDLE, LOAD_LIBRARY_SEARCH_SYSTEM32};
use std::ffi::c_void;

const SENSORES: usize = 256;
const TEMPERATURE_EDGE: usize = 8; // la "GPU Temperature" de HWiNFO
const TEMPERATURE_CPU: usize = 32;

#[repr(C)]
#[derive(Clone, Copy)]
struct Sensor {
    soportado: i32,
    valor: i32,
}

#[repr(C)]
struct Registro {
    tam: i32,
    sensores: [Sensor; SENSORES],
}

type Reservar = unsafe extern "system" fn(i32) -> *mut c_void;
type Crear = unsafe extern "system" fn(Reservar, i32, *mut *mut c_void) -> i32;
type Destruir = unsafe extern "system" fn(*mut c_void) -> i32;
type Consultar = unsafe extern "system" fn(*mut c_void, i32, *mut Registro) -> i32;

extern "C" {
    fn malloc(n: usize) -> *mut c_void;
}

unsafe extern "system" fn reservar(n: i32) -> *mut c_void {
    malloc(n.max(0) as usize)
}

pub struct Amd {
    dll: HANDLE,
    contexto: *mut c_void,
    destruir: Option<Destruir>,
    consultar: Consultar,
    adaptador: i32,
}

impl Drop for Amd {
    fn drop(&mut self) {
        unsafe {
            if !self.contexto.is_null() {
                if let Some(d) = self.destruir {
                    let _ = d(self.contexto);
                }
                self.contexto = std::ptr::null_mut();
            }
            if !self.dll.is_null() {
                FreeLibrary(self.dll);
                self.dll = std::ptr::null_mut();
            }
        }
    }
}

impl Amd {
    /// None si el equipo no tiene el controlador de AMD o su grafica no informa la temperatura del procesador.
    pub fn abrir() -> Option<Amd> {
        unsafe {
            let dll: Vec<u16> = "atiadlxx.dll\0".encode_utf16().collect();
            let h = LoadLibraryExW(dll.as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
            if h.is_null() {
                return None;
            }
            let crear = GetProcAddress(h, b"ADL2_Main_Control_Create\0".as_ptr());
            let destruir = GetProcAddress(h, b"ADL2_Main_Control_Destroy\0".as_ptr());
            let consultar = GetProcAddress(h, b"ADL2_New_QueryPMLogData_Get\0".as_ptr());
            if crear.is_null() || consultar.is_null() {
                FreeLibrary(h);
                return None;
            }
            let crear: Crear = std::mem::transmute(crear);
            let destruir: Option<Destruir> = (!destruir.is_null()).then(|| std::mem::transmute(destruir));
            let mut amd = Amd {
                dll: h,
                contexto: std::ptr::null_mut(),
                destruir,
                consultar: std::mem::transmute(consultar),
                adaptador: 0,
            };
            if crear(reservar, 1, &mut amd.contexto) != 0 {
                return None; // Drop libera `dll`
            }
            // Una misma grafica aparece como varios adaptadores (uno por salida): sirve el primero que responda.
            amd.adaptador = (0..32).find(|a| {
                amd.adaptador = *a;
                amd.temperatura() > 0.0
            })?; // Si no responde ninguno, Drop destruye `contexto` y libera `dll`
            Some(amd)
        }
    }

    /// Temperatura del procesador en grados Celsius, o 0 si no hay dato.
    pub fn temperatura(&self) -> f64 {
        self.leer(TEMPERATURE_CPU)
    }

    /// Temperatura de la grafica integrada en grados Celsius, o 0 si no hay dato.
    pub fn grafica(&self) -> f64 {
        self.leer(TEMPERATURE_EDGE)
    }

    fn leer(&self, sensor: usize) -> f64 {
        let mut r = Registro { tam: std::mem::size_of::<Registro>() as i32, sensores: [Sensor { soportado: 0, valor: 0 }; SENSORES] };
        if unsafe { (self.consultar)(self.contexto, self.adaptador, &mut r) } != 0 {
            return 0.0;
        }
        temperatura_de(&r, sensor)
    }
}

fn temperatura_de(r: &Registro, sensor: usize) -> f64 {
    let s = r.sensores[sensor];
    if s.soportado != 0 && (1..=125).contains(&s.valor) {
        s.valor as f64
    } else {
        0.0
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn solo_acepta_temperaturas_soportadas_y_posibles() {
        let mut r = Registro { tam: 0, sensores: [Sensor { soportado: 0, valor: 0 }; SENSORES] };
        assert_eq!(temperatura_de(&r, TEMPERATURE_CPU), 0.0);
        r.sensores[TEMPERATURE_CPU] = Sensor { soportado: 1, valor: 46 };
        assert_eq!(temperatura_de(&r, TEMPERATURE_CPU), 46.0);
        assert_eq!(temperatura_de(&r, TEMPERATURE_EDGE), 0.0);
        for malo in [0, -5, 400] {
            r.sensores[TEMPERATURE_CPU].valor = malo;
            assert_eq!(temperatura_de(&r, TEMPERATURE_CPU), 0.0);
        }
        assert_eq!(std::mem::size_of::<Registro>(), 2052);
    }
}
