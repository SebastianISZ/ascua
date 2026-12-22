//! Lo que suena: titulo, artista, caratula y controles, con la interfaz publica de Windows que usan los botones multimedia del
//! teclado. Sirve para cualquier reproductor o navegador que se anuncie a Windows. Trabaja en su propio hilo, que solo existe
//! mientras el Centro esta abierto: un reproductor que no contesta no bloquea la ventana.

use crate::audio::Fin;
use crate::com::*;
use crate::win::*;
use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const CLASE: &str = "Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager";
const IID_GESTOR: Guid = Guid(0x2050C4EE, 0x11A0, 0x57DE, [0xAE, 0xD7, 0xC9, 0x7C, 0x70, 0x33, 0x82, 0x45]);
const IID_ESPERA: Guid = Guid(0x00000036, 0x0000, 0x0000, [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46]);
const IID_FLUJO: Guid = Guid(0x0000000C, 0x0000, 0x0000, [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46]);
const REPASO_MS: u64 = 1000;
const ESPERA_MS: u64 = 1500;
/// Repasos en los que se pide la caratula tras cambiar de cancion: muchos programas la mandan un poco despues que el titulo.
const PEDIR_CARATULA: [u32; 4] = [0, 1, 3, 8];

#[derive(Clone, PartialEq, Default)]
pub struct Pista {
    pub titulo: String,
    pub artista: String,
    pub programa: String,
    pub suena: bool,
    pub anterior: bool,
    pub alternar: bool,
    pub siguiente: bool,
    /// Se puede saltar a otro punto.
    pub mover: bool,
    /// Milisegundos; 0 si no se sabe.
    pub dura: i64,
    va: i64,
    /// Reloj de Windows cuando `va` era cierto.
    momento: u64,
    ritmo: f64,
    /// Cuadrado ARGB premultiplicado con las esquinas ya redondeadas.
    pub caratula: Option<Arc<Vec<u32>>>,
}

impl Pista {
    /// Por donde va en este momento.
    pub fn va(&self, ahora: u64) -> i64 {
        let v = self.va + if self.suena { (ahora.saturating_sub(self.momento) as f64 * self.ritmo) as i64 } else { 0 };
        v.clamp(0, self.dura.max(0))
    }

