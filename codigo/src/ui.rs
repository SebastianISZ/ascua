//! Dibujo del panel con GDI sobre una DIB de 32 bits y composicion por pixel (ventana en capas).
//! Diseno: los colores, la letra y los iconos de las demas ventanas de Ascua (ver tema.rs y lienzo.rs).
//! Se dibuja todo opaco sobre el color de fondo y despues se calcula el alfa por pixel:
//! fondo = vidrio translucido, texto y barras = opacos, esquinas y borde = suavizados.

#![allow(non_snake_case)]

use crate::datos::Muestra;
use crate::idioma::{cifra, t};
use crate::win::*;
use std::ffi::c_void;

pub const ANCHO: i32 = 320;
const SECCIONES: usize = 7;
/// Lecturas que caben en la grafica: una por segundo, casi un minuto.
pub const LECTURAS: usize = 57;

/// Lo que muestra el panel, de lo que depende su alto.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Forma {
    /// [cpu, memoria, gpu, disco, red, procesos]
    pub sec: [bool; 6],
    pub discos: usize,
    pub graficas: bool,
    pub bateria: bool,
}

impl Forma {
    #[cfg(test)]
    pub fn de(sec: [bool; 6]) -> Forma {
        Forma { sec, discos: 1, graficas: false, bateria: false }
    }

    /// Por orden de dibujo: cpu, memoria, gpu, disco, red, bateria y procesos.
    fn visible(&self, i: usize) -> bool {
        match i {
            0..=4 => self.sec[i],
            5 => self.bateria,
            _ => self.sec[5],
        }
    }

    fn alto_de(&self, i: usize) -> i32 {
        let g = self.graficas as i32;
        match i {
            0 => 118 + 24 * g,
            3 => 60 + 38 * (self.discos.max(1) as i32 - 1),
            4 => 98 + 32 * g,
            1 | 2 => 60 + 16 * g,
            5 => 60,
            _ => 144,
        }
    }

    pub fn alto(&self) -> i32 {
        let a: i32 = (0..SECCIONES).filter(|i| self.visible(*i)).map(|i| self.alto_de(i)).sum();
        if a > 0 { 88 + a } else { 96 }
    }
}

/// Ultimas lecturas de procesador, memoria, grafica, descarga y subida.
#[derive(Default)]
pub struct Historia([Vec<f32>; 5]);

impl Historia {
    pub fn anotar(&mut self, m: &Muestra) {
        let mem = if m.mem_total > 0 { m.mem_usada as f64 / m.mem_total as f64 * 100.0 } else { 0.0 };
        for (h, v) in self.0.iter_mut().zip([m.cpu_total, mem, m.gpu, m.red_baja, m.red_sube]) {
            if h.len() >= LECTURAS {
                h.remove(0);
            }
            h.push(if v.is_finite() { v.max(0.0) as f32 } else { 0.0 });
        }
    }

    /// Tras una pausa las lecturas viejas no van seguidas de las nuevas: se empieza de cero.
    pub fn olvidar(&mut self) {
        self.0.iter_mut().for_each(Vec::clear);
    }
}
const RADIO: f64 = 18.0;
const ALFA_FONDO: f64 = 205.0;

const fn rgb(r: u32, g: u32, b: u32) -> u32 {
    r | (g << 8) | (b << 16) // COLORREF 0x00BBGGRR
}
fn cr(c: u32) -> u32 {
    (c & 0xFF) << 16 | (c & 0xFF00) | (c >> 16) & 0xFF // 0xRRGGBB de tema a COLORREF 0x00BBGGRR
}
fn BG() -> u32 {
    cr(crate::tema::FONDO())
}
fn BG_RGB() -> u32 {
    crate::tema::FONDO() // 0x00RRGGBB tal como queda en la DIB
}
fn PISTA() -> u32 {
    cr(crate::tema::PISTA())
}
fn TEXTO() -> u32 {
    cr(crate::tema::TEXTO())
}
fn SEC() -> u32 {
    cr(crate::tema::SEC())
}
/// Carga normal: el color de la interfaz, salvo que se confunda con el naranja de aviso.
fn OK() -> u32 {
    let c = crate::tema::ACENTO_TXT();
    cr(if distancia(c, crate::tema::NARANJA) > 70 { c } else { crate::tema::TEXTO() })
}
fn AVISO() -> u32 {
    cr(crate::tema::NARANJA) // 70 % o mas
}
fn CRIT() -> u32 {
    if crate::tema::oscuro() { rgb(248, 113, 113) } else { rgb(185, 28, 28) } // 90 % o mas
}
#[derive(Default)]
pub struct Vista<'a> {
    pub hora: &'a str,
    pub fecha: &'a str,
    pub activo: &'a str,
    pub cpu_nombre: &'a str,
    /// Con ella se dibujan las graficas.
    pub historia: Option<&'a Historia>,
    /// Se esta moviendo: borde naranja.
    pub moviendo: bool,
}

pub struct Pintor {
    dc: HDC,
    bmp: HGDIOBJ,
    bits: *mut u32,
    pub ancho: i32,
    pub alto: i32,
    pub forma: Forma,
    pub s: f64,
    f_hora: HGDIOBJ,
    f_num: HGDIOBJ,
    f_etq: HGDIOBJ,
    f_cuerpo: HGDIOBJ,
    f_valor: HGDIOBJ,
    firma: String,
    /// Iconos de las secciones ya dibujados sobre el fondo, y con que colores: solo se repiten si cambia el tema.
    iconos: Vec<Vec<u32>>,
    con: (u32, u32),
}

