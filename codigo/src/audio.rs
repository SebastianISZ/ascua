//! Volumen general y de cada aplicacion, con la interfaz de sonido publica de Windows (Core Audio), la misma que usa el
//! mezclador del sistema. Sirve igual para la salida de sonido y para el microfono. Solo existe con una ventana que lo muestre.

use crate::com::*;
use crate::programa;
use crate::win::*;
use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr::{null, null_mut};

pub const CLSID_DISPOSITIVOS: Guid = Guid(0xBCDE0395, 0xE52F, 0x467C, [0x8E, 0x3D, 0xC4, 0x57, 0x92, 0x91, 0x69, 0x2E]);
pub const IID_DISPOSITIVOS: Guid = Guid(0xA95664D2, 0x9614, 0x4F35, [0xA7, 0x46, 0xDE, 0x8D, 0xB6, 0x36, 0x17, 0xE6]);
pub const IID_GENERAL: Guid = Guid(0x5CDF2C82, 0x841E, 0x4546, [0x97, 0x22, 0x0C, 0xF7, 0x40, 0x78, 0x22, 0x9A]);
const IID_SESIONES: Guid = Guid(0x77AA99A0, 0x1BD6, 0x484F, [0x8B, 0xC7, 0x2C, 0x65, 0x4C, 0x9A, 0x9B, 0x6F]);
const IID_CONTROL2: Guid = Guid(0xBFB7FF88, 0x7239, 0x4FC9, [0x8F, 0xA2, 0x07, 0xC9, 0x50, 0xBE, 0x9C, 0x6D]);
const IID_VOLUMEN: Guid = Guid(0x87CE5498, 0x68D6, 0x44E5, [0x92, 0x15, 0x6D, 0xA4, 0x7E, 0xF8, 0x83, 0xD8]);
const IID_MEDIDOR: Guid = Guid(0xC02216F6, 0x8C67, 0x4B5B, [0x9D, 0x00, 0xD0, 0x08, 0xE7, 0x3E, 0x00, 0x64]);
/// PKEY_Device_FriendlyName
const NOMBRE_DISPOSITIVO: (Guid, u32) = (Guid(0xA45C254E, 0xDF1C, 0x4EFD, [0x80, 0x20, 0x67, 0xD1, 0x46, 0xA8, 0x50, 0xE0]), 14);
pub const SISTEMA: &str = "Avisos de Windows";
/// Componente web de Windows: quien suena de verdad es la aplicacion que lo abrio (WhatsApp, por ejemplo).
const WEBVIEW: &str = "msedgewebview2.exe";

/// Lo que se maneja: el sonido que sale o el que entra.
pub const SALIDA: u32 = 0;
pub const MICRO: u32 = 1;

/// Una aplicacion: puede tener varias sesiones de sonido (un navegador, una por proceso) y se manejan juntas.
pub struct Canal {
    pub nombre: String,
    /// Ruta del programa (o su nombre en el menu Inicio si es de la Tienda); vacia en los sonidos del sistema o si Windows no la dice.
    pub ruta: String,
    pub vol: f32,
    pub mudo: bool,
    pub(crate) sesiones: Vec<Com>,
    medidores: Vec<Com>,
}

pub struct Audio {
    pub flujo: u32,
    general: Option<Com>,
    medidor: Option<Com>,
    dispositivos: Com,
    pub dispositivo: String,
    pub vol: f32,
    pub mudo: bool,
    pub canales: Vec<Canal>,
    nombres: HashMap<u32, (String, String)>,
    _fin: Fin, // el ultimo: COM se cierra despues de soltar todos los objetos
}

/// Sesion COM del hilo: se cierra al soltarla.
pub struct Fin(bool);
impl Fin {
    pub fn abrir() -> Fin {
        Fin(unsafe { CoInitializeEx(null_mut(), 6) } >= 0)
    }

    /// Para un hilo de trabajo sin ventanas.
    pub fn libre() -> Fin {
        Fin(unsafe { CoInitializeEx(null_mut(), 0) } >= 0)
    }
}
impl Drop for Fin {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() }
        }
    }
}

fn valido(v: f32) -> f32 {
    if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 }
}

