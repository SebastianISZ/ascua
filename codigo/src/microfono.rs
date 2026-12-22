//! Microfonos: silenciarlos todos a la vez, ver que aplicaciones los estan usando y silenciar una sola. Usa los ajustes
//! publicos de sonido de Windows, los mismos que muestra Configuracion: Ascua nunca abre el microfono ni recibe su sonido.

use crate::audio::*;
use crate::com::*;
use crate::win::*;
use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Programa de cada proceso, para no preguntarlo cada vez.
pub type Nombres = HashMap<u32, (String, String)>;

/// Microfonos que ya estaban en silencio al silenciarlos todos: al volver a abrirlos se dejan como estaban.
static PREVIOS: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// Aplicaciones (su ruta) que callo Ascua con el silencio general.
static CALLADAS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Los microfonos conectados: identificador y su control general.
unsafe fn todos(dispositivos: &Com) -> Vec<(String, Com, Com)> {
    let mut p: Obj = null_mut();
    let f: unsafe extern "system" fn(Obj, i32, u32, *mut Obj) -> i32 = std::mem::transmute(metodo(dispositivos.0, 3)); // EnumAudioEndpoints: captura, activos
    let Some(lista) = obj(f(dispositivos.0, 1, 1, &mut p), p) else { return Vec::new() };
    let uno: unsafe extern "system" fn(Obj, u32, *mut Obj) -> i32 = std::mem::transmute(metodo(lista.0, 4));
    (0..leer_i32(&lista, 3).unwrap_or(0).clamp(0, 64) as u32)
        .filter_map(|i| {
            let mut p: Obj = null_mut();
            let d = obj(uno(lista.0, i, &mut p), p)?;
            let g = activar(&d, &IID_GENERAL)?;
            Some((identificador(&d), d, g))
        })
        .collect()
}

unsafe fn identificador(d: &Com) -> String {
    let mut p: *mut u16 = null_mut();
    let f: unsafe extern "system" fn(Obj, *mut *mut u16) -> i32 = std::mem::transmute(metodo(d.0, 5)); // GetId
    if f(d.0, &mut p) < 0 || p.is_null() {
        return String::new();
    }
    let n = (0..512).take_while(|i| *p.add(*i) != 0).count();
    let t = String::from_utf16_lossy(std::slice::from_raw_parts(p, n));
    CoTaskMemFree(p as *mut c_void);
    t
}

/// Que hacer con cada microfono (`mudo` ahora) para alternarlos todos: el silencio que se pone en cada uno.
fn repartir(ahora: &[(String, bool)], previos: &mut Vec<String>) -> Vec<bool> {
    if ahora.iter().any(|m| !m.1) {
        *previos = ahora.iter().filter(|m| m.1).map(|m| m.0.clone()).collect();
        return vec![true; ahora.len()];
    }
    let antes = std::mem::take(previos);
    let v: Vec<bool> = ahora.iter().map(|m| antes.contains(&m.0)).collect();
    if v.iter().all(|m| *m) { vec![false; ahora.len()] } else { v } // abrir tiene que abrir alguno
}

/// Aplicaciones que usan algun microfono; `activas`: solo las que lo escuchan en este momento.
unsafe fn usos(micros: &[(String, Com, Com)], activas: bool, nombres: &mut Nombres) -> Vec<Canal> {
    let mut v = Vec::new();
    for (_, d, _) in micros {
        leer_canales(d, activas, nombres, &mut v);
    }
    v
}

fn apagados(micros: &[(String, Com, Com)]) -> bool {
    !micros.is_empty() && micros.iter().all(|(_, _, g)| unsafe { leer_i32(g, 15) } == Some(1))
}

/// Estado de ahora. Con todo en silencio calla tambien a la aplicacion que acaba de abrir el microfono: hay microfonos USB
/// que no hacen caso del silencio general. Al volver a abrirlo (tambien desde Windows) le devuelve la voz.
pub unsafe fn repasar(dispositivos: &Com, nombres: &mut Nombres) -> (bool, Vec<Canal>) {
    let micros = todos(dispositivos);
    let (mudo, mut v) = (apagados(&micros), usos(&micros, true, nombres));
    let mut mios = CALLADAS.lock().unwrap_or_else(|e| e.into_inner());
    for c in v.iter_mut() {
        let mio = mios.contains(&c.ruta);
        if mudo && !c.mudo {
            c.silenciar(true);
            if !mio {
                mios.push(c.ruta.clone());
            }
        } else if !mudo && mio {
            c.silenciar(false);
            mios.retain(|r| *r != c.ruta);
        }
    }
    (mudo, v)
}

