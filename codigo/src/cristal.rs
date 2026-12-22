//! Vidrio esmerilado: una foto muy desenfocada de lo que hay detras de una ventana, tomada una sola vez al abrirla.
//! El desenfoque continuo de Windows trabaja con la tarjeta de video en cada cuadro; este no cuesta nada una vez hecho.
//! La foto se reduce a unos cientos de celdas de color al momento: nada legible queda en memoria ni sale de ella.

use crate::lienzo::Lienzo;
use crate::win::*;
use std::ptr::null_mut;

const CELDA: usize = 12;

pub struct Cristal {
    an: usize,
    al: usize,
    celdas: Vec<[f32; 3]>,
}

/// Hace una foto de la pantalla sin las ventanas `propias` (siguen viendose en el monitor: solo no salen en la foto).
/// None si alguna esta a la vista y no se puede apartar (Windows 10 anterior a la version 2004): saldria en su propio vidrio.
pub unsafe fn sin<T>(propias: &[HWND], foto: impl FnOnce() -> T) -> Option<T> {
    let vistas: Vec<HWND> = propias.iter().copied().filter(|h| !h.is_null() && IsWindowVisible(*h) != 0).collect();
    let marcadas: Vec<HWND> = vistas.iter().copied().filter(|h| SetWindowDisplayAffinity(*h, 0x11) != 0).collect(); // WDA_EXCLUDEFROMCAPTURE
    if !marcadas.is_empty() {
        DwmFlush(); // el cambio vale desde el cuadro siguiente
    }
    let r = (marcadas.len() == vistas.len()).then(foto);
    for h in marcadas {
        SetWindowDisplayAffinity(h, 0);
    }
    r
}

impl Cristal {
    /// Lo que se ve ahora en la zona de pantalla `x, y, an, al` (pixeles).
    pub unsafe fn de_pantalla(x: i32, y: i32, an: i32, al: i32) -> Option<Cristal> {
        let mut foto = Lienzo::nuevo(an, al, 1.0)?;
        let dc = GetDC(null_mut());
        let bien = !dc.is_null() && BitBlt(foto.dc(), 0, 0, an, al, dc, x, y, 0x00CC_0020) != 0; // SRCCOPY
        GdiFlush();
        ReleaseDC(null_mut(), dc);
        bien.then(|| Cristal::reducir(&foto.copiar(0.0, 0.0, an as f64, al as f64), an as usize, al as usize))
    }

    pub fn reducir(px: &[u32], an: usize, al: usize) -> Cristal {
        let (ca, cl) = (an.div_ceil(CELDA).max(1), al.div_ceil(CELDA).max(1));
        let mut suma = vec![[0f32; 4]; ca * cl];
        for (y, fila) in px.chunks_exact(an.max(1)).take(al).enumerate() {
            for (x, p) in fila.iter().enumerate() {
                let s = &mut suma[y / CELDA * ca + x / CELDA];
                for (k, d) in [16, 8, 0].iter().enumerate() {
                    s[k] += ((p >> d) & 255) as f32;
                }
                s[3] += 1.0;
            }
        }
        let mut celdas: Vec<[f32; 3]> = suma.iter().map(|s| [0, 1, 2].map(|k| s[k] / s[3].max(1.0))).collect();
        for _ in 0..3 {
            celdas = (0..ca * cl)
                .map(|i| {
                    let (x, y) = (i % ca, i / ca);
                    let mut t = [0f32; 4];
                    for yy in y.saturating_sub(1)..(y + 2).min(cl) {
                        for xx in x.saturating_sub(1)..(x + 2).min(ca) {
                            (0..3).for_each(|k| t[k] += celdas[yy * ca + xx][k]);
                            t[3] += 1.0;
                        }
                    }
                    [0, 1, 2].map(|k| t[k] / t[3])
                })
                .collect();
        }
        Cristal { an: ca, al: cl, celdas }
    }

    /// La misma foto con la luz acotada para el tema de ahora: se calcula por celda, no por pixel.
    pub fn templado(&self) -> Cristal {
        Cristal { an: self.an, al: self.al, celdas: self.celdas.iter().map(|c| crate::tema::templar(*c)).collect() }
    }

