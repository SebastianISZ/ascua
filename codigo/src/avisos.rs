//! Cuando avisar: temperatura alta mantenida y discos casi llenos. Solo decide; quien muestra el aviso es `bandeja.rs`.

/// Tiempo seguido por encima del limite antes de avisar: un pico al abrir un programa no cuenta.
const SOSTENIDO_MS: u64 = 30_000;
/// Entre dos avisos de lo mismo.
const PAUSA_MS: u64 = 15 * 60_000;
/// Grados que tiene que bajar para poder avisar otra vez.
const ALIVIO: f64 = 5.0;
/// Sin lecturas durante este tiempo (equipo suspendido), la cuenta empieza de nuevo.
const HUECO_MS: u64 = 60_000;
/// Porcentaje que tiene que vaciarse un disco para poder avisar otra vez.
const VACIADO: f64 = 2.0;

/// Seguimiento de un sensor.
#[derive(Default)]
pub struct Calor {
    desde: Option<u64>,
    visto: u64,
    avisado: Option<u64>,
    alto: bool,
}

impl Calor {
    /// Anota una lectura (`grados` 0: sin dato) y dice si hay que avisar.
    pub fn anotar(&mut self, ahora: u64, grados: f64, limite: u8) -> bool {
        if ahora.saturating_sub(std::mem::replace(&mut self.visto, ahora)) > HUECO_MS {
            self.desde = None;
        }
        let limite = limite as f64;
        if !(grados >= limite) {
            self.desde = None;
            self.alto &= grados <= 0.0 || grados > limite - ALIVIO; // sin dato no se sabe si bajo
            return false;
        }
        let desde = *self.desde.get_or_insert(ahora);
        let toca = !self.alto && ahora - desde >= SOSTENIDO_MS && self.avisado.map_or(true, |a| ahora - a >= PAUSA_MS);
        if toca {
            (self.alto, self.avisado) = (true, Some(ahora));
        }
        toca
    }
}

/// Dice si hay que avisar de la unidad `letra`. `avisados` lleva un bit por unidad y se guarda con los ajustes: al reiniciar
/// el equipo no se repite lo mismo.
pub fn disco(avisados: &mut u32, letra: char, lleno: f64, limite: u8) -> bool {
    let bit = 1u32 << (letra as u32).wrapping_sub('A' as u32).min(31);
    if lleno >= limite as f64 {
        let nuevo = *avisados & bit == 0;
        *avisados |= bit;
        return nuevo;
    }
    if lleno < limite as f64 - VACIADO {
        *avisados &= !bit;
    }
    false
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const S: u64 = 1000;

    /// Lecturas cada 10 s desde `t`; devuelve en que segundo aviso.
    fn seguir(c: &mut Calor, t: u64, grados: &[f64]) -> Vec<u64> {
        grados.iter().enumerate().map(|(i, g)| (t + i as u64 * 10, *g)).filter(|(s, g)| c.anotar(s * S, *g, 90)).map(|(s, _)| s).collect()
    }

    #[test]
    fn un_pico_no_avisa_y_el_calor_mantenido_si_una_vez() {
        let mut c = Calor::default();
        assert!(seguir(&mut c, 100, &[95.0, 96.0, 80.0, 95.0, 92.0, 70.0]).is_empty());
        assert_eq!(seguir(&mut c, 200, &[91.0; 12]), [230]);
        // Baja un poco y vuelve: es el mismo calor.
        assert!(seguir(&mut c, 320, &[88.0, 91.0, 91.0, 91.0, 91.0, 91.0]).is_empty());
    }

    #[test]
    fn avisa_otra_vez_solo_si_se_enfrio_y_paso_un_rato() {
        let mut c = Calor::default();
        assert_eq!(seguir(&mut c, 100, &[95.0; 5]), [130]);
        assert!(seguir(&mut c, 150, &[60.0, 95.0, 95.0, 95.0, 95.0, 95.0]).is_empty(), "han pasado segundos");
        assert_eq!(seguir(&mut c, 130 + 900, &[95.0; 5]), [1060]);
    }

    #[test]
    fn sin_dato_o_tras_suspender_no_se_inventa_nada() {
        let mut c = Calor::default();
        assert!(seguir(&mut c, 100, &[0.0, f64::NAN, 95.0, 95.0, 95.0]).is_empty());
        assert!(!c.anotar(9000 * S, 95.0, 90), "la lectura anterior es de hace horas");
    }

    #[test]
    fn cada_disco_avisa_una_vez_hasta_que_se_vacia() {
        let mut v = 0;
        assert!(disco(&mut v, 'C', 90.0, 90) && !disco(&mut v, 'C', 97.0, 90) && disco(&mut v, 'D', 91.0, 90));
        assert!(!disco(&mut v, 'C', 89.0, 90) && !disco(&mut v, 'C', 90.5, 90), "bajar un poco no lo rearma");
        assert!(!disco(&mut v, 'C', 80.0, 90) && v == 8 && disco(&mut v, 'C', 91.0, 90));
    }
}