/// Lado del icono de cada seccion, y donde empieza el texto que lleva al lado.
const LADO: i32 = 16;
const TX: i32 = 38;
/// cpu, memoria, grafica, disco, red, bateria y procesos, en `recursos/iconos.svg`.
const ICONOS: [u8; SECCIONES] = [5, 6, 7, 8, 9, 22, 10];

/// Pixel interior del panel ya premultiplicado: vidrio translucido donde solo hay fondo y opaco donde hay dibujo. El borde
/// suavizado de una letra es fondo y tinta a la vez: solo es opaca su parte de tinta. Si no, cada letra lleva un halo del
/// color del fondo, muy visible en el tema claro. `tinta`: distancia del fondo al color de texto mas suave.
fn interior(v: u32, fondo: u32, vidrio: u32, pista: u32, tinta: u32) -> u32 {
    if v >> 24 == 255 {
        return v; // barras y graficas: ya dicen que son opacas (GDI, al escribir, deja ese byte a cero)
    }
    let v = v & 0x00FF_FFFF;
    if v == fondo {
        return vidrio;
    }
    let d = distancia(v, fondo);
    if d >= tinta || v == pista {
        return v | 0xFF00_0000;
    }
    // A cada canal se le quita la luz que el vidrio deja pasar en la parte que no es tinta.
    let canal = |i: u32, lleno: u32| {
        let quita = (lleno - ((vidrio >> i) & 255)) * (tinta - d) / tinta;
        ((v >> i) & 255).saturating_sub(quita) << i
    };
    let alfa = 255 - (255 - (vidrio >> 24)) * (tinta - d) / tinta;
    (alfa << 24) | canal(16, (fondo >> 16) & 255) | canal(8, (fondo >> 8) & 255) | canal(0, fondo & 255)
}

/// La mayor diferencia entre los canales de dos colores.
fn distancia(a: u32, b: u32) -> u32 {
    [16, 8, 0].map(|i| ((a >> i) & 255).abs_diff((b >> i) & 255)).into_iter().max().unwrap_or(0)
}

/// Color de fondo con la opacidad del vidrio, premultiplicado.
fn vidrio(fondo: u32) -> u32 {
    let k = ALFA_FONDO / 255.0;
    let m = |d: u32| ((((fondo >> d) & 255) as f64 * k).round() as u32) << d;
    ((ALFA_FONDO as u32) << 24) | m(16) | m(8) | m(0)
}

/// Separa "08:39 p. m." en las cifras (van grandes) y el resto (va pequeno). En formato de 24 horas no sobra nada.
fn partir_hora(h: &str) -> (&str, &str) {
    let (Some(i), Some(f)) = (h.find(|c: char| c.is_ascii_digit()), h.rfind(|c: char| c.is_ascii_digit())) else { return (h, "") };
    let (antes, despues) = (h[..i].trim(), h[f + 1..].trim());
    (&h[i..=f], if despues.is_empty() { antes } else { despues })
}

