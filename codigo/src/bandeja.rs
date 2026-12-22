//! Icono del area de notificacion (bandeja). El icono se genera por codigo con la marca de Ascua: sin archivos de imagen.

use crate::lienzo::Lienzo;
use crate::win::*;
use std::ffi::c_void;

pub const CALLBACK: u32 = WM_APP + 1;
/// Los dos iconos: el de Ascua y el del mezclador de sonido.
pub const ASCUA: u32 = 1;
pub const SONIDO: u32 = 2;
/// Aviso de Windows: se hizo clic en la notificacion.
pub const CLIC_AVISO: u32 = 0x405;

/// Icono de Windows a partir de pixeles ARGB sin premultiplicar: Windows multiplica por el alfa al crearlo.
unsafe fn icono_de(px: &[u32], n: i32) -> HANDLE {
    let (color, mascara) = (CreateBitmap(n, n, 1, 32, px.as_ptr() as *const c_void), CreateBitmap(n, n, 1, 1, std::ptr::null()));
    let icono = CreateIconIndirect(&ICONINFO { fIcon: 1, xHotspot: 0, yHotspot: 0, hbmMask: mascara, hbmColor: color });
    DeleteObject(color);
    DeleteObject(mascara);
    icono
}

/// Icono de n x n con la marca (la A hecha zorro). Se pide al tamano exacto que usa el sistema para que quede nitido.
pub unsafe fn crear_icono(n: i32) -> HANDLE {
    let Some(mut l) = Lienzo::nuevo(n, n, 1.0) else { return std::ptr::null_mut() };
    l.limpiar(0);
    l.marca(0.0, 0.0, n as f64);
    let color = l.copiar(0.0, 0.0, n as f64, n as f64);
    let forma = l.pixeles_icono(n as f64 * 28.0 / 128.0);
    let px: Vec<u32> = color.iter().zip(&forma).map(|(c, f)| f & 0xFF00_0000 | c & 0xFF_FFFF).collect();
    icono_de(&px, n)
}

/// Lo que cuenta el icono del mezclador: barras encendidas (0 a 3) o silencio.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Nivel {
    Barras(u8),
    Mudo,
}

impl Nivel {
    pub fn de(volumen: f32, mudo: bool) -> Nivel {
        if mudo { Nivel::Mudo } else { Nivel::Barras((volumen * 3.0).ceil().clamp(0.0, 3.0) as u8) }
    }
}

const ALTAVOZ: &str = "M 0.3 6.5 Q 0.3 5.4 1.4 5.4 L 2.5 5.4 Q 2.9 5.4 3.2 5.1 L 5.4 3 Q 6.8 1.9 6.8 3.6 L 6.8 12.4 Q 6.8 14.1 5.4 13 L 3.2 10.9 Q 2.9 10.6 2.5 10.6 L 1.4 10.6 Q 0.3 10.6 0.3 9.5 Z";
const EQUIS: [&str; 2] = ["M 9.4 6.6 Q 8.7 5.9 9.4 5.2 Q 10.1 4.5 10.8 5.2 L 15 9.4 Q 15.7 10.1 15 10.8 Q 14.3 11.5 13.6 10.8 Z", "M 13.6 5.2 Q 14.3 4.5 15 5.2 Q 15.7 5.9 15 6.6 L 10.8 10.8 Q 10.1 11.5 9.4 10.8 Q 8.7 10.1 9.4 9.4 Z"];

/// Altavoz del mezclador: todo blanco o negro segun la barra de tareas, como los demas
/// iconos de Windows, con tantas barras llenas como volumen haya. Las barras caen en pixeles enteros para que no se vean borrosas.
fn pixeles_sonido(n: i32, barra_oscura: bool, nivel: Nivel) -> Vec<u32> {
    let k = n as f64 / 16.0;
    // Se dibuja en blanco sobre negro: cada pixel es la cobertura.
    let capa = |f: &dyn Fn(&mut Lienzo)| -> Vec<u32> {
        let Some(mut l) = Lienzo::nuevo(n, n, 1.0) else { return vec![0; (n * n) as usize] };
        l.limpiar(0);
        f(&mut l);
        l.copiar(0.0, 0.0, n as f64, n as f64).iter().map(|p| p & 255).collect()
    };
    let barra = |l: &mut Lienzo, i: u8, a: f64| {
        let ancho = (2.0 * k).floor();
        let mut alto = ((4 + 4 * i) as f64 * k).round();
        alto += (n as f64 - alto) % 2.0; // misma paridad que el icono: queda centrada en pixeles enteros
        l.rrect(((8 + 3 * i) as f64 * k).round(), (n as f64 - alto) / 2.0, ancho, alto, ancho * 0.4, 0xFF_FFFF, a);
    };
    let forma = capa(&|l| {
        l.trazado(ALTAVOZ, k, 0xFF_FFFF);
        match nivel {
            Nivel::Barras(b) => (0..3).for_each(|i| barra(l, i, if i < b { 1.0 } else { 0.38 })),
            Nivel::Mudo => EQUIS.iter().for_each(|d| l.trazado(d, k, 0xFF_FFFF)),
        }
    });
    let tinta = if barra_oscura { 0xFF_FFFF } else { 0x1D_1814 };
    forma.iter().map(|a| a << 24 | tinta).collect()
}

