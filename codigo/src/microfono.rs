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

/// Lo que Ascua recuerda del silencio general.
struct Silencio {
    /// Microfonos que ya estaban en silencio al silenciarlos todos: al volver a abrirlos se dejan como estaban.
    previos: Vec<String>,
    /// Aplicaciones (su ruta) que callo Ascua con el silencio general.
    callados: Vec<String>,
    /// Mientras el silencio general esta pedido: sus microfonos, y si se vio cada uno en silencio desde que se conecto.
    cerrados: Option<Vec<(String, bool)>>,
}
static SILENCIO: Mutex<Silencio> = Mutex::new(Silencio { previos: Vec::new(), callados: Vec::new(), cerrados: None });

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

/// Que hacer con cada microfono (`mudo` ahora) para cerrarlos todos o abrirlos: el silencio que se pone en cada uno.
fn repartir(cerrar: bool, ahora: &[(String, bool)], previos: &mut Vec<String>) -> Vec<bool> {
    if cerrar {
        *previos = ahora.iter().filter(|m| m.1).map(|m| m.0.clone()).collect();
        return vec![true; ahora.len()];
    }
    let antes = std::mem::take(previos);
    let v: Vec<bool> = ahora.iter().map(|m| antes.contains(&m.0)).collect();
    if v.iter().all(|m| *m) { vec![false; ahora.len()] } else { v } // abrir tiene que abrir alguno
}

/// Aplicaciones que usan algun microfono (`activas`: solo las que lo escuchan en este momento) y si se pudieron leer todas.
unsafe fn usos(micros: &[(String, Com, Com)], activas: bool, nombres: &mut Nombres) -> (Vec<Canal>, bool) {
    let (mut v, mut completa) = (Vec::new(), true);
    for (_, d, _) in micros {
        completa &= leer_canales(d, activas, nombres, &mut v).is_some();
    }
    (v, completa)
}

/// El silencio de cada microfono; None si Windows no lo dijo, que no es lo mismo que abierto.
unsafe fn leidos(micros: &[(String, Com, Com)]) -> Vec<(String, Option<bool>)> {
    micros.iter().map(|(id, _, g)| (id.clone(), leer_i32(g, 15).map(|v| v == 1))).collect()
}

fn apagados(ahora: &[(String, Option<bool>)]) -> bool {
    !ahora.is_empty() && ahora.iter().all(|m| m.1 == Some(true))
}

/// Con el silencio general puesto: los microfonos recien conectados que hay que silenciar tambien (su posicion). Si se abrio
/// desde Windows uno que ya estaba silenciado, el silencio general se da por terminado.
fn conciliar(ahora: &[(String, Option<bool>)], e: &mut Silencio) -> Vec<usize> {
    let Some(suyos) = e.cerrados.as_mut() else { return Vec::new() };
    if suyos.iter().any(|s| s.1 && ahora.iter().any(|m| m.0 == s.0 && m.1 == Some(false))) {
        e.cerrados = None;
        return Vec::new();
    }
    let mut faltan = Vec::new();
    for (i, m) in ahora.iter().enumerate() {
        match (suyos.iter().find(|s| s.0 == m.0).map(|s| s.1), m.1) {
            (None, Some(true)) => {
                e.previos.push(m.0.clone()); // llego ya en silencio: se deja asi al abrir
                suyos.push((m.0.clone(), true));
            }
            (_, Some(true)) | (Some(true), None) => {}
            _ => faltan.push(i),
        }
    }
    // Desconectado y de vuelta, hay que volver a verlo en silencio antes de creer que alguien lo abrio a proposito.
    suyos.iter_mut().for_each(|s| s.1 = ahora.iter().any(|m| m.0 == s.0 && (m.1 == Some(true) || s.1 && m.1.is_none())));
    faltan
}

/// Lee los microfonos y silencia los que falten.
unsafe fn poner_al_dia(micros: &[(String, Com, Com)], e: &mut Silencio) -> Vec<(String, Option<bool>)> {
    let ahora = leidos(micros);
    let faltan = conciliar(&ahora, e);
    if faltan.is_empty() {
        return ahora;
    }
    faltan.iter().for_each(|i| poner_i32(&micros[*i].2, 14, 1));
    let ahora = leidos(micros);
    if let Some(suyos) = e.cerrados.as_mut() {
        for m in faltan.iter().map(|i| &ahora[*i]).filter(|m| m.1 == Some(true)) {
            suyos.retain(|s| s.0 != m.0);
            suyos.push((m.0.clone(), true));
        }
    }
    ahora
}