#[cfg(test)]
thread_local! {
    static CAJAS_PANEL: std::cell::RefCell<Vec<(i32, i32, i32, i32, String)>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_interior_es_vidrio_u_opaco() {
        let g = vidrio(0xFFF4E4);
        assert_eq!(g, 0xCDCD_C4B7);
        assert_eq!(interior(0x00FF_F4E4, 0xFFF4E4, g, 0xECE0CD, 161), g);
        assert_eq!(interior(0x001D_1814, 0xFFF4E4, g, 0xECE0CD, 161), 0xFF1D_1814);
    }

    fn muestra() -> Muestra {
        let gb = 1u64 << 30;
        let [n1, n2] = if crate::idioma::actual() == crate::idioma::EN { ["browser", "music"] } else { ["navegador", "musica"] };
        Muestra {
            cpu_total: 23.0,
            hilos: vec![42.0, 18.0, 35.0, 9.0, 61.0, 22.0, 14.0, 30.0, 8.0, 27.0, 12.0, 19.0],
            mem_usada: gb * 98 / 10,
            mem_total: 16 * gb,
            discos: vec![
                crate::datos::Disco { letra: 'C', usado: 214 * gb, total: 476 * gb, temp: 38.0, vida: Some(97) },
                crate::datos::Disco { letra: 'D', usado: 812 * gb, total: 931 * gb, ..Default::default() },
            ],
            bateria: Some(crate::datos::Bateria { pct: 68, enchufada: false, minutos: Some(160) }),
            red_baja: 5.4e6,
            red_sube: 0.7e6,
            gpu: 37.0,
            gpu_temp: 54.0,
            procesos: [(n1, 6.2), (n2, 2.1), ("editor", 1.4), ("explorer", 0.6), ("ascua", 0.1)].map(|(n, p)| (n.to_string(), p)).to_vec(),
            cpu_mhz: 3900.0,
            cpu_w: 28.4,
            cpu_temp: 52.0,
            cpu_rpm: 1180.0,
            ..Default::default()
        }
    }

    const TODO: Forma = Forma { sec: [true; 6], discos: 2, graficas: true, bateria: true };

    /// Un minuto de lecturas con subidas y bajadas.
    fn historia() -> Historia {
        let mut h = Historia::default();
        for i in 0..80 {
            let o = |k: f64, medio: f64, amplio: f64| (medio + amplio * (i as f64 / k).sin() + amplio * 0.4 * (i as f64 * 1.7).sin()).max(0.0);
            h.anotar(&Muestra { cpu_total: o(4.0, 30.0, 22.0), mem_usada: o(9.0, 58.0, 5.0) as u64, mem_total: 100, gpu: o(3.0, 40.0, 26.0), red_baja: o(5.0, 5.0e6, 4.0e6), red_sube: o(6.0, 6.0e5, 5.0e5), ..Default::default() });
        }
        h
    }

    #[test]
    fn el_alto_sigue_a_lo_que_se_ve() {
        let nada = Forma::de([false; 6]);
        assert_eq!((nada.alto(), Forma::de([true; 6]).alto()), (96, 88 + 118 + 60 + 60 + 60 + 98 + 144));
        assert_eq!(Forma { discos: 3, ..Forma::de([true; 6]) }.alto(), Forma::de([true; 6]).alto() + 76);
        assert_eq!((TODO.alto(), Forma { bateria: true, ..nada }.alto()), (814, 148));
        assert_eq!(Forma { discos: 0, ..Forma::de([true; 6]) }.alto(), Forma::de([true; 6]).alto());
    }

    #[test]
    fn la_historia_guarda_un_minuto_y_nada_raro() {
        let mut h = historia();
        assert!(h.0.iter().all(|s| s.len() == LECTURAS));
        h.anotar(&Muestra { cpu_total: f64::NAN, gpu: -3.0, ..Default::default() });
        assert_eq!([0, 1, 2].map(|k| h.0[k][LECTURAS - 1]), [0.0; 3]);
        h.olvidar();
        assert!(h.0.iter().all(|s| s.is_empty()));
    }

    /// Con todo a la vista, ningun texto pisa a otro ni se sale.
    #[test]
    fn nada_se_pisa_en_el_panel() {
        for idioma in crate::idioma::ES..=crate::idioma::PT {
            crate::idioma::elegir(idioma);
            for graficas in [false, true] {
                CAJAS_PANEL.take();
                let mut m = muestra();
                m.discos[0].usado = 9_876 << 30;
                m.discos[0].total = 14_902 << 30;
                let h = historia();
                let v = Vista { hora: "08:39 p. m.", fecha: "22/12/2026", activo: &t("activo {d} d {h} h").replace("{d}", "128").replace("{h}", "23"), cpu_nombre: "Ryzen 5 5600GT", historia: Some(&h), moviendo: false };
                Pintor::nuevo(1.0, Forma { graficas, ..TODO }).render(&m, &v);
                let c = CAJAS_PANEL.take();
                assert!(c.len() > 20);
                for (i, a) in c.iter().enumerate() {
                    assert!(a.0 >= 16 && a.2 <= 304 && a.3 <= TODO.alto(), "se sale: {}", a.4);
                    for b in &c[i + 1..] {
                        assert!(a.2 <= b.0 || b.2 <= a.0 || a.3 - 3 <= b.1 || b.3 - 3 <= a.1, "{} pisa a {}", a.4, b.4);
                    }
                }
            }
        }
    }

    #[test]
    fn el_panel_esta_en_los_tres_idiomas() {
        let mut mal = std::collections::BTreeSet::new();
        for idioma in crate::idioma::ES..=crate::idioma::PT {
            crate::idioma::elegir(idioma);
            crate::idioma::VISTOS.take();
            let v = Vista { hora: "20:39", fecha: "22/12/2026", activo: &t("activo {d} d {h} h").replace("{d}", "0").replace("{h}", "5"), cpu_nombre: "Ryzen 5", ..Default::default() };
            Pintor::nuevo(1.0, TODO).render(&muestra(), &v);
            let vistos = crate::idioma::VISTOS.take();
            // Cada texto pasa por la tabla al dibujarse: tiene que haberse pedido y, fuera del espanol, tener otro.
            for f in ["Memoria", "Descarga", "Subida", "Batería", "Disco"] {
                if !vistos.contains(f) || idioma == crate::idioma::EN && t(f) == f {
                    mal.insert(format!("{idioma}: {f}"));
                }
            }
        }
        assert!(mal.is_empty(), "{mal:#?}");
    }

    /// El panel con datos inventados, en crudo con transparencia (4 bytes por pixel).
    /// `ASCUA_SALIDA=<carpeta> cargo test --release -- --ignored exporta_mirador`
    #[test]
    #[ignore]
    fn exporta_mirador() {
        let Ok(ruta) = std::env::var("ASCUA_SALIDA") else { return };
        crate::idioma::de_entorno();
        let m = muestra();
        let (hora, fecha) = match crate::idioma::actual() {
            crate::idioma::EN => ("8:39 PM", "12/22/2026"),
            crate::idioma::PT => ("20:39", "22/12/2026"),
            _ => ("8:39 p. m.", "22/12/2026"),
        };
        let activo = t("activo {d} d {h} h").replace("{d}", "0").replace("{h}", "5");
        for (tema, nombre) in [(crate::config::TEMA_OSCURO, "oscuro"), (crate::config::TEMA_CLARO, "claro")] {
            crate::tema::elegir(tema);
            crate::tema::refrescar();
            let h = historia();
            let mut p = Pintor::nuevo(1.0, TODO);
            assert!(p.render(&m, &Vista { hora, fecha, activo: &activo, cpu_nombre: "Ryzen 5", historia: Some(&h), moviendo: false }));
            let px = unsafe { std::slice::from_raw_parts(p.bits, (p.ancho * p.alto) as usize) };
            let b: Vec<u8> = [p.ancho as u32, p.alto as u32].iter().chain(px).flat_map(|v| v.to_le_bytes()).collect();
            std::fs::write(format!("{ruta}/panel-{nombre}.bin"), b).unwrap();
        }
    }

    /// Un pixel a medias entre fondo y tinta debe verse igual que esa mitad de tinta puesta sobre el vidrio.
    #[test]
    fn las_letras_no_llevan_halo() {
        for (fondo, sec, pista) in [(0xFFF4E4, 0x5E5144, 0xECE0CD), (0x181411, 0xCDBFAC, 0x3A322B)] {
            let (cristal, tinta) = (vidrio(fondo), distancia(sec, fondo));
            let de = |v| interior(v, fondo, cristal, pista, tinta);
            assert_eq!((de(fondo), de(sec), de(pista)), (cristal, 0xFF00_0000 | sec, 0xFF00_0000 | pista));
            let mitad = [16, 8, 0].map(|i| ((((fondo >> i) & 255) + ((sec >> i) & 255)) / 2) << i).into_iter().sum::<u32>();
            let v = de(mitad);
            for i in [24, 16, 8, 0] {
                let ideal = (((cristal >> i) & 255) + (((0xFF00_0000u32 | sec) >> i) & 255)) / 2;
                assert!(((v >> i) & 255).abs_diff(ideal) <= 3, "{fondo:06X} {i}: {:X} {ideal:X}", (v >> i) & 255);
            }
            // Premultiplicado valido: ningun canal pasa del alfa.
            for k in 0..=255u32 {
                let v = de([16, 8, 0].map(|i| ((((fondo >> i) & 255) * (255 - k) + ((sec >> i) & 255) * k) / 255) << i).into_iter().sum());
                assert!([16, 8, 0].iter().all(|i| (v >> i) & 255 <= v >> 24), "{k}: {v:08X}");
            }
        }
    }

    #[test]
    fn separa_las_cifras_del_periodo() {
        assert_eq!(partir_hora("08:39 p. m."), ("08:39", "p. m."));
        assert_eq!(partir_hora("20:39"), ("20:39", ""));
        assert_eq!(partir_hora("PM 8:39"), ("8:39", "PM"));
        assert_eq!(partir_hora(""), ("", ""));
    }
}

