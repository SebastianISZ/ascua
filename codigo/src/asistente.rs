//! Pantallas del instalador y del desinstalador, en claro y oscuro:
//! Instalar, Licencias, Instalando, Lista, Error y Quitar.
//! Aqui solo se dibuja; lo que hace cada boton esta en `bin/instalar.rs`.

use crate::idioma::{cifra, t};
use crate::lienzo::*;
use crate::tema::*;

pub const ANCHO: i32 = 720;
pub const ALTO: i32 = 460;
pub const RADIO: f64 = 16.0;
pub const VIDRIO: f64 = 0.70;
/// Columna de contenido.
const X: f64 = 264.0;
const W: f64 = 432.0;
/// Renglones de licencia a la vista y su alto.
pub const RENGLONES: usize = 13;
const RENGLON: f64 = 18.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Accion {
    Cambiar,
    Escritorio,
    Acepto,
    Licencias,
    Pestana(u8),
    Volver,
    Instalar,
    Quitar,
    Ajustes,
    Abrir,
    Cancelar,
    Minimizar,
    Cerrar,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pantalla {
    Instalar,
    Licencias,
    Trabajando,
    Lista,
    Quitar,
    Quitada,
    Error,
}

#[derive(Clone, PartialEq)]
pub struct Vista {
    pub pantalla: Pantalla,
    /// Es el desinstalador: cambia los textos de trabajo y de error.
    pub quitar: bool,
    pub version: String,
    /// Version ya instalada: se actualiza en su sitio y la carpeta no se puede cambiar.
    pub previa: Option<String>,
    pub carpeta: String,
    pub detalle: String,
    /// La carpeta elegida no sirve: `detalle` dice por que y no se puede seguir.
    pub mala: bool,
    pub escritorio: bool,
    pub acepto: bool,
    pub ajustes: bool,
    pub pestana: u8,
    pub desde: usize,
    pub avance: u32,
    pub aviso: String,
}

pub struct Zona {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub a: Accion,
}

/// Cadena de segmentos con puntas redondas, en unidades de diseno.
fn linea(l: &mut Lienzo, puntos: &[(f64, f64)], g: f64, c: Color) {
    let k = l.s;
    for p in puntos.windows(2) {
        let ((x0, y0), (x1, y1)) = (p[0], p[1]);
        let n = (x1 - x0).hypot(y1 - y0).max(0.001);
        let (dx, dy) = ((y1 - y0) / n * g / 2.0, (x0 - x1) / n * g / 2.0);
        l.trazado(&format!("M {} {} L {} {} L {} {} L {} {} Z", x0 + dx, y0 + dy, x1 + dx, y1 + dy, x1 - dx, y1 - dy, x0 - dx, y0 - dy), k, c);
    }
    puntos.iter().for_each(|(x, y)| l.circulo(*x, *y, g / 2.0, c));
}

#[derive(Clone, Copy)]
enum Dibujo {
    Carpeta,
    Pantalla,
    Ajustes,
    Bien,
    Mal,
}

/// Icono de linea en una caja de 20 x 20.
fn icono(l: &mut Lienzo, d: Dibujo, x: f64, y: f64, c: Color) {
    let mut t = |p: &[(f64, f64)]| linea(l, &p.iter().map(|(a, b)| (x + a, y + b)).collect::<Vec<_>>(), 1.6, c);
    match d {
        Dibujo::Carpeta => t(&[(2.8, 5.0), (3.8, 4.0), (8.0, 4.0), (10.0, 6.2), (16.2, 6.2), (17.2, 7.2), (17.2, 15.2), (16.2, 16.2), (3.8, 16.2), (2.8, 15.2), (2.8, 5.0)]),
        Dibujo::Pantalla => {
            t(&[(3.0, 4.5), (17.0, 4.5), (17.0, 13.5), (3.0, 13.5), (3.0, 4.5)]);
            t(&[(10.0, 13.5), (10.0, 17.0)]);
            t(&[(7.0, 17.0), (13.0, 17.0)]);
        }
        Dibujo::Ajustes => {
            for p in [[(3.0, 6.5), (8.0, 6.5)], [(12.0, 6.5), (17.0, 6.5)], [(3.0, 13.5), (6.0, 13.5)], [(10.0, 13.5), (17.0, 13.5)], [(12.0, 4.5), (12.0, 8.5)], [(6.0, 11.5), (6.0, 15.5)]] {
                t(&p);
            }
        }
        Dibujo::Bien => t(&[(4.6, 10.4), (8.3, 14.1), (15.4, 6.2)]),
        Dibujo::Mal => {
            t(&[(10.0, 4.6), (10.0, 11.0)]);
            t(&[(10.0, 15.0), (10.0, 15.1)]);
        }
    }
}

struct Pincel<'a> {
    l: &'a mut Lienzo,
    z: Vec<Zona>,
    sobre: Option<Accion>,
}

