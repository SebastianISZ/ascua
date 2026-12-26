//! Quien es un programa: su ruta, su nombre para mostrar y su icono. Solo lee, con permisos minimos.
//! Las aplicaciones de la Tienda no llevan el nombre ni el icono en el .exe: se piden por su entrada del menu Inicio.

use crate::com::*;
use crate::win::*;
use std::ffi::c_void;
use std::ptr::null_mut;

const TIENDA: &str = "shell:AppsFolder\\";
const IID_ELEMENTO: Guid = Guid(0x43826D1E, 0xE718, 0x42EE, [0xBC, 0x55, 0xA1, 0xE2, 0x61, 0xC3, 0x7B, 0xFE]);
const IID_IMAGEN: Guid = Guid(0xBCC18B79, 0xBA16, 0x442F, [0x80, 0xC4, 0x8A, 0x59, 0xC3, 0x0C, 0x46, 0x3B]);

/// Ruta del ejecutable de `pid`, o su entrada del menu Inicio si es una aplicacion de la Tienda. Vacia si no se puede saber.
pub unsafe fn ruta_de(pid: u32) -> String {
    let h = OpenProcess(0x1000, 0, pid); // PROCESS_QUERY_LIMITED_INFORMATION
    if h.is_null() {
        return String::new();
    }
    let mut b = [0u16; 1024];
    let mut n = b.len() as u32;
    let texto = |b: &[u16], n: u32| String::from_utf16_lossy(&b[..(n as usize).min(b.len())]);
    let r = if GetApplicationUserModelId(h, &mut n, b.as_mut_ptr()) == 0 && n > 1 {
        format!("{TIENDA}{}", texto(&b, n - 1)) // cuenta el cero final
    } else {
        n = b.len() as u32;
        if QueryFullProcessImageNameW(h, 0, b.as_mut_ptr(), &mut n) != 0 { texto(&b, n) } else { String::new() }
    };
    CloseHandle(h);
    r
}

unsafe fn elemento(ruta: &str, interfaz: &Guid) -> Option<Com> {
    let mut p: Obj = null_mut();
    let r = SHCreateItemFromParsingName(w(ruta).as_ptr(), null_mut(), interfaz.ptr(), &mut p);
    obj(r, p)
}

///
/// Leerlo del disco cuesta varios milisegundos y se pide cada vez que se abre la isla o el mezclador: se recuerda.
pub unsafe fn nombre(ruta: &str) -> Option<String> {
    static YA: std::sync::Mutex<Vec<(String, String)>> = std::sync::Mutex::new(Vec::new());
    if let Some((_, n)) = YA.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|p| p.0 == ruta) {
        return Some(n.clone());
    }
    let n = leer_nombre(ruta)?; // un fallo no se recuerda: puede ser pasajero
    let mut ya = YA.lock().unwrap_or_else(|e| e.into_inner());
    if ya.len() >= 64 {
        ya.remove(0);
    }
    ya.push((ruta.to_string(), n.clone()));
    Some(n)
}

unsafe fn leer_nombre(ruta: &str) -> Option<String> {
    if !ruta.starts_with(TIENDA) {
        return if ruta.is_empty() { None } else { descripcion(ruta) };
    }
    let e = elemento(ruta, &IID_ELEMENTO)?;
    let mut p: *mut u16 = null_mut();
    let f: unsafe extern "system" fn(Obj, i32, *mut *mut u16) -> i32 = std::mem::transmute(metodo(e.0, 5)); // GetDisplayName, normal
    if f(e.0, 0, &mut p) < 0 || p.is_null() {
        return None;
    }
    let n = (0..200).take_while(|i| *p.add(*i) != 0).count();
    let t = String::from_utf16_lossy(std::slice::from_raw_parts(p, n));
    CoTaskMemFree(p as *mut c_void);
    (!t.trim().is_empty()).then_some(t)
}

/// Icono de `lado` x `lado` pixeles, ARGB premultiplicado. Se recuerda en una cache acotada para no leer del disco al abrir el mezclador.
pub unsafe fn icono(ruta: &str, lado: i32) -> Option<Vec<u32>> {
    if ruta.is_empty() || !(1..=512).contains(&lado) {
        return None;
    }
    static ICONOS: std::sync::Mutex<Vec<((String, i32), Vec<u32>)>> = std::sync::Mutex::new(Vec::new());
    if let Some((_, px)) = ICONOS.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|((r, l), _)| *l == lado && r == ruta) {
        return Some(px.clone());
    }
    let e = elemento(ruta, &IID_IMAGEN)?;
    let mut bmp: HGDIOBJ = null_mut();
    let f: unsafe extern "system" fn(Obj, SIZE, i32, *mut HGDIOBJ) -> i32 = std::mem::transmute(metodo(e.0, 3)); // GetImage
    if f(e.0, SIZE { cx: lado, cy: lado }, 4, &mut bmp) < 0 || bmp.is_null() {
        return None; // 4: solo el icono, nunca una miniatura
    }
    let mut info = BITMAPINFO::default();
    info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    let dc = CreateCompatibleDC(null_mut());
    let mut v = None;
    // Primero el tamano real, que puede ser menor que el pedido.
    if GetDIBits(dc, bmp, 0, 0, null_mut(), &mut info, 0) != 0 {
        let (an, al) = (info.bmiHeader.biWidth, info.bmiHeader.biHeight.abs());
        if (1..=lado).contains(&an) && (1..=lado).contains(&al) {
            info = BITMAPINFO::default();
            info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            (info.bmiHeader.biWidth, info.bmiHeader.biHeight) = (an, -al);
            (info.bmiHeader.biPlanes, info.bmiHeader.biBitCount) = (1, 32);
            let mut px = vec![0u32; (an * al) as usize];
            if GetDIBits(dc, bmp, 0, al as u32, px.as_mut_ptr() as *mut c_void, &mut info, 0) == al {
                v = Some(centrar(&px, an as usize, al as usize, lado as usize));
            }
        }
    }
    DeleteDC(dc);
    DeleteObject(bmp);
    if let Some(ref px) = v {
        let mut ya = ICONOS.lock().unwrap_or_else(|e| e.into_inner());
        if ya.len() >= 32 {
            ya.remove(0);
        }
        ya.push(((ruta.to_string(), lado), px.clone()));
    }
    v
}

