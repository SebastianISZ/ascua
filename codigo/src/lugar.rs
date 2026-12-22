//! Donde va el Mirador: en una esquina o donde se solto, en cualquier pantalla y siempre entero a la vista.

use crate::win::*;

/// Aire con los lados y con arriba o abajo (deja libre la barra de tareas), sin escala.
const LADO: f64 = 16.0;
const ALTO: f64 = 64.0;
/// A menos de esto de su sitio natural, el panel se pega a el.
const IMAN: f64 = 14.0;

/// Pantalla donde esta el punto, o la mas cercana si ya no existe. Sin punto, la principal.
pub unsafe fn pantalla(p: Option<(i32, i32)>) -> RECT {
    let (x, y) = p.unwrap_or((0, 0));
    let mut m = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, rcMonitor: RECT::default(), rcWork: RECT::default(), dwFlags: 0 };
    if GetMonitorInfoW(MonitorFromPoint(POINT { x, y }, if p.is_some() { 2 } else { 1 }), &mut m) == 0 {
        return RECT { left: 0, top: 0, right: GetSystemMetrics(0), bottom: GetSystemMetrics(1) };
    }
    m.rcMonitor
}

/// Escala del panel para que quepa entero en la pantalla, por muchas secciones que tenga.
pub fn escala(pedida: f64, alto: i32, m: &RECT) -> f64 {
    pedida.min((m.bottom - m.top) as f64 / (alto as f64 + ALTO + LADO)).max(0.4)
}

/// `v` sin que el panel se salga; si no cabe, manda el borde de arriba o de la izquierda.
fn dentro(v: i32, largo: i32, a: i32, b: i32) -> i32 {
    v.min(b - largo).max(a)
}

/// Esquina superior izquierda del panel de `an` x `al`. `esquina`: 0 a 3; otro valor, el punto donde se solto.
pub fn colocar(m: &RECT, an: i32, al: i32, esc: f64, esquina: u8, punto: Option<(i32, i32)>) -> (i32, i32) {
    let (lado, alto) = ((LADO * esc).round() as i32, (ALTO * esc).round() as i32);
    let (x, y) = match (esquina, punto) {
        (0..=3, _) | (_, None) => (if esquina % 2 == 0 { m.left + lado } else { m.right - an - lado }, if esquina < 2 { m.top + alto } else { m.bottom - al - alto }),
        (_, Some(p)) => p,
    };
    (dentro(x, an, m.left, m.right), dentro(y, al, m.top, m.bottom))
}

/// Al soltarlo cerca de un borde se alinea con el aire de siempre.
pub fn imantar((x, y): (i32, i32), m: &RECT, an: i32, al: i32, esc: f64) -> (i32, i32) {
    let (lado, alto, iman) = ((LADO * esc).round() as i32, (ALTO * esc).round() as i32, (IMAN * esc).round() as i32);
    let pegar = |v: i32, sitios: [i32; 2]| sitios.into_iter().find(|s| (v - s).abs() <= iman).unwrap_or(v);
    (pegar(x, [m.left + lado, m.right - an - lado]), pegar(y, [m.top + alto, m.bottom - al - alto]))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const P: RECT = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
    const IZQ: RECT = RECT { left: -1280, top: 200, right: 0, bottom: 1224 };

    #[test]
    fn cada_esquina_en_su_pantalla() {
        let e = |m, i| colocar(m, 320, 600, 1.0, i, None);
        assert_eq!([0, 1, 2, 3].map(|i| e(&P, i)), [(16, 64), (1584, 64), (16, 416), (1584, 416)]);
        assert_eq!([0, 3].map(|i| e(&IZQ, i)), [(-1264, 264), (-336, 560)]);
    }

    #[test]
    fn suelto_nunca_se_sale() {
        let s = |x, y| colocar(&P, 320, 600, 1.0, 4, Some((x, y)));
        assert_eq!([s(700, 200), s(-50, -50), s(5000, 5000)], [(700, 200), (0, 0), (1600, 480)]);
        assert_eq!(colocar(&P, 320, 2000, 1.0, 4, Some((5, 5))), (5, 0), "mas alto que la pantalla: se ve lo de arriba");
        assert_eq!(colocar(&P, 320, 600, 1.0, 4, None), (16, 416), "sin punto guardado queda en una esquina");
    }

    #[test]
    fn se_pega_cerca_del_borde_y_solo_cerca() {
        assert_eq!(imantar((1580, 70), &P, 320, 600, 1.0), (1584, 64));
        assert_eq!(imantar((900, 300), &P, 320, 600, 1.0), (900, 300));
    }

    #[test]
    fn el_panel_se_encoge_si_no_cabe() {
        assert_eq!(escala(1.0, 600, &P), 1.0);
        let e = escala(1.25, 1200, &P);
        assert!(e < 1.0 && 1200.0 * e + 80.0 * e <= 1080.5);
    }

    #[test]
    fn la_pantalla_principal_existe() {
        let m = unsafe { pantalla(None) };
        assert!(m.right > m.left && m.bottom > m.top);
        let lejos = unsafe { pantalla(Some((90_000, 90_000))) };
        assert!(lejos.right > lejos.left, "una pantalla que ya no esta da la mas cercana");
    }
}
