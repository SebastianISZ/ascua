//! Piezas de dibujo que comparten el mezclador y la isla.

use crate::lienzo::*;
use crate::tema::*;

/// Barra de volumen gruesa: se llena de color de izquierda a derecha y lleva su contenido dentro. `dentro` dibuja el icono y
/// los textos con los dos colores que recibe (principal y secundario); se llama dos veces, una para la parte vacia y otra
/// para la llena, asi que cada letra tiene siempre el contraste que le toca aunque el nivel la parta por la mitad.
pub fn barra_gruesa(l: &mut Lienzo, (x, y, w, h, r): (f64, f64, f64, f64, f64), v: f64, mudo: bool, encima: bool, dentro: impl Fn(&mut Lienzo, Color, Color)) {
    let v = if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 };
    l.rrect(x, y, w, h, r, PISTA(), 1.0);
    l.velo(x, y, w, h, r, CARBON_FIJO, (if oscuro() { 0.22 } else { 0.07 }, 0.0)); // hundida
    if mudo {
        l.rrect(x, y, w, h, r, MUDO(), 0.16);
        l.filo(x, y, w, h, r);
        return dentro(l, TEXTO(), MUDO());
    }
    dentro(l, TEXTO(), SEC());
    if v <= 0.0 {
        return l.filo(x, y, w, h, r);
    }
    let corte = x + w * v;
    let vacia = (v < 1.0).then(|| l.copiar(corte, y, x + w - corte, h));
    l.rrect_deg(x, y, w, h, r, mezcla(ACENTO(), BLANCO, 0.16), mezcla(ACENTO(), ACENTO_2(), 0.45), 1.0);
    if v < 1.0 && corte > x + 2.0 {
        l.rrect(corte - 1.5, y + 1.0, 1.5, (h - 2.0).max(0.0), 0.75, BLANCO, if oscuro() { 0.28 } else { 0.42 }); // brillo fino en el borde del nivel
    }
    l.filo(x, y, w, h, r);
    if encima {
        l.rrect(x, y, w, h, r, 0xFF_FFFF, 0.14);
    }
    dentro(l, CARBON_FIJO, CARBON_FIJO);
    if v > 0.08 {
        let a = (h * 0.44).min(20.0);
        l.rrect(corte - 8.5, y + (h - a) / 2.0, 3.0, a, 1.5, CARBON_FIJO, 0.52); // por aqui se arrastra
    }
    if let Some(vacia) = vacia {
        l.pegar(&vacia, corte, y, x + w - corte, h);
    }
}

/// Color medio de una caratula, para tenir con el su tarjeta.
pub fn medio(px: &[u32]) -> Color {
    let (mut s, mut n) = ([0u64; 3], 0u64);
    for p in px.iter().filter(|p| **p >> 24 == 255) {
        n += 1;
        [16, 8, 0].iter().enumerate().for_each(|(i, d)| s[i] += (p >> d & 255) as u64);
    }
    s.iter().fold(0, |c, v| c << 8 | (v / n.max(1)) as u32)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_barra_se_llena_hasta_su_nivel() {
        let mut l = Lienzo::nuevo(200, 40, 1.0).unwrap();
        for (v, hasta) in [(0.0, 0), (0.5, 100), (1.0, 200), (f64::NAN, 0)] {
            l.limpiar(FONDO());
            barra_gruesa(&mut l, (0.0, 0.0, 200.0, 40.0, 10.0), v, false, false, |_, _, _| {});
            let fila = l.copiar(0.0, 3.0, 200.0, 1.0);
            let lejos = |p: u32, c: u32| [16, 8, 0].iter().map(|d| ((p >> d & 255) as i32 - (c >> d & 255) as i32).abs()).sum::<i32>();
            let llenos = fila.iter().filter(|p| lejos(**p, ACENTO()) < lejos(**p, PISTA())).count();
            assert!((llenos as i32 - hasta).abs() <= 8, "{v}: {llenos}");
        }
    }

    #[test]
    fn el_color_de_la_caratula_es_su_media() {
        assert_eq!((medio(&[0xFF_FF0000, 0xFF_0000FF, 0x80_FFFFFF]), medio(&[])), (0x7F007F, 0));
    }
}
