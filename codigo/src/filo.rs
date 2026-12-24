//! Borde de la barra recortada: una linea fina y continua alrededor de cada bloque, con las curvas suavizadas. Windows solo
//! recorta una ventana por pixeles enteros y las esquinas quedarian en escalones: el recorte se queda por dentro de la linea y
//! una ventana en capas, justo debajo de la barra y sin recibir clics, dibuja la linea y lo que falta hasta el recorte. Con la
//! barra transparente dibuja tambien su placa, con el tono del fondo de pantalla.

use crate::win::*;
use std::ffi::c_void;
use std::ptr::null_mut;

/// El tono de la barra cambia con lo que haya detras: se vuelve a mirar cada tanto.
const COLOR_MS: u64 = 2000;
/// Desde aqui un pixel se da por entero.
const ENTERO: f64 = 0.98;
/// La linea: negra sobre barra clara y blanca sobre barra oscura.
const LINEA: [(u32, f64); 2] = [(0x00_0000, 0.14), (0xFF_FFFF, 0.18)];
/// La luz viene de arriba: ahi la linea brilla mas y la placa se aclara un poco; hacia abajo se apagan.
const LUZ: f64 = 0.55;
const BRILLO: f64 = 0.10;
/// Diferencia de color que no merece volver a dibujar.
const TOLERA: u32 = 5;
/// Color de la barra de Windows, clara y oscura.
const PROPIO: [u32; 2] = [0xF3_F3F3, 0x1E_1E23];
/// Filas que se miran para sacar el color: la media quita el grano del vidrio.
const FILAS: i32 = 12;

/// Filas de los bloques (pueden salirse de la barra) y radio de sus esquinas.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Caja {
    pub y0: i32,
    pub y1: i32,
    pub radio: f64,
}

impl Caja {
    /// Luz de la fila `y`: 1 arriba del bloque, 0 abajo.
    fn luz(&self, y: i32) -> f64 {
        let (a, b) = (self.y0.max(0), self.y1);
        (1.0 - (y - a) as f64 / (b - a - 1).max(1) as f64).clamp(0.0, 1.0)
    }

    /// Parte (0 a 1) que ocupa la esquina en el pixel que esta a `x` del extremo del bloque y en la fila `y`.
    fn cobertura(&self, x: i32, y: i32) -> f64 {
        let (r, x, y) = (self.radio, x as f64 + 0.5, y as f64 + 0.5);
        let dy = (self.y0 as f64 + r - y).max(y - (self.y1 as f64 - r)).max(0.0);
        let dx = (r - x).max(0.0);
        if dx == 0.0 || dy == 0.0 {
            return 1.0;
        }
        (r + 0.5 - dx.hypot(dy)).clamp(0.0, 1.0)
    }

    /// Pixeles que hay que entrar desde el extremo del bloque para encontrar el primero entero de la fila `y`.
    fn entrada(&self, y: i32) -> i32 {
        (0..self.radio.ceil() as i32 + 1).find(|x| self.cobertura(*x, y) >= ENTERO).unwrap_or(0)
    }

    /// La misma forma por dentro de una linea de `g` px.
    fn dentro(&self, g: i32) -> Caja {
        Caja { y0: self.y0 + g, y1: self.y1 - g, radio: (self.radio - g as f64).max(0.0) }
    }

    /// Rectangulos de los pixeles que pone la propia barra (de `alto` px), de arriba abajo: los enteros por dentro de la linea.
    pub fn enteros(&self, bloques: &[(i32, i32)], alto: i32, g: i32) -> Vec<RECT> {
        let (mut v, d) = (Vec::new(), self.dentro(g));
        let (mut y, fin) = (d.y0.max(0), d.y1.min(alto));
        while y < fin {
            let e = d.entrada(y);
            let abajo = (y + 1..fin).find(|k| d.entrada(*k) != e).unwrap_or(fin);
            v.extend(bloques.iter().map(|b| RECT { left: b.0 + g + e, top: y, right: b.1 - g - e, bottom: abajo }).filter(|r| r.right > r.left));
            y = abajo;
        }
        v
    }