pub unsafe fn crear_icono_sonido(n: i32, barra_oscura: bool, nivel: Nivel) -> HANDLE {
    icono_de(&pixeles_sonido(n, barra_oscura, nivel), n)
}

/// Rectangulo en pantalla del icono del mezclador, si se ve.
pub unsafe fn rect_sonido(hwnd: HWND) -> Option<RECT> {
    let mut r = RECT::default();
    let cual = NOTIFYICONIDENTIFIER { cbSize: std::mem::size_of::<NOTIFYICONIDENTIFIER>() as u32, hWnd: hwnd, uID: SONIDO, guidItem: [0; 4] };
    (Shell_NotifyIconGetRect(&cual, &mut r) == 0).then_some(r)
}

/// Escucha la rueda del raton aunque Ascua no este al frente. Solo se activa con el puntero sobre el icono del mezclador:
/// Windows no manda la rueda a los iconos de la bandeja.
pub unsafe fn oir_rueda(hwnd: HWND, si: bool) {
    let d = RAWINPUTDEVICE { usUsagePage: 1, usUsage: 2, dwFlags: if si { 0x100 } else { 1 }, hwndTarget: if si { hwnd } else { std::ptr::null_mut() } };
    RegisterRawInputDevices(&d, 1, std::mem::size_of::<RAWINPUTDEVICE>() as u32);
}

/// Pasos de rueda que trae un mensaje WM_INPUT (positivo hacia arriba).
pub unsafe fn giro(lp: isize) -> f32 {
    let mut d = RAWINPUT_RATON::default();
    let mut tam = std::mem::size_of::<RAWINPUT_RATON>() as u32;
    let leido = GetRawInputData(lp, 0x1000_0003, &mut d as *mut RAWINPUT_RATON as *mut c_void, &mut tam, 24);
    if leido != u32::MAX && leido > 0 && d.tipo == 0 && d.botones & 0x400 != 0 { d.giro as f32 / 120.0 } else { 0.0 }
}

unsafe fn datos(hwnd: HWND, id: u32, icono: HANDLE, texto: &str) -> NOTIFYICONDATAW {
    let mut d: NOTIFYICONDATAW = std::mem::zeroed();
    d.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    d.hWnd = hwnd;
    d.uID = id;
    d.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    d.uCallbackMessage = CALLBACK;
    d.hIcon = icono;
    for (i, c) in texto.encode_utf16().take(127).enumerate() {
        d.szTip[i] = c;
    }
    d
}

/// false si el Explorador no lo acepto (arranque de Windows, Explorador ocupado): hay que volver a intentarlo.
pub unsafe fn anadir(hwnd: HWND, id: u32, icono: HANDLE, texto: &str) -> bool {
    let mut d = datos(hwnd, id, icono, texto);
    // Tras un tiempo de espera agotado puede haber quedado puesto: entonces ADD falla siempre y MODIFY funciona.
    Shell_NotifyIconW(NIM_ADD, &mut d) != 0 || Shell_NotifyIconW(NIM_MODIFY, &mut d) != 0
}

/// Cambia el dibujo y el texto de un icono ya puesto.
pub unsafe fn cambiar(hwnd: HWND, id: u32, icono: HANDLE, texto: &str) -> bool {
    Shell_NotifyIconW(NIM_MODIFY, &mut datos(hwnd, id, icono, texto)) != 0
}

