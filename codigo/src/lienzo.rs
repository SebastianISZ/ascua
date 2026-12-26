//! Lienzo de dibujo: DIB de 32 bits con formas suavizadas por distancia con signo y texto GDI.
//! Se usa para las ventanas de interfaz (desplegable y gestion). Colores en 0xRRGGBB.

use crate::win::*;
use std::ffi::c_void;

pub type Color = u32;

pub const fn rgb(r: u32, g: u32, b: u32) -> Color {
    (r << 16) | (g << 8) | b
}

pub const F_REG14: usize = 0;
pub const F_SEMI14: usize = 1;
pub const F_REG12: usize = 2;
pub const F_SEMI16: usize = 3;
pub const F_SEMI26: usize = 4;
pub const F_REG11: usize = 5;
pub const F_SEMI13: usize = 6;
pub const F_SEMI20: usize = 7;
pub const F_SEMI44: usize = 8;

pub struct Lienzo {
    dc: HDC,
    bmp: HGDIOBJ,
    bits: *mut u32,
    pub ancho: i32,
    pub alto: i32,
    pub s: f64,
    /// true mientras se navega con el teclado: los controles enfocados dibujan su anillo.
    pub foco: bool,
    /// true mientras se dibuja texto ajeno (escrito, copiado o nombres de archivo): se pone tal cual, sin buscarle traduccion.
    pub crudo: bool,
    /// Fondo de vidrio ya compuesto (vacio: fondo liso).
    pub vidrio: Vec<u32>,
    fuentes: Vec<HGDIOBJ>,
    /// Lo unico que se puede pintar ahora, en pixeles (x0, y0, x1, y1). Normalmente, todo el lienzo.
    corte: (i32, i32, i32, i32),
}

fn sdf(px: f64, py: f64, cx: f64, cy: f64, hw: f64, hh: f64, r: f64) -> f64 {
    let qx = (px - cx).abs() - (hw - r);
    let qy = (py - cy).abs() - (hh - r);
    // La raiz solo hace falta en las esquinas; en lados e interior una de las dos es cero y la suma da lo mismo.
    let (ax, ay) = (qx.max(0.0), qy.max(0.0));
    let fuera = if ax > 0.0 && ay > 0.0 { ax.hypot(ay) } else { ax + ay };
    fuera + qx.max(qy).min(0.0) - r
}

impl Lienzo {
    pub fn nuevo(ancho_d: i32, alto_d: i32, escala: f64) -> Option<Lienzo> {
        unsafe {
            let ancho = (ancho_d as f64 * escala).round() as i32;
            let alto = (alto_d as f64 * escala).round() as i32;
            let dc = CreateCompatibleDC(std::ptr::null_mut());
            let mut info = BITMAPINFO::default();
            info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = ancho;
            info.bmiHeader.biHeight = -alto;
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            let mut bits: *mut c_void = std::ptr::null_mut();
            let bmp = CreateDIBSection(dc, &info, 0, &mut bits, std::ptr::null_mut(), 0);
            if bmp.is_null() || bits.is_null() {
                DeleteDC(dc);
                return None;
            }
            SelectObject(dc, bmp);
            SetBkMode(dc, TRANSPARENT);
            let f = |px: f64, peso: i32| -> HGDIOBJ {
                // Segoe UI Variable (Windows 11): optica propia para texto y para titulos; GDI cae a Segoe UI si no esta.
                let cara = w(if px >= 16.0 { "Segoe UI Variable Display" } else { "Segoe UI Variable Text" });
                CreateFontW(-((px * escala).round() as i32), 0, 0, 0, peso, 0, 0, 0, 1, 4, 0, 4, 0, cara.as_ptr())
            };
            let fuentes = vec![f(14.0, 400), f(14.0, 600), f(12.0, 400), f(16.0, 600), f(26.0, 600), f(11.0, 400), f(13.0, 600), f(20.0, 600), f(44.0, 600)];
            Some(Lienzo { dc, bmp, bits: bits as *mut u32, ancho, alto, s: escala, foco: false, crudo: false, vidrio: Vec::new(), fuentes, corte: (0, 0, ancho, alto) })
        }
    }

    pub fn dc(&self) -> HDC {
        self.dc
    }

    /// Limita lo que se pinta a un rectangulo (unidades de diseno); None vuelve a dejar todo el lienzo.
    pub fn recortar(&mut self, zona: Option<(f64, f64, f64, f64)>) {
        self.corte = zona.map_or((0, 0, self.ancho, self.alto), |(x, y, w, h)| {
            let r = self.rect_win(x, y, w, h);
            (r.left, r.top, r.right, r.bottom)
        });
        unsafe {
            SelectClipRgn(self.dc, std::ptr::null_mut());
            if zona.is_some() {
                IntersectClipRect(self.dc, self.corte.0, self.corte.1, self.corte.2, self.corte.3);
            }
        }
    }

    fn px(&mut self) -> &mut [u32] {
        unsafe { std::slice::from_raw_parts_mut(self.bits, (self.ancho * self.alto) as usize) }
    }

    pub fn limpiar(&mut self, c: Color) {
        for p in self.px().iter_mut() {
            *p = c;
        }
    }

    /// Fondo de la ventana: su vidrio si lo tiene; si no, el color liso.
    pub fn fondo(&mut self, c: Color) {
        let v = std::mem::take(&mut self.vidrio);
        let (x0, y0, x1, y1) = self.corte;
        let (an, hay) = (self.ancho as usize, v.len() == self.px().len());
        let px = self.px();
        for y in y0 as usize..y1 as usize {
            let fila = y * an + x0 as usize..y * an + x1 as usize;
            if hay {
                px[fila.clone()].copy_from_slice(&v[fila]);
            } else {
                px[fila].fill(c);
            }
        }
        self.vidrio = v;
    }

    /// Opacidad de tarjetas y barra lateral: sobre vidrio dejan pasar parte de lo de detras.
    pub fn capa(&self) -> f64 {
        if self.vidrio.is_empty() { 1.0 } else { 0.62 }
    }

    /// Rectangulo redondeado relleno (unidades de diseno) con opacidad `a` de 0 a 1.
    pub fn rrect(&mut self, x: f64, y: f64, ancho: f64, alto: f64, r: f64, c: Color, a: f64) {
        self.forma(x, y, ancho, alto, r, c, (a, a), 0.0, (f64::MIN, f64::MAX));
    }

    /// Franja pegada al borde superior (o inferior, `abajo`) de una caja redondeada: solo redondea las esquinas de ese lado.
    pub fn tapa(&mut self, x: f64, y: f64, ancho: f64, alto: f64, r: f64, c: Color, a: f64, abajo: bool) {
        self.forma(x, if abajo { y - r } else { y }, ancho, alto + r, r, c, (a, a), 0.0, (y, y + alto));
    }

    /// Contorno de 1 px de diseno.
    pub fn borde(&mut self, x: f64, y: f64, ancho: f64, alto: f64, r: f64, c: Color, a: f64) {
        self.forma(x, y, ancho, alto, r, c, (a, a), 1.0, (f64::MIN, f64::MAX));
    }