fn umbral(p: f64) -> u32 {
    if p >= 90.0 {
        CRIT()
    } else if p >= 70.0 {
        AVISO()
    } else {
        OK()
    }
}

impl Pintor {
    pub fn nuevo(escala: f64, forma: Forma) -> Pintor {
        unsafe {
            let ancho = (ANCHO as f64 * escala).round() as i32;
            let alto = (forma.alto() as f64 * escala).round() as i32;
            let dc = CreateCompatibleDC(std::ptr::null_mut());
            let mut info = BITMAPINFO::default();
            info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = ancho;
            info.bmiHeader.biHeight = -alto; // de arriba hacia abajo
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            let mut bits: *mut c_void = std::ptr::null_mut();
            let bmp = CreateDIBSection(dc, &info, 0, &mut bits, std::ptr::null_mut(), 0);
            if bmp.is_null() || bits.is_null() {
                std::process::exit(4);
            }
            SelectObject(dc, bmp);
            SetBkMode(dc, TRANSPARENT);
            let fuente = |px: f64, peso: i32| -> HGDIOBJ {
                let cara = w(if px >= 16.0 { "Segoe UI Variable Display" } else { "Segoe UI Variable Text" });
                // calidad 4 = ANTIALIASED_QUALITY (escala de grises, sin ClearType: el alfa por pixel lo exige)
                CreateFontW(-((px * escala).round() as i32), 0, 0, 0, peso, 0, 0, 0, 1, 4, 0, 4, 1, cara.as_ptr())
            };
            Pintor {
                dc,
                bmp,
                bits: bits as *mut u32,
                ancho,
                alto,
                forma,
                s: escala,
                f_hora: fuente(38.0, 600),
                f_num: fuente(30.0, 600),
                f_etq: fuente(12.0, 400),
                f_cuerpo: fuente(12.0, 400),
                f_valor: fuente(14.0, 600),
                firma: String::new(),
                iconos: Vec::new(),
                con: (0, 0),
            }
        }
    }

    /// Fuerza el redibujado completo en el siguiente tic (cambio de tema).
    pub fn invalidar(&mut self) {
        self.firma.clear();
    }

    pub fn dc(&self) -> HDC {
        self.dc
    }

    fn sc(&self, v: i32) -> i32 {
        (v as f64 * self.s).round() as i32
    }

    unsafe fn rect(&self, x: i32, y: i32, ancho: i32, alto: i32, c: u32) {
        let r = RECT { left: self.sc(x), top: self.sc(y), right: self.sc(x + ancho), bottom: self.sc(y + alto) };
        SetDCBrushColor(self.dc, c);
        FillRect(self.dc, &r, GetStockObject(DC_BRUSH));
    }

    unsafe fn texto(&self, x: i32, y: i32, t: &str, f: HGDIOBJ, c: u32, derecha: bool) {
        SelectObject(self.dc, f);
        SetTextColor(self.dc, c);
        SetTextAlign(self.dc, if derecha { TA_RIGHT } else { TA_LEFT });
        let v = w(crate::idioma::t(t));
        #[cfg(test)]
        CAJAS_PANEL.with(|c| {
            let (an, mut tam) = (self.ancho_de(t, f), SIZE { cx: 0, cy: 0 });
            GetTextExtentPoint32W(self.dc, v.as_ptr(), 1, &mut tam);
            let x0 = if derecha { x - an } else { x };
            c.borrow_mut().push((x0, y, x0 + an, y + (tam.cy as f64 / self.s) as i32, t.to_string()));
        });
        TextOutW(self.dc, self.sc(x), self.sc(y), v.as_ptr(), (v.len() - 1) as i32);
    }

