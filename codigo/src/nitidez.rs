//! Iconos nitidos sobre una barra transparente. Windows solo deja dar transparencia a la barra entera, iconos incluidos. Aqui se
//! lee la imagen de la barra (que Windows entrega siempre a plena intensidad), se separan los iconos y el texto del fondo y se
//! dibujan encima, sin transparencia y sin recibir clics. Solo trabaja con la barra a la vista y transparente; leer y separar
//! ocurre en un hilo propio, asi que la barra y las ventanas de Ascua no esperan.

use crate::win::*;
use std::ptr::null_mut;
use std::sync::mpsc::{sync_channel, SyncSender};
use std::sync::{Arc, Mutex};

/// Cada cuanto se mira la barra: con el raton en ella (se iluminan los botones) y en reposo (el reloj, un aviso).
pub const VIVO_MS: u32 = 60;
pub const REPOSO_MS: u32 = 500;
/// Diferencia con el fondo desde la que un pixel empieza a ser icono, y desde la que lo es del todo.
const DESDE: i32 = 5;
const HASTA: i32 = 40;
/// Un trazo asi de marcado encierra lo que tiene dentro: las partes oscuras de un icono tambien son icono.
const CIERRA: i32 = 24;

type Sitio = (i32, i32, i32, i32);

#[derive(Clone, PartialEq)]
pub struct Pedido {
    pub barra: usize,
    pub sitio: Sitio,
    /// Los pixeles que pone la barra (con esquinas redondas, varias tiras): fuera de ellos no se dibuja.
    pub zonas: Vec<RECT>,
    /// La pone `pedir`: cambia mientras la capa no esta a la vista, para que el hilo no calle por «nada se movio».
    pub ronda: u32,
}

struct Capa {
    sitio: Sitio,
    px: Vec<u32>,
}

pub struct Nitidez {
    hwnd: HWND,
    tx: SyncSender<()>,
    /// Ultimo pedido pendiente: si el hilo trabajador se retrasa, se sobrescribe en vez de crecer una cola sin limite.
    ultimo: Arc<Mutex<Option<Pedido>>>,
    capa: Arc<Mutex<Option<Capa>>>,
    visible: bool,
    /// Donde esta la imagen que ya tiene la ventana.
    puesta: Option<Sitio>,
    foto_ui: Option<Foto>,
    pub ritmo: u32,
    vivo_hasta: u64,
    ronda: u32,
}

