//! Lectura de datos reales con los contadores de rendimiento de Windows (PDH).
//! Un solo mecanismo para CPU, GPU, disco y red; los procesos van aparte (procesos.rs); memoria y espacio de disco por kernel32.

use crate::win::*;
use std::collections::HashMap;

/// Una unidad de disco del equipo.
#[derive(Default, Debug, Clone, PartialEq)]
pub struct Disco {
    pub letra: char,
    pub usado: u64,
    pub total: u64,
    pub temp: f64,        // 0 si no hay dato
    pub vida: Option<u8>, // vida restante segun su registro SMART (NVMe)
}

impl Disco {
    pub fn lleno(&self) -> f64 {
        if self.total > 0 { self.usado as f64 / self.total as f64 * 100.0 } else { 0.0 }
    }

    /// Lee el espacio; false si la unidad no responde (cifrada y cerrada, o recien quitada).
    fn medir(&mut self) -> bool {
        let (mut mio, mut total, mut libre) = (0u64, 0u64, 0u64);
        let bien = unsafe { GetDiskFreeSpaceExW(w(&format!("{}:\\", self.letra)).as_ptr(), &mut mio, &mut total, &mut libre) } != 0 && total > 0;
        if bien {
            (self.total, self.usado) = (total, total.saturating_sub(libre)); // con cuotas, `total` puede ser menor que `libre`
        }
        bien
    }
}

/// Mas de estos no caben en el Mirador.
const MAX_DISCOS: usize = 6;

/// Discos fijos del equipo con su espacio, por orden de letra. No cuenta memorias USB, unidades de red ni lectores.
pub fn discos() -> Vec<Disco> {
    let m = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|i| m >> i & 1 == 1)
        .map(|i| (b'A' + i) as char)
        .filter(|l| unsafe { GetDriveTypeW(w(&format!("{l}:\\")).as_ptr()) } == 3)
        .filter_map(|letra| {
            let mut d = Disco { letra, ..Default::default() };
            d.medir().then_some(d)
        })
        .take(MAX_DISCOS)
        .collect()
}

#[derive(Default, Debug, Clone, Copy, PartialEq)]
pub struct Bateria {
    pub pct: u8,
    pub enchufada: bool,
    /// Minutos que quedan segun Windows; None mientras lo calcula o enchufada.
    pub minutos: Option<u32>,
}

fn de_estado(e: &SYSTEM_POWER_STATUS) -> Option<Bateria> {
    // 128: sin bateria; 255: Windows no lo sabe.
    if e.marcas & 128 != 0 || e.porcentaje > 100 {
        return None;
    }
    let enchufada = e.corriente == 1;
    Some(Bateria { pct: e.porcentaje, enchufada, minutos: (!enchufada && e.segundos != u32::MAX).then_some(e.segundos / 60) })
}

/// None en un equipo sin bateria.
pub fn bateria() -> Option<Bateria> {
    let mut e = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut e) } == 0 { None } else { de_estado(&e) }
}

#[derive(Default, Debug, Clone)]
pub struct Muestra {
    pub cpu_total: f64,        // % Processor Utility (el mismo criterio del Administrador de tareas)
    pub cpu_tiempo: f64,       // % Processor Time (el criterio clasico, el que usa Rainmeter)
    pub hilos: Vec<f64>,       // uso por procesador logico
    pub mem_usada: u64,
    pub mem_total: u64,
    pub discos: Vec<Disco>,
    pub bateria: Option<Bateria>,
    pub disco_lectura: f64,    // bytes/s
    pub disco_escritura: f64,  // bytes/s
    pub red_baja: f64,         // bytes/s
    pub red_sube: f64,         // bytes/s
    pub gpu: f64,              // % del motor mas cargado (criterio del Administrador de tareas)
    pub gpu_suma: f64,         // % suma de todos los motores (lo que daba UsageMonitor)
    pub procesos: Vec<(String, f64)>,
    pub cpu_mhz: f64,          // frecuencia real media (contador Actual Frequency); 0 si no hay dato
    pub cpu_w: f64,            // potencia del paquete del procesador en vatios (RAPL via Energy Meter); 0 si no hay dato
    pub gpu_temp: f64,         // temperatura de la GPU en grados (D3DKMT, sin controladores propios); 0 si no hay dato
    pub cpu_temp: f64,         // Tctl (placa o HWiNFO); si no, media de nucleos de AMD; 0 si no hay dato
    pub cpu_temp_media: bool,  // true cuando `cpu_temp` es la media de nucleos y no la Tctl
    pub cpu_rpm: f64,          // ventilador del procesador (placa o HWiNFO); 0 si no hay dato
}