    /// Ancho de un texto en las mismas unidades que usan las posiciones (sin escala de pantalla).
    unsafe fn ancho_de(&self, t: &str, f: HGDIOBJ) -> i32 {
        SelectObject(self.dc, f);
        let v = w(crate::idioma::t(t));
        let mut tam = SIZE { cx: 0, cy: 0 };
        GetTextExtentPoint32W(self.dc, v.as_ptr(), (v.len() - 1) as i32, &mut tam);
        (tam.cx as f64 / self.s).ceil() as i32
    }

    /// Rectangulo redondeado y suavizado, en pixeles de verdad: `color(x, y)` da el color y cuanto tapa en cada punto.
    unsafe fn pieza(&self, (x, y, an, al): (f64, f64, f64, f64), r: f64, color: impl Fn(f64, f64) -> (u32, f64)) {
        GdiFlush(); // lo que GDI tenga pendiente va antes
        let (x, y, an, al, r) = (x * self.s, y * self.s, an * self.s, al * self.s, (r * self.s).min(an * self.s / 2.0).min(al * self.s / 2.0));
        let px = std::slice::from_raw_parts_mut(self.bits, (self.ancho * self.alto) as usize);
        for yy in y.floor().max(0.0) as usize..(y + al).ceil().clamp(0.0, self.alto as f64) as usize {
            for xx in x.floor().max(0.0) as usize..(x + an).ceil().clamp(0.0, self.ancho as f64) as usize {
                let (cx, cy) = (xx as f64 + 0.5, yy as f64 + 0.5);
                let (qx, qy) = ((cx - x - an / 2.0).abs() - (an / 2.0 - r), (cy - y - al / 2.0).abs() - (al / 2.0 - r));
                let k = (0.5 - (qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r)).clamp(0.0, 1.0);
                let (c, a) = color(cx / self.s, cy / self.s);
                if k * a > 0.0 {
                    let p = &mut px[yy * self.ancho as usize + xx];
                    let lleno = if k >= 1.0 && a >= 1.0 { 0xFF00_0000 } else { *p & 0xFF00_0000 };
                    *p = crate::lienzo::mezcla(*p & 0xFF_FFFF, c, k * a) & 0xFF_FFFF | lleno;
                }
            }
        }
    }

    unsafe fn pista(&self, x: f64, y: f64, an: f64, al: f64, r: f64) {
        let c = crate::tema::PISTA();
        self.pieza((x, y, an, al), r, |_, _| (c, 1.0));
    }

    /// Barra de 288 x 6 con las puntas redondas. `c`: su color, que se aclara hacia la punta.
    unsafe fn barra(&self, y: i32, pct: f64, c: u32) {
        self.pista(16.0, y as f64, 288.0, 6.0, 3.0);
        let an = 288.0 * pct.clamp(0.0, 100.0) / 100.0;
        if an > 0.0 {
            let c = cr(c);
            self.pieza((16.0, y as f64, an.max(6.0), 6.0), 3.0, |x, _| (crate::lienzo::mezcla(c, 0xFF_FFFF, 0.28 * (x - 16.0) / an.max(6.0)), 1.0));
        }
    }

    unsafe fn hilo(&self, x: i32, y: i32, ancho: i32, pct: f64) {
        self.pista(x as f64, y as f64, ancho as f64, 28.0, 4.0);
        let p = pct.clamp(0.0, 100.0);
        let al = 28.0 * p / 100.0;
        if al > 0.0 {
            let c = cr(umbral(p));
            // La misma forma que la pista, cortada a la altura exacta de la lectura.
            self.pieza((x as f64, y as f64, ancho as f64, 28.0), 4.0, |_, cy| {
                let dentro = ((cy - (y as f64 + 28.0 - al)) * self.s + 0.5).clamp(0.0, 1.0);
                (crate::lienzo::mezcla(c, 0xFF_FFFF, 0.26 * (1.0 - (cy - y as f64) / 28.0)), dentro)
            });
        }
    }

    /// Grafica de 288 x 22: la linea pasa por cada lectura, la ultima pegada a la derecha, con el area de debajo tenida.
    /// `tope`: el valor que llena el alto.
    unsafe fn grafica(&self, y: i32, h: &[f32], tope: f64, avisa: bool) {
        let y = y as f64;
        self.pista(16.0, y, 288.0, 22.0, 5.0);
        let paso = 288.0 / (LECTURAS - 1) as f64;
        let altura = |i: usize| (h[h.len() - 1 - i] as f64 / tope.max(1.0)).clamp(0.0, 1.0);
        let n = h.len().min(LECTURAS);
        if n < 2 {
            return;
        }
        let colores = [0.0, 70.0, 90.0].map(|p| cr(if avisa { umbral(p) } else { OK() }));
        self.pieza((16.0, y, 288.0, 22.0), 5.0, |cx, cy| {
            let k = (304.0 - cx) / paso; // lecturas hacia atras
            let i = k as usize;
            if i + 1 >= n {
                return (0, 0.0);
            }
            let (a, b) = (altura(i), altura(i + 1));
            let v = a + (b - a) * k.fract();
            let linea = y + 20.5 - 19.0 * v; // con la mitad del trazo de margen arriba y abajo
            // Distancia al trazo y no solo en vertical: si no, las subidas bruscas se verian mas finas.
            let inclina = (1.0 + ((b - a) * 19.0 / paso).powi(2)).sqrt();
            let trazo = ((0.8 - (cy - linea).abs() / inclina) * self.s + 0.5).clamp(0.0, 1.0);
            let area = if cy > linea { 0.40 - 0.28 * (cy - y) / 22.0 } else { 0.0 };
            (colores[if v >= 0.9 { 2 } else if v >= 0.7 { 1 } else { 0 }], trazo.max(area))
        });
    }

