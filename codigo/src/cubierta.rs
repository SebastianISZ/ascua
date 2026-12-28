//! Deteccion de "el panel no se ve": tapado por otras ventanas o juego/app en pantalla completa.
//! Mientras no se ve, Mirador no muestrea ni dibuja (cero trabajo) y los juegos conservan toda la maquina.

use crate::win::*;
use std::ffi::c_void;
use std::ptr::null_mut;

/// true si `r` (pixeles de pantalla) queda totalmente cubierto por ventanas visibles situadas por encima de `propia`.
/// Se resta cada ventana de una region con el rectangulo del panel: si la region queda vacia, esta tapado.
pub unsafe fn panel_tapado(propia: HWND, r: RECT) -> bool {
    let region = CreateRectRgn(r.left, r.top, r.right, r.bottom);
    let mut tapado = false;
    let mut h = GetTopWindow(null_mut());
    let mut limite = 4000; // defensa ante listas de ventanas corruptas o ciclicas
    while !h.is_null() && h != propia && limite > 0 {
        limite -= 1;
        if IsWindowVisible(h) != 0 && IsIconic(h) == 0 {
            let ex = GetWindowLongW(h, GWL_EXSTYLE) as u32;
            // Las ventanas que no reciben clics (superposiciones) no cuentan como cobertura real.
            if ex & WS_EX_TRANSPARENT == 0 {
                let mut oculta: u32 = 0;
                DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut oculta as *mut u32 as *mut c_void, 4);
                if oculta == 0 {
                    let mut wr = RECT::default();
                    if GetWindowRect(h, &mut wr) != 0
                        && wr.right > wr.left
                        && wr.bottom > wr.top
                        && wr.left < r.right
                        && wr.right > r.left
                        && wr.top < r.bottom
                        && wr.bottom > r.top
                    {
                        let otra = CreateRectRgn(wr.left, wr.top, wr.right, wr.bottom);
                        let res = CombineRgn(region, region, otra, RGN_DIFF);
                        DeleteObject(otra);
                        if res == NULLREGION {
                            tapado = true;
                            break;
                        }
                    }
                }
            }
        }
        h = GetWindow(h, GW_HWNDNEXT);
    }
    DeleteObject(region);
    tapado
}

/// true si Windows informa de un juego o app a pantalla completa, modo presentacion o pantalla bloqueada.
/// Estados: 1 sin pantalla/bloqueada, 2 app a pantalla completa, 3 juego D3D a pantalla completa, 4 presentacion, 7 app de la Tienda.
pub unsafe fn pantalla_completa() -> bool {
    let mut estado: i32 = 5;
    if SHQueryUserNotificationState(&mut estado) == 0 {
        // Con la barra oculta, una ventana maximizada normal (o un editor 3D como Roblox Studio / TeamViewer)
        // llena la pantalla y Windows puede reportar estado 2 o 3; si tiene barra de titulo o marco, no es pantalla completa.
        let h = GetForegroundWindow();
        let maximizada = matches!(estado, 2 | 3) && IsZoomed(h) != 0 && {
            let e = GetWindowLongW(h, GWL_STYLE) as u32;
            e & WS_CAPTION == WS_CAPTION || e & WS_THICKFRAME != 0
        };
        matches!(estado, 1 | 2 | 3 | 4 | 7) && !maximizada
    } else {
        false
    }
}

/// true si la ventana `h` (la que se esta usando) pisa el sitio `r`. El escritorio y la barra no cuentan.
pub unsafe fn ocupa(h: HWND, r: &RECT) -> bool {
    let (mut v, mut b) = (RECT::default(), [0u16; 40]);
    if h.is_null() || IsIconic(h) != 0 || GetWindowRect(h, &mut v) == 0 {
        return false;
    }
    let n = GetClassNameW(h, b.as_mut_ptr(), 40);
    let clase = String::from_utf16_lossy(&b[..n.clamp(0, 40) as usize]);
    if matches!(clase.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "XamlExplorerHostIslandWindow") {
        return false;
    }
    v.left < r.right && v.right > r.left && v.top < r.bottom && v.bottom > r.top
}
