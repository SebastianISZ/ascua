//! Portapapeles rapido de la isla: historial acotado en memoria (sin disco) de los ultimos textos capturados.
//! Todo es local y bajo demanda; no usa bucles ni guarda nada al cerrar Ascua.

use crate::win::*;
use std::ptr::null_mut;

pub const MAX_TEXTOS: usize = 15;
pub const MAX_BYTES: usize = 4096;

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Historial {
    pub items: Vec<String>,
}

impl Historial {
    /// Guarda un texto al inicio si es valido. Si ya existia, lo sube al principio.
    pub fn anotar(&mut self, texto: &str) -> bool {
        let limpio = texto.trim_end_matches('\0');
        if limpio.trim().is_empty() || limpio.len() > MAX_BYTES {
            return false;
        }
        if let Some(pos) = self.items.iter().position(|x| x == limpio) {
            if pos == 0 {
                return false;
            }
            let item = self.items.remove(pos);
            self.items.insert(0, item);
            return true;
        }
        self.items.insert(0, limpio.to_string());
        self.items.truncate(MAX_TEXTOS);
        true
    }

    pub fn quitar(&mut self, i: usize) -> bool {
        if i < self.items.len() {
            self.items.remove(i);
            return true;
        }
        false
    }

    pub fn limpiar(&mut self) -> bool {
        if self.items.is_empty() {
            return false;
        }
        self.items.clear();
        true
    }
}

/// Vista en una sola linea para dibujar en la isla.
pub fn resumen(texto: &str) -> String {
    let una: String = texto
        .chars()
        .map(|c| if c == '\r' || c == '\n' || c == '\t' { ' ' } else { c })
        .filter(|c| !c.is_control())
        .collect();
    una.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Texto del portapapeles, hasta `max` letras de 16 bits, y si habia mas. None: no hay texto.
pub unsafe fn leer_texto(max: usize) -> Option<(String, bool)> {
    if OpenClipboard(null_mut()) == 0 {
        return None;
    }
    let mut res = None;
    let h = GetClipboardData(CF_UNICODETEXT);
    if !h.is_null() {
        let ptr = GlobalLock(h) as *const u16;
        if !ptr.is_null() {
            // Otro programa pudo dejarlo sin el cero final: manda el tamano del bloque.
            let hay = GlobalSize(h) / 2;
            let todo = std::slice::from_raw_parts(ptr, hay.min(max + 1));
            let n = todo.iter().position(|c| *c == 0).unwrap_or(todo.len());
            if n > 0 {
                res = Some((String::from_utf16_lossy(&todo[..n.min(max)]).trim_end_matches('\u{fffd}').to_string(), n > max));
            }
            GlobalUnlock(h);
        }
    }
    CloseClipboard();
    res
}

/// Copia texto al portapapeles de Windows, a nombre de la ventana `h` (sin dueno, Windows puede rechazarlo).
pub unsafe fn copiar_texto(h: HWND, texto: &str) -> bool {
    let wide: Vec<u16> = texto.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = wide.len() * 2;
    let mem = GlobalAlloc(GMEM_MOVEABLE, bytes);
    if mem.is_null() {
        return false;
    }
    let dst = GlobalLock(mem) as *mut u16;
    if dst.is_null() {
        GlobalFree(mem);
        return false;
    }
    std::ptr::copy_nonoverlapping(wide.as_ptr(), dst, wide.len());
    GlobalUnlock(mem);
    if OpenClipboard(h) == 0 {
        GlobalFree(mem);
        return false;
    }
    EmptyClipboard();
    let ok = !SetClipboardData(CF_UNICODETEXT, mem).is_null();
    CloseClipboard();
    if !ok {
        GlobalFree(mem);
    }
    ok
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn guarda_sin_duplicados_y_con_limites() {
        let mut h = Historial::default();
        assert!(!h.anotar("   \n\t "));
        assert!(!h.anotar(&"a".repeat(MAX_BYTES + 1)));
        assert!(h.anotar("primero"));
        assert!(h.anotar("segundo"));
        assert_eq!(h.items, vec!["segundo", "primero"]);
        assert!(h.anotar("primero"));
        assert_eq!(h.items[0], "primero");
        for i in 0..20 {
            h.anotar(&format!("item-{i}"));
        }
        assert_eq!(h.items.len(), MAX_TEXTOS);
        assert!(h.quitar(0));
        assert!(h.limpiar());
        assert!(h.items.is_empty());
    }

    #[test]
    fn resume_multilinea_en_una_linea() {
        assert_eq!(resumen("hola\r\n   mundo\t\t2026"), "hola mundo 2026");
    }
}
