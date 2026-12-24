//! Lector de sensores de HWiNFO por memoria compartida (solo lectura, sin dependencias).
//! HWiNFO publica sus lecturas en `Global\HWiNFO_SENS_SM2` si se activa "Shared Memory Support" en sus ajustes.
//! El formato no es documentado de forma publica: aqui se lee con validacion estricta (cabecera, limites,
//! tamanos) y se verifica contra la memoria real, porque cualquier proceso local podria crear un mapeo falso.

use std::ffi::c_void;

const MAGIC: u32 = 0x5369_5748; // "HWiS" en bytes
const CABECERA: usize = 0x2C;
const MIN_ENTRADA: usize = 0x13C;
const MIN_SENSOR: usize = 0x88;
const MAX_ELEMENTOS: usize = 4096;

#[repr(C)]
struct InfoRegion {
    base: *mut c_void,
    asignacion: *mut c_void,
    opciones: u32,
    _pad: u32,
    tam_region: usize,
    estado: u32,
    proteccion: u32,
    tipo: u32,
    _pad2: u32,
}

#[link(name = "kernel32")]
extern "system" {
    fn OpenFileMappingW(acceso: u32, hereda: i32, nombre: *const u16) -> *mut c_void;
    fn MapViewOfFile(h: *mut c_void, acceso: u32, alto: u32, bajo: u32, bytes: usize) -> *mut c_void;
    fn UnmapViewOfFile(base: *const c_void) -> i32;
    fn VirtualQuery(dir: *const c_void, info: *mut InfoRegion, tam: usize) -> usize;
    fn CloseHandle(h: *mut c_void) -> i32;
    fn OpenMutexW(acceso: u32, hereda: i32, nombre: *const u16) -> *mut c_void;
    fn WaitForSingleObject(h: *mut c_void, ms: u32) -> u32;
    fn ReleaseMutex(h: *mut c_void) -> i32;
}

#[derive(Clone, Debug)]
#[allow(dead_code)] // min, max y prom solo los imprime ascua-sensores
pub struct Lectura {
    /// 1 temperatura, 2 tension, 3 ventilador, 4 corriente, 5 potencia, 6 reloj, 7 uso, 8 otro.
    pub tipo: u32,
    pub sensor: String,
    pub nombre: String,
    pub unidad: String,
    pub valor: f64,
    pub min: f64,
    pub max: f64,
    pub prom: f64,
}

fn texto(b: &[u8]) -> String {
    let fin = b.iter().position(|c| *c == 0).unwrap_or(b.len());
    b[..fin].iter().map(|c| *c as char).filter(|c| !c.is_control()).collect()
}

fn u32_en(b: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?))
}

fn f64_en(b: &[u8], o: usize) -> Option<f64> {
    let v = f64::from_le_bytes(b.get(o..o + 8)?.try_into().ok()?);
    if v.is_finite() { Some(v) } else { None }
}

/// Interpreta una copia de la memoria compartida. Separada de la llamada al sistema para poder probarla.
pub fn interpretar(m: &[u8]) -> Result<Vec<Lectura>, &'static str> {
    if m.len() < CABECERA || u32_en(m, 0) != Some(MAGIC) {
        return Err("la memoria compartida no tiene cabecera de HWiNFO");
    }
    let c = |o| u32_en(m, o).ok_or("cabecera incompleta");
    let (s_off, s_tam, s_n) = (c(0x14)? as usize, c(0x18)? as usize, c(0x1C)? as usize);
    let (e_off, e_tam, e_n) = (c(0x20)? as usize, c(0x24)? as usize, c(0x28)? as usize);
    if s_n > MAX_ELEMENTOS || e_n > MAX_ELEMENTOS || s_tam < MIN_SENSOR || e_tam < MIN_ENTRADA {
        return Err("tamanos de HWiNFO fuera de rango");
    }
    let dentro = |off: usize, tam: usize, n: usize| tam.checked_mul(n).and_then(|x| off.checked_add(x)).map_or(false, |f| f <= m.len());
    if !dentro(s_off, s_tam, s_n) || !dentro(e_off, e_tam, e_n) {
        return Err("las secciones de HWiNFO se salen de la memoria");
    }
    let sensores: Vec<String> = (0..s_n).map(|i| texto(&m[s_off + i * s_tam + 0x08..s_off + i * s_tam + 0x88])).collect();
    let mut v = Vec::with_capacity(e_n);
    for i in 0..e_n {
        let o = e_off + i * e_tam;
        let (Some(tipo), Some(idx)) = (u32_en(m, o), u32_en(m, o + 4)) else { continue };
        let (Some(valor), Some(min), Some(max), Some(prom)) = (f64_en(m, o + 0x11C), f64_en(m, o + 0x124), f64_en(m, o + 0x12C), f64_en(m, o + 0x134)) else { continue };
        v.push(Lectura {
            tipo,
            sensor: sensores.get(idx as usize).cloned().unwrap_or_default(),
            nombre: texto(&m[o + 0x0C..o + 0x8C]),
            unidad: texto(&m[o + 0x10C..o + 0x11C]),
            valor,
            min,
            max,
            prom,
        });
    }
    Ok(v)
}

