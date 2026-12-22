//! Guardian de la barra de tareas. Mientras Ascua la recorta u oculta, una segunda copia minima del programa espera dormida
//! a que Ascua termine. Si termino mal (fallo o cierre forzado), devuelve la barra a como la trae Windows y se va.
//! No arranca con Windows, no vuelve a abrir Ascua y no gasta procesador: solo espera un aviso del sistema.

use crate::win::*;
use std::process::{Child, Command};

pub const ARGUMENTO: &str = "--guardia";

#[derive(Default)]
pub struct Guardia {
    hijo: Option<Child>,
    intentos: u8,
}

impl Guardia {
    /// La pone en marcha cuando hace falta y la retira cuando la barra vuelve a ser la de Windows. Se llama en cada tic.
    pub fn ajustar(&mut self, falta: bool) {
        self.ajustar_con(falta, || std::env::current_exe().ok().and_then(|yo| Command::new(yo).args([ARGUMENTO, &std::process::id().to_string()]).spawn().ok()));
    }

    /// Si alguien la cierra se vuelve a poner, con un tope de intentos: si no puede vivir, `recorte::recuperar` lo arregla al
    /// abrir Ascua y no se lanzan procesos sin fin.
    fn ajustar_con(&mut self, falta: bool, lanzar: impl FnOnce() -> Option<Child>) {
        if !falta {
            self.retirar();
            self.intentos = 0;
            return;
        }
        if self.hijo.as_mut().is_some_and(|c| !matches!(c.try_wait(), Ok(None))) {
            self.hijo = None;
        }
        if self.hijo.is_none() && self.intentos < 3 {
            self.intentos += 1;
            self.hijo = lanzar();
        }
    }

    fn retirar(&mut self) {
        if let Some(mut c) = self.hijo.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

impl Drop for Guardia {
    fn drop(&mut self) {
        self.retirar();
    }
}

/// Cuerpo de la copia guardiana: espera al proceso `pid` y arregla la barra solo si no termino bien.
pub unsafe fn vigilar(pid: u32) {
    let h = OpenProcess(0x0010_1000, 0, pid); // SYNCHRONIZE y PROCESS_QUERY_LIMITED_INFORMATION: ni leerlo ni tocarlo
    if h.is_null() {
        return;
    }
    SetProcessDPIAware();
    SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    let mut codigo = 0u32;
    let mal = WaitForSingleObject(h, u32::MAX) == 0 && GetExitCodeProcess(h, &mut codigo) != 0 && codigo != 0;
    CloseHandle(h);
    if mal {
        crate::recorte::recuperar(true);
        crate::barra::recuperar();
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_repone_si_la_cierran_y_no_insiste_sin_fin() {
        let mut veces = 0;
        let mut g = Guardia::default();
        for _ in 0..6 {
            g.ajustar_con(true, || {
                veces += 1;
                let mut c = Command::new("cmd").args(["/c", "exit"]).spawn().ok();
                c.as_mut().map(|c| c.wait()); // muere enseguida, como si la cerraran
                c
            });
        }
        assert_eq!(veces, 3);
        g.ajustar_con(false, || None);
        g.ajustar_con(true, || {
            veces += 1;
            Command::new("ping").args(["-n", "30", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().ok()
        });
        g.ajustar_con(true, || panic!("viva: no se lanza otra"));
        assert_eq!(veces, 4);
    }
}
