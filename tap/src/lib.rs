//! Ascua TAP: modulo COM XAML nativo (sin dependencias) para estilizar de forma reversible
//! el Menu Inicio (`StartMenuExperienceHost.exe`) y Busqueda (`SearchHost.exe`) con 0 % CPU en reposo.

mod com;

use com::*;
use std::collections::HashSet;
use std::ffi::c_void;
use std::fs::OpenOptions;
use std::io::Write;
use std::panic::catch_unwind;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

#[link(name = "kernel32")]
extern "system" {
    fn DisableThreadLibraryCalls(h: *mut c_void) -> i32;
    fn GetCurrentProcessId() -> u32;
    fn GetModuleFileNameW(h: *mut c_void, buf: *mut u16, n: u32) -> u32;
}

#[link(name = "ole32")]
extern "system" {
    fn CoInitializeEx(pv_reserved: *mut c_void, dw_co_init: u32) -> HResult;
    fn CoUninitialize();
}

static HMOD: AtomicUsize = AtomicUsize::new(0);
static OBJETOS_VIVOS: AtomicUsize = AtomicUsize::new(0);
static BLOQUEOS: AtomicUsize = AtomicUsize::new(0);
static LOG_LOCK: Mutex<()> = Mutex::new(());
static INSTANCIA_ID: AtomicU32 = AtomicU32::new(1);
const MAX_LINEAS: u32 = 200;