    /// Pixeles de un bloque que no pone la barra: (x, y, parte dentro del bloque, parte que es linea).
    fn contorno(&self, b: (i32, i32), alto: i32, g: i32) -> Vec<(i32, i32, f64, f64)> {
        let (mut v, d) = (Vec::new(), self.dentro(g));
        let mitad = (b.1 - b.0 + 1) / 2;
        for y in self.y0.max(0)..self.y1.min(alto) {
            let hay = (d.y0..d.y1).contains(&y);
            let hasta = if hay { (g + d.entrada(y)).min(mitad) } else { mitad };
            for x in 0..hasta {
                let fuera = self.cobertura(x, y);
                let linea = fuera - if hay && x >= g { d.cobertura(x - g, y).min(fuera) } else { 0.0 };
                if fuera > 0.0 {
                    v.push((b.0 + x, y, fuera, linea));
                    if b.1 - 1 - x != b.0 + x {
                        v.push((b.1 - 1 - x, y, fuera, linea));
                    }
                }
            }
        }
        v
    }
}

fn canal(c: u32, i: u32) -> f64 {
    ((c >> i) & 255) as f64
}

/// Pixel premultiplicado: el color de la barra con opacidad `base` y, encima, la linea con opacidad `l`.
fn tinta(barra: u32, base: f64, linea: u32, l: f64) -> u32 {
    let m = |i: u32| ((canal(barra, i) * base * (1.0 - l) + canal(linea, i) * l).round() as u32) << i;
    (((255.0 * (base * (1.0 - l) + l)).round() as u32) << 24) | m(16) | m(8) | m(0)
}

fn mezcla(a: u32, b: u32, t: f64) -> u32 {
    [16, 8, 0].map(|i| ((canal(a, i) * (1.0 - t) + canal(b, i) * t).round() as u32) << i).into_iter().sum()
}

/// Como tiene que quedar el borde.
#[derive(Clone, PartialEq)]
pub struct Trazo {
    pub caja: Caja,
    pub bloques: Vec<(i32, i32)>,
    /// Grosor de la linea en px.
    pub grosor: i32,
    /// Nivel de transparencia (0: opaca) y color de la placa que va debajo.
    pub nivel: u8,
    pub tinte: (u32, u32, u32),
    pub oscura: bool,
    /// Estilo de barra (para matices de Cristal y Arco) y color de acento actual (0xRRGGBB).
    pub estilo: u8,
    pub acento: u32,
}

type Sitio = (i32, i32, i32, i32);

pub struct Filo {
    hwnd: HWND,
    puesto: Option<(Sitio, Trazo, Vec<u32>)>,
    color_ms: u64,
}