/// Tope propio de lectura para no copiar regiones desmesuradas si otro proceso manipula el mapeo.
const MAX_REGION: usize = 4 * 1024 * 1024;

/// Bytes que ocupan de verdad las secciones. HWiNFO reserva unos 17 MB de memoria compartida y usa poco mas de 100 KB:
/// copiar la region entera en cada lectura era desperdicio.
fn largo_usado(cab: &[u8], region: usize) -> Option<usize> {
    if cab.len() < CABECERA || u32_en(cab, 0) != Some(MAGIC) {
        return None;
    }
    let fin = |o_off: usize, o_tam: usize, o_n: usize| -> Option<usize> {
        let (off, tam, n) = (u32_en(cab, o_off)? as usize, u32_en(cab, o_tam)? as usize, u32_en(cab, o_n)? as usize);
        tam.checked_mul(n)?.checked_add(off)
    };
    let total = fin(0x14, 0x18, 0x1C)?.max(fin(0x20, 0x24, 0x28)?).max(CABECERA + 4);
    (total <= region && total <= MAX_REGION).then_some(total)
}

/// HWiNFO anota la hora de la ultima actualizacion (segundos Unix). Si se detiene (cierre, o el limite de 12 horas
/// de la memoria compartida en la version gratuita) los valores quedan congelados: no se deben mostrar como actuales.
fn vigente(cab: &[u8], ahora: i64) -> bool {
    let (Some(hora), Some(periodo)) = (cab.get(0x0C..0x14), u32_en(cab, CABECERA)) else { return false };
    let Ok(hora) = <[u8; 8]>::try_from(hora) else { return false };
    let margen = (periodo as i64 / 1000 * 5).clamp(20, 600);
    ahora.saturating_sub(i64::from_le_bytes(hora)).saturating_abs() <= margen
}

/// Lee todas las lecturas publicadas por HWiNFO. Error descriptivo si no esta publicando.
pub fn leer() -> Result<Vec<Lectura>, &'static str> {
    unsafe {
        let nombre: Vec<u16> = "Global\\HWiNFO_SENS_SM2".encode_utf16().chain(std::iter::once(0)).collect();
        let h = OpenFileMappingW(4, 0, nombre.as_ptr()); // FILE_MAP_READ
        if h.is_null() {
            return Err("HWiNFO no esta publicando sensores (activar Shared Memory Support en sus ajustes)");
        }
        let base = MapViewOfFile(h, 4, 0, 0, 0);
        if base.is_null() {
            CloseHandle(h);
            return Err("no se pudo mapear la memoria de HWiNFO");
        }
        let mut info: InfoRegion = std::mem::zeroed();
        let n = VirtualQuery(base, &mut info, std::mem::size_of::<InfoRegion>());
        let r = if n == 0 || info.tam_region < CABECERA + 4 {
            Err("tamano de la memoria de HWiNFO no valido")
        } else {
            copiar(base as *const u8, info.tam_region)
        };
        UnmapViewOfFile(base);
        CloseHandle(h);
        let copia = r?;
        let ahora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
        if !vigente(&copia, ahora) {
            return Err("los datos de HWiNFO estan detenidos (reactivar Shared Memory Support)");
        }
        interpretar(&copia)
    }
}

/// Copia la parte usada con el candado que HWiNFO ofrece, para no leer una actualizacion a medias.
unsafe fn copiar(base: *const u8, region: usize) -> Result<Vec<u8>, &'static str> {
    let nombre: Vec<u16> = "Global\\HWiNFO_SM2_MUTEX".encode_utf16().chain(std::iter::once(0)).collect();
    let candado = OpenMutexW(0x0010_0000, 0, nombre.as_ptr()); // SYNCHRONIZE
    if !candado.is_null() {
        let e = WaitForSingleObject(candado, 50);
        // 0 = concedido, 0x80 = abandonado por un proceso cerrado (tambien concedido)
        if e != 0 && e != 0x80 {
            CloseHandle(candado);
            return Err("HWiNFO esta actualizando; se reintenta en la siguiente lectura");
        }
    }
    let r = match largo_usado(std::slice::from_raw_parts(base, CABECERA), region) {
        Some(n) => Ok(std::slice::from_raw_parts(base, n).to_vec()),
        None => Err("la memoria compartida no tiene cabecera de HWiNFO"),
    };
    if !candado.is_null() {
        ReleaseMutex(candado);
        CloseHandle(candado);
    }
    r
}

/// Lo que Ascua no puede medir sin controlador y toma de HWiNFO cuando esta abierto. 0 = sin dato.
#[derive(Default, Debug, Clone, Copy, PartialEq)]
pub struct Extra {
    pub cpu_temp: f64,
    pub cpu_rpm: f64,
}