/// Orden parseada desde `<dll>.cmd`.
/// Formatos:
/// - `estilo:<op_borde>:<op_velo>:<radio>:<margen_top>` (ej. `estilo:0.78:0.28:20:54`)
/// - `estilo` (valores por defecto equilibrados)
/// - `restaurar` (ClearProperty sobre todas las propiedades modificadas)
/// - `leer` (solo lectura + log diagnostico)
/// Anadir `+log` al final para volcar log diagnostico en modo estilo/restaurar.
#[derive(Clone, Debug, PartialEq)]
struct Orden {
    accion: Accion,
    op_borde: String,
    op_velo: String,
    radio: String,
    margen_top: i32,
    con_log: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Accion {
    Leer,
    Estilo,
    Restaurar,
}

fn parsear_orden(bruto: &str) -> Orden {
    let mut con_log = bruto.contains("+log");
    let limpia = bruto.replace("+log", "");
    let s = limpia.trim();
    let partes: Vec<&str> = s.split(':').collect();
    let accion = match partes.first().copied().unwrap_or("") {
        "estilo" => Accion::Estilo,
        "restaurar" => Accion::Restaurar,
        _ => {
            con_log = true;
            Accion::Leer
        }
    };
    let op_borde = partes
        .get(1)
        .and_then(|v| v.parse::<f64>().ok())
        .filter(|v| v.is_finite())
        .map(|v| format!("{:.2}", v.clamp(0.25, 1.0)))
        .unwrap_or_else(|| "0.78".into());
    let op_velo = partes
        .get(2)
        .and_then(|v| v.parse::<f64>().ok())
        .filter(|v| v.is_finite())
        .map(|v| format!("{:.2}", v.clamp(0.05, 1.0)))
        .unwrap_or_else(|| "0.28".into());
    let radio = partes.get(3).and_then(|v| v.parse::<u32>().ok()).map(|v| v.min(32).to_string()).unwrap_or_else(|| "20".into());
    let margen_top = partes.get(4).and_then(|v| v.parse::<i32>().ok()).map(|v| v.clamp(0, 140)).unwrap_or(54);
    Orden { accion, op_borde, op_velo, radio, margen_top, con_log }
}

fn ruta_log() -> std::path::PathBuf {
    let mut p = std::env::temp_dir();
    p.push("ascua-tap.log");
    p
}

fn leer_orden() -> Orden {
    let h = HMOD.load(Ordering::Acquire) as *mut c_void;
    if !h.is_null() {
        let mut buf = [0u16; 512];
        let n = unsafe { GetModuleFileNameW(h, buf.as_mut_ptr(), buf.len() as u32) } as usize;
        if n > 0 && n < buf.len() {
            let dll_path = String::from_utf16_lossy(&buf[..n]);
            if let Ok(s) = std::fs::read_to_string(format!("{dll_path}.cmd")) {
                return parsear_orden(&s);
            }
        }
    }
    let mut p = std::env::temp_dir();
    p.push("ascua-tap-cmd.txt");
    parsear_orden(&std::fs::read_to_string(p).unwrap_or_default())
}

fn volcar_log(cabecera: &[String], items: &[String]) {
    let _g = LOG_LOCK.lock();
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(ruta_log()) {
        for l in cabecera {
            let _ = writeln!(f, "{l}");
        }
        for l in items {
            let _ = writeln!(f, "{l}");
        }
    }
}

// ---- DllMain y exportaciones COM ----

#[no_mangle]
pub unsafe extern "system" fn DllMain(hinst: *mut c_void, reason: u32, _: *mut c_void) -> i32 {
    if reason == 1 {
        HMOD.store(hinst as usize, Ordering::Release);
        DisableThreadLibraryCalls(hinst);
    }
    1
}

#[no_mangle]
pub unsafe extern "system" fn DllCanUnloadNow() -> HResult {
    if OBJETOS_VIVOS.load(Ordering::Acquire) == 0 && BLOQUEOS.load(Ordering::Acquire) == 0 {
        S_OK
    } else {
        S_FALSE
    }
}

#[no_mangle]
pub unsafe extern "system" fn DllGetClassObject(
    rclsid: *const Guid,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> HResult {
    catch_unwind(|| {
        if ppv.is_null() || rclsid.is_null() || riid.is_null() {
            return E_POINTER;
        }
        *ppv = null_mut();
        if *rclsid != CLSID_ASCUA_TAP {
            return CLASS_E_CLASSNOTAVAILABLE;
        }
        if *riid != IID_ICLASSFACTORY && *riid != IID_IUNKNOWN {
            return E_NOINTERFACE;
        }
        let f = Box::new(Fabrica { vt: &VT_FABRICA, refs: AtomicI32::new(1) });
        OBJETOS_VIVOS.fetch_add(1, Ordering::AcqRel);
        *ppv = Box::into_raw(f) as *mut c_void;
        S_OK
    })
    .unwrap_or(E_FAIL)
}

// ---- IClassFactory ----

#[repr(C)]
struct VtFabrica {
    qi: unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> HResult,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    create_instance: unsafe extern "system" fn(*mut c_void, *mut c_void, *const Guid, *mut *mut c_void) -> HResult,
    lock_server: unsafe extern "system" fn(*mut c_void, i32) -> HResult,
}

#[repr(C)]
struct Fabrica {
    vt: *const VtFabrica,
    refs: AtomicI32,
}

static VT_FABRICA: VtFabrica = VtFabrica {
    qi: fab_qi,
    add_ref: fab_add_ref,
    release: fab_release,
    create_instance: fab_create,
    lock_server: fab_lock,
};

unsafe extern "system" fn fab_qi(this: *mut c_void, riid: *const Guid, ppv: *mut *mut c_void) -> HResult {
    catch_unwind(|| {
        if ppv.is_null() || riid.is_null() {
            return E_POINTER;
        }
        *ppv = null_mut();
        if *riid == IID_IUNKNOWN || *riid == IID_ICLASSFACTORY {
            fab_add_ref(this);
            *ppv = this;
            S_OK
        } else {
            E_NOINTERFACE
        }
    })
    .unwrap_or(E_FAIL)
}

unsafe extern "system" fn fab_add_ref(this: *mut c_void) -> u32 {
    let f = &*(this as *const Fabrica);
    (f.refs.fetch_add(1, Ordering::AcqRel) + 1).max(0) as u32
}

unsafe extern "system" fn fab_release(this: *mut c_void) -> u32 {
    catch_unwind(|| {
        let f = &*(this as *const Fabrica);
        let r = f.refs.fetch_sub(1, Ordering::AcqRel) - 1;
        if r == 0 {
            drop(Box::from_raw(this as *mut Fabrica));
            OBJETOS_VIVOS.fetch_sub(1, Ordering::AcqRel);
        }
        r.max(0) as u32
    })
    .unwrap_or(0)
}

unsafe extern "system" fn fab_create(
    _: *mut c_void,
    outer: *mut c_void,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> HResult {
    catch_unwind(|| {
        if ppv.is_null() || riid.is_null() {
            return E_POINTER;
        }
        *ppv = null_mut();
        if !outer.is_null() {
            return CLASS_E_NOAGGREGATION;
        }
        let tap = Box::new(AscuaTap {
            vt_site: &VT_SITE,
            vt_cb: &VT_CB,
            refs: AtomicI32::new(1),
            id: INSTANCIA_ID.fetch_add(1, Ordering::AcqRel),
            cancelado: AtomicBool::new(false),
            con_log: AtomicBool::new(false),
            listo: (Mutex::new(false), Condvar::new()),
            lineas: AtomicU32::new(0),
            buffer: Mutex::new((HashSet::new(), Vec::new())),
            objetivos: Mutex::new(Vec::new()),
        });
        OBJETOS_VIVOS.fetch_add(1, Ordering::AcqRel);
        let raw = Box::into_raw(tap) as *mut c_void;
        let hr = tap_qi(raw, riid, ppv);
        tap_release(raw);
        hr
    })
    .unwrap_or(E_FAIL)
}

unsafe extern "system" fn fab_lock(_: *mut c_void, lock: i32) -> HResult {
    if lock != 0 {
        BLOQUEOS.fetch_add(1, Ordering::AcqRel);
    } else {
        let _ = BLOQUEOS.try_update(Ordering::AcqRel, Ordering::Acquire, |n| Some(n.saturating_sub(1)));
    }
    S_OK
}

// ---- AscuaTap: IObjectWithSite + IVisualTreeServiceCallback ----

#[repr(C)]
struct VtSite {
    qi: unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> HResult,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    set_site: unsafe extern "system" fn(*mut c_void, *mut c_void) -> HResult,
    get_site: unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> HResult,
}

#[repr(C)]
struct VtCallback {
    qi: unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> HResult,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    on_change: unsafe extern "system" fn(*mut c_void, ParentChildRelation, VisualElement, i32) -> HResult,
}

#[repr(C)]
struct AscuaTap {
    vt_site: *const VtSite,
    vt_cb: *const VtCallback,
    refs: AtomicI32,
    id: u32,
    cancelado: AtomicBool,
    con_log: AtomicBool,
    listo: (Mutex<bool>, Condvar),
    lineas: AtomicU32,
    buffer: Mutex<(HashSet<String>, Vec<String>)>,
    /// Handles XAML activos de elementos objetivo.
    objetivos: Mutex<Vec<(String, InstanceHandle)>>,
}

static VT_SITE: VtSite = VtSite {
    qi: tap_qi,
    add_ref: tap_add_ref,
    release: tap_release,
    set_site: tap_set_site,
    get_site: tap_get_site,
};

static VT_CB: VtCallback = VtCallback {
    qi: cb_qi,
    add_ref: cb_add_ref,
    release: cb_release,
    on_change: cb_on_change,
};

unsafe fn desde_cb(cb_ptr: *mut c_void) -> *mut AscuaTap {
    (cb_ptr as *mut u8).sub(std::mem::size_of::<*const VtSite>()) as *mut AscuaTap
}

unsafe fn puntero_cb(tap: *mut AscuaTap) -> *mut c_void {
    (tap as *mut u8).add(std::mem::size_of::<*const VtSite>()) as *mut c_void
}

fn despertar(t: &AscuaTap) {
    if let Ok(mut g) = t.listo.0.lock() {
        *g = true;
        t.listo.1.notify_all();
    }
}

fn objetivos_completos(v: &[(String, InstanceHandle)]) -> bool {
    let tiene = |n: &str| v.iter().any(|(x, _)| x == n);
    let inicio_ok = tiene("AcrylicBorder") && tiene("AcrylicOverlay");
    let busca_ok = tiene("RootGrid") && tiene("AppBorder") && tiene("LayerBorder") && tiene("TaskbarSearchBackground");
    inicio_ok || busca_ok
}

unsafe extern "system" fn tap_qi(this: *mut c_void, riid: *const Guid, ppv: *mut *mut c_void) -> HResult {
    catch_unwind(|| {
        if ppv.is_null() || riid.is_null() {
            return E_POINTER;
        }
        *ppv = null_mut();
        let tap = this as *mut AscuaTap;
        if *riid == IID_IUNKNOWN || *riid == IID_IOBJECTWITHSITE {
            tap_add_ref(this);
            *ppv = this;
            S_OK
        } else if *riid == IID_IVISUALTREESERVICECALLBACK {
            tap_add_ref(this);
            *ppv = puntero_cb(tap);
            S_OK
        } else {
            E_NOINTERFACE
        }
    })
    .unwrap_or(E_FAIL)
}

unsafe extern "system" fn tap_add_ref(this: *mut c_void) -> u32 {
    let t = &*(this as *const AscuaTap);
    (t.refs.fetch_add(1, Ordering::AcqRel) + 1).max(0) as u32
}

unsafe extern "system" fn tap_release(this: *mut c_void) -> u32 {
    catch_unwind(|| {
        let t = &*(this as *const AscuaTap);
        let r = t.refs.fetch_sub(1, Ordering::AcqRel) - 1;
        if r == 0 {
            drop(Box::from_raw(this as *mut AscuaTap));
            OBJETOS_VIVOS.fetch_sub(1, Ordering::AcqRel);
        }
        r.max(0) as u32
    })
    .unwrap_or(0)
}

unsafe extern "system" fn tap_set_site(this: *mut c_void, site: *mut c_void) -> HResult {
    catch_unwind(|| {
        let tap = this as *mut AscuaTap;
        let t = &*tap;
        if site.is_null() {
            t.cancelado.store(true, Ordering::Release);
            despertar(t);
            return S_OK;
        }
        t.cancelado.store(false, Ordering::Release);
        if let Ok(mut g) = t.listo.0.lock() {
            *g = false;
        }
        if let Ok(mut g) = t.buffer.lock() {
            g.0.clear();
            g.1.clear();
        }
        if let Ok(mut o) = t.objetivos.lock() {
            o.clear();
        }
        t.lineas.store(0, Ordering::Release);

        let orden = leer_orden();
        t.con_log.store(orden.con_log, Ordering::Release);
        let pid = GetCurrentProcessId();
        let inicio_t = Instant::now();
        let mut cab = Vec::new();
        if orden.con_log {
            let tiene_diag = com_query_interface(site, &IID_IXAMLDIAGNOSTICS)
                .map(|p| {
                    com_release(p);
                    true
                })
                .unwrap_or(false);
            cab.push(format!("[ascua-tap #{}] SetSite OK en PID={pid}, IXamlDiagnostics={tiene_diag}", t.id));
        }

        if let Some(vts) = com_query_interface(site, &IID_IVISUALTREESERVICE) {
            let hr_adv = vts_advise(vts, puntero_cb(tap));
            if orden.con_log {
                cab.push(format!("[ascua-tap #{}] Advise=0x{:08X}", t.id, hr_adv as u32));
            }
            if hr_adv >= 0 {
                tap_add_ref(this);
                let tap_addr = tap as usize;
                let vts_addr = vts as usize;
                let spawned = std::thread::Builder::new().spawn(move || {
                    struct LimpiezaCom {
                        tap_p: *mut AscuaTap,
                        vts_p: *mut c_void,
                        co_ok: bool,
                        hr_un: Option<HResult>,
                    }
                    impl Drop for LimpiezaCom {
                        fn drop(&mut self) {
                            unsafe {
                                if self.hr_un.is_none() {
                                    let _ = vts_unadvise(self.vts_p, puntero_cb(self.tap_p));
                                }
                                com_release(self.vts_p);
                                // CoUninitialize antes de tap_release: mantiene OBJETOS_VIVOS > 0 mientras COM limpia el hilo.
                                if self.co_ok {
                                    CoUninitialize();
                                }
                                tap_release(self.tap_p as *mut c_void);
                            }
                        }
                    }

                    let _ = catch_unwind(|| unsafe {
                        let co = CoInitializeEx(null_mut(), 0); // COINIT_MULTITHREADED
                        let tap_p = tap_addr as *mut AscuaTap;
                        let vts_p = vts_addr as *mut c_void;
                        let mut guardia = LimpiezaCom {
                            tap_p,
                            vts_p,
                            co_ok: co == 0 || co == 1,
                            hr_un: None,
                        };
                        let t_ref = &*tap_p;

                        // Espera reactiva: despierta apenas llegan los objetivos (tipicamente 10-30 ms), tope 250 ms.
                        if let Ok(g) = t_ref.listo.0.lock() {
                            let _ = t_ref.listo.1.wait_timeout_while(g, Duration::from_millis(250), |listo| {
                                !*listo && !t_ref.cancelado.load(Ordering::Acquire)
                            });
                        }

                        let mut fin = cab;
                        if !t_ref.cancelado.load(Ordering::Acquire) && orden.accion != Accion::Leer {
                            let objetivos: Vec<(String, InstanceHandle)> = t_ref
                                .objetivos
                                .lock()
                                .ok()
                                .map(|g| g.clone())
                                .unwrap_or_default();
                            if orden.con_log {
                                fin.push(format!("[ascua-tap #{}] accion={:?}, objetivos={}", t_ref.id, orden.accion, objetivos.len()));
                            }
                            aplicar_orden(vts_p, &objetivos, &orden, &t_ref.cancelado, &mut fin);
                        }

                        let hr_un = vts_unadvise(vts_p, puntero_cb(tap_p));
                        guardia.hr_un = Some(hr_un);

                        if orden.con_log {
                            let ms = inicio_t.elapsed().as_millis();
                            fin.push(format!(
                                "[ascua-tap #{}] Unadvise=0x{:08X}, capturados={}, tiempo={}ms",
                                t_ref.id,
                                hr_un as u32,
                                t_ref.lineas.load(Ordering::Acquire),
                                ms
                            ));
                            let items = t_ref
                                .buffer
                                .lock()
                                .ok()
                                .map(|mut g| std::mem::take(&mut g.1))
                                .unwrap_or_default();
                            volcar_log(&fin, if orden.accion == Accion::Leer { &items } else { &[] });
                        }
                    });
                });
                if spawned.is_err() {
                    let _ = vts_unadvise(vts, puntero_cb(tap));
                    com_release(vts);
                    tap_release(this);
                }
                return S_OK;
            } else {
                com_release(vts);
            }
        } else if orden.con_log {
            cab.push(format!("[ascua-tap #{}] QueryInterface(IVisualTreeService) devolvio None", t.id));
        }
        if orden.con_log {
            volcar_log(&cab, &[]);
        }
        S_OK
    })
    .unwrap_or(E_FAIL)
}

unsafe fn aplicar_orden(
    vts_p: *mut c_void,
    objetivos: &[(String, InstanceHandle)],
    orden: &Orden,
    cancelado: &AtomicBool,
    fin: &mut Vec<String>,
) {
    let margen_str = format!("0,{},0,0", orden.margen_top);
    let es_busqueda = objetivos
        .iter()
        .any(|(n, _)| n == "TaskbarSearchBackground" || n == "AppBorder");
    for (nombre, handle) in objetivos {
        if cancelado.load(Ordering::Acquire) {
            break;
        }
        match vts_propiedades(vts_p, *handle) {
            Ok(props) => {
                let buscar = |p: &str| {
                    props
                        .iter()
                        .find(|x| x.1 == p && !x.4)
                        .or_else(|| props.iter().find(|x| x.1 == p))
                        .map(|x| (x.0, x.2.clone(), x.3.clone()))
                };
                let reglas: Vec<(&str, &str, &str, bool)> = match nombre.as_str() {
                    "AcrylicOverlay" => vec![("Opacity", "Windows.Foundation.Double", &orden.op_velo, false)],
                    "AcrylicBorder" => vec![
                        ("CornerRadius", "Windows.UI.Xaml.CornerRadius", &orden.radio, false),
                        ("Opacity", "Windows.Foundation.Double", &orden.op_borde, false),
                    ],
                    "RootGrid" if es_busqueda => {
                        vec![("Margin", "Windows.UI.Xaml.Thickness", &margen_str, orden.margen_top == 0)]
                    }
                    "AppBorder" => vec![
                        ("CornerRadius", "Windows.UI.Xaml.CornerRadius", &orden.radio, false),
                        ("Opacity", "Windows.Foundation.Double", &orden.op_borde, false),
                    ],
                    "LayerBorder" | "TaskbarSearchBackground" => {
                        vec![("Opacity", "Windows.Foundation.Double", &orden.op_velo, false)]
                    }
                    _ => Vec::new(),
                };
                for (prop_name, def_tipo, val_str, limpiar_en_estilo) in reglas {
                    if cancelado.load(Ordering::Acquire) {
                        break;
                    }
                    if let Some((idx, vt, cur)) = buscar(prop_name) {
                        let hr = if orden.accion == Accion::Restaurar || limpiar_en_estilo {
                            vts_clear_property(vts_p, *handle, idx)
                        } else {
                            let tipo_val = if vt.is_empty() { def_tipo } else { vt.as_str() };
                            match vts_create_instance(vts_p, tipo_val, val_str) {
                                Ok(v) => vts_set_property(vts_p, *handle, v, idx),
                                Err(e) => e,
                            }
                        };
                        if orden.con_log {
                            let tag = if orden.accion == Accion::Restaurar || limpiar_en_estilo { "RESTAURAR" } else { "ESTILO" };
                            fin.push(format!("  [{tag}] {nombre}.{prop_name}(idx={idx}, antes={cur}) -> {val_str} hr=0x{:08X}", hr as u32));
                        }
                    }
                }
            }
            Err(e) if orden.con_log => {
                fin.push(format!("  [ERROR] GetPropertyValuesChain({nombre}) hr=0x{:08X}", e as u32));
            }
            Err(_) => {}
        }
    }
}

unsafe extern "system" fn tap_get_site(_: *mut c_void, _: *const Guid, ppv: *mut *mut c_void) -> HResult {
    if ppv.is_null() {
        return E_POINTER;
    }
    *ppv = null_mut();
    E_FAIL
}

unsafe extern "system" fn cb_qi(this: *mut c_void, riid: *const Guid, ppv: *mut *mut c_void) -> HResult {
    tap_qi(desde_cb(this) as *mut c_void, riid, ppv)
}

unsafe extern "system" fn cb_add_ref(this: *mut c_void) -> u32 {
    tap_add_ref(desde_cb(this) as *mut c_void)
}

unsafe extern "system" fn cb_release(this: *mut c_void) -> u32 {
    tap_release(desde_cb(this) as *mut c_void)
}

unsafe extern "system" fn cb_on_change(
    this: *mut c_void,
    _: ParentChildRelation,
    element: VisualElement,
    mutation: i32,
) -> HResult {
    catch_unwind(|| {
        let t = &*desde_cb(this);
        if t.cancelado.load(Ordering::Acquire) {
            return S_OK;
        }
        // 1 = Remove: retiramos cualquier handle destruido para evitar operar sobre objetos obsoletos.
        if mutation == 1 {
            if let Ok(mut o) = t.objetivos.lock() {
                o.retain(|(_, h)| *h != element.handle);
            }
            return S_OK;
        }
        if mutation != 0 {
            return S_OK;
        }
        let name = bstr_a_string(element.name);
        if matches!(
            name.as_str(),
            "AcrylicBorder" | "AcrylicOverlay" | "RootGrid" | "AppBorder" | "LayerBorder" | "TaskbarSearchBackground"
        ) {
            let listo = if let Ok(mut o) = t.objetivos.lock() {
                if !o.iter().any(|(n, _)| *n == name) {
                    o.push((name.clone(), element.handle));
                }
                objetivos_completos(&o)
            } else {
                false
            };
            if listo {
                despertar(t);
            }
        }
        if t.con_log.load(Ordering::Acquire) && t.lineas.load(Ordering::Acquire) < MAX_LINEAS {
            let tipo = bstr_a_string(element.tipo);
            if !tipo.is_empty() || !name.is_empty() {
                let clave = if name.is_empty() { tipo } else { format!("{tipo}#{name}") };
                if let Ok(mut g) = t.buffer.lock() {
                    if g.0.insert(clave.clone()) && t.lineas.fetch_add(1, Ordering::AcqRel) < MAX_LINEAS {
                        g.1.push(format!("  XAML: {clave} (hijos={})", element.num_children));
                    }
                }
            }
        }
        S_OK
    })
    .unwrap_or(S_OK)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parsea_ordenes_y_acota_rangos() {
        let o = parsear_orden("estilo:0.78:0.28:20:54+log");
        assert_eq!(o.accion, Accion::Estilo);
        assert_eq!((o.op_borde.as_str(), o.op_velo.as_str(), o.radio.as_str(), o.margen_top, o.con_log), ("0.78", "0.28", "20", 54, true));

        let r = parsear_orden("restaurar");
        assert_eq!((r.accion, r.con_log), (Accion::Restaurar, false));

        let ext = parsear_orden("estilo:9.9:-5:999:500");
        assert_eq!((ext.op_borde.as_str(), ext.op_velo.as_str(), ext.radio.as_str(), ext.margen_top), ("1.00", "0.05", "32", 140));

        let nan = parsear_orden("estilo:NaN:inf:-10:-20");
        assert_eq!((nan.op_borde.as_str(), nan.op_velo.as_str(), nan.radio.as_str(), nan.margen_top), ("0.78", "0.28", "20", 0));
    }
}