    fn forma(&mut self, x: f64, y: f64, ancho: f64, alto: f64, r: f64, c: Color, a: (f64, f64), grosor: f64, filas: (f64, f64)) {
        let s = self.s;
        let (cx, cy, hw, hh, rr) = ((x + ancho / 2.0) * s, (y + alto / 2.0) * s, ancho * s / 2.0, alto * s / 2.0, r * s);
        let g = grosor * s;
        let w = self.ancho;
        let x0 = ((cx - hw).floor() as i32 - 1).max(self.corte.0);
        let x1 = ((cx + hw).ceil() as i32 + 1).min(self.corte.2);
        let y0 = ((cy - hh).floor() as i32 - 1).max(self.corte.1);
        let y1 = ((cy + hh).ceil() as i32 + 1).min(self.corte.3);
        let (y0, y1) = (y0.max((filas.0 * s).round() as i32), y1.min((filas.1 * s).round() as i32));
        let (cr, cg, cb) = (((c >> 16) & 255) as f64, ((c >> 8) & 255) as f64, (c & 255) as f64);
        let px = self.px();
        for yy in y0..y1 {
            let a = a.0 + (a.1 - a.0) * ((yy as f64 + 0.5 - (cy - hh)) / (2.0 * hh).max(1.0)).clamp(0.0, 1.0);
            // En un contorno, el hueco del centro no se pinta: se salta entero.
            let recto = g > 0.0 && (yy as f64 + 0.5 - cy).abs() <= hh - rr.max(g + 1.0);
            let (hueco0, hueco1) = if recto { ((cx - hw + g + 1.0).ceil() as i32, (cx + hw - g - 1.0).floor() as i32) } else { (0, 0) };
            let mut xx = x0 - 1;
            while xx + 1 < x1 {
                xx += 1;
                if xx >= hueco0 && xx < hueco1 {
                    xx = hueco1 - 1;
                    continue;
                }
                let d = sdf(xx as f64 + 0.5, yy as f64 + 0.5, cx, cy, hw, hh, rr);
                let mut cob = (0.5 - d).clamp(0.0, 1.0);
                if g > 0.0 {
                    cob *= (d + g + 0.5).clamp(0.0, 1.0);
                }
                let t = cob * a;
                if t <= 0.0 {
                    continue;
                }
                let p = &mut px[(yy * w + xx) as usize];
                if t >= 1.0 {
                    *p = c & 0x00FF_FFFF; // opaco: no hay nada que mezclar
                    continue;
                }
                let (pr, pg, pb) = (((*p >> 16) & 255) as f64, ((*p >> 8) & 255) as f64, (*p & 255) as f64);
                let nr = pr + (cr - pr) * t;
                let ng = pg + (cg - pg) * t;
                let nb = pb + (cb - pb) * t;
                *p = ((nr.round() as u32) << 16) | ((ng.round() as u32) << 8) | (nb.round() as u32);
            }
        }
    }

    /// Contorno de grosor `g` (unidades de diseno) hacia adentro.
    pub fn contorno(&mut self, x: f64, y: f64, ancho: f64, alto: f64, r: f64, c: Color, g: f64) {
        self.forma(x, y, ancho, alto, r, c, (1.0, 1.0), g, (f64::MIN, f64::MAX));
    }

    // ---- acabado comun: luz de arriba, filo y sombra ----

    /// Relleno cuya opacidad va de `a.0` arriba a `a.1` abajo.
    pub fn velo(&mut self, x: f64, y: f64, ancho: f64, alto: f64, r: f64, c: Color, a: (f64, f64)) {
        self.forma(x, y, ancho, alto, r, c, a, 0.0, (f64::MIN, f64::MAX));
    }

    /// Filo de luz: borde de 1 px que se apaga hacia abajo.
    pub fn filo(&mut self, x: f64, y: f64, ancho: f64, alto: f64, r: f64) {
        self.forma(x, y, ancho, alto, r, 0xFF_FFFF, if crate::tema::oscuro() { (0.15, 0.03) } else { (0.95, 0.30) }, 1.0, (f64::MIN, f64::MAX));
    }

    /// Sombra suave alrededor y algo por debajo; no ensucia el interior, que puede ser translucido.
    pub fn sombra(&mut self, x: f64, y: f64, ancho: f64, alto: f64, r: f64, c: Color, a: f64) {
        for i in 1..=4 {
            let d = i as f64;
            self.forma(x - d, y - d + 1.0, ancho + 2.0 * d, alto + 2.0 * d, r + d, c, (a * 0.35 / d, a / d), 1.0, (f64::MIN, f64::MAX));
        }
    }

    /// Superficie que se levanta (botones, lo encendido): degradado del acento, filo y sombra de su color.
    pub fn realce(&mut self, x: f64, y: f64, ancho: f64, alto: f64, r: f64) {
        use crate::tema::{ACENTO, ACENTO_2};
        self.sombra(x, y, ancho, alto, r, ACENTO(), 0.16);
        self.rrect_deg(x, y, ancho, alto, r, mezcla(ACENTO(), 0xFF_FFFF, 0.10), mezcla(ACENTO(), ACENTO_2(), 0.45), 1.0);
        self.forma(x, y, ancho, alto, r, 0xFF_FFFF, (0.40, 0.04), 1.0, (f64::MIN, f64::MAX));
    }

    /// Caja del icono: con el color de Ascua si esta encendido o elegido.
    pub fn sello(&mut self, x: f64, y: f64, lado: f64, r: f64, c: Option<Color>) {
        let (c, a) = c.map_or((crate::tema::CARBON(), (0.11, 0.05)), |c| (c, (0.34, 0.14)));
        self.velo(x, y, lado, lado, r, c, a);
        self.forma(x, y, lado, lado, r, if crate::tema::oscuro() { 0xFF_FFFF } else { c }, (0.20, 0.05), 1.0, (f64::MIN, f64::MAX));
    }

    /// Interruptor de 40 x 22.
    pub fn palanca(&mut self, x: f64, y: f64, on: bool) {
        use crate::tema::{BLANCO, CARBON_FIJO, TRAZO};
        if on {
            self.realce(x, y, 40.0, 22.0, 11.0);
        } else {
            self.rrect(x, y, 40.0, 22.0, 11.0, TRAZO(), 1.0);
            self.velo(x, y, 40.0, 22.0, 11.0, CARBON_FIJO, (0.24, 0.0));
        }
        let cx = x + if on { 29.0 } else { 11.0 };
        self.sombra(cx - 8.0, y + 3.0, 16.0, 16.0, 8.0, CARBON_FIJO, 0.22);
        self.circulo(cx, y + 11.0, 8.0, if on { CARBON_FIJO } else { BLANCO });
        self.velo(cx - 8.0, y + 3.0, 16.0, 16.0, 8.0, if on { BLANCO } else { CARBON_FIJO }, if on { (0.20, 0.0) } else { (0.0, 0.12) });
    }

    pub fn circulo(&mut self, cx: f64, cy: f64, r: f64, c: Color) {
        self.rrect(cx - r, cy - r, 2.0 * r, 2.0 * r, r, c, 1.0);
    }