    /// Dibuja el icono de una seccion. Se guardan hechos: solo se calculan al empezar y al cambiar de tema.
    unsafe fn icono(&mut self, i: usize, y: i32) {
        let con = (crate::tema::FONDO(), crate::tema::ACENTO_TXT());
        if self.iconos.is_empty() || self.con != con {
            let Some(mut l) = crate::lienzo::Lienzo::nuevo(LADO + 2, LADO + 2, self.s) else { return };
            self.iconos = ICONOS.iter().map(|k| {
                l.limpiar(con.0);
                l.icono_de(*k, 1.0, 1.0, LADO as f64, con.1);
                l.copiar(0.0, 0.0, LADO as f64 + 2.0, LADO as f64 + 2.0)
            }).collect();
            self.con = con;
        }
        GdiFlush();
        let lado = self.iconos[i].len().isqrt();
        let (x, y) = (self.sc(15) as usize, self.sc(y - 1).max(0) as usize);
        let px = std::slice::from_raw_parts_mut(self.bits, (self.ancho * self.alto) as usize);
        for (f, fila) in self.iconos[i].chunks_exact(lado.max(1)).enumerate().take((self.alto as usize).saturating_sub(y)) {
            let a = (y + f) * self.ancho as usize + x;
            px[a..a + lado].iter_mut().zip(fila).for_each(|(p, v)| *p = v & 0xFF_FFFF);
        }
    }

    unsafe fn separador(&self, y: i32) {
        self.rect(16, y, 288, 1, PISTA());
    }

    unsafe fn titulo(&self, y: i32, etiqueta: &str, valor: &str) {
        self.texto(TX, y - 1, t(etiqueta), self.f_etq, SEC(), false);
        self.texto(304, y - 3, valor, self.f_valor, TEXTO(), true);
    }

    unsafe fn bloque(&self, y: i32, etiqueta: &str, valor: &str, pct: f64) {
        self.titulo(y, etiqueta, valor);
        self.barra(y + 22, pct, umbral(pct));
    }

    /// Bloque con la grafica del ultimo minuto o, sin ella, con su barra. `k`: que serie de la historia.
    unsafe fn medidor(&self, y: i32, etiqueta: &str, valor: &str, pct: f64, h: Option<&Historia>, k: usize) {
        match h {
            Some(h) => {
                self.titulo(y, etiqueta, valor);
                // La red no tiene maximo: la grafica se ajusta a lo mas alto que muestra, desde 1 MB/s.
                let tope = if k < 3 { 100.0 } else { h.0[k].iter().fold(1_048_576.0, |a, v| f64::max(a, *v as f64)) };
                self.grafica(y + 22, &h.0[k], tope, k < 3);
            }
            None => self.bloque(y, etiqueta, valor, pct),
        }
    }