pub unsafe fn leer_f32(o: &Com, i: usize) -> f32 {
    let mut v = 0f32;
    let f: unsafe extern "system" fn(Obj, *mut f32) -> i32 = std::mem::transmute(metodo(o.0, i));
    if f(o.0, &mut v) >= 0 { valido(v) } else { 0.0 }
}

pub unsafe fn leer_i32(o: &Com, i: usize) -> Option<i32> {
    let mut v = 0i32;
    let f: unsafe extern "system" fn(Obj, *mut i32) -> i32 = std::mem::transmute(metodo(o.0, i));
    (f(o.0, &mut v) >= 0).then_some(v)
}

pub unsafe fn poner_f32(o: &Com, i: usize, v: f32) {
    let f: unsafe extern "system" fn(Obj, f32, *const c_void) -> i32 = std::mem::transmute(metodo(o.0, i));
    f(o.0, valido(v), null());
}

pub unsafe fn poner_i32(o: &Com, i: usize, v: i32) {
    let f: unsafe extern "system" fn(Obj, i32, *const c_void) -> i32 = std::mem::transmute(metodo(o.0, i));
    f(o.0, v, null());
}

pub unsafe fn activar(dispositivo: &Com, interfaz: &Guid) -> Option<Com> {
    let mut p: Obj = null_mut();
    let f: unsafe extern "system" fn(Obj, *const c_void, u32, *mut c_void, *mut Obj) -> i32 = std::mem::transmute(metodo(dispositivo.0, 3));
    obj(f(dispositivo.0, interfaz.ptr(), 23, null_mut(), &mut p), p)
}

/// Dispositivo predeterminado de ese flujo (multimedia).
pub unsafe fn predeterminado(dispositivos: &Com, flujo: u32) -> Option<Com> {
    let mut p: Obj = null_mut();
    let f: unsafe extern "system" fn(Obj, u32, i32, *mut Obj) -> i32 = std::mem::transmute(metodo(dispositivos.0, 4));
    obj(f(dispositivos.0, flujo, 1, &mut p), p)
}

pub unsafe fn nombre_dispositivo(d: &Com) -> Option<String> {
    let mut p: Obj = null_mut();
    let f: unsafe extern "system" fn(Obj, u32, *mut Obj) -> i32 = std::mem::transmute(metodo(d.0, 4)); // OpenPropertyStore, lectura
    let props = obj(f(d.0, 0, &mut p), p)?;
    let mut v = [0u64; 3]; // PROPVARIANT: tipo en los primeros 16 bits, dato en el segundo bloque
    let f: unsafe extern "system" fn(Obj, *const c_void, *mut c_void) -> i32 = std::mem::transmute(metodo(props.0, 5)); // GetValue
    let r = f(props.0, &NOMBRE_DISPOSITIVO as *const (Guid, u32) as *const c_void, v.as_mut_ptr() as *mut c_void);
    let nombre = (r >= 0 && v[0] as u16 == 31 && v[1] != 0).then(|| texto(v[1] as *const u16, 200));
    PropVariantClear(v.as_mut_ptr() as *mut c_void);
    nombre
}

/// Texto terminado en cero, con un tope por si no terminara.
unsafe fn texto(p: *const u16, tope: usize) -> String {
    let n = (0..tope).take_while(|i| *p.add(*i) != 0).count();
    String::from_utf16_lossy(std::slice::from_raw_parts(p, n))
}

/// Programa que da nombre al sonido del proceso `pid`: sube por los padres mientras sea el componente web.
fn duenio(pid: u32, procesos: &HashMap<u32, (u32, String)>) -> u32 {
    let mut p = pid;
    for _ in 0..8 {
        match procesos.get(&p) {
            Some((padre, exe)) if exe.eq_ignore_ascii_case(WEBVIEW) && procesos.contains_key(padre) => p = *padre,
            _ => break,
        }
    }
    p
}

fn es_webview(ruta: &str) -> bool {
    ruta.rsplit('\\').next().map_or(false, |f| f.eq_ignore_ascii_case(WEBVIEW))
}