/// Estado de ahora. Con todo en silencio calla tambien a la aplicacion que acaba de abrir el microfono: hay microfonos USB
/// que no hacen caso del silencio general. Al volver a abrirlo (tambien desde Windows) le devuelve la voz.
pub unsafe fn repasar(dispositivos: &Com, nombres: &mut Nombres) -> (bool, Vec<Canal>) {
    let (_, mudo, v) = repasar_con(dispositivos, nombres, &mut SILENCIO.lock().unwrap_or_else(|e| e.into_inner()));
    (mudo, v)
}

unsafe fn repasar_estado(dispositivos: &Com, nombres: &mut Nombres) -> (bool, bool, Vec<Canal>) {
    repasar_con(dispositivos, nombres, &mut SILENCIO.lock().unwrap_or_else(|e| e.into_inner()))
}

/// Con un microfono que no acepta el silencio, nadie oye igualmente si estan calladas todas las que lo usan. Solo vale lo
/// comprobado: sin ninguna a la vista, o con alguna sin leer, no se dice que esta en silencio.
fn sordas(completa: bool, calladas: &[bool]) -> bool {
    completa && !calladas.is_empty() && calladas.iter().all(|c| *c)
}

unsafe fn repasar_con(dispositivos: &Com, nombres: &mut Nombres, e: &mut Silencio) -> (bool, bool, Vec<Canal>) {
    let micros = todos(dispositivos);
    let hay = !micros.is_empty();
    let ahora = poner_al_dia(&micros, e);
    let (mudo, (mut v, completa)) = (apagados(&ahora), usos(&micros, true, nombres));
    let pedido = e.cerrados.is_some();
    let callar = mudo || pedido;
    // Una lectura fallida no devuelve la voz a nadie: tiene que verse un microfono abierto.
    let abierto = !callar && ahora.iter().any(|m| m.1 == Some(false));
    for c in v.iter_mut() {
        let mio = e.callados.contains(&c.ruta);
        if callar && !c.mudo {
            c.silenciar(true);
            if !mio {
                e.callados.push(c.ruta.clone());
            }
        } else if abierto && mio {
            c.silenciar(false);
            e.callados.retain(|r| *r != c.ruta);
        }
    }
    let sesiones: Vec<bool> = if pedido && !mudo { v.iter().flat_map(|c| &c.sesiones).map(|s| leer_i32(s, 6) == Some(1)).collect() } else { Vec::new() };
    (hay, mudo || sordas(completa, &sesiones), v)
}

/// Silencia todos los microfonos o los abre: lo que diga `cerrar` o, sin el, lo contrario de lo que se muestra. Devuelve si quedaron en silencio; None si no hay ninguno.
pub unsafe fn alternar_en(dispositivos: &Com, nombres: &mut Nombres, cerrar: Option<bool>) -> Option<bool> {
    let mut e = SILENCIO.lock().unwrap_or_else(|e| e.into_inner());
    let v = todos(dispositivos);
    if v.is_empty() {
        return None;
    }
    // Lo que se muestra manda: si pone que se oye, pulsar solo puede silenciar.
    let cerrar = cerrar.unwrap_or_else(|| !repasar_con(dispositivos, nombres, &mut e).1);
    let ahora: Vec<(String, bool)> = poner_al_dia(&v, &mut e).into_iter().map(|m| (m.0, m.1 == Some(true))).collect();
    let recordar = (cerrar && e.cerrados.is_some()).then(|| e.previos.clone());
    let nuevo = repartir(cerrar, &ahora, &mut e.previos);
    if let Some(p) = recordar {
        e.previos = p; // ya estaba pedido: los que silencio Ascua no cuentan como silenciados de antes
    }
    v.iter().zip(&nuevo).for_each(|((_, _, g), m)| poner_i32(g, 14, *m as i32));
    let quedo = leidos(&v);
    e.cerrados = cerrar.then(|| quedo.iter().map(|m| (m.0.clone(), m.1 == Some(true))).collect());
    if !cerrar && !apagados(&quedo) && e.callados.is_empty() {
        // Nadie recuerda quien las callo (Ascua se cerro de golpe) y se pidio que se oiga.
        let mut c = usos(&v, true, nombres).0;
        if c.iter().all(|c| c.mudo) {
            c.iter_mut().for_each(|c| c.silenciar(false));
        }
    }
    Some(repasar_con(dispositivos, nombres, &mut e).1) // lo que quedo de verdad (mudo)
}

