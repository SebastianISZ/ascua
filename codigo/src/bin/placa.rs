//! Ayudante elevado de Ascua: lee la temperatura y el ventilador del procesador en el chip de la placa (Nuvoton
//! NCT6798D) por la interfaz ACPI-WMI que trae la propia ASUS, sin controladores ni programas de terceros.
//! SOLO LECTURA: usa unicamente los metodos RSIO (identificar el chip) y RHWM (leer un registro).
//! Uso: ascua-placa.exe <pid de Ascua>   (como administrador). Termina cuando termina Ascua.
//!      ascua-placa.exe --sesion         lo lanza la tarea de Windows que crea el instalador; dura toda la sesion.
#![windows_subsystem = "windows"]

#[path = "../placa.rs"]
mod placa;

use std::ffi::c_void;
use std::time::Duration;

#[repr(C)]
struct Guid(u32, u16, u16, [u8; 8]);

/// Clase WMI `ASUSHW` de root\wmi.
const ASUSHW: Guid = Guid(0x4667_47a0, 0x70ec, 0x11de, [0x8a, 0x39, 0x08, 0x00, 0x20, 0x0c, 0x9a, 0x66]);
const RSIO: u32 = 0x5253_494F; // entradas: LDN, indice
const RHWM: u32 = 0x5248_574D; // entradas: banco, indice
const NCT6798: u16 = 0xD428;

#[link(name = "advapi32")]
extern "system" {
    fn WmiOpenBlock(guid: *const Guid, acceso: u32, h: *mut *mut c_void) -> u32;
    fn WmiQueryAllDataW(h: *mut c_void, tam: *mut u32, datos: *mut u8) -> u32;
    fn WmiExecuteMethodW(h: *mut c_void, instancia: *const u16, metodo: u32, tam_in: u32, entrada: *const u8, tam_out: *mut u32, salida: *mut u8) -> u32;
}
#[link(name = "kernel32")]
extern "system" {
    fn OpenProcess(acceso: u32, hereda: i32, pid: u32) -> *mut c_void;
    fn WaitForSingleObject(h: *mut c_void, ms: u32) -> u32;
    fn CreateMutexW(attr: *const c_void, inicial: i32, nombre: *const u16) -> *mut c_void;
    fn ReleaseMutex(h: *mut c_void) -> i32;
    fn CloseHandle(h: *mut c_void) -> i32;
}
#[link(name = "user32")]
extern "system" {
    fn FindWindowW(clase: *const u16, titulo: *const u16) -> *mut c_void;
    fn GetWindowThreadProcessId(h: *mut c_void, pid: *mut u32) -> u32;
    fn MessageBoxW(h: *mut c_void, texto: *const u16, titulo: *const u16, tipo: u32) -> i32;
}

struct Chip {
    h: *mut c_void,
    instancia: Vec<u16>,
}

/// Nombre de la primera instancia dentro de la respuesta WNODE_ALL_DATA (terminado en cero). Con limites estrictos.
fn primera_instancia(b: &[u8]) -> Option<Vec<u16>> {
    let u32_en = |o: usize| Some(u32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?) as usize);
    if u32_en(52)? == 0 {
        return None;
    }
    let o = u32_en(u32_en(56)?)?;
    let n = u16::from_le_bytes(b.get(o..o + 2)?.try_into().ok()?) as usize;
    let mut s: Vec<u16> = b.get(o + 2..o + 2 + n)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    s.push(0);
    Some(s)
}

impl Chip {
    fn abrir() -> Option<Chip> {
        unsafe {
            let mut h = std::ptr::null_mut();
            if WmiOpenBlock(&ASUSHW, 0x0011, &mut h) != 0 {
                return None; // sin permiso, o la placa no es ASUS
            }
            let mut tam = 4096u32;
            let mut b = vec![0u8; tam as usize];
            if WmiQueryAllDataW(h, &mut tam, b.as_mut_ptr()) != 0 {
                return None;
            }
            let chip = Chip { h, instancia: primera_instancia(&b)? };
            let id = (chip.llamar(RSIO, 0, 0x20)? as u16) << 8 | chip.llamar(RSIO, 0, 0x21)? as u16;
            // Otro chip tendria otros registros: mejor no publicar nada que publicar cifras falsas.
            (id & 0xFFF8 == NCT6798).then_some(chip)
        }
    }

    fn llamar(&self, metodo: u32, a: u8, b: u8) -> Option<u8> {
        let entrada = [a, b];
        let mut salida = [0u8; 8];
        let mut tam = salida.len() as u32;
        let r = unsafe { WmiExecuteMethodW(self.h, self.instancia.as_ptr(), metodo, 2, entrada.as_ptr(), &mut tam, salida.as_mut_ptr()) };
        (r == 0 && tam >= 1).then_some(salida[0])
    }

    fn registro(&self, r: u16) -> Option<u8> {
        self.llamar(RHWM, (r >> 8) as u8, r as u8)
    }

