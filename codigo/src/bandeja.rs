//! Icono del area de notificacion (bandeja). El icono se genera por codigo con la marca de Ascua: sin archivos de imagen.

use crate::lienzo::Lienzo;
use crate::win::*;
use std::ffi::c_void;

pub const CALLBACK: u32 = WM_APP + 1;
/// Los iconos: el de Ascua, el del sonido y el del microfono.
pub const ASCUA: u32 = 1;
pub const SONIDO: u32 = 2;
pub const MICRO: u32 = 3;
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

type Punto = (f64, f64);

/// Arco de `a` a `b` grados con centro `c`; 0 a la derecha, 90 abajo.
fn arco(c: Punto, r: f64, a: f64, b: f64) -> Vec<Punto> {
    (0..=16).map(|i| (a + (b - a) * i as f64 / 16.0).to_radians()).map(|t| (c.0 + r * t.cos(), c.1 + r * t.sin())).collect()
}

/// Lo que cubre de cada pixel una linea de `grosor` con puntas redondas, en una caja de 16 llevada a `n` pixeles.
fn linea(n: i32, puntos: &[Punto], grosor: f64) -> Vec<f64> {
    let k = n as f64 / 16.0;
    let g = (grosor * k).max(1.0) / 2.0;
    (0..n * n).map(|i| {
        let (x, y) = ((i % n) as f64 + 0.5, (i / n) as f64 + 0.5);
        let d = puntos.windows(2).map(|p| {
            let ((ax, ay), (bx, by)) = ((p[0].0 * k, p[0].1 * k), (p[1].0 * k, p[1].1 * k));
            let (dx, dy) = (bx - ax, by - ay);
            let t = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy).max(1e-9)).clamp(0.0, 1.0);
            (x - ax - t * dx).hypot(y - ay - t * dy)
        });
        (g + 0.5 - d.fold(f64::MAX, f64::min)).clamp(0.0, 1.0)
    }).collect()
}

const TRAZO: f64 = 1.15;
/// Contorno del altavoz.
const ALTAVOZ: [Punto; 7] = [(1.3, 6.1), (3.4, 6.1), (6.9, 3.1), (6.9, 12.9), (3.4, 9.9), (1.3, 9.9), (1.3, 6.1)];

fn unir(a: &mut [f64], b: &[f64], fuerza: f64) {
    a.iter_mut().zip(b).for_each(|(a, b)| *a = a.max(b * fuerza));
}

fn tenir(forma: &[f64], tinta: u32) -> Vec<u32> {
    forma.iter().map(|a| ((a * 255.0).round() as u32) << 24 | tinta).collect()
}

fn tinta(barra_oscura: bool) -> u32 {
    if barra_oscura { 0xFF_FFFF } else { 0x1D_1814 }
}

/// Altavoz a linea fina, como los iconos de Windows 11 y del color de la barra, con tantas ondas encendidas como volumen haya.
fn pixeles_sonido(n: i32, barra_oscura: bool, nivel: Nivel) -> Vec<u32> {
    let mut f = linea(n, &ALTAVOZ, TRAZO);
    match nivel {
        Nivel::Barras(b) => (0..3).for_each(|i| unir(&mut f, &linea(n, &arco((6.4, 8.0), 3.4 + 2.5 * i as f64, -40.0, 40.0), TRAZO), if i < b { 1.0 } else { 0.30 })),
        Nivel::Mudo => [[(10.0, 6.0), (14.0, 10.0)], [(14.0, 6.0), (10.0, 10.0)]].iter().for_each(|p| unir(&mut f, &linea(n, p, TRAZO), 1.0)),
    }
    tenir(&f, tinta(barra_oscura))
}

/// Lo que cuenta el icono del microfono.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Voz {
    Libre,
    EnUso,
    Muda,
}

/// Microfono a linea fina: relleno y verde si alguien lo usa, tachado y rojo si esta en silencio.
fn pixeles_micro(n: i32, barra_oscura: bool, voz: Voz) -> Vec<u32> {
    let mut capsula = arco((8.0, 4.0), 2.4, 180.0, 360.0);
    capsula.extend(arco((8.0, 7.6), 2.4, 0.0, 180.0));
    capsula.push(capsula[0]);
    let mut f = linea(n, &capsula, TRAZO);
    if voz == Voz::EnUso {
        unir(&mut f, &linea(n, &[(8.0, 4.0), (8.0, 7.6)], 4.8), 1.0);
    }
    unir(&mut f, &linea(n, &arco((8.0, 7.6), 4.9, 0.0, 180.0), TRAZO), 1.0);
    unir(&mut f, &linea(n, &[(8.0, 12.5), (8.0, 14.7)], TRAZO), 1.0);
    if voz == Voz::Muda {
        let raya = [(2.4, 2.2), (13.6, 13.8)];
        f.iter_mut().zip(linea(n, &raya, 3.4)).for_each(|(a, b)| *a *= 1.0 - b); // aire a los lados de la raya
        unir(&mut f, &linea(n, &raya, 1.35), 1.0);
    }
    let color = match (voz, barra_oscura) {
        (Voz::Libre, o) => tinta(o),
        (Voz::EnUso, true) => 0x4A_DE80,
        (Voz::EnUso, false) => 0x15_6E36,
        (Voz::Muda, true) => 0xFA_8080,
        (Voz::Muda, false) => 0xB0_1A1A,
    };
    tenir(&f, color)
}

pub unsafe fn crear_icono_sonido(n: i32, barra_oscura: bool, nivel: Nivel) -> HANDLE {
    icono_de(&pixeles_sonido(n, barra_oscura, nivel), n)
}

