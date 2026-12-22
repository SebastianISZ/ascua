//! Instalador y desinstalador de Ascua (el mismo programa: es instalador si lleva los archivos dentro).
//!      Instalar-Ascua.exe                 abre la ventana; tambien actualiza
//!      desinstalar.exe                    abre la ventana de quitar
//!      <cualquiera> --silencioso          lo mismo sin ventana (para Windows y para gestores de paquetes); pide permiso si falta
//! La ventana no tiene permisos: al pulsar Instalar se abre otra copia como administrador, que hace el trabajo y termina.
#![windows_subsystem = "windows"]
#![allow(dead_code)] // comparte modulos con ascua.exe y no usa todo

#[path = "../asistente.rs"]
mod asistente;
#[path = "../com.rs"]
mod com;
#[path = "../config.rs"]
mod config;
#[path = "../cristal.rs"]
mod cristal;
#[path = "../idioma.rs"]
mod idioma;
#[path = "../instalacion.rs"]
mod instalacion;
#[path = "../lienzo.rs"]
mod lienzo;
#[path = "../tema.rs"]
mod tema;
#[path = "../win.rs"]
mod win;

use asistente::{Accion, Pantalla, Vista, Zona};
use instalacion::{self as inst, Fallo};
use lienzo::Lienzo;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use win::*;

const CLASE: &str = "AscuaInstalador";
const MSG_AVANCE: u32 = WM_APP + 1;

struct Estado {
    hwnd: HWND,
    l: Lienzo,
    v: Vista,
    dir: PathBuf,
    zonas: Vec<Zona>,
    sobre: Option<Accion>,
    teclado: bool,
    rastreando: bool,
    raton: (i32, i32),
    cristal: Option<cristal::Cristal>,
    foto_ms: u64,
    textos: [Vec<String>; 2],
    /// Copia de administrador en marcha.
    obrero: HANDLE,
}

static mut ESTADO: Option<Estado> = None;
unsafe fn estado() -> Option<&'static mut Estado> {
    (*std::ptr::addr_of_mut!(ESTADO)).as_mut()
}

/// Coma decimal como en el resto de Ascua.
fn tamano(b: u64) -> String {
    let gb = b as f64 / 1_073_741_824.0;
    if gb >= 1.0 { format!("{gb:.0} GB") } else { idioma::cifra(format!("{:.1} MB", b as f64 / 1_048_576.0)) }
}

impl Estado {
    /// Revisa la carpeta elegida y explica si no sirve.
    fn revisar(&mut self) {
        self.v.carpeta = self.dir.to_string_lossy().into_owned();
        let libres = inst::libres(&self.dir);
        let poco = libres.is_some_and(|n| n < inst::peso() * 3);
        self.v.mala = poco || !inst::sirve(&self.dir);
        self.v.detalle = if poco {
            Fallo::Espacio.texto().into()
        } else if self.v.mala {
            Fallo::Carpeta.texto().into()
        } else {
            idioma::t("Ocupa {a} · {b} libres").replace("{a}", &tamano(inst::peso())).replace("{b}", &libres.map_or("--".into(), tamano))
        };
    }

    unsafe fn fotografiar(&mut self) {
        let mut r = RECT::default();
        GetWindowRect(self.hwnd, &mut r);
        self.foto_ms = GetTickCount64();
        if let Some(f) = cristal::sin(&[self.hwnd], || cristal::Cristal::de_pantalla(r.left, r.top, self.l.ancho, self.l.alto)) {
            self.cristal = f;
        }
        self.l.vidrio.clear();
    }

