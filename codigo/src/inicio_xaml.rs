//! Estilo reversible del Menu Inicio (`StartMenuExperienceHost.exe`) y Busqueda (`SearchHost.exe`)
//! mediante nuestra DLL XAML TAP (`ascua_tap.dll`) y `Windows.UI.Xaml.dll!InitializeXamlDiagnosticsEx`.
//! Nunca toca `explorer.exe` ni `WinUIVisualDiagConnection1`. 0 % CPU en reposo y 100 % reversible.

use crate::com::Guid;
use crate::win::*;
use std::ffi::c_void;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};

const DLL_NOMBRE: &str = "ascua_tap.dll";
// Debe coincidir exactamente con CLSID_ASCUA_TAP en tap/src/com.rs.
const CLSID_ASCUA_TAP: Guid = Guid(0x7A4C_91E2, 0x5B3D, 0x4F81, [0x92, 0xA6, 0x1E, 0x84, 0xC3, 0x50, 0xD7, 0x2B]);
const SIN_CONSOLA: u32 = 0x0800_0000;
const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;
const MAX_FALLOS_POR_PID: u8 = 2;

type FnInitXaml = unsafe extern "system" fn(*const u16, u32, *const u16, *const u16, Guid, *const u16) -> i32;

/// Parametros visuales aplicados a Menu Inicio y Busqueda (en DIPs / 96 DPI).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct PerfilInicio {
    pub op_borde: f32,
    pub op_velo: f32,
    pub radio: u8,
    /// Margen superior en DIPs para SearchHost.exe cuando la barra de tareas esta arriba (0 = ClearProperty).
    pub margen_top: i32,
}

impl PerfilInicio {
    pub fn desde(traslucida: u8, barra_arriba: bool, alto_barra_dip: i32) -> Self {
        let (op_borde, op_velo) = match traslucida {
            0 => (0.86, 0.42),
            1 => (0.82, 0.34),
            2 => (0.78, 0.28),
            _ => (0.70, 0.20),
        };
        let margen_top = if barra_arriba { alto_barra_dip.clamp(36, 120) + 6 } else { 0 };
        Self { op_borde, op_velo, radio: 20, margen_top }
    }