impl Nitidez {
    /// `principal` recibe `msg` cuando hay una imagen nueva que presentar.
    pub unsafe fn nueva(clase: &[u16], hinst: HANDLE, principal: HWND, msg: u32) -> Nitidez {
        let ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_TOPMOST;
        let hwnd = CreateWindowExW(ex, clase.as_ptr(), w("Ascua - Iconos").as_ptr(), WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), hinst, null_mut());
        let (tx, rx) = sync_channel::<()>(1);
        let ultimo: Arc<Mutex<Option<Pedido>>> = Arc::default();
        let capa: Arc<Mutex<Option<Capa>>> = Arc::default();
        let (pendiente, salida, avisar) = (ultimo.clone(), capa.clone(), principal as usize);
        let _ = std::thread::Builder::new().name("iconos".into()).stack_size(256 * 1024).spawn(move || unsafe {
            let mut foto: Option<Foto> = None;
            let mut antes: (Option<Pedido>, Vec<u32>) = (None, Vec::new());
            while rx.recv().is_ok() {
                let Some(p) = pendiente.lock().ok().and_then(|mut q| q.take()) else { continue };
                let (ancho, alto) = (p.sitio.2 - p.sitio.0, p.sitio.3 - p.sitio.1);
                if foto.as_ref().map_or(true, |f| (f.ancho, f.alto) != (ancho, alto)) {
                    foto = Foto::nueva(ancho, alto);
                }
                let Some(px) = foto.as_ref().and_then(|f| f.hacer(p.barra as HWND)) else { continue };
                if antes.0.as_ref() == Some(&p) && antes.1 == px {
                    continue; // nada se movio en la barra
                }
                // A un lado se trabaja con la imagen girada: el fondo se mira a lo ancho de la barra, igual que tumbada.
                let listo = if alto > ancho {
                    girar(&separar(&girar(px, ancho), alto, &p.zonas), alto)
                } else {
                    separar(px, ancho, &p.zonas)
                };
                let nueva = Capa { sitio: p.sitio, px: listo };
                antes.1.clear();
                antes.1.extend_from_slice(px);
                antes.0 = Some(p);
                if let Ok(mut c) = salida.lock() {
                    *c = Some(nueva);
                }
                PostMessageW(avisar as HWND, msg, 0, 0);
            }
        });
        Nitidez { hwnd, tx, ultimo, capa, visible: false, puesta: None, foto_ui: None, ritmo: 0, vivo_hasta: 0, ronda: 0 }
    }

    /// Algo se mueve en la barra: durante un momento se mira a menudo.
    pub unsafe fn animar(&mut self) {
        self.vivo_hasta = GetTickCount64() + 900;
    }

    /// Pide una imagen nueva y devuelve cada cuanto conviene pedirla.
    pub unsafe fn pedir(&mut self, mut p: Pedido) -> u32 {
        // Escondida, o con una imagen que se perdio por el camino, hay que rehacerla aunque la barra este igual.
        if !self.visible {
            self.ronda = self.ronda.wrapping_add(1);
        }
        p.ronda = self.ronda;
        if self.debajo(p.barra as HWND) {
            return REPOSO_MS;
        }
        if self.visible && !self.en_su_sitio(p.barra as HWND) && !self.encima(p.barra as HWND) {
            self.ocultar();
        }
        let mut c = POINT::default();
        let s = p.sitio;
        if GetCursorPos(&mut c) != 0 && c.x >= s.0 && c.x < s.2 && c.y >= s.1 && c.y < s.3 {
            self.animar();
        }
        if let Ok(mut q) = self.ultimo.lock() {
            *q = Some(p);
        }
        let _ = self.tx.try_send(());
        if GetTickCount64() < self.vivo_hasta { VIVO_MS } else { REPOSO_MS }
    }

    /// Mientras la barra se desliza, sus iconos van con ella: vale la imagen de la ultima vez hasta que haya otra.
    pub unsafe fn acompasar(&mut self, barra: HWND, r: &RECT, asoma: f64) {
        if self.debajo(barra) {
            return;
        }
        crate::recorte::acompasar(self.hwnd, r, asoma);
        if !self.visible && self.puesta == Some((r.left, r.top, r.right, r.bottom)) {
            self.visible = true;
            ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
        }
        if self.visible {
            if self.encima(barra) {
                crate::barra::copia(true);
            } else {
                self.ocultar();
            }
        } else {
            crate::barra::copia(false);
        }
    }

    /// Quita cualquier recorte de animacion pendiente (al desactivar Ocultar barra en estilos continuos).
    pub unsafe fn sin_recorte(&self) {
        SetWindowRgn(self.hwnd, null_mut(), 1);
    }

    pub unsafe fn ocultar(&mut self) {
        if std::mem::replace(&mut self.visible, false) {
            ShowWindow(self.hwnd, SW_HIDE);
        }
        if let Ok(mut c) = self.capa.lock() {
            *c = None; // la que estuviera en camino ya no vale
        }
        crate::barra::copia(false);
    }

    /// Lleva a la pantalla la ultima imagen, justo encima de la barra.
    pub unsafe fn presentar(&mut self, barra: HWND) {
        if self.debajo(barra) {
            return;
        }
        let Some(c) = self.capa.lock().ok().and_then(|mut c| c.take()) else {
            if self.visible && !self.encima(barra) {
                self.ocultar();
            }
            return;
        };
        // Una imagen sin un solo trazo (la barra aun sin pintar) no sirve de copia; si no, fallar la esconde.
        if !sirve(&c.px) {
            return self.ocultar();
        }
        let (ancho, alto) = (c.sitio.2 - c.sitio.0, c.sitio.3 - c.sitio.1);
        if self.foto_ui.as_ref().map_or(true, |f| (f.ancho, f.alto) != (ancho, alto)) {
            self.foto_ui = Foto::nueva(ancho, alto);
        }
        let Some(f) = self.foto_ui.as_ref() else { return self.ocultar() };
        let esperado = (ancho as usize).checked_mul(alto as usize);
        if esperado != Some(c.px.len()) {
            return self.ocultar();
        }
        std::slice::from_raw_parts_mut(f.bits, c.px.len()).copy_from_slice(&c.px);
        let (mut pos, mut tam, mut origen) = (POINT { x: c.sitio.0, y: c.sitio.1 }, SIZE { cx: ancho, cy: alto }, POINT { x: 0, y: 0 });
        let mut mezcla = BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA };
        if UpdateLayeredWindow(self.hwnd, null_mut(), &mut pos, &mut tam, f.dc, &mut origen, 0, &mut mezcla, ULW_ALPHA) != 0 {
            self.puesta = Some(c.sitio);
            if !std::mem::replace(&mut self.visible, true) {
                ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            }
        } else {
            return self.ocultar(); // sin imagen nueva no se deja la vieja: la barra vuelve a opaca y se reintenta
        }
        if self.encima(barra) {
            crate::barra::copia(true);
        } else {
            self.ocultar();
        }
    }

    /// true si la copia nitida esta realmente visible, en la misma capa y justo encima de la barra.
    unsafe fn en_su_sitio(&self, barra: HWND) -> bool {
        self.visible && IsWindowVisible(self.hwnd) != 0 && !crate::filo::otra_capa(barra, self.hwnd) && GetWindow(barra, GW_HWNDPREV) == self.hwnd
    }

    /// Con Inicio abierto sobre un juego, Windows sube la barra a una capa donde la copia no puede entrar: quedaria debajo
    /// y los iconos se verian apagados. Se esconde, la barra queda opaca y en el siguiente aviso se vuelve a mirar.
    unsafe fn debajo(&mut self, barra: HWND) -> bool {
        let si = crate::filo::otra_capa(barra, self.hwnd);
        if si {
            self.ocultar();
        }
        si
    }

    /// Lo que tape la barra (Inicio, un juego) tapa tambien los iconos. Devuelve true solo si quedo visible y encima de ella.
    pub unsafe fn encima(&self, barra: HWND) -> bool {
        if !self.visible || IsWindowVisible(self.hwnd) == 0 || crate::filo::otra_capa(barra, self.hwnd) {
            return false;
        }
        if GetWindow(barra, GW_HWNDPREV) != self.hwnd {
            let sobre = GetWindow(barra, GW_HWNDPREV);
            let sitio = if sobre.is_null() { -1isize as HWND } else { sobre };
            SetWindowPos(self.hwnd, sitio, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
        self.en_su_sitio(barra)
    }
}

impl Drop for Nitidez {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.hwnd);
            crate::barra::copia(false);
        }
    }
}