    unsafe fn pintar(&mut self) {
        if let (true, Some(c)) = (self.l.vidrio.is_empty(), &self.cristal) {
            self.l.esmerilar(c, 0, tema::FONDO(), asistente::VIDRIO);
            self.l.vidrio = self.l.copiar(0.0, 0.0, self.l.ancho as f64 / self.l.s, self.l.alto as f64 / self.l.s);
        }
        self.l.foco = self.teclado;
        self.zonas = asistente::dibujar(&mut self.l, &self.v, &self.textos[self.v.pestana as usize & 1], self.sobre);
        self.l.finalizar(asistente::RADIO);
        let mut tam = SIZE { cx: self.l.ancho, cy: self.l.alto };
        let mut origen = POINT::default();
        let mut mezcla = BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA };
        UpdateLayeredWindow(self.hwnd, null_mut(), null_mut(), &mut tam, self.l.dc(), &mut origen, 0, &mut mezcla, ULW_ALPHA);
    }

    fn zona_en(&self, x: i32, y: i32) -> Option<Accion> {
        let (x, y) = (x as f64 / self.l.s, y as f64 / self.l.s);
        self.zonas.iter().find(|z| x >= z.x && x < z.x + z.w && y >= z.y && y < z.y + z.h).map(|z| z.a)
    }

    fn mover_licencia(&mut self, pasos: isize) {
        let fin = self.textos[self.v.pestana as usize & 1].len().saturating_sub(asistente::RENGLONES);
        self.v.desde = self.v.desde.saturating_add_signed(pasos).min(fin);
    }

    /// Lanza la copia de administrador. Windows pregunta a la persona; si dice que no, todo sigue igual.
    unsafe fn lanzar(&mut self) {
        let args = if self.v.quitar { format!("--retirar --ventana {}", self.hwnd as usize) } else { argumentos(&self.dir, self.hwnd as usize) };
        self.v.aviso = "Esperando tu permiso".into();
        self.v.avance = 0;
        self.v.pantalla = Pantalla::Trabajando;
        self.pintar();
        match elevar(&args, self.hwnd) {
            Some(h) => {
                self.obrero = h;
                SetTimer(self.hwnd, 1, 100, null_mut());
            }
            None => {
                self.v.pantalla = if self.v.quitar { Pantalla::Quitar } else { Pantalla::Instalar };
                self.v.aviso = "No diste el permiso.".into();
            }
        }
        self.sobre = None;
        self.pintar();
    }

    unsafe fn comprobar_obrero(&mut self) {
        if self.obrero.is_null() || WaitForSingleObject(self.obrero, 0) != 0 {
            return;
        }
        let mut codigo = Fallo::Otro as u32;
        GetExitCodeProcess(self.obrero, &mut codigo);
        CloseHandle(self.obrero);
        self.obrero = null_mut();
        KillTimer(self.hwnd, 1);
        match Fallo::de(codigo) {
            Some(f) => {
                self.v.pantalla = Pantalla::Error;
                self.v.aviso = f.texto().into();
            }
            None if self.v.quitar => {
                inst::retirar_de_la_persona(&self.dir, self.v.ajustes);
                self.v.pantalla = Pantalla::Quitada;
            }
            None => {
                if self.v.escritorio {
                    inst::acceso_escritorio(&self.dir.join("ascua.exe"));
                }
                self.v.pantalla = Pantalla::Lista;
            }
        }
        self.pintar();
    }
}

fn argumentos(dir: &Path, ventana: usize) -> String {
    format!("--aplicar \"{}\" --ventana {ventana}", dir.display())
}

/// Abre este mismo programa como administrador. None si la persona no lo permite.
unsafe fn elevar(args: &str, padre: HWND) -> Option<HANDLE> {
    let exe = std::env::current_exe().ok()?;
    let (verbo, exe, args) = (w("runas"), w(&exe.to_string_lossy()), w(args));
    let mut i: SHELLEXECUTEINFOW = std::mem::zeroed();
    i.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    i.fMask = 0x40 | 0x100; // guardar el proceso, esperar a que arranque
    i.hwnd = padre;
    i.lpVerb = verbo.as_ptr();
    i.lpFile = exe.as_ptr();
    i.lpParameters = args.as_ptr();
    i.nShow = SW_SHOW;
    (ShellExecuteExW(&mut i) != 0 && !i.hProcess.is_null()).then_some(i.hProcess)
}