/// Se usa el nombre original (HWiNFO traduce y deja renombrar el otro) y el tipo de lectura.
#[allow(dead_code)] // ascua-sensores solo lista
pub fn resumen(v: &[Lectura]) -> Extra {
    let grados = |l: &Lectura| if l.unidad.ends_with('F') { (l.valor - 32.0) * 5.0 / 9.0 } else { l.valor };
    let temp = |nombre: &str| v.iter().filter(|l| l.tipo == 1 && l.nombre == nombre).map(grados).find(|t| *t > 1.0 && *t < 130.0);
    let rpm = |cumple: fn(&str) -> bool| v.iter().filter(|l| l.tipo == 3 && cumple(&l.nombre)).map(|l| l.valor).find(|r| *r > 0.0 && *r <= 20_000.0);
    Extra {
        cpu_temp: temp("CPU (Tctl/Tdie)").or_else(|| temp("CPU Package")).unwrap_or(0.0),
        cpu_rpm: rpm(|n| n == "CPU").or_else(|| rpm(|n| n.starts_with("CPU"))).unwrap_or(0.0),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn poner(m: &mut [u8], o: usize, v: u32) {
        m[o..o + 4].copy_from_slice(&v.to_le_bytes());
    }

    fn muestra() -> Vec<u8> {
        let (s_off, e_off) = (CABECERA, CABECERA + 0x108);
        let mut m = vec![0u8; e_off + 0x13C];
        poner(&mut m, 0, MAGIC);
        poner(&mut m, 0x14, s_off as u32);
        poner(&mut m, 0x18, 0x108);
        poner(&mut m, 0x1C, 1);
        poner(&mut m, 0x20, e_off as u32);
        poner(&mut m, 0x24, 0x13C);
        poner(&mut m, 0x28, 1);
        m[s_off + 8..s_off + 8 + 8].copy_from_slice(b"CPU [#0]");
        poner(&mut m, e_off, 1); // temperatura
        m[e_off + 0x0C..e_off + 0x0C + 9].copy_from_slice(b"Tctl/Tdie");
        m[e_off + 0x10C..e_off + 0x10C + 2].copy_from_slice(&[0xB0, b'C']);
        m[e_off + 0x11C..e_off + 0x124].copy_from_slice(&51.5f64.to_le_bytes());
        m
    }

    #[test]
    fn lee_una_lectura_valida() {
        let v = interpretar(&muestra()).unwrap();
        assert_eq!(v.len(), 1);
        assert_eq!((v[0].sensor.as_str(), v[0].nombre.as_str(), v[0].tipo), ("CPU [#0]", "Tctl/Tdie", 1));
        assert_eq!(v[0].valor, 51.5);
        assert!(v[0].unidad.ends_with('C'));
    }

    #[test]
    fn solo_copia_lo_usado_y_descarta_datos_viejos() {
        let mut m = muestra();
        assert_eq!(largo_usado(&m, 1 << 24), Some(CABECERA + 0x108 + 0x13C));
        assert_eq!(largo_usado(&m, 64), None); // no cabe en la region
        m[0x0C..0x14].copy_from_slice(&1000i64.to_le_bytes());
        poner(&mut m, CABECERA, 2000);
        assert!(vigente(&m, 1010));
        assert!(!vigente(&m, 1100));
        assert!(!vigente(&[], 1000));
    }

    #[test]
    fn resume_temperatura_y_ventilador() {
        let l = |tipo, nombre: &str, unidad: &str, valor| Lectura { tipo, sensor: String::new(), nombre: nombre.into(), unidad: unidad.into(), valor, min: 0.0, max: 0.0, prom: 0.0 };
        let v = [l(1, "CPU Package", "\u{b0}C", 55.0), l(1, "CPU (Tctl/Tdie)", "\u{b0}F", 122.0), l(3, "Chassis1", "RPM", 900.0), l(3, "CPU", "RPM", 1440.0)];
        let e = resumen(&v);
        assert!((e.cpu_temp - 50.0).abs() < 0.01);
        assert_eq!(e.cpu_rpm, 1440.0);
        assert_eq!(resumen(&[]), Extra::default());
    }

    #[test]
    fn rechaza_datos_corruptos() {
        assert!(interpretar(&[]).is_err());
        let mut m = muestra();
        poner(&mut m, 0, 0);
        assert!(interpretar(&m).is_err()); // sin cabecera
        let mut m = muestra();
        poner(&mut m, 0x28, 4000); // mas entradas de las que caben
        assert!(interpretar(&m).is_err());
        let mut m = muestra();
        poner(&mut m, 0x20, u32::MAX); // desplazamiento fuera
        assert!(interpretar(&m).is_err());
        let mut m = muestra();
        poner(&mut m, 0x24, u32::MAX); // tamano desmesurado: no debe desbordar
        assert!(interpretar(&m).is_err());
        let mut m = muestra();
        let o = CABECERA + 0x108 + 0x11C;
        m[o..o + 8].copy_from_slice(&f64::NAN.to_le_bytes());
        assert!(interpretar(&m).unwrap().is_empty()); // un valor no finito se descarta
    }
}