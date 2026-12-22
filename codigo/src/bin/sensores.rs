//! Diagnostico de sensores de HWiNFO: imprime las lecturas que publica por memoria compartida.
//! Uso: sensores.exe [texto]   (filtra por nombre de sensor o de lectura)
#[path = "../hwinfo.rs"]
mod hwinfo;

fn main() {
    let filtro = std::env::args().nth(1).map(|s| s.to_lowercase());
    match hwinfo::leer() {
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
        Ok(v) => {
            let tipos = ["", "Temperatura", "Tension", "Ventilador", "Corriente", "Potencia", "Reloj", "Uso", "Otro"];
            println!("{} lecturas", v.len());
            for l in v.iter().filter(|l| filtro.as_ref().map_or(true, |f| l.sensor.to_lowercase().contains(f) || l.nombre.to_lowercase().contains(f))) {
                println!("{:<11} | {} | {} = {:.2} {} (min {:.2} max {:.2} prom {:.2})", tipos.get(l.tipo as usize).unwrap_or(&"?"), l.sensor, l.nombre, l.valor, l.unidad, l.min, l.max, l.prom);
            }
        }
    }
}