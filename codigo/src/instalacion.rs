//! Instalar, actualizar y quitar Ascua. Lo usa `bin/instalar.rs`, que es a la vez instalador y desinstalador.
//! La ventana corre sin permisos; solo la copia lanzada con `--aplicar` o `--retirar` es de administrador, y vuelve a
//! comprobar todo lo que recibe. Las carpetas salen de Windows, nunca de variables de entorno, que cualquiera puede cambiar.

use crate::com::*;
use crate::idioma::t;
use crate::win::*;
use std::ffi::c_void;
use std::path::{Component, Path, PathBuf};
use std::ptr::{null, null_mut};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const DESINSTALADOR: &str = "desinstalar.exe";
/// Lo que lleva dentro el instalador (recurso 1, 2, ...). El desinstalador es el mismo programa sin nada dentro.
pub const ARCHIVOS: [&str; 7] = ["ascua.exe", "ascua-placa.exe", "ascua_tap.dll", DESINSTALADOR, "LEEME.txt", "LICENCIA.txt", "LICENCIAS-DE-TERCEROS.txt"];
/// Archivos de versiones anteriores que ya no se usan.
const VIEJOS: [&str; 1] = ["desinstalar.ps1"];
const TAREA: &str = "Ascua sensores";
const CLAVE: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Ascua";
const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const HKLM: usize = 0x8000_0002;
const HKCU: usize = 0x8000_0001;
const SIN_CONSOLA: u32 = 0x0800_0000;

/// Por que no se pudo. El numero es el codigo de salida del proceso de administrador.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fallo {
    Otro = 10,
    Carpeta = 11,
    Espacio = 12,
    EnUso = 13,
    Escritura = 14,
    Permiso = 15,
    Registro = 16,
    Tarea = 17,
}

impl Fallo {
    pub const TODOS: [Fallo; 8] = [Fallo::Otro, Fallo::Carpeta, Fallo::Espacio, Fallo::EnUso, Fallo::Escritura, Fallo::Permiso, Fallo::Registro, Fallo::Tarea];

    pub fn de(codigo: u32) -> Option<Fallo> {
        if codigo == 0 {
            return None;
        }
        Some(Self::TODOS.into_iter().find(|f| *f as u32 == codigo).unwrap_or(Fallo::Otro))
    }

    pub fn texto(self) -> &'static str {
        match self {
            Fallo::Otro => "Algo falló en Windows. Inténtalo otra vez.",
            Fallo::Carpeta => "Elige Archivos de programa o un disco, como D:",
            Fallo::Espacio => "No hay espacio suficiente en esa unidad.",
            Fallo::EnUso => "Ascua sigue abierta. Ciérrala y prueba otra vez.",
            Fallo::Escritura => "No se pudieron guardar los archivos.",
            Fallo::Permiso => "Falta el permiso de administrador.",
            Fallo::Registro => "Windows no dejó registrar la aplicación.",
            Fallo::Tarea => "No se pudo quitar el lector de temperatura.",
        }
    }
}

// --- Datos del equipo ---

fn hasta_cero(b: &[u16]) -> String {
    String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())])
}

/// Carpeta conocida de Windows (CSIDL).
fn conocida(id: i32) -> Option<PathBuf> {
    let mut b = [0u16; 260];
    let r = unsafe { SHGetFolderPathW(null_mut(), id, null_mut(), 0, b.as_mut_ptr()) };
    let p = PathBuf::from(hasta_cero(&b));
    (r == 0 && p.is_absolute()).then_some(p)
}
pub fn programas() -> Option<PathBuf> {
    conocida(0x26)
}
fn sistema(exe: &str) -> PathBuf {
    conocida(0x25).unwrap_or_else(|| PathBuf::from("C:\\Windows\\System32")).join(exe)
}
fn menu_inicio() -> Option<PathBuf> {
    Some(conocida(0x17)?.join("Ascua.lnk"))
}
fn escritorio() -> Option<PathBuf> {
    Some(conocida(0x10)?.join("Ascua.lnk"))
}

fn leer_texto(raiz: usize, sub: &str, valor: &str) -> Option<String> {
    let mut b = [0u16; 600];
    let mut tam = std::mem::size_of_val(&b) as u32;
    let r = unsafe { RegGetValueW(raiz, w(sub).as_ptr(), w(valor).as_ptr(), 2, null_mut(), b.as_mut_ptr() as *mut c_void, &mut tam) };
    (r == 0).then(|| hasta_cero(&b))
}