/// Silencia todos los microfonos o los abre. Devuelve si quedaron en silencio; None si no hay ninguno.
pub unsafe fn alternar_en(dispositivos: &Com, nombres: &mut Nombres) -> Option<bool> {
    let v = todos(dispositivos);
    if v.is_empty() {
        return None;
    }
    let ahora: Vec<(String, bool)> = v.iter().map(|(id, _, g)| (id.clone(), leer_i32(g, 15) == Some(1))).collect();
    let nuevo = repartir(&ahora, &mut PREVIOS.lock().unwrap_or_else(|e| e.into_inner()));
    v.iter().zip(&nuevo).for_each(|((_, _, g), m)| poner_i32(g, 14, *m as i32));
    // Se dice lo que quedo de verdad, no lo que se pidio.
    let mudo = apagados(&v);
    if !mudo && CALLADAS.lock().unwrap_or_else(|e| e.into_inner()).is_empty() {
        // Nadie recuerda quien las callo (Ascua se cerro de golpe) y se pidio que se oiga.
        let mut c = usos(&v, true, nombres);
        if c.iter().all(|c| c.mudo) {
            c.iter_mut().for_each(|c| c.silenciar(false));
        }
    }
    repasar(dispositivos, nombres);
    Some(mudo)
}

/// Lo mismo, suelto: para el atajo de teclado y el icono.
pub fn alternar() -> Option<bool> {
    unsafe {
        let _fin = Fin::abrir();
        alternar_en(&crear(&CLSID_DISPOSITIVOS, &IID_DISPOSITIVOS, 23)?, &mut HashMap::new())
    }
}

/// Al cerrar Ascua: Windows recuerda el silencio de cada aplicacion, asi que se le quita a las que callo ella.
pub fn soltar() {
    let mut mios = CALLADAS.lock().unwrap_or_else(|e| e.into_inner());
    if mios.is_empty() {
        return;
    }
    unsafe {
        let _fin = Fin::abrir();
        let Some(d) = crear(&CLSID_DISPOSITIVOS, &IID_DISPOSITIVOS, 23) else { return };
        usos(&todos(&d), false, &mut HashMap::new()).iter_mut().filter(|c| mios.contains(&c.ruta)).for_each(|c| c.silenciar(false));
        mios.clear();
    }
}

/// Lo que se cuenta del microfono en el icono y en la isla.
#[derive(Clone, PartialEq, Default, Debug)]
pub struct Uso {
    pub hay: bool,
    pub mudo: bool,
    /// Nombres de las aplicaciones que lo usan.
    pub apps: Vec<String>,
}

impl Uso {
    /// «Lo usa Discord», «Lo usan Discord y 2 más»...
    pub fn texto(&self) -> String {
        let t = crate::idioma::t;
        match (self.hay, self.mudo, self.apps.as_slice()) {
            (false, ..) => t("No hay micrófono").into(),
            (_, true, _) => t("Silenciado: nadie te oye").into(),
            (_, _, []) => t("Nadie lo está usando").into(),
            (_, _, [a]) => t("Lo usa {a}").replace("{a}", t(a)),
            (_, _, [a, b]) => t("Lo usan {a} y {b}").replace("{a}", t(a)).replace("{b}", t(b)),
            (_, _, [a, r @ ..]) => t("Lo usan {a} y {n} más").replace("{a}", t(a)).replace("{n}", &r.len().to_string()),
        }
    }
}

const REPASO_MS: u64 = 2000;

/// Mira cada dos segundos quien usa el microfono, en su propio hilo. No se puede esperar un aviso: Windows solo avisa por
/// dispositivo y sesion, y el registro donde lo apuntaba dejo de actualizarse en Windows 11 (compilacion 26300).
pub struct Vigia {
    pedir: Sender<()>,
    ultimo: Arc<Mutex<Uso>>,
}