    /// Rectangulo redondeado con degradado diagonal de `c1` (arriba izquierda) a `c2` (abajo derecha).
    pub fn rrect_deg(&mut self, x: f64, y: f64, ancho: f64, alto: f64, r: f64, c1: Color, c2: Color, a: f64) {
        let s = self.s;
        let (cx, cy, hw, hh, rr) = ((x + ancho / 2.0) * s, (y + alto / 2.0) * s, ancho * s / 2.0, alto * s / 2.0, r * s);
        let w = self.ancho;
        let x0 = ((cx - hw).floor() as i32 - 1).max(self.corte.0);
        let x1 = ((cx + hw).ceil() as i32 + 1).min(self.corte.2);
        let y0 = ((cy - hh).floor() as i32 - 1).max(self.corte.1);
        let y1 = ((cy + hh).ceil() as i32 + 1).min(self.corte.3);
        let canal = |c: Color| (((c >> 16) & 255) as f64, ((c >> 8) & 255) as f64, (c & 255) as f64);
        let ((r1, g1, b1), (r2, g2, b2)) = (canal(c1), canal(c2));
        let px = self.px();
        for yy in y0..y1 {
            for xx in x0..x1 {
                let d = sdf(xx as f64 + 0.5, yy as f64 + 0.5, cx, cy, hw, hh, rr);
                let t = (0.5 - d).clamp(0.0, 1.0) * a;
                if t <= 0.0 {
                    continue;
                }
                let k = (((xx as f64 + 0.5 - (cx - hw)) + (yy as f64 + 0.5 - (cy - hh))) / (2.0 * (hw + hh))).clamp(0.0, 1.0);
                let (cr, cg, cb) = (r1 + (r2 - r1) * k, g1 + (g2 - g1) * k, b1 + (b2 - b1) * k);
                let p = &mut px[(yy * w + xx) as usize];
                let (pr, pg, pb) = (((*p >> 16) & 255) as f64, ((*p >> 8) & 255) as f64, (*p & 255) as f64);
                *p = (((pr + (cr - pr) * t).round() as u32) << 16) | (((pg + (cg - pg) * t).round() as u32) << 8) | ((pb + (cb - pb) * t).round() as u32);
            }
        }
    }

    /// Resplandor circular: opacidad maxima `a` en el centro que cae de forma suave hasta cero en el radio `r`.
    pub fn brillo(&mut self, cx: f64, cy: f64, r: f64, c: Color, a: f64) {
        let s = self.s;
        let (cxp, cyp, rp) = (cx * s, cy * s, r * s);
        let w = self.ancho;
        let x0 = ((cxp - rp).floor() as i32).max(self.corte.0);
        let x1 = ((cxp + rp).ceil() as i32).min(self.corte.2);
        let y0 = ((cyp - rp).floor() as i32).max(self.corte.1);
        let y1 = ((cyp + rp).ceil() as i32).min(self.corte.3);
        let (cr, cg, cb) = (((c >> 16) & 255) as f64, ((c >> 8) & 255) as f64, (c & 255) as f64);
        let px = self.px();
        for yy in y0..y1 {
            for xx in x0..x1 {
                let d = ((xx as f64 + 0.5 - cxp).hypot(yy as f64 + 0.5 - cyp)) / rp;
                if d >= 1.0 {
                    continue;
                }
                let t = a * (1.0 - d) * (1.0 - d);
                let p = &mut px[(yy * w + xx) as usize];
                let (pr, pg, pb) = (((*p >> 16) & 255) as f64, ((*p >> 8) & 255) as f64, (*p & 255) as f64);
                *p = (((pr + (cr - pr) * t).round() as u32) << 16) | (((pg + (cg - pg) * t).round() as u32) << 8) | ((pb + (cb - pb) * t).round() as u32);
            }
        }
    }

    pub fn texto(&mut self, x: f64, y: f64, t: &str, fuente: usize, c: Color, derecha: bool) {
        unsafe {
            SelectObject(self.dc, self.fuentes[fuente]);
            // COLORREF es 0x00BBGGRR
            let col = ((c & 255) << 16) | (c & 0xFF00) | ((c >> 16) & 255);
            SetTextColor(self.dc, col);
            SetTextAlign(self.dc, if derecha { TA_RIGHT } else { TA_LEFT });
            #[cfg(test)]
            crate::idioma::CAJAS.with(|c| {
                let an = self.medir(t, fuente);
                let x0 = if derecha { x - an } else { x };
                let alto = self.alto_texto("g", fuente);
                c.borrow_mut().push((x0, y, x0 + an, y + alto, t.to_string()));
            });
            let v = w(self.dicho(t));
            TextOutW(self.dc, (x * self.s).round() as i32, (y * self.s).round() as i32, v.as_ptr(), (v.len() - 1) as i32);
        }
    }