/// true si la imagen separada tiene algun trazo solido.
fn sirve(px: &[u32]) -> bool {
    px.iter().any(|c| c >> 24 > 128)
}

/// Imagen en memoria de un tamano fijo.
struct Foto {
    dc: HDC,
    bmp: HGDIOBJ,
    antes: HGDIOBJ,
    bits: *mut u32,
    ancho: i32,
    alto: i32,
}

impl Foto {
    unsafe fn nueva(ancho: i32, alto: i32) -> Option<Foto> {
        if !(1..=16_384).contains(&ancho.max(alto)) || !(1..=512).contains(&ancho.min(alto)) {
            return None;
        }
        let dc = CreateCompatibleDC(null_mut());
        let (bmp, bits) = crate::filo::lienzo(dc, ancho, alto);
        if bits.is_null() {
            DeleteDC(dc);
            return None;
        }
        Some(Foto { dc, bmp, antes: SelectObject(dc, bmp), bits, ancho, alto })
    }

    unsafe fn hacer(&self, h: HWND) -> Option<&[u32]> {
        if PrintWindow(h, self.dc, 2) == 0 {
            return None; // 2: PW_RENDERFULLCONTENT
        }
        GdiFlush();
        Some(std::slice::from_raw_parts(self.bits, (self.ancho * self.alto) as usize))
    }
}

impl Drop for Foto {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.antes);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
        }
    }
}

/// Cambia filas por columnas en una imagen de `ancho` px.
pub fn girar(px: &[u32], ancho: i32) -> Vec<u32> {
    let an = ancho.max(1) as usize;
    let al = px.len() / an;
    let mut v = vec![0u32; an * al];
    for y in 0..al {
        for x in 0..an {
            v[x * al + y] = px[y * an + x];
        }
    }
    v
}

/// Cuanto se aparta un pixel del fondo.
fn distancia(a: u32, b: u32) -> i32 {
    [16, 8, 0].iter().map(|i| (((a >> i) & 255) as i32 - ((b >> i) & 255) as i32).abs()).max().unwrap_or(0)
}

/// Color del fondo en cada columna: el mas comun junto al borde de arriba. Un aviso o un boton iluminado que lleguen hasta
/// ahi no lo cambian.
fn fondos(px: &[u32], ancho: usize, dentro: &[bool]) -> Vec<u32> {
    const PASO: usize = 16;
    const CERCA: usize = 40;
    let luz = |c: u32| ((c >> 16) & 255) * 3 + ((c >> 8) & 255) * 6 + (c & 255);
    let alto = px.len() / ancho;
    let borde: Vec<Option<u32>> = (0..ancho).map(|x| (0..alto).find(|y| dentro[y * ancho + x]).map(|y| px[(y + 1).min(alto - 1) * ancho + x])).collect();
    let medias: Vec<u32> = (0..ancho.div_ceil(PASO))
        .map(|k| {
            let c = k * PASO + PASO / 2;
            let mut v: Vec<u32> = borde[c.saturating_sub(CERCA)..(c + CERCA).min(ancho)].iter().flatten().copied().collect();
            v.sort_unstable_by_key(|c| luz(*c));
            v.get(v.len() / 2).copied().unwrap_or(0)
        })
        .collect();
    (0..ancho).map(|x| medias[x / PASO]).collect()
}

