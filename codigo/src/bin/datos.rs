//! Lector de datos en consola para medir precision y coste sin dibujar nada.
//! Uso: datos.exe [segundos]   (por defecto 10)
#[path = "../amd.rs"]
mod amd;
#[path = "../datos.rs"]
mod datos;
#[path = "../disco.rs"]
mod disco;
#[path = "../hwinfo.rs"]
mod hwinfo;
#[path = "../placa.rs"]
mod placa;
#[path = "../procesos.rs"]
mod procesos;
#[path = "../win.rs"]
mod win;

use std::io::Write;
use std::time::{Duration, Instant};

fn main() {
    let segundos: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(10);
    let mut lector = match datos::Lector::nuevo() {
        Ok(l) => l,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    };
    let gb = 1024.0 * 1024.0 * 1024.0;
    let inicio = Instant::now();
    let mut n = 0u64;
    while inicio.elapsed() < Duration::from_secs(segundos) {
        std::thread::sleep(Duration::from_millis(1000));
        let m = lector.muestrear([true; 6]);
        n += 1;
        let hilos: Vec<String> = m.hilos.iter().map(|h| format!("{:.0}", h)).collect();
        let procs: Vec<String> = m.procesos.iter().map(|(n, v)| format!("{n} {v:.1}")).collect();
        let discos: Vec<String> = m.discos.iter().map(|d| format!("{}: {:.0}/{:.0} GB ({:.0} %) {:.0} C vida {:?}", d.letra, d.usado as f64 / gb, d.total as f64 / gb, d.lleno(), d.temp, d.vida)).collect();
        let escrito = writeln!(
            std::io::stdout(),
            "[{n:>3}] CPU utility {:.1}% | time {:.1}% | hilos [{}] | RAM {:.1}/{:.1} GB | {} | disco L {:.2} E {:.2} MB/s | red v {:.2} ^ {:.2} MB/s | GPU max {:.1}% suma {:.1}% | {:.0} MHz {:.1} W GPU {:.1} C | CPU {:.1} C {:.0} RPM | {}",
            m.cpu_total,
            m.cpu_tiempo,
            hilos.join(" "),
            m.mem_usada as f64 / gb,
            m.mem_total as f64 / gb,
            discos.join(", "),
            m.disco_lectura / 1048576.0,
            m.disco_escritura / 1048576.0,
            m.red_baja / 1048576.0,
            m.red_sube / 1048576.0,
            m.gpu,
            m.gpu_suma,
            m.cpu_mhz,
            m.cpu_w,
            m.gpu_temp,
            m.cpu_temp,
            m.cpu_rpm,
            procs.join(", ")
        );
        if escrito.is_err() {
            return; // quien leia la salida la cerro
        }
    }
}