    fn dicho<'a>(&self, t: &'a str) -> &'a str {
        if self.crudo { t } else { crate::idioma::t(t) }
    }

    /// Renglones de un texto en un ancho: de que letra a que letra va cada uno. Corta por palabras; si una no cabe, por letras.
    pub fn renglones(&self, v: &[char], fuente: usize, ancho: f64) -> Vec<(usize, usize)> {
        let mide = |a: usize, b: usize| self.medir(&v[a..b].iter().collect::<String>(), fuente);
        let (mut r, mut ini, mut corte) = (Vec::new(), 0, 0); // `corte`: donde empieza la palabra de ahora
        let mut i = 0;
        while i < v.len() {
            if v[i] == '\n' {
                r.push((ini, i));
                (ini, corte) = (i + 1, i + 1);
            } else if v[i].is_whitespace() {
                corte = i + 1;
            } else if (i + 1 == v.len() || v[i + 1].is_whitespace() || i - corte >= 24 || v[i] > '\u{2E80}') && mide(ini, i + 1) > ancho {
                if corte > ini {
                    r.push((ini, corte));
                    ini = corte;
                    i = ini;
                    continue;
                }
                let mut fin = ini + 1;
                while fin < i + 1 && mide(ini, fin + 1) <= ancho {
                    fin += 1;
                }
                r.push((ini, fin));
                (ini, corte, i) = (fin, fin, fin);
                continue;
            } else if v[i] > '\u{2E80}' {
                corte = i + 1; // el japones se corta entre dos letras cualesquiera
            }
            i += 1;
        }
        r.push((ini, v.len()));
        r
    }

    /// Texto centrado en `cx`, medido con la fuente real.
    pub fn texto_centrado(&mut self, cx: f64, y: f64, t: &str, fuente: usize, c: Color) {
        self.texto(cx - self.medir(t, fuente) / 2.0, y, t, fuente, c, false);
    }

    /// Ancho de un texto con su fuente real, en unidades de diseno.
    pub fn medir(&self, t: &str, fuente: usize) -> f64 {
        let v = w(self.dicho(t));
        let mut tam = SIZE { cx: 0, cy: 0 };
        unsafe {
            SelectObject(self.dc, self.fuentes[fuente]);
            GetTextExtentPoint32W(self.dc, v.as_ptr(), (v.len() - 1) as i32, &mut tam);
        }
        tam.cx as f64 / self.s
    }

    #[cfg(test)]
    fn alto_texto(&self, t: &str, fuente: usize) -> f64 {
        let (v, mut tam) = (w(t), SIZE { cx: 0, cy: 0 });
        unsafe {
            SelectObject(self.dc, self.fuentes[fuente]);
            GetTextExtentPoint32W(self.dc, v.as_ptr(), 1, &mut tam);
        }
        tam.cy as f64 / self.s
    }

    /// Texto recortado con puntos suspensivos si pasa de `max` unidades de diseno.
    pub fn texto_corto(&mut self, x: f64, y: f64, t: &str, fuente: usize, c: Color, max: f64) {
        let t = self.dicho(t);
        let mut s = t.to_string();
        let mut n = t.chars().count();
        while n > 0 && self.medir(&s, fuente) > max {
            n -= 1;
            s = format!("{}…", t.chars().take(n).collect::<String>().trim_end());
        }
        self.texto(x, y, &s, fuente, c, false);
    }

    /// Imagen cuadrada de `lado` pixeles, ARGB premultiplicado, con su esquina en (x, y).
    pub fn imagen(&mut self, v: &[u32], lado: usize, x: f64, y: f64) {
        let (x0, y0) = ((x * self.s).round().max(0.0) as usize, (y * self.s).round().max(0.0) as usize);
        let (an, c0) = (self.ancho as usize, self.corte);
        let px = self.px();
        for (i, c) in v.iter().enumerate() {
            let (xx, yy) = (x0 + i % lado, y0 + i / lado);
            if (c0.0 as usize..c0.2 as usize).contains(&xx) && (c0.1 as usize..c0.3 as usize).contains(&yy) {
                let p = &mut px[yy * an + xx];
                let queda = 255 - (c >> 24);
                *p = [16, 8, 0].iter().fold(0, |s, d| s | (((c >> d) & 255) + (((*p >> d) & 255) * queda + 127) / 255).min(255) << d);
            }
        }
    }

    /// Marca de Ascua: el zorro de la variante 4 (vector trazado de `recursos/zorro-variante-4.svg`) sobre un cuadrado
    /// redondeado crema. Se rellena con regla par-impar y cobertura exacta en horizontal (4 u 8 muestras en vertical).
    pub fn marca(&mut self, x: f64, y: f64, tam: f64) {
        let formas = formas_marca();
        self.rrect(x, y, tam, tam, 28.0 / 128.0 * tam, rgb(255, 248, 232), 1.0);
        if tam >= 40.0 {
            self.borde(x, y, tam, tam, 28.0 / 128.0 * tam, rgb(29, 24, 20), 0.14);
        }
        // caja del dibujo: se ajusta al 80 % del cuadrado, centrada
        let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for (_, ps) in formas {
            for p in ps {
                for (px, py) in p {
                    x0 = x0.min(*px);
                    y0 = y0.min(*py);
                    x1 = x1.max(*px);
                    y1 = y1.max(*py);
                }
            }
        }
        let k = tam * 0.8 / (x1 - x0).max(y1 - y0).max(1.0);
        let (ox, oy) = (x + tam / 2.0 - (x0 + x1) / 2.0 * k, y + tam / 2.0 - (y0 + y1) / 2.0 * k);
        let s = self.s;
        let muestras: usize = if tam >= 48.0 { 4 } else { 8 };
        for (color, ps) in formas {
            let pol: Vec<Vec<(f64, f64)>> = ps.iter().map(|p| p.iter().map(|(px, py)| ((ox + px * k) * s, (oy + py * k) * s)).collect()).collect();
            self.rellenar_par_impar(&pol, *color, muestras, 1.0);
        }
    }

    /// Icono `k` en una caja de 20 x 20 con esquina superior izquierda (x, y), en el color `c`.
    pub fn icono(&mut self, k: u8, x: f64, y: f64, c: Color) {
        self.icono_de(k, x, y, 20.0, c);
    }

    /// Dibuja un icono con la plantilla en `base` y lo llena de abajo arriba en `lleno` segun `nivel` (0.0 a 1.0).
    pub fn icono_nivel(&mut self, k: u8, x: f64, y: f64, tam: f64, base: Color, lleno: Color, nivel: f64) {
        self.icono_de(k, x, y, tam, base);
        let k_nivel = nivel.clamp(0.0, 1.0);
        if !(k_nivel > 0.0) {
            return;
        }
        let antes = self.corte;
        let alto = (tam * k_nivel).max(1.0);
        let r = self.rect_win(x - 1.0, y + tam - alto, tam + 2.0, alto + 1.0);
        self.corte = (antes.0.max(r.left), antes.1.max(r.top), antes.2.min(r.right), antes.3.min(r.bottom));
        self.icono_de(k, x, y, tam, lleno);
        self.corte = antes;
    }

    /// El mismo icono en una caja de `tam` x `tam`. Va con volumen: luz de arriba abajo, un filo claro en el borde superior y
    /// la sombra de cada capa sobre la de detras, que la separa sin perder nitidez en tamanos pequenos.
    pub fn icono_de(&mut self, k: u8, x: f64, y: f64, tam: f64, c: Color) {
        let Some(capas) = formas_iconos().get(k as usize) else { return };
        let (s, e) = (self.s, tam / 20.0);
        let (ox, oy) = ((x * s).floor() - 1.0, (y * s).floor() - 1.0);
        let n = (tam * s).ceil() as usize + 3;
        let claro = crate::tema::luz(c) > 0.35;
        let (alto, bajo) = if claro { (mezcla(c, 0xFF_FFFF, 0.34), mezcla(c, 0, 0.12)) } else { (mezcla(c, 0xFF_FFFF, 0.14), c) };
        let corte = self.corte;
        if ox as i32 >= corte.2 || oy as i32 >= corte.3 || ox as i32 + n as i32 <= corte.0 || oy as i32 + n as i32 <= corte.1 {
            return;
        }
        let baja = ((e * s * 0.7).round() as usize).max(1) * n;
        let mut detras = vec![0f32; n * n];
        let mut i = 0;
        while i < capas.len() {
            // Las capas seguidas de la misma fuerza son una sola pieza: donde se pisan no hay ni doble color ni sombra.
            let (marca, mut cob) = (capas[i].0, vec![0f32; n * n]);
            let (fuerza, alto, bajo) = if marca == BRASA { (1.0, mezcla(brasa(c), 0xFF_FFFF, 0.30), brasa(c)) } else { (marca, alto, bajo) };
            while i < capas.len() && capas[i].0 == marca {
                let pol: Vec<Vec<(f64, f64)>> = capas[i].1.iter().map(|p| p.iter().map(|(px, py)| ((x + px * e) * s - ox, (y + py * e) * s - oy)).collect()).collect();
                barrer(&pol, n, n, 8, |fila, acc| acc.iter().enumerate().for_each(|(j, a)| cob[fila * n + j] = cob[fila * n + j].max(a.min(1.0))));
                i += 1;
            }
            for j in 0..n * n {
                let (px, py) = (ox as i64 + (j % n) as i64, oy as i64 + (j / n) as i64);
                if px < corte.0 as i64 || py < corte.1 as i64 || px >= corte.2 as i64 || py >= corte.3 as i64 {
                    continue;
                }
                let t = ((j / n) as f64 / n as f64).clamp(0.0, 1.0);
                let (de, enc) = (cob[j] as f64, if j >= n { cob[j - n] as f64 } else { 0.0 });
                let som = if j >= baja { cob[j - baja] as f64 } else { 0.0 } * (1.0 - de) * detras[j] as f64;
                let donde = py as usize * self.ancho as usize + px as usize;
                let p = &mut self.px()[donde];
                if som > 0.0 {
                    *p = mezcla(*p, crate::tema::CARBON_FIJO, som * if claro { 0.42 } else { 0.24 });
                }
                if de > 0.0 {
                    let cuerpo = if c == crate::tema::CARBON_FIJO { fuerza * 0.66 } else { fuerza }; // sobre un relleno, que mande el detalle
                    let a = if fuerza < 0.5 { cuerpo * (1.22 - 0.44 * t) } else { fuerza };
                    *p = mezcla(*p, mezcla(alto, bajo, t), de * a);
                    *p = mezcla(*p, 0xFF_FFFF, (de - enc).max(0.0) * fuerza * if claro { 0.38 } else { 0.16 });
                }
                detras[j] = detras[j].max(cob[j]);
            }
        }
    }

    /// Rellena un camino de SVG (ordenes M, L, Q y Z) multiplicado por `k`.
    #[allow(dead_code)] // lo usa el instalador
    pub fn trazado(&mut self, d: &str, k: f64, c: Color) {
        let pol: Vec<Vec<(f64, f64)>> = camino(d).iter().map(|p| p.iter().map(|(x, y)| (x * k, y * k)).collect()).collect();
        self.rellenar_par_impar(&pol, c, 8, 1.0);
    }

    /// Rellena polígonos (coordenadas en píxeles) con la regla par-impar y mezcla con el color `c`.
    fn rellenar_par_impar(&mut self, pol: &[Vec<(f64, f64)>], c: Color, muestras: usize, opacidad: f64) {
        let (w, h) = (self.ancho as usize, self.alto as usize);
        let (x0, y0, x1, y1) = self.corte;
        let caja = pol.iter().flatten().fold((f64::MAX, f64::MAX, f64::MIN, f64::MIN), |c, p| (c.0.min(p.0), c.1.min(p.1), c.2.max(p.0), c.3.max(p.1)));
        if caja.0 > x1 as f64 || caja.1 > y1 as f64 || caja.2 < x0 as f64 || caja.3 < y0 as f64 {
            return;
        }
        let px = self.px();
        barrer(pol, w, h, muestras, |fila, acc| {
            if fila < y0 as usize || fila >= y1 as usize {
                return;
            }
            for (i, a) in acc.iter().enumerate().take(x1 as usize).skip(x0 as usize).filter(|e| *e.1 > 0.002) {
                let p = &mut px[fila * w + i];
                *p = mezcla(*p, c, (*a as f64).min(1.0) * opacidad);
            }
        });
    }
    /// Copia de un rectangulo del lienzo (unidades de diseno).
    pub fn copiar(&mut self, x: f64, y: f64, w: f64, h: f64) -> Vec<u32> {
        let (px0, py0, pw, ph) = self.rect_px(x, y, w, h);
        let a = self.ancho as usize;
        unsafe {
            GdiFlush(); // el texto pendiente tambien se copia
        }
        let p = self.px();
        let mut v = Vec::with_capacity(pw * ph);
        for yy in py0..py0 + ph {
            v.extend_from_slice(&p[yy * a + px0..yy * a + px0 + pw]);
        }
        v
    }

    /// Devuelve al lienzo un rectangulo guardado con `copiar`.
    pub fn pegar(&mut self, v: &[u32], x: f64, y: f64, w: f64, h: f64) {
        let (px0, py0, pw, ph) = self.rect_px(x, y, w, h);
        if v.len() != pw * ph {
            return;
        }
        let (a, c) = (self.ancho as usize, self.corte);
        let (x0, x1) = (px0.max(c.0 as usize), (px0 + pw).min(c.2 as usize));
        let p = self.px();
        for (i, yy) in (py0..py0 + ph).enumerate() {
            if x0 < x1 && (c.1 as usize..c.3 as usize).contains(&yy) {
                p[yy * a + x0..yy * a + x1].copy_from_slice(&v[i * pw + x0 - px0..i * pw + x1 - px0]);
            }
        }
    }

    /// Marca como opacos (alfa 255) los pixeles de un rectangulo: lo dibujado despues de `finalizar` los deja con alfa 0.
    pub fn opacar(&mut self, x: f64, y: f64, w: f64, h: f64) {
        let (px0, py0, pw, ph) = self.rect_px(x, y, w, h);
        let a = self.ancho as usize;
        let p = self.px();
        for yy in py0..py0 + ph {
            for q in &mut p[yy * a + px0..yy * a + px0 + pw] {
                *q |= 0xFF00_0000;
            }
        }
    }

    /// Rectangulo en pixeles de la ventana (para actualizar solo esa parte de una ventana en capas).
    pub fn rect_win(&self, x: f64, y: f64, w: f64, h: f64) -> RECT {
        let (px, py, pw, ph) = self.rect_px(x, y, w, h);
        RECT { left: px as i32, top: py as i32, right: (px + pw) as i32, bottom: (py + ph) as i32 }
    }

    fn rect_px(&self, x: f64, y: f64, w: f64, h: f64) -> (usize, usize, usize, usize) {
        let s = self.s;
        let x0 = ((x * s).floor() as i32).clamp(0, self.ancho);
        let y0 = ((y * s).floor() as i32).clamp(0, self.alto);
        let x1 = (((x + w) * s).ceil() as i32).clamp(x0, self.ancho);
        let y1 = (((y + h) * s).ceil() as i32).clamp(y0, self.alto);
        (x0 as usize, y0 as usize, (x1 - x0) as usize, (y1 - y0) as usize)
    }
    /// Pixeles ARGB premultiplicados del lienzo, con alfa por cobertura de un rectangulo redondeado de radio `radio` px (para iconos).
    pub fn pixeles_icono(&mut self, radio: f64) -> Vec<u32> {
        let (w, h) = (self.ancho as usize, self.alto as usize);
        let (fw, fh) = (w as f64, h as f64);
        let px = self.px();
        let mut v = Vec::with_capacity(w * h);
        for y in 0..h {
            for x in 0..w {
                let p = px[y * w + x] & 0x00FF_FFFF;
                let cob = (0.5 - sdf(x as f64 + 0.5, y as f64 + 0.5, fw / 2.0, fh / 2.0, fw / 2.0, fh / 2.0, radio)).clamp(0.0, 1.0);
                let (r, g, b) = (((p >> 16) & 255) as f64 * cob, ((p >> 8) & 255) as f64 * cob, (p & 255) as f64 * cob);
                v.push((((cob * 255.0).round() as u32) << 24) | ((r.round() as u32) << 16) | ((g.round() as u32) << 8) | (b.round() as u32));
            }
        }
        v
    }

    /// Convierte lo dibujado en pixeles premultiplicados con alfa por pixel (esquinas suaves y borde de 1 px).
    pub fn finalizar(&mut self, radio: f64) {
        unsafe {
            GdiFlush(); // el texto que Windows tenga pendiente va antes: si no, quedaria sin acabar
        }
        let (w, h, s) = (self.ancho as usize, self.alto as usize, self.s);
        let r = radio * s;
        let (fw, fh) = (w as f64, h as f64);
        let margen = r.ceil() as usize + 2;
        let c = self.corte;
        let px = self.px();
        for y in c.1 as usize..c.3 as usize {
            for x in c.0 as usize..c.2 as usize {
                let p = &mut px[y * w + x];
                let v = *p & 0x00FF_FFFF;
                if x >= margen && x < w - margen && y >= margen && y < h - margen {
                    *p = 0xFF00_0000 | v; // dentro no hay borde que calcular
                    continue;
                }
                let (mut rr, mut gg, mut bb) = (((v >> 16) & 255) as f64, ((v >> 8) & 255) as f64, (v & 255) as f64);
                let mut a = 255.0;
                if x < margen || x >= w - margen || y < margen || y >= h - margen {
                    let d = sdf(x as f64 + 0.5, y as f64 + 0.5, fw / 2.0, fh / 2.0, fw / 2.0, fh / 2.0, r);
                    let cob = (0.5 - d).clamp(0.0, 1.0);
                    let borde = cob * (1.0 - (0.5 - (d + s)).clamp(0.0, 1.0));
                    let t = 0.16 * borde;
                    if crate::tema::oscuro() {
                        rr += (255.0 - rr) * t;
                        gg += (255.0 - gg) * t;
                        bb += (255.0 - bb) * t;
                    } else {
                        rr -= rr * t;
                        gg -= gg * t;
                        bb -= bb * t;
                    }
                    a *= cob;
                }
                let kk = a / 255.0;
                *p = ((a.round() as u32) << 24) | (((rr * kk).round() as u32) << 16) | (((gg * kk).round() as u32) << 8) | ((bb * kk).round() as u32);
            }
        }
    }

    /// Deja a la vista solo una pastilla de `w` x `h`, centrada y pegada arriba (o abajo): dentro, lo dibujado en `v` con
    /// fuerza `k` sobre el color `fondo`; fuera, transparente. Premultiplicado, con las curvas suaves y un borde de 1 px.
    pub fn pastilla(&mut self, v: &[u32], (w, h): (f64, f64), r: f64, abajo: bool, fondo: Color, k: f64) {
        let (s, an, al) = (self.s, self.ancho as usize, self.alto as usize);
        // En pixeles enteros y de la misma paridad que el lienzo: los lados rectos no quedan borrosos ni descentrados.
        let mut pw = ((w * s).round() as usize).min(an);
        pw -= (an - pw) % 2;
        let ph = ((h * s).round() as usize).min(al);
        let (x0, y0) = ((an - pw) / 2, if abajo { al - ph } else { 0 });
        let (r, g) = ((r * s).min(pw.min(ph) as f64 / 2.0), s.round().max(1.0));
        let (cx, cy, hw, hh) = (an as f64 / 2.0, y0 as f64 + ph as f64 / 2.0, pw as f64 / 2.0, ph as f64 / 2.0);
        let (m, linea) = (r.ceil() as usize + 1, if crate::tema::oscuro() { 255.0 } else { 0.0 });
        let f = [16, 8, 0].map(|d| ((fondo >> d) & 255) as f64);
        // Donde no hay curva ni borde el resultado solo depende del valor de cada canal: se calcula una vez.
        let tabla = f.map(|f| std::array::from_fn::<u32, 256, _>(|c| (f + (c as f64 - f) * k).round() as u32));
        for (i, p) in self.px().iter_mut().enumerate() {
            let (x, y) = (i % an, i / an);
            if x < x0 || x >= x0 + pw || y < y0 || y >= y0 + ph {
                *p = 0;
                continue;
            }
            let (dx, dy) = ((x - x0).min(x0 + pw - 1 - x), (y - y0).min(y0 + ph - 1 - y));
            if dx.min(dy) as f64 >= g && (dx >= m || dy >= m) {
                *p = (0..3).fold(255, |s, j| s << 8 | tabla[j][((v[i] >> (16 - 8 * j)) & 255) as usize]);
                continue;
            }
            let d = if dx < m && dy < m { sdf(x as f64 + 0.5, y as f64 + 0.5, cx, cy, hw, hh, r) } else { -(dx.min(dy) as f64) - 0.5 };
            let a = (0.5 - d).clamp(0.0, 1.0);
            let b = 0.16 * (d + g + 0.5).clamp(0.0, 1.0);
            *p = (0..3).fold((a * 255.0).round() as u32, |s, j| {
                let c = f[j] + (((v[i] >> (16 - 8 * j)) & 255) as f64 - f[j]) * k;
                s << 8 | ((c + (linea - c) * b) * a).round() as u32
            });
        }
    }

    /// Llena el lienzo con vidrio esmerilado tenido de `c` con opacidad `a`; `desde` es la fila de la foto que toca arriba.
    pub fn esmerilar(&mut self, v: &crate::cristal::Cristal, desde: usize, c: Color, a: f64) {
        let (w, a, v) = (self.ancho as usize, a as f32, v.templado());
        let tinte = [16, 8, 0].map(|d| ((c >> d) & 255) as f32 * a);
        for (i, p) in self.px().iter_mut().enumerate() {
            let f = v.en(i % w, i / w + desde);
            *p = (0..3).fold(0, |s, k| s << 8 | (tinte[k] + f[k] * (1.0 - a)).round() as u32);
        }
    }

    /// Franja horizontal opaca, en pixeles enteros, sobre un lienzo ya finalizado.
    pub fn franja(&mut self, x0: f64, x1: f64, y: f64, alto: f64, c: Color) {
        let s = self.s;
        let (a, b) = (((x0 * s).round().max(0.0)) as usize, ((x1 * s).round().max(0.0) as usize).min(self.ancho as usize));
        let (t, f) = (((y * s - 0.01).ceil().max(0.0)) as usize, (((y + alto) * s + 0.01).floor().max(0.0) as usize).min(self.alto as usize));
        let w = self.ancho as usize;
        let px = self.px();
        for yy in t..f {
            if a < b {
                px[yy * w + a..yy * w + b].fill(0xFF00_0000 | c);
            }
        }
    }
}

