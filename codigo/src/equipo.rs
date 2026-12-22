//! Lo que Ascua necesita saber del equipo antes de ofrecer algo.

use crate::win::*;
use std::ffi::c_void;

/// La placa es ASUS: solo entonces se ofrece leer sus sensores. En las demas no serviria de nada.
pub fn placa_asus() -> bool {
    let mut b = [0u16; 128];
    let mut tam = std::mem::size_of_val(&b) as u32;
    let (sub, valor) = (w("HARDWARE\\DESCRIPTION\\System\\BIOS"), w("BaseBoardManufacturer"));
    let r = unsafe { RegGetValueW(0x8000_0002, sub.as_ptr(), valor.as_ptr(), 2, std::ptr::null_mut(), b.as_mut_ptr() as *mut c_void, &mut tam) };
    r == 0 && String::from_utf16_lossy(&b).to_ascii_uppercase().contains("ASUS")
}
