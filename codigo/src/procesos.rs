//! Procesos que mas procesador usan, con una sola llamada a Windows (la que usa el Administrador de tareas).
//! Sustituye al contador `Process(*)` de PDH, que con cientos de procesos abiertos era lo mas caro de cada lectura.
//! Solo lee; el resultado se trata como dato externo: cada desplazamiento se comprueba antes de usarse.

use std::collections::HashMap;
use std::ffi::c_void;
use std::time::Instant;

#[link(name = "ntdll")]
extern "system" {
    fn NtQuerySystemInformation(clase: i32, datos: *mut c_void, tam: u32, devuelto: *mut u32) -> i32;
}
const CLASE_PROCESOS: i32 = 5;
const FALTA_ESPACIO: i32 = 0xC000_0004u32 as i32;
const TOPE: usize = 64 * 1024 * 1024;

// Desplazamientos de SYSTEM_PROCESS_INFORMATION en 64 bits.
const D_CREADO: usize = 32;
const D_USUARIO: usize = 40;
const D_NUCLEO: usize = 48;
const D_NOMBRE_LARGO: usize = 56;
const D_NOMBRE: usize = 64;
const D_PID: usize = 80;
const MINIMO: usize = 88;

/// Un proceso de la lista: identidad (pid y hora de creacion, porque Windows reutiliza los pid), nombre y tiempo de CPU.
struct Entrada<'a> {
    id: (u64, u64),
    nombre: &'a [u16],
    tiempo: u64, // unidades de 100 ns
}

#[derive(Default)]
pub struct Procesos {
    buf: Vec<u64>,
    antes: HashMap<(u64, u64), u64>,
    cuando: Option<Instant>,
}

impl Procesos {
    /// Los `n` programas con mas uso desde la lectura anterior, en % de toda la maquina. `None` en la primera lectura.
    pub fn leer(&mut self, nucleos: f64, n: usize) -> Option<Vec<(String, f64)>> {
        let bytes = self.pedir()?;
        let ahora = Instant::now();
        let paso = self.cuando.map(|t| ahora.duration_since(t).as_secs_f64() * 1e7);
        let mut nuevo = HashMap::with_capacity(self.antes.len() + 32);
        let mut suma: HashMap<&[u16], u64> = HashMap::new();
        // SAFETY: `buf` tiene al menos `bytes` bytes inicializados y no cambia mientras viven las entradas.
        let datos = unsafe { std::slice::from_raw_parts(self.buf.as_ptr() as *const u8, bytes) };
        recorrer(datos, |e| {
            if let Some(a) = self.antes.get(&e.id) {
                let d = e.tiempo.saturating_sub(*a);
                if d > 0 {
                    *suma.entry(e.nombre).or_insert(0) += d;
                }
            }
            nuevo.insert(e.id, e.tiempo);
        });
        let sal = paso.filter(|p| *p > 0.0).map(|p| {
            let mut v: Vec<(&[u16], u64)> = suma.into_iter().collect();
            v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
            v.truncate(n);
            v.into_iter().map(|(k, d)| (sin_extension(&String::from_utf16_lossy(k)), (d as f64 / p / nucleos * 100.0).clamp(0.0, 100.0))).collect()
        });
        self.antes = nuevo;
        self.cuando = Some(ahora);
        sal
    }

    /// Olvida la referencia: la siguiente lectura no promedia el tiempo que el panel estuvo en pausa.
    pub fn olvidar(&mut self) {
        self.antes.clear();
        self.cuando = None;
    }

    fn pedir(&mut self) -> Option<usize> {
        for _ in 0..4 {
            let tam = self.buf.len() * 8;
            let mut hecho = 0u32;
            let r = unsafe { NtQuerySystemInformation(CLASE_PROCESOS, self.buf.as_mut_ptr() as *mut c_void, tam as u32, &mut hecho) };
            if r == 0 {
                return Some((hecho as usize).min(tam));
            }
            // Falta espacio: se amplia con margen, porque entre llamadas pueden abrirse procesos.
            let pide = hecho as usize + 64 * 1024;
            if r != FALTA_ESPACIO || pide > TOPE {
                return None;
            }
            self.buf = vec![0; pide.div_ceil(8)];
        }
        None
    }
}