#[repr(C)]
struct KmtEnum {
    num: u32,
    adaptadores: *mut KmtAdaptador,
}
#[repr(C)]
#[derive(Clone, Copy)]
struct KmtAdaptador {
    h: u32,
    luid_bajo: u32,
    luid_alto: i32,
    fuentes: u32,
    mover: i32,
}
#[repr(C)]
struct KmtConsulta {
    h: u32,
    tipo: u32,
    datos: *mut std::ffi::c_void,
    tam: u32,
}
#[repr(C)]
#[derive(Default)]
struct KmtRendimiento {
    indice: u32,
    mem_frec: u64,
    mem_frec_max: u64,
    mem_frec_oc: u64,
    mem_ancho: u64,
    pcie_ancho: u64,
    ventilador: u32,
    potencia: u32,
    temperatura: u32,
    forzar: u8,
}
#[repr(C)]
struct KmtCerrar {
    h: u32,
}
#[link(name = "gdi32")]
extern "system" {
    fn D3DKMTEnumAdapters2(e: *mut KmtEnum) -> i32;
    fn D3DKMTQueryAdapterInfo(q: *mut KmtConsulta) -> i32;
    fn D3DKMTCloseAdapter(c: *mut KmtCerrar) -> i32;
}

/// Temperatura de la GPU en grados: la misma fuente que usa el Administrador de tareas (datos de rendimiento del adaptador
/// que publica el controlador de pantalla). Devuelve la mayor de los adaptadores que la informan y cuantos son.
pub fn gpu_temperatura() -> (f64, u32) {
    unsafe {
        let mut e = KmtEnum { num: 0, adaptadores: std::ptr::null_mut() };
        if D3DKMTEnumAdapters2(&mut e) != 0 || e.num == 0 || e.num > 64 {
            return (0.0, 0);
        }
        let mut v = vec![KmtAdaptador { h: 0, luid_bajo: 0, luid_alto: 0, fuentes: 0, mover: 0 }; e.num as usize];
        e.adaptadores = v.as_mut_ptr();
        if D3DKMTEnumAdapters2(&mut e) != 0 {
            return (0.0, 0);
        }
        let mut mejor = 0.0f64;
        let mut graficas = 0;
        for a in v.iter().take(e.num as usize) {
            let mut p = KmtRendimiento::default();
            let mut q = KmtConsulta { h: a.h, tipo: 62, datos: &mut p as *mut KmtRendimiento as *mut std::ffi::c_void, tam: std::mem::size_of::<KmtRendimiento>() as u32 };
            if D3DKMTQueryAdapterInfo(&mut q) == 0 && p.temperatura > 0 && p.temperatura < 1500 {
                mejor = mejor.max(p.temperatura as f64 / 10.0);
                graficas += 1;
            }
            let mut c = KmtCerrar { h: a.h };
            D3DKMTCloseAdapter(&mut c);
        }
        (mejor, graficas)
    }
}

/// Uso de la grafica con el criterio del Administrador de tareas: se suma lo que cada proceso usa de UN motor y manda
/// el motor mas cargado. Agrupar por tipo de motor inflaba la cifra en adaptadores con varios motores iguales.
fn motor_mas_cargado(instancias: &[(String, f64)]) -> f64 {
    let mut por_motor: HashMap<&str, f64> = HashMap::new();
    for (nombre, v) in instancias {
        let motor = nombre.split_once("_luid_").map_or(nombre.as_str(), |x| x.1);
        *por_motor.entry(motor).or_insert(0.0) += v;
    }
    por_motor.values().cloned().fold(0.0, f64::max).min(100.0)
}

unsafe fn leer_nombre(p: *const u16) -> String {
    if p.is_null() {
        return String::new();
    }
    let mut n = 0;
    while *p.add(n) != 0 {
        n += 1;
    }
    String::from_utf16_lossy(std::slice::from_raw_parts(p, n))
}

struct Contador(PDH_HCOUNTER);

/// Cada grupo de contadores vive en su propia consulta: solo se consultan los de las secciones visibles
/// (los de GPU recorren cientos de instancias en cada lectura).
const Q_CPU: usize = 0;
const Q_DISCO: usize = 1;
const Q_RED: usize = 2;
const Q_GPU: usize = 3;
const CONSULTAS: usize = 4;