/// Deja solo los iconos y el texto (premultiplicados); el fondo queda transparente.
fn separar(px: &[u32], ancho: i32, zonas: &[RECT]) -> Vec<u32> {
    let mut v = vec![0u32; px.len()];
    let an = ancho.max(1) as usize;
    let al = px.len() / an;
    if al < 6 || an < 3 {
        return v;
    }
    let mut dentro = vec![false; an * al];
    for z in zonas {
        for y in z.top.clamp(0, al as i32)..z.bottom.clamp(0, al as i32) {
            let (x0, x1) = (z.left.clamp(0, ancho), z.right.clamp(0, ancho));
            if x1 > x0 {
                dentro[y as usize * an + x0 as usize..y as usize * an + x1 as usize].fill(true);
            }
        }
    }
    let fondo = fondos(px, an, &dentro);
    let d: Vec<i32> = (0..an * al).map(|i| if dentro[i] { distancia(px[i], fondo[i % an]) } else { 0 }).collect();
    // Lo que el fondo no alcanza sin cruzar un trazo esta dentro de un icono.
    let mut fuera = vec![false; an * al];
    let mut cola: Vec<usize> = (0..an).flat_map(|x| [x, (al - 1) * an + x]).chain((0..al).flat_map(|y| [y * an, y * an + an - 1])).collect();
    while let Some(i) = cola.pop() {
        if fuera[i] || d[i] >= CIERRA {
            continue;
        }
        fuera[i] = true;
        let (x, y) = (i % an, i / an);
        for (sigue, j) in [(x > 0, i.wrapping_sub(1)), (x + 1 < an, i + 1), (y > 0, i.wrapping_sub(an)), (y + 1 < al, i + an)] {
            if sigue && !fuera[j] {
                cola.push(j);
            }
        }
    }
    for i in (0..an * al).filter(|i| dentro[*i]) {
        let a = if fuera[i] { ((d[i] - DESDE) * 255 / (HASTA - DESDE)).clamp(0, 255) as u32 } else { 255 };
        if a > 0 {
            let m = |k: u32| (((px[i] >> k) & 255) * a / 255) << k;
            v[i] = a << 24 | m(16) | m(8) | m(0);
        }
    }
    v
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const FONDO: u32 = 0xFF1D_1D22;

    const fn z(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
        RECT { left, top, right, bottom }
    }

    fn barra() -> Vec<u32> {
        let mut px = vec![FONDO; 200 * 48];
        for (x, y) in (12..36).flat_map(|y| (20..44).map(move |x| (x, y))) {
            // Un icono con marco claro y centro tan oscuro como la barra.
            px[y * 200 + x] = if (22..42).contains(&x) && (14..34).contains(&y) { FONDO } else { 0xFFE0_E0E0 };
        }
        px[20 * 200 + 100] = 0xFF2D_2D32; // un brillo suave: el boton iluminado
        px
    }

    #[test]
    fn queda_el_icono_entero_y_el_fondo_transparente() {
        let v = separar(&barra(), 200, &[z(0, 0, 200, 48)]);
        assert_eq!((v[24 * 200 + 20], v[24 * 200 + 30]), (0xFFE0_E0E0, FONDO), "marco y centro oscuro");
        assert_eq!((v[24 * 200 + 10], v[2 * 200 + 30], v[24 * 200 + 150]), (0, 0, 0));
        let brillo = v[20 * 200 + 100] >> 24;
        assert!((1..128).contains(&brillo), "{brillo}");
        assert!(v.iter().all(|c| [16, 8, 0].iter().all(|i| (c >> i) & 255 <= c >> 24)), "premultiplicado");
    }

    /// Visto en la barra real: los extremos redondos y la columna de un aviso salian como una franja mas clara.
    #[test]
    fn ni_las_esquinas_ni_un_aviso_pegado_al_borde_dejan_franjas() {
        let mut px = barra();
        (0..12).flat_map(|y| (60..80).map(move |x| y * 200 + x)).for_each(|i| px[i] = 0xFF66_6670); // el aviso
        let zonas = [z(12, 4, 190, 12), z(4, 12, 196, 36), z(12, 36, 190, 44)];
        (0..200 * 48).filter(|i| !zonas.iter().any(|q| (q.left..q.right).contains(&((i % 200) as i32)) && (q.top..q.bottom).contains(&((i / 200) as i32)))).for_each(|i| px[i] = 0);
        let v = separar(&px, 200, &zonas);
        for (x, y) in [(5, 20), (13, 5), (194, 30), (70, 30), (70, 43)] {
            assert_eq!(v[y * 200 + x], 0, "{x},{y}");
        }
        assert_eq!((v[8 * 200 + 70] >> 24, v[8], v[3 * 200 + 70]), (255, 0, 0));
    }

    /// Fallo: tras esconderse, la capa no volvia hasta que algo cambiara en la barra, y quedaban los iconos apagados.
    #[test]
    #[ignore = "lee la barra real"]
    fn escondida_vuelve_a_dibujarse_aunque_la_barra_no_cambie() {
        unsafe {
            let h = FindWindowW(w("Shell_TrayWnd").as_ptr(), std::ptr::null());
            assert!(!h.is_null());
            let mut n = Nitidez::nueva(&w("STATIC"), null_mut(), h, 0x8001);
            let p = Pedido { barra: h as usize, sitio: (0, 0, 200, 48), zonas: vec![z(0, 0, 200, 48)], ronda: 0 };
            let llega = |n: &Nitidez| (0..200).any(|_| {
                std::thread::sleep(std::time::Duration::from_millis(10));
                n.capa.lock().unwrap().take().is_some()
            });
            n.pedir(p.clone());
            assert!(llega(&n), "la primera imagen");
            n.ocultar();
            n.pedir(p);
            assert!(llega(&n), "otra vez, con la barra igual");
        }
    }

    #[test]
    fn una_imagen_vacia_no_vale_como_copia() {
        assert!(!sirve(&[]) && !sirve(&[0; 9]) && !sirve(&[0x4000_0000]));
        assert!(sirve(&separar(&barra(), 200, &[z(0, 0, 200, 48)])));
    }

    #[test]
    fn girar_dos_veces_deja_la_imagen_igual() {
        let px: Vec<u32> = (0..12).collect();
        assert_eq!(girar(&px, 4), [0, 4, 8, 1, 5, 9, 2, 6, 10, 3, 7, 11]);
        assert_eq!(girar(&girar(&px, 4), 3), px);
        assert!(girar(&[], 4).is_empty());
    }

    #[test]
    fn zonas_vacias_o_imposibles_no_dibujan_nada() {
        assert!(separar(&barra(), 200, &[]).iter().all(|c| *c == 0));
        assert!(separar(&barra(), 200, &[z(150, 0, 9000, 9000), z(50, 9, 40, 2), z(-9, -9, -1, -1)]).iter().all(|c| *c == 0));
        assert!(separar(&[], 200, &[z(0, 0, 200, 48)]).is_empty() && separar(&[1; 4], 0, &[z(0, 0, 9, 9)]).len() == 4);
    }

    /// Cuanto procesador gasta mirar la barra: `cargo test --release --bin ascua -- --ignored --nocapture coste_de_los_iconos`
    #[test]
    #[ignore = "lee la barra real"]
    fn coste_de_los_iconos() {
        unsafe {
            let h = FindWindowW(w("Shell_TrayWnd").as_ptr(), std::ptr::null());
            let mut r = RECT::default();
            assert!(GetWindowRect(h, &mut r) != 0);
            let p = Pedido { barra: h as usize, sitio: (r.left, r.top, r.right, r.bottom), zonas: vec![z(0, 0, r.right - r.left, r.bottom - r.top)], ronda: 0 };
            let f = Foto::nueva(r.right - r.left, r.bottom - r.top).unwrap();
            let gasto = || {
                let mut t = [0u64; 4];
                let q = t.as_mut_ptr();
                GetProcessTimes(GetCurrentProcess(), q as *mut _, q.add(1) as *mut _, q.add(2) as *mut _, q.add(3) as *mut _);
                (t[2] + t[3]) as f64 / 10_000.0
            };
            let (a, i) = (gasto(), std::time::Instant::now());
            for _ in 0..200 {
                f.hacer(h).unwrap();
            }
            let (b, j) = (gasto(), std::time::Instant::now());
            for _ in 0..200 {
                separar(f.hacer(h).unwrap(), r.right - r.left, &p.zonas);
            }
            println!("leer: {:.2} ms de reloj y {:.2} ms de procesador; con separar: {:.2} ms", (j - i).as_secs_f64() * 5.0, (b - a) / 200.0, (gasto() - b) / 200.0);
        }
    }
}