    /// Dibuja el panel. Devuelve false si nada visible cambio (se omite el redibujado y la presentacion).
    pub fn render(&mut self, m: &Muestra, v: &Vista) -> bool {
        let gb = 1024.0 * 1024.0 * 1024.0;
        let mem_pct = if m.mem_total > 0 { m.mem_usada as f64 / m.mem_total as f64 * 100.0 } else { 0.0 };
        let cpu_txt = cifra(format!("{:.0} %", m.cpu_total.clamp(0.0, 100.0)));
        let mem_txt = cifra(format!("{:.1} / {:.1} GB", m.mem_usada as f64 / gb, m.mem_total as f64 / gb));
        let gpu_txt = cifra(format!("{:.0} %", m.gpu));
        let gpu_etq = if m.gpu_temp > 0.0 { format!("GPU   {:.0} °C", m.gpu_temp) } else { "GPU".to_string() };
        // Solo se escriben los datos que existen: temperatura y ventilador aparecen cuando los sensores de la placa estan activos.
        let mut partes: Vec<String> = Vec::new();
        if m.cpu_temp > 0.0 {
            partes.push(format!("{:.0} °C{}", m.cpu_temp, if m.cpu_temp_media { format!(" {}", t("núcleos")) } else { String::new() }));
        }
        if m.cpu_mhz > 0.0 {
            partes.push(cifra(format!("{:.1} GHz", m.cpu_mhz / 1000.0)));
        }
        if m.cpu_w > 0.0 {
            partes.push(cifra(format!("{:.1} W", m.cpu_w)));
        }
        if m.cpu_rpm > 0.0 {
            partes.push(format!("{:.0} RPM", m.cpu_rpm));
        }
        let cpu_extra = partes.join("   ");
        let discos: Vec<(String, String, f64)> = m
            .discos
            .iter()
            .take(self.forma.discos)
            .map(|d| {
                let mut e = format!("{} {}:", t("Disco"), d.letra);
                if d.temp > 0.0 {
                    e += &format!("  {:.0} °C", d.temp);
                }
                if let Some(v) = d.vida.filter(|_| d.temp > 0.0) {
                    e += &format!("  {} {v}%", t("vida"));
                }
                (e, format!("{:.0} / {:.0} GB", d.usado as f64 / gb, d.total as f64 / gb), d.lleno())
            })
            .collect();
        let bateria = m.bateria.filter(|_| self.forma.bateria).map(|b| {
            let resto = match b.minutos {
                _ if b.enchufada => format!("   {}", t("enchufada")),
                Some(n) => format!("   {} h {} min", n / 60, n % 60),
                None => String::new(),
            };
            (t("Batería").to_string() + &resto, cifra(format!("{} %", b.pct)), b.pct)
        });
        let historia = v.historia.filter(|_| self.forma.graficas);
        let maxred = 12_500_000.0; // 100 Mbit/s como fondo de escala, igual que la skin
        let baja_txt = cifra(format!("{:.1} MB/s", m.red_baja / 1048576.0));
        let sube_txt = cifra(format!("{:.1} MB/s", m.red_sube / 1048576.0));
        let baja_pct = (m.red_baja / maxred * 100.0).clamp(0.0, 100.0);
        let sube_pct = (m.red_sube / maxred * 100.0).clamp(0.0, 100.0);

        let mut firma = format!(
            "{}|{}|{}|{}|{}|{}|{}|{:?}|{}|{}|{}|{}|{:?}|{}|{}|{}|{}|{}|{}|{}|",
            v.hora,
            v.fecha,
            v.activo,
            v.cpu_nombre,
            cpu_txt,
            mem_txt,
            gpu_txt,
            discos,
            baja_txt,
            sube_txt,
            mem_pct.round(),
            m.gpu.round(),
            bateria,
            baja_pct.round(),
            sube_pct.round(),
            m.hilos.len(),
            m.procesos.len(),
            cpu_extra,
            gpu_etq,
            v.moviendo
        );
        for h in &m.hilos {
            firma.push_str(&format!("{:.0},", h));
        }
        for (n, p) in &m.procesos {
            firma.push_str(&format!("{n}:{p:.1},"));
        }
        if let Some(h) = historia {
            firma.push_str(&format!("{:.0?}", h.0));
        }
        firma.insert_str(0, if crate::tema::oscuro() { "o|" } else { "c|" });
        if firma == self.firma {
            return false;
        }
        self.firma = firma;

        unsafe {
            self.rect(0, 0, ANCHO, self.forma.alto(), BG());
            // Cabecera
            let (cifras, sufijo) = partir_hora(v.hora);
            self.texto(16, 8, cifras, self.f_hora, TEXTO(), false);
            if !sufijo.is_empty() {
                let x = 16 + self.ancho_de(cifras, self.f_hora) + 8;
                self.texto(x, 33, sufijo, self.f_cuerpo, SEC(), false);
            }
            self.texto(16, 64, v.fecha, self.f_cuerpo, SEC(), false);
            self.texto(304, 64, v.activo, self.f_cuerpo, SEC(), true);
            let mut y = 88; // linea separadora previa a la seccion en curso
            let ultima = (0..SECCIONES).rev().find(|i| self.forma.visible(*i));
            if ultima.is_some() {
                self.separador(y);
            }
            for i in 0..SECCIONES {
                if !self.forma.visible(i) {
                    continue;
                }
                self.icono(i, y + if i == 0 { 16 } else { 14 });
                match i {
                    0 => {
                        self.texto(TX, y + 17, &format!("CPU  {}", v.cpu_nombre), self.f_etq, SEC(), false);
                        self.texto(304, y + 5, &cpu_txt, self.f_num, TEXTO(), true);
                        // Todos los hilos: hasta 12, barras de 20 px; con mas, se estrechan para caber en los 288 px.
                        let n = m.hilos.len().clamp(1, 96) as i32;
                        let ancho = if n <= 12 { 20 } else { (288 / n - 2).max(2) };
                        let paso = (288 - ancho) as f64 / (n.max(2) - 1) as f64;
                        for (k, p) in m.hilos.iter().take(n as usize).enumerate() {
                            self.hilo(16 + (k as f64 * paso).round() as i32, y + 54, ancho, *p);
                        }
                        if let Some(h) = historia {
                            self.grafica(y + 90, &h.0[0], 100.0, true);
                        }
                        if !cpu_extra.is_empty() {
                            self.texto(16, y + if historia.is_some() { 116 } else { 82 }, &cpu_extra, self.f_cuerpo, SEC(), false);
                        }
                    }
                    1 => self.medidor(y + 16, "Memoria", &mem_txt, mem_pct, historia, 1),
                    2 => self.medidor(y + 16, &gpu_etq, &gpu_txt, m.gpu, historia, 2),
                    3 => {
                        for (k, (e, v, p)) in discos.iter().enumerate() {
                            if k > 0 {
                                self.icono(3, y + 14 + 38 * k as i32);
                            }
                            self.bloque(y + 16 + 38 * k as i32, e, v, *p);
                        }
                    }
                    4 => {
                        self.medidor(y + 16, "Descarga", &baja_txt, baja_pct, historia, 3);
                        self.medidor(y + if historia.is_some() { 70 } else { 54 }, "Subida", &sube_txt, sube_pct, historia, 4);
                    }
                    5 => {
                        if let Some((e, v, p)) = &bateria {
                            self.titulo(y + 16, e, v);
                            // Al reves que lo demas: lo que preocupa es que quede poca.
                            self.barra(y + 38, *p as f64, if *p <= 10 { CRIT() } else if *p <= 20 { AVISO() } else { OK() });
                        }
                    }
                    _ => {
                        self.texto(TX, y + 15, "Procesos por CPU", self.f_etq, SEC(), false);
                        for (k, (nombre, p)) in m.procesos.iter().take(5).enumerate() {
                            let yy = y + 38 + 18 * k as i32;
                            let corto: String = nombre.chars().take(24).collect();
                            self.texto(16, yy, &corto, self.f_cuerpo, TEXTO(), false);
                            self.texto(304, yy, &cifra(format!("{:.1} %", p)), self.f_valor, TEXTO(), true);
                        }
                    }
                }
                y += self.forma.alto_de(i);
                if Some(i) != ultima {
                    self.separador(y);
                }
            }
            self.finalizar(v.moviendo);
        }
        true
    }