impl Filo {
    pub unsafe fn nuevo(clase: &[u16], hinst: HANDLE) -> Filo {
        let ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_TOPMOST;
        let hwnd = CreateWindowExW(ex, clase.as_ptr(), w("Ascua - Filo").as_ptr(), WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), hinst, null_mut());
        Filo { hwnd, puesto: None, color_ms: 0 }
    }

    pub unsafe fn ocultar(&mut self) {
        if self.puesto.take().is_some() {
            ShowWindow(self.hwnd, SW_HIDE);
        }
    }

    /// Pone el borde y la placa de los bloques de la barra `h`, que ocupa `r` y de la que asoma la fraccion `asoma`. true si
    /// acaba de subir encima de todo: los iconos tienen que volver a ponerse delante.
    pub unsafe fn poner(&mut self, h: HWND, r: &RECT, t: Trazo, asoma: f64) -> bool {
        if asoma <= 0.0 || self.hwnd.is_null() || t.bloques.is_empty() {
            self.ocultar();
            return false;
        }
        let (sitio, ahora) = ((r.left, r.top, r.right, r.bottom), GetTickCount64());
        let igual = self.puesto.as_ref().map_or(false, |p| p.0 == sitio && p.1 == t);
        crate::recorte::acompasar(self.hwnd, r, asoma);
        // La barra transparente ya no se mira: su color se sabe y apenas pesa.
        if !igual || t.nivel == 0 && asoma >= 1.0 && ahora.saturating_sub(self.color_ms) >= COLOR_MS {
            self.color_ms = ahora;
            let c = if t.nivel == 0 { colores(r, &t) } else { vec![PROPIO[t.oscura as usize]; t.bloques.len() * 2] };
            let cerca = |v: &[u32]| v.iter().zip(&c).all(|(a, b)| [16, 8, 0].iter().all(|i| ((a >> i) & 255).abs_diff((b >> i) & 255) <= TOLERA));
            if !(igual && self.puesto.as_ref().map_or(false, |p| cerca(&p.2))) && self.dibujar(sitio, &t, &c) {
                ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                self.puesto = Some((sitio, t, c));
            }
        }
        let mover = |tras: HWND| SetWindowPos(self.hwnd, tras, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        // Al abrir Inicio sobre un juego, Windows pasa la barra a una capa superior donde no se la puede seguir: ponerse
        // «debajo de ella» dejaba la placa detras del juego. Alli basta con ir encima de las demas ventanas.
        if otra_capa(h, self.hwnd) {
            let baja = GetWindowLongW(self.hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST == 0;
            if baja {
                mover(-1isize as HWND);
            }
            return baja;
        }
        // Justo debajo de la barra: lo que la tape (Inicio, un juego) tapa tambien el borde.
        if GetWindow(h, GW_HWNDNEXT) != self.hwnd {
            mover(h);
        }
        false
    }

    unsafe fn dibujar(&self, s: Sitio, t: &Trazo, colores: &[u32]) -> bool {
        let (ancho, alto) = (s.2 - s.0, s.3 - s.1);
        // Los bloques vienen a lo largo y a lo ancho de la barra; a un lado, lo largo es el alto de la pantalla.
        let de_pie = alto > ancho;
        let (largo, grueso) = if de_pie { (alto, ancho) } else { (ancho, alto) };
        let en = |x: i32, y: i32| (if de_pie { x * ancho + y } else { y * ancho + x }) as usize;
        let dc = CreateCompatibleDC(null_mut());
        let (bmp, bits) = lienzo(dc, ancho, alto);
        let mut bien = false;
        if !bits.is_null() {
            let antes = SelectObject(dc, bmp);
            let px = std::slice::from_raw_parts_mut(bits, (ancho * alto) as usize); // nace transparente
            let (linea_base, fuerza_base) = LINEA[t.oscura as usize];
            let es_cristal = t.estilo == crate::barra::CRISTAL;
            let es_arco = t.estilo == crate::barra::ARCO;
            let (linea, fuerza) = if es_arco {
                (t.acento, if t.oscura { 0.42 } else { 0.36 })
            } else if es_cristal {
                (mezcla(linea_base, t.acento, 0.32), if t.oscura { 0.30 } else { 0.22 })
            } else {
                (linea_base, fuerza_base)
            };
            let (a, p) = crate::barra::PLACA[t.nivel as usize % 4];
            let (a, p) = (a as f64 / 255.0, p as f64 / 255.0);
            let total = 1.0 - (1.0 - a) * (1.0 - p); // la barra y, por debajo, el tinte de la placa
            let tinte_base = t.tinte.0 << 16 | t.tinte.1 << 8 | t.tinte.2;
            let tinte = if es_cristal { mezcla(tinte_base, t.acento, 0.14) } else { tinte_base };
            let brillo_mult = if es_cristal { 1.8 } else { 1.0 };
            if t.nivel > 0 {
                // La placa: el tono del fondo de pantalla, justo hasta donde empieza la linea.
                for z in t.caja.enteros(&t.bloques, grueso, t.grosor) {
                    for y in z.top..z.bottom {
                        let placa = tinta(mezcla(tinte, 0xFF_FFFF, BRILLO * brillo_mult * t.caja.luz(y)), p, 0, 0.0);
                        for x in z.left.clamp(0, largo)..z.right.clamp(0, largo) {
                            px[en(x, y)] = placa;
                        }
                    }
                }
            }
            for (i, b) in t.bloques.iter().enumerate() {
                for (x, y, c, l) in t.caja.contorno(*b, grueso, t.grosor) {
                    if (0..largo).contains(&x) {
                        let barra = mezcla(colores[i * 2], colores[i * 2 + 1], (x - b.0) as f64 / (b.1 - b.0).max(1) as f64);
                        // Sobre barra clara la linea es negra: se marca abajo, como una sombra.
                        let luz = t.caja.luz(y);
                        let fuerza_l = fuerza * (1.0 + LUZ * (2.0 * luz - 1.0) * if t.oscura { 1.0 } else { -1.0 });
                        let tinte_l = if t.nivel > 0 { mezcla(tinte, 0xFF_FFFF, BRILLO * brillo_mult * luz) } else { tinte };
                        let col_linea = if es_cristal && luz > 0.72 { mezcla(linea, 0xFF_FFFF, 0.45) } else { linea };
                        px[en(x, y)] = tinta(mezcla(tinte_l, barra, a / total), c * total, col_linea, l * fuerza_l);
                    }
                }
            }
            let (mut pos, mut tam, mut origen) = (POINT { x: s.0, y: s.1 }, SIZE { cx: ancho, cy: alto }, POINT { x: 0, y: 0 });
            let mut mezcla = BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA };
            bien = UpdateLayeredWindow(self.hwnd, null_mut(), &mut pos, &mut tam, dc, &mut origen, 0, &mut mezcla, ULW_ALPHA) != 0;
            SelectObject(dc, antes);
            DeleteObject(bmp);
        }
        DeleteDC(dc);
        bien
    }
}