/// true si Ascua mantiene el silencio general: hay que seguir mirando por si se conecta otro microfono.
pub fn vigilar() -> bool {
    SILENCIO.lock().unwrap_or_else(|e| e.into_inner()).cerrados.is_some()
}

/// Lo mismo, suelto: para el atajo de teclado y el icono.
pub fn alternar() -> Option<bool> {
    unsafe {
        let _fin = Fin::abrir();
        alternar_en(&crear(&CLSID_DISPOSITIVOS, &IID_DISPOSITIVOS, 23)?, &mut HashMap::new(), None)
    }
}

/// Al cerrar Ascua: Windows recuerda el silencio de cada aplicacion, asi que se le quita a las que callo ella.
pub fn soltar() {
    let mios = &mut SILENCIO.lock().unwrap_or_else(|e| e.into_inner()).callados;
    if mios.is_empty() {
        return;
    }
    unsafe {
        let _fin = Fin::abrir();
        let Some(d) = crear(&CLSID_DISPOSITIVOS, &IID_DISPOSITIVOS, 23) else { return };
        usos(&todos(&d), false, &mut HashMap::new()).0.iter_mut().filter(|c| mios.contains(&c.ruta)).for_each(|c| c.silenciar(false));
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

const REPASO_MS: u64 = 500;

/// Mira cada medio segundo quien usa el microfono, en su propio hilo. No se puede esperar un aviso: Windows solo avisa por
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
                let (hay, mudo, v) = repasar_estado(&d, &mut nombres);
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
        assert_eq!(repartir(true, &m(&[("a", false), ("b", true)]), &mut p), [true, true]);
        assert_eq!(p, ["b"]);
        assert_eq!(repartir(false, &m(&[("a", true), ("b", true)]), &mut p), [false, true]);
        // Tras reiniciar Ascua, o si solo queda el que ya estaba en silencio: se abren.
        assert_eq!(repartir(false, &m(&[("a", true), ("b", true)]), &mut p), [false, false]);
        p = vec!["b".into()];
        assert_eq!(repartir(false, &m(&[("b", true)]), &mut p), [false]);
        assert!(repartir(false, &[], &mut p).is_empty());
    }

    /// Con todo en silencio, conectar otro microfono lo dejaba abierto y devolvia la voz a las aplicaciones.
    #[test]
    fn un_microfono_nuevo_no_rompe_el_silencio_general() {
        let m = |v: &[(&str, Option<bool>)]| v.iter().map(|x| (x.0.to_string(), x.1)).collect::<Vec<_>>();
        let mut e = Silencio { previos: Vec::new(), callados: Vec::new(), cerrados: None };
        assert!(conciliar(&m(&[("a", Some(false))]), &mut e).is_empty(), "sin silencio pedido no toca nada");
        e.cerrados = Some(vec![("a".into(), true)]);
        assert_eq!(conciliar(&m(&[("a", Some(true)), ("b", Some(false)), ("c", None), ("d", Some(true))]), &mut e), [1, 2]);
        assert_eq!((e.previos.as_slice(), e.cerrados.is_some()), (["d".to_string()].as_slice(), true));
        // No poder leerlo no es estar abierto; desconectado y de vuelta, se silencia otra vez.
        assert!(conciliar(&m(&[("a", None)]), &mut e).is_empty() && e.cerrados.is_some());
        assert!(conciliar(&[], &mut e).is_empty());
        assert_eq!(conciliar(&m(&[("a", None)]), &mut e), [0], "de vuelta y sin poder leerlo: se insiste");
        assert_eq!(conciliar(&m(&[("a", Some(false))]), &mut e), [0]);
        assert_eq!(conciliar(&m(&[("a", Some(false))]), &mut e), [0], "no acepta el silencio: sigue pedido");
        assert!(conciliar(&m(&[("a", Some(true))]), &mut e).is_empty() && e.cerrados.is_some());
        // Abierto desde Windows: la persona manda.
        assert!(conciliar(&m(&[("a", Some(false))]), &mut e).is_empty() && e.cerrados.is_none());
    }

    #[test]
    fn sin_comprobarlo_no_se_dice_que_esta_en_silencio() {
        assert!(sordas(true, &[true, true]));
        assert!(!sordas(true, &[]) && !sordas(false, &[true]) && !sordas(true, &[true, false]));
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
