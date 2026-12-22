//! Dibujo del panel con GDI sobre una DIB de 32 bits y composicion por pixel (ventana en capas).
//! Diseno: tema claro de Ascua (crema, naranja y carbon; ver tema.rs), Cascadia Mono.
//! Se dibuja todo opaco sobre el color de fondo y despues se calcula el alfa por pixel:
//! fondo = vidrio translucido, texto y barras = opacos, esquinas y borde = suavizados.

#![allow(non_snake_case)]

use crate::datos::Muestra;
use crate::idioma::{cifra, t};
use crate::win::*;
use std::ffi::c_void;

pub const ANCHO: i32 = 320;
/// Alto de cada seccion, en el orden de `alto_panel`.
const ALTOS: [i32; 6] = [118, 60, 60, 60, 98, 144];

/// Alto del panel segun las secciones visibles: [cpu, memoria, gpu, disco, red, procesos].
pub fn alto_panel(sec: &[bool; 6]) -> i32 {
    let mut a = 88;
    let mut alguna = false;
    for i in 0..6 {
        if sec[i] {
            a += ALTOS[i];
            alguna = true;
        }
    }
    if alguna {
        a
    } else {
        96
    }
}
const RADIO: f64 = 12.0;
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
fn OK() -> u32 {
    if crate::tema::oscuro() { cr(crate::tema::TEXTO()) } else { rgb(43, 37, 32) } // carga normal
}
fn AVISO() -> u32 {
    cr(crate::tema::NARANJA) // 70 % o mas
}
fn CRIT() -> u32 {
    if crate::tema::oscuro() { rgb(248, 113, 113) } else { rgb(185, 28, 28) } // 90 % o mas
}
pub struct Vista<'a> {
    pub hora: &'a str,
    pub fecha: &'a str,
    pub activo: &'a str,
    pub cpu_nombre: &'a str,
}

pub struct Pintor {
    dc: HDC,
    bmp: HGDIOBJ,
    bits: *mut u32,
    pub ancho: i32,
    pub alto: i32,
    sec: [bool; 6],
    s: f64,
    f_hora: HGDIOBJ,
    f_num: HGDIOBJ,
    f_etq: HGDIOBJ,
    f_cuerpo: HGDIOBJ,
    f_valor: HGDIOBJ,
    firma: String,
}