/// true si Windows tiene las dos ventanas en capas distintas. La consulta no esta documentada: sin ella, false.
pub unsafe fn otra_capa(a: HWND, b: HWND) -> bool {
    static HAY: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let (mut x, mut y) = (0u32, 0u32);
    *HAY.get_or_init(|| existe("user32.dll", "GetWindowBand")) && GetWindowBand(a, &mut x) != 0 && GetWindowBand(b, &mut y) != 0 && x != y
}

impl Drop for Filo {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.hwnd);
        }
    }
}

pub unsafe fn lienzo(dc: HDC, ancho: i32, alto: i32) -> (HGDIOBJ, *mut u32) {
    let mut info: BITMAPINFO = std::mem::zeroed();
    info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    (info.bmiHeader.biWidth, info.bmiHeader.biHeight) = (ancho, -alto);
    (info.bmiHeader.biPlanes, info.bmiHeader.biBitCount) = (1, 32);
    let mut bits: *mut c_void = null_mut();
    let bmp = CreateDIBSection(dc, &info, 0, &mut bits, null_mut(), 0);
    (bmp, if bmp.is_null() { null_mut() } else { bits as *mut u32 })
}

/// Color de la barra en los dos extremos de cada bloque, a media altura: junto al borde nunca hay iconos.
unsafe fn colores(r: &RECT, t: &Trazo) -> Vec<u32> {
    let de_pie = crate::recorte::vertical(r);
    let (ancho, dc) = (crate::recorte::medidas(r).0, CreateCompatibleDC(null_mut()));
    // Una tira a media barra: tumbada, `FILAS` filas; de pie, `FILAS` columnas que luego se giran.
    let (an, al, x, y) = if de_pie {
        (FILAS, ancho, (r.left + r.right - FILAS) / 2, r.top)
    } else {
        (ancho, FILAS, r.left, (r.top + r.bottom - FILAS) / 2)
    };
    let (bmp, bits) = lienzo(dc, an, al);
    let mut v = vec![PROPIO[t.oscura as usize]; t.bloques.len() * 2];
    if !bits.is_null() {
        let antes = SelectObject(dc, bmp);
        let pantalla = GetDC(null_mut());
        if BitBlt(dc, 0, 0, an, al, pantalla, x, y, SRCCOPY) != 0 {
            GdiFlush();
            let px = std::slice::from_raw_parts(bits, (an * al) as usize);
            v = if de_pie { leer(&crate::nitidez::girar(px, an), ancho, t) } else { leer(px, ancho, t) };
        }
        ReleaseDC(null_mut(), pantalla);
        SelectObject(dc, antes);
        DeleteObject(bmp);
    }
    DeleteDC(dc);
    v
}