fn poner_texto(sub: &str, valor: &str, t: &str) -> bool {
    let v = w(t);
    unsafe { RegSetKeyValueW(HKLM, w(sub).as_ptr(), w(valor).as_ptr(), 1, v.as_ptr() as *const c_void, (v.len() * 2) as u32) == 0 }
}

fn poner_numero(sub: &str, valor: &str, n: u32) -> bool {
    unsafe { RegSetKeyValueW(HKLM, w(sub).as_ptr(), w(valor).as_ptr(), 4, &n as *const u32 as *const c_void, 4) == 0 }
}

/// Compilacion de Windows (22000 en adelante es Windows 11).
pub fn compilacion() -> u32 {
    leer_texto(HKLM, "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion", "CurrentBuildNumber").and_then(|v| v.parse().ok()).unwrap_or(0)
}

/// Carpeta y version de la Ascua que ya esta instalada, si de verdad sigue ahi.
pub fn instalada() -> Option<(PathBuf, String)> {
    let dir = PathBuf::from(leer_texto(HKLM, CLAVE, "InstallLocation")?);
    (dir.is_absolute() && dir.join("ascua.exe").is_file()).then(|| (dir, leer_texto(HKLM, CLAVE, "DisplayVersion").unwrap_or_default()))
}

pub fn version(t: &str) -> [u32; 3] {
    let mut p = t.split('.').map(|n| n.parse().unwrap_or(0));
    std::array::from_fn(|_| p.next().unwrap_or(0))
}

pub fn libres(carpeta: &Path) -> Option<u64> {
    let raiz = raiz(carpeta)?;
    let mut n = 0u64;
    (unsafe { GetDiskFreeSpaceExW(w(&raiz).as_ptr(), &mut n, null_mut(), null_mut()) } != 0).then_some(n)
}

fn raiz(p: &Path) -> Option<String> {
    let t = p.to_str()?;
    let b = t.as_bytes();
    (b.len() >= 3 && b[0].is_ascii_alphabetic() && &b[1..3] == b":\\").then(|| t[..3].to_string())
}

// --- Carpeta de destino ---

/// Carpeta final para lo que se eligio: la propia si ya se llama Ascua; si no, una Ascua dentro.
pub fn destino_en(elegida: &Path) -> PathBuf {
    if elegida.file_name().is_some_and(|n| n.eq_ignore_ascii_case("Ascua")) { elegida.to_path_buf() } else { elegida.join("Ascua") }
}

/// Ruta local completa que acaba en Ascua, sin saltos ni caracteres raros, y fuera de Windows.
fn forma_valida(p: &Path, windows: &Path) -> bool {
    let Some(t) = p.to_str() else { return false };
    let limpia = |s: &str| !s.is_empty() && !s.ends_with(['.', ' ']) && !s.contains(|c: char| c.is_control() || "<>:\"/|?*%".contains(c));
    raiz(p).is_some()
        && t.len() < 200
        && t[3..].split('\\').all(limpia)
        && p.components().skip(2).all(|c| matches!(c, Component::Normal(_)))
        && p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("Ascua"))
        && !dentro(p, windows)
}

/// `p` esta dentro de `base` (sin distinguir mayusculas, por carpetas completas).
fn dentro(p: &Path, base: &Path) -> bool {
    let c = |p: &Path| p.components().map(|c| c.as_os_str().to_ascii_lowercase()).collect::<Vec<_>>();
    c(p).starts_with(&c(base))
}

pub fn protegida(p: &Path) -> bool {
    programas().is_some_and(|b| dentro(p, &b))
}

/// Dentro de Archivos de programa o justo en la raiz de un disco. En otra carpeta, quien pueda renombrar la de arriba podria
/// poner una Ascua falsa en su lugar y esperar a que un administrador la abra o la desinstale.
fn lugar_seguro(p: &Path) -> bool {
    protegida(p) || p.parent().is_some_and(|d| d.parent().is_none())
}