    pub fn comando(self) -> String {
        format!("estilo:{:.2}:{:.2}:{}:{}", self.op_borde, self.op_velo, self.radio, self.margen_top)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Peticion {
    AplicarTodos(PerfilInicio),
    AplicarFaltantes(PerfilInicio),
    Restaurar,
}

#[derive(Default)]
struct FallosHost {
    pid_inicio: u32,
    n_inicio: u8,
    pid_busqueda: u32,
    n_busqueda: u8,
}

static ACTIVO: AtomicBool = AtomicBool::new(false);
static CERRANDO: AtomicBool = AtomicBool::new(false);
static PID_INICIO: AtomicU32 = AtomicU32::new(0);
static PID_BUSQUEDA: AtomicU32 = AtomicU32::new(0);
static FALLOS: Mutex<FallosHost> = Mutex::new(FallosHost { pid_inicio: 0, n_inicio: 0, pid_busqueda: 0, n_busqueda: 0 });
static DLL_LISTA: OnceLock<Option<PathBuf>> = OnceLock::new();
static INIT_XAML: OnceLock<Option<FnInitXaml>> = OnceLock::new();
static LOCK_COM: Mutex<()> = Mutex::new(());
static PENDIENTE: Mutex<Option<Peticion>> = Mutex::new(None);
static HILO_EN_MARCHA: AtomicBool = AtomicBool::new(false);

/// true si durante esta sesion se intento o aplico estilo XAML al menos una vez.
pub fn estuvo_activo() -> bool {
    ACTIVO.load(Ordering::Acquire)
}

/// Ruta absoluta de `icacls.exe` dentro de `System32` (sin depender de PATH).
fn ruta_icacls() -> PathBuf {
    let mut b = [0u16; 260];
    let r = unsafe { SHGetFolderPathW(std::ptr::null_mut(), 0x25, std::ptr::null_mut(), 0, b.as_mut_ptr()) };
    if r == 0 {
        let len = b.iter().position(|&c| c == 0).unwrap_or(b.len());
        let p = PathBuf::from(String::from_utf16_lossy(&b[..len]));
        if p.is_absolute() {
            return p.join("icacls.exe");
        }
    }
    PathBuf::from("C:\\Windows\\System32\\icacls.exe")
}

/// Resuelve `Windows.UI.Xaml.dll!InitializeXamlDiagnosticsEx` una sola vez desde System32 (0 fugas de modulo).
fn resolver_init_xaml() -> Option<FnInitXaml> {
    *INIT_XAML.get_or_init(|| unsafe {
        let h = LoadLibraryExW(w("Windows.UI.Xaml.dll").as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        if h.is_null() {
            return None;
        }
        let ptr = GetProcAddress(h, b"InitializeXamlDiagnosticsEx\0".as_ptr());
        if ptr.is_null() {
            return None;
        }
        Some(std::mem::transmute::<*mut c_void, FnInitXaml>(ptr))
    })
}

/// Ruta de la copia ejecutable de `ascua_tap.dll` en `%LOCALAPPDATA%\Ascua\tap\` (o `%TEMP%\AscuaTap\`)
/// con permiso `(RX)` para AppContainer (`*S-1-15-2-1`), sin bloquear nunca la DLL instalada.
fn dll_preparada() -> Option<&'static Path> {
    DLL_LISTA
        .get_or_init(|| {
            let origen = std::env::current_exe().ok()?.parent()?.join(DLL_NOMBRE);
            if !origen.is_file() {
                return None;
            }
            let base = std::env::var_os("LOCALAPPDATA")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .map(|p| p.join("Ascua").join("tap"))
                .unwrap_or_else(|| std::env::temp_dir().join("AscuaTap"));
            let _ = std::fs::create_dir_all(&base);

            let ver = env!("CARGO_PKG_VERSION");
            let nombre_actual = format!("ascua_tap_{ver}.dll");
            let dest = base.join(&nombre_actual);

            // Limpieza silenciosa de versiones viejas ya desbloqueadas.
            if let Ok(rd) = std::fs::read_dir(&base) {
                for ent in rd.flatten() {
                    let n = ent.file_name();
                    let s = n.to_string_lossy();
                    if s.starts_with("ascua_tap_") && !s.starts_with(&nombre_actual) {
                        let _ = std::fs::remove_file(ent.path());
                    }
                }
            }

            let icacls = ruta_icacls();
            let _ = Command::new(&icacls)
                .args([base.to_string_lossy().as_ref(), "/grant", "*S-1-15-2-1:(OI)(CI)(RX)"])
                .creation_flags(SIN_CONSOLA)
                .output();

            let igual = dest
                .metadata()
                .ok()
                .zip(origen.metadata().ok())
                .is_some_and(|(a, b)| a.len() == b.len() && a.modified().ok() >= b.modified().ok());
            if !igual {
                if std::fs::copy(&origen, &dest).is_err() {
                    let alt = base.join(format!("ascua_tap_{ver}_{}.dll", std::process::id()));
                    std::fs::copy(&origen, &alt).ok()?;
                    let _ = Command::new(&icacls)
                        .args([alt.to_string_lossy().as_ref(), "/grant", "*S-1-15-2-1:(RX)"])
                        .creation_flags(SIN_CONSOLA)
                        .output();
                    return Some(alt);
                }
            }
            let _ = Command::new(&icacls)
                .args([dest.to_string_lossy().as_ref(), "/grant", "*S-1-15-2-1:(RX)"])
                .creation_flags(SIN_CONSOLA)
                .output();
            Some(dest)
        })
        .as_deref()
}

/// Busca los PIDs actuales de `StartMenuExperienceHost.exe` y `SearchHost.exe`.
fn buscar_pids() -> (Option<u32>, Option<u32>) {
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap.is_null() || snap as isize == -1 {
            return (None, None);
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let (mut sp, mut sh) = (None, None);
        if Process32FirstW(snap, &mut entry) != 0 {
            loop {
                let len = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
                let nombre = String::from_utf16_lossy(&entry.szExeFile[..len]);
                if sp.is_none() && nombre.eq_ignore_ascii_case("StartMenuExperienceHost.exe") {
                    sp = Some(entry.th32ProcessID);
                } else if sh.is_none() && nombre.eq_ignore_ascii_case("SearchHost.exe") {
                    sh = Some(entry.th32ProcessID);
                }
                if sp.is_some() && sh.is_some() {
                    break;
                }
                if Process32NextW(snap, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
        (sp, sh)
    }
}

fn enviar_orden(dll: &Path, pid: u32, orden: &str) -> bool {
    let Some(init) = resolver_init_xaml() else { return false };
    let cmd = PathBuf::from(format!("{}.cmd", dll.display()));
    // Mantenemos el .cmd escrito (se sobrescribe en cada orden) para que ningun host lento caiga en modo leer.
    if std::fs::write(&cmd, orden).is_err() {
        return false;
    }
    unsafe {
        let dll_w = w(&dll.to_string_lossy());
        for i in 1..=8u32 {
            let ep_w = w(&format!("VisualDiagConnection{i}"));
            let hr = init(ep_w.as_ptr(), pid, std::ptr::null(), dll_w.as_ptr(), CLSID_ASCUA_TAP, std::ptr::null());
            if hr >= 0 {
                return true;
            }
        }
        false
    }
}

fn ejecutar_con_guardia(p: Peticion) {
    if !matches!(p, Peticion::Restaurar) && CERRANDO.load(Ordering::Acquire) {
        return;
    }
    let Some(dll) = dll_preparada() else { return };
    let (sp, sh) = buscar_pids();
    let orden = match p {
        Peticion::AplicarTodos(perfil) | Peticion::AplicarFaltantes(perfil) => perfil.comando(),
        Peticion::Restaurar => "restaurar".into(),
    };
    let solo_faltantes = matches!(p, Peticion::AplicarFaltantes(_));
    let es_aplicar = !matches!(p, Peticion::Restaurar);
    if es_aplicar {
        // Marcamos activo antes del primer envio para que WM_CLOSE siempre restaure si llega en paralelo.
        ACTIVO.store(true, Ordering::Release);
    }

    if let Some(pid) = sp {
        let agotado = solo_faltantes
            && FALLOS.lock().ok().is_some_and(|f| f.pid_inicio == pid && f.n_inicio >= MAX_FALLOS_POR_PID);
        let necesita = !agotado && (!solo_faltantes || PID_INICIO.load(Ordering::Acquire) != pid);
        if necesita {
            if enviar_orden(dll, pid, &orden) {
                PID_INICIO.store(if es_aplicar { pid } else { 0 }, Ordering::Release);
                if let Ok(mut f) = FALLOS.lock() {
                    if f.pid_inicio == pid {
                        f.n_inicio = 0;
                    }
                }
            } else if es_aplicar {
                if let Ok(mut f) = FALLOS.lock() {
                    if f.pid_inicio == pid {
                        f.n_inicio = f.n_inicio.saturating_add(1);
                    } else {
                        (f.pid_inicio, f.n_inicio) = (pid, 1);
                    }
                }
            }
        }
    }
    if let Some(pid) = sh {
        let agotado = solo_faltantes
            && FALLOS.lock().ok().is_some_and(|f| f.pid_busqueda == pid && f.n_busqueda >= MAX_FALLOS_POR_PID);
        let necesita = !agotado && (!solo_faltantes || PID_BUSQUEDA.load(Ordering::Acquire) != pid);
        if necesita {
            if enviar_orden(dll, pid, &orden) {
                PID_BUSQUEDA.store(if es_aplicar { pid } else { 0 }, Ordering::Release);
                if let Ok(mut f) = FALLOS.lock() {
                    if f.pid_busqueda == pid {
                        f.n_busqueda = 0;
                    }
                }
            } else if es_aplicar {
                if let Ok(mut f) = FALLOS.lock() {
                    if f.pid_busqueda == pid {
                        f.n_busqueda = f.n_busqueda.saturating_add(1);
                    } else {
                        (f.pid_busqueda, f.n_busqueda) = (pid, 1);
                    }
                }
            }
        }
    }
    if !es_aplicar {
        ACTIVO.store(false, Ordering::Release);
    }
}

fn ejecutar(p: Peticion) {
    let Ok(_g) = LOCK_COM.lock() else { return };
    ejecutar_con_guardia(p);
}

fn encolar(p: Peticion) {
    if !matches!(p, Peticion::Restaurar) && CERRANDO.load(Ordering::Acquire) {
        return;
    }
    if let Ok(mut slot) = PENDIENTE.lock() {
        *slot = match (*slot, p) {
            (Some(Peticion::AplicarTodos(_)), Peticion::AplicarFaltantes(perfil)) => Some(Peticion::AplicarTodos(perfil)),
            (_, nueva) => Some(nueva),
        };
    }
    if HILO_EN_MARCHA.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire).is_ok() {
        let spawned = std::thread::Builder::new().name("ascua-tap".into()).spawn(|| {
            loop {
                let sig = PENDIENTE.lock().ok().and_then(|mut s| s.take());
                match sig {
                    Some(p) => ejecutar(p),
                    None => {
                        HILO_EN_MARCHA.store(false, Ordering::Release);
                        let hay = PENDIENTE.lock().ok().is_some_and(|s| s.is_some());
                        if !hay || HILO_EN_MARCHA.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire).is_err() {
                            break;
                        }
                    }
                }
            }
        });
        if spawned.is_err() {
            HILO_EN_MARCHA.store(false, Ordering::Release);
        }
    }
}

/// Aplica el estilo de Menu Inicio y Busqueda sin bloquear la interfaz de Ascua.
pub fn aplicar_async(perfil: PerfilInicio) {
    if let Ok(mut f) = FALLOS.lock() {
        *f = FallosHost::default();
    }
    encolar(Peticion::AplicarTodos(perfil));
}

/// Restaura Menu Inicio y Busqueda sin bloquear la interfaz de Ascua.
pub fn restaurar_async() {
    encolar(Peticion::Restaurar);
}

/// Restaura de forma sincrona al cerrar Ascua (`WM_CLOSE` y `guardia::vigilar`).
/// Bloquea cualquier aplicacion tardia mediante `CERRANDO`.
pub fn restaurar_sync() {
    CERRANDO.store(true, Ordering::Release);
    if let Ok(mut slot) = PENDIENTE.lock() {
        *slot = None;
    }
    ejecutar(Peticion::Restaurar);
}

/// Restauracion segura desde `panic::set_hook`: usa `try_lock` para evitar auto-deadlock si el panico ocurrio en `ascua-tap`.
pub fn restaurar_en_panico() {
    CERRANDO.store(true, Ordering::Release);
    if let Ok(_g) = LOCK_COM.try_lock() {
        ejecutar_con_guardia(Peticion::Restaurar);
    }
}

/// Si Windows reinicio `StartMenuExperienceHost.exe` o `SearchHost.exe`, reaplica solo en el host que cambio.
/// Toda la comprobacion corre en el hilo `ascua-tap` para no bloquear nunca el hilo principal de UI.
pub fn sincronizar_si_reinicio(perfil: PerfilInicio) {
    if CERRANDO.load(Ordering::Acquire) {
        return;
    }
    if DLL_LISTA.get().is_some_and(|o| o.is_none()) {
        return;
    }
    encolar(Peticion::AplicarFaltantes(perfil));
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn perfil_inicio_calcula_margen_y_comando() {
        let arriba = PerfilInicio::desde(2, true, 48);
        assert_eq!(arriba.comando(), "estilo:0.78:0.28:20:54");

        let abajo = PerfilInicio::desde(0, false, 48);
        assert_eq!(abajo.comando(), "estilo:0.86:0.42:20:0");

        let extremo = PerfilInicio::desde(9, true, 500);
        assert_eq!(extremo.comando(), "estilo:0.70:0.20:20:126");
    }
}