    #[cfg(test)]
    pub fn de_muestra(titulo: &str, artista: &str, programa: &str) -> Pista {
        Pista { titulo: titulo.into(), artista: artista.into(), programa: programa.into(), suena: true, anterior: true, alternar: true, siguiente: true, mover: true, dura: 225_000, va: 92_000, momento: 0, ritmo: 0.0, caratula: None }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pedido {
    Anterior,
    Alternar,
    Siguiente,
    /// Milisegundos.
    Mover(i64),
}

pub struct Musica {
    pedidos: Sender<Pedido>,
    ultima: Arc<Mutex<Option<Pista>>>,
}

impl Musica {
    /// Avisa a la ventana `h` con el mensaje `m` cada vez que algo cambia. `lado`: de la caratula, en pixeles.
    pub fn abrir(h: HWND, m: u32, lado: usize, radio: f64) -> Musica {
        let (pedidos, llegan) = channel();
        let ultima = Arc::new(Mutex::new(None));
        let (sale, h) = (ultima.clone(), h as usize);
        std::thread::spawn(move || unsafe {
            let _fin = Fin::libre();
            let Some(mut t) = Trabajo::nuevo(lado, radio) else { return };
            let mut espera = 0;
            loop {
                let pedido = match llegan.recv_timeout(Duration::from_millis(espera)) {
                    Ok(p) => Some(p),
                    Err(RecvTimeoutError::Timeout) => None,
                    Err(RecvTimeoutError::Disconnected) => return, // la isla se plego
                };
                if let Some(p) = pedido {
                    t.usar(p);
                }
                let nueva = t.leer();
                let mut u = sale.lock().unwrap_or_else(|e| e.into_inner());
                if *u != nueva {
                    *u = nueva;
                    PostMessageW(h as HWND, m, 0, 0);
                }
                drop(u);
                espera = if pedido.is_some() { 200 } else { REPASO_MS }; // tras un boton, el programa tarda un poco en cambiar
            }
        });
        Musica { pedidos, ultima }
    }

    #[cfg(test)]
    pub fn de_muestra(p: Pista) -> Musica {
        Musica { pedidos: channel().0, ultima: Arc::new(Mutex::new(Some(p))) }
    }

    pub fn pista(&self) -> Option<Pista> {
        self.ultima.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn pedir(&self, p: Pedido) {
        let _ = self.pedidos.send(p);
    }
}

/// Lo que solo toca el hilo de la musica.
struct Trabajo {
    gestor: Com,
    lado: usize,
    radio: f64,
    gdi: usize,
    /// Cancion a la que pertenece la caratula y repasos desde que empezo.
    clave: String,
    repasos: u32,
    caratula: Option<Arc<Vec<u32>>>,
    programa: (String, String),
}

/// Llama al metodo `i`, que solo devuelve un objeto.
unsafe fn pide(o: &Com, i: usize) -> Option<Com> {
    let mut p: Obj = null_mut();
    let f: unsafe extern "system" fn(Obj, *mut Obj) -> i32 = std::mem::transmute(metodo(o.0, i));
    obj(f(o.0, &mut p), p)
}

unsafe fn si(o: &Com, i: usize) -> bool {
    let mut v = 0u8;
    let f: unsafe extern "system" fn(Obj, *mut u8) -> i32 = std::mem::transmute(metodo(o.0, i));
    f(o.0, &mut v) >= 0 && v != 0
}

unsafe fn largo(o: &Com, i: usize) -> i64 {
    let mut v = 0i64;
    let f: unsafe extern "system" fn(Obj, *mut i64) -> i32 = std::mem::transmute(metodo(o.0, i));
    if f(o.0, &mut v) >= 0 { v } else { 0 }
}

unsafe fn texto(o: &Com, i: usize) -> String {
    let mut p: Obj = null_mut();
    let f: unsafe extern "system" fn(Obj, *mut Obj) -> i32 = std::mem::transmute(metodo(o.0, i));
    if f(o.0, &mut p) < 0 || p.is_null() {
        return String::new();
    }
    let mut n = 0u32;
    let t = WindowsGetStringRawBuffer(p, &mut n);
    let s = if t.is_null() { String::new() } else { String::from_utf16_lossy(std::slice::from_raw_parts(t, (n as usize).min(300))) };
    WindowsDeleteString(p);
    s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>().trim().to_string()
}

/// Espera a que acabe una operacion de Windows y devuelve su resultado.
unsafe fn esperar(op: Com) -> Option<Com> {
    let e = como(&op, &IID_ESPERA)?;
    let fin = Instant::now() + Duration::from_millis(ESPERA_MS);
    loop {
        match crate::audio::leer_i32(&e, 7)? {
            0 if Instant::now() < fin => std::thread::sleep(Duration::from_millis(3)),
            1 => return pide(&op, 8),
            _ => return None,
        }
    }
}

impl Trabajo {
    unsafe fn nuevo(lado: usize, radio: f64) -> Option<Trabajo> {
        let (t, mut nombre) = (w(CLASE), null_mut());
        if WindowsCreateString(t.as_ptr(), t.len() as u32 - 1, &mut nombre) < 0 {
            return None;
        }
        let mut p: Obj = null_mut();
        let f = obj(RoGetActivationFactory(nombre, IID_GESTOR.ptr(), &mut p), p);
        WindowsDeleteString(nombre);
        let gestor = esperar(pide(&f?, 6)?)?;
        let mut gdi = 0;
        let entrada = GdiplusStartupInput { version: 1, callback: 0, sin_hilo: 0, sin_codecs: 0 };
        if GdiplusStartup(&mut gdi, &entrada, null_mut()) != 0 {
            gdi = 0;
        }
        Some(Trabajo { gestor, lado, radio, gdi, clave: String::new(), repasos: 0, caratula: None, programa: Default::default() })
    }

    /// El programa que suena; si ninguno, el que Windows considera actual.
    unsafe fn sesion(&self) -> Option<Com> {
        let lista = pide(&self.gestor, 7);
        if let Some(l) = lista {
            let uno: unsafe extern "system" fn(Obj, u32, *mut Obj) -> i32 = std::mem::transmute(metodo(l.0, 6));
            for i in 0..crate::audio::leer_i32(&l, 7).unwrap_or(0).clamp(0, 32) as u32 {
                let mut p: Obj = null_mut();
                if let Some(s) = obj(uno(l.0, i, &mut p), p).filter(|s| pide(s, 9).map_or(false, |e| crate::audio::leer_i32(&e, 7) == Some(4))) {
                    return Some(s);
                }
            }
        }
        pide(&self.gestor, 6)
    }

    unsafe fn usar(&self, p: Pedido) {
        let Some(s) = self.sesion() else { return };
        match p {
            Pedido::Anterior => drop(pide(&s, 17)),
            Pedido::Alternar => drop(pide(&s, 20)),
            Pedido::Siguiente => drop(pide(&s, 16)),
            Pedido::Mover(ms) => {
                let mut o: Obj = null_mut();
                let f: unsafe extern "system" fn(Obj, i64, *mut Obj) -> i32 = std::mem::transmute(metodo(s.0, 24));
                drop(obj(f(s.0, ms.max(0) * 10_000, &mut o), o));
            }
        }
    }

    unsafe fn leer(&mut self) -> Option<Pista> {
        let s = self.sesion()?;
        let m = esperar(pide(&s, 7)?)?;
        let mut p = Pista { titulo: texto(&m, 6), artista: texto(&m, 9), ritmo: 1.0, ..Default::default() };
        if p.titulo.is_empty() && p.artista.is_empty() {
            return None;
        }
        let id = texto(&s, 6);
        if self.programa.0 != id {
            self.programa = (id.clone(), nombre_de(&id));
        }
        p.programa = self.programa.1.clone();
        if let Some(e) = pide(&s, 9) {
            p.suena = crate::audio::leer_i32(&e, 7) == Some(4);
            if let Some(c) = pide(&e, 6) {
                (p.anterior, p.alternar, p.siguiente, p.mover) = (si(&c, 13), si(&c, 16) || si(&c, 6) || si(&c, 7), si(&c, 12), si(&c, 20));
            }
        }
        if let Some(l) = pide(&s, 8) {
            let inicio = largo(&l, 6);
            p.dura = ((largo(&l, 7) - inicio) / 10_000).clamp(0, 7 * 86_400_000);
            let va = (largo(&l, 10) - inicio) / 10_000;
            // El programa solo cuenta por donde va de vez en cuando: se suma lo que paso desde entonces.
            let ahora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
            let hace = if p.suena { (ahora + 11_644_473_600_000 - largo(&l, 11) / 10_000).max(0) } else { 0 };
            p.va = if hace <= p.dura { (va + hace).clamp(0, p.dura) } else { va.clamp(0, p.dura) };
            p.momento = GetTickCount64();
            // Entre dos repasos sin cambios la cuenta es la misma: no se redibuja por un baile de milisegundos.
            p.va = p.va / 500 * 500;
            p.momento = p.momento / 500 * 500;
        }
        let clave = format!("{id}\n{}\n{}", p.titulo, p.artista);
        if self.clave != clave {
            (self.clave, self.repasos, self.caratula) = (clave, 0, None);
        }
        if PEDIR_CARATULA.contains(&self.repasos) {
            if let Some(c) = pide(&m, 15).and_then(|r| self.abrir_caratula(&r)) {
                if self.caratula.as_deref() != Some(&c) {
                    self.caratula = Some(Arc::new(c));
                }
            }
        }
        self.repasos = self.repasos.saturating_add(1);
        p.caratula = self.caratula.clone();
        Some(p)
    }

    /// La imagen la manda otro programa: se abre con el lector de Windows, con tope de tamano, y se reduce al momento.
    unsafe fn abrir_caratula(&self, referencia: &Com) -> Option<Vec<u32>> {
        if self.gdi == 0 {
            return None;
        }
        let flujo = esperar(pide(referencia, 6)?)?;
        let mut p: Obj = null_mut();
        let flujo = obj(CreateStreamOverRandomAccessStream(flujo.0, IID_FLUJO.ptr(), &mut p), p)?;
        let flujo = copia_segura(&flujo)?;
        let (mut img, mut hoja, mut g) = (null_mut(), null_mut(), null_mut());
        if GdipCreateBitmapFromStream(flujo.0, &mut img) != 0 || img.is_null() {
            return None;
        }
        let (mut an, mut al) = (0u32, 0u32);
        GdipGetImageWidth(img, &mut an);
        GdipGetImageHeight(img, &mut al);
        let l = self.lado as i32;
        let mut px = vec![0u32; self.lado * self.lado];
        let mut bien = false;
        if (1..=LADO_MAX).contains(&an) && (1..=LADO_MAX).contains(&al) && GdipCreateBitmapFromScan0(l, l, l * 4, 0xE200B, px.as_mut_ptr() as *mut c_void, &mut hoja) == 0 {
            if GdipGetImageGraphicsContext(hoja, &mut g) == 0 {
                GdipSetInterpolationMode(g, 7);
                GdipSetPixelOffsetMode(g, 2);
                let c = an.min(al) as i32; // el cuadrado del centro
                bien = GdipDrawImageRectRectI(g, img, 0, 0, l, l, (an as i32 - c) / 2, (al as i32 - c) / 2, c, c, 2, std::ptr::null(), 0, null_mut()) == 0;
                GdipDeleteGraphics(g);
            }
            GdipDisposeImage(hoja);
        }
        GdipDisposeImage(img);
        redondear(&mut px, self.lado, self.radio);
        bien.then_some(px)
    }
}

impl Drop for Trabajo {
    fn drop(&mut self) {
        if self.gdi != 0 {
            unsafe { GdiplusShutdown(self.gdi) }
        }
    }
}

/// Topes de una caratula: bytes y pixeles de lado.
const BYTES_MAX: usize = 8 << 20;
const LADO_MAX: u32 = 4096;

/// Copia la imagen en memoria propia, con tope, y la revisa ahi: el flujo es de otro programa y podria decir un tamano y dar
/// otro, o cambiar entre la revision y la lectura. El lector de Windows solo recibe la copia.
unsafe fn copia_segura(flujo: &Com) -> Option<Com> {
    let leer: unsafe extern "system" fn(Obj, *mut u8, u32, *mut u32) -> i32 = std::mem::transmute(metodo(flujo.0, 3));
    let (mut todo, mut trozo) = (Vec::new(), vec![0u8; 64 << 10]);
    loop {
        let mut n = 0u32;
        if leer(flujo.0, trozo.as_mut_ptr(), trozo.len() as u32, &mut n) < 0 {
            return None;
        }
        if n == 0 {
            break;
        }
        todo.extend_from_slice(&trozo[..(n as usize).min(trozo.len())]);
        if todo.len() > BYTES_MAX {
            return None;
        }
    }
    if !conocida(&todo) {
        return None;
    }
    obj(0, SHCreateMemStream(todo.as_ptr(), todo.len() as u32)) // Windows guarda su propia copia
}

/// Solo PNG, JPEG, GIF y BMP, y sin medidas desproporcionadas cuando la cabecera las dice. Fuera quedan los metarchivos
/// (WMF y EMF), que no son una imagen sino ordenes de dibujo.
fn conocida(b: &[u8]) -> bool {
    let medida = |i: usize, grande: bool| b.get(i..i + 4).and_then(|v| v.try_into().ok()).map_or(false, |v: [u8; 4]| {
        (1..=LADO_MAX).contains(&if grande { u32::from_be_bytes(v) } else { (i32::from_le_bytes(v)).unsigned_abs() })
    });
    if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        return medida(16, true) && medida(20, true);
    }
    if b.starts_with(b"BM") {
        return medida(18, false) && medida(22, false);
    }
    b.starts_with(&[0xFF, 0xD8, 0xFF]) || b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a")
}

/// Recorta las esquinas de un cuadrado premultiplicado, con el borde suave.
fn redondear(px: &mut [u32], lado: usize, r: f64) {
    for (i, p) in px.iter_mut().enumerate() {
        let eje = |v: usize| (r - (v as f64 + 0.5)).max(v as f64 + 0.5 - (lado as f64 - r)).max(0.0);
        let d = eje(i % lado).hypot(eje(i / lado));
        let c = ((r + 0.5 - d).clamp(0.0, 1.0) * 256.0) as u32;
        if c < 256 {
            *p = [24, 16, 8, 0].iter().fold(0, |s, k| s | (((*p >> k) & 255) * c >> 8) << k);
        }
    }
}

/// Nombre del programa que suena a partir del identificador que da a Windows.
fn nombre_de(id: &str) -> String {
    let corto = || {
        let t = id.rsplit(['\\', '/']).next().unwrap_or(id);
        let t = t.split('!').next().unwrap_or(t);
        crate::procesos::sin_extension(t).to_string()
    };
    unsafe { crate::programa::nombre(&format!("shell:AppsFolder\\{id}")) }.unwrap_or_else(corto)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Con flujos de Windows de verdad: lo que llega al lector es la copia revisada, entera y desde el principio.
    #[test]
    fn la_caratula_se_copia_con_tope_y_se_revisa_en_la_copia() {
        unsafe {
            let pasa = |b: &[u8]| copia_segura(&Com(SHCreateMemStream(b.as_ptr(), b.len() as u32)));
            let mut foto = [&[0xFF, 0xD8, 0xFF, 0xE0][..], &[7; 200_000]].concat();
            let otra = copia_segura(&pasa(&foto).unwrap()).unwrap();
            let leer: unsafe extern "system" fn(Obj, *mut u8, u32, *mut u32) -> i32 = std::mem::transmute(metodo(otra.0, 3));
            let (mut v, mut n) = (vec![0u8; foto.len() + 9], 0u32);
            leer(otra.0, v.as_mut_ptr(), v.len() as u32, &mut n);
            assert!(n as usize == foto.len() && v[..foto.len()] == foto[..]);
            assert!(pasa(&[0xD7, 0xCD, 0xC6, 0x9A, 0, 0]).is_none());
            foto.resize(BYTES_MAX + 1, 0);
            assert!(pasa(&foto).is_none() && pasa(&foto[..BYTES_MAX]).is_some());
        }
    }

    #[test]
    fn solo_se_abren_caratulas_de_formato_y_medida_normales() {
        let png = |an: u32, al: u32| [b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".as_slice(), &an.to_be_bytes(), &al.to_be_bytes()].concat();
        assert!(conocida(&png(640, 640)) && conocida(&[0xFF, 0xD8, 0xFF, 0xE0]) && conocida(b"GIF89a"));
        assert!(!conocida(&png(60_000, 60_000)) && !conocida(&png(0, 10)) && !conocida(&png(9, 9)[..18]));
        let bmp = |an: i32| [b"BM".as_slice(), &[0; 16], &an.to_le_bytes(), &(-300i32).to_le_bytes()].concat();
        assert!(conocida(&bmp(300)) && !conocida(&bmp(i32::MIN)));
        // Metarchivos, vacio y basura.
        assert!(![&[0xD7, 0xCD, 0xC6, 0x9A][..], &[1, 0, 0, 0], b"", b"RIFF"].iter().any(|b| conocida(b)));
    }

    #[test]
    fn la_posicion_avanza_sola_y_no_se_pasa() {
        let p = Pista { suena: true, dura: 10_000, va: 4000, momento: 1000, ritmo: 1.0, ..Default::default() };
        assert_eq!((p.va(1000), p.va(3500), p.va(99_000), p.va(0)), (4000, 6500, 10_000, 4000));
        assert_eq!(Pista { suena: false, ..p.clone() }.va(9000), 4000);
        assert_eq!(Pista { dura: 0, ..p }.va(9000), 0);
    }

    #[test]
    fn las_esquinas_quedan_transparentes() {
        let mut v = vec![0xFFFF_FFFF; 96 * 96];
        redondear(&mut v, 96, 12.0);
        assert_eq!((v[0], v[95], v[96 * 95], v[96 * 48], v[48]), (0, 0, 0, 0xFFFF_FFFF, 0xFFFF_FFFF));
        assert!(v.iter().any(|p| *p >> 24 > 0 && *p >> 24 < 255), "sin borde suave");
    }

    /// Diagnostico con lo que suene ahora: `cargo test --release -- --ignored --nocapture musica_real`
    #[test]
    #[ignore]
    fn musica_real() {
        unsafe {
            let _fin = Fin::libre();
            let mut t = Trabajo::nuevo(96, 12.0).expect("la musica de Windows no responde");
            for _ in 0..4 {
                let i = Instant::now();
                match t.leer() {
                    Some(p) => println!("titulo {} letras, artista {} letras, programa «{}», suena={} botones={:?} dura={} va={} caratula={} en {:.1} ms", p.titulo.chars().count(), p.artista.chars().count(), p.programa, p.suena, (p.anterior, p.alternar, p.siguiente, p.mover), p.dura, p.va, p.caratula.is_some(), i.elapsed().as_secs_f64() * 1000.0),
                    None => println!("nada en {:.1} ms", i.elapsed().as_secs_f64() * 1000.0),
                }
                std::thread::sleep(Duration::from_millis(700));
            }
        }
    }
}
