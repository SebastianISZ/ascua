//! Abrir Ascua con Windows: el valor `Ascua` de la clave Run del usuario. Solo lo cambia un clic en la ventana de gestion.

use crate::win::*;
use std::ffi::c_void;

const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const PERMISO: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run";
const HKCU: usize = 0x8000_0001;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Arranque {
    #[default]
    No,
    Si,
    /// La persona lo apago en Configuracion o en el Administrador de tareas: esa decision manda y se cambia alli.
    Bloqueado,
}

/// `orden`: lo que Windows ejecutaria. `permiso`: primer byte de StartupApproved (impar significa apagado).
fn decidir(orden: Option<&str>, permiso: Option<u8>, exe: &str) -> Arranque {
    match (orden, permiso) {
        (Some(o), p) if o.trim().trim_matches('"').eq_ignore_ascii_case(exe) => if p.is_some_and(|b| b & 1 == 1) { Arranque::Bloqueado } else { Arranque::Si },
        _ => Arranque::No, // sin valor, o de otra copia de Ascua
    }
}

fn exe() -> String {
    std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default()
}

unsafe fn texto(sub: &str) -> Option<String> {
    let mut b = [0u16; 600];
    let mut tam = std::mem::size_of_val(&b) as u32;
    let r = RegGetValueW(HKCU, w(sub).as_ptr(), w("Ascua").as_ptr(), 2, std::ptr::null_mut(), b.as_mut_ptr() as *mut c_void, &mut tam); // RRF_RT_REG_SZ
    (r == 0).then(|| String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())]))
}

unsafe fn permiso() -> Option<u8> {
    let mut b = [0u8; 32];
    let mut tam = b.len() as u32;
    let r = RegGetValueW(HKCU, w(PERMISO).as_ptr(), w("Ascua").as_ptr(), 8, std::ptr::null_mut(), b.as_mut_ptr() as *mut c_void, &mut tam); // RRF_RT_REG_BINARY
    (r == 0 && tam > 0).then_some(b[0])
}

pub fn leer() -> Arranque {
    unsafe { decidir(texto(RUN).as_deref(), permiso(), &exe()) }
}

unsafe fn poner(sub: &str, exe: Option<&str>) -> bool {
    match exe {
        Some(e) => {
            let v = w(&format!("\"{e}\""));
            RegSetKeyValueW(HKCU, w(sub).as_ptr(), w("Ascua").as_ptr(), 1, v.as_ptr() as *const c_void, (v.len() * 2) as u32) == 0
        }
        None => RegDeleteKeyValueW(HKCU, w(sub).as_ptr(), w("Ascua").as_ptr()) == 0,
    }
}

/// Lo enciende o lo apaga. Si lo apago la persona desde Windows devuelve false: hay que cambiarlo alli.
pub fn alternar() -> bool {
    let e = exe();
    match leer() {
        Arranque::Bloqueado => false,
        Arranque::Si => unsafe { poner(RUN, None) },
        Arranque::No => !e.is_empty() && unsafe { poner(RUN, Some(&e)) },
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn solo_cuenta_esta_copia_y_manda_lo_que_se_apago_en_windows() {
        let e = "C:\\Program Files\\Ascua\\ascua.exe";
        let o = format!("\"{}\"", e.to_uppercase());
        assert_eq!(decidir(Some(&o), None, e), Arranque::Si);
        assert_eq!(decidir(Some(&o), Some(2), e), Arranque::Si);
        assert_eq!(decidir(Some(&o), Some(3), e), Arranque::Bloqueado);
        assert_eq!(decidir(Some("\"C:\\Otra\\ascua.exe\""), None, e), Arranque::No);
        assert_eq!(decidir(None, Some(3), e), Arranque::No);
    }

    /// Escribe, lee y borra en una clave de prueba propia: nunca en la de arranque.
    #[test]
    fn el_valor_se_escribe_se_lee_y_se_borra() {
        const SUB: &str = "Software\\AscuaPrueba";
        unsafe {
            assert!(poner(SUB, Some("C:\\X Y\\ascua.exe")));
            assert_eq!(texto(SUB).as_deref(), Some("\"C:\\X Y\\ascua.exe\""));
            assert!(poner(SUB, None) && texto(SUB).is_none());
            RegDeleteTreeW(HKCU, w(SUB).as_ptr());
        }
    }
}