unsafe fn lista_procesos() -> HashMap<u32, (u32, String)> {
    let mut m = HashMap::new();
    let foto = CreateToolhelp32Snapshot(2, 0);
    if foto as isize == -1 {
        return m;
    }
    let mut e: PROCESSENTRY32W = std::mem::zeroed();
    e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
    let mut hay = Process32FirstW(foto, &mut e) != 0;
    while hay {
        m.insert(e.th32ProcessID, (e.th32ParentProcessID, texto(e.szExeFile.as_ptr(), 260)));
        hay = Process32NextW(foto, &mut e) != 0;
    }
    CloseHandle(foto);
    m
}

/// Anade a `canales` las aplicaciones con sonido en el dispositivo `d` (una salida o un microfono), ordenadas por nombre.
/// `activas`: solo las que lo estan usando en este momento.
/// None si alguna aplicacion no se pudo leer: en `canales` queda lo que si.
pub unsafe fn leer_canales(d: &Com, activas: bool, nombres: &mut HashMap<u32, (String, String)>, canales: &mut Vec<Canal>) -> Option<()> {
    let gestor = activar(d, &IID_SESIONES)?;
    let mut p: Obj = null_mut();
    let f: unsafe extern "system" fn(Obj, *mut Obj) -> i32 = std::mem::transmute(metodo(gestor.0, 5)); // GetSessionEnumerator
    let lista = obj(f(gestor.0, &mut p), p)?;
    let uno: unsafe extern "system" fn(Obj, i32, *mut Obj) -> i32 = std::mem::transmute(metodo(lista.0, 4)); // GetSession
    let mut procesos: Option<HashMap<u32, (u32, String)>> = None;
    let cuantas = leer_i32(&lista, 3)?;
    let mut completa = cuantas <= 256;
    for i in 0..cuantas.clamp(0, 256) {
        p = null_mut();
        let Some(c) = obj(uno(lista.0, i, &mut p), p).and_then(|s| como(&s, &IID_CONTROL2)) else {
            completa = false;
            continue;
        };
        let estado = leer_i32(&c, 3);
        completa &= estado.is_some();
        if estado == Some(2) || (activas && estado != Some(1)) {
            continue; // sesion terminada o en silencio
        }
        let Some(v) = como(&c, &IID_VOLUMEN) else {
            completa = false;
            continue;
        };
        let sistema: unsafe extern "system" fn(Obj) -> i32 = std::mem::transmute(metodo(c.0, 15)); // IsSystemSoundsSession
        let (nombre, ruta) = if sistema(c.0) == 0 {
            (SISTEMA.to_string(), String::new())
        } else {
            let Some(pid) = leer_i32(&c, 14).map(|p| p as u32) else {
                completa = false;
                continue;
            };
            if !nombres.contains_key(&pid) {
                let propia = programa::ruta_de(pid);
                let quien = match programa::nombre(&propia).filter(|_| !es_webview(&propia)) {
                    Some(n) => (n, propia),
                    // Solo una pieza web de otro programa, o uno sin nombre, necesita la lista de procesos, que es cara.
                    None => {
                        let lista = procesos.get_or_insert_with(|| lista_procesos());
                        let real = duenio(pid, lista);
                        let ruta = programa::ruta_de(real);
                        let exe = lista.get(&real).map(|e| crate::procesos::sin_extension(&e.1)).unwrap_or_else(|| "Aplicación".into());
                        (programa::nombre(&ruta).unwrap_or(exe), ruta)
                    }
                };
                nombres.insert(pid, quien);
            }
            nombres[&pid].clone()
        };
        let medidor = como(&c, &IID_MEDIDOR);
        let (vol, mudo) = (leer_f32(&v, 4), leer_i32(&v, 6) == Some(1));
        match canales.iter_mut().find(|k| k.ruta.eq_ignore_ascii_case(&ruta) && k.nombre == nombre) {
            Some(k) => {
                k.vol = k.vol.max(vol);
                k.mudo &= mudo;
                k.sesiones.push(v);
                k.medidores.extend(medidor);
            }
            None => canales.push(Canal { nombre, ruta, vol, mudo, sesiones: vec![v], medidores: medidor.into_iter().collect() }),
        }
    }
    // Orden fijo por nombre, para que las filas no salten; los sonidos del sistema, al final.
    canales.sort_by_key(|k| (k.nombre == SISTEMA, k.nombre.to_lowercase()));
    completa.then_some(())
}