/// `a` acercado a `b` tanto como diga `t` (de 0 a 1).
pub fn mezcla(a: Color, b: Color, t: f64) -> Color {
    [16, 8, 0].iter().fold(0, |s, d| {
        let (p, q) = (((a >> d) & 255) as f64, ((b >> d) & 255) as f64);
        s | (((p + (q - p) * t).round() as u32) << d)
    })
}

/// Recorre unos poligonos (regla par-impar) y da, fila a fila, cuanto cubren de cada pixel.
fn barrer(pol: &[Vec<(f64, f64)>], w: usize, h: usize, muestras: usize, mut fila: impl FnMut(usize, &[f32])) {
    let (ymin, ymax) = pol.iter().flatten().fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p.1), b.max(p.1)));
    let (mut acc, mut xs) = (vec![0f32; w], Vec::<f64>::new());
    for yy in (ymin.floor().max(0.0) as usize)..((ymax.ceil().max(0.0) as usize + 1).min(h)) {
        acc.iter_mut().for_each(|a| *a = 0.0);
        for sub in 0..muestras {
            let sy = yy as f64 + (sub as f64 + 0.5) / muestras as f64;
            xs.clear();
            for p in pol {
                for (i, &(ax, ay)) in p.iter().enumerate() {
                    let (bx, by) = p[(i + 1) % p.len()];
                    if (ay <= sy) != (by <= sy) {
                        xs.push(ax + (sy - ay) / (by - ay) * (bx - ax));
                    }
                }
            }
            xs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            for par in xs.chunks_exact(2) {
                let (xa, xb) = (par[0].max(0.0), par[1].min(w as f64));
                if xb <= xa {
                    continue;
                }
                for i in xa.floor() as usize..(xb.ceil() as usize).min(w) {
                    acc[i] += ((xb.min(i as f64 + 1.0) - xa.max(i as f64)).max(0.0) / muestras as f64) as f32;
                }
            }
        }
        fila(yy, &acc);
    }
}