    /// Convierte lo dibujado en pixeles premultiplicados con alfa por pixel.
    unsafe fn finalizar(&mut self, moviendo: bool) {
        let w = self.ancho as usize;
        let h = self.alto as usize;
        let px = std::slice::from_raw_parts_mut(self.bits, w * h);
        let r = RADIO * self.s;
        let (fw, fh) = (w as f64, h as f64);
        let margen = r.ceil() as usize + 4;
        let grueso = if moviendo { 3.0 * self.s } else { 1.0 };
        let naranja = [16, 8, 0].map(|d| ((crate::tema::NARANJA >> d) & 255) as f64);
        // Fuera del bucle: con tinte, el color de fondo se calcula en HSL y aqui hay unos 200.000 pixeles.
        let (fondo, oscuro) = (BG_RGB(), crate::tema::oscuro());
        // Solo el borde necesita la cuenta por pixel; el interior (casi todo) son dos casos.
        let (cristal, pista) = (vidrio(fondo), crate::tema::PISTA());
        let tinta = distancia(crate::tema::SEC(), fondo).max(1);
        for y in 0..h {
            let centro = y >= margen && y < h - margen;
            if centro {
                for p in &mut px[y * w + margen..(y + 1) * w - margen] {
                    *p = interior(*p, fondo, cristal, pista, tinta);
                }
            }
            for x in 0..w {
                if centro && x >= margen && x < w - margen {
                    continue;
                }
                let p = &mut px[y * w + x];
                let v = *p & 0x00FF_FFFF;
                let mut a = if v == fondo { ALFA_FONDO } else { 255.0 };
                let (mut rr, mut gg, mut bb) = (((v >> 16) & 255) as f64, ((v >> 8) & 255) as f64, (v & 255) as f64);
                {
                    // Distancia con signo a un rectangulo redondeado: esquinas suaves y borde de 1 px.
                    let qx = ((x as f64 + 0.5) - fw / 2.0).abs() - (fw / 2.0 - r);
                    let qy = ((y as f64 + 0.5) - fh / 2.0).abs() - (fh / 2.0 - r);
                    let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r;
                    let cobertura = (0.5 - d).clamp(0.0, 1.0);
                    let borde = cobertura * (1.0 - (0.5 - (d + grueso)).clamp(0.0, 1.0));
                    let t = if moviendo { borde } else { 0.16 * borde };
                    if moviendo {
                        for (c, n) in [&mut rr, &mut gg, &mut bb].into_iter().zip(naranja) {
                            *c += (n - *c) * t;
                        }
                    } else if oscuro {
                        rr += (255.0 - rr) * t;
                        gg += (255.0 - gg) * t;
                        bb += (255.0 - bb) * t;
                    } else {
                        rr -= rr * t;
                        gg -= gg * t;
                        bb -= bb * t;
                    }
                    a += (255.0 - a) * t;
                    a *= cobertura;
                }
                let k = a / 255.0;
                *p = ((a.round() as u32) << 24)
                    | (((rr * k).round() as u32) << 16)
                    | (((gg * k).round() as u32) << 8)
                    | ((bb * k).round() as u32);
            }
        }
    }
}

impl Drop for Pintor {
    fn drop(&mut self) {
        unsafe {
            DeleteDC(self.dc); // primero: mientras exista, retiene la fuente y el mapa de bits elegidos
            for f in [self.bmp, self.f_hora, self.f_num, self.f_etq, self.f_cuerpo, self.f_valor] {
                DeleteObject(f);
            }
        }
    }
}

/// Nombre del procesador desde CPUID (sin llamadas al sistema): "Ryzen 5 5600GT".
pub fn nombre_cpu() -> String {
    #[cfg(target_arch = "x86_64")]
    {
        use std::arch::x86_64::__cpuid;
        let mut b: Vec<u8> = Vec::with_capacity(48);
        for hoja in 0x8000_0002u32..=0x8000_0004 {
            let r = __cpuid(hoja);
            for reg in [r.eax, r.ebx, r.ecx, r.edx] {
                b.extend_from_slice(&reg.to_le_bytes());
            }
        }
        let mut s = String::from_utf8_lossy(&b).trim_matches(char::from(0)).trim().to_string();
        s = s.replace("(R)", "").replace("(TM)", "");
        if let Some(i) = s.find("-Core") {
            if let Some(j) = s[..i].rfind(' ') {
                s.truncate(j);
            }
        }
        if let Some(i) = s.to_lowercase().find(" with ") {
            s.truncate(i); // "... con Radeon Graphics": el nombre largo no cabe en el panel
        }
        let s = s.trim().trim_start_matches("AMD ").trim().to_string();
        if !s.is_empty() {
            return s;
        }
    }
    "Procesador".to_string()
}