/// Disco fijo que guarda permisos por carpeta (NTFS si; FAT y exFAT no).
fn disco_con_permisos(p: &Path) -> bool {
    raiz(p).is_some_and(|r| unsafe {
        let (r, mut marcas) = (w(&r), 0u32);
        GetDriveTypeW(r.as_ptr()) == 3 && GetVolumeInformationW(r.as_ptr(), null_mut(), 0, null_mut(), null_mut(), &mut marcas, null_mut(), 0) != 0 && marcas & 8 != 0
    })
}

/// Se puede instalar ahi: forma correcta, lugar que solo cambia un administrador y carpeta libre.
pub fn sirve(p: &Path) -> bool {
    let windows = conocida(0x24).unwrap_or_else(|| PathBuf::from("C:\\Windows"));
    forma_valida(p, &windows) && lugar_seguro(p) && disco_con_permisos(p) && libre(p)
}

/// Carpeta nueva, vacia o con la Ascua ya instalada.
fn libre(p: &Path) -> bool {
    match std::fs::symlink_metadata(p) {
        Err(_) => true,
        Ok(m) if !m.is_dir() || m.file_type().is_symlink() => false,
        Ok(_) => instalada().is_some_and(|(d, _)| dentro(&d, p)) || std::fs::read_dir(p).is_ok_and(|mut d| d.next().is_none()),
    }
}

/// Crea la carpeta. Fuera de Archivos de programa se le ponen los mismos permisos que alli: todos leen y ejecutan, solo un
/// administrador escribe. Si no, otro programa podria cambiar el desinstalador y esperar a que alguien le de permiso.
fn crear_carpeta(p: &Path) -> Result<(), Fallo> {
    if instalada().is_some_and(|(d, _)| dentro(&d, p)) {
        return Ok(());
    }
    if protegida(p) {
        return std::fs::create_dir_all(p).map_err(|_| Fallo::Escritura);
    }
    if p.exists() {
        std::fs::remove_dir(p).map_err(|_| Fallo::Carpeta)?; // vacia: se rehace con sus permisos
    }
    unsafe {
        let mut sd: *mut c_void = null_mut();
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(w("O:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)").as_ptr(), 1, &mut sd, null_mut()) == 0 {
            return Err(Fallo::Otro);
        }
        let sa = SECURITY_ATTRIBUTES { nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: sd, bInheritHandle: 0 };
        let bien = CreateDirectoryW(w(&p.to_string_lossy()).as_ptr(), &sa) != 0;
        LocalFree(sd);
        if bien { Ok(()) } else { Err(Fallo::Escritura) }
    }
}

// --- Contenido ---

/// Archivo `i` guardado dentro de este ejecutable.
pub fn contenido(i: usize) -> Option<&'static [u8]> {
    unsafe {
        let r = FindResourceW(null_mut(), i + 1, 10); // RT_RCDATA
        if r.is_null() {
            return None;
        }
        let p = LockResource(LoadResource(null_mut(), r)) as *const u8;
        let n = SizeofResource(null_mut(), r) as usize;
        (!p.is_null() && n > 0).then(|| std::slice::from_raw_parts(p, n))
    }
}

pub fn es_instalador() -> bool {
    (0..ARCHIVOS.len()).all(|i| contenido(i).is_some())
}

pub fn peso() -> u64 {
    (0..ARCHIVOS.len()).filter_map(contenido).map(|b| b.len() as u64).sum()
}

fn con(p: &Path, sufijo: &str) -> PathBuf {
    let mut n = p.as_os_str().to_owned();
    n.push(sufijo);
    PathBuf::from(n)
}

/// Cambio de archivos que se puede deshacer: los nuevos se escriben enteros al lado y los viejos esperan apartados.
pub struct Cambio {
    hechos: Vec<PathBuf>,
}