pub fn sin_extension(n: &str) -> String {
    match n.len().checked_sub(4) {
        Some(i) if n.is_char_boundary(i) && n[i..].eq_ignore_ascii_case(".exe") => n[..i].to_string(),
        _ => n.to_string(),
    }
}

/// Recorre la lista enlazada. Se detiene ante cualquier tamano o desplazamiento que no cuadre.
fn recorrer<'a>(d: &'a [u8], mut f: impl FnMut(Entrada<'a>)) {
    let base = d.as_ptr() as usize;
    let u64_en = |i: usize| u64::from_le_bytes(d[i..i + 8].try_into().unwrap());
    let mut i = 0usize;
    while i.checked_add(MINIMO).map_or(false, |fin| fin <= d.len()) {
        let sig = u32::from_le_bytes(d[i..i + 4].try_into().unwrap()) as usize;
        let largo = u16::from_le_bytes([d[i + D_NOMBRE_LARGO], d[i + D_NOMBRE_LARGO + 1]]) as usize;
        let pid = u64_en(i + D_PID);
        // El nombre apunta dentro del mismo bloque; fuera de el, o desalineado, no se lee.
        let ini = (u64_en(i + D_NOMBRE) as usize).wrapping_sub(base);
        let nombre: &'a [u16] = if largo > 0 && largo % 2 == 0 && ini % 2 == 0 && ini.checked_add(largo).map_or(false, |fin| fin <= d.len()) {
            // SAFETY: rango y alineacion comprobados arriba (la base esta alineada a 8).
            unsafe { std::slice::from_raw_parts(d.as_ptr().add(ini) as *const u16, largo / 2) }
        } else {
            &[]
        };
        if pid != 0 && !nombre.is_empty() {
            f(Entrada { id: (pid, u64_en(i + D_CREADO)), nombre, tiempo: u64_en(i + D_USUARIO).saturating_add(u64_en(i + D_NUCLEO)) });
        }
        if sig < MINIMO {
            break; // 0 = ultimo; cualquier otro valor tan pequeno es un dato roto
        }
        i = match i.checked_add(sig) {
            Some(x) => x,
            None => break,
        };
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_ve_a_si_mismo_trabajando() {
        let mut p = Procesos::default();
        assert!(p.leer(1.0, 5).is_none(), "la primera lectura solo es referencia");
        let t = Instant::now();
        let mut x = 0u64;
        while t.elapsed().as_millis() < 300 {
            x = std::hint::black_box(x.wrapping_mul(31).wrapping_add(7));
        }
        let v = p.leer(1.0, 4000).expect("segunda lectura");
        let yo = std::env::current_exe().unwrap().file_stem().unwrap().to_string_lossy().to_string();
        let uso = v.iter().find(|e| e.0 == yo).map_or(0.0, |e| e.1);
        assert!(uso > 30.0, "{yo}: {uso}");
        assert!(v.windows(2).all(|w| w[0].1 >= w[1].1));
        p.olvidar();
        assert!(p.leer(1.0, 5).is_none());
    }

    #[test]
    fn datos_rotos_no_rompen_nada() {
        let mut n = 0;
        recorrer(&[], |_| n += 1);
        recorrer(&[0xFF; 40], |_| n += 1);
        let lleno = vec![u64::MAX; 64];
        recorrer(unsafe { std::slice::from_raw_parts(lleno.as_ptr() as *const u8, 512) }, |_| n += 1);
        assert_eq!(n, 0);
        assert_eq!(sin_extension("Chrome.EXE"), "Chrome");
        assert_eq!(sin_extension("ñ.x"), "ñ.x");
        assert_eq!(sin_extension(""), "");
    }
}
