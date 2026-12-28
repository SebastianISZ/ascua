//! Ocultar la barra de tareas tambien cuando esta arriba (Windows solo lo permite abajo).
//! Oculta no hay relojes en marcha: una ventana invisible de 1 px en el borde de la pantalla avisa cuando llega el raton,
//! y Windows avisa cuando se abre Inicio o la configuracion rapida. Solo mientras asoma se mira si ya se puede guardar.

use crate::com::{Guid, Obj};
use crate::recorte::{arriba, tumbar, vertical};
use crate::win::*;
use std::ffi::c_void;
use std::ptr::null_mut;

const ESPERA_MS: u32 = 80; // en el borde antes de asomar: pasar de largo no la abre
/// Con una ventana maximizada detras, en ese borde estan sus pestanas o su titulo: hay que insistir un poco mas.
const ESPERA_LLENA_MS: u32 = 170;
pub const VIGIA_MS: u32 = 100;
const GRACIA: u8 = 4; // vueltas del vigia sin uso antes de guardarla (0,4 s)
const AIRE: i32 = 12; // px a los lados de un bloque que aun cuentan como barra
pub const CUADRO_MS: u32 = 15;
const PASOS: u8 = 6;

/// Menus y paneles que se abren desde la barra: mientras uno este en uso, no se guarda.
const FLOTANTES: [&str; 9] = [
    "Windows.UI.Core.CoreWindow", // Inicio, busqueda, notificaciones
    "ControlCenterWindow",
    "TopLevelWindowForOverflowXamlIsland",
    "NotifyIconOverflowWindow",
    "Xaml_WindowedPopupClass",
    "XamlExplorerHostIslandWindow",
    "Shell_InputSwitchTopLevelWindow",
    "TaskListThumbnailWnd",
    "#32768",
];

unsafe fn clase(h: HWND) -> String {
    let mut b = [0u16; 80];
    let n = GetClassNameW(h, b.as_mut_ptr(), 80);
    String::from_utf16_lossy(&b[..n.clamp(0, 80) as usize])
}

/// true si `h` es Inicio, la busqueda o un panel de Windows: al abrirse con el teclado, la barra asoma.
pub unsafe fn abre_la_barra(h: HWND) -> bool {
    FLOTANTES[..2].contains(&clase(h).as_str())
}

/// Sobre la barra. Partida en bloques, los huecos no cuentan: ahi se ve y se usa la ventana de detras (las pestanas o la
/// direccion de un navegador), y la barra se quedaba encima mientras el raton siguiera en ellas.
fn en_barra(p: &POINT, r: &RECT, bloques: &[(i32, i32)]) -> bool {
    let de_pie = vertical(r);
    let (p, r) = (if de_pie { POINT { x: p.y, y: p.x } } else { POINT { x: p.x, y: p.y } }, tumbar(*r, de_pie));
    let x = p.x - r.left;
    p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom && (bloques.is_empty() || bloques.iter().any(|b| x >= b.0 - AIRE && x < b.1 + AIRE))
}

/// true si `h` es un menu o panel abierto desde la barra `barra`, que ocupa `r`, y no el de cualquier otro programa.
unsafe fn flotante(h: HWND, barra: HWND, r: &RECT) -> bool {
    let nombre = clase(h);
    let Some(i) = FLOTANTES.iter().position(|f| *f == nombre) else { return false };
    let (mut suyo, mut de_barra, mut oculto, mut v) = (0u32, 0u32, 0u32, RECT::default());
    GetWindowThreadProcessId(h, &mut suyo);
    GetWindowThreadProcessId(barra, &mut de_barra);
    DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut oculto as *mut u32 as *mut c_void, 4);
    if oculto != 0 || IsWindowVisible(h) == 0 || GetWindowRect(h, &mut v) == 0 {
        return false; // Inicio cerrado puede seguir figurando como ventana activa
    }
    // Los menus de los iconos junto al reloj son de cada programa: cuentan si salen pegados a la barra.
    i < 2 || suyo == de_barra || (v.top <= r.bottom + 24 && v.bottom >= r.top - 24 && v.left <= r.right + 24 && v.right >= r.left - 24)
}