impl Pincel<'_> {
    fn anillo(&mut self, a: Accion, x: f64, y: f64, w: f64, h: f64, r: f64) {
        if self.l.foco && self.sobre == Some(a) {
            self.l.contorno(x - 1.0, y - 1.0, w + 2.0, h + 2.0, r + 1.0, CARBON(), 2.0);
        }
    }

    fn boton(&mut self, (x, y, w, h): (f64, f64, f64, f64), t: &str, primario: bool, vale: bool, a: Accion) {
        let encima = vale && self.sobre == Some(a);
        let l = &mut *self.l;
        if primario && vale {
            l.rrect(x, y, w, h, 10.0, NARANJA, 1.0);
        } else if primario {
            l.rrect(x, y, w, h, 10.0, PISTA(), 1.0);
        } else {
            l.borde(x, y, w, h, 10.0, BORDE(), 1.0);
        }
        if encima {
            l.rrect(x, y, w, h, 10.0, if primario { rgb(255, 255, 255) } else { CARBON() }, if primario { 0.18 } else { 0.06 });
        }
        l.texto_centrado(x + w / 2.0, y + h / 2.0 - 10.0, t, F_SEMI14, if primario && vale { OSCURO } else if primario { SEC() } else { TEXTO() });
        if vale {
            self.anillo(a, x, y, w, h, 10.0);
            self.z.push(Zona { x, y, w, h, a });
        }
    }

    fn tarjeta(&mut self, y: f64, h: f64, d: Dibujo, viva: bool) {
        let l = &mut *self.l;
        l.rrect(X, y, W, h, 14.0, TARJ(), l.capa());
        l.borde(X, y, W, h, 14.0, BORDE(), 1.0);
        let c = y + h / 2.0;
        l.rrect(X + 12.0, c - 18.0, 36.0, 36.0, 10.0, if viva { NARANJA } else { PISTA() }, if viva { 0.16 } else { 1.0 });
        icono(l, d, X + 20.0, c - 10.0, if viva { NARANJA_TXT() } else { SEC() });
    }

    fn opcion(&mut self, y: f64, d: Dibujo, nombre: &str, desc: &str, si: bool, a: Accion) {
        self.tarjeta(y, 60.0, d, si);
        let l = &mut *self.l;
        if self.sobre == Some(a) {
            l.rrect(X, y, W, 60.0, 14.0, CARBON(), 0.05);
        }
        l.texto(X + 60.0, y + 9.0, nombre, F_SEMI14, TEXTO(), false);
        l.texto(X + 60.0, y + 31.0, desc, F_REG12, SEC(), false);
        #[cfg(test)]
        crate::idioma::CAJAS.with(|c| c.borrow_mut().push((X + W - 58.0, y + 19.0, X + W - 12.0, y + 41.0, "interruptor".into())));
        l.rrect(X + W - 52.0, y + 19.0, 40.0, 22.0, 11.0, if si { NARANJA } else { TRAZO() }, 1.0);
        l.circulo(X + W - 52.0 + if si { 29.0 } else { 11.0 }, y + 30.0, 8.0, if si { CARBON_FIJO } else { BLANCO });
        self.anillo(a, X, y, W, 60.0, 14.0);
        self.z.push(Zona { x: X, y, w: W, h: 60.0, a });
    }

    fn cabecera(&mut self, titulo: &str, sub: &str) {
        self.l.texto(X, 42.0, titulo, F_SEMI26, TEXTO(), false);
        self.l.texto(X, 84.0, sub, F_REG14, SEC(), false);
    }

    fn redondel(&mut self, d: Dibujo, viva: bool) {
        self.l.rrect(X, 136.0, 56.0, 56.0, 28.0, if viva { NARANJA } else { PISTA() }, if viva { 0.16 } else { 1.0 });
        icono(self.l, d, X + 18.0, 154.0, if viva { NARANJA_TXT() } else { TEXTO() });
    }
}