/// Notificacion de Windows que sale del icono de Ascua. Si «No molestar» esta puesto, Windows la guarda sin interrumpir.
pub unsafe fn avisar(hwnd: HWND, icono: HANDLE, titulo: &str, texto: &str) -> bool {
    let mut d: NOTIFYICONDATAW = std::mem::zeroed();
    d.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    (d.hWnd, d.uID, d.uFlags) = (hwnd, ASCUA, 0x10); // NIF_INFO
    (d.dwInfoFlags, d.hBalloonIcon) = (0x4 | 0x20 | 0x80, icono); // icono propio y grande, respetando el tiempo de silencio
    titulo.encode_utf16().take(63).zip(&mut d.szInfoTitle).for_each(|(c, x)| *x = c);
    texto.encode_utf16().take(255).zip(&mut d.szInfo).for_each(|(c, x)| *x = c);
    Shell_NotifyIconW(NIM_MODIFY, &mut d) != 0
}

pub unsafe fn quitar(hwnd: HWND, id: u32) {
    let mut d = datos(hwnd, id, std::ptr::null_mut(), "");
    Shell_NotifyIconW(NIM_DELETE, &mut d);
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn las_barras_siguen_al_volumen() {
        let b = |v| Nivel::de(v, false);
        assert_eq!([b(0.0), b(0.01), b(0.33), b(0.5), b(0.67), b(1.0)], [0, 1, 1, 2, 3, 3].map(Nivel::Barras));
        assert_eq!(Nivel::de(0.5, true), Nivel::Mudo);
    }

    /// Lo que Windows pinta con el icono es el color pedido: con pixeles premultiplicados salia apagado.
    #[test]
    fn windows_pinta_el_icono_con_su_color() {
        #[link(name = "user32")]
        extern "system" {
            fn DrawIconEx(dc: HDC, x: i32, y: i32, i: HANDLE, w: i32, h: i32, paso: u32, fondo: HANDLE, flags: u32) -> BOOL;
        }
        unsafe {
            let i = icono_de(&[0x80FF_FFFF; 256], 16);
            let mut l = Lienzo::nuevo(16, 16, 1.0).unwrap();
            l.limpiar(0);
            assert!(DrawIconEx(l.dc(), 0, 0, i, 16, 16, 0, std::ptr::null_mut(), 3) != 0);
            GdiFlush();
            DestroyIcon(i);
            let v = l.copiar(8.0, 8.0, 1.0, 1.0)[0] & 255;
            assert!((126..=130).contains(&v), "blanco al 50 % sobre negro: {v}");
        }
    }

    #[test]
    fn el_icono_del_mezclador_es_nitido_en_cada_escala() {
        for n in [16, 20, 24, 32, 40, 48, 64] {
            let px = pixeles_sonido(n, true, Nivel::Barras(3));
            // La fila central cruza las tres barras: cada una de un color pleno, sin columnas a medias.
            let fila = &px[(n / 2 * n + n / 2) as usize..((n / 2 + 1) * n) as usize];
            assert!(fila.iter().all(|p| matches!(p >> 24, 0 | 255)), "borroso a {n}");
            assert_eq!(fila.iter().filter(|p| **p == 0xFFFF_FFFF).count() as i32, 3 * (n / 8), "barras desiguales a {n}");
        }
    }

    /// Hoja con los estados del icono: `ASCUA_SALIDA=<carpeta> cargo test --release -- --ignored exporta_sonido`
    #[test]
    #[ignore = "genera imagenes para revisar"]
    fn exporta_sonido() {
        let ruta = std::env::var("ASCUA_SALIDA").expect("ASCUA_SALIDA");
        for n in [16, 20, 24, 32, 64] {
            for (o, osc) in [true, false].into_iter().enumerate() {
                for (k, v) in [Nivel::Barras(0), Nivel::Barras(1), Nivel::Barras(2), Nivel::Barras(3), Nivel::Mudo].into_iter().enumerate() {
                    let b: Vec<u8> = pixeles_sonido(n, osc, v).iter().flat_map(|p| p.to_le_bytes()).collect();
                    std::fs::write(format!("{ruta}/sonido-{n}-{o}-{k}.raw"), b).unwrap();
                }
            }
        }
    }

    /// Material de `recursos/ascua.ico`: la marca dibujada por la propia app. Lo llama `recursos/crear_icono.ps1`.
    #[test]
    #[ignore = "genera los tamanos del icono del ejecutable"]
    fn exporta_icono() {
        for n in [16, 20, 24, 32, 40, 48, 64, 256] {
            let mut l = Lienzo::nuevo(n, n, 1.0).unwrap();
            l.limpiar(0);
            l.marca(0.0, 0.0, n as f64);
            let b: Vec<u8> = l.pixeles_icono(n as f64 * 28.0 / 128.0).iter().flat_map(|p| p.to_le_bytes()).collect();
            std::fs::write(format!("target/icono-{n}.raw"), b).unwrap();
        }
    }
}
