//! Guardian de la barra de tareas. Mientras Ascua la recorta u oculta, una segunda copia minima del programa espera dormida
//! a que Ascua termine. Si termino mal (fallo o cierre forzado), devuelve la barra a como la trae Windows y se va.
//! No arranca con Windows, no vuelve a abrir Ascua y no gasta procesador: solo espera un aviso del sistema.
//!
//! No es hijo de Ascua: lo lanza una tercera copia que termina enseguida. Quien cierra un programa «con todo lo que abrio»
//! (una consola, un editor, el Administrador de tareas) se llevaba tambien al guardian y la barra se quedaba a medias.
//! Ascua lo reconoce por un mutex que el tiene abierto y lo retira con un evento, los dos con el numero de su proceso.

use crate::win::*;
use std::process::Command;

/// `--guardia-lanzar pid`: la copia intermedia.
pub const LANZAR: &str = "--guardia-lanzar";
pub const ARGUMENTO: &str = "--guardia";
/// Lo que se le da para aparecer antes de dar por hecho que no esta.
const GRACIA_MS: u64 = 5000;

fn viva_de(pid: u32) -> Vec<u16> {
    w(&format!("Local\\AscuaGuardiaViva-{pid}"))
}

fn fin_de(pid: u32) -> Vec<u16> {
    w(&format!("Local\\AscuaGuardiaFin-{pid}"))
}

#[derive(Default)]
pub struct Guardia {
    /// Cuando se lanzo; None si no se le ha pedido estar.
    lanzada: Option<u64>,
    intentos: u8,
    fin: usize,
}

impl Guardia {
    /// La pone en marcha cuando hace falta y la retira cuando la barra vuelve a ser la de Windows. Se llama en cada tic.
    pub fn ajustar(&mut self, falta: bool) {
        let pid = std::process::id();
        // SAFETY: nombres terminados en cero y manejadores que se cierran aqui o viven lo que Ascua.
        unsafe {
            if self.fin == 0 {
                self.fin = CreateEventW(std::ptr::null_mut(), 1, 0, fin_de(pid).as_ptr()) as usize;
            }
            let m = OpenMutexW(0x0010_0000, 0, viva_de(pid).as_ptr()); // SYNCHRONIZE
            let viva = !m.is_null();
            if viva {
                CloseHandle(m);
            }
            let fin = self.fin as HANDLE;
            let retirar = self.ajustar_con(falta, GetTickCount64(), viva, || {
                ResetEvent(fin);
                let yo = std::env::current_exe().ok()?;
                Command::new(yo).args([LANZAR, &pid.to_string()]).spawn().ok().map(|_| ())
            });
            if retirar {
                SetEvent(fin);
            }
        }
    }

    /// Si alguien la cierra se vuelve a poner, con un tope de intentos: si no puede vivir, `recorte::recuperar` lo arregla al
    /// abrir Ascua y no se lanzan procesos sin fin. true: hay que retirarla.
    fn ajustar_con(&mut self, falta: bool, ahora: u64, viva: bool, lanzar: impl FnOnce() -> Option<()>) -> bool {
        if !falta {
            self.intentos = 0;
            return self.lanzada.take().is_some();
        }
        let esperando = self.lanzada.is_some_and(|t| ahora.saturating_sub(t) < GRACIA_MS);
        if !viva && !esperando && self.intentos < 3 {
            self.intentos += 1;
            self.lanzada = lanzar().map(|_| ahora);
        }
        false
    }
}

impl Drop for Guardia {
    fn drop(&mut self) {
        if self.fin != 0 {
            // SAFETY: el evento es de esta instancia.
            unsafe {
                SetEvent(self.fin as HANDLE);
                CloseHandle(self.fin as HANDLE);
            }
        }
    }
}

/// La copia intermedia: lanza la guardiana y termina, para que esta no cuelgue de Ascua.
pub fn lanzar(pid: u32) {
    if let Ok(yo) = std::env::current_exe() {
        let _ = Command::new(yo).args([ARGUMENTO, &pid.to_string()]).spawn();
    }
}

/// Cuerpo de la copia guardiana: espera al proceso `pid` y arregla la barra solo si no termino bien.
pub unsafe fn vigilar(pid: u32) {
    let h = OpenProcess(0x0010_1000, 0, pid); // SYNCHRONIZE y PROCESS_QUERY_LIMITED_INFORMATION: ni leerlo ni tocarlo
    if h.is_null() {
        return;
    }
    // Una sola por proceso vigilado: si ya hay otra, sobra.
    let viva = CreateMutexW(std::ptr::null_mut(), 0, viva_de(pid).as_ptr());
    if viva.is_null() || GetLastError() == 183 {
        return; // ERROR_ALREADY_EXISTS
    }
    let fin = CreateEventW(std::ptr::null_mut(), 1, 0, fin_de(pid).as_ptr());
    SetProcessDPIAware();
    SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    let mut codigo = 0u32;
    // Despierta cuando Ascua termina (0) o cuando pide retirarse (1).
    let esperados = [h, fin];
    let n = if fin.is_null() { 1 } else { 2 };
    let mal = WaitForMultipleObjects(n, esperados.as_ptr(), 0, u32::MAX) == 0 && GetExitCodeProcess(h, &mut codigo) != 0 && codigo != 0;
    CloseHandle(h);
    if mal {
        crate::recorte::recuperar(true);
        crate::barra::recuperar();
        if crate::config::leer().inicio_estilo {
            crate::inicio_xaml::restaurar_sync();
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_repone_si_la_cierran_y_no_insiste_sin_fin() {
        let mut veces = 0;
        let mut g = Guardia::default();
        // Muere enseguida cada vez, como si la cerraran: tres intentos y ni uno mas.
        for t in 0..6 {
            g.ajustar_con(true, t * GRACIA_MS, false, || {
                veces += 1;
                Some(())
            });
        }
        assert_eq!(veces, 3);
        assert!(g.ajustar_con(false, 0, false, || panic!("no hace falta")), "se le pide que se retire");
        assert!(!g.ajustar_con(false, 0, false, || None), "una sola vez");
        g.ajustar_con(true, 100_000, false, || {
            veces += 1;
            Some(())
        });
        g.ajustar_con(true, 100_001, false, || panic!("aun esta apareciendo"));
        g.ajustar_con(true, 900_000, true, || panic!("viva: no se lanza otra"));
        assert_eq!(veces, 4);
    }
}