/// Coloca la imagen en el centro de un cuadrado transparente. Windows las entrega de tres formas: sin transparencia
/// (pasan a opacas), premultiplicadas, o con el color entero aunque el pixel sea transparente (se premultiplican).
fn centrar(px: &[u32], an: usize, al: usize, lado: usize) -> Vec<u32> {
    let opaca = if px.iter().all(|p| p >> 24 == 0) { 0xFF00_0000 } else { 0 };
    let entero = opaca == 0 && px.iter().any(|p| [16, 8, 0].iter().any(|d| (p >> d) & 255 > p >> 24));
    let mut v = vec![0; lado * lado];
    for (y, fila) in px.chunks_exact(an).take(al).enumerate() {
        for (x, p) in fila.iter().enumerate() {
            let a = p >> 24;
            let q = if entero { [16, 8, 0].iter().fold(a << 24, |s, d| s | ((((p >> d) & 255) * a + 127) / 255) << d) } else { p | opaca };
            v[(y + (lado - al) / 2) * lado + x + (lado - an) / 2] = q;
        }
    }
    v
}

/// Nombre que el programa declara de si mismo ("Microsoft Edge"). Los datos son del archivo: se comprueban los limites.
unsafe fn descripcion(ruta: &str) -> Option<String> {
    let r = w(ruta);
    let mut nada = 0u32;
    let tam = GetFileVersionInfoSizeW(r.as_ptr(), &mut nada) as usize;
    if tam == 0 || tam > 1 << 20 {
        return None;
    }
    let mut datos = vec![0u16; tam / 2 + 1];
    if GetFileVersionInfoW(r.as_ptr(), 0, tam as u32, datos.as_mut_ptr() as *mut c_void) == 0 {
        return None;
    }
    let (ini, fin) = (datos.as_ptr() as usize, datos.as_ptr() as usize + tam);
    let valor = |clave: &str| -> Option<&[u16]> {
        let (mut p, mut n): (*mut c_void, u32) = (null_mut(), 0);
        let ok = VerQueryValueW(datos.as_ptr() as *const c_void, w(clave).as_ptr(), &mut p, &mut n) != 0;
        let (d, n) = (p as usize, n as usize);
        (ok && n > 0 && d >= ini && d % 2 == 0 && d.checked_add(n * 2).map_or(false, |f| f <= fin)).then(|| std::slice::from_raw_parts(p as *const u16, n))
    };
    // La tabla de idiomas mide bytes: con 4 basta el primer par (idioma, pagina de codigos).
    let (mut p, mut n): (*mut c_void, u32) = (null_mut(), 0);
    let hay = VerQueryValueW(datos.as_ptr() as *const c_void, w("\\VarFileInfo\\Translation").as_ptr(), &mut p, &mut n) != 0;
    if !hay || n < 4 || (p as usize) < ini || p as usize + 4 > fin || p as usize % 2 != 0 {
        return None;
    }
    let par = std::slice::from_raw_parts(p as *const u16, 2);
    // Unos programas solo rellenan la descripcion y otros solo el producto.
    ["FileDescription", "ProductName"].iter().find_map(|campo| {
        let t = String::from_utf16_lossy(valor(&format!("\\StringFileInfo\\{:04x}{:04x}\\{campo}", par[0], par[1]))?);
        let t = t.trim_matches(|c: char| c.is_whitespace() || c.is_control()).trim_end_matches(".Root");
        (!t.is_empty()).then(|| t.chars().filter(|c| !c.is_control()).take(80).collect())
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_programas_dicen_su_nombre_y_un_archivo_cualquiera_no_rompe_nada() {
        unsafe {
            assert!(descripcion("C:\\Windows\\explorer.exe").is_some());
            assert!(descripcion("C:\\Windows\\win.ini").is_none() && descripcion("").is_none());
        }
    }

    #[test]
    fn los_iconos_llegan_con_dibujo_y_un_archivo_inexistente_no_rompe_nada() {
        unsafe {
            CoInitializeEx(null_mut(), 6);
            let v = icono("C:\\Windows\\explorer.exe", 28).expect("icono");
            assert!(v.len() == 28 * 28 && v.iter().filter(|p| **p >> 24 > 200).count() > 100);
            assert!(icono("C:\\no\\existe.exe", 28).is_none() && icono("", 28).is_none() && icono("C:\\Windows\\explorer.exe", 0).is_none());
        }
    }

    #[test]
    fn un_icono_menor_queda_centrado() {
        let v = centrar(&[0x112233; 2], 2, 1, 4);
        assert_eq!(centrar(&[0x00FF_FFFF, 0x80FF_0000], 2, 1, 2)[..2], [0, 0x8080_0000], "color entero: se premultiplica");
        assert_eq!(centrar(&[0, 0x8080_0000], 2, 1, 2)[..2], [0, 0x8080_0000], "ya premultiplicada: no se toca");
        assert_eq!(v.iter().enumerate().filter(|e| *e.1 == 0xFF11_2233).map(|e| e.0).collect::<Vec<_>>(), [5, 6]);
    }
}