/// Receptor de archivos arrastrados: no acepta nada, solo cuenta como si el raton hubiera llegado al borde (al arrastrar,
/// Windows no manda los movimientos del raton). Asi se puede llevar un archivo hasta un programa de la barra oculta.
#[repr(C)]
struct Destino {
    tabla: *const [*const c_void; 7],
    zona: HWND,
}
struct Tabla([*const c_void; 7]);
unsafe impl Sync for Tabla {}
static TABLA: Tabla = Tabla([d_preguntar as *const c_void, d_contar as *const c_void, d_contar as *const c_void, d_entrar as *const c_void, d_mover as *const c_void, d_salir as *const c_void, d_entrar as *const c_void]);
const IID_DESTINO: Guid = Guid(0x122, 0, 0, [0xC0, 0, 0, 0, 0, 0, 0, 0x46]);
const IID_BASE: Guid = Guid(0, 0, 0, [0xC0, 0, 0, 0, 0, 0, 0, 0x46]);

unsafe extern "system" fn d_preguntar(p: Obj, iid: *const Guid, out: *mut Obj) -> i32 {
    let si = *iid == IID_DESTINO || *iid == IID_BASE;
    *out = if si { p } else { null_mut() };
    if si { 0 } else { 0x8000_4002_u32 as i32 }
}
unsafe extern "system" fn d_contar(_: Obj) -> u32 {
    1 // vive lo que la zona: no se cuenta
}
unsafe extern "system" fn d_entrar(p: Obj, _: Obj, _: u32, _: u64, efecto: *mut u32) -> i32 {
    PostMessageW((*(p as *const Destino)).zona, WM_MOUSEMOVE, 0, 0);
    *efecto = 0;
    0
}
unsafe extern "system" fn d_mover(p: Obj, _: u32, _: u64, efecto: *mut u32) -> i32 {
    PostMessageW((*(p as *const Destino)).zona, WM_MOUSEMOVE, 0, 0);
    *efecto = 0;
    0
}
unsafe extern "system" fn d_salir(_: Obj) -> i32 {
    0
}

pub struct Ocultar {
    destino: Option<Box<Destino>>,
    zona: HWND,
    puesta: Option<(i32, i32, i32, i32)>,
    paso: u8,
    pub asomada: bool,
    /// El raton toco el borde y corre la espera.
    /// true si `OleInitialize` tuvo exito en este hilo y toca llamar a `OleUninitialize` al soltar.
    ole: bool,
    pub esperando: bool,
    libre: u8,
    raton: (i32, i32),
}

/// Lo que se espera en el borde antes de asomar.
pub unsafe fn espera() -> u32 {
    if IsZoomed(GetForegroundWindow()) != 0 { ESPERA_LLENA_MS } else { ESPERA_MS }
}