impl Drop for Lienzo {
    fn drop(&mut self) {
        unsafe {
            DeleteDC(self.dc); // primero: mientras exista, retiene la fuente y el mapa de bits elegidos
            DeleteObject(self.bmp);
            for f in &self.fuentes {
                DeleteObject(*f);
            }
        }
    }
}

type Formas = Vec<(Color, Vec<Vec<(f64, f64)>>)>;

/// Contornos de un atributo `d` de SVG con las ordenes M, L, Q y Z; las curvas se aplanan en 6 tramos.
fn camino(d: &str) -> Vec<Vec<(f64, f64)>> {
    let mut subs: Vec<Vec<(f64, f64)>> = Vec::new();
    let (mut cmd, mut nums, mut cur): (char, Vec<f64>, String) = (' ', Vec::new(), String::new());
    let mut pos = (0.0, 0.0);
    for ch in d.chars().chain(std::iter::once(' ')) {
        if ch.is_ascii_digit() || ch == '.' || ch == '-' {
            cur.push(ch);
            continue;
        }
        if !cur.is_empty() {
            nums.push(cur.parse().unwrap_or(0.0));
            cur.clear();
            match (cmd, nums.len()) {
                ('M', 2) => {
                    pos = (nums[0], nums[1]);
                    subs.push(vec![pos]);
                    nums.clear();
                }
                ('L', 2) => {
                    pos = (nums[0], nums[1]);
                    if let Some(s) = subs.last_mut() {
                        s.push(pos);
                    }
                    nums.clear();
                }
                ('Q', 4) => {
                    if let Some(s) = subs.last_mut() {
                        for i in 1..=6 {
                            let t = i as f64 / 6.0;
                            let u = 1.0 - t;
                            s.push((u * u * pos.0 + 2.0 * u * t * nums[0] + t * t * nums[2], u * u * pos.1 + 2.0 * u * t * nums[1] + t * t * nums[3]));
                        }
                    }
                    pos = (nums[2], nums[3]);
                    nums.clear();
                }
                _ => {}
            }
        }
        if ch.is_ascii_alphabetic() {
            cmd = ch;
            nums.clear();
        }
    }
    subs
}

