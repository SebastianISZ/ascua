//! Estante de archivos de la isla: guarda solo las rutas (nunca copia el contenido a memoria) para tener a mano
//! archivos y carpetas frecuentes. Se persiste de forma atomica en `estante.txt` junto a `ascua.cfg`.

use crate::win::*;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};

pub const MAX_ARCHIVOS: usize = 20;
const MAX_RUTA: usize = 1024;

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Estante {
    pub items: Vec<String>,
    /// El archivo existe pero no se pudo leer: no se escribe encima.
    intocable: bool,
}

impl Estante {
    pub fn cargar() -> Estante {
        match std::fs::read(ruta()) {
            Ok(b) if b.len() < 1 << 20 => Self::de_texto(&String::from_utf8_lossy(&b)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Estante::default(),
            _ => Estante { intocable: true, ..Default::default() },
        }
    }

    /// false si no se pudo guardar.
    pub fn guardar(&self) -> bool {
        if self.intocable {
            return false;
        }
        let r = ruta();
        let tmp = r.with_extension("txt.tmp");
        let _ = std::fs::create_dir_all(crate::config::carpeta());
        std::fs::write(&tmp, self.texto()).is_ok() && std::fs::rename(&tmp, &r).is_ok()
    }

    pub fn de_texto(t: &str) -> Estante {
        let mut e = Estante::default();
        let lineas: Vec<&str> = t.trim_start_matches('\u{feff}').lines().take(MAX_ARCHIVOS * 2).collect();
        for linea in lineas.into_iter().rev() {
            e.agregar(linea.trim());
        }
        e
    }

    pub fn texto(&self) -> String {
        self.items.iter().map(|s| format!("{s}\n")).collect()
    }

    /// Añade una ruta valida al inicio. Si ya estaba, la sube al principio. Devuelve true si cambio.
    pub fn agregar(&mut self, ruta: &str) -> bool {
        let r = ruta.trim();
        if r.is_empty() || r.len() > MAX_RUTA || r.chars().any(|c| c.is_control()) {
            return false;
        }
        if let Some(pos) = self.items.iter().position(|x| x.eq_ignore_ascii_case(r)) {
            if pos == 0 {
                return false;
            }
            let item = self.items.remove(pos);
            self.items.insert(0, item);
            return true;
        }
        self.items.insert(0, r.to_string());
        self.items.truncate(MAX_ARCHIVOS);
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

fn ruta() -> PathBuf {
    crate::config::carpeta().join("estante.txt")
}

/// Nombre corto para mostrar en la isla sin saturar el ancho.
pub fn nombre(ruta: &str) -> &str {
    let limpia = ruta.trim_end_matches(['\\', '/']);
    limpia.rsplit(['\\', '/']).next().filter(|s| !s.is_empty()).unwrap_or(ruta)
}

/// La ruta de lo que de verdad hay ahi. Si «informe» no esta o no tiene extension, Windows abriria «informe.exe» en su lugar.
fn exacta(ruta: &str) -> Option<String> {
    let p = Path::new(ruta);
    let m = std::fs::metadata(p).ok().filter(|_| p.is_absolute())?;
    if m.is_dir() {
        return Some(format!("{}\\", ruta.trim_end_matches(['\\', '/'])));
    }
    p.extension().map(|_| ruta.to_string())
}

/// Abre un archivo o carpeta con su programa predeterminado. false si ya no esta o no se pudo.
/// Espera: se llama fuera del hilo de las ventanas, porque un equipo de la red que no contesta tarda muchos segundos.
pub unsafe fn abrir(ruta: &str) -> bool {
    let Some(exacta) = exacta(ruta) else { return false };
    let (verbo, que) = (w("open"), w(&exacta));
    let mut i: SHELLEXECUTEINFOW = std::mem::zeroed();
    i.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    i.fMask = 0x100; // SEE_MASK_NOASYNC: este hilo acaba enseguida y sin esto la apertura se queda a medias
    (i.lpVerb, i.lpFile, i.nShow) = (verbo.as_ptr(), que.as_ptr(), SW_SHOW as i32);
    let com = CoInitializeEx(null_mut(), 6) >= 0;
    let bien = ShellExecuteExW(&mut i) != 0;
    if com {
        CoUninitialize();
    }
    bien
}

/// Lee archivos copiados en el Explorador (`Ctrl+C`) usando `CF_HDROP`.
pub unsafe fn pegar_desde_portapapeles() -> Vec<String> {
    let mut out = Vec::new();
    if OpenClipboard(null_mut()) == 0 {
        return out;
    }
    let h = GetClipboardData(CF_HDROP);
    if !h.is_null() {
        let n = DragQueryFileW(h, u32::MAX, null_mut(), 0).min(MAX_ARCHIVOS as u32);
        for i in 0..n {
            let len = DragQueryFileW(h, i, null_mut(), 0);
            if len == 0 || len as usize > MAX_RUTA {
                continue;
            }
            let mut buf = vec![0u16; len as usize + 1];
            let escrito = DragQueryFileW(h, i, buf.as_mut_ptr(), buf.len() as u32);
            if escrito > 0 {
                out.push(String::from_utf16_lossy(&buf[..escrito as usize]));
            }
        }
    }
    CloseClipboard();
    out
}

/// Donde empiezan los pixeles de un bloque `CF_DIB`. None si no se entiende o le faltan datos: lo escribio otro programa.
fn pixeles_de(dib: &[u8]) -> Option<usize> {
    let n32 = |i: usize| dib.get(i..i + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let (cabecera, ancho, alto) = (n32(0)? as usize, n32(4)? as i32, (n32(8)? as i32).unsigned_abs() as usize);
    let (bpp, modo, usados) = ((n32(12)? >> 16) as usize, n32(16)?, n32(32)? as usize);
    if !(40..=124).contains(&cabecera) || !(1..=LADO).contains(&ancho) || !(1..=LADO as usize).contains(&alto) || ![1, 4, 8, 16, 24, 32].contains(&bpp) || ![0, 3].contains(&modo) || usados > 256 {
        return None;
    }
    let paleta = if usados > 0 { usados * 4 } else if bpp <= 8 { 4 << bpp } else { 0 };
    let mascaras = if modo == 3 && cabecera == 40 { 12 } else { 0 };
    let ini = cabecera + mascaras + paleta;
    (ini + (ancho as usize * bpp + 31) / 32 * 4 * alto <= dib.len()).then_some(ini)
}

const LADO: i32 = 16_384;
const MAX_DIB: usize = 160 << 20; // una captura de dos pantallas 4K
const PNG: [u8; 16] = [0x06, 0xF4, 0x7C, 0x55, 0x04, 0x1A, 0xD3, 0x11, 0x9A, 0x73, 0x00, 0x00, 0xF8, 0x1E, 0xF3, 0x2E];

unsafe fn guardar_png(dib: &[u8], archivo: &Path) -> bool {
    let Some(ini) = pixeles_de(dib) else { return false };
    let mut token = 0usize;
    let entrada = GdiplusStartupInput { version: 1, callback: 0, sin_hilo: 0, sin_codecs: 0 };
    if GdiplusStartup(&mut token, &entrada, null_mut()) != 0 {
        return false;
    }
    let mut bmp = null_mut();
    let p = dib.as_ptr();
    let bien = GdipCreateBitmapFromGdiDib(p as *const c_void, p.add(ini) as *const c_void, &mut bmp) == 0 && !bmp.is_null() && {
        let bien = GdipSaveImageToFile(bmp, w(&archivo.to_string_lossy()).as_ptr(), PNG.as_ptr() as *const c_void, null()) == 0;
        GdipDisposeImage(bmp);
        bien
    };
    GdiplusShutdown(token);
    bien
}

fn carpeta_capturas() -> PathBuf {
    crate::config::carpeta().join("estante-capturas")
}

/// La imagen copiada, si la hay. Vacia si es demasiado grande.
pub unsafe fn imagen_copiada() -> Option<Vec<u8>> {
    if OpenClipboard(null_mut()) == 0 {
        return None;
    }
    let mut dib = None;
    let h = GetClipboardData(CF_DIB);
    if !h.is_null() {
        let tam = GlobalSize(h);
        let ptr = GlobalLock(h) as *const u8;
        if !ptr.is_null() {
            dib = Some(if tam <= MAX_DIB { std::slice::from_raw_parts(ptr, tam).to_vec() } else { Vec::new() });
            GlobalUnlock(h);
        }
    }
    CloseClipboard();
    dib
}

/// La guarda como PNG en `estante-capturas` y devuelve su ruta. Tarda: se llama fuera del hilo de las ventanas.
pub fn guardar_captura(dib: &[u8]) -> Option<String> {
    let dir = carpeta_capturas();
    let _ = std::fs::create_dir_all(&dir);
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let archivo = dir.join(format!("captura-{ms}.png"));
    unsafe { guardar_png(dib, &archivo) }.then(|| archivo.to_string_lossy().into_owned())
}

/// true solo para las capturas que guardo Ascua: nunca un archivo del usuario.
fn es_captura(ruta: &str) -> bool {
    let p = Path::new(ruta);
    let n = p.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
    let numero = n.strip_prefix("captura-").and_then(|r| r.strip_suffix(".png").or(r.strip_suffix(".bmp"))).unwrap_or("");
    p.parent() == Some(&carpeta_capturas()) && !numero.is_empty() && numero.bytes().all(|b| b.is_ascii_digit())
}

/// Manda a la papelera las capturas de Ascua que ya no estan en el estante: si no, se acumularian sin que nadie las vea.
pub unsafe fn recoger(antes: &[String], ahora: &[String]) {
    for r in antes.iter().filter(|r| !ahora.contains(r) && es_captura(r)) {
        let mut de = w(r);
        de.push(0); // la lista acaba en dos ceros
        let mut q: SHFILEOPSTRUCTW = std::mem::zeroed();
        // Borrar (3) a la papelera (0x40), sin preguntas ni ventanas (0x414).
        (q.wFunc, q.pFrom, q.fFlags) = (3, de.as_ptr(), 0x454);
        SHFileOperationW(&mut q);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn dib(ancho: i32, alto: i32, bpp: u16, modo: u32, datos: usize) -> Vec<u8> {
        let mut v = vec![0x40u8; 40 + datos];
        v[..40].fill(0);
        v[0] = 40;
        v[4..8].copy_from_slice(&ancho.to_le_bytes());
        v[8..12].copy_from_slice(&alto.to_le_bytes());
        v[12] = 1;
        v[14..16].copy_from_slice(&bpp.to_le_bytes());
        v[16..20].copy_from_slice(&modo.to_le_bytes());
        v
    }

    #[test]
    fn una_imagen_copiada_rota_se_rechaza() {
        assert_eq!(pixeles_de(&dib(2, 2, 32, 0, 16)), Some(40));
        assert_eq!(pixeles_de(&dib(2, -2, 32, 3, 28)), Some(52));
        assert_eq!(pixeles_de(&dib(3, 2, 24, 0, 24)), Some(40));
        assert_eq!(pixeles_de(&dib(8, 1, 8, 0, 1032)), Some(1064));
        for malo in [vec![], vec![0; 39], dib(2, 2, 32, 0, 15), dib(2, 2, 32, 3, 16), dib(0, 2, 32, 0, 16), dib(2, i32::MIN, 32, 0, 16), dib(i32::MAX, i32::MAX, 32, 0, 16), dib(2, 2, 7, 0, 16), dib(2, 2, 32, 4, 16)] {
            assert_eq!(pixeles_de(&malo), None);
        }
        let mut v = dib(2, 2, 32, 0, 16);
        v[32..36].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(pixeles_de(&v), None, "paleta imposible");
    }

    #[test]
    fn la_captura_se_guarda_como_png() {
        let f = std::env::temp_dir().join(format!("ascua-prueba-{}.png", std::process::id()));
        assert!(unsafe { guardar_png(&dib(64, 48, 32, 0, 64 * 48 * 4), &f) });
        let b = std::fs::read(&f).unwrap();
        std::fs::remove_file(&f).unwrap();
        assert_eq!((&b[1..4], &b[16..24]), (&b"PNG"[..], &[0, 0, 0, 64, 0, 0, 0, 48][..]));
    }

    #[test]
    fn se_abre_justo_lo_guardado() {
        let d = std::env::temp_dir().join(format!("ascua-abrir-{}", std::process::id()));
        std::fs::create_dir_all(d.join("notas")).unwrap();
        for n in ["informe.exe", "notas.exe", "suelto", "bien.txt"] {
            std::fs::write(d.join(n), "").unwrap();
        }
        let r = |n: &str| exacta(&d.join(n).to_string_lossy());
        let v = (r("informe"), r("notas"), r("suelto"), r("bien.txt"), exacta("bien.txt"));
        std::fs::remove_dir_all(&d).unwrap();
        assert_eq!((v.0, v.2, v.4), (None, None, None));
        assert!(v.1.unwrap().ends_with("notas\\") && v.3.unwrap().ends_with("bien.txt"));
    }

    #[test]
    fn solo_se_recogen_las_capturas_propias() {
        let c = carpeta_capturas();
        let r = |n: &str| c.join(n).to_string_lossy().into_owned();
        assert!(es_captura(&r("captura-123.png")) && es_captura(&r("captura-9.bmp")));
        for n in ["captura-.png", "captura-1a.png", "foto.png", "captura-1.txt", "sub\\captura-1.png", "..\\captura-1.png"] {
            assert!(!es_captura(&r(n)), "{n}");
        }
        assert!(!es_captura("C:\\fotos\\captura-123.png"));
    }

    #[test]
    fn agrega_sin_duplicados_y_con_tope() {
        let mut e = Estante::default();
        assert!(!e.agregar(""));
        assert!(!e.agregar("mala\nruta"));
        assert!(e.agregar("C:\\uno.txt"));
        assert!(e.agregar("C:\\dos.txt"));
        assert_eq!(e.items, vec!["C:\\dos.txt", "C:\\uno.txt"]);
        assert!(e.agregar("c:\\UNO.TXT"));
        assert_eq!(e.items[0], "C:\\uno.txt");
        assert!(!e.agregar("C:\\uno.txt"));
        for k in 0..25 {
            e.agregar(&format!("C:\\f{k}.txt"));
        }
        assert_eq!(e.items.len(), MAX_ARCHIVOS);
        assert!(e.quitar(0));
        assert_eq!(e.items.len(), MAX_ARCHIVOS - 1);
        assert!(e.limpiar());
        assert!(e.items.is_empty());
    }

    #[test]
    fn serializa_con_bom_y_extrae_nombre() {
        let mut e = Estante::default();
        e.agregar("C:\\carpeta\\informe.pdf");
        e.agregar("C:\\notas\\");
        let cargado = Estante::de_texto(&format!("\u{feff}{}", e.texto()));
        assert_eq!(cargado, e);
        assert_eq!(nombre("C:\\carpeta\\informe.pdf"), "informe.pdf");
        assert_eq!(nombre("C:\\notas\\"), "notas");
    }
}