impl Ocultar {
    /// None si Windows ya la oculta por su cuenta.
    pub unsafe fn nueva(clase: &[u16], hinst: HANDLE) -> Option<Ocultar> {
        if crate::recorte::oculta_de_windows() {
            return None;
        }
        let ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
        let zona = CreateWindowExW(ex, clase.as_ptr(), w("Ascua - Borde").as_ptr(), WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), hinst, null_mut());
        if zona.is_null() {
            return None;
        }
        SetLayeredWindowAttributes(zona, 0, 1, 2); // casi transparente: con opacidad 0 no recibiria el raton
        let ole = matches!(OleInitialize(null_mut()), 0 | 1); // S_OK | S_FALSE
        let mut destino = Box::new(Destino { tabla: &TABLA.0, zona });
        let puesto = ole && RegisterDragDrop(zona, &mut *destino as *mut Destino as *mut c_void) == 0;
        Some(Ocultar { destino: puesto.then_some(destino), zona, puesta: None, paso: PASOS, asomada: true, ole, esperando: false, libre: 0, raton: (0, 0) })
    }

    /// Fraccion visible de la barra. Frena al llegar: casi un tercio aparece ya en el primer cuadro.
    pub fn asoma(&self) -> f64 {
        1.0 - (1.0 - self.paso as f64 / PASOS as f64).powi(2)
    }

    pub fn oculta(&self) -> bool {
        self.paso == 0 && !self.asomada
    }

    /// Avanza un cuadro de la animacion; true cuando termino.
    pub fn avanzar(&mut self) -> bool {
        self.paso = if self.asomada { (self.paso + 1).min(PASOS) } else { self.paso.saturating_sub(1) };
        self.paso == if self.asomada { PASOS } else { 0 }
    }

    pub fn asomar(&mut self) {
        self.asomada = true;
        self.libre = 0;
    }

    /// La esconde sin animacion: algo a pantalla completa ocupa su sitio.
    pub fn cerrar(&mut self) {
        (self.asomada, self.paso, self.libre) = (false, 0, 0);
    }

    /// Vuelta del vigia: true si toca guardarla. `abierta`: el desplegable o el mezclador de Ascua siguen colgando de ella.
    pub unsafe fn guardar(&mut self, h: HWND, r: &RECT, bloques: &[(i32, i32)], abierta: bool) -> bool {
        let (mut p, clic) = (POINT::default(), GetAsyncKeyState(1) != 0); // pulsado ahora o desde la vuelta anterior
        if GetCursorPos(&mut p) == 0 {
            return self.contar(true, false);
        }
        // Recorriendo el borde de un bloque a otro tambien se esta usando; parado en un hueco, no.
        let camina = self.borde(&p, r) && std::mem::replace(&mut self.raton, (p.x, p.y)) != (p.x, p.y);
        let uso = abierta || en_barra(&p, r, bloques) || flotante(GetForegroundWindow(), h, r) || flotante(GetAncestor(WindowFromPoint(p), 2), h, r);
        self.contar(uso || camina && !clic, clic)
    }

    /// `clic`: se pulso fuera de la barra; ya no hay nada que esperar.
    fn contar(&mut self, uso: bool, clic: bool) -> bool {
        self.libre = if uso { 0 } else if clic { GRACIA } else { self.libre + 1 };
        if self.libre >= GRACIA {
            self.libre = 0;
            self.asomada = false;
        }
        !self.asomada
    }

    /// true si el raton sigue en el borde de la pantalla.
    pub unsafe fn en_borde(&self, r: &RECT) -> bool {
        let mut p = POINT::default();
        GetCursorPos(&mut p) != 0 && self.borde(&p, r)
    }

    fn borde(&self, p: &POINT, r: &RECT) -> bool {
        const FRANJA: i32 = 1;
        match (vertical(r), arriba(r)) {
            (false, true) => p.y < r.top + FRANJA,
            (false, false) => p.y >= r.bottom - FRANJA,
            (true, true) => p.x < r.left + FRANJA,
            (true, false) => p.x >= r.right - FRANJA,
        }
    }

    /// La zona sensible solo existe con la barra guardada y sin una aplicacion a pantalla completa delante.
    pub unsafe fn colocar_zona(&mut self, r: &RECT, tapada: bool) {
        const FRANJA: i32 = 1;
        let lugar = (!self.asomada && !tapada).then(|| match (vertical(r), arriba(r)) {
            (false, a) => (r.left, if a { r.top } else { r.bottom - FRANJA }, r.right - r.left, FRANJA),
            (true, a) => (if a { r.left } else { r.right - FRANJA }, r.top, FRANJA, r.bottom - r.top),
        });
        if lugar == self.puesta {
            return;
        }
        self.puesta = lugar;
        match lugar {
            Some((x, y, ancho, alto)) => {
                SetWindowPos(self.zona, -1isize as HWND, x, y, ancho, alto, SWP_NOACTIVATE);
                ShowWindow(self.zona, SW_SHOWNOACTIVATE);
            }
            None => {
                ShowWindow(self.zona, SW_HIDE);
            }
        }
    }

    /// Reafirma la franja sensible encima de ventanas TOPMOST (como TeamViewer o editores 3D) al cambiar el foco.
    pub unsafe fn reafirmar_zona(&self) {
        if !self.asomada && self.puesta.is_some() {
            SetWindowPos(self.zona, -1isize as HWND, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }
}

impl Drop for Ocultar {
    fn drop(&mut self) {
        unsafe {
            if self.destino.is_some() {
                RevokeDragDrop(self.zona);
            }
            DestroyWindow(self.zona);
            if self.ole {
                OleUninitialize();
            }
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn prueba() -> Ocultar {
        Ocultar { destino: None, zona: null_mut(), puesta: None, paso: PASOS, asomada: true, ole: false, esperando: false, libre: 0, raton: (0, 0) }
    }

    #[test]
    fn se_guarda_tras_la_gracia_y_el_uso_la_reinicia() {
        let mut o = prueba();
        assert!(!o.contar(false, false) && !o.contar(false, false) && !o.contar(true, false));
        assert!((1..GRACIA).all(|_| !o.contar(false, false)) && o.contar(false, false));
        assert!(!o.oculta(), "aun esta visible: falta la animacion");
        let cuadros = (0..99).take_while(|_| !o.avanzar()).count() + 1;
        assert!(cuadros == PASOS as usize && o.oculta() && o.asoma() == 0.0);
    }

    #[test]
    fn asomar_a_medio_guardar_da_la_vuelta() {
        let mut o = prueba();
        o.asomada = false;
        o.avanzar();
        o.avanzar();
        o.asomar();
        assert!(!o.avanzar() && o.avanzar() && o.asoma() == 1.0);
    }

    #[test]
    fn responde_desde_el_primer_cuadro_y_nunca_retrocede() {
        let mut o = prueba();
        (o.paso, o.asomada) = (0, true);
        let mut v = vec![o.asoma()];
        while !o.avanzar() {
            v.push(o.asoma());
        }
        assert!(v[0] == 0.0 && v[1] > 0.29 && v.windows(2).all(|p| p[1] > p[0]), "{v:?}");
    }

    /// Arrastrar un archivo por el borde cuenta como llegar con el raton y nunca se acepta el archivo.
    #[test]
    fn un_archivo_arrastrado_no_se_acepta() {
        unsafe {
            let d = Destino { tabla: &TABLA.0, zona: null_mut() };
            let (p, mut efecto, mut o) = (&d as *const Destino as Obj, 7u32, null_mut());
            assert!(d_entrar(p, null_mut(), 0, 0, &mut efecto) == 0 && efecto == 0);
            assert!(d_preguntar(p, &IID_DESTINO, &mut o) == 0 && o == p && d_preguntar(p, &Guid(1, 0, 0, [0; 8]), &mut o) != 0 && o.is_null());
            assert_eq!(std::mem::size_of_val(&*d.tabla), 56);
        }
    }

    /// Lo que le paso al usuario: escribiendo en la direccion del navegador, la barra no se iba.
    #[test]
    fn en_los_huecos_se_usa_la_ventana_de_detras() {
        let (r, bloques) = (RECT { left: 0, top: 0, right: 1920, bottom: 48 }, [(8, 165), (776, 1144), (1590, 1912)]);
        let p = |x, y| en_barra(&POINT { x, y }, &r, &bloques);
        assert!(p(100, 20) && p(170, 20) && p(1000, 0) && !p(335, 20) && !p(1300, 20) && !p(1000, 48));
        assert!(en_barra(&POINT { x: 400, y: 20 }, &r, &[]) && !en_barra(&POINT { x: 400, y: 48 }, &r, &[])); // entera
    }

    #[test]
    fn a_un_lado_el_borde_y_los_huecos_son_los_suyos() {
        let (izq, der, bloques) = (RECT { left: 0, top: 0, right: 48, bottom: 1080 }, RECT { left: 1872, top: 0, right: 1920, bottom: 1080 }, [(400, 700)]);
        let o = prueba();
        assert!(o.borde(&POINT { x: 0, y: 500 }, &izq) && !o.borde(&POINT { x: 1, y: 500 }, &izq));
        assert!(o.borde(&POINT { x: 1919, y: 500 }, &der) && !o.borde(&POINT { x: 1900, y: 500 }, &der));
        assert!(en_barra(&POINT { x: 20, y: 500 }, &izq, &bloques) && !en_barra(&POINT { x: 20, y: 100 }, &izq, &bloques) && !en_barra(&POINT { x: 60, y: 500 }, &izq, &bloques));
    }

    #[test]
    fn un_clic_fuera_la_guarda_ya_y_uno_en_ella_no() {
        let mut o = prueba();
        assert!(!o.contar(true, true) && o.contar(false, true) && !o.asomada);
        o.asomar();
        o.cerrar();
        assert!(o.oculta() && o.asoma() == 0.0);
    }
}