impl Vigia {
    /// Avisa a la ventana `h` con el mensaje `m` cuando algo cambia.
    pub fn nueva(h: HWND, m: u32) -> Vigia {
        let (pedir, llegan) = channel();
        let ultimo = Arc::new(Mutex::new(Uso::default()));
        let (sale, h) = (ultimo.clone(), h as usize);
        std::thread::spawn(move || unsafe {
            let _fin = Fin::libre();
            let Some(d) = crear(&CLSID_DISPOSITIVOS, &IID_DISPOSITIVOS, 23) else { return };
            let mut nombres = HashMap::new();
            loop {
                let hay = !todos(&d).is_empty();
                let (mudo, v) = repasar(&d, &mut nombres);
                if v.is_empty() {
                    nombres.clear(); // Windows reutiliza los numeros de proceso
                }
                let nuevo = Uso { hay, mudo, apps: v.into_iter().map(|c| c.nombre).collect() };
                let mut u = sale.lock().unwrap_or_else(|e| e.into_inner());
                if *u != nuevo {
                    *u = nuevo;
                    PostMessageW(h as HWND, m, 0, 0);
                }
                drop(u);
                if llegan.recv_timeout(Duration::from_millis(REPASO_MS)) == Err(RecvTimeoutError::Disconnected) {
                    return;
                }
                while llegan.try_recv().is_ok() {}
            }
        });
        Vigia { pedir, ultimo }
    }

    pub fn uso(&self) -> Uso {
        self.ultimo.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Vuelve a mirar ya.
    pub fn repasar(&self) {
        let _ = self.pedir.send(());
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn silenciar_todo_y_volver_deja_cada_uno_como_estaba() {
        let m = |v: &[(&str, bool)]| v.iter().map(|x| (x.0.to_string(), x.1)).collect::<Vec<_>>();
        let mut p = Vec::new();
        assert_eq!(repartir(&m(&[("a", false), ("b", true)]), &mut p), [true, true]);
        assert_eq!(p, ["b"]);
        assert_eq!(repartir(&m(&[("a", true), ("b", true)]), &mut p), [false, true]);
        // Tras reiniciar Ascua, o si solo queda el que ya estaba en silencio: se abren.
        assert_eq!(repartir(&m(&[("a", true), ("b", true)]), &mut p), [false, false]);
        p = vec!["b".into()];
        assert_eq!(repartir(&m(&[("b", true)]), &mut p), [false]);
        assert!(repartir(&[], &mut p).is_empty());
    }

    #[test]
    fn dice_quien_usa_el_microfono() {
        let u = |hay, mudo, a: &[&str]| Uso { hay, mudo, apps: a.iter().map(|s| s.to_string()).collect() }.texto();
        assert_eq!(u(true, false, &["Discord"]), "Lo usa Discord");
        assert_eq!(u(true, false, &["Discord", "OBS"]), "Lo usan Discord y OBS");
        assert_eq!(u(true, false, &["Discord", "OBS", "Zoom"]), "Lo usan Discord y 2 más");
        assert_eq!((u(true, true, &["Discord"]), u(false, false, &[])), ("Silenciado: nadie te oye".into(), "No hay micrófono".into()));
    }

    /// Silencia y vuelve a abrir los microfonos de verdad, un instante: `cargo test --release -- --ignored --nocapture microfono_real`
    #[test]
    #[ignore = "silencia los microfonos un instante"]
    fn microfono_real() {
        let mut m = Audio::abrir(MICRO).expect("sonido");
        println!("hay={} mudo={} vol={} «{}» usandolo={:?}", m.hay(), m.mudo, m.vol, m.dispositivo, m.canales.iter().map(|c| (&c.nombre, c.mudo)).collect::<Vec<_>>());
        let antes = m.mudo;
        assert_eq!(alternar(), Some(!antes));
        m.leer();
        assert_eq!(m.mudo, !antes);
        m.poner_mudo(0, antes);
        m.leer();
        assert_eq!(m.mudo, antes);
        unsafe {
            let d = crear(&CLSID_DISPOSITIVOS, &IID_DISPOSITIVOS, 23).unwrap();
            let mut n = HashMap::new();
            let t = std::time::Instant::now();
            (0..50).for_each(|_| drop(repasar(&d, &mut n)));
            println!("repaso: {:.2} ms", t.elapsed().as_secs_f64() * 20.0);
        }
    }
}