unsafe fn hacer(a: Accion) {
    let Some(e) = estado() else { return };
    match a {
        Accion::Cambiar => {
            // El dialogo reparte mensajes mientras esta abierto: no se tiene el estado tomado.
            let h = e.hwnd;
            let elegida = inst::elegir_carpeta(h);
            let Some(e) = estado() else { return };
            if let Some(p) = elegida {
                e.dir = inst::destino_en(&p);
                e.revisar();
            }
            e.fotografiar();
        }
        Accion::Escritorio => e.v.escritorio = !e.v.escritorio,
        Accion::Acepto => e.v.acepto = !e.v.acepto,
        Accion::Ajustes => e.v.ajustes = !e.v.ajustes,
        Accion::Licencias => (e.v.pantalla, e.v.desde) = (Pantalla::Licencias, 0),
        Accion::Pestana(i) => (e.v.pestana, e.v.desde) = (i, 0),
        Accion::Volver => {
            e.v.aviso.clear();
            e.v.pantalla = if e.v.quitar { Pantalla::Quitar } else { Pantalla::Instalar };
            if !e.v.quitar {
                e.revisar();
            }
        }
        Accion::Instalar | Accion::Quitar => return e.lanzar(),
        Accion::Abrir => {
            let (exe, dir) = (w(&e.dir.join("ascua.exe").to_string_lossy()), w(&e.dir.to_string_lossy()));
            ShellExecuteW(null_mut(), w("open").as_ptr(), exe.as_ptr(), null(), dir.as_ptr(), SW_SHOW);
            DestroyWindow(e.hwnd);
            return;
        }
        Accion::Cancelar | Accion::Cerrar => {
            DestroyWindow(e.hwnd);
            return;
        }
        Accion::Minimizar => {
            ShowWindow(e.hwnd, SW_MINIMIZE);
            return;
        }
    }
    if let Some(e) = estado() {
        e.pintar();
    }
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: usize, lp: isize) -> isize {
    let Some(e) = estado().filter(|e| e.hwnd == h) else { return DefWindowProcW(h, m, wp, lp) };
    let (x, y) = ((lp & 0xFFFF) as i16 as i32, ((lp >> 16) & 0xFFFF) as i16 as i32);
    match m {
        WM_NCHITTEST => {
            let mut r = RECT::default();
            GetWindowRect(h, &mut r);
            let arrastra = ((y - r.top) as f64) < 40.0 * e.l.s && e.zona_en(x - r.left, y - r.top).is_none();
            return if arrastra { 2 } else { 1 };
        }
        WM_MOUSEMOVE => {
            if e.raton == (x, y) {
                return 0;
            }
            e.raton = (x, y);
            let nuevo = e.zona_en(x, y);
            let cambio = nuevo != e.sobre || e.teclado;
            (e.sobre, e.teclado) = (nuevo, false);
            if !e.rastreando {
                let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
                e.rastreando = TrackMouseEvent(&mut t) != 0;
            }
            if cambio {
                e.pintar();
            }
        }
        WM_MOUSELEAVE => {
            e.rastreando = false;
            if e.sobre.is_some() && !e.teclado {
                e.sobre = None;
                e.pintar();
            }
        }
        WM_LBUTTONUP => {
            if let Some(a) = e.zona_en(x, y) {
                hacer(a);
            }
        }
        WM_MOUSEWHEEL if e.v.pantalla == Pantalla::Licencias => {
            e.mover_licencia(if (wp >> 16) as i16 > 0 { -3 } else { 3 });
            e.pintar();
        }
        WM_KEYDOWN => {
            let lic = e.v.pantalla == Pantalla::Licencias;
            match wp {
                VK_ESCAPE if lic => hacer(Accion::Volver),
                VK_ESCAPE if e.v.pantalla != Pantalla::Trabajando => hacer(Accion::Cancelar),
                VK_UP | VK_DOWN | 33 | 34 if lic => {
                    e.mover_licencia(match wp {
                        VK_UP => -1,
                        VK_DOWN => 1,
                        33 => -12,
                        _ => 12,
                    });
                    e.pintar();
                }
                VK_TAB | VK_UP | VK_DOWN | VK_LEFT | VK_RIGHT if !e.zonas.is_empty() => {
                    let n = e.zonas.len();
                    let atras = matches!(wp, VK_UP | VK_LEFT) || wp == VK_TAB && GetKeyState(VK_SHIFT) < 0;
                    let i = e.zonas.iter().position(|z| e.teclado && Some(z.a) == e.sobre);
                    let i = match (i, atras) {
                        (None, false) => 0,
                        (None, true) => n - 1,
                        (Some(i), false) => (i + 1) % n,
                        (Some(i), true) => (i + n - 1) % n,
                    };
                    (e.sobre, e.teclado) = (Some(e.zonas[i].a), true);
                    e.pintar();
                }
                VK_RETURN | VK_SPACE if e.teclado && lp & (1 << 30) == 0 => {
                    if let Some(a) = e.sobre {
                        hacer(a);
                    }
                }
                _ => {}
            }
        }
        WM_EXITSIZEMOVE | WM_ACTIVATE | WM_SIZE => {
            // Otra cosa puede haber quedado detras. Con el permiso de Windows en pantalla no hay foto que hacer.
            if IsIconic(h) == 0 && (m == WM_EXITSIZEMOVE || (wp & 0xFFFF != 0) == (m == WM_ACTIVATE)) && GetTickCount64().saturating_sub(e.foto_ms) > 300 && IsWindowVisible(h) != 0 {
                tema::refrescar();
                e.fotografiar();
                e.pintar();
            }
            if m != WM_EXITSIZEMOVE {
                return DefWindowProcW(h, m, wp, lp);
            }
        }
        MSG_AVANCE if !e.obrero.is_null() || e.v.pantalla == Pantalla::Trabajando => {
            e.v.avance = (wp as u32).min(100);
            e.v.aviso = match (e.v.quitar, e.v.avance) {
                (_, 0..=29) => "Cerrando Ascua",
                (true, _) => "Quitando archivos",
                (_, 30..=84) => "Copiando archivos",
                _ => "Registrando en Windows",
            }
            .into();
            e.pintar();
        }
        WM_TIMER => e.comprobar_obrero(),
        WM_CLOSE => {
            if e.v.pantalla != Pantalla::Trabajando {
                DestroyWindow(h);
            }
        }
        WM_DESTROY => PostQuitMessage(0),
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    0
}

/// La ventana, de principio a fin.
unsafe fn ventana(quitar: bool) {
    // Una sola ventana del instalador: abrirlo otra vez trae la que ya esta.
    let _unico = CreateMutexW(null_mut(), 0, w("Local\\AscuaInstalador").as_ptr());
    if GetLastError() == ERROR_ALREADY_EXISTS {
        let h = FindWindowW(w(CLASE).as_ptr(), null());
        if !h.is_null() {
            ShowWindow(h, SW_RESTORE);
            SetForegroundWindow(h);
        }
        return;
    }
    SetProcessDPIAware();
    CoInitializeEx(null_mut(), 2);
    tema::elegir(config::leer().tema);
    tema::refrescar();
    let mut a = RECT::default();
    SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut a as *mut RECT as *mut std::ffi::c_void, 0);
    let esc = (GetDpiForSystem() as f64 / 96.0).max(1.0).min((a.right - a.left) as f64 / asistente::ANCHO as f64).min((a.bottom - a.top) as f64 / asistente::ALTO as f64);
    let Some(l) = Lienzo::nuevo(asistente::ANCHO, asistente::ALTO, esc) else { return };
    let hinst = GetModuleHandleW(null());
    let clase = w(CLASE);
    let icono = LoadIconW(hinst, 1);
    let wc = WNDCLASSEXW { cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32, style: 0, lpfnWndProc: Some(proc), cbClsExtra: 0, cbWndExtra: 0, hInstance: hinst, hIcon: icono, hCursor: LoadCursorW(null_mut(), IDC_ARROW), hbrBackground: null_mut(), lpszMenuName: null(), lpszClassName: clase.as_ptr(), hIconSm: icono };
    if RegisterClassExW(&wc) == 0 {
        return;
    }
    let (px, py) = (a.left + (a.right - a.left - l.ancho) / 2, a.top + (a.bottom - a.top - l.alto) / 2);
    let hwnd = CreateWindowExW(WS_EX_LAYERED | WS_EX_APPWINDOW, clase.as_ptr(), w(idioma::t(if quitar { "Quitar Ascua" } else { "Instalar Ascua" })).as_ptr(), WS_POPUP, px, py, l.ancho, l.alto, null_mut(), null_mut(), hinst, null_mut());
    if hwnd.is_null() {
        return;
    }
    let previa = inst::instalada();
    let texto = |i: usize| asistente::renglones(&l, &idioma::seccion(&String::from_utf8_lossy(inst::contenido(i).unwrap_or_default())), lienzo::F_REG12, asistente::ANCHO_LICENCIA);
    let textos = [texto(4), texto(5)];
    let dir = previa.as_ref().map(|p| p.0.clone()).or_else(|| Some(inst::programas()?.join("Ascua"))).unwrap_or_else(|| PathBuf::from("C:\\Program Files\\Ascua"));
    let v = Vista {
        pantalla: if quitar { Pantalla::Quitar } else { Pantalla::Instalar },
        quitar,
        version: previa.as_ref().filter(|_| quitar).map_or(inst::VERSION.into(), |p| p.1.clone()),
        previa: previa.map(|p| p.1).filter(|_| !quitar),
        carpeta: String::new(),
        detalle: String::new(),
        mala: false,
        escritorio: false,
        acepto: false,
        ajustes: false,
        pestana: 0,
        desde: 0,
        avance: 0,
        aviso: String::new(),
    };
    *std::ptr::addr_of_mut!(ESTADO) = Some(Estado { hwnd, l, v, dir, zonas: Vec::new(), sobre: None, teclado: false, rastreando: false, raton: (i32::MIN, i32::MIN), cristal: None, foto_ms: 0, textos, obrero: null_mut() });
    if let Some(e) = estado() {
        if !quitar {
            e.revisar();
        }
        e.fotografiar();
        e.pintar();
    }
    ShowWindow(hwnd, SW_SHOW);
    SetForegroundWindow(hwnd);
    let mut msg: MSG = std::mem::zeroed();
    while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    drop((*std::ptr::addr_of_mut!(ESTADO)).take());
    CoUninitialize();
}