/// Cada cuantas lecturas se repasa la lista de procesos: 2 en un equipo normal y hasta 5 si recorrerla sale caro
/// (cientos de procesos abiertos), para que Ascua no gaste mas justo cuando el equipo va cargado.
fn cadencia_procesos(ms: f64) -> u64 {
    ((ms / 3.0).ceil() as u64).clamp(2, 5)
}

pub struct Lector {
    q: [PDH_HQUERY; CONSULTAS],
    cebado: [bool; CONSULTAS],
    util: Contador,
    tiempo: Contador,
    hilos: Contador,
    frec: Contador,
    energia: Contador,
    d_lee: Contador,
    d_esc: Contador,
    r_baja: Contador,
    r_sube: Contador,
    gpu: Contador,
    procesos: crate::procesos::Procesos,
    prox_proc: u64,
    nucleos: f64,
    discos: Vec<Disco>,
    tic: u64,
    ult_gpu: (f64, f64),
    ult_temp: f64,
    prox_salud: u64,
    ult_extra: crate::hwinfo::Extra,
    amd: Option<Option<crate::amd::Amd>>,
    ult_proc: Vec<(String, f64)>,
}

impl Lector {
    pub fn nuevo() -> Result<Self, String> {
        unsafe {
            let mut q: [PDH_HQUERY; CONSULTAS] = [std::ptr::null_mut(); CONSULTAS];
            for h in q.iter_mut() {
                let r = PdhOpenQueryW(std::ptr::null(), 0, h);
                if r != ERROR_SUCCESS {
                    return Err(format!("PdhOpenQuery fallo: 0x{:08X}", r as u32));
                }
            }
            let anadir = |i: usize, ruta: &str| -> Result<Contador, String> {
                let mut c: PDH_HCOUNTER = std::ptr::null_mut();
                // Un contador que falta (GPU sin soporte, contadores danados) no impide arrancar: esa cifra queda en cero.
                let r = PdhAddEnglishCounterW(q[i], w(ruta).as_ptr(), 0, &mut c);
                if r != ERROR_SUCCESS {
                    c = std::ptr::null_mut();
                }
                Ok(Contador(c))
            };
            let l = Lector {
                q,
                cebado: [false; CONSULTAS],
                util: anadir(Q_CPU, "\\Processor Information(_Total)\\% Processor Utility")?,
                tiempo: anadir(Q_CPU, "\\Processor Information(_Total)\\% Processor Time")?,
                hilos: anadir(Q_CPU, "\\Processor Information(*)\\% Processor Utility")?,
                frec: anadir(Q_CPU, "\\Processor Information(_Total)\\Actual Frequency")?,
                energia: anadir(Q_CPU, "\\Energy Meter(*)\\Power")?,
                d_lee: anadir(Q_DISCO, "\\PhysicalDisk(_Total)\\Disk Read Bytes/sec")?,
                d_esc: anadir(Q_DISCO, "\\PhysicalDisk(_Total)\\Disk Write Bytes/sec")?,
                r_baja: anadir(Q_RED, "\\Network Interface(*)\\Bytes Received/sec")?,
                r_sube: anadir(Q_RED, "\\Network Interface(*)\\Bytes Sent/sec")?,
                gpu: anadir(Q_GPU, "\\GPU Engine(*)\\Utilization Percentage")?,
                procesos: Default::default(),
                prox_proc: 0,
                nucleos: std::thread::available_parallelism().map(|n| n.get() as f64).unwrap_or(1.0),
                discos: Vec::new(),
                tic: 0,
                ult_gpu: (0.0, 0.0),
                ult_temp: 0.0,
                prox_salud: 0,
                ult_extra: Default::default(),
                amd: None,
                ult_proc: Vec::new(),
            };
            Ok(l)
        }
    }

