//! Barra de tareas en islas: calcula los bloques en que se parte la barra a partir de sus botones; `recorte.rs` los aplica.
//! Sin borde ni ventanas encima.
//! Regla de seguridad: sin una lectura valida de los botones no hay bloques y la barra se ve entera; ninguno queda fuera.

use crate::recorte::{medidas, tumbar, vertical, RADIO};
use crate::uia::Vigia;
use crate::win::*;
use std::ptr::null_mut;

const MARGEN: f64 = 8.0; // de los bordes de la pantalla
const MARGEN_AMPLIO: f64 = 12.0; // para Capsula y Arco: aire adicional en los extremos
/// Lo que sobresale un bloque a los lados de sus botones. Con extremos redondos, lo justo para no morder la esquina del ultimo.
const LADO: f64 = 5.0;
const LADO_AMPLIO: f64 = 8.0;
const PUNTA: f64 = 13.0;
const UNIR: f64 = 28.0; // botones mas juntos que esto comparten bloque
/// Repaso por si algo cambio sin aviso. Leer la barra tarda unos 27 ms: lo normal es leer solo con avisos.
const RELECTURA_MS: u64 = 30_000;

/// Bloques (x inicial, x final; pixeles dentro de la barra) a partir de los botones: los cercanos se unen en uno.
/// `borde`: lo que sobresale cada bloque por los lados (mas si sus extremos son redondos, para no morder los botones).
fn agrupar(botones: &[(i32, i32)], ancho: i32, s: f64, borde: f64) -> Vec<(i32, i32)> {
    let px = |v: f64| (v * s).round() as i32;
    let mut b: Vec<(i32, i32)> = botones.iter().map(|b| (b.0.max(0), b.1.min(ancho))).filter(|b| b.1 > b.0).collect();
    b.sort_unstable();
    // Todos en el mismo sitio a lo largo: Windows aun esta recolocando la barra, o la dejo apilada al cambiarla de lado.
    // Recortar por ahi dejaria un trozo suelto en el centro: se ve entera.
    if b.len() > 1 && b.iter().all(|x| x.0 == b[0].0) {
        return Vec::new();
    }
    let mut g: Vec<(i32, i32)> = Vec::new();
    for (x0, x1) in b {
        match g.last_mut() {
            Some(u) if x0 - u.1 <= px(UNIR) => u.1 = u.1.max(x1),
            _ => g.push((x0, x1)),
        }
    }
    for u in g.iter_mut() {
        *u = ((u.0 - px(borde)).max(px(MARGEN)), (u.1 + px(borde)).min(ancho - px(MARGEN)));
    }
    g.retain(|u| u.1 - u.0 >= px(2.0 * RADIO));
    g
}

/// La barra como una sola pieza con el margen del estilo `modo`.
pub fn entera_modo(r: &RECT, s: f64, modo: u8) -> Vec<(i32, i32)> {
    let base = if modo == crate::barra::CAPSULA { MARGEN_AMPLIO } else { MARGEN };
    let m = (base * s).round() as i32;
    vec![(m, medidas(r).0 - m)]
}

pub struct Islas {
    vigia: Vigia,
    prox: u64,
    reloj: (i32, i32),
}

impl Islas {
    /// `principal`: ventana que recibe `msg` cuando cambian los botones.
    pub fn nueva(principal: HWND, msg: u32) -> Islas {
        Islas { vigia: Vigia::nuevo(principal, msg, crate::uia::BOTON), prox: 0, reloj: (0, 0) }
    }

    /// Pide una lectura nueva de los botones; al llegar, si algo cambio, avisa a la ventana principal.
    pub unsafe fn pedir(&self) {
        if let Some((h, _)) = crate::recorte::barra() {
            self.vigia.pedir(h);
        }
    }

    /// Limpia la cache tras cambiar la barra de lado para releer al instante sin mezclar coordenadas viejas.
    pub fn invalidar(&mut self) {
        self.prox = 0;
        self.reloj = (0, 0);
        self.vigia.limpiar();
    }

