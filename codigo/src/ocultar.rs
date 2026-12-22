//! Ocultar la barra de tareas tambien cuando esta arriba (Windows solo lo permite abajo).
//! Oculta no hay relojes en marcha: una ventana invisible de 1 px en el borde de la pantalla avisa cuando llega el raton,
//! y Windows avisa cuando se abre Inicio o la configuracion rapida. Solo mientras asoma se mira si ya se puede guardar.

use crate::com::{Guid, Obj};
use crate::recorte::arriba;
use crate::win::*;
use std::ffi::c_void;
use std::ptr::null_mut;

pub const ESPERA_MS: u32 = 80; // en el borde antes de asomar: pasar de largo no la abre
pub const VIGIA_MS: u32 = 200;
const GRACIA: u8 = 3; // vueltas del vigia sin uso antes de guardarla (0,6 s)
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

/// Al borde (o sobre) la barra: la franja completa, tambien los huecos entre bloques.
fn en_franja(p: &POINT, r: &RECT) -> bool {
    p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom
}

unsafe fn en_uso(r: &RECT) -> bool {
    let mut p = POINT::default();
    if GetCursorPos(&mut p) == 0 || en_franja(&p, r) {
        return true;
    }
    FLOTANTES.contains(&clase(GetForegroundWindow()).as_str()) || FLOTANTES.contains(&clase(GetAncestor(WindowFromPoint(p), 2)).as_str())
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
    gancho: HANDLE,
    puesta: Option<(i32, i32, i32)>,
    paso: u8,
    pub asomada: bool,
    /// El raton toco el borde y corre la espera.
    pub esperando: bool,
    libre: u8,
}

impl Ocultar {
    /// `aviso`: funcion que recibe los cambios de ventana activa. None si Windows ya la oculta por su cuenta.
    pub unsafe fn nueva(clase: &[u16], hinst: HANDLE, aviso: WINEVENTPROC) -> Option<Ocultar> {
        if crate::recorte::oculta_de_windows() {
            return None;
        }
        let ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
        let zona = CreateWindowExW(ex, clase.as_ptr(), w("Ascua - Borde").as_ptr(), WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), hinst, null_mut());
        if zona.is_null() {
            return None;
        }
        SetLayeredWindowAttributes(zona, 0, 1, 2); // casi transparente: con opacidad 0 no recibiria el raton
        // EVENT_SYSTEM_FOREGROUND, fuera de contexto (sin inyectar) y sin los avisos de Ascua.
        let gancho = SetWinEventHook(3, 3, null_mut(), aviso, 0, 0, 2);
        OleInitialize(null_mut());
        let mut destino = Box::new(Destino { tabla: &TABLA.0, zona });
        let puesto = RegisterDragDrop(zona, &mut *destino as *mut Destino as *mut c_void) == 0;
        Some(Ocultar { destino: puesto.then_some(destino), zona, gancho, puesta: None, paso: PASOS, asomada: true, esperando: false, libre: 0 })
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

    /// Vuelta del vigia: true si toca guardarla. `abierta`: el desplegable o el mezclador de Ascua siguen colgando de ella.
    pub unsafe fn guardar(&mut self, r: &RECT, abierta: bool) -> bool {
        self.contar(abierta || en_uso(r))
    }

    fn contar(&mut self, uso: bool) -> bool {
        self.libre = if uso { 0 } else { self.libre + 1 };
        if self.libre >= GRACIA {
            self.libre = 0;
            self.asomada = false;
        }
        !self.asomada
    }

    /// true si el raton sigue en el borde de la pantalla.
    pub unsafe fn en_borde(&self, r: &RECT) -> bool {
        let mut p = POINT::default();
        GetCursorPos(&mut p) != 0 && if arriba(r) { p.y <= r.top } else { p.y >= r.bottom - 1 }
    }

    /// La zona sensible solo existe con la barra guardada y sin una aplicacion a pantalla completa delante.
    pub unsafe fn colocar_zona(&mut self, r: &RECT, tapada: bool) {
        let lugar = (!self.asomada && !tapada).then_some((r.left, if arriba(r) { r.top } else { r.bottom - 1 }, r.right - r.left));
        if lugar == self.puesta {
            return;
        }
        self.puesta = lugar;
        match lugar {
            Some((x, y, ancho)) => {
                SetWindowPos(self.zona, -1isize as HWND, x, y, ancho, 1, SWP_NOACTIVATE);
                ShowWindow(self.zona, SW_SHOWNOACTIVATE);
            }
            None => {
                ShowWindow(self.zona, SW_HIDE);
            }
        }
    }
}

impl Drop for Ocultar {
    fn drop(&mut self) {
        unsafe {
            if !self.gancho.is_null() {
                UnhookWinEvent(self.gancho);
            }
            if self.destino.is_some() {
                RevokeDragDrop(self.zona);
            }
            DestroyWindow(self.zona);
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn prueba() -> Ocultar {
        Ocultar { destino: None, zona: null_mut(), gancho: null_mut(), puesta: None, paso: PASOS, asomada: true, esperando: false, libre: 0 }
    }

    #[test]
    fn se_guarda_tras_la_gracia_y_el_uso_la_reinicia() {
        let mut o = prueba();
        assert!(!o.contar(false) && !o.contar(false) && !o.contar(true));
        assert!(!o.contar(false) && !o.contar(false) && o.contar(false));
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

    #[test]
    fn los_huecos_entre_bloques_cuentan_como_barra() {
        let r = RECT { left: 0, top: 0, right: 1920, bottom: 48 };
        assert!(en_franja(&POINT { x: 400, y: 20 }, &r) && !en_franja(&POINT { x: 400, y: 48 }, &r));
    }
}