    /// Color en el pixel (x, y) de la foto, suavizado entre celdas vecinas.
    pub fn en(&self, x: usize, y: usize) -> [f32; 3] {
        let eje = |v: usize, n: usize| {
            let p = ((v as f32 + 0.5) / CELDA as f32 - 0.5).clamp(0.0, (n - 1) as f32);
            (p as usize, (p as usize + 1).min(n - 1), p.fract())
        };
        let ((x0, x1, fx), (y0, y1, fy)) = (eje(x, self.an), eje(y, self.al));
        let c = |x: usize, y: usize, k: usize| self.celdas[y * self.an + x][k];
        [0, 1, 2].map(|k| {
            let (a, b) = (c(x0, y0, k) + (c(x1, y0, k) - c(x0, y0, k)) * fx, c(x0, y1, k) + (c(x1, y1, k) - c(x0, y1, k)) * fx);
            a + (b - a) * fy
        })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Abre un instante una ventana gris de 60 px y comprueba que la foto muestra lo de detras.
    #[test]
    #[ignore = "abre una ventana pequena un instante"]
    fn la_foto_no_incluye_las_ventanas_propias() {
        unsafe {
            let foto = || Cristal::de_pantalla(300, 300, 60, 60).unwrap().celdas;
            let distancia = |a: &[[f32; 3]], b: &[[f32; 3]]| a.iter().zip(b).map(|(a, b)| (0..3).map(|k| (a[k] - b[k]).abs()).sum::<f32>()).sum::<f32>() / a.len() as f32;
            let antes = foto();
            let v = if antes[12][1] > 128.0 { 0x30 } else { 0xC0u32 };
            let mut l = Lienzo::nuevo(60, 60, 1.0).unwrap();
            l.limpiar(0xFF00_0000 | v << 16 | v << 8 | v);
            let h = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE, w("STATIC").as_ptr(), w("").as_ptr(), WS_POPUP, 300, 300, 60, 60, null_mut(), null_mut(), null_mut(), null_mut());
            let (mut p, mut t, mut o) = (POINT { x: 300, y: 300 }, SIZE { cx: 60, cy: 60 }, POINT { x: 0, y: 0 });
            let mut m = BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA };
            UpdateLayeredWindow(h, null_mut(), &mut p, &mut t, l.dc(), &mut o, 0, &mut m, ULW_ALPHA);
            ShowWindow(h, SW_SHOWNOACTIVATE);
            DwmFlush();
            DwmFlush();
            let con = foto();
            let r = std::time::Instant::now();
            let limpia = sin(&[h], foto).unwrap();
            let ms = r.elapsed().as_secs_f64() * 1000.0;
            DestroyWindow(h);
            println!("con ventana {:.0}, sin ella {:.0}, {ms:.1} ms", distancia(&antes, &con), distancia(&antes, &limpia));
            assert!(distancia(&antes, &con) > 60.0, "la ventana de prueba no se vio");
            assert!(distancia(&antes, &limpia) < 30.0);
        }
    }

    #[test]
    fn desenfoca_sin_perder_el_color_medio_ni_salirse() {
        let liso = Cristal::reducir(&[0x204060; 50 * 30], 50, 30);
        assert_eq!((liso.en(0, 0), liso.en(49, 29), liso.en(900, 900)), ([32.0, 64.0, 96.0], [32.0, 64.0, 96.0], [32.0, 64.0, 96.0]));
        // Rayas de 1 px blancas y negras (como un texto): detras solo queda un gris parejo.
        let rayas: Vec<u32> = (0..60 * 60).map(|i| if i / 60 % 2 == 0 { 0xFFFFFF } else { 0 }).collect();
        let c = Cristal::reducir(&rayas, 60, 60);
        assert!((0..60).all(|y| (c.en(30, y)[0] - 127.5).abs() < 1.0));
        assert_eq!(Cristal::reducir(&[0xFFFFFF], 1, 1).en(5, 5), [255.0; 3]);
    }
}