/// Parte un texto en renglones que caben en `max`, conservando los saltos y la sangria.
pub fn renglones(l: &Lienzo, t: &str, fuente: usize, max: f64) -> Vec<String> {
    let mut out = Vec::new();
    for parrafo in t.trim_start_matches('\u{feff}').lines() {
        let sangria: String = parrafo.chars().take_while(|c| *c == ' ').collect();
        let mut r = sangria.clone();
        for p in parrafo.split_whitespace() {
            let junto = if r.trim().is_empty() { format!("{r}{p}") } else { format!("{r} {p}") };
            if l.medir(&junto, fuente) <= max || r.trim().is_empty() {
                r = junto;
            } else {
                out.push(std::mem::replace(&mut r, format!("{sangria}{p}")));
            }
        }
        out.push(r);
    }
    out
}

/// Ancho del texto de las licencias.
pub const ANCHO_LICENCIA: f64 = W - 44.0;

pub fn dibujar(l: &mut Lienzo, v: &Vista, licencia: &[String], sobre: Option<Accion>) -> Vec<Zona> {
    l.fondo(FONDO());
    l.rrect(0.0, 0.0, 240.0, ALTO as f64, 0.0, LATERAL(), l.capa());
    l.rrect(240.0, 0.0, 1.0, ALTO as f64, 0.0, BORDE(), 1.0);
    l.marca(64.0, 92.0, 112.0);
    l.texto_centrado(120.0, 214.0, "ascua", F_SEMI26, TEXTO());
    l.texto_centrado(120.0, 254.0, &format!("{} {}", t("Versión"), v.version), F_REG12, SEC());
    l.texto_centrado(120.0, 272.0, &format!("{} Ryu", t("Creada por")), F_REG12, SEC());
    l.texto_centrado(120.0, 422.0, "Sin internet y sin cuentas", F_REG11, SEC());

    let mut p = Pincel { l, z: Vec::new(), sobre };
    let (izq, der) = ((456.0, 400.0, 104.0, 40.0), (572.0, 400.0, 124.0, 40.0));
    match v.pantalla {
        Pantalla::Instalar => {
            match &v.previa {
                Some(p0) => p.cabecera("Actualizar Ascua", &if *p0 == v.version { t("Ya tienes esta versión: se repara y conserva tus ajustes.").to_string() } else { t("Tienes la {v}. Tus ajustes se conservan.").replace("{v}", p0) }),
                None => p.cabecera("Instalar Ascua", "Personaliza tu Windows y mira cómo va tu equipo."),
            }
            p.tarjeta(124.0, 68.0, Dibujo::Carpeta, true);
            let ancho = if v.previa.is_some() { W - 76.0 } else { W - 164.0 };
            p.l.texto(X + 60.0, 131.0, if v.previa.is_some() { "Está instalada en" } else { "Se instala en" }, F_REG12, SEC(), false);
            p.l.texto_corto(X + 60.0, 147.0, &v.carpeta, F_SEMI14, TEXTO(), ancho);
            p.l.texto_corto(X + 60.0, 168.0, &v.detalle, F_REG11, if v.mala { NARANJA_TXT() } else { SEC() }, ancho);
            if v.previa.is_none() {
                p.boton((604.0, 142.0, 80.0, 32.0), "Cambiar", false, true, Accion::Cambiar);
            }
            p.opcion(204.0, Dibujo::Pantalla, "Acceso directo en el escritorio", "También queda en el menú Inicio", v.escritorio, Accion::Escritorio);
            let y = 288.0;
            if v.acepto {
                p.l.rrect(X, y, 20.0, 20.0, 6.0, NARANJA, 1.0);
                icono(p.l, Dibujo::Bien, X, y, OSCURO);
            } else {
                p.l.contorno(X, y, 20.0, 20.0, 6.0, SEC(), 1.5);
            }
            p.l.texto(X + 30.0, y, "Acepto la licencia", F_REG14, TEXTO(), false);
            p.anillo(Accion::Acepto, X - 4.0, y - 4.0, 160.0, 28.0, 8.0);
            p.z.push(Zona { x: X - 4.0, y: y - 4.0, w: 160.0, h: 28.0, a: Accion::Acepto });
            if p.sobre == Some(Accion::Licencias) {
                p.l.rrect(588.0, y - 4.0, 112.0, 28.0, 8.0, NARANJA, 0.14);
            }
            p.l.texto(X + W, y + 1.0, "Leer licencias", F_SEMI13, NARANJA_TXT(), true);
            p.anillo(Accion::Licencias, 588.0, y - 4.0, 112.0, 28.0, 8.0);
            p.z.push(Zona { x: 588.0, y: y - 4.0, w: 112.0, h: 28.0, a: Accion::Licencias });
            if !v.aviso.is_empty() {
                p.l.texto_corto(X, 411.0, &v.aviso, F_REG12, NARANJA_TXT(), 184.0);
            }
            p.boton(izq, "Cancelar", false, true, Accion::Cancelar);
            p.boton(der, if v.previa.is_some() { "Actualizar" } else { "Instalar" }, true, v.acepto && !v.mala, Accion::Instalar);
        }
        Pantalla::Licencias => {
            p.l.texto(X, 42.0, "Licencias", F_SEMI26, TEXTO(), false);
            for (i, (t, x, w)) in [("Ascua", X, 88.0), ("De terceros", X + 96.0, 108.0)].into_iter().enumerate() {
                let a = Accion::Pestana(i as u8);
                let activa = v.pestana == i as u8;
                if activa || p.sobre == Some(a) {
                    p.l.rrect(x, 86.0, w, 32.0, 10.0, if activa { NARANJA } else { CARBON() }, if activa { 0.16 } else { 0.06 });
                }
                p.l.texto_centrado(x + w / 2.0, 93.0, t, F_SEMI13, if activa { NARANJA_TXT() } else { SEC() });
                p.anillo(a, x, 86.0, w, 32.0, 10.0);
                p.z.push(Zona { x, y: 86.0, w, h: 32.0, a });
            }
            p.l.rrect(X, 130.0, W, 256.0, 14.0, TARJ(), p.l.capa());
            p.l.borde(X, 130.0, W, 256.0, 14.0, BORDE(), 1.0);
            for (i, r) in licencia.iter().skip(v.desde).take(RENGLONES).enumerate() {
                p.l.texto(X + 16.0, 141.0 + i as f64 * RENGLON, r, F_REG12, TEXTO(), false);
            }
            if licencia.len() > RENGLONES {
                let alto = (232.0 * RENGLONES as f64 / licencia.len() as f64).max(24.0);
                let y = 142.0 + (232.0 - alto) * v.desde as f64 / (licencia.len() - RENGLONES) as f64;
                p.l.rrect(X + W - 14.0, y, 4.0, alto, 2.0, SEC(), 0.7);
            }
            p.boton(der, "Volver", true, true, Accion::Volver);
        }
        Pantalla::Trabajando => {
            p.cabecera(if v.quitar { "Quitando Ascua" } else if v.previa.is_some() { "Actualizando" } else { "Instalando" }, "Tarda unos segundos. No apagues el equipo.");
            p.l.rrect(X, 212.0, W, 8.0, 4.0, PISTA(), 1.0);
            p.l.rrect(X, 212.0, (W * v.avance.min(100) as f64 / 100.0).max(8.0), 8.0, 4.0, NARANJA, 1.0);
            p.l.texto(X, 230.0, &v.aviso, F_REG14, TEXTO(), false);
            p.l.texto(X + W, 230.0, &cifra(format!("{} %", v.avance.min(100))), F_SEMI14, TEXTO(), true);
        }
        Pantalla::Lista => {
            p.cabecera("Ascua está lista", "La encuentras en el menú Inicio y junto al reloj.");
            p.redondel(Dibujo::Bien, true);
            p.l.texto(X + 72.0, 141.0, "Instalada en", F_REG12, SEC(), false);
            p.l.texto_corto(X + 72.0, 159.0, &v.carpeta, F_SEMI14, TEXTO(), W - 72.0);
            p.l.texto(X, 214.0, "Para quitarla: Configuración, Aplicaciones, Ascua.", F_REG12, SEC(), false);
            p.boton((440.0, 400.0, 104.0, 40.0), "Cerrar", false, true, Accion::Cancelar);
            p.boton((556.0, 400.0, 140.0, 40.0), "Abrir Ascua", true, true, Accion::Abrir);
        }
        Pantalla::Quitar => {
            p.cabecera("Quitar Ascua", "La barra de tareas vuelve a su aspecto de Windows.");
            p.opcion(136.0, Dibujo::Ajustes, "Borrar también mis ajustes", "Si vuelves a instalarla, empezarás de cero", v.ajustes, Accion::Ajustes);
            if !v.aviso.is_empty() {
                p.l.texto_corto(X, 411.0, &v.aviso, F_REG12, NARANJA_TXT(), 184.0);
            }
            p.boton(izq, "Cancelar", false, true, Accion::Cancelar);
            p.boton(der, "Quitar", true, true, Accion::Quitar);
        }
        Pantalla::Quitada => {
            p.cabecera("Ascua ya no está", "Gracias por probarla.");
            p.redondel(Dibujo::Bien, true);
            p.l.texto(X + 72.0, 153.0, if v.ajustes { "Se borraron también tus ajustes." } else { "Tus ajustes se conservan por si vuelves." }, F_REG14, TEXTO(), false);
            p.boton(der, "Cerrar", true, true, Accion::Cancelar);
        }
        Pantalla::Error => {
            p.cabecera(if v.quitar { "No se pudo quitar" } else { "No se pudo instalar" }, if v.quitar { "Puedes intentarlo otra vez." } else { "Tu equipo quedó como estaba." });
            p.redondel(Dibujo::Mal, false);
            p.l.texto_corto(X + 72.0, 153.0, &v.aviso, F_SEMI14, TEXTO(), W - 72.0);
            p.boton((440.0, 400.0, 104.0, 40.0), "Cerrar", false, true, Accion::Cancelar);
            p.boton((556.0, 400.0, 140.0, 40.0), "Reintentar", true, true, Accion::Volver);
        }
    }
    // Al final, los botones de la ventana: Tab los recorre los ultimos.
    for (x, a) in [(644.0, Accion::Minimizar), (680.0, Accion::Cerrar)] {
        if a == Accion::Cerrar && v.pantalla == Pantalla::Trabajando {
            continue; // a medias no se cierra
        }
        let cerrar = a == Accion::Cerrar;
        let encima = p.sobre == Some(a);
        if encima {
            p.l.rrect(x, 4.0, 32.0, 32.0, 8.0, if cerrar { rgb(248, 113, 113) } else { CARBON() }, if cerrar { 0.9 } else { 0.08 });
        }
        let c = if encima && cerrar { OSCURO } else { SEC() };
        if cerrar {
            linea(p.l, &[(x + 11.0, 15.0), (x + 21.0, 25.0)], 1.6, c);
            linea(p.l, &[(x + 21.0, 15.0), (x + 11.0, 25.0)], 1.6, c);
        } else {
            linea(p.l, &[(x + 10.0, 20.0), (x + 22.0, 20.0)], 1.6, c);
        }
        p.anillo(a, x, 4.0, 32.0, 32.0, 8.0);
        p.z.push(Zona { x, y: 4.0, w: 32.0, h: 32.0, a });
    }
    p.z
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::win::*;

    fn vista(pantalla: Pantalla) -> Vista {
        Vista { pantalla, quitar: matches!(pantalla, Pantalla::Quitar | Pantalla::Quitada), version: env!("CARGO_PKG_VERSION").into(), previa: None, carpeta: "C:\\Program Files\\Ascua".into(), detalle: t("Ocupa {a} · {b} libres").replace("{a}", "2 MB").replace("{b}", "120 GB"), mala: false, escritorio: false, acepto: true, ajustes: false, pestana: 0, desde: 0, avance: 60, aviso: String::new() }
    }
    const TODAS: [Pantalla; 7] = [Pantalla::Instalar, Pantalla::Licencias, Pantalla::Trabajando, Pantalla::Lista, Pantalla::Quitar, Pantalla::Quitada, Pantalla::Error];

    #[test]
    fn no_se_instala_sin_aceptar_ni_en_una_carpeta_mala() {
        let mut l = Lienzo::nuevo(ANCHO, ALTO, 1.0).unwrap();
        let mut hay = |v: &Vista, a: Accion| dibujar(&mut l, v, &[], None).iter().any(|z| z.a == a);
        let v = vista(Pantalla::Instalar);
        assert!(hay(&v, Accion::Instalar) && hay(&v, Accion::Cambiar));
        assert!(!hay(&Vista { acepto: false, ..v.clone() }, Accion::Instalar));
        assert!(!hay(&Vista { mala: true, ..v.clone() }, Accion::Instalar));
        assert!(!hay(&Vista { previa: Some("0.7.0".into()), ..v }, Accion::Cambiar), "una sola Ascua: se actualiza en su sitio");
        assert!(!hay(&vista(Pantalla::Trabajando), Accion::Cerrar));
    }

    #[test]
    fn los_controles_no_se_pisan_ni_se_salen() {
        let mut l = Lienzo::nuevo(ANCHO, ALTO, 1.0).unwrap();
        for p in TODAS {
            let z = dibujar(&mut l, &vista(p), &[], None);
            for (i, a) in z.iter().enumerate() {
                assert!(a.x >= 240.0 && a.x + a.w <= 716.0 && a.y >= 0.0 && a.y + a.h <= 444.0, "{p:?} {:?}", a.a);
                for b in &z[i + 1..] {
                    assert!(a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y, "{p:?} {:?} {:?}", a.a, b.a);
                }
            }
        }
    }

    #[test]
    fn las_licencias_caben_y_no_pierden_palabras() {
        let l = Lienzo::nuevo(ANCHO, ALTO, 1.0).unwrap();
        let t = include_str!("../../LICENSE");
        let r = renglones(&l, t, F_REG12, ANCHO_LICENCIA);
        assert!(r.iter().all(|s| l.medir(s, F_REG12) <= ANCHO_LICENCIA));
        assert_eq!(r.join(" ").split_whitespace().collect::<Vec<_>>(), t.split_whitespace().collect::<Vec<_>>());
        assert!(renglones(&l, "", F_REG12, 10.0).is_empty());
    }

    #[test]
    fn los_tres_idiomas_caben() {
        use crate::instalacion::Fallo;
        let mut mal = std::collections::BTreeSet::new();
        for idioma in crate::idioma::ES..=crate::idioma::PT {
            crate::idioma::elegir(idioma);
            for p in TODAS {
                let mut avisos: Vec<&str> = vec![""];
                match p {
                    Pantalla::Error => avisos = Fallo::TODOS.iter().map(|f| f.texto()).collect(),
                    Pantalla::Trabajando => avisos = vec!["Esperando tu permiso", "Cerrando Ascua", "Quitando archivos", "Copiando archivos", "Registrando en Windows"],
                    Pantalla::Instalar => avisos = vec!["", "No diste el permiso."],
                    _ => {}
                }
                for aviso in avisos {
                    for (previa, ajustes) in [(None, false), (Some("0.8.0"), true), (Some("0.7.0"), false)] {
                        let mut l = Lienzo::nuevo(ANCHO, ALTO, 1.0).unwrap();
                        crate::idioma::CAJAS.take();
                        let v = Vista { previa: previa.map(String::from), aviso: aviso.into(), ajustes, detalle: t("Ocupa {a} · {b} libres").replace("{a}", "2,1 MB").replace("{b}", "1200 GB"), ..vista(p) };
                        let z: Vec<_> = dibujar(&mut l, &v, &[], None).iter().map(|z| (z.x, z.y, z.w, z.h)).collect();
                        mal.extend(crate::idioma::revisar(&format!("idioma {idioma} {p:?}"), ANCHO as f64, &z));
                    }
                }
            }
        }
        assert!(mal.is_empty(), "{mal:#?}");
    }

    /// Recursos: 100 pantallas dibujadas no dejan objetos graficos sin soltar.
    #[test]
    fn el_asistente_no_deja_recursos_sin_soltar() {
        let objetos = || unsafe { GetGuiResources(GetCurrentProcess(), 0) };
        let una = |p| dibujar(&mut Lienzo::nuevo(ANCHO, ALTO, 0.5).unwrap(), &vista(p), &[], None).len();
        TODAS.iter().for_each(|p| assert!(una(*p) > 0));
        let antes = objetos();
        (0..100).for_each(|i| _ = una(TODAS[i % 7]));
        assert!(crate::idioma::baja_de(objetos, antes + 90), "{antes} -> {}", objetos());
    }

    /// `ASCUA_SALIDA=<carpeta> cargo test --release -- --ignored exporta_asistente`
    #[test]
    #[ignore]
    fn exporta_asistente() {
        crate::idioma::de_entorno();
        let Ok(ruta) = std::env::var("ASCUA_SALIDA") else { return };
        let esc = std::env::var("ASCUA_ESCALA").ok().and_then(|v| v.parse().ok()).unwrap_or(1.0);
        for (tema, nombre) in [(crate::config::TEMA_OSCURO, "oscuro"), (crate::config::TEMA_CLARO, "claro")] {
            crate::tema::elegir(tema);
            crate::tema::refrescar();
            for (i, p) in TODAS.into_iter().chain([Pantalla::Instalar]).enumerate() {
                let mut l = Lienzo::nuevo(ANCHO, ALTO, esc).unwrap();
                let (an, al) = (l.ancho, l.alto);
                let foto = crate::idioma::detras(an, al, 600, 300);
                l.esmerilar(&crate::cristal::Cristal::reducir(&foto, an as usize, al as usize), 0, FONDO(), VIDRIO);
                l.vidrio = l.copiar(0.0, 0.0, an as f64 / esc + 1.0, al as f64 / esc + 1.0);
                let lic = renglones(&l, &crate::idioma::seccion(include_str!("../../LICENSE")), F_REG12, ANCHO_LICENCIA);
                let aviso = match p {
                    Pantalla::Trabajando => "Copiando archivos",
                    Pantalla::Error => "Ascua sigue abierta. Ciérrala y prueba otra vez.",
                    _ => "",
                };
                let mut v = Vista { aviso: aviso.into(), ..vista(p) };
                if i == 7 {
                    v = Vista { previa: Some("0.7.0".into()), aviso: "No diste el permiso.".into(), ..v };
                }
                dibujar(&mut l, &v, &lic, None);
                let px = l.copiar(0.0, 0.0, an as f64 / esc + 2.0, al as f64 / esc + 2.0);
                let mut b = Vec::from(*b"BM");
                for v in [54 + px.len() as u32 * 4, 0, 54, 40, an as u32, (-al) as u32, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] {
                    b.extend_from_slice(&v.to_le_bytes());
                }
                px.iter().for_each(|p| b.extend_from_slice(&(p | 0xFF00_0000).to_le_bytes()));
                std::fs::write(format!("{ruta}/inst-{nombre}-{i}.bmp"), b).unwrap();
            }
        }
    }
}
