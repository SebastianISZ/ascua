//! Declaraciones minimas de la API de Windows. Solo lo que usa el monitor.
//! Sin crates de terceros. Salvo kernel32, todo se resuelve en tiempo de ejecucion con
//! LoadLibrary/GetProcAddress: el kit GNU no trae todas las bibliotecas de importacion ni dlltool.
#![allow(non_snake_case, non_camel_case_types, dead_code)]

use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering};

pub type BOOL = i32;
pub type HANDLE = *mut c_void;
pub type HWND = *mut c_void;
pub type HDC = *mut c_void;
pub type HGDIOBJ = *mut c_void;
pub type PDH_HQUERY = *mut c_void;
pub type PDH_HCOUNTER = *mut c_void;
pub type WNDPROC = Option<unsafe extern "system" fn(HWND, u32, usize, isize) -> isize>;

pub const PDH_FMT_DOUBLE: u32 = 0x0000_0200;
pub const PDH_MORE_DATA: i32 = 0x800007D2u32 as i32;
pub const ERROR_SUCCESS: i32 = 0;
pub const ERROR_ALREADY_EXISTS: u32 = 183;

pub const WS_POPUP: u32 = 0x8000_0000;
pub const WS_EX_TRANSPARENT: u32 = 0x20;
pub const WS_EX_TOOLWINDOW: u32 = 0x80;
pub const WS_EX_LAYERED: u32 = 0x0008_0000;
pub const WS_EX_NOACTIVATE: u32 = 0x0800_0000;
pub const ULW_ALPHA: u32 = 2;
pub const AC_SRC_ALPHA: u8 = 1;
pub const SWP_NOSIZE: u32 = 1;
pub const SWP_NOMOVE: u32 = 2;
pub const SWP_NOACTIVATE: u32 = 0x10;
pub const SW_SHOWNOACTIVATE: i32 = 4;
pub const WM_DESTROY: u32 = 2;
pub const WM_CLOSE: u32 = 0x10;
pub const WM_TIMER: u32 = 0x113;
pub const DC_BRUSH: i32 = 18;
pub const TRANSPARENT: i32 = 1;
pub const TA_LEFT: u32 = 0;
pub const TA_RIGHT: u32 = 2;
pub const WM_NULL: u32 = 0;
pub const WM_APP: u32 = 0x8000;
pub const WM_SETCURSOR: u32 = 0x20;
pub const WM_GETOBJECT: u32 = 0x3D;
pub const WM_HOTKEY: u32 = 0x312;
pub const WM_LBUTTONUP: u32 = 0x202;
pub const WM_MBUTTONUP: u32 = 0x208;
pub const WM_INPUT: u32 = 0xFF;
pub const WM_EXITSIZEMOVE: u32 = 0x232;
pub const WM_SIZE: u32 = 0x5;
pub const WS_THICKFRAME: u32 = 0x4_0000;
pub const WM_RBUTTONUP: u32 = 0x205;
pub const MF_STRING: u32 = 0;
pub const MF_CHECKED: u32 = 8;
pub const MF_SEPARATOR: u32 = 0x800;
pub const TPM_RIGHTBUTTON: u32 = 2;
pub const TPM_RETURNCMD: u32 = 0x100;
pub const NIM_ADD: u32 = 0;
pub const NIM_MODIFY: u32 = 1;
pub const NIM_DELETE: u32 = 2;
pub const NIF_MESSAGE: u32 = 1;
pub const NIF_ICON: u32 = 2;
pub const NIF_TIP: u32 = 4;
pub const RGN_DIFF: i32 = 4;
pub const SRCCOPY: u32 = 0x00CC0020;
pub const RGN_OR: i32 = 2;
pub const RGN_AND: i32 = 1;
pub const WM_MOUSEWHEEL: u32 = 0x20A;
pub const WM_CAPTURECHANGED: u32 = 0x215;
pub const SPI_SETWORKAREA: u32 = 0x2F;
pub const SWP_NOZORDER: u32 = 4;
pub const SWP_ASYNCWINDOWPOS: u32 = 0x4000;
pub const GWL_STYLE: i32 = -16;
pub const WS_CAPTION: u32 = 0xC0_0000;
pub type WINEVENTPROC = Option<unsafe extern "system" fn(HANDLE, u32, HWND, i32, i32, u32, u32)>;
pub const NULLREGION: i32 = 1;
pub const GWL_EXSTYLE: i32 = -20;
pub const GW_HWNDNEXT: u32 = 2;
pub const GW_HWNDPREV: u32 = 3;
pub const DWMWA_CLOAKED: u32 = 14;
pub const IDLE_PRIORITY_CLASS: u32 = 0x40;
pub const NORMAL_PRIORITY_CLASS: u32 = 0x20;
pub const PROCESS_POWER_THROTTLING: i32 = 4;
pub const WM_ACTIVATE: u32 = 6;
pub const WM_SETICON: u32 = 0x80;
pub const WM_KEYDOWN: u32 = 0x100;
pub const WM_CHAR: u32 = 0x102;
pub const WM_NCHITTEST: u32 = 0x84;
pub const WM_MOUSEMOVE: u32 = 0x200;
pub const WM_LBUTTONDOWN: u32 = 0x201;
pub const WM_MOUSELEAVE: u32 = 0x2A3;
pub const WS_EX_APPWINDOW: u32 = 0x40000;
pub const WS_EX_TOPMOST: u32 = 8;
pub const SW_HIDE: i32 = 0;
pub const SW_SHOW: i32 = 5;
pub const SW_MINIMIZE: i32 = 6;
pub const SW_RESTORE: i32 = 9;
pub const TME_LEAVE: u32 = 2;
pub const SPI_GETWORKAREA: u32 = 0x30;
pub const IDC_ARROW: usize = 32512;
pub const VK_ESCAPE: usize = 27;
pub const VK_TAB: usize = 9;
pub const VK_BACK: usize = 8;
pub const VK_END: usize = 35;
pub const VK_HOME: usize = 36;
pub const VK_DELETE: usize = 46;
pub const VK_LEFT: usize = 37;
pub const VK_UP: usize = 38;
pub const VK_RIGHT: usize = 39;
pub const VK_DOWN: usize = 40;
pub const VK_RETURN: usize = 13;
pub const VK_SPACE: usize = 32;
pub const VK_SHIFT: i32 = 0x10;
pub const LOAD_LIBRARY_SEARCH_SYSTEM32: u32 = 0x800;
pub const WM_DISPLAYCHANGE: u32 = 0x7E;
pub const WM_POWERBROADCAST: u32 = 0x218;
pub const CF_DIB: u32 = 8;
pub const CF_UNICODETEXT: u32 = 13;
pub const CF_HDROP: u32 = 15;
pub const GMEM_MOVEABLE: u32 = 0x0002;
pub const SM_CXICON: i32 = 11;
pub const SM_CXSMICON: i32 = 49;