pub unsafe fn crear_icono_micro(n: i32, barra_oscura: bool, voz: Voz) -> HANDLE {
    icono_de(&pixeles_micro(n, barra_oscura, voz), n)
}

/// Rectangulo en pantalla del icono `id`, si se ve.
pub unsafe fn rect(hwnd: HWND, id: u32) -> Option<RECT> {
    let mut r = RECT::default();
    let cual = NOTIFYICONIDENTIFIER { cbSize: std::mem::size_of::<NOTIFYICONIDENTIFIER>() as u32, hWnd: hwnd, uID: id, guidItem: [0; 4] };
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

/// Donde Windows 11 apunta que iconos se ven en la barra y cuales van a la flecha de iconos ocultos.
const ICONOS: &str = "Control Panel\\NotifyIconSettings";

/// Saca de la flecha de iconos ocultos los iconos `ids` de este ejecutable: Windows esconde todo icono nuevo. Solo se llama
/// cuando la persona lo pide. false si Windows no tiene apuntado ninguno (Windows 10, o el icono aun no se ha puesto).
pub unsafe fn a_la_vista(ids: &[u32]) -> bool {
    const HKCU: usize = 0x8000_0001;
    let yo = std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    let mut raiz = 0;
    if RegOpenKeyExW(HKCU, w(ICONOS).as_ptr(), 0, 8, &mut raiz) != 0 { // KEY_ENUMERATE_SUB_KEYS
        return false;
    }
    let mut hechos = 0;
    for i in 0..2000 {
        let (mut b, mut tam) = ([0u16; 256], 256u32);
        if RegEnumKeyExW(raiz, i, b.as_mut_ptr(), &mut tam, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) != 0 {
            break;
        }
        let sub = w(&format!("{ICONOS}\\{}", String::from_utf16_lossy(&b[..tam as usize])));
        let (mut ruta, mut tr) = ([0u16; 600], 1200u32);
        let (mut id, mut ti) = (0u32, 4u32);
        // RRF_RT_REG_SZ y RRF_RT_REG_DWORD
        let suyo = RegGetValueW(HKCU, sub.as_ptr(), w("ExecutablePath").as_ptr(), 2, std::ptr::null_mut(), ruta.as_mut_ptr() as *mut c_void, &mut tr) == 0
            && RegGetValueW(HKCU, sub.as_ptr(), w("UID").as_ptr(), 0x10, std::ptr::null_mut(), &mut id as *mut u32 as *mut c_void, &mut ti) == 0
            && ids.contains(&id)
            && es_este(&String::from_utf16_lossy(&ruta[..ruta.iter().position(|c| *c == 0).unwrap_or(600)]), &yo);
        if suyo && RegSetKeyValueW(HKCU, sub.as_ptr(), w("IsPromoted").as_ptr(), 4, &1u32 as *const u32 as *const c_void, 4) == 0 {
            hechos += 1;
        }
    }
    RegCloseKey(raiz);
    hechos > 0
}

/// `ruta`: como la apunta Windows, a veces con el nombre interno de la carpeta delante ({6D80...}\Ascua\ascua.exe).
fn es_este(ruta: &str, yo: &str) -> bool {
    match ruta.strip_prefix('{').and_then(|r| r.split_once('}')) {
        Some((_, resto)) => resto.len() > 1 && yo.to_lowercase().ends_with(&resto.to_lowercase()),
        None => !ruta.is_empty() && ruta.eq_ignore_ascii_case(yo),
    }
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
    fn los_iconos_del_reloj_caben_y_se_distinguen_en_cada_escala() {
        for n in [16, 20, 24, 32, 40, 48, 64] {
            let todos: Vec<Vec<u32>> = [Nivel::Barras(0), Nivel::Barras(1), Nivel::Barras(2), Nivel::Barras(3), Nivel::Mudo].map(|v| pixeles_sonido(n, true, v)).into_iter()
                .chain([Voz::Libre, Voz::EnUso, Voz::Muda].map(|v| pixeles_micro(n, true, v))).collect();
            for (i, px) in todos.iter().enumerate() {
                let llenos = px.iter().filter(|p| **p >> 24 > 150).count();
                assert!(llenos as i32 >= n, "icono {i} apagado a {n}: {llenos}");
                // Nada cortado por el borde.
                let borde = (0..n * n).filter(|k| k % n == 0 || k % n == n - 1 || k / n == 0 || k / n == n - 1).map(|k| px[k as usize] >> 24).max();
                assert!(borde < Some(140), "icono {i} cortado a {n}: {borde:?}");
                assert!(todos[..i].iter().all(|o| o != px), "icono {i} repetido a {n}");
            }
        }
    }

    #[test]
    fn se_reconoce_el_icono_propio() {
        let yo = r"C:\Program Files\Ascua\ascua.exe";
        assert!(es_este(r"c:\program files\ascua\ASCUA.exe", yo) && es_este(r"{6D809377-6AF0-444B-8957-A3773F02200E}\Ascua\ascua.exe", yo));
        for otro in [r"D:\Ascua\app\ascua.exe", r"{6D809377-6AF0-444B-8957-A3773F02200E}\Otra\ascua.exe", "{6D809377}", "{", ""] {
            assert!(!es_este(otro, yo), "{otro}");
        }
        // Un icono que no existe no toca nada.
        assert!(!unsafe { a_la_vista(&[987_654]) });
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
                for (k, v) in [Voz::Libre, Voz::EnUso, Voz::Muda].into_iter().enumerate() {
                    let b: Vec<u8> = pixeles_micro(n, osc, v).iter().flat_map(|p| p.to_le_bytes()).collect();
                    std::fs::write(format!("{ruta}/sonido-{n}-{o}-{}.raw", k + 5), b).unwrap();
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