    unsafe fn matriz(c: &Contador) -> Vec<(String, f64)> {
        if c.0.is_null() {
            return Vec::new();
        }
        let mut tam: u32 = 0;
        let mut n: u32 = 0;
        let r = PdhGetFormattedCounterArrayW(c.0, PDH_FMT_DOUBLE, &mut tam, &mut n, std::ptr::null_mut());
        if r != PDH_MORE_DATA || tam == 0 {
            return Vec::new();
        }
        // Buffer alineado a 8 bytes (usamos Vec<u64>).
        let mut buf: Vec<u64> = vec![0; (tam as usize + 7) / 8];
        let p = buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
        let r = PdhGetFormattedCounterArrayW(c.0, PDH_FMT_DOUBLE, &mut tam, &mut n, p);
        if r != ERROR_SUCCESS {
            return Vec::new();
        }
        let mut sal = Vec::with_capacity(n as usize);
        for i in 0..n as usize {
            let it = &*p.add(i);
            if it.FmtValue.CStatus == 0 || it.FmtValue.CStatus == 0x0000_0001 {
                sal.push((leer_nombre(it.szName), it.FmtValue.doubleValue));
            }
        }
        sal
    }

    fn escalar(c: &Contador) -> f64 {
        unsafe { Self::matriz(c).first().map(|x| x.1).unwrap_or(0.0) }
    }

    /// Consultas que hacen falta segun las secciones visibles (cpu, memoria, gpu, disco, red, procesos).
    fn usos(sec: [bool; 6]) -> [bool; CONSULTAS] {
        [sec[0], sec[3], sec[4], sec[2]]
    }

    /// Toma un punto de referencia sin leer resultados. Se usa al reanudar tras un congelado:
    /// los contadores de tasa promedian desde la ultima lectura, y tras minutos parados darian una media enganosa.
    #[allow(dead_code)] // lo usa ascua.exe; el binario ascua-datos no reanuda tras congelar
    pub fn cebar(&mut self, sec: [bool; 6]) {
        let uso = Self::usos(sec);
        self.procesos.olvidar();
        self.prox_proc = 0;
        for i in 0..CONSULTAS {
            unsafe {
                if uso[i] {
                    PdhCollectQueryData(self.q[i]);
                }
            }
            self.cebado[i] = uso[i];
        }
    }

    pub fn muestrear(&mut self, sec: [bool; 6]) -> Muestra {
        let mut m = Muestra::default();
        let uso = Self::usos(sec);
        let mut listo = [false; CONSULTAS];
        self.tic += 1;
        // La GPU recorre cientos de instancias: se lee una de cada dos veces y se reutiliza la ultima cifra.
        let pesado = self.tic % 2 == 0;
        unsafe {
            for i in 0..CONSULTAS {
                if uso[i] && (pesado || i != Q_GPU || !self.cebado[i]) {
                    PdhCollectQueryData(self.q[i]);
                    listo[i] = self.cebado[i]; // la primera lectura de una consulta solo sirve de referencia
                }
                self.cebado[i] = uso[i];
            }

            if listo[Q_CPU] {
                m.cpu_total = Self::escalar(&self.util);
                m.cpu_tiempo = Self::escalar(&self.tiempo);
                // Instancias "grupo,indice": ordenar numericamente (no como texto: "0,10" iria antes de "0,2").
                let mut hs: Vec<(u32, f64)> = Self::matriz(&self.hilos)
                    .into_iter()
                    .filter(|(n, _)| !n.contains("_Total"))
                    .map(|(n, v)| (n.rsplit(',').next().and_then(|s| s.parse().ok()).unwrap_or(0), v.clamp(0.0, 100.0)))
                    .collect();
                hs.sort_by_key(|x| x.0);
                m.hilos = hs.into_iter().map(|x| x.1).collect();
                m.cpu_mhz = Self::escalar(&self.frec).clamp(0.0, 10_000.0);
                // El contador de energia da milivatios; el paquete es la instancia que termina en "_PKG".
                m.cpu_w = Self::matriz(&self.energia).iter().find(|(n, _)| n.to_lowercase().ends_with("_pkg")).map_or(0.0, |x| (x.1 / 1000.0).clamp(0.0, 1000.0));
            }
            if listo[Q_DISCO] {
                m.disco_lectura = Self::escalar(&self.d_lee);
                m.disco_escritura = Self::escalar(&self.d_esc);
            }
            if listo[Q_RED] {
                m.red_baja = Self::matriz(&self.r_baja).iter().map(|x| x.1).sum();
                m.red_sube = Self::matriz(&self.r_sube).iter().map(|x| x.1).sum();
            }

            if listo[Q_GPU] {
                let motores = Self::matriz(&self.gpu);
                m.gpu_suma = motores.iter().map(|x| x.1).sum();
                m.gpu = motor_mas_cargado(&motores);
                self.ult_gpu = (m.gpu, m.gpu_suma);
                self.ult_temp = self.grados_gpu();
                m.gpu_temp = self.ult_temp;
            } else if uso[Q_GPU] {
                (m.gpu, m.gpu_suma) = self.ult_gpu;
                m.gpu_temp = self.ult_temp;
            }

            if sec[5] {
                if self.tic >= self.prox_proc {
                    let t = std::time::Instant::now();
                    match self.procesos.leer(self.nucleos, 5) {
                        Some(v) => {
                            self.ult_proc = v;
                            self.prox_proc = self.tic + cadencia_procesos(t.elapsed().as_secs_f64() * 1000.0);
                        }
                        None => self.prox_proc = self.tic + 1, // primera lectura: solo es la referencia
                    }
                }
                m.procesos = self.ult_proc.clone();
            } else {
                self.procesos.olvidar();
                self.ult_proc.clear();
                self.prox_proc = 0;
            }

            if sec[1] {
                let mut ms = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
                if GlobalMemoryStatusEx(&mut ms) != 0 {
                    m.mem_total = ms.ullTotalPhys;
                    m.mem_usada = ms.ullTotalPhys.saturating_sub(ms.ullAvailPhys);
                }
            }
            if sec[0] {
                (m.cpu_temp, m.cpu_rpm, m.cpu_temp_media) = self.grados_cpu(self.tic % 2 == 1);
            }
            if sec[3] {
                // Que discos hay y su salud cambian despacio: una consulta cada 30 lecturas (y al instante al activar la seccion).
                if self.tic >= self.prox_salud {
                    self.discos = discos();
                    for d in &mut self.discos {
                        let s = crate::disco::leer(d.letra);
                        (d.temp, d.vida) = (s.temp, s.vida);
                    }
                    self.prox_salud = self.tic + 30;
                } else if let Some(d) = self.discos.first_mut() {
                    d.medir(); // el del sistema, siempre al dia; los demas, con la vuelta larga
                }
                m.discos = self.discos.clone();
            }
        }
        m.bateria = bateria();
        m
    }