    /// TSI0: la temperatura que el procesador informa a la placa (la Tctl), en pasos de 1/8 de grado.
    fn temperatura(&self) -> Option<f64> {
        let (entero, fraccion) = (self.registro(0x409)?, self.registro(0x40A)?);
        (entero > 0 && entero < 125).then(|| entero as f64 + (fraccion >> 5) as f64 / 8.0)
    }

    /// Ventilador del procesador (FAN2 del chip), en RPM. Se relee el byte alto para no mezclar dos momentos.
    fn ventilador(&self) -> Option<f64> {
        for _ in 0..3 {
            let (alto, bajo) = (self.registro(0x4C2)?, self.registro(0x4C3)?);
            if self.registro(0x4C2)? == alto {
                return Some(((alto as u32) << 8 | bajo as u32) as f64);
            }
        }
        None
    }
}

fn aviso(texto: &str) {
    let w = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    unsafe {
        MessageBoxW(std::ptr::null_mut(), w(texto).as_ptr(), w("Ascua").as_ptr(), 0x30);
    }
}

/// Proceso de Ascua que tiene abierta su ventana. De ella solo se toma el proceso al que hay que esperar.
fn buscar_ascua() -> Option<*mut c_void> {
    let clase: Vec<u16> = "AscuaVentana".encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let v = FindWindowW(clase.as_ptr(), std::ptr::null());
        let mut pid = 0u32;
        if v.is_null() || GetWindowThreadProcessId(v, &mut pid) == 0 {
            return None;
        }
        abrir_proceso(pid)
    }
}

fn abrir_proceso(pid: u32) -> Option<*mut c_void> {
    let h = unsafe { OpenProcess(0x0010_0000, 0, pid) }; // SYNCHRONIZE
    (!h.is_null()).then_some(h)
}

/// Publica cada 2 s mientras viva el proceso `h`.
fn acompanar(h: *mut c_void, canal: &placa::Escritor, chip: &Chip, turno: *mut c_void) {
    loop {
        // 0 = turno propio, 0x80 = lo abandono otro proceso; sin turno se salta esta lectura.
        let mio = !turno.is_null() && matches!(unsafe { WaitForSingleObject(turno, 500) }, 0 | 0x80);
        if mio || turno.is_null() {
            canal.publicar(chip.temperatura().unwrap_or(0.0), chip.ventilador().unwrap_or(0.0));
        }
        if mio {
            unsafe { ReleaseMutex(turno) };
        }
        if unsafe { WaitForSingleObject(h, 2000) } != 0x102 {
            return; // Ascua se cerro (o no se puede vigilar)
        }
    }
}

fn main() {
    let arg = std::env::args().nth(1).unwrap_or_default();
    let sesion = arg == "--sesion";
    let padre = arg.parse::<u32>().ok().and_then(abrir_proceso);
    if !sesion && padre.is_none() {
        return;
    }
    let Some(canal) = placa::Escritor::crear() else { return };
    // Recien iniciada la sesion, la interfaz de la placa puede tardar: se insiste un minuto. Desde el menu, un solo intento.
    let intentos = if sesion { 12 } else { 1 };
    let chip = (0..intentos).find_map(|i| {
        if i > 0 {
            std::thread::sleep(Duration::from_secs(5));
        }
        Chip::abrir()
    });
    let Some(chip) = chip else {
        if !sesion {
            aviso("No se pudieron leer los sensores de la placa. Solo funciona en placas ASUS con chip NCT6798D y como administrador.");
        }
        return;
    };
    // Turno compartido con los demas lectores del chip (HWiNFO, programas de disipadores): evita lecturas cruzadas.
    let nombre: Vec<u16> = "Global\\Access_ISABUS.HTP.Method".encode_utf16().chain(std::iter::once(0)).collect();
    let turno = unsafe { CreateMutexW(std::ptr::null(), 0, nombre.as_ptr()) };
    if let Some(h) = padre {
        return acompanar(h, &canal, &chip, turno);
    }
    // Sesion: acompana a Ascua cada vez que se abra. Con Ascua cerrada no toca el chip.
    loop {
        if let Some(h) = buscar_ascua() {
            acompanar(h, &canal, &chip, turno);
            unsafe { CloseHandle(h) };
        }
        std::thread::sleep(Duration::from_secs(3));
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn saca_el_nombre_de_instancia_y_rechaza_respuestas_rotas() {
        let mut b = vec![0u8; 100];
        b[52] = 1;
        b[56] = 64;
        b[64] = 68;
        b[68] = 4;
        b[70] = b'A';
        b[72] = b'B';
        assert_eq!(primera_instancia(&b), Some(vec![b'A' as u16, b'B' as u16, 0]));
        b[68] = 200; // longitud que se sale del bloque
        assert_eq!(primera_instancia(&b), None);
        assert_eq!(primera_instancia(&[0u8; 10]), None);
    }
}
