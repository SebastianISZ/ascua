//! Salud del disco del sistema sin permisos de administrador y sin controladores: el mismo registro SMART de NVMe
//! que muestran las herramientas de hardware, pedido a Windows con IOCTL_STORAGE_QUERY_PROPERTY.

use std::ffi::c_void;

const CONSULTA_PROPIEDAD: u32 = 0x002D_1400; // IOCTL_STORAGE_QUERY_PROPERTY
const PROTOCOLO_DISPOSITIVO: u32 = 50; // StorageDeviceProtocolSpecificProperty
const TEMPERATURA_DISPOSITIVO: u32 = 52; // StorageDeviceTemperatureProperty
const REGISTRO: usize = 512;

#[link(name = "kernel32")]
extern "system" {
    fn CreateFileW(n: *const u16, acceso: u32, comparte: u32, seg: *const c_void, modo: u32, atrib: u32, plantilla: *mut c_void) -> *mut c_void;
    fn DeviceIoControl(h: *mut c_void, codigo: u32, ent: *const u8, tam_ent: u32, sal: *mut u8, tam_sal: u32, devuelto: *mut u32, solapado: *mut c_void) -> i32;
    fn CloseHandle(h: *mut c_void) -> i32;
    fn GetDevicePowerState(h: *mut c_void, encendido: *mut i32) -> i32;
}

#[derive(Default, Debug, Clone, Copy, PartialEq)]
pub struct Salud {
    /// Grados; 0 si el disco no informa.
    pub temp: f64,
    /// Porcentaje de vida restante segun el propio disco (solo NVMe).
    pub vida: Option<u8>,
}

fn u32_en(b: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?))
}

/// Respuesta con el registro "SMART / Health Information" de NVMe.
fn de_nvme(s: &[u8]) -> Option<Salud> {
    // 8 bytes de cabecera + STORAGE_PROTOCOL_SPECIFIC_DATA; en 24 esta el desplazamiento del registro.
    let inicio = 8usize.checked_add(u32_en(s, 24)? as usize)?;
    let r = s.get(inicio..inicio.checked_add(REGISTRO)?)?;
    let kelvin = u16::from_le_bytes([r[1], r[2]]);
    // Un registro a ceros no es un disco nuevo: es ausencia de dato.
    if !(274..=423).contains(&kelvin) {
        return None;
    }
    // "Percentage used" puede pasar de 100 en discos agotados.
    Some(Salud { temp: (kelvin - 273) as f64, vida: Some(100u8.saturating_sub(r[5])) })
}

/// Respuesta STORAGE_TEMPERATURE_DATA_DESCRIPTOR (discos que no son NVMe).
fn de_temperatura(s: &[u8]) -> Option<f64> {
    let n = u16::from_le_bytes(s.get(12..14)?.try_into().ok()?);
    let t = i16::from_le_bytes(s.get(26..28)?.try_into().ok()?);
    (n > 0 && t > 0 && t < 150).then_some(t as f64)
}

unsafe fn consultar(h: *mut c_void, ent: &[u8], sal: &mut [u8]) -> Option<usize> {
    let mut n = 0u32;
    let ok = DeviceIoControl(h, CONSULTA_PROPIEDAD, ent.as_ptr(), ent.len() as u32, sal.as_mut_ptr(), sal.len() as u32, &mut n, std::ptr::null_mut());
    (ok != 0).then_some((n as usize).min(sal.len()))
}

/// Salud del disco donde esta la unidad `letra`. Un disco dormido no se despierta por esto. Sin acceso de lectura al disco: solo se abre para preguntar sus propiedades.
pub fn leer(letra: char) -> Salud {
    let ruta: Vec<u16> = format!("\\\\.\\{letra}:").encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let h = CreateFileW(ruta.as_ptr(), 0, 3, std::ptr::null(), 3, 0, std::ptr::null_mut());
        if h as isize == -1 {
            return Salud::default();
        }
        let mut encendido = 1;
        if GetDevicePowerState(h, &mut encendido) != 0 && encendido == 0 {
            CloseHandle(h);
            return Salud::default();
        }
        let mut ent = [0u8; 8 + 40 + REGISTRO];
        // PropertyId, ProtocolTypeNvme, NVMeDataTypeLogPage, pagina 2 (salud), desplazamiento, longitud
        for (o, v) in [(0, PROTOCOLO_DISPOSITIVO), (8, 3), (12, 2), (16, 2), (24, 40), (28, REGISTRO as u32)] {
            ent[o..o + 4].copy_from_slice(&v.to_le_bytes());
        }
        let mut sal = [0u8; 8 + 40 + REGISTRO];
        let mut r = consultar(h, &ent, &mut sal).and_then(|n| de_nvme(&sal[..n]));
        if r.is_none() {
            let mut q = [0u8; 12];
            q[..4].copy_from_slice(&TEMPERATURA_DISPOSITIVO.to_le_bytes());
            r = consultar(h, &q, &mut sal).and_then(|n| de_temperatura(&sal[..n])).map(|temp| Salud { temp, vida: None });
        }
        CloseHandle(h);
        r.unwrap_or_default()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn nvme(kelvin: u16, gastado: u8) -> Vec<u8> {
        let mut s = vec![0u8; 8 + 40 + REGISTRO];
        s[24..28].copy_from_slice(&40u32.to_le_bytes());
        s[49..51].copy_from_slice(&kelvin.to_le_bytes());
        s[53] = gastado;
        s
    }

    #[test]
    fn lee_registro_nvme() {
        assert_eq!(de_nvme(&nvme(310, 13)), Some(Salud { temp: 37.0, vida: Some(87) }));
        assert_eq!(de_nvme(&nvme(310, 200)).unwrap().vida, Some(0));
    }

    #[test]
    fn rechaza_respuestas_vacias_o_cortas() {
        assert_eq!(de_nvme(&[]), None);
        assert_eq!(de_nvme(&nvme(0, 0)), None);
        assert_eq!(de_nvme(&nvme(310, 0)[..100]), None);
        let mut s = nvme(310, 0);
        s[24..28].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(de_nvme(&s), None);
        assert_eq!(de_temperatura(&[0u8; 10]), None);
        assert_eq!(de_temperatura(&[0u8; 56]), None);
    }
}