    /// Grados y ventilador del procesador, por orden: la placa (ayudante propio), HWiNFO si esta abierto y, solo para la
    /// temperatura, la media de nucleos que da el controlador de AMD (entonces el tercer valor es true). 0 si no hay dato.
    fn grados_cpu(&mut self, releer: bool) -> (f64, f64, bool) {
        let placa = crate::placa::leer();
        if placa.cpu_temp > 0.0 {
            return (placa.cpu_temp, placa.cpu_rpm, false);
        }
        if releer {
            self.ult_extra = crate::hwinfo::leer().map(|v| crate::hwinfo::resumen(&v)).unwrap_or_default();
        }
        if self.ult_extra.cpu_temp > 0.0 {
            return (self.ult_extra.cpu_temp, self.ult_extra.cpu_rpm, false);
        }
        let t = self.amd.get_or_insert_with(crate::amd::Amd::abrir).as_ref().map_or(0.0, |a| a.temperatura());
        (t, self.ult_extra.cpu_rpm, t > 0.0)
    }

    /// Con una sola grafica AMD integrada se usa su sensor de borde (el que muestra HWiNFO).
    fn grados_gpu(&mut self) -> f64 {
        let (temp, graficas) = gpu_temperatura();
        let borde = if graficas <= 1 { self.amd.get_or_insert_with(crate::amd::Amd::abrir).as_ref().map_or(0.0, |a| a.grafica()) } else { 0.0 };
        if borde > 0.0 { borde } else { temp }
    }

    /// Grados del procesador y de la grafica para los avisos, se vea o no el Mirador; 0 si no hay dato.
    #[allow(dead_code)] // solo ascua.exe
    pub fn grados(&mut self) -> (f64, f64) {
        (self.grados_cpu(true).0, self.grados_gpu())
    }
}