impl Cambio {
    pub fn aplicar(dir: &Path, archivos: &[(&str, &[u8])], mut avance: impl FnMut(usize)) -> Result<Cambio, Fallo> {
        use std::io::Write;
        let mut c = Cambio { hechos: Vec::new() };
        let escribir = |ruta: &Path, b: &[u8]| -> std::io::Result<()> {
            let mut f = std::fs::File::create(ruta)?;
            f.write_all(b)?;
            f.sync_all()
        };
        for (i, (n, b)) in archivos.iter().enumerate() {
            if escribir(&con(&dir.join(n), ".nuevo"), b).is_err() {
                archivos.iter().for_each(|(n, _)| _ = std::fs::remove_file(con(&dir.join(n), ".nuevo")));
                return Err(Fallo::Escritura);
            }
            avance(i + 1);
        }
        for (n, _) in archivos {
            let (ruta, viejo) = (dir.join(n), con(&dir.join(n), ".anterior"));
            _ = std::fs::remove_file(&viejo);
            let habia = ruta.exists();
            let movido = !habia || std::fs::rename(&ruta, &viejo).is_ok();
            if movido {
                c.hechos.push(ruta.clone());
            }
            if !movido || std::fs::rename(con(&ruta, ".nuevo"), &ruta).is_err() {
                c.deshacer();
                archivos.iter().for_each(|(n, _)| _ = std::fs::remove_file(con(&dir.join(n), ".nuevo")));
                return Err(Fallo::EnUso);
            }
        }
        Ok(c)
    }

    pub fn deshacer(&mut self) {
        for ruta in self.hechos.drain(..).rev() {
            _ = std::fs::remove_file(&ruta);
            _ = std::fs::rename(con(&ruta, ".anterior"), &ruta);
        }
    }

    pub fn confirmar(self) {
        for ruta in &self.hechos {
            _ = std::fs::remove_file(con(ruta, ".anterior"));
        }
    }
}

// --- Accesos directos ---

const CLSID_ENLACE: Guid = Guid(0x0002_1401, 0, 0, [0xC0, 0, 0, 0, 0, 0, 0, 0x46]);
const IID_ENLACE: Guid = Guid(0x0002_14F9, 0, 0, [0xC0, 0, 0, 0, 0, 0, 0, 0x46]);
const IID_ARCHIVO: Guid = Guid(0x0000_010B, 0, 0, [0xC0, 0, 0, 0, 0, 0, 0, 0x46]);
type PonerTexto = unsafe extern "system" fn(Obj, *const u16) -> i32;

pub fn crear_acceso(lnk: &Path, exe: &Path) -> bool {
    unsafe {
        let Some(e) = crear(&CLSID_ENLACE, &IID_ENLACE, 1) else { return false };
        let poner = |i: usize, t: &str| std::mem::transmute::<*const c_void, PonerTexto>(metodo(e.0, i))(e.0, w(t).as_ptr()) >= 0;
        let carpeta = exe.parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        if !poner(20, &exe.to_string_lossy()) || !poner(9, &carpeta) || !poner(7, t("Monitor y personalización de Windows")) {
            return false;
        }
        let Some(a) = como(&e, &IID_ARCHIVO) else { return false };
        let guardar: unsafe extern "system" fn(Obj, *const u16, BOOL) -> i32 = std::mem::transmute(metodo(a.0, 6));
        guardar(a.0, w(&lnk.to_string_lossy()).as_ptr(), 1) >= 0
    }
}

/// Programa que abre un acceso directo.
pub fn destino_acceso(lnk: &Path) -> Option<PathBuf> {
    unsafe {
        let e = crear(&CLSID_ENLACE, &IID_ENLACE, 1)?;
        let a = como(&e, &IID_ARCHIVO)?;
        let abrir: unsafe extern "system" fn(Obj, *const u16, u32) -> i32 = std::mem::transmute(metodo(a.0, 5));
        let leer: unsafe extern "system" fn(Obj, *mut u16, i32, *mut c_void, u32) -> i32 = std::mem::transmute(metodo(e.0, 3));
        let mut b = [0u16; 600];
        (abrir(a.0, w(&lnk.to_string_lossy()).as_ptr(), 0) >= 0 && leer(e.0, b.as_mut_ptr(), 600, null_mut(), 4) >= 0).then(|| PathBuf::from(hasta_cero(&b)))
    }
}

pub fn acceso_escritorio(exe: &Path) -> bool {
    escritorio().is_some_and(|l| crear_acceso(&l, exe))
}