fn atributo<'a>(linea: &'a str, nombre: &str) -> Option<&'a str> {
    linea.split(nombre).nth(1).and_then(|s| s.split('"').next())
}

/// Formas de la marca: lee una vez el SVG incluido.
fn formas_marca() -> &'static Formas {
    static F: std::sync::OnceLock<Formas> = std::sync::OnceLock::new();
    F.get_or_init(|| {
        let svg = include_str!("../recursos/zorro-variante-4.svg");
        svg.lines()
            .filter(|l| l.starts_with("<path"))
            .map(|l| {
                let color = atributo(l, "fill=\"#").and_then(|s| u32::from_str_radix(s, 16).ok()).unwrap_or(0);
                (color, camino(atributo(l, " d=\"").unwrap_or("")))
            })
            .collect()
    })
}

/// Marca de la capa «brasa»: el detalle encendido que lleva cada icono, con su propio color.
const BRASA: f64 = 2.0;

/// Color de esa brasa segun el del icono: ambar sobre el acento o la tinta, crema sobre un relleno, y el mismo color cuando
/// este ya significa algo (en uso, en silencio) o el icono esta apagado.
fn brasa(c: Color) -> Color {
    use crate::tema::*;
    if c == CARBON_FIJO && c != TEXTO() {
        rgb(255, 250, 240)
    } else if c == ACENTO_TXT() || c == SEC() || c == TEXTO() {
        if oscuro() { rgb(255, 190, 84) } else { rgb(214, 104, 10) }
    } else {
        c
    }
}

