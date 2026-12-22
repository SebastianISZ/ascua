//! Donde va el Mirador: en una esquina o donde se solto, en cualquier pantalla, siempre entero a la vista, sin meterse en
//! la franja de la barra de tareas y sin tapar los iconos del escritorio.

use crate::win::*;

/// Aire con los lados y con arriba o abajo, sin escala. La franja de la barra ya viene quitada de la pantalla.
const LADO: f64 = 16.0;
const ALTO: f64 = 16.0;
/// Iconos que se tienen en cuenta: con mas, el escritorio no tiene hueco de todos modos.
const ICONOS: usize = 200;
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

/// La pantalla `m` sin la franja de la barra de tareas, si la barra esta en ella. Tambien con la barra oculta: al asomar
/// taparia el panel.
pub fn sin_barra(m: RECT, barra: Option<RECT>) -> RECT {
    let Some(b) = barra else { return m };
    let (x, y) = ((b.left + b.right) / 2, (b.top + b.bottom) / 2);
    if x < m.left || x >= m.right || y < m.top || y >= m.bottom {
        return m;
    }
    let mut r = m;
    if b.right - b.left > b.bottom - b.top {
        if y < (m.top + m.bottom) / 2 { r.top = b.bottom } else { r.bottom = b.top }
    } else if x < (m.left + m.right) / 2 {
        r.left = b.right
    } else {
        r.right = b.left
    }
    r
}

/// El sitio mas cercano a `p` donde un panel de `an` x `al` no pisa ninguno de los rectangulos `ocupados`. Si no hay
/// hueco, `p`: el panel no se esconde ni se encoge.
pub fn esquivar(p: (i32, i32), m: &RECT, (an, al): (i32, i32), aire: i32, ocupados: &[RECT]) -> (i32, i32) {
    let ocupados: Vec<&RECT> = ocupados.iter().filter(|o| o.left < m.right && o.right > m.left && o.top < m.bottom && o.bottom > m.top).take(ICONOS).collect();
    let libre = |(x, y): (i32, i32)| ocupados.iter().all(|o| x >= o.right || x + an <= o.left || y >= o.bottom || y + al <= o.top);
    if libre(p) {
        return p;
    }
    // Un hueco util empieza junto a un borde de la pantalla o de un icono.
    let lugares = |propio: i32, a: i32, b: i32, largo: i32, lados: &dyn Fn(&RECT) -> (i32, i32)| {
        let mut v = vec![propio, a + aire, b - largo - aire];
        for o in &ocupados {
            let (desde, hasta) = lados(o);
            v.extend([hasta + aire, desde - largo - aire]);
        }
        v.retain(|x| *x >= a && *x + largo <= b);
        v.sort_unstable();
        v.dedup();
        v
    };
    let xs = lugares(p.0, m.left, m.right, an, &|o| (o.left, o.right));
    let ys = lugares(p.1, m.top, m.bottom, al, &|o| (o.top, o.bottom));
    let lejos = |q: &(i32, i32)| ((q.0 - p.0) as i64).pow(2) + ((q.1 - p.1) as i64).pow(2);
    let mut v: Vec<(i32, i32)> = xs.iter().flat_map(|x| ys.iter().map(|y| (*x, *y))).collect();
    v.sort_by_key(lejos);
    v.into_iter().find(|q| libre(*q)).unwrap_or(p)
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
        assert_eq!([0, 1, 2, 3].map(|i| e(&P, i)), [(16, 16), (1584, 16), (16, 464), (1584, 464)]);
        assert_eq!([0, 3].map(|i| e(&IZQ, i)), [(-1264, 216), (-336, 608)]);
    }

    #[test]
    fn suelto_nunca_se_sale() {
        let s = |x, y| colocar(&P, 320, 600, 1.0, 4, Some((x, y)));
        assert_eq!([s(700, 200), s(-50, -50), s(5000, 5000)], [(700, 200), (0, 0), (1600, 480)]);
        assert_eq!(colocar(&P, 320, 2000, 1.0, 4, Some((5, 5))), (5, 0), "mas alto que la pantalla: se ve lo de arriba");
        assert_eq!(colocar(&P, 320, 600, 1.0, 4, None), (16, 464), "sin punto guardado queda en una esquina");
    }

    #[test]
    fn se_pega_cerca_del_borde_y_solo_cerca() {
        assert_eq!(imantar((1580, 22), &P, 320, 600, 1.0), (1584, 16));
        assert_eq!(imantar((900, 300), &P, 320, 600, 1.0), (900, 300));
    }

    #[test]
    fn el_panel_se_encoge_si_no_cabe() {
        assert_eq!(escala(1.0, 600, &P), 1.0);
        let e = escala(1.25, 1200, &P);
        assert!(e < 1.0 && 1200.0 * e + 32.0 * e <= 1080.5);
    }

    /// Lo que le paso al usuario: al poner la barra a la izquierda, el Mirador se quedaba debajo de ella.
    #[test]
    fn el_panel_se_aparta_de_la_barra_en_cualquier_lado() {
        let barra = |left, top, right, bottom| sin_barra(P, Some(RECT { left, top, right, bottom }));
        let x = |r: RECT| (r.left, r.top, r.right, r.bottom);
        assert_eq!(x(barra(0, 0, 48, 1080)), (48, 0, 1920, 1080));
        assert_eq!(x(barra(1872, 0, 1920, 1080)), (0, 0, 1872, 1080));
        assert_eq!(x(barra(0, 0, 1920, 48)), (0, 48, 1920, 1080));
        assert_eq!(x(barra(0, 1032, 1920, 1080)), (0, 0, 1920, 1032));
        assert_eq!(x(sin_barra(IZQ, Some(RECT { left: 0, top: 0, right: 48, bottom: 1080 }))), x(IZQ), "la barra esta en otra pantalla");
        assert_eq!(colocar(&barra(0, 0, 48, 1080), 320, 600, 1.0, 2, None), (64, 464));
    }

    /// Y los iconos del escritorio quedaban debajo del panel.
    #[test]
    fn el_panel_no_tapa_los_iconos() {
        let icono = |x, y| RECT { left: x, top: y, right: x + 76, bottom: y + 90 };
        let pisa = |(x, y): (i32, i32), o: &RECT| x < o.right && x + 320 > o.left && y < o.bottom && y + 600 > o.top;
        let iconos: Vec<RECT> = (0..8).map(|i| icono(0, i * 100)).chain([icono(100, 500)]).collect();
        let q = esquivar((16, 464), &P, (320, 600), 8, &iconos);
        assert!(iconos.iter().all(|o| !pisa(q, o)) && q.0 >= 0 && q.1 >= 0 && q.0 + 320 <= 1920 && q.1 + 600 <= 1080, "{q:?}");
        assert!(q.0 < 300, "se queda en su lado: {q:?}");
        assert_eq!(esquivar((900, 200), &P, (320, 600), 8, &iconos), (900, 200), "si no pisa nada no se mueve");
        assert_eq!(esquivar((16, 464), &P, (320, 600), 8, &[P]), (16, 464), "sin hueco se queda");
        assert_eq!(esquivar((16, 464), &P, (320, 600), 8, &[]), (16, 464));
    }

    #[test]
    fn la_pantalla_principal_existe() {
        let m = unsafe { pantalla(None) };
        assert!(m.right > m.left && m.bottom > m.top);
        let lejos = unsafe { pantalla(Some((90_000, 90_000))) };
        assert!(lejos.right > lejos.left, "una pantalla que ya no esta da la mas cercana");
    }
}