impl Canal {
    pub fn silenciar(&mut self, m: bool) {
        self.mudo = m;
        self.sesiones.iter().for_each(|s| unsafe { poner_i32(s, 5, m as i32) });
    }
}

impl Audio {
    /// Cuatro aplicaciones inventadas, para las imagenes: nada de lo que suena en este equipo.
    #[cfg(test)]
    pub fn de_muestra(&mut self, salida: &str, nombres: [&str; 4]) {
        (self.dispositivo, self.vol, self.mudo) = (salida.into(), 0.62, false);
        let canal = |(n, (vol, mudo)): (&str, (f32, bool))| Canal { nombre: n.into(), ruta: String::new(), vol, mudo, sesiones: Vec::new(), medidores: Vec::new() };
        self.canales = nombres.into_iter().zip([(0.8, false), (0.55, false), (0.35, false), (0.4, true)]).map(canal).collect();
    }

    pub fn abrir(flujo: u32) -> Option<Audio> {
        unsafe {
            let fin = Fin::abrir();
            let dispositivos = crear(&CLSID_DISPOSITIVOS, &IID_DISPOSITIVOS, 23)?;
            let mut a = Audio { flujo, general: None, medidor: None, dispositivos, dispositivo: String::new(), vol: 0.0, mudo: false, canales: Vec::new(), nombres: HashMap::new(), _fin: fin };
            a.leer();
            Some(a)
        }
    }

    /// Hay un dispositivo de ese flujo.
    pub fn hay(&self) -> bool {
        self.general.is_some()
    }

    /// Relee la salida predeterminada y las aplicaciones: asi se ven los cambios hechos fuera de Ascua.
    pub fn leer(&mut self) {
        unsafe {
            self.canales.clear();
            self.medidor = None;
            let Some(d) = predeterminado(&self.dispositivos, self.flujo) else {
                self.general = None;
                return;
            };
            self.dispositivo = nombre_dispositivo(&d).unwrap_or_else(|| if self.flujo == MICRO { "Micrófono" } else { "Salida de sonido" }.into());
            self.general = activar(&d, &IID_GENERAL);
            self.medidor = activar(&d, &IID_MEDIDOR);
            if let Some(g) = self.general.as_ref() {
                self.vol = leer_f32(g, 9);
                self.mudo = leer_i32(g, 15) == Some(1);
            }
            if self.flujo == MICRO {
                (self.mudo, self.canales) = crate::microfono::repasar(&self.dispositivos, &mut self.nombres);
            } else {
                leer_canales(&d, false, &mut self.nombres, &mut self.canales);
            }
        }
    }

    /// `i`: 0 el volumen general, 1.. las aplicaciones. Mover un volumen silenciado le devuelve el sonido.
    pub fn poner_volumen(&mut self, i: usize, v: f32) {
        let v = valido(v);
        // Con el microfono no: mover su nivel no puede abrirlo sin querer.
        if self.flujo == SALIDA && self.estado(i).map_or(false, |e| e.1) {
            self.poner_mudo(i, false);
        }
        unsafe {
            if i == 0 {
                self.vol = v;
                self.general.iter().for_each(|g| poner_f32(g, 7, v));
            } else if let Some(k) = self.canales.get_mut(i - 1) {
                k.vol = v;
                k.sesiones.iter().for_each(|s| poner_f32(s, 3, v));
            }
        }
    }

    pub fn poner_mudo(&mut self, i: usize, m: bool) {
        unsafe {
            if i == 0 && self.flujo == MICRO {
                if m != self.mudo {
                    self.mudo = crate::microfono::alternar_en(&self.dispositivos, &mut self.nombres, Some(m)).unwrap_or(false);
                }
            } else if i == 0 {
                self.mudo = m;
                self.general.iter().for_each(|g| poner_i32(g, 14, m as i32));
            } else if let Some(k) = self.canales.get_mut(i - 1) {
                k.silenciar(m);
            }
        }
    }