/// Iconos de Ascua (`recursos/iconos.svg`): capas (opacidad, contornos) en una caja de 20 x 20.
/// El orden del archivo es el numero de icono que usa la interfaz.
fn formas_iconos() -> &'static Vec<Vec<(f64, Vec<Vec<(f64, f64)>>)>> {
    static F: std::sync::OnceLock<Vec<Vec<(f64, Vec<Vec<(f64, f64)>>)>>> = std::sync::OnceLock::new();
    F.get_or_init(|| {
        let mut out: Vec<Vec<(f64, Vec<Vec<(f64, f64)>>)>> = Vec::new();
        for l in include_str!("../recursos/iconos.svg").lines() {
            if l.starts_with("<g ") {
                out.push(Vec::new());
            } else if let (true, Some(icono)) = (l.starts_with("<path"), out.last_mut()) {
                let opacidad = if l.contains("\"brasa\"") { BRASA } else { atributo(l, "fill-opacity=\"").and_then(|s| s.parse().ok()).unwrap_or(1.0) };
                icono.push((opacidad, camino(atributo(l, " d=\"").unwrap_or(""))));
            }
        }
        out
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Las formas y el acabado, calculados pixel a pixel sin atajos: lo rapido tiene que dar exactamente lo mismo.
    #[test]
    fn los_atajos_del_dibujo_no_cambian_ni_un_pixel() {
        let _turno = crate::tema::TURNO.lock().unwrap_or_else(|e| e.into_inner());
        let lenta = |px: f64, py: f64, cx: f64, cy: f64, hw: f64, hh: f64, r: f64| {
            let (qx, qy) = ((px - cx).abs() - (hw - r), (py - cy).abs() - (hh - r));
            qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
        };
        let mut semilla = 7u64;
        let mut azar = |hasta: f64| {
            semilla = semilla.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (semilla >> 33) as f64 / (1u64 << 31) as f64 * hasta
        };
        for escala in [1.0, 1.25, 1.5] {
            let mut l = Lienzo::nuevo(160, 120, escala).expect("lienzo");
            let (w, h, s) = (l.ancho, l.alto, l.s);
            for n in 0..1500 {
                l.limpiar(azar(16_777_215.0) as u32);
                let mut v = l.px().to_vec();
                let (x, y, an, al) = (azar(150.0) - 10.0, azar(110.0) - 10.0, 1.0 + azar(150.0), 1.0 + azar(110.0));
                let (r, c) = (azar(an.min(al) / 2.0), azar(16_777_215.0) as u32);
                let a = if n % 3 == 0 { (1.0, 1.0) } else { (azar(1.0), azar(1.0)) };
                let grosor = if n % 2 == 0 { 0.0 } else { azar(4.0) };
                l.forma(x, y, an, al, r, c, a, grosor, (f64::MIN, f64::MAX));
                let (cx, cy, hw, hh, rr, g) = ((x + an / 2.0) * s, (y + al / 2.0) * s, an * s / 2.0, al * s / 2.0, r * s, grosor * s);
                for yy in ((cy - hh).floor() as i32 - 1).max(0)..((cy + hh).ceil() as i32 + 1).min(h) {
                    let a = a.0 + (a.1 - a.0) * ((yy as f64 + 0.5 - (cy - hh)) / (2.0 * hh).max(1.0)).clamp(0.0, 1.0);
                    for xx in ((cx - hw).floor() as i32 - 1).max(0)..((cx + hw).ceil() as i32 + 1).min(w) {
                        let d = lenta(xx as f64 + 0.5, yy as f64 + 0.5, cx, cy, hw, hh, rr);
                        let t = (0.5 - d).clamp(0.0, 1.0) * if g > 0.0 { (d + g + 0.5).clamp(0.0, 1.0) } else { 1.0 } * a;
                        let p = &mut v[(yy * w + xx) as usize];
                        if t > 0.0 {
                            *p = [16, 8, 0].iter().fold(0, |u, k| {
                                let b = ((*p >> k) & 255) as f64;
                                u << 8 | (b + (((c >> k) & 255) as f64 - b) * t).round() as u32
                            });
                        }
                    }
                }
                assert!(l.px() == &v[..], "forma {n} a escala {escala}: {x} {y} {an} {al} r={r} g={grosor}");
            }
            // La pastilla, a varias fuerzas: por dentro, la mezcla directa de cada canal.
            let v: Vec<u32> = (0..(w * h) as u32).map(|i| i.wrapping_mul(2_654_435_761) & 0xFF_FFFF).collect();
            for (abajo, k) in [(false, 1.0), (true, 1.0), (false, 0.37), (true, 0.0)] {
                l.pastilla(&v, (130.0, 90.0), 28.0, abajo, 0x18_1411, k);
                let (an, al, g) = (w as usize, h as usize, s.round().max(1.0));
                let (mut pw, ph, r) = ((130.0 * s).round() as usize, (90.0 * s).round() as usize, 28.0 * s);
                pw -= (an - pw) % 2;
                let (x0, y0) = ((an - pw) / 2, if abajo { al - ph } else { 0 });
                for (i, p) in l.px().iter().enumerate() {
                    let (x, y) = (i % an, i / an);
                    let bien = if x < x0 || x >= x0 + pw || y < y0 || y >= y0 + ph {
                        0
                    } else {
                        let d = lenta(x as f64 + 0.5, y as f64 + 0.5, an as f64 / 2.0, y0 as f64 + ph as f64 / 2.0, pw as f64 / 2.0, ph as f64 / 2.0, r);
                        let (a, b) = ((0.5 - d).clamp(0.0, 1.0), 0.16 * (d + g + 0.5).clamp(0.0, 1.0));
                        let linea = if crate::tema::oscuro() { 255.0 } else { 0.0 };
                        [16, 8, 0].iter().fold((a * 255.0).round() as u32, |u, q| {
                            let f = ((0x18_1411u32 >> q) & 255) as f64;
                            let c = f + (((v[i] >> q) & 255) as f64 - f) * k;
                            u << 8 | ((c + (linea - c) * b) * a).round() as u32
                        })
                    };
                    assert_eq!(*p, bien, "pastilla a escala {escala}, fuerza {k}, en {x},{y}");
                }
            }
            let antes = l.px().to_vec();
            l.finalizar(16.0);
            let m = (16.0 * s).ceil() as usize + 2;
            for (i, (p, q)) in l.px().iter().zip(&antes).enumerate() {
                let (x, y) = (i % w as usize, i / w as usize);
                if x >= m && y >= m && x < w as usize - m && y < h as usize - m {
                    assert_eq!(*p, 0xFF00_0000 | q);
                }
            }
        }
    }

    #[test]
    fn los_iconos_cargan_dentro_de_su_caja() {
        let ic = formas_iconos();
        assert_eq!(ic.len(), 53);
        for capas in ic {
            assert!(!capas.is_empty());
            for (opacidad, contornos) in capas {
                assert!((*opacidad > 0.0 && *opacidad <= 1.0 || *opacidad == BRASA) && !contornos.is_empty());
                assert!(contornos.iter().all(|c| c.len() > 2 && c.iter().all(|p| (0.0..=20.0).contains(&p.0) && (0.0..=20.0).contains(&p.1))));
            }
        }
    }

    /// Hoja con todos los iconos: `ASCUA_SALIDA=<carpeta> cargo test --release -- --ignored exporta_iconos`
    #[test]
    #[ignore = "genera imagenes para revisar"]
    fn exporta_iconos() {
        use crate::tema::*;
        let ruta = std::env::var("ASCUA_SALIDA").expect("ASCUA_SALIDA");
        for (tema, nombre) in [(crate::config::TEMA_OSCURO, "oscuro"), (crate::config::TEMA_CLARO, "claro")] {
            elegir(tema);
            refrescar();
            let mut l = Lienzo::nuevo(1300, 660, 1.0).unwrap();
            l.limpiar(FONDO());
            for i in 0..formas_iconos().len() {
                let (x, y, k) = (10.0 + (i % 10) as f64 * 129.0, 10.0 + (i / 10) as f64 * 108.0, i as u8);
                l.icono_de(k, x, y, 64.0, ACENTO_TXT());
                l.sello(x + 74.0, y, 36.0, 10.0, Some(ACENTO()));
                l.icono_de(k, x + 81.0, y + 7.0, 22.0, ACENTO_TXT());
                l.icono(k, x + 70.0, y + 44.0, SEC());
                l.realce(x + 95.0, y + 41.0, 26.0, 26.0, 8.0);
                l.icono_de(k, x + 99.5, y + 45.5, 17.0, CARBON_FIJO);
                l.texto(x, y + 72.0, &i.to_string(), F_REG11, SEC(), false);
            }
            let mut b: Vec<u8> = [l.ancho as u32, l.alto as u32].iter().flat_map(|v| v.to_le_bytes()).collect();
            l.copiar(0.0, 0.0, 1300.0, 660.0).iter().for_each(|p| b.extend((p | 0xFF00_0000).to_le_bytes()));
            std::fs::write(format!("{ruta}/iconos-{nombre}.bin"), b).unwrap();
        }
    }

    /// Abrir y cerrar ventanas o cambiar secciones muchas veces no puede ir gastando objetos graficos (tope de Windows: 10.000).
    #[test]
    fn los_lienzos_devuelven_todos_sus_objetos() {
        #[link(name = "user32")]
        extern "system" {
            fn GetGuiResources(proceso: HANDLE, cuales: u32) -> u32;
        }
        let objetos = || unsafe { GetGuiResources(GetCurrentProcess(), 0) } as i64;
        let usar = || {
            let mut l = Lienzo::nuevo(40, 40, 1.0).unwrap();
            for f in [F_REG14, F_SEMI26] {
                l.texto(0.0, 0.0, "Ascua", f, 0, false);
            }
            let mut p = crate::ui::Pintor::nuevo(1.0, crate::ui::Forma::de([true; 6]));
            p.render(&Default::default(), &crate::ui::Vista { hora: "10:00", fecha: "x", activo: "x", cpu_nombre: "x", ..Default::default() });
        };
        usar();
        let antes = objetos();
        (0..200).for_each(|_| usar());
        let crecio = objetos() - antes;
        assert!(crecio < 100, "quedaron {crecio} objetos tras 200 usos"); // otras pruebas dibujan a la vez: margen
    }

    #[test]
    fn los_renglones_caben_y_no_pierden_letras() {
        let mut l = Lienzo::nuevo(40, 40, 1.0).unwrap();
        l.crudo = true;
        for t in ["", "hola", "una frase con varias palabras que no cabe en un renglon", "dos\n\nsaltos\n", &"x".repeat(300), &format!("corta {}", "palabralarga".repeat(9)), "ファイルは正常に保存されましたファイルは正常に保存されました"] {
            let v: Vec<char> = t.chars().collect();
            let r = l.renglones(&v, F_REG14, 150.0);
            assert!(r[0].0 == 0 && r[r.len() - 1].1 == v.len(), "{t}");
            assert!(r.windows(2).all(|p| p[1].0 == p[0].1 || p[1].0 == p[0].1 + 1 && v[p[0].1] == '\n'), "{t}: {r:?}");
            assert!(r.iter().all(|(a, b)| l.medir(v[*a..*b].iter().collect::<String>().trim_end(), F_REG14) <= 150.0), "{t}: {r:?}");
        }
    }

    #[test]
    fn la_franja_es_opaca_y_se_recorta_al_lienzo() {
        let mut l = Lienzo::nuevo(40, 40, 1.0).unwrap();
        l.limpiar(0);
        l.franja(10.0, 14.0, 30.0, 2.0, 0x00FF00);
        l.franja(38.0, 99.0, 39.0, 9.0, 0x0000FF);
        let p = l.copiar(0.0, 0.0, 40.0, 40.0);
        assert_eq!(p.iter().filter(|c| **c == 0xFF00_FF00).count(), 8);
        assert_eq!((p[30 * 40 + 10], p[39 * 40 + 39], p.iter().filter(|c| **c == 0xFF00_00FF).count()), (0xFF00_FF00, 0xFF00_00FF, 2));
    }

    #[test]
    fn la_marca_carga_sus_formas() {
        assert!(formas_marca().iter().all(|f| !f.1.is_empty()));
        assert!(!formas_marca().is_empty());
    }
}