    /// Bloques vigentes. Con la barra oculta no se lee nada: ya se leera al asomar.
    pub unsafe fn bloques(&mut self, h: HWND, r: &RECT, s: f64, modo: u8, oculta: bool) -> Vec<(i32, i32)> {
        let de_pie = vertical(r);
        if !oculta {
            // La zona del reloj es una ventana normal: su ancho se mira gratis en cada tic (iconos nuevos en la bandeja).
            let mut z = RECT::default();
            let reloj = FindWindowExW(h, null_mut(), w("TrayNotifyWnd").as_ptr(), std::ptr::null());
            let movido = !reloj.is_null() && GetWindowRect(reloj, &mut z) != 0 && {
                z = tumbar(z, de_pie);
                (z.left, z.right) != self.reloj
            };
            let ahora = GetTickCount64();
            if movido || ahora >= self.prox {
                if movido {
                    self.reloj = (z.left, z.right);
                }
                self.prox = ahora + RELECTURA_MS;
                self.vigia.pedir(h);
            }
        }
        let desde = tumbar(*r, de_pie).left;
        let botones: Vec<(i32, i32)> = self.vigia.lectura().unwrap_or_default().iter().map(|b| tumbar(*b, de_pie)).map(|b| (b.left - desde, b.right - desde)).collect();
        let borde = match modo {
            crate::barra::PILDORAS | crate::barra::CAPSULA => PUNTA,
            crate::barra::CRISTAL | crate::barra::ARCO => LADO_AMPLIO,
            _ => LADO,
        };
        agrupar(&botones, medidas(r).0, s, borde)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Botones reales leidos el 2026-12-22 en una barra de 1920 px.
    fn reales() -> Vec<(i32, i32)> {
        let mut v = vec![(6, 158), (806, 851), (851, 895)];
        v.extend((0..5).map(|i| (895 + i * 44, 939 + i * 44)));
        v.extend([(1598, 1630), (1630, 1662), (1726, 1770), (1662, 1694), (1694, 1726), (1774, 1798), (1802, 1826), (1834, 1904), (1908, 1920)]);
        v
    }

    #[test]
    fn la_barra_se_parte_en_tres_bloques() {
        assert_eq!(agrupar(&reales(), 1920, 1.0, LADO), vec![(8, 163), (801, 1120), (1593, 1912)]);
    }

    #[test]
    fn ningun_boton_queda_fuera_de_un_bloque() {
        for (abiertos, borde) in (0..18).flat_map(|a| [(a, LADO), (a, PUNTA)]) {
            let mut b = reales();
            b.extend((0..abiertos).map(|i| (1115 + i * 44, 1159 + i * 44)));
            let g = agrupar(&b, 1920, 1.0, borde);
            for (x0, x1) in &b {
                let (c0, c1) = ((*x0).max(8), (*x1).min(1912));
                assert!(c1 <= c0 || g.iter().any(|u| u.0 <= c0 && c1 <= u.1), "boton {x0}..{x1} cortado con {abiertos} programas");
            }
            assert!(g.windows(2).all(|p| p[0].1 < p[1].0), "bloques solapados con {abiertos} programas");
        }
    }

    /// Lectura real de la barra al volver abajo desde un lado: los cuatro botones apilados en el centro.
    #[test]
    fn una_barra_a_medio_colocar_no_se_recorta() {
        assert!(agrupar(&[(936, 984); 4], 1920, 1.0, LADO).is_empty());
        assert_eq!(agrupar(&[(936, 984)], 1920, 1.0, LADO), vec![(931, 989)]);
    }

    #[test]
    fn lecturas_vacias_o_corruptas_no_recortan() {
        assert!(agrupar(&[], 1920, 1.0, 3.0).is_empty());
        assert!(agrupar(&[(5000, 6000), (300, 200), (-90, -10), (i32::MIN, i32::MIN)], 1920, 1.0, 8.0).is_empty());
    }
}