    /// Cuanto suena ahora mismo la fila `i`, de 0 a 1.
    pub fn pico(&self, i: usize) -> f32 {
        let m: &[Com] = if i == 0 { self.medidor.as_slice() } else { self.canales.get(i - 1).map_or(&[], |k| &k.medidores) };
        m.iter().map(|o| unsafe { leer_f32(o, 3) }).fold(0.0, f32::max)
    }

    /// Volumen y silencio de la fila `i`.
    pub fn estado(&self, i: usize) -> Option<(f32, bool)> {
        if i == 0 { self.general.as_ref().map(|_| (self.vol, self.mudo)) } else { self.canales.get(i - 1).map(|k| (k.vol, k.mudo)) }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn una_pieza_web_se_reconoce_por_su_archivo() {
        assert!(es_webview(&format!("C:\\Programas\\{}", WEBVIEW.to_uppercase())));
        assert!(!es_webview("C:\\Programas\\juego.exe") && !es_webview("") && !es_webview("shell:AppsFolder\\Musica!App"));
    }

    #[test]
    fn el_componente_web_toma_el_nombre_de_su_aplicacion() {
        let p = |v: &[(u32, u32, &str)]| v.iter().map(|e| (e.0, (e.1, e.2.to_string()))).collect::<HashMap<_, _>>();
        let m = p(&[(10, 1, "WhatsApp.exe"), (20, 10, "msedgewebview2.exe"), (30, 20, "MSEdgeWebView2.exe"), (40, 1, "Discord.exe")]);
        assert_eq!((duenio(30, &m), duenio(40, &m), duenio(99, &m)), (10, 40, 99));
        // Padre ya cerrado o lista en circulo: no se cuelga.
        assert_eq!(duenio(5, &p(&[(5, 7, "msedgewebview2.exe")])), 5);
        duenio(1, &p(&[(1, 2, "msedgewebview2.exe"), (2, 1, "msedgewebview2.exe")]));
    }

    #[test]
    fn volumenes_raros_quedan_dentro_de_rango() {
        assert_eq!((valido(f32::NAN), valido(-3.0), valido(7.0), valido(0.4)), (0.0, 0.0, 1.0, 0.4));
    }

    /// Diagnostico con el sonido real; mueve los sonidos del sistema un instante y los deja como estaban.
    /// `cargo test --release -- --ignored --nocapture mezcla_real`
    #[test]
    #[ignore]
    fn mezcla_real() {
        let mut a = Audio::abrir(SALIDA).expect("sonido");
        println!("{} {:.0} % mudo={}", a.dispositivo, a.vol * 100.0, a.mudo);
        for k in &a.canales {
            println!("  {:<24} {:3.0} % mudo={} sesiones={} {}", k.nombre, k.vol * 100.0, k.mudo, k.sesiones.len(), k.ruta);
        }
        let i = a.canales.iter().position(|k| k.nombre == SISTEMA).expect("sonidos del sistema") + 1;
        let (v, m) = a.estado(i).unwrap();
        let prueba = if v > 0.5 { v - 0.1 } else { v + 0.1 };
        a.poner_volumen(i, prueba);
        a.leer();
        let leido = a.estado(i).unwrap().0;
        a.poner_mudo(i, !m);
        a.leer();
        let mudo = a.estado(i).unwrap().1;
        a.poner_volumen(i, v);
        a.poner_mudo(i, m);
        a.leer();
        assert!((leido - prueba).abs() < 0.01 && mudo == !m, "leido {leido}, pedido {prueba}");
        assert!((a.estado(i).unwrap().0 - v).abs() < 0.01 && a.estado(i).unwrap().1 == m, "no quedo como estaba");
        for i in 0..=a.canales.len() {
            let p = (0..20).map(|_| { std::thread::sleep(std::time::Duration::from_millis(5)); a.pico(i) }).fold(0.0, f32::max);
            println!("  pico {i}: {:.0} %", p * 100.0);
        }
        let t = std::time::Instant::now();
        (0..20).for_each(|_| a.leer());
        println!("relectura: {:.2} ms", t.elapsed().as_secs_f64() * 50.0);
    }
}