impl Drop for Lector {
    fn drop(&mut self) {
        unsafe {
            for h in self.q {
                PdhCloseQuery(h);
            }
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_bateria_solo_aparece_si_existe() {
        let e = |corriente, marcas, porcentaje, segundos| de_estado(&SYSTEM_POWER_STATUS { corriente, marcas, porcentaje, segundos, ..Default::default() });
        assert_eq!(e(1, 128, 255, u32::MAX), None);
        assert_eq!(e(1, 255, 255, u32::MAX), None);
        assert_eq!(e(0, 0, 68, 9600), Some(Bateria { pct: 68, enchufada: false, minutos: Some(160) }));
        assert_eq!(e(0, 0, 68, u32::MAX), Some(Bateria { pct: 68, enchufada: false, minutos: None }));
        assert_eq!(e(1, 8, 40, 100), Some(Bateria { pct: 40, enchufada: true, minutos: None }));
    }

    #[test]
    fn estan_los_discos_de_este_equipo() {
        let v = discos();
        assert!(!v.is_empty() && v.len() <= MAX_DISCOS && v.iter().any(|d| d.letra == 'C'));
        assert!(v.iter().all(|d| d.total > 0 && d.usado <= d.total && (0.0..=100.0).contains(&d.lleno())));
        assert!(!Disco { letra: '?', ..Default::default() }.medir());
        assert_eq!(Disco::default().lleno(), 0.0);
    }

    /// Diagnostico: cuanto tarda cada lectura. `cargo test --release -- --ignored --nocapture coste`
    #[test]
    #[ignore]
    fn coste_por_lectura() {
        let mut l = Lector::nuevo().unwrap();
        let medir = |nombre: &str, f: &mut dyn FnMut()| {
            f();
            let mut v: Vec<f64> = (0..15)
                .map(|_| {
                    std::thread::sleep(std::time::Duration::from_millis(60));
                    let t = std::time::Instant::now();
                    f();
                    t.elapsed().as_secs_f64() * 1000.0
                })
                .collect();
            v.sort_by(|a, b| a.partial_cmp(b).unwrap());
            println!("{nombre:<22} {:7.2} ms", v[v.len() / 2]);
        };
        for (i, n) in ["pdh cpu", "pdh disco", "pdh red", "pdh gpu"].iter().enumerate() {
            let q = l.q[i];
            medir(n, &mut || unsafe {
                PdhCollectQueryData(q);
            });
        }
        for ruta in ["\\Processor Information(_Total)\\% Processor Utility", "\\Processor Information(*)\\% Processor Utility", "\\Energy Meter(*)\\Power"] {
            unsafe {
                let (mut q, mut k): (PDH_HQUERY, PDH_HCOUNTER) = (std::ptr::null_mut(), std::ptr::null_mut());
                PdhOpenQueryW(std::ptr::null(), 0, &mut q);
                PdhAddEnglishCounterW(q, w(ruta).as_ptr(), 0, &mut k);
                medir(&ruta[1..20], &mut || {
                    PdhCollectQueryData(q);
                });
                PdhCloseQuery(q);
            }
        }
        medir("leer hilos+energia", &mut || unsafe {
            Lector::matriz(&l.hilos);
            Lector::matriz(&l.energia);
        });
        medir("leer gpu", &mut || unsafe {
            Lector::matriz(&l.gpu);
        });
        let mut p = crate::procesos::Procesos::default();
        medir("procesos", &mut || {
            let _ = p.leer(12.0, 5);
        });
        medir("temp gpu", &mut || {
            gpu_temperatura();
        });
        medir("hwinfo", &mut || {
            let _ = crate::hwinfo::leer();
        });
        medir("placa", &mut || {
            crate::placa::leer();
        });
        let a = l.amd.get_or_insert_with(crate::amd::Amd::abrir).take();
        medir("amd", &mut || {
            let _ = a.as_ref().map(|a| a.temperatura());
        });
        medir("salud disco", &mut || {
            let _ = crate::disco::leer('C');
        });
    }

    #[test]
    fn procesos_se_leen_menos_si_cuesta_mas() {
        assert_eq!([0.0, 3.0, 6.0, 12.0, 500.0].map(cadencia_procesos), [2, 2, 2, 4, 5]);
    }

    #[test]
    fn el_uso_grafico_es_el_del_motor_mas_cargado() {
        let i = |n: &str, v: f64| (n.to_string(), v);
        let v = [
            i("pid_1_luid_A_phys_0_eng_0_engtype_3D", 6.0),
            i("pid_2_luid_A_phys_0_eng_0_engtype_3D", 4.0),
            i("pid_1_luid_B_phys_0_eng_0_engtype_3D", 3.0),
            i("pid_1_luid_B_phys_0_eng_1_engtype_3D", 3.0),
            i("pid_1_luid_B_phys_0_eng_2_engtype_3D", 3.0),
        ];
        assert_eq!(motor_mas_cargado(&v), 10.0);
        assert_eq!(motor_mas_cargado(&[]), 0.0);
    }
}