unsafe fn aviso(t: &str) {
    MessageBoxW(null_mut(), w(idioma::t(t)).as_ptr(), w("Ascua").as_ptr(), 0x40);
}

fn codigo(r: Result<(), Fallo>) -> i32 {
    r.map_or_else(|f| f as i32, |_| 0)
}

/// Trabajo de administrador: hace, avisa del avance a la ventana y termina.
unsafe fn obrero(args: &[String]) -> i32 {
    let tras = |n: &str| args.iter().position(|a| a == n).and_then(|i| args.get(i + 1));
    let h = tras("--ventana").and_then(|v| v.parse::<usize>().ok()).unwrap_or(0) as HWND;
    let avance = |n: u32| {
        if !h.is_null() {
            PostMessageW(h, MSG_AVANCE, n as usize, 0);
        }
    };
    CoInitializeEx(null_mut(), 2);
    let _uno = CreateMutexW(null_mut(), 0, w("Global\\AscuaInstaladorTrabajo").as_ptr());
    if GetLastError() == ERROR_ALREADY_EXISTS {
        return Fallo::EnUso as i32;
    }
    codigo(match tras("--aplicar") {
        Some(d) => inst::aplicar(Path::new(d), avance),
        None => inst::retirar(avance),
    })
}

/// Sin ventana: instala o actualiza en su sitio, o quita conservando los ajustes. Devuelve el codigo de salida.
unsafe fn silencioso(quitar: bool) -> i32 {
    let previa = inst::instalada();
    let Some(dir) = previa.map(|p| p.0).or_else(|| Some(inst::programas()?.join("Ascua"))) else { return Fallo::Carpeta as i32 };
    let args = if quitar { "--retirar".to_string() } else { argumentos(&dir, 0) };
    let Some(h) = elevar(&args, null_mut()) else { return Fallo::Permiso as i32 };
    WaitForSingleObject(h, u32::MAX);
    let mut c = Fallo::Otro as u32;
    GetExitCodeProcess(h, &mut c);
    CloseHandle(h);
    if quitar && c == 0 {
        CoInitializeEx(null_mut(), 2);
        inst::retirar_de_la_persona(&dir, false);
    }
    c as i32
}

fn main() {
    // Fuera de la carpeta desde la que se abrio: si no, Windows no dejaria borrarla.
    if let Some(d) = inst::programas() {
        _ = std::env::set_current_dir(d);
    }
    idioma::elegir(config::leer().idioma);
    let args: Vec<String> = std::env::args().skip(1).collect();
    let es = |n: &str| args.iter().any(|a| a == n);
    let quitar = !inst::es_instalador();
    let c = unsafe {
        if es("--aplicar") || es("--retirar") {
            obrero(&args)
        } else if inst::compilacion() < 19041 {
            aviso("Ascua necesita Windows 11, o Windows 10 versión 2004 o posterior.");
            1
        } else if quitar && inst::instalada().is_none() {
            aviso("Ascua no está instalada en este equipo.");
            1
        } else if es("--silencioso") {
            silencioso(quitar)
        } else {
            ventana(quitar);
            0
        }
    };
    std::process::exit(c);
}