#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct MEMORYSTATUSEX {
    pub dwLength: u32,
    pub dwMemoryLoad: u32,
    pub ullTotalPhys: u64,
    pub ullAvailPhys: u64,
    pub ullTotalPageFile: u64,
    pub ullAvailPageFile: u64,
    pub ullTotalVirtual: u64,
    pub ullAvailVirtual: u64,
    pub ullAvailExtendedVirtual: u64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PDH_FMT_COUNTERVALUE {
    pub CStatus: u32,
    pub doubleValue: f64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PDH_FMT_COUNTERVALUE_ITEM_W {
    pub szName: *const u16,
    pub FmtValue: PDH_FMT_COUNTERVALUE,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct POINT {
    pub x: i32,
    pub y: i32,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct SIZE {
    pub cx: i32,
    pub cy: i32,
}

#[repr(C)]
#[derive(Default, Clone, Copy, PartialEq, Debug)]
pub struct RECT {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[repr(C)]
pub struct APPBARDATA {
    pub cbSize: u32,
    pub hWnd: HWND,
    pub uCallbackMessage: u32,
    pub uEdge: u32,
    pub rc: RECT,
    pub lParam: isize,
}

#[repr(C)]
pub struct UPDATELAYEREDWINDOWINFO {
    pub cbSize: u32,
    pub hdcDst: HDC,
    pub pptDst: *const POINT,
    pub psize: *const SIZE,
    pub hdcSrc: HDC,
    pub pptSrc: *const POINT,
    pub crKey: u32,
    pub pblend: *const BLENDFUNCTION,
    pub dwFlags: u32,
    pub prcDirty: *const RECT,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct BLENDFUNCTION {
    pub BlendOp: u8,
    pub BlendFlags: u8,
    pub SourceConstantAlpha: u8,
    pub AlphaFormat: u8,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct BITMAPINFOHEADER {
    pub biSize: u32,
    pub biWidth: i32,
    pub biHeight: i32,
    pub biPlanes: u16,
    pub biBitCount: u16,
    pub biCompression: u32,
    pub biSizeImage: u32,
    pub biXPelsPerMeter: i32,
    pub biYPelsPerMeter: i32,
    pub biClrUsed: u32,
    pub biClrImportant: u32,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct BITMAPINFO {
    pub bmiHeader: BITMAPINFOHEADER,
    pub bmiColors: [u32; 1],
}

#[repr(C)]
pub struct WNDCLASSEXW {
    pub cbSize: u32,
    pub style: u32,
    pub lpfnWndProc: WNDPROC,
    pub cbClsExtra: i32,
    pub cbWndExtra: i32,
    pub hInstance: HANDLE,
    pub hIcon: HANDLE,
    pub hCursor: HANDLE,
    pub hbrBackground: HANDLE,
    pub lpszMenuName: *const u16,
    pub lpszClassName: *const u16,
    pub hIconSm: HANDLE,
}

#[repr(C)]
pub struct MSG {
    pub hwnd: HWND,
    pub message: u32,
    pub wParam: usize,
    pub lParam: isize,
    pub time: u32,
    pub pt: POINT,
    pub lPrivate: u32,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct SYSTEMTIME {
    pub wYear: u16,
    pub wMonth: u16,
    pub wDayOfWeek: u16,
    pub wDay: u16,
    pub wHour: u16,
    pub wMinute: u16,
    pub wSecond: u16,
    pub wMilliseconds: u16,
}

#[repr(C)]
pub struct NOTIFYICONDATAW {
    pub cbSize: u32,
    pub hWnd: HWND,
    pub uID: u32,
    pub uFlags: u32,
    pub uCallbackMessage: u32,
    pub hIcon: HANDLE,
    pub szTip: [u16; 128],
    pub dwState: u32,
    pub dwStateMask: u32,
    pub szInfo: [u16; 256],
    pub uTimeoutOrVersion: u32,
    pub szInfoTitle: [u16; 64],
    pub dwInfoFlags: u32,
    pub guidItem: [u8; 16],
    pub hBalloonIcon: HANDLE,
}

#[repr(C)]
pub struct NOTIFYICONIDENTIFIER {
    pub cbSize: u32,
    pub hWnd: HWND,
    pub uID: u32,
    pub guidItem: [u32; 4],
}

#[repr(C)]
pub struct RAWINPUTDEVICE {
    pub usUsagePage: u16,
    pub usUsage: u16,
    pub dwFlags: u32,
    pub hwndTarget: HWND,
}

/// Entrada directa del raton: cabecera y datos en la misma estructura.
#[repr(C)]
#[derive(Default)]
pub struct RAWINPUT_RATON {
    pub tipo: u32,
    pub tam: u32,
    pub aparato: usize,
    pub wparam: usize,
    pub usFlags: u32,
    pub botones: u16,
    pub giro: i16,
    pub resto: [u32; 4],
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct FILETIME {
    pub bajo: u32,
    pub alto: u32,
}

impl FILETIME {
    pub fn valor(&self) -> u64 {
        ((self.alto as u64) << 32) | self.bajo as u64
    }
}

#[repr(C)]
#[derive(Default)]
pub struct PROCESS_MEMORY_COUNTERS_EX {
    pub cb: u32,
    pub PageFaultCount: u32,
    pub PeakWorkingSetSize: usize,
    pub WorkingSetSize: usize,
    pub QuotaPeakPagedPoolUsage: usize,
    pub QuotaPagedPoolUsage: usize,
    pub QuotaPeakNonPagedPoolUsage: usize,
    pub QuotaNonPagedPoolUsage: usize,
    pub PagefileUsage: usize,
    pub PeakPagefileUsage: usize,
    pub PrivateUsage: usize,
}

#[repr(C)]
pub struct TRACKMOUSEEVENT {
    pub cbSize: u32,
    pub dwFlags: u32,
    pub hwndTrack: HWND,
    pub dwHoverTime: u32,
}

#[repr(C)]
pub struct ICONINFO {
    pub fIcon: BOOL,
    pub xHotspot: u32,
    pub yHotspot: u32,
    pub hbmMask: HGDIOBJ,
    pub hbmColor: HGDIOBJ,
}

#[repr(C)]
pub struct PROCESS_POWER_THROTTLING_STATE {
    pub Version: u32,
    pub ControlMask: u32,
    pub StateMask: u32,
}

#[repr(C)]
pub struct SECURITY_ATTRIBUTES {
    pub nLength: u32,
    pub lpSecurityDescriptor: *mut c_void,
    pub bInheritHandle: BOOL,
}

#[repr(C)]
pub struct SHELLEXECUTEINFOW {
    pub cbSize: u32,
    pub fMask: u32,
    pub hwnd: HWND,
    pub lpVerb: *const u16,
    pub lpFile: *const u16,
    pub lpParameters: *const u16,
    pub lpDirectory: *const u16,
    pub nShow: i32,
    pub hInstApp: HANDLE,
    pub lpIDList: *mut c_void,
    pub lpClass: *const u16,
    pub hkeyClass: HANDLE,
    pub dwHotKey: u32,
    pub hIcon: HANDLE,
    pub hProcess: HANDLE,
}

#[repr(C)]
#[derive(Default)]
pub struct SYSTEM_POWER_STATUS {
    pub corriente: u8,
    pub marcas: u8,
    pub porcentaje: u8,
    pub ahorro: u8,
    pub segundos: u32,
    pub segundos_llena: u32,
}

#[repr(C)]
pub struct MONITORINFO {
    pub cbSize: u32,
    pub rcMonitor: RECT,
    pub rcWork: RECT,
    pub dwFlags: u32,
}

#[link(name = "kernel32")]
extern "system" {
    pub fn GetCurrentProcess() -> HANDLE;
    pub fn SetPriorityClass(proceso: HANDLE, clase: u32) -> BOOL;
    pub fn SetProcessInformation(proceso: HANDLE, clase: i32, info: *const c_void, tam: u32) -> BOOL;
    pub fn SetProcessWorkingSetSize(proceso: HANDLE, min: usize, max: usize) -> BOOL;
    pub fn GetProcessTimes(proceso: HANDLE, creacion: *mut FILETIME, salida: *mut FILETIME, nucleo: *mut FILETIME, usuario: *mut FILETIME) -> BOOL;
    pub fn K32GetProcessMemoryInfo(proceso: HANDLE, info: *mut PROCESS_MEMORY_COUNTERS_EX, tam: u32) -> BOOL;
    pub fn LoadLibraryExW(lpLibFileName: *const u16, hFile: HANDLE, dwFlags: u32) -> HANDLE;
    pub fn FreeLibrary(hModule: HANDLE) -> BOOL;
    pub fn GetProcAddress(hModule: HANDLE, lpProcName: *const u8) -> *mut c_void;
    pub fn GlobalMemoryStatusEx(lpBuffer: *mut MEMORYSTATUSEX) -> BOOL;
    pub fn GetDiskFreeSpaceExW(
        lpDirectoryName: *const u16,
        lpFreeBytesAvailableToCaller: *mut u64,
        lpTotalNumberOfBytes: *mut u64,
        lpTotalNumberOfFreeBytes: *mut u64,
    ) -> BOOL;
    pub fn GetTickCount64() -> u64;
    pub fn GetLocalTime(lpSystemTime: *mut SYSTEMTIME);
    pub fn GetTimeFormatEx(locale: *const u16, flags: u32, hora: *const SYSTEMTIME, formato: *const u16, salida: *mut u16, tam: i32) -> i32;
    pub fn GetDateFormatEx(locale: *const u16, flags: u32, fecha: *const SYSTEMTIME, formato: *const u16, salida: *mut u16, tam: i32, calendario: *const u16) -> i32;
    pub fn GetLocaleInfoEx(locale: *const u16, que: u32, salida: *mut u16, tam: i32) -> i32;
    pub fn GlobalLock(h: HANDLE) -> *mut c_void;
    pub fn GlobalUnlock(h: HANDLE) -> BOOL;
    pub fn GlobalAlloc(flags: u32, tam: usize) -> HANDLE;
    pub fn GlobalFree(h: HANDLE) -> HANDLE;
    pub fn GlobalSize(h: HANDLE) -> usize;
    pub fn GetModuleHandleW(lpModuleName: *const u16) -> HANDLE;
    pub fn CreateMutexW(attr: *mut c_void, inicial: BOOL, nombre: *const u16) -> HANDLE;
    pub fn GetLastError() -> u32;
    pub fn CloseHandle(h: HANDLE) -> BOOL;
    pub fn CreateEventW(attr: *mut c_void, manual: BOOL, inicial: BOOL, nombre: *const u16) -> HANDLE;
    pub fn SetEvent(h: HANDLE) -> BOOL;
    pub fn ResetEvent(h: HANDLE) -> BOOL;
    pub fn OpenMutexW(acceso: u32, heredar: BOOL, nombre: *const u16) -> HANDLE;
    pub fn WaitForMultipleObjects(n: u32, h: *const HANDLE, todos: BOOL, ms: u32) -> u32;
    pub fn WaitForSingleObject(h: HANDLE, ms: u32) -> u32;
    pub fn GetExitCodeProcess(h: HANDLE, codigo: *mut u32) -> BOOL;
    pub fn OpenProcess(acceso: u32, heredar: BOOL, pid: u32) -> HANDLE;
    pub fn GetApplicationUserModelId(proceso: HANDLE, largo: *mut u32, salida: *mut u16) -> i32;
    pub fn QueryFullProcessImageNameW(proceso: HANDLE, flags: u32, salida: *mut u16, tam: *mut u32) -> BOOL;
    pub fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> HANDLE;
    pub fn Process32FirstW(snap: HANDLE, e: *mut PROCESSENTRY32W) -> BOOL;
    pub fn GetUserDefaultUILanguage() -> u16;
    pub fn FindResourceW(modulo: HANDLE, nombre: usize, tipo: usize) -> HANDLE;
    pub fn LoadResource(modulo: HANDLE, r: HANDLE) -> HANDLE;
    pub fn LockResource(r: HANDLE) -> *mut c_void;
    pub fn SizeofResource(modulo: HANDLE, r: HANDLE) -> u32;
    pub fn GetDriveTypeW(raiz: *const u16) -> u32;
    pub fn GetLogicalDrives() -> u32;
    pub fn GetSystemPowerStatus(e: *mut SYSTEM_POWER_STATUS) -> BOOL;
    pub fn GetVolumeInformationW(raiz: *const u16, nombre: *mut u16, n: u32, serie: *mut u32, largo: *mut u32, marcas: *mut u32, sistema: *mut u16, m: u32) -> BOOL;
    pub fn CreateDirectoryW(ruta: *const u16, permisos: *const SECURITY_ATTRIBUTES) -> BOOL;
    pub fn MoveFileExW(de: *const u16, a: *const u16, flags: u32) -> BOOL;
    pub fn LocalFree(p: *mut c_void) -> *mut c_void;
    pub fn Process32NextW(snap: HANDLE, e: *mut PROCESSENTRY32W) -> BOOL;
}

/// Direccion de una funcion de Windows, o 0 si esta version no la tiene. `nombre` acaba en cero.
fn buscar(lib: &str, nombre: &str) -> usize {
    let l: Vec<u16> = lib.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        // Solo System32: una DLL con el mismo nombre junto al ejecutable (o en otra carpeta) nunca se carga.
        let h = LoadLibraryExW(l.as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        if h.is_null() { 0 } else { GetProcAddress(h, nombre.as_ptr()) as usize }
    }
}

/// true si este Windows tiene la funcion. Para las que Microsoft no documenta: sin ella se pierde un efecto, no el programa.
pub fn existe(lib: &str, nombre: &str) -> bool {
    buscar(lib, &format!("{nombre}\0")) != 0
}

fn resolver(lib: &str, nombre: &str) -> usize {
    let p = buscar(lib, nombre);
    if p == 0 {
        // Sin una funcion basica no se puede seguir, pero se dice: antes se cerraba en silencio.
        let nombre = nombre.trim_end_matches('\0');
        let aviso = buscar("user32.dll", "MessageBoxW\0");
        if aviso != 0 && nombre != "MessageBoxW" {
            let ancho = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
            let texto = ancho(&format!("Ascua no puede funcionar en esta versión de Windows.\nFalta {nombre} en {lib}."));
            unsafe {
                let f: unsafe extern "system" fn(HANDLE, *const u16, *const u16, u32) -> i32 = std::mem::transmute(aviso);
                f(std::ptr::null_mut(), texto.as_ptr(), ancho("Ascua").as_ptr(), 0x10); // MB_ICONERROR
            }
        }
        std::process::exit(3);
    }
    p
}

/// Declara funciones de una DLL que se resuelven la primera vez que se llaman.
macro_rules! api {
    ($lib:expr; $( $(#[$m:meta])* fn $name:ident($($a:ident : $t:ty),*) -> $r:ty; )*) => {
        $(
            $(#[$m])*
            pub unsafe fn $name($($a: $t),*) -> $r {
                static P: AtomicUsize = AtomicUsize::new(0);
                let mut p = P.load(Ordering::Relaxed);
                if p == 0 {
                    p = resolver($lib, concat!(stringify!($name), "\0"));
                    P.store(p, Ordering::Relaxed);
                }
                let f: unsafe extern "system" fn($($t),*) -> $r = std::mem::transmute(p);
                f($($a),*)
            }
        )*
    };
}

api! { "shlwapi.dll";
    fn SHCreateMemStream(datos: *const u8, n: u32) -> *mut c_void;
}

api! { "pdh.dll";
    fn PdhOpenQueryW(src: *const u16, user: usize, q: *mut PDH_HQUERY) -> i32;
    fn PdhAddEnglishCounterW(q: PDH_HQUERY, ruta: *const u16, user: usize, c: *mut PDH_HCOUNTER) -> i32;
    fn PdhCollectQueryData(q: PDH_HQUERY) -> i32;
    fn PdhGetFormattedCounterArrayW(c: PDH_HCOUNTER, fmt: u32, tam: *mut u32, n: *mut u32, buf: *mut PDH_FMT_COUNTERVALUE_ITEM_W) -> i32;
    fn PdhCloseQuery(q: PDH_HQUERY) -> i32;
}

api! { "user32.dll";
    fn RegisterClassExW(c: *const WNDCLASSEXW) -> u16;
    fn CreateWindowExW(ex: u32, clase: *const u16, titulo: *const u16, estilo: u32, x: i32, y: i32, w: i32, h: i32, padre: HWND, menu: HANDLE, inst: HANDLE, param: *mut c_void) -> HWND;
    fn DefWindowProcW(h: HWND, m: u32, w: usize, l: isize) -> isize;
    fn GetMessageW(m: *mut MSG, h: HWND, min: u32, max: u32) -> BOOL;
    fn TranslateMessage(m: *const MSG) -> BOOL;
    fn DispatchMessageW(m: *const MSG) -> isize;
    fn PeekMessageW(m: *mut MSG, h: HWND, a: u32, b: u32, quitar: u32) -> BOOL;
    fn PostQuitMessage(codigo: i32) -> ();
    fn SetTimer(h: HWND, id: usize, ms: u32, f: *mut c_void) -> usize;
    fn KillTimer(h: HWND, id: usize) -> BOOL;
    fn UpdateLayeredWindow(h: HWND, destino: HDC, pos: *mut POINT, tam: *mut SIZE, origen: HDC, pos_origen: *mut POINT, clave: u32, mezcla: *mut BLENDFUNCTION, flags: u32) -> BOOL;
    fn UpdateLayeredWindowIndirect(h: HWND, info: *const UPDATELAYEREDWINDOWINFO) -> BOOL;
    fn GetWindowBand(h: HWND, capa: *mut u32) -> BOOL;
    fn SetWindowPos(h: HWND, despues: HWND, x: i32, y: i32, w: i32, alto: i32, flags: u32) -> BOOL;
    fn ShowWindow(h: HWND, cmd: i32) -> BOOL;
    fn DestroyWindow(h: HWND) -> BOOL;
    fn GetSystemMetrics(i: i32) -> i32;
    fn SetProcessDPIAware() -> BOOL;
    fn SetProcessDpiAwarenessContext(contexto: isize) -> BOOL;
    fn GetDpiForWindow(h: HWND) -> u32;
    fn GetDpiForSystem() -> u32;
    fn FindWindowW(clase: *const u16, titulo: *const u16) -> HWND;
    fn FindWindowExW(padre: HWND, despues: HWND, clase: *const u16, titulo: *const u16) -> HWND;
    fn SetWindowCompositionAttribute(h: HWND, datos: *mut c_void) -> BOOL;
    fn PostMessageW(h: HWND, m: u32, w: usize, l: isize) -> BOOL;
    fn FillRect(dc: HDC, r: *const RECT, pincel: HGDIOBJ) -> i32;
    fn RegisterWindowMessageW(nombre: *const u16) -> u32;
    fn CreatePopupMenu() -> HANDLE;
    fn AppendMenuW(menu: HANDLE, flags: u32, id: usize, texto: *const u16) -> BOOL;
    fn TrackPopupMenu(menu: HANDLE, flags: u32, x: i32, y: i32, reservado: i32, h: HWND, r: *const RECT) -> i32;
    fn DestroyMenu(menu: HANDLE) -> BOOL;
    fn GetCursorPos(p: *mut POINT) -> BOOL;
    fn SetForegroundWindow(h: HWND) -> BOOL;
    fn AllowSetForegroundWindow(pid: u32) -> BOOL;
    fn CreateIconIndirect(info: *const ICONINFO) -> HANDLE;
    fn DestroyIcon(icono: HANDLE) -> BOOL;
    fn GetTopWindow(h: HWND) -> HWND;
    fn GetWindow(h: HWND, cmd: u32) -> HWND;
    fn IsWindowVisible(h: HWND) -> BOOL;
    fn IsIconic(h: HWND) -> BOOL;
    fn GetWindowRect(h: HWND, r: *mut RECT) -> BOOL;
    fn GetWindowLongW(h: HWND, indice: i32) -> i32;
    fn SetWindowLongW(h: HWND, indice: i32, valor: i32) -> i32;
    fn SetCursor(c: HANDLE) -> HANDLE;
    fn RegisterHotKey(h: HWND, id: i32, teclas: u32, letra: u32) -> BOOL;
    fn UnregisterHotKey(h: HWND, id: i32) -> BOOL;
    fn MonitorFromPoint(p: POINT, si_no: u32) -> HANDLE;
    fn GetMonitorInfoW(m: HANDLE, info: *mut MONITORINFO) -> BOOL;
    fn TrackMouseEvent(t: *mut TRACKMOUSEEVENT) -> BOOL;
    fn SendMessageW(h: HWND, m: u32, w: usize, l: isize) -> isize;
    fn SystemParametersInfoW(accion: u32, param: u32, pv: *mut c_void, ini: u32) -> BOOL;
    fn LoadIconW(inst: HANDLE, nombre: usize) -> HANDLE;
    fn MessageBoxW(h: HWND, texto: *const u16, titulo: *const u16, tipo: u32) -> i32;
    fn LoadCursorW(inst: HANDLE, nombre: usize) -> HANDLE;
    fn GetKeyState(tecla: i32) -> i16;
    fn SetWindowRgn(h: HWND, region: HGDIOBJ, redibujar: BOOL) -> i32;
    fn GetWindowRgn(h: HWND, region: HGDIOBJ) -> i32;
    fn RegisterShellHookWindow(h: HWND) -> BOOL;
    fn DeregisterShellHookWindow(h: HWND) -> BOOL;
    fn GetForegroundWindow() -> HWND;
    #[cfg(test)]
    fn GetGuiResources(proceso: HANDLE, que: u32) -> u32;
    fn SetWindowDisplayAffinity(h: HWND, que: u32) -> BOOL;
    fn GetAncestor(h: HWND, cual: u32) -> HWND;
    fn WindowFromPoint(p: POINT) -> HWND;
    fn GetClassNameW(h: HWND, salida: *mut u16, tam: i32) -> i32;
    fn IsZoomed(h: HWND) -> BOOL;
    fn SetLayeredWindowAttributes(h: HWND, clave: u32, alfa: u8, flags: u32) -> BOOL;
    fn SetWinEventHook(min: u32, max: u32, modulo: HANDLE, f: WINEVENTPROC, proceso: u32, hilo: u32, flags: u32) -> HANDLE;
    fn UnhookWinEvent(gancho: HANDLE) -> BOOL;
    fn SetCapture(h: HWND) -> HWND;
    fn GetDC(h: HWND) -> HDC;
    fn ReleaseDC(h: HWND, dc: HDC) -> i32;
    fn ReleaseCapture() -> BOOL;
    fn RegisterRawInputDevices(cuales: *const RAWINPUTDEVICE, n: u32, tam: u32) -> BOOL;
    fn PrintWindow(h: HWND, dc: HDC, que: u32) -> BOOL;
    fn GetAsyncKeyState(tecla: i32) -> i16;
    fn GetWindowThreadProcessId(h: HWND, pid: *mut u32) -> u32;
    fn GetKeyboardLayout(hilo: u32) -> isize;
    fn OpenClipboard(h: HWND) -> BOOL;
    fn CloseClipboard() -> BOOL;
    fn GetClipboardData(formato: u32) -> HANDLE;
    fn SetClipboardData(formato: u32, datos: HANDLE) -> HANDLE;
    fn EmptyClipboard() -> BOOL;
    fn GetRawInputData(entrada: isize, que: u32, datos: *mut c_void, tam: *mut u32, cabecera: u32) -> u32;
}

api! { "shell32.dll";
    fn Shell_NotifyIconW(accion: u32, datos: *mut NOTIFYICONDATAW) -> BOOL;
    fn Shell_NotifyIconGetRect(cual: *const NOTIFYICONIDENTIFIER, r: *mut RECT) -> i32;
    fn ShellExecuteW(h: HWND, verbo: *const u16, archivo: *const u16, parametros: *const u16, carpeta: *const u16, mostrar: i32) -> isize;
    fn SHFileOperationW(que: *mut SHFILEOPSTRUCTW) -> i32;
    fn DragQueryFileW(drop: HANDLE, index: u32, buf: *mut u16, len: u32) -> u32;
    fn ShellExecuteExW(info: *mut SHELLEXECUTEINFOW) -> BOOL;
    fn SHGetFolderPathW(h: HWND, cual: i32, ficha: HANDLE, flags: u32, salida: *mut u16) -> i32;
    fn SHQueryUserNotificationState(estado: *mut i32) -> i32;
    fn SHCreateItemFromParsingName(ruta: *const u16, enlace: *mut c_void, interfaz: *const c_void, salida: *mut *mut c_void) -> i32;
    fn SHAppBarMessage(mensaje: u32, datos: *mut APPBARDATA) -> usize;
}

#[repr(C)]
pub struct PROCESSENTRY32W {
    pub dwSize: u32,
    pub cntUsage: u32,
    pub th32ProcessID: u32,
    pub th32DefaultHeapID: usize,
    pub th32ModuleID: u32,
    pub cntThreads: u32,
    pub th32ParentProcessID: u32,
    pub pcPriClassBase: i32,
    pub dwFlags: u32,
    pub szExeFile: [u16; 260],
}

#[repr(C)]
pub struct SHFILEOPSTRUCTW {
    pub hwnd: HWND,
    pub wFunc: u32,
    pub pFrom: *const u16,
    pub pTo: *const u16,
    pub fFlags: u16,
    pub fAnyOperationsAborted: BOOL,
    pub hNameMappings: *mut c_void,
    pub lpszProgressTitle: *const u16,
}

#[repr(C)]
pub struct GdiplusStartupInput {
    pub version: u32,
    pub callback: usize,
    pub sin_hilo: BOOL,
    pub sin_codecs: BOOL,
}

api! { "gdiplus.dll";
    fn GdiplusStartup(token: *mut usize, entrada: *const GdiplusStartupInput, salida: *mut c_void) -> i32;
    fn GdiplusShutdown(token: usize) -> ();
    fn GdipCreateBitmapFromFile(archivo: *const u16, bitmap: *mut *mut c_void) -> i32;
    fn GdipGetImageWidth(imagen: *mut c_void, ancho: *mut u32) -> i32;
    fn GdipGetImageHeight(imagen: *mut c_void, alto: *mut u32) -> i32;
    fn GdipBitmapGetPixel(bitmap: *mut c_void, x: i32, y: i32, color: *mut u32) -> i32;
    fn GdipDisposeImage(imagen: *mut c_void) -> i32;
    fn GdipCreateBitmapFromStream(flujo: *mut c_void, bitmap: *mut *mut c_void) -> i32;
    fn GdipCreateBitmapFromScan0(ancho: i32, alto: i32, fila: i32, formato: i32, datos: *mut c_void, bitmap: *mut *mut c_void) -> i32;
    fn GdipGetImageGraphicsContext(imagen: *mut c_void, g: *mut *mut c_void) -> i32;
    fn GdipSetInterpolationMode(g: *mut c_void, modo: i32) -> i32;
    fn GdipSetPixelOffsetMode(g: *mut c_void, modo: i32) -> i32;
    fn GdipDrawImageRectRectI(g: *mut c_void, imagen: *mut c_void, x: i32, y: i32, w: i32, h: i32, x1: i32, y1: i32, w1: i32, h1: i32, unidad: i32, atributos: *const c_void, f: usize, dato: *mut c_void) -> i32;
    fn GdipDeleteGraphics(g: *mut c_void) -> i32;
    fn GdipCreateBitmapFromGdiDib(info: *const c_void, bits: *const c_void, bitmap: *mut *mut c_void) -> i32;
    fn GdipSaveImageToFile(imagen: *mut c_void, archivo: *const u16, formato: *const c_void, nada: *const c_void) -> i32;
}

api! { "combase.dll";
    fn RoGetActivationFactory(clase: *mut c_void, interfaz: *const c_void, salida: *mut *mut c_void) -> i32;
    fn WindowsCreateString(t: *const u16, n: u32, salida: *mut *mut c_void) -> i32;
    fn WindowsDeleteString(t: *mut c_void) -> i32;
    fn WindowsGetStringRawBuffer(t: *mut c_void, n: *mut u32) -> *const u16;
}

api! { "shcore.dll";
    fn CreateStreamOverRandomAccessStream(de: *mut c_void, interfaz: *const c_void, salida: *mut *mut c_void) -> i32;
}

api! { "winhttp.dll";
    fn WinHttpOpen(agente: *const u16, acceso: u32, proxy: *const u16, sin_proxy: *const u16, flags: u32) -> *mut c_void;
    fn WinHttpSetTimeouts(h: *mut c_void, nombre: i32, conexion: i32, envio: i32, espera: i32) -> BOOL;
    fn WinHttpConnect(h: *mut c_void, servidor: *const u16, puerto: u16, nada: u32) -> *mut c_void;
    fn WinHttpOpenRequest(h: *mut c_void, verbo: *const u16, ruta: *const u16, version: *const u16, de: *const u16, tipos: *const *const u16, flags: u32) -> *mut c_void;
    fn WinHttpSendRequest(h: *mut c_void, cabeceras: *const u16, n: u32, datos: *const c_void, tam: u32, total: u32, contexto: usize) -> BOOL;
    fn WinHttpReceiveResponse(h: *mut c_void, nada: *mut c_void) -> BOOL;
    fn WinHttpQueryHeaders(h: *mut c_void, que: u32, nombre: *const u16, datos: *mut c_void, tam: *mut u32, i: *mut u32) -> BOOL;
    fn WinHttpReadData(h: *mut c_void, datos: *mut c_void, tam: u32, leidos: *mut u32) -> BOOL;
    fn WinHttpCloseHandle(h: *mut c_void) -> BOOL;
}

api! { "ole32.dll";
    fn OleInitialize(res: *mut c_void) -> i32;
    fn OleUninitialize() -> ();
    fn RegisterDragDrop(h: HWND, destino: *mut c_void) -> i32;
    fn RevokeDragDrop(h: HWND) -> i32;
    fn CoInitializeEx(res: *mut c_void, modo: u32) -> i32;
    fn CoUninitialize() -> ();
    fn CoTaskMemFree(p: *mut c_void) -> ();
    fn PropVariantClear(v: *mut c_void) -> i32;
    fn CoCreateInstance(clase: *const c_void, exterior: *mut c_void, contexto: u32, interfaz: *const c_void, salida: *mut *mut c_void) -> i32;
}

api! { "oleaut32.dll";
    fn SysAllocString(t: *const u16) -> *mut u16;
    fn SafeArrayCreateVector(tipo: u16, desde: i32, n: u32) -> *mut c_void;
    fn SafeArrayPutElement(lista: *mut c_void, i: *const i32, dato: *const c_void) -> i32;
}

api! { "uiautomationcore.dll";
    fn UiaReturnRawElementProvider(h: HWND, w: usize, l: isize, raiz: *mut c_void) -> isize;
    fn UiaHostProviderFromHwnd(h: HWND, salida: *mut *mut c_void) -> i32;
    fn UiaRaiseAutomationEvent(quien: *mut c_void, evento: i32) -> i32;
    fn UiaClientsAreListening() -> BOOL;
    fn UiaRaiseAutomationPropertyChangedEvent(quien: *mut c_void, propiedad: i32, antes: *const c_void, ahora: *const c_void) -> i32;
}

api! { "version.dll";
    fn GetFileVersionInfoSizeW(ruta: *const u16, nada: *mut u32) -> u32;
    fn GetFileVersionInfoW(ruta: *const u16, nada: u32, tam: u32, datos: *mut c_void) -> BOOL;
    fn VerQueryValueW(datos: *const c_void, clave: *const u16, salida: *mut *mut c_void, tam: *mut u32) -> BOOL;
}

api! { "advapi32.dll";
    fn RegSetKeyValueW(clave: usize, sub: *const u16, valor: *const u16, tipo: u32, datos: *const c_void, tam: u32) -> i32;
    fn RegDeleteKeyValueW(clave: usize, sub: *const u16, valor: *const u16) -> i32;
    fn OpenProcessToken(proceso: HANDLE, acceso: u32, ficha: *mut HANDLE) -> BOOL;
    fn GetTokenInformation(ficha: HANDLE, clase: i32, datos: *mut c_void, tam: u32, usado: *mut u32) -> BOOL;
    fn ConvertStringSecurityDescriptorToSecurityDescriptorW(texto: *const u16, revision: u32, salida: *mut *mut c_void, tam: *mut u32) -> BOOL;
    fn RegEnumKeyExW(clave: usize, i: u32, nombre: *mut u16, tam: *mut u32, nada: *mut u32, clase: *mut u16, tam_clase: *mut u32, fecha: *mut u64) -> i32;
    fn RegOpenKeyExW(clave: usize, sub: *const u16, opciones: u32, acceso: u32, salida: *mut usize) -> i32;
    fn RegCloseKey(clave: usize) -> i32;
    fn RegDeleteTreeW(clave: usize, sub: *const u16) -> i32;
    fn RegGetValueW(clave: usize, sub: *const u16, valor: *const u16, flags: u32, tipo: *mut u32, datos: *mut c_void, tam: *mut u32) -> i32;
}

api! { "dwmapi.dll";
    fn DwmFlush() -> i32;
    fn DwmGetWindowAttribute(h: HWND, atributo: u32, valor: *mut c_void, tam: u32) -> i32;
}

api! { "gdi32.dll";
    fn CreateCompatibleDC(dc: HDC) -> HDC;
    fn CreateDIBSection(dc: HDC, info: *const BITMAPINFO, uso: u32, bits: *mut *mut c_void, seccion: HANDLE, desplazamiento: u32) -> HGDIOBJ;
    fn SelectObject(dc: HDC, o: HGDIOBJ) -> HGDIOBJ;
    fn DeleteObject(o: HGDIOBJ) -> BOOL;
    fn DeleteDC(dc: HDC) -> BOOL;
    fn GetStockObject(i: i32) -> HGDIOBJ;
    fn SetDCBrushColor(dc: HDC, c: u32) -> u32;
    fn SetTextColor(dc: HDC, c: u32) -> u32;
    fn SetBkMode(dc: HDC, modo: i32) -> i32;
    fn SetTextAlign(dc: HDC, a: u32) -> u32;
    fn TextOutW(dc: HDC, x: i32, y: i32, t: *const u16, n: i32) -> BOOL;
    fn IntersectClipRect(dc: HDC, x0: i32, y0: i32, x1: i32, y1: i32) -> i32;
    fn SelectClipRgn(dc: HDC, region: *mut c_void) -> i32;
    fn GetTextExtentPoint32W(dc: HDC, t: *const u16, n: i32, tam: *mut SIZE) -> BOOL;
    fn CreateRectRgn(izq: i32, arr: i32, der: i32, aba: i32) -> HGDIOBJ;
    fn CreateRoundRectRgn(izq: i32, arr: i32, der: i32, aba: i32, w: i32, h: i32) -> HGDIOBJ;
    fn GdiFlush() -> BOOL;
    fn BitBlt(a: HDC, x: i32, y: i32, w: i32, alto: i32, de: HDC, x1: i32, y1: i32, modo: u32) -> BOOL;
    fn GetDIBits(dc: HDC, bmp: HGDIOBJ, desde: u32, filas: u32, datos: *mut c_void, info: *mut BITMAPINFO, uso: u32) -> i32;
    fn EqualRgn(a: HGDIOBJ, b: HGDIOBJ) -> BOOL;
    fn CombineRgn(destino: HGDIOBJ, a: HGDIOBJ, b: HGDIOBJ, modo: i32) -> i32;
    fn CreateBitmap(ancho: i32, alto: i32, planos: u32, bits: u32, datos: *const c_void) -> HGDIOBJ;
    fn CreateFontW(alto: i32, ancho: i32, esc: i32, ori: i32, peso: i32, cursiva: u32, subray: u32, tachado: u32, charset: u32, precision: u32, clip: u32, calidad: u32, paso: u32, cara: *const u16) -> HGDIOBJ;
}

pub fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(test)]
mod pruebas {
    /// Lee las declaraciones de este mismo archivo: una funcion mal escrita solo fallaria al usarla.
    #[test]
    fn todas_las_funciones_declaradas_existen() {
        let mut n = 0;
        for bloque in include_str!("win.rs").split("\napi! { \"").skip(1) {
            let (lib, resto) = bloque.split_once('"').unwrap();
            for f in resto.split("\n}").next().unwrap().lines().filter_map(|l| l.trim().strip_prefix("fn ")?.split('(').next()) {
                assert!(super::existe(lib, f), "{f} no esta en {lib}");
                n += 1;
            }
        }
        assert!(n > 100, "solo se revisaron {n}");
        assert!(!super::existe("user32.dll", "NoExisteEstaFuncion") && !super::existe("no-existe.dll", "Nada"));
    }
}