/// Saca el color de `FILAS` filas de pantalla.
fn leer(px: &[u32], ancho: i32, t: &Trazo) -> Vec<u32> {
    let media = |xs: [i32; 2]| {
        let mut p = Vec::new();
        for y in 0..FILAS {
            p.extend(xs.iter().filter(|x| (0..ancho).contains(*x)).filter_map(|x| px.get((y * ancho + x) as usize).copied()));
        }
        (!p.is_empty()).then(|| [16, 8, 0].map(|i| p.iter().map(|c| canal(*c, i)).sum::<f64>() / p.len() as f64))
    };
    let color = |xs: [i32; 2]| media(xs).map_or(PROPIO[t.oscura as usize], |c| [0, 1, 2].iter().map(|k| (c[*k].round() as u32) << (16 - 8 * k)).sum());
    t.bloques.iter().flat_map(|b| [color([b.0 + t.grosor + 1, b.0 + t.grosor + 2]), color([b.1 - t.grosor - 2, b.1 - t.grosor - 3])]).collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const ISLA: Caja = Caja { y0: 4, y1: 44, radio: 10.0 };

    #[test]
    fn el_recorte_y_el_borde_encajan_sin_huecos_ni_pisarse() {
        for (caja, g) in [(ISLA, 1), (Caja { y0: 4, y1: 44, radio: 20.0 }, 1), (Caja { y0: -20, y1: 44, radio: 10.0 }, 1), (Caja { y0: 5, y1: 55, radio: 12.5 }, 2)] {
            let (alto, bloques) = (caja.y1 + 4, [(8, 90), (100, 191)]);
            let mut veces = vec![0; (200 * alto) as usize];
            for r in caja.enteros(&bloques, alto, g) {
                for y in r.top..r.bottom {
                    (r.left..r.right).for_each(|x| veces[(y * 200 + x) as usize] += 1);
                }
            }
            let (mut suma, mut linea) = (veces.iter().sum::<i32>() as f64, 0.0);
            for b in bloques {
                for (x, y, c, l) in caja.contorno(b, alto, g) {
                    assert!(l >= 0.0 && l <= c);
                    veces[(y * 200 + x) as usize] += 1;
                    (suma, linea) = (suma + c, linea + l);
                }
            }
            assert!(veces.iter().all(|v| *v <= 1), "{caja:?}");
            // Entre las dos piezas suman el area exacta del rectangulo redondeado, y la linea la de su contorno.
            let (r, filas, pi) = (caja.radio, (caja.y1 - caja.y0.max(0)) as f64, std::f64::consts::PI);
            let abierta = caja.y0 < 0;
            let esquinas = if abierta { 2.0 } else { 4.0 };
            let area: f64 = bloques.iter().map(|b| (b.1 - b.0) as f64 * filas - esquinas * r * r * (1.0 - pi / 4.0)).sum();
            assert!((suma - area).abs() < 4.0, "{caja:?}: {suma} {area}");
            let g = g as f64;
            let largo: f64 = bloques.iter().map(|b| (if abierta { 1.0 } else { 2.0 }) * ((b.1 - b.0) as f64 - 2.0 * r) + 2.0 * filas - esquinas * r + esquinas * pi / 2.0 * (r - g / 2.0)).sum();
            assert!((linea - largo * g).abs() < 6.0, "{caja:?}: linea {linea} {}", largo * g);
        }
    }

    #[test]
    fn la_curva_pasa_poco_a_poco_de_nada_a_todo() {
        let m = ISLA.contorno((0, 100), 48, 1);
        assert!(m.iter().any(|p| p.2 < 0.5) && m.iter().filter(|p| p.2 > 0.3 && p.2 < 0.9).count() > 15);
        assert_eq!((ISLA.entrada(24), ISLA.cobertura(0, 4)), (0, 0.0)); // el lado es recto y la punta queda fuera
        assert!(m.contains(&(0, 24, 1.0, 1.0)) && m.contains(&(50, 4, 1.0, 1.0)) && !m.iter().any(|p| (p.0, p.1) == (50, 24)));
        assert_eq!((tinta(0xFF8000, 0.5, 0, 0.0), tinta(0, 1.0, 0xFFFFFF, 0.2)), (0x8080_4000, 0xFF33_3333));
    }

    #[test]
    fn la_luz_baja_de_arriba_a_abajo() {
        assert_eq!((ISLA.luz(4), ISLA.luz(43), Caja { y0: -20, y1: 44, radio: 10.0 }.luz(0)), (1.0, 0.0, 1.0));
        assert_eq!((mezcla(0x202020, 0xFF_FFFF, 0.0), mezcla(0x000000, 0xFF_FFFF, BRILLO)), (0x202020, 0x1A1A1A));
    }

    #[test]
    fn el_color_se_toma_de_dentro_de_cada_bloque() {
        let t = Trazo { caja: ISLA, bloques: vec![(10, 60), (80, 140)], grosor: 1, nivel: 0, tinte: (0, 0, 0), oscura: true, estilo: crate::barra::ISLAS, acento: 0xE8_742A };
        let fila: Vec<u32> = (0..150).map(|x| if (10..60).contains(&x) { 0x20_1F24 } else if (80..140).contains(&x) { 0x30_4050 } else { 0xE0_6080 }).collect();
        assert_eq!(leer(&fila.repeat(FILAS as usize), 150, &t), [0x20_1F24, 0x20_1F24, 0x30_4050, 0x30_4050]);
        assert_eq!(leer(&[], 150, &t), [PROPIO[1]; 4]);
    }
}