/// Dialogo de Windows para elegir carpeta.
pub fn elegir_carpeta(padre: HWND) -> Option<PathBuf> {
    const CLASE: Guid = Guid(0xDC1C_5A9C, 0xE88A, 0x4DDE, [0xA5, 0xA1, 0x60, 0xF8, 0x2A, 0x20, 0xAE, 0xF7]);
    const DIALOGO: Guid = Guid(0xD57C_7288, 0xD4AD, 0x4768, [0xBE, 0x02, 0x9D, 0x96, 0x95, 0x32, 0xD9, 0x60]);
    unsafe {
        let d = crear(&CLASE, &DIALOGO, 1)?;
        let opciones: unsafe extern "system" fn(Obj, u32) -> i32 = std::mem::transmute(metodo(d.0, 9));
        opciones(d.0, 0x20 | 0x40 | 0x8); // carpetas, del sistema de archivos, sin cambiar la carpeta actual
        let titulo: PonerTexto = std::mem::transmute(metodo(d.0, 17));
        titulo(d.0, w(t("Dónde instalar Ascua")).as_ptr());
        let mostrar: unsafe extern "system" fn(Obj, HWND) -> i32 = std::mem::transmute(metodo(d.0, 3));
        if mostrar(d.0, padre) < 0 {
            return None;
        }
        let mut p: Obj = null_mut();
        let resultado: unsafe extern "system" fn(Obj, *mut Obj) -> i32 = std::mem::transmute(metodo(d.0, 20));
        let item = obj(resultado(d.0, &mut p), p)?;
        let mut t: *mut u16 = null_mut();
        let nombre: unsafe extern "system" fn(Obj, u32, *mut *mut u16) -> i32 = std::mem::transmute(metodo(item.0, 5));
        if nombre(item.0, 0x8005_8000, &mut t) < 0 || t.is_null() {
            return None;
        }
        let n = (0..32768).take_while(|i| *t.add(*i) != 0).count();
        let ruta = String::from_utf16_lossy(std::slice::from_raw_parts(t, n));
        CoTaskMemFree(t as *mut c_void);
        Some(PathBuf::from(ruta))
    }
}

// --- Permisos y procesos ---

/// Si este proceso tiene permiso de administrador. Windows exige pedir los 4 bytes exactos: con mas, no responde.
fn elevado() -> Option<bool> {
    unsafe {
        let mut h: HANDLE = null_mut();
        if OpenProcessToken(GetCurrentProcess(), 8, &mut h) == 0 {
            return None;
        }
        let (mut si, mut n) = (0u32, 0u32);
        let bien = GetTokenInformation(h, 20, &mut si as *mut u32 as *mut c_void, 4, &mut n) != 0; // TokenElevation
        CloseHandle(h);
        bien.then_some(si != 0)
    }
}

pub fn administrador() -> bool {
    elevado() == Some(true)
}

fn en_marcha(dir: &Path) -> bool {
    unsafe {
        let s = CreateToolhelp32Snapshot(2, 0);
        if s as isize == -1 {
            return false;
        }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut hay = false;
        let mut sigue = Process32FirstW(s, &mut e) != 0;
        while sigue && !hay {
            let nombre = hasta_cero(&e.szExeFile);
            if ARCHIVOS[..2].iter().any(|n| nombre.eq_ignore_ascii_case(n)) {
                let h = OpenProcess(0x1000, 0, e.th32ProcessID);
                let mut b = [0u16; 600];
                let mut n = 600u32;
                // Sin poder mirar su ruta se da por nuestro: mejor esperar que escribir encima.
                hay = h.is_null() || QueryFullProcessImageNameW(h, 0, b.as_mut_ptr(), &mut n) == 0 || dentro(Path::new(&hasta_cero(&b)), dir);
                if !h.is_null() {
                    CloseHandle(h);
                }
            }
            sigue = Process32NextW(s, &mut e) != 0;
        }
        CloseHandle(s);
        hay
    }
}