/// Pixel interior del panel ya premultiplicado: vidrio translucido donde solo hay fondo, opaco donde hay dibujo.
fn interior(v: u32, fondo: u32, vidrio: u32) -> u32 {
    if v & 0x00FF_FFFF == fondo {
        vidrio
    } else {
        v | 0xFF00_0000
    }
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
mod pruebas {
    use super::*;

    #[test]
    fn el_interior_es_vidrio_u_opaco() {
        let g = vidrio(0xFFF4E4);
        assert_eq!(g, 0xCDCD_C4B7);
        assert_eq!(interior(0x00FF_F4E4, 0xFFF4E4, g), g);
        assert_eq!(interior(0x001D_1814, 0xFFF4E4, g), 0xFF1D_1814);
    }

    fn muestra() -> Muestra {
        let gb = 1u64 << 30;
        let [n1, n2] = if crate::idioma::actual() == crate::idioma::EN { ["browser", "music"] } else { ["navegador", "musica"] };
        Muestra {
            cpu_total: 23.0,
            hilos: vec![42.0, 18.0, 35.0, 9.0, 61.0, 22.0, 14.0, 30.0, 8.0, 27.0, 12.0, 19.0],
            mem_usada: gb * 98 / 10,
            mem_total: 16 * gb,
            disco_usado: 214 * gb,
            disco_total: 476 * gb,
            red_baja: 5.4e6,
            red_sube: 0.7e6,
            gpu: 37.0,
            gpu_temp: 54.0,
            procesos: [(n1, 6.2), (n2, 2.1), ("editor", 1.4), ("explorer", 0.6), ("ascua", 0.1)].map(|(n, p)| (n.to_string(), p)).to_vec(),
            cpu_mhz: 3900.0,
            cpu_w: 28.4,
            cpu_temp: 52.0,
            cpu_rpm: 1180.0,
            disco_temp: 38.0,
            disco_vida: Some(97),
            ..Default::default()
        }
    }

    /// Los textos del panel van en mayusculas: se traducen antes de convertirlos.
    #[test]
    fn el_panel_esta_en_los_tres_idiomas() {
        let mut mal = std::collections::BTreeSet::new();
        for idioma in crate::idioma::ES..=crate::idioma::PT {
            crate::idioma::elegir(idioma);
            crate::idioma::VISTOS.take();
            let v = Vista { hora: "20:39", fecha: "22/12/2026", activo: &t("activo {d} d {h} h").replace("{d}", "0").replace("{h}", "5"), cpu_nombre: "Ryzen 5" };
            Pintor::nuevo(1.0, [true; 6]).render(&muestra(), &v);
            let vistos = crate::idioma::VISTOS.take();
            for f in ["Memoria", "Descarga", "Subida"] {
                if !vistos.contains(&t(f).to_uppercase()) {
                    mal.insert(format!("{idioma}: falta {}", t(f)));
                }
            }
            if idioma != crate::idioma::ES {
                mal.extend(vistos.iter().filter(|s| ["MEMORIA", "DESCARGA", "SUBIDA", "DISCO C:"].iter().any(|e| s.starts_with(e)) && idioma == crate::idioma::EN).cloned());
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
            let mut p = Pintor::nuevo(1.0, [true; 6]);
            assert!(p.render(&m, &Vista { hora, fecha, activo: &activo, cpu_nombre: "Ryzen 5" }));
            let px = unsafe { std::slice::from_raw_parts(p.bits, (p.ancho * p.alto) as usize) };
            let b: Vec<u8> = [p.ancho as u32, p.alto as u32].iter().chain(px).flat_map(|v| v.to_le_bytes()).collect();
            std::fs::write(format!("{ruta}/panel-{nombre}.bin"), b).unwrap();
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
    pub fn nuevo(escala: f64, sec: [bool; 6]) -> Pintor {
        unsafe {
            let ancho = (ANCHO as f64 * escala).round() as i32;
            let alto = (alto_panel(&sec) as f64 * escala).round() as i32;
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
                let cara = w("Cascadia Mono");
                // calidad 4 = ANTIALIASED_QUALITY (escala de grises, sin ClearType: el alfa por pixel lo exige)
                CreateFontW(-((px * escala).round() as i32), 0, 0, 0, peso, 0, 0, 0, 1, 4, 0, 4, 1, cara.as_ptr())
            };
            Pintor {
                dc,
                bmp,
                bits: bits as *mut u32,
                ancho,
                alto,
                sec,
                s: escala,
                f_hora: fuente(36.0, 600),
                f_num: fuente(28.0, 600),
                f_etq: fuente(11.0, 400),
                f_cuerpo: fuente(12.0, 400),
                f_valor: fuente(13.0, 600),
                firma: String::new(),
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

    unsafe fn barra(&self, x: i32, y: i32, ancho: i32, alto: i32, pct: f64) {
        self.rect(x, y, ancho, alto, PISTA());
        let p = pct.clamp(0.0, 100.0);
        let relleno = (ancho as f64 * p / 100.0).round() as i32;
        if relleno > 0 {
            self.rect(x, y, relleno, alto, umbral(p));
        }
    }

    unsafe fn hilo(&self, x: i32, y: i32, ancho: i32, pct: f64) {
        self.rect(x, y, ancho, 28, PISTA());
        let p = pct.clamp(0.0, 100.0);
        let h = (28.0 * p / 100.0).round() as i32;
        if h > 0 {
            self.rect(x, y + 28 - h, ancho, h, umbral(p));
        }
    }

    unsafe fn separador(&self, y: i32) {
        self.rect(16, y, 288, 1, PISTA());
    }

    unsafe fn bloque(&self, y: i32, etiqueta: &str, valor: &str, pct: f64) {
        self.texto(16, y, &t(etiqueta).to_uppercase(), self.f_etq, SEC(), false);
        self.texto(304, y - 2, valor, self.f_valor, TEXTO(), true);
        self.barra(16, y + 22, 288, 6, pct);
    }

    /// Dibuja el panel. Devuelve false si nada visible cambio (se omite el redibujado y la presentacion).
    pub fn render(&mut self, m: &Muestra, v: &Vista) -> bool {
        let gb = 1024.0 * 1024.0 * 1024.0;
        let mem_pct = if m.mem_total > 0 { m.mem_usada as f64 / m.mem_total as f64 * 100.0 } else { 0.0 };
        let disco_pct = if m.disco_total > 0 { m.disco_usado as f64 / m.disco_total as f64 * 100.0 } else { 0.0 };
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
        let disco_etq = match (m.disco_temp > 0.0, m.disco_vida) {
            (true, Some(v)) => format!("{}  {:.0} °C  {} {v}%", t("Disco C:"), m.disco_temp, t("vida")),
            (true, None) => format!("{}  {:.0} °C", t("Disco C:"), m.disco_temp),
            _ => t("Disco C:").to_string(),
        };
        let disco_txt = format!("{:.0} / {:.0} GB", m.disco_usado as f64 / gb, m.disco_total as f64 / gb);
        let maxred = 12_500_000.0; // 100 Mbit/s como fondo de escala, igual que la skin
        let baja_txt = cifra(format!("{:.1} MB/s", m.red_baja / 1048576.0));
        let sube_txt = cifra(format!("{:.1} MB/s", m.red_sube / 1048576.0));
        let baja_pct = (m.red_baja / maxred * 100.0).clamp(0.0, 100.0);
        let sube_pct = (m.red_sube / maxred * 100.0).clamp(0.0, 100.0);

        let mut firma = format!(
            "{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|",
            v.hora,
            v.fecha,
            v.activo,
            v.cpu_nombre,
            cpu_txt,
            mem_txt,
            gpu_txt,
            disco_txt,
            baja_txt,
            sube_txt,
            mem_pct.round(),
            m.gpu.round(),
            disco_pct.round(),
            baja_pct.round(),
            sube_pct.round(),
            m.hilos.len(),
            m.procesos.len(),
            cpu_extra,
            gpu_etq,
            disco_etq
        );
        for h in &m.hilos {
            firma.push_str(&format!("{:.0},", h));
        }
        for (n, p) in &m.procesos {
            firma.push_str(&format!("{n}:{p:.1},"));
        }
        firma.insert_str(0, if crate::tema::oscuro() { "o|" } else { "c|" });
        if firma == self.firma {
            return false;
        }
        self.firma = firma;

        unsafe {
            self.rect(0, 0, ANCHO, alto_panel(&self.sec), BG());
            // Cabecera
            let (cifras, sufijo) = partir_hora(v.hora);
            self.texto(16, 14, cifras, self.f_hora, TEXTO(), false);
            if !sufijo.is_empty() {
                let x = 16 + self.ancho_de(cifras, self.f_hora) + 8;
                self.texto(x, 36, sufijo, self.f_cuerpo, SEC(), false);
            }
            self.texto(16, 64, v.fecha, self.f_cuerpo, SEC(), false);
            self.texto(304, 64, v.activo, self.f_cuerpo, SEC(), true);
            let mut y = 88; // linea separadora previa a la seccion en curso
            let ultima = (0..6).rev().find(|i| self.sec[*i]);
            if ultima.is_some() {
                self.separador(y);
            }
            for i in 0..6 {
                if !self.sec[i] {
                    continue;
                }
                match i {
                    0 => {
                        self.texto(16, y + 18, &format!("CPU {}", v.cpu_nombre).to_uppercase(), self.f_etq, SEC(), false);
                        self.texto(304, y + 8, &cpu_txt, self.f_num, TEXTO(), true);
                        // Todos los hilos: hasta 12, barras de 20 px; con mas, se estrechan para caber en los 288 px.
                        let n = m.hilos.len().clamp(1, 96) as i32;
                        let ancho = if n <= 12 { 20 } else { (288 / n - 2).max(2) };
                        let paso = (288 - ancho) as f64 / (n.max(2) - 1) as f64;
                        for (k, p) in m.hilos.iter().take(n as usize).enumerate() {
                            self.hilo(16 + (k as f64 * paso).round() as i32, y + 54, ancho, *p);
                        }
                        if !cpu_extra.is_empty() {
                            self.texto(16, y + 82, &cpu_extra, self.f_cuerpo, SEC(), false);
                        }
                    }
                    1 => self.bloque(y + 16, "Memoria", &mem_txt, mem_pct),
                    2 => self.bloque(y + 16, &gpu_etq, &gpu_txt, m.gpu),
                    3 => self.bloque(y + 16, &disco_etq, &disco_txt, disco_pct),
                    4 => {
                        self.bloque(y + 16, "Descarga", &baja_txt, baja_pct);
                        self.bloque(y + 54, "Subida", &sube_txt, sube_pct);
                    }
                    _ => {
                        self.texto(16, y + 16, "PROCESOS POR CPU", self.f_etq, SEC(), false);
                        for (k, (nombre, p)) in m.procesos.iter().take(5).enumerate() {
                            let yy = y + 38 + 18 * k as i32;
                            let corto: String = nombre.chars().take(24).collect();
                            self.texto(16, yy, &corto, self.f_cuerpo, TEXTO(), false);
                            self.texto(304, yy, &cifra(format!("{:.1} %", p)), self.f_valor, TEXTO(), true);
                        }
                    }
                }
                y += ALTOS[i];
                if Some(i) != ultima {
                    self.separador(y);
                }
            }
            self.finalizar();
        }
        true
    }

    /// Convierte lo dibujado en pixeles premultiplicados con alfa por pixel.
    unsafe fn finalizar(&mut self) {
        let w = self.ancho as usize;
        let h = self.alto as usize;
        let px = std::slice::from_raw_parts_mut(self.bits, w * h);
        let r = RADIO * self.s;
        let (fw, fh) = (w as f64, h as f64);
        let margen = r.ceil() as usize + 2;
        // Fuera del bucle: con tinte, el color de fondo se calcula en HSL y aqui hay unos 200.000 pixeles.
        let (fondo, oscuro) = (BG_RGB(), crate::tema::oscuro());
        // Solo el borde necesita la cuenta por pixel; el interior (casi todo) son dos casos.
        let cristal = vidrio(fondo);
        for y in 0..h {
            let centro = y >= margen && y < h - margen;
            if centro {
                for p in &mut px[y * w + margen..(y + 1) * w - margen] {
                    *p = interior(*p, fondo, cristal);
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
                    let borde = cobertura * (1.0 - (0.5 - (d + 1.0)).clamp(0.0, 1.0));
                    let t = 0.16 * borde;
                    if oscuro {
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