fn tareas(args: &[&str]) -> bool {
    use std::os::windows::process::CommandExt;
    use std::process::Stdio;
    std::process::Command::new(sistema("schtasks.exe")).args(args).creation_flags(SIN_CONSOLA).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

pub fn hay_tarea() -> bool {
    tareas(&["/Query", "/TN", TAREA])
}

/// Cierra Ascua como lo haria la persona (asi la barra de Windows recupera su aspecto) y espera a que suelte sus archivos.
fn cerrar_ascua(dir: &Path) -> Result<(), Fallo> {
    if hay_tarea() {
        tareas(&["/End", "/TN", TAREA]);
    }
    for i in 0..60 {
        if !en_marcha(dir) {
            return Ok(());
        }
        if i % 12 == 0 {
            unsafe {
                let h = FindWindowW(w("AscuaVentana").as_ptr(), null());
                if !h.is_null() {
                    PostMessageW(h, WM_CLOSE, 0, 0);
                }
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    Err(Fallo::EnUso)
}

// --- Instalar (administrador) ---

fn registrar(dir: &Path) -> bool {
    let quitar = format!("\"{}\"", dir.join(DESINSTALADOR).display());
    let [a, b, _] = version(VERSION);
    [
        ("DisplayName", "Ascua".to_string()),
        ("Publisher", "Ryu".into()),
        ("DisplayVersion", VERSION.into()),
        ("DisplayIcon", dir.join("ascua.exe").to_string_lossy().into_owned()),
        ("InstallLocation", dir.to_string_lossy().into_owned()),
        ("QuietUninstallString", format!("{quitar} --silencioso")),
        ("UninstallString", quitar),
        ("Comments", t("Monitor y personalización de Windows").into()),
        ("Readme", dir.join("LEEME.txt").to_string_lossy().into_owned()),
    ]
    .iter()
    .all(|(n, v)| poner_texto(CLAVE, n, v))
        && [("NoModify", 1), ("NoRepair", 1), ("VersionMajor", a), ("VersionMinor", b), ("EstimatedSize", (peso() / 1024) as u32)].iter().all(|(n, v)| poner_numero(CLAVE, n, *v))
}

/// Instala o actualiza. `avance` recibe de 0 a 100. Si algo falla, el equipo queda como estaba.
pub fn aplicar(dir: &Path, avance: impl Fn(u32)) -> Result<(), Fallo> {
    if !administrador() {
        return Err(Fallo::Permiso);
    }
    let archivos: Vec<(&str, &[u8])> = ARCHIVOS.iter().enumerate().filter_map(|(i, n)| Some((*n, contenido(i)?))).collect();
    let previa = instalada();
    // Una sola Ascua en el equipo: si ya hay una, se actualiza esa.
    if archivos.len() != ARCHIVOS.len() || !sirve(dir) || previa.as_ref().is_some_and(|(d, _)| !(dentro(d, dir) && dentro(dir, d))) {
        return Err(Fallo::Carpeta);
    }
    if libres(dir).is_some_and(|n| n < peso() * 3) {
        return Err(Fallo::Espacio);
    }
    avance(10);
    cerrar_ascua(dir)?;
    avance(30);
    crear_carpeta(dir)?;
    let mut cambio = Cambio::aplicar(dir, &archivos, |i| avance(30 + 40 * i as u32 / ARCHIVOS.len() as u32)).inspect_err(|_| {
        if previa.is_none() {
            _ = std::fs::remove_dir(dir);
        }
    })?;
    let resto = || {
        if !menu_inicio().is_some_and(|l| crear_acceso(&l, &dir.join("ascua.exe"))) || !registrar(dir) {
            return Err(Fallo::Registro);
        }
        avance(85);
        Ok(())
    };
    if let Err(f) = resto() {
        cambio.deshacer();
        if previa.is_none() {
            desregistrar();
            _ = std::fs::remove_dir(dir);
        } else if let Some((_, v)) = previa {
            poner_texto(CLAVE, "DisplayVersion", &v);
        }
        return Err(f);
    }
    cambio.confirmar();
    VIEJOS.iter().for_each(|n| _ = std::fs::remove_file(dir.join(n)));
    if hay_tarea() {
        tareas(&["/Run", "/TN", TAREA]); // de una version anterior: se respeta, pero ya no se crea
    }
    avance(100);
    Ok(())
}

// --- Quitar (administrador) ---

fn desregistrar() {
    if let Some(l) = menu_inicio() {
        _ = std::fs::remove_file(l);
    }
    unsafe { RegDeleteTreeW(HKLM, w(CLAVE).as_ptr()) };
}

/// Quita solo los archivos de Ascua: si alguien guardo algo mas en la carpeta, se respeta.
pub fn retirar(avance: impl Fn(u32)) -> Result<(), Fallo> {
    if !administrador() {
        return Err(Fallo::Permiso);
    }
    let (dir, _) = instalada().ok_or(Fallo::Carpeta)?;
    avance(10);
    cerrar_ascua(&dir)?;
    avance(50);
    if hay_tarea() && !tareas(&["/Delete", "/F", "/TN", TAREA]) {
        return Err(Fallo::Tarea);
    }
    for n in ARCHIVOS.iter().chain(&VIEJOS).filter(|n| **n != DESINSTALADOR) {
        _ = std::fs::remove_file(dir.join(n));
        if dir.join(n).exists() {
            return Err(Fallo::EnUso);
        }
    }
    avance(80);
    desregistrar();
    apartar(&dir.join(DESINSTALADOR));
    _ = std::fs::remove_dir(&dir);
    avance(100);
    Ok(())
}

/// El desinstalador esta en marcha y Windows no deja borrarlo: se mueve a la carpeta temporal de Windows (en otro disco se
/// queda con otro nombre) y Windows lo borra al reiniciar. El nombre es unico para no tocar una instalacion posterior.
fn apartar(exe: &Path) {
    let nombre = format!("ascua-retirada-{}.tmp", std::process::id());
    let temporal = conocida(0x24).unwrap_or_else(|| PathBuf::from("C:\\Windows")).join("Temp").join(&nombre);
    let aqui = exe.with_file_name(&nombre);
    let queda = if std::fs::rename(exe, &temporal).is_ok() { temporal } else if std::fs::rename(exe, &aqui).is_ok() { aqui } else { return };
    if std::fs::remove_file(&queda).is_err() {
        unsafe { MoveFileExW(w(&queda.to_string_lossy()).as_ptr(), null(), 4) }; // MOVEFILE_DELAY_UNTIL_REBOOT
    }
}

/// Lo que es de la persona y no del equipo: arranque, acceso del escritorio y, si lo pidio, sus ajustes. Sin permisos.
pub fn retirar_de_la_persona(dir: &Path, ajustes: bool) {
    let exe = dir.join("ascua.exe");
    let exe_txt = exe.to_string_lossy();
    if leer_texto(HKCU, RUN, "Ascua").is_some_and(|o| o.trim().trim_matches('"').eq_ignore_ascii_case(&exe_txt)) {
        unsafe { RegDeleteKeyValueW(HKCU, w(RUN).as_ptr(), w("Ascua").as_ptr()) };
    }
    if let Some(l) = escritorio().filter(|l| l.is_file() && destino_acceso(l).is_some_and(|d| dentro(&d, dir))) {
        _ = std::fs::remove_file(l);
    }
    if let Some(d) = conocida(0x1C) {
        // Cache binaria de ascua_tap.dll: se limpia siempre al desinstalar (no son ajustes del usuario).
        _ = std::fs::remove_dir_all(d.join("Ascua\\tap"));
        if ajustes {
            for f in ["ascua.cfg", "estante.txt", "centro.txt", "colores.txt"] {
                _ = std::fs::remove_file(d.join("Ascua").join(f));
            }
            _ = std::fs::remove_dir_all(d.join("Ascua\\estante-capturas"));
        }
        _ = std::fs::remove_dir(d.join("Ascua")); // solo si queda vacia
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn prueba(nombre: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("ascua-{nombre}-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn solo_se_aceptan_carpetas_locales_y_propias() {
        let win = Path::new("C:\\Windows");
        let v = |p: &str| forma_valida(Path::new(p), win);
        assert!(v("C:\\Program Files\\Ascua") && v("D:\\Mis cosas\\ascua") && v("C:\\Ascua"));
        for mala in ["", "Ascua", "C:Ascua", "\\\\equipo\\c\\Ascua", "\\\\?\\C:\\Ascua", "C:\\", "C:\\Program Files", "C:\\Windows\\Ascua", "c:\\windows\\system32\\Ascua", "C:\\a\\..\\Windows\\Ascua", "C:\\a\\.\\Ascua", "C:\\a:b\\Ascua", "C:\\a\"b\\Ascua", "C:\\a \\Ascua", "C:\\%TEMP%\\Ascua", "C:/a/Ascua", "C:\\a\\\\Ascua"] {
            assert!(!v(mala), "{mala}");
        }
        assert!(!v(&format!("C:\\{}\\Ascua", "a".repeat(200))));
        assert!(v("C:\\WindowsApps2\\Ascua"), "un nombre que empieza igual no es la carpeta de Windows");
        assert_eq!(destino_en(Path::new("D:\\Juegos")), Path::new("D:\\Juegos\\Ascua"));
        assert_eq!(destino_en(Path::new("D:\\ascua")), Path::new("D:\\ascua"));
    }

    /// Una carpeta intermedia la puede renombrar otra persona del equipo: no se admite.
    #[test]
    fn solo_lugares_que_cambia_un_administrador() {
        let programas = programas().unwrap();
        assert!(lugar_seguro(&programas.join("Ascua")) && lugar_seguro(&programas.join("Ryu\\Ascua")) && lugar_seguro(Path::new("D:\\Ascua")));
        for malo in ["D:\\Juegos\\Ascua", "C:\\Users\\Public\\Ascua", "C:\\ProgramData\\Ascua"] {
            assert!(!lugar_seguro(Path::new(malo)), "{malo}");
        }
        assert!(disco_con_permisos(&programas) && !disco_con_permisos(Path::new("\\\\equipo\\x\\Ascua")));
    }

    #[test]
    fn una_carpeta_con_cosas_de_otro_no_sirve() {
        let d = prueba("ocupada").join("Ascua");
        assert!(libre(&d), "no existe");
        std::fs::create_dir(&d).unwrap();
        assert!(libre(&d), "vacia");
        std::fs::write(d.join("foto.jpg"), b"x").unwrap();
        assert!(!libre(&d), "con algo dentro");
        _ = std::fs::remove_dir_all(d.parent().unwrap());
    }

    #[test]
    fn un_fallo_a_medias_deja_los_archivos_como_estaban() {
        let d = prueba("cambio");
        std::fs::write(d.join("a.exe"), b"viejo a").unwrap();
        std::fs::write(d.join("b.exe"), b"viejo b").unwrap();
        // b.exe esta en uso (abierto sin compartir): el cambio debe deshacerse entero.
        use std::os::windows::fs::OpenOptionsExt;
        let abierto = std::fs::OpenOptions::new().read(true).share_mode(1).open(d.join("b.exe")).unwrap();
        let nuevos: [(&str, &[u8]); 3] = [("a.exe", b"nuevo a"), ("b.exe", b"nuevo b"), ("c.txt", b"nuevo c")];
        assert!(matches!(Cambio::aplicar(&d, &nuevos, |_| {}), Err(Fallo::EnUso)));
        assert_eq!(std::fs::read(d.join("a.exe")).unwrap(), b"viejo a");
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 2, "no quedan restos");
        drop(abierto);
        // Aplicado y luego deshecho, como cuando falla un paso posterior.
        let mut c = Cambio::aplicar(&d, &nuevos, |_| {}).ok().unwrap();
        assert_eq!(std::fs::read(d.join("b.exe")).unwrap(), b"nuevo b");
        c.deshacer();
        assert_eq!(std::fs::read(d.join("b.exe")).unwrap(), b"viejo b");
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 2);
        Cambio::aplicar(&d, &nuevos, |_| {}).ok().unwrap().confirmar();
        assert_eq!(std::fs::read(d.join("c.txt")).unwrap(), b"nuevo c");
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 3);
        _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn el_acceso_directo_apunta_al_programa() {
        unsafe { CoInitializeEx(null_mut(), 2) };
        let d = prueba("acceso");
        let exe = std::env::current_exe().unwrap();
        assert!(crear_acceso(&d.join("Ascua.lnk"), &exe));
        assert!(destino_acceso(&d.join("Ascua.lnk")).unwrap().as_os_str().eq_ignore_ascii_case(&exe));
        _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn versiones_y_fallos_se_leen_bien() {
        assert_eq!((version("0.7.1") > version("0.7.0"), version("0.10.0") > version("0.9.9"), version("x")), (true, true, [0; 3]));
        assert_eq!((Fallo::de(0), Fallo::de(13), Fallo::de(999)), (None, Some(Fallo::EnUso), Some(Fallo::Otro)));
    }

    /// Con un tamano distinto de 4, Windows no responde y el instalador creeria que nunca tiene permiso.
    #[test]
    fn windows_responde_si_hay_permiso() {
        assert!(elevado().is_some());
    }

    #[test]
    fn sin_permiso_no_toca_nada() {
        if !administrador() {
            assert_eq!(aplicar(Path::new("C:\\Program Files\\Ascua"), |_| {}), Err(Fallo::Permiso));
            assert_eq!(retirar(|_| {}), Err(Fallo::Permiso));
        }
        assert!(!es_instalador());
    }
}
