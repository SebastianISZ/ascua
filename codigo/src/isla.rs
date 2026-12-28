//! Isla: una pastilla flotante en el lado de la barra de tareas, con la hora, el tiempo y el microfono de un vistazo. Al
//! pasar el raton se abre con diez paginas (controles, microfono, calendario, clima, temporizador, recordatorios, equipo,
//! estante, portapapeles y traductor) que se recorren con la rueda; plegada, la rueda cambia el volumen.
//! Plegada no hace nada por su cuenta: Ascua le pasa la hora en su tic y solo se redibuja si cambia lo que muestra. La musica,
//! el sonido y el microfono se abren con ella y se sueltan al plegarse.

use crate::accesible::{Item, Orden, Tipo};
use crate::agenda::{self, Agenda, Marcha, Temporizador, DIA};
use crate::audio::{Audio, MICRO, SALIDA};
use crate::clima::{self, Ciudad, Tiempo};
use crate::idioma::{cifra, t};
use crate::lienzo::*;
use crate::microfono::Uso;
use crate::musica::{Musica, Pedido, Pista};
use crate::tema::*;
use crate::traductor::{self, IDIOMAS};
use crate::win::*;
use std::ptr::null_mut;
use std::sync::{Arc, Mutex};

type Tam = (f64, f64);

const ABIERTA: Tam = (480.0, 222.0);
const VOLUMEN: Tam = (288.0, 48.0);
const RAPIDO: Tam = (264.0, 44.0);
const AVISO: Tam = (320.0, 56.0);
const ALTO: f64 = 32.0;
/// Donde acaba el contenido de cada pagina.
const DER: f64 = 390.0;

const R_CUADRO: usize = 1;
const R_ABRIR: usize = 2;
const R_CERRAR: usize = 3;
const R_PASAJERO: usize = 4;
const R_DATOS: usize = 5;
const R_SEGUNDO: usize = 6;
const R_PULSO: usize = 7;
const R_TRADU: usize = 8;
const R_TECLA: usize = 9;
/// Ritmo ligero para detectar Bloq Mayus e idioma del teclado al instante, sin hooks globales.
const TECLA_MS: u32 = 120;
/// Pausa al escribir tras la que se traduce.
const TRADU_MS: u32 = 600;
const CUADRO_MS: u32 = 15;
const ABRIR_MS: u32 = 120;
const CERRAR_MS: u32 = 350;
const VOLUMEN_MS: u32 = 1400;
const RAPIDO_MS: u32 = 1500;
const AVISO_MS: u32 = 4000;
const DATOS_MS: u32 = 500;
const PULSO_MS: u32 = 80;
const ANIMA_MS: u64 = 190;

const MSG_MUSICA: u32 = WM_APP + 20;
const MSG_TIEMPO: u32 = WM_APP + 21;
const CLIMA_MS: u64 = 30 * 60_000;
const REINTENTO_MS: u64 = 5 * 60_000;
/// Un tiempo mas viejo que esto ya no se muestra: seria enganar.
const CLIMA_VIEJO_MS: u64 = 90 * 60_000;

pub const P_CONTROLES: u8 = 0;
pub const P_MICRO: u8 = 1;
pub const P_CALENDARIO: u8 = 2;
pub const P_CLIMA: u8 = 3;
pub const P_RELOJ: u8 = 4;
pub const P_NOTAS: u8 = 5;
pub const P_EQUIPO: u8 = 6;
pub const P_ESTANTE: u8 = 7;
pub const P_PORTA: u8 = 8;
pub const P_TRADU: u8 = 9;
pub const PAGINAS: [(&str, u8); 10] = [("Controles", 44), ("Micrófono", 25), ("Calendario", 42), ("Clima", 35), ("Temporizador", 43), ("Recordatorios", 20), ("Equipo", 3), ("Estante", 46), ("Portapapeles", I_PORTA), ("Traductor", I_TRADU)];

const I_VOLUMEN: u8 = 13;
const I_SILENCIO: u8 = 14;
const I_AVISO: u8 = 20;
const I_MICRO: u8 = 25;
const I_MICRO_MUDO: u8 = 26;
const I_PLAY: u8 = 27;
const I_PAUSA: u8 = 28;
const I_ANTERIOR: u8 = 29;
const I_SIGUIENTE: u8 = 30;
const I_QUITAR: u8 = 32;
const I_MUSICA: u8 = 40;
const I_CRONO: u8 = 43;
const I_PORTA: u8 = 47;
const I_TRADU: u8 = 48;
const I_FIJAR: u8 = 49;
const I_COPIAR: u8 = 50;
const I_CAMBIO: u8 = 51;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Boton {
    Pagina(u8),
    /// Barra de volumen de `SALIDA`.
    Nivel,
    /// Silencio de `SALIDA` o de `MICRO` (todos los microfonos).
    Mudo(u32),
    /// Silencio del microfono en una aplicacion.
    App(usize),
    Anterior,
    Pausa,
    Siguiente,
    /// Barra de la cancion: salta al punto pulsado.
    Pista,
    Mes(i8),
    Dia(i64),
    Campo,
    Buscar,
    CambiarCiudad,
    QuitarCiudad,
    Minutos(i8),
    Marcha,
    Parar,
    NotaDia(i8),
    NotaHora(i8),
    Anadir,
    Quitar(usize),
    VerMas,
    EstantePegar,
    EstanteAbrir(usize),
    EstanteQuitar(usize),
    EstanteLimpiar,
    PortaCapturar,
    PortaCopiar(usize),
    PortaQuitar(usize),
    PortaLimpiar,
    PortaTraducir(usize),
    Fijar,
    TraduOrigen,
    TraduDestino,
    TraduCambiar,
    TraduPegar,
    TraduCopiar,
    TraduLimpiar,
    TraduEncender,
    TraduApagar,
}

pub struct Zona {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    b: Boton,
}

/// Lo que la isla pide a quien la aloja.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pide {
    Nada,
    /// Subir o bajar el volumen general.
    Volumen(f32),
    /// Se cambio el silencio del microfono: que lo vuelva a mirar.
    Micro,
    Menu,
}

#[derive(Clone, PartialEq)]
struct Pasajero {
    icono: u8,
    /// None: el volumen, con su barra.
    texto: Option<(String, String)>,
    color: u8, // 0 acento, 1 en uso, 2 en silencio
    volumen: f32,
    /// true: reaccion rapida (Bloq Mayus, teclado, micro) — dura menos, es mas compacta y cede ante volumen o recordatorios.
    rapido: bool,
}

enum Respuesta {
    Ciudad(Option<Option<Ciudad>>),
    /// De que ciudad es: mientras llegaba pudo cambiarse.
    Tiempo(Ciudad, Option<Tiempo>),
    Traduccion(traductor::Encargo, Result<traductor::Resultado, traductor::Fallo>),
    /// Si se pudo abrir lo que se pulso en el estante.
    Abierto(bool),
    /// Donde quedo la captura pegada en el estante.
    Captura(Option<String>),
}

/// Donde va y si toca verla.
#[derive(Clone, Copy, PartialEq, Default)]
pub struct Sitio {
    pub centro: i32,
    pub borde: i32,
    /// Crece hacia arriba desde `borde`.
    pub abajo: bool,
    pub visible: bool,
}

/// Cifras de la pagina Equipo.
#[derive(Clone, Copy, PartialEq, Default)]
pub struct Equipo {
    pub cpu: f64,
    pub grados: f64,
    pub memoria: f64,
    pub gpu: f64,
    pub disco: f64,
    pub red: f64,
}

pub struct Isla {
    pub hwnd: HWND,
    esc: f64,
    l: Option<Lienzo>,
    /// Lo dibujado, antes de recortarlo.
    contenido: Vec<u32>,
    /// Tamano de ahora, a donde va y velocidad del resorte (px/s).
    forma: Tam,
    a: Tam,
    vel: Tam,
    desde: u64,
    ultimo_ms: u64,
    animando: bool,
    /// Estado anterior de Bloq Mayus e idioma del teclado (None hasta el primer latido).
    mayus_visto: Option<bool>,
    teclado_visto: Option<u16>,
    clave: String,
    /// El boton que tenia el raton encima la ultima vez que se dibujo.
    res_visto: Option<Boton>,
    sitio: Sitio,
    a_la_vista: bool,
    pub abierta: bool,
    /// Abierta con el teclado o escribiendo: no se pliega al salir el raton.
    fija: bool,
    /// Fijada por el usuario (chincheta): no se cierra ni al perder el foco mientras copia o toma capturas.
    pin: bool,
    pub pagina: u8,
    zonas: Vec<Zona>,
    res: Option<Boton>,
    foco: Option<Boton>,
    arrastre: bool,
    raton: (f64, f64),
    pasajero: Option<Pasajero>,
    sonido: Option<Audio>,
    micro: Option<Audio>,
    nivel: u8,
    /// Nivel fino de voz (0..=16) para llenar el icono del microfono de verde desde abajo.
    nivel_voz: u8,
    musica: Option<Musica>,
    /// Volumen del programa que suena, recien cambiado con la rueda, y cuando se cambio.
    rueda: Option<(f32, u64)>,
    uso: Option<Uso>,
    agenda: Agenda,
    reloj: Temporizador,
    tiempo: Option<Tiempo>,
    /// Cuando toca la siguiente consulta del clima.
    clima_ms: u64,
    /// Cuando llego `tiempo`, y si la ultima consulta fallo.
    tiempo_ms: u64,
    sin_red: bool,
    /// Se esta guardando una captura.
    guardando: bool,
    buscando: bool,
    fallo: &'static str,
    llega: Arc<Mutex<Vec<Respuesta>>>,
    mes: (i64, i64),
    campo: String,
    cursor: usize,
    /// Primera mitad de un emoji recien tecleado: Windows lo manda en dos mensajes.
    medio: u32,
    nota: i64,
    primera: usize,
    /// None hasta la primera lectura.
    equipo: Option<Equipo>,
    estante: crate::estante::Estante,
    porta: crate::portapapeles::Historial,
    tradu: traductor::Estado,
    /// Primer renglon que se ve de la traduccion.
    sube: usize,
}

/// Lo que se dibuja, y donde se puede pulsar.
struct Pluma<'a> {
    l: &'a mut Lienzo,
    z: Vec<Zona>,
    res: Option<Boton>,
    foco: Option<Boton>,
}

impl Pluma<'_> {
    fn zona(&mut self, (x, y, w, h): (f64, f64, f64, f64), r: f64, b: Boton) {
        if self.foco == Some(b) {
            self.l.contorno(x - 2.0, y - 2.0, w + 4.0, h + 4.0, r + 2.0, TEXTO(), 2.0);
        }
        self.z.push(Zona { x, y, w, h, b });
    }

    fn boton(&mut self, c: (f64, f64, f64, f64), texto: &str, lleno: bool, b: Boton) {
        let (x, y, w, h) = c;
        let encima = self.res == Some(b);
        if lleno {
            self.l.realce(x, y, w, h, 10.0);
        } else {
            self.l.rrect(x, y, w, h, 10.0, PISTA(), 1.0);
            self.l.filo(x, y, w, h, 10.0);
        }
        if encima {
            self.l.rrect(x, y, w, h, 10.0, if lleno { 0xFF_FFFF } else { CARBON() }, if lleno { 0.18 } else { 0.10 });
        }
        self.l.texto_centrado(x + w / 2.0, y + h / 2.0 - 9.0, texto, F_SEMI13, if lleno { CARBON_FIJO } else { TEXTO() });
        self.zona(c, 10.0, b);
    }

    /// Icono de 20 que se puede pulsar, en una caja de `w` x `h`.
    fn icono(&mut self, k: u8, c: (f64, f64, f64, f64), color: Color, b: Boton) {
        let (x, y, w, h) = c;
        let r = w.min(h) / 2.0;
        if self.res == Some(b) {
            self.l.rrect(x, y, w, h, r, CARBON(), 0.12);
        }
        self.l.icono(k, x + w / 2.0 - 10.0, y + h / 2.0 - 10.0, color);
        self.zona(c, r, b);
    }

    fn ficha(&mut self, x: f64, y: f64, w: f64, h: f64, r: f64) {
        self.l.rrect(x, y, w, h, r, TARJ(), 1.0);
        self.l.filo(x, y, w, h, r);
    }

    fn barra(&mut self, x: f64, y: f64, w: f64, h: f64, k: f64, c: Color) {
        self.l.rrect(x, y, w, h, h / 2.0, PISTA(), 1.0);
        if k > 0.0 {
            let w = (w * k.min(1.0)).max(h);
            self.l.rrect_deg(x, y, w, h, h / 2.0, mezcla(c, BLANCO, 0.22), c, 1.0);
        }
    }

    fn sello(&mut self, k: u8, x: f64, y: f64, lado: f64, r: f64, c: Color) {
        self.l.sello(x, y, lado, r, Some(c));
        let i = lado * 0.55;
        self.l.icono_de(k, x + (lado - i) / 2.0, y + (lado - i) / 2.0, i, c);
    }

    fn campo(&mut self, c: (f64, f64, f64, f64), texto: &str, cursor: usize, pista: &str) {
        let (x, y, w, h) = c;
        let activo = self.foco == Some(Boton::Campo);
        self.l.rrect(x, y, w, h, 12.0, TARJ(), 1.0);
        self.l.contorno(x, y, w, h, 12.0, if activo { ACENTO() } else { BORDE() }, if activo { 2.0 } else { 1.0 });
        let ty = y + h / 2.0 - 10.0;
        if texto.is_empty() {
            self.l.texto_corto(x + 14.0, ty, pista, F_REG14, TENUE(), w - 28.0);
        }
        // Lo que no cabe se va por la izquierda: siempre se ve donde se escribe.
        self.l.crudo = true;
        let v: Vec<char> = texto.chars().collect();
        let mut ini = 0;
        let ancho = |l: &Lienzo, a: usize, b: usize| if a < b { l.medir(&v[a..b].iter().collect::<String>().replace(' ', "\u{a0}"), F_REG14) } else { 0.0 };
        while ancho(self.l, ini, cursor) > w - 30.0 {
            ini += 1;
        }
        let mut fin = v.len();
        while fin > cursor && ancho(self.l, ini, fin) > w - 28.0 {
            fin -= 1;
        }
        if ini < fin {
            self.l.texto(x + 14.0, ty, &v[ini..fin].iter().collect::<String>(), F_REG14, TEXTO(), false);
        }
        if activo {
            let cx = x + 14.0 + ancho(self.l, ini, cursor);
            self.l.rrect(cx, y + h / 2.0 - 9.0, 1.5, 18.0, 0.7, ACENTO_TXT(), 1.0);
        }
        self.l.crudo = false;
        self.z.push(Zona { x, y, w, h, b: Boton::Campo });
    }

    /// Texto ajeno en una linea: se pone tal cual, sin buscarle traduccion.
    fn ajeno(&mut self, x: f64, y: f64, texto: &str, fuente: usize, c: Color, max: f64) {
        self.l.crudo = true;
        self.l.texto_corto(x, y, texto, fuente, c, max);
        self.l.crudo = false;
    }

    /// Fila de una lista que se puede pulsar.
    fn fila(&mut self, y: f64, w: f64, b: Boton) {
        self.ficha(20.0, y, 370.0, 32.0, 10.0);
        if self.res == Some(b) {
            self.l.rrect(20.0, y, w, 32.0, 10.0, CARBON(), 0.08);
        }
        self.zona((20.0, y, w, 32.0), 10.0, b);
    }

    /// Los tres renglones que se ven de un texto largo, desde `sube`.
    fn parrafo(&mut self, y: f64, v: &[char], r: &[(usize, usize)], sube: usize, c: Color) {
        self.l.crudo = true;
        for (i, (a, b)) in r.iter().skip(sube).take(RENGLONES).enumerate() {
            let t: String = v[*a..*b].iter().collect();
            if !t.trim().is_empty() {
                self.l.texto(TX, y + ALTO_R * i as f64, &t, F_REG14, c, false);
            }
        }
        self.l.crudo = false;
        // Marca al lado: cuanto hay y por donde va.
        if r.len() > RENGLONES {
            let (alto, n) = (ALTO_R * RENGLONES as f64, r.len() as f64);
            self.l.rrect(TX + TW + 3.0, y + alto * sube as f64 / n, 2.5, alto * RENGLONES as f64 / n, 1.2, c, 0.45);
        }
    }
}

/// Textos del traductor: donde empiezan, su ancho, el alto de un renglon y cuantos se ven.
const TX: f64 = 32.0;
const TW: f64 = 312.0;
const ALTO_R: f64 = 18.0;
const RENGLONES: usize = 3;
const Y_ESCRITO: f64 = 57.0;

/// Avisos que cuentan algo que salio bien: no van en rojo.
const BIEN: [&str; 4] = ["Copiado", "Guardando la captura…", "Captura guardada", "Archivos guardados"];

fn color_de(k: u8) -> Color {
    match k {
        1 => USO(),
        2 => MUDO(),
        _ => ACENTO_TXT(),
    }
}

/// Barra de volumen de la pagina Controles: x, y, ancho, alto y radio.
const LINEA: (f64, f64, f64, f64, f64) = (20.0, 16.0, 312.0, 54.0, 16.0);

/// Constantes del resorte amortiguado (Isla 1.3): abre rapido, asienta suave y mantiene velocidad al interrumpirse.
const RESORTE_K: f64 = 320.0;
const RESORTE_C: f64 = 29.0;

/// Un paso de integracion del resorte amortiguado en ambos ejes. Devuelve (pos, vel, quieto).
fn paso_resorte(pos: Tam, vel: Tam, dest: Tam, dt: f64) -> (Tam, Tam, bool) {
    let dt = dt.clamp(0.001, 0.032);
    let eje = |p: f64, v: f64, d: f64| {
        let a = RESORTE_K * (d - p) - RESORTE_C * v;
        let nv = v + a * dt;
        let np = p + nv * dt;
        if (d - np).abs() < 0.35 && nv.abs() < 4.0 { (d, 0.0, true) } else { (np, nv, false) }
    };
    let (w, vw, qw) = eje(pos.0, vel.0, dest.0);
    let (h, vh, qh) = eje(pos.1, vel.1, dest.1);
    ((w, h), (vw, vh), qw && qh)
}

/// Curva suave (smoothstep) para la entrada escalonada del contenido mientras la pastilla se abre.
fn revelado_suave(avance: f64) -> f64 {
    let t = ((avance - 0.28) / 0.52).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Codigo corto (ES/EN/PT/...) del idioma de teclado de Windows a partir del LANGID primario.
fn codigo_teclado(lang_id: u16) -> &'static str {
    match lang_id & 0x3FF {
        0x0A => "ES",
        0x09 => "EN",
        0x16 => "PT",
        0x0C => "FR",
        0x07 => "DE",
        0x10 => "IT",
        0x19 => "RU",
        0x11 => "JA",
        0x12 => "KO",
        0x04 => "ZH",
        _ => "--",
    }
}

/// Nombre legible del idioma de teclado de Windows a partir del LANGID primario.
fn nombre_teclado(lang_id: u16) -> &'static str {
    match lang_id & 0x3FF {
        0x0A => "Español",
        0x09 => "Inglés",
        0x16 => "Portugués",
        0x0C => "Francés",
        0x07 => "Alemán",
        0x10 => "Italiano",
        0x19 => "Ruso",
        0x11 => "Japonés",
        0x12 => "Coreano",
        0x04 => "Chino",
        _ => "Otro idioma",
    }
}

/// De una a otra, en circulo.
fn pasar(p: u8, atras: bool) -> u8 {
    let n = PAGINAS.len() as u8;
    (p + if atras { n - 1 } else { 1 }) % n
}

/// true si los dos nombres son del mismo programa: «Spotify» y «Spotify Premium», «chrome» y «Google Chrome».
fn mismo_programa(a: &str, b: &str) -> bool {
    let (a, b) = (a.trim().to_lowercase(), b.trim().to_lowercase());
    !a.is_empty() && !b.is_empty() && (a.contains(&b) || b.contains(&a))
}

fn mayuscula(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |p| p.to_uppercase().chain(c).collect())
}

fn grados(g: f64) -> String {
    format!("{:.0}°", g + 0.0).replace("-0°", "0°")
}

/// «Hoy 18:00», «Mañana 9:00», «24 dic 12:00».
fn cuando(m: i64, ahora: i64) -> String {
    let (d, h) = (m.div_euclid(DIA), agenda::hora(m));
    match d - ahora.div_euclid(DIA) {
        0 => format!("{} {h}", t("Hoy")),
        1 => format!("{} {h}", t("Mañana")),
        _ => format!("{} {h}", agenda::fecha(d, "d MMM")),
    }
}

impl Isla {
    pub unsafe fn nueva(clase: &[u16], hinst: HANDLE, esc: f64) -> Option<Isla> {
        let ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE;
        let hwnd = CreateWindowExW(ex, clase.as_ptr(), w("Ascua - Isla").as_ptr(), WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), hinst, null_mut());
        (!hwnd.is_null()).then(|| Isla::de(hwnd, esc, Agenda::leer()))
    }

    fn de(hwnd: HWND, esc: f64, agenda: Agenda) -> Isla {
        let cero = (ALTO, ALTO);
        Isla { hwnd, esc, l: None, contenido: Vec::new(), forma: cero, a: cero, vel: (0.0, 0.0), desde: 0, ultimo_ms: 0, animando: false, mayus_visto: None, teclado_visto: None, clave: String::new(), res_visto: None, sitio: Sitio::default(), a_la_vista: false, abierta: false, fija: false, pin: false, pagina: 0, zonas: Vec::new(), res: None, foco: None, arrastre: false, raton: (0.0, 0.0), pasajero: None, sonido: None, micro: None, nivel: 0, nivel_voz: 0, musica: None, rueda: None, uso: None, agenda, reloj: Temporizador::default(), tiempo: None, clima_ms: 0, tiempo_ms: 0, sin_red: false, guardando: false, buscando: false, fallo: "", llega: Default::default(), mes: (0, 0), campo: String::new(), cursor: 0, medio: 0, nota: 0, primera: 0, equipo: None, estante: crate::estante::Estante::cargar(), porta: crate::portapapeles::Historial::default(), tradu: traductor::Estado::nuevo(crate::idioma::actual()), sube: 0 }
    }

    // ---- lo que le cuenta Ascua ----

    /// Un tic: recordatorios, temporizador, clima y hora. Devuelve los avisos que hay que dar tambien por Windows.
    pub unsafe fn latido(&mut self, encendida: bool) -> Vec<(String, String)> {
        let (min, ms) = (agenda::ahora(), GetTickCount64());
        let mut v = Vec::new();
        let tocan = self.agenda.por_avisar(min);
        if !tocan.is_empty() {
            self.agenda.guardar();
            v.extend(tocan.into_iter().map(|r| (r.texto, format!("{}: {}", t("Recordatorio"), cuando(r.cuando, min)))));
        }
        v.extend(self.acabo_el_reloj(ms));
        if let Some((a, b)) = v.last() {
            self.avisar(I_AVISO, 0, a.clone(), b.clone());
        }
        if self.tiempo.is_some() && ms.saturating_sub(self.tiempo_ms) > CLIMA_VIEJO_MS {
            self.tiempo = None;
        }
        if encendida && self.agenda.ciudad.is_some() && ms >= self.clima_ms {
            self.pedir_tiempo(ms);
        }
        // Reacciones rapidas de sistema: Bloq Mayus e idioma del teclado.
        self.revisar_teclas(encendida, v.is_empty());
        self.dibujar();
        v
    }

    /// Detecta cambios de Bloq Mayus o idioma del teclado. Devuelve true si mostro un aviso.
    unsafe fn revisar_teclas(&mut self, encendida: bool, libre: bool) -> bool {
        let mut aviso_libre = libre && !self.abierta && self.pasajero.as_ref().map_or(true, |p| p.rapido);
        let mut cambio = false;
        let mayus = (GetKeyState(0x14) & 1) != 0;
        if let Some(prev) = self.mayus_visto.replace(mayus) {
            if encendida && aviso_libre && prev != mayus {
                let (tit, sub, col) = if mayus { ("Bloq Mayús activo", "Mayúsculas activadas", 1) } else { ("Bloq Mayús apagado", "Mayúsculas desactivadas", 0) };
                self.avisar_rapido(I_AVISO, col, t(tit).into(), t(sub).into());
                aviso_libre = false;
                cambio = true;
            }
        }
        let fg = GetForegroundWindow();
        if !fg.is_null() {
            let hilo = GetWindowThreadProcessId(fg, null_mut());
            let lang = (GetKeyboardLayout(hilo) as usize & 0xFFFF) as u16;
            if lang != 0 {
                if let Some(prev) = self.teclado_visto.replace(lang) {
                    let cod = codigo_teclado(lang);
                    if encendida && aviso_libre && codigo_teclado(prev) != cod {
                        self.avisar_rapido(I_TRADU, 0, format!("{} · {}", t("Teclado"), cod), t(nombre_teclado(lang)).into());
                        cambio = true;
                    }
                }
            }
        }
        cambio
    }

    unsafe fn acabo_el_reloj(&mut self, ms: u64) -> Option<(String, String)> {
        let n = self.reloj.minutos;
        self.reloj.acabo(ms).then(|| {
            KillTimer(self.hwnd, R_SEGUNDO);
            (t("Se acabó el tiempo").to_string(), t("Han pasado {n} min").replace("{n}", &n.to_string()))
        })
    }

    /// Quien usa el microfono. Avisa si se acaba de silenciar o de abrir.
    pub unsafe fn microfono(&mut self, uso: Uso) {
        let antes = self.uso.replace(uso.clone());
        let apps_cambiaron = antes.as_ref().map_or(false, |a| a.apps != uso.apps);
        if antes.map_or(false, |a| a.mudo != uso.mudo) && !(self.abierta && self.pagina <= P_MICRO) {
            let (i, c, a, b) = if uso.mudo { (I_MICRO_MUDO, 2, "Micrófono silenciado", "Ninguna aplicación te oye") } else { (I_MICRO, 1, "Micrófono abierto", "Las aplicaciones vuelven a oírte") };
            self.avisar_rapido(i, c, t(a).into(), t(b).into());
        }
        self.ajustar_pulso();
        if !self.abierta && apps_cambiaron && !uso.mudo && !uso.apps.is_empty() {
            if let Some(m) = self.micro.as_mut() {
                m.leer();
            }
        }
        self.dibujar();
    }

    /// Cambio el volumen general, desde aqui o desde donde sea.
    pub unsafe fn volumen(&mut self, v: f32, mudo: bool) {
        if !self.abierta && self.pasajero.as_ref().map_or(true, |p| p.texto.is_none() || p.rapido) {
            self.pasajero = Some(Pasajero { icono: if mudo { I_SILENCIO } else { I_VOLUMEN }, texto: None, color: if mudo { 2 } else { 0 }, volumen: v, rapido: false });
            SetTimer(self.hwnd, R_PASAJERO, VOLUMEN_MS, null_mut());
            self.dibujar();
        }
    }

    unsafe fn avisar_rapido(&mut self, icono: u8, color: u8, titulo: String, texto: String) {
        if self.abierta || self.pasajero.as_ref().map_or(false, |p| !p.rapido) {
            return;
        }
        self.pasajero = Some(Pasajero { icono, texto: Some((titulo, texto)), color, volumen: 0.0, rapido: true });
        SetTimer(self.hwnd, R_PASAJERO, RAPIDO_MS, null_mut());
        self.dibujar();
    }

    unsafe fn avisar(&mut self, icono: u8, color: u8, titulo: String, texto: String) {
        self.pasajero = Some(Pasajero { icono, texto: Some((titulo, texto)), color, volumen: 0.0, rapido: false });
        SetTimer(self.hwnd, R_PASAJERO, AVISO_MS, null_mut());
        self.dibujar();
    }

    pub fn en_equipo(&self) -> bool {
        self.abierta && self.pagina == P_EQUIPO
    }

    pub unsafe fn equipo(&mut self, q: Equipo) {
        self.equipo = Some(q);
        self.dibujar();
    }

    /// Algo suyo tiene que verse aunque haya una ventana en su sitio.
    pub fn reclama(&self) -> bool {
        self.abierta || self.pasajero.is_some()
    }

    /// Lo que ocupa plegada, en pixeles de pantalla.
    pub fn lugar(&self, s: &Sitio) -> RECT {
        let (w, h) = (self.ancho_plegada() * self.esc, ALTO * self.esc);
        let (x, y) = (s.centro as f64 - w / 2.0, if s.abajo { s.borde as f64 - h } else { s.borde as f64 });
        RECT { left: x as i32, top: y as i32, right: (x + w) as i32, bottom: (y + h) as i32 }
    }

    pub unsafe fn colocar(&mut self, s: Sitio) {
        if s == self.sitio {
            return;
        }
        self.sitio = s;
        if !s.visible && self.abierta {
            self.cerrar();
        }
        self.mostrar();
    }

    // ---- abrir y plegar ----

    pub unsafe fn abrir(&mut self, pagina: Option<u8>, teclado: bool) {
        if let Some(p) = pagina {
            self.pagina = p;
        }
        KillTimer(self.hwnd, R_ABRIR);
        if !self.abierta {
            self.abierta = true;
            self.res = None; // limpia el centinela `VerMas` usado mientras la isla estaba cerrada
            self.pasajero = None;
            let hoy = agenda::fecha_de(agenda::ahora().div_euclid(DIA));
            self.mes = (hoy.0, hoy.1);
            self.musica = Some(Musica::abrir(self.hwnd, MSG_MUSICA, (36.0 * self.esc).round() as usize, 10.0 * self.esc));
            SetTimer(self.hwnd, R_DATOS, DATOS_MS, null_mut());
        }
        self.preparar();
        if teclado {
            self.fija = true;
            self.foco = Some(Boton::Pagina(self.pagina));
            SetForegroundWindow(self.hwnd);
        }
        self.dibujar();
    }

    pub unsafe fn cerrar(&mut self) {
        if !self.abierta {
            return;
        }
        for r in [R_CERRAR, R_DATOS] {
            KillTimer(self.hwnd, r);
        }
        (self.abierta, self.fija, self.arrastre) = (false, false, false);
        (self.res, self.foco) = (None, None);
        (self.sonido, self.musica, self.equipo) = (None, None, None);
        self.pin = false;
        self.zonas.clear();
        self.campo.clear();
        self.cursor = 0;
        self.ajustar_pulso();
        self.dibujar();
    }

    /// Abre o cierra el medidor de picos segun si toca mostrar voz (abierta en Controles/Microfono, o plegada con micro activo y visible).
    unsafe fn ajustar_pulso(&mut self) {
        let voz_activa = self.sitio.visible && self.uso.as_ref().map_or(false, |u| !u.mudo && !u.apps.is_empty());
        let necesita = (self.abierta && self.pagina <= P_MICRO) || (!self.abierta && voz_activa);
        if necesita != self.micro.is_some() {
            self.micro = if necesita { Audio::abrir(MICRO) } else { None };
        }
        if necesita && self.micro.is_some() {
            SetTimer(self.hwnd, R_PULSO, PULSO_MS, null_mut());
        } else {
            KillTimer(self.hwnd, R_PULSO);
            self.nivel = 0;
            self.nivel_voz = 0;
        }
        if self.sitio.visible && !self.abierta && !self.hwnd.is_null() {
            SetTimer(self.hwnd, R_TECLA, TECLA_MS, null_mut());
        } else if !self.hwnd.is_null() {
            KillTimer(self.hwnd, R_TECLA);
        }
    }

    /// Abre lo que necesita la pagina de ahora y suelta lo demas.
    unsafe fn preparar(&mut self) {
        let sonido = self.pagina == P_CONTROLES;
        if sonido != self.sonido.is_some() {
            self.sonido = if sonido { Audio::abrir(SALIDA) } else { None };
        }
        self.ajustar_pulso();
        if self.pagina == P_NOTAS && self.nota <= agenda::ahora() {
            self.nota = (agenda::ahora() / 60 + 1) * 60;
        }
        self.primera = 0;
        self.fallo = "";
        if self.pagina == P_TRADU && self.campo != self.tradu.ahora.texto {
            self.campo = self.tradu.ahora.texto.clone();
            self.cursor = self.campo.chars().count();
        }
    }

    unsafe fn ir_a(&mut self, p: u8) {
        if p != self.pagina {
            self.pagina = p;
            self.campo.clear();
            self.cursor = 0;
            self.res = None;
            self.preparar();
        }
    }

    // ---- clima ----

    unsafe fn pedir_tiempo(&mut self, ms: u64) {
        let Some(c) = self.agenda.ciudad.clone() else { return };
        self.clima_ms = ms + REINTENTO_MS; // si llega, se alarga
        self.en_otro_hilo(move || {
            let t = clima::leer(&c);
            Respuesta::Tiempo(c, t)
        });
    }

    fn en_otro_hilo(&self, f: impl FnOnce() -> Respuesta + Send + 'static) {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static ACTIVOS: AtomicUsize = AtomicUsize::new(0);
        if ACTIVOS.try_update(Ordering::AcqRel, Ordering::Acquire, |n| (n < 6).then_some(n + 1)).is_err() {
            return;
        }
        struct Cuenta;
        impl Drop for Cuenta {
            fn drop(&mut self) {
                ACTIVOS.fetch_sub(1, Ordering::Release);
            }
        }
        let (sale, h) = (self.llega.clone(), self.hwnd as usize);
        if std::thread::Builder::new().spawn(move || {
            let _c = Cuenta;
            let r = f();
            sale.lock().unwrap_or_else(|e| e.into_inner()).push(r);
            unsafe { PostMessageW(h as HWND, MSG_TIEMPO, 0, 0) };
        }).is_err() {
            ACTIVOS.fetch_sub(1, Ordering::Release);
        }
    }

    fn poner_ciudad(&mut self, c: Ciudad) {
        (self.agenda.ciudad, self.tiempo, self.buscando, self.sin_red) = (Some(c), None, false, false);
        // Mientras se buscaba pudo irse a otra pestana: lo que se escriba alli no se toca.
        if self.pagina == P_CLIMA {
            self.campo.clear();
            self.cursor = 0;
        }
    }

    unsafe fn recibir(&mut self) {
        let v = std::mem::take(&mut *self.llega.lock().unwrap_or_else(|e| e.into_inner()));
        for r in v {
            match r {
                Respuesta::Tiempo(de, _) if self.agenda.ciudad.as_ref() != Some(&de) => {}
                Respuesta::Tiempo(_, Some(t)) => {
                    let ms = GetTickCount64();
                    (self.tiempo, self.tiempo_ms, self.clima_ms, self.sin_red) = (Some(t), ms, ms + CLIMA_MS, false);
                }
                Respuesta::Tiempo(..) => self.sin_red = true,
                Respuesta::Ciudad(Some(Some(c))) => {
                    self.poner_ciudad(c);
                    self.agenda.guardar();
                    self.pedir_tiempo(GetTickCount64());
                }
                Respuesta::Ciudad(r) => {
                    self.buscando = false;
                    if self.pagina == P_CLIMA {
                        self.fallo = if r.is_none() { "No hay conexión a internet" } else { "No conozco esa ciudad. Prueba con otra cercana." };
                    }
                }
                Respuesta::Abierto(bien) => {
                    if !bien && self.pagina == P_ESTANTE {
                        self.fallo = "No se pudo abrir: ¿sigue ahí?";
                    }
                }
                Respuesta::Captura(r) => {
                    self.guardando = false;
                    let (fallo, primera) = (self.fallo, self.primera);
                    match r {
                        Some(img) => {
                            self.cambiar_estante(|e| _ = e.agregar(&img));
                            self.dicho("Captura guardada");
                        }
                        None => self.fallo = "No se pudo guardar la captura",
                    }
                    if self.pagina == P_ESTANTE {
                        self.primera = 0;
                    } else {
                        (self.fallo, self.primera) = (fallo, primera); // se esta en otra pestana: lo suyo no se toca
                    }
                }
                Respuesta::Traduccion(de, r) => {
                    let otra = self.tradu.llego(de, r);
                    self.sube = 0;
                    if otra {
                        self.traducir(false);
                    }
                }
            }
        }
    }

    // ---- traductor ----

    /// Pide la traduccion de lo escrito, si se encendio y hace falta.
    unsafe fn traducir(&mut self, a_mano: bool) {
        KillTimer(self.hwnd, R_TRADU);
        if !self.agenda.traductor {
            return;
        }
        if let Some((e, pista)) = self.tradu.toca(a_mano) {
            let cache = self.tradu.cache.clone();
            self.en_otro_hilo(move || {
                let r = traductor::traducir(&e.texto, IDIOMAS[e.origen as usize].0, IDIOMAS[e.destino as usize].0, pista, &cache);
                Respuesta::Traduccion(e, r)
            });
        }
    }

    /// Cambio el campo de texto. En el traductor, se traduce en cuanto se deja de teclear un momento.
    unsafe fn cambio_campo(&mut self) {
        if self.pagina == P_TRADU {
            self.tradu.ahora.texto = self.campo.clone();
            if self.campo.trim().is_empty() {
                self.traducir(false); // nada que pedir: limpia la traduccion
            } else {
                SetTimer(self.hwnd, R_TRADU, TRADU_MS, null_mut());
            }
        }
    }

    /// Pone un texto entero en el traductor y lo traduce ya.
    unsafe fn poner_texto(&mut self, t: &str) {
        self.campo = t.chars().filter(|c| *c == '\n' || !c.is_control()).take(traductor::MAX_TEXTO).collect();
        self.cursor = self.campo.chars().count();
        self.tradu.ahora.texto = self.campo.clone();
        self.traducir(true);
    }

    /// Escribe en el campo lo que hay en el portapapeles, donde esta el cursor.
    unsafe fn pegar_en_campo(&mut self) {
        self.fallo = "";
        let Some((t, cortado)) = crate::portapapeles::leer_texto(8192) else {
            self.fallo = "No hay texto copiado";
            return;
        };
        let antes = self.campo.chars().count();
        let varias = self.pagina == P_TRADU;
        let t: Vec<char> = t.replace("\r\n", "\n").chars().map(|c| if c == '\t' || c == '\r' || c == '\n' && !varias { ' ' } else { c }).filter(|c| *c == '\n' || !c.is_control()).collect();
        let caben = self.tope().saturating_sub(antes);
        let mut v: Vec<char> = self.campo.chars().collect();
        let n = t.len().min(caben);
        v.splice(self.cursor..self.cursor, t[..n].iter().copied());
        self.cursor += n;
        self.campo = v.into_iter().collect();
        if cortado || n < t.len() {
            self.fallo = "No cabe entero: se recortó";
        }
        self.cambio_campo();
        if varias {
            self.traducir(true);
        }
    }

    fn tope(&self) -> usize {
        if self.pagina == P_TRADU { traductor::MAX_TEXTO } else { agenda::LETRAS }
    }

    /// Letras y renglones de lo escrito, y el primero que se ve: siempre a la vista el del cursor.
    fn escrito(&self, l: &mut Lienzo) -> (Vec<char>, Vec<(usize, usize)>, usize, usize) {
        let v: Vec<char> = self.campo.chars().collect();
        l.crudo = true;
        let r = l.renglones(&v, F_REG14, TW);
        l.crudo = false;
        let k = r.iter().rposition(|x| x.0 <= self.cursor).unwrap_or(0);
        (v, r, k, (k + 1).saturating_sub(RENGLONES))
    }

    /// Letra del renglon `k` mas cercana a `x`.
    fn letra_en(l: &mut Lienzo, v: &[char], (a, b): (usize, usize), x: f64) -> usize {
        l.crudo = true;
        let ancho = |n: usize| l.medir(&v[a..n].iter().collect::<String>(), F_REG14);
        // El hueco del final de un renglon cortado ya es del siguiente.
        let b = if b < v.len() && b > a && v[b - 1] == ' ' { b - 1 } else { b };
        let r = (a..=b).min_by(|p, q| (ancho(*p) - x).abs().total_cmp(&(ancho(*q) - x).abs())).unwrap_or(a);
        l.crudo = false;
        r
    }

    /// Lleva el cursor al renglon de arriba o de abajo, o a donde se pulso.
    fn mover_cursor(&mut self, a: Result<bool, (f64, f64)>) {
        let Some(mut l) = self.l.take() else { return };
        let (v, r, k, primero) = self.escrito(&mut l);
        let (k, x) = match a {
            Ok(arriba) => {
                l.crudo = true;
                let x = l.medir(&v[r[k].0..self.cursor].iter().collect::<String>(), F_REG14);
                (if arriba { k.saturating_sub(1) } else { (k + 1).min(r.len() - 1) }, x)
            }
            Err((x, y)) => ((primero + ((y - Y_ESCRITO) / ALTO_R).max(0.0) as usize).min(r.len() - 1), x - TX),
        };
        self.cursor = Self::letra_en(&mut l, &v, r[k], x);
        self.l = Some(l);
    }

    // ---- dibujo ----

    /// Lo que se ve plegada: hora, tiempo o temporizador, y microfono (0 nada, 1 en uso, 2 en silencio).
    fn resumen(&self) -> (String, Option<(u8, String)>, u8) {
        let extra = match self.reloj.marcha {
            Marcha::Quieto => self.tiempo.map(|t| (clima::que(t.codigo, t.dia).1, grados(t.grados))),
            _ => Some((I_CRONO, agenda::reloj(self.reloj.resta(unsafe { GetTickCount64() })))),
        };
        let voz = self.uso.as_ref().map_or(0, |u| if u.mudo { 2 } else { !u.apps.is_empty() as u8 });
        (agenda::hora(agenda::ahora()), extra, voz)
    }

    fn ancho_plegada(&self) -> f64 {
        let (hora, extra, voz) = self.resumen();
        let Some(l) = self.l.as_ref() else { return 120.0 };
        // Las cifras se miden todas como un 0: la pastilla no baila a cada segundo.
        let fijo = |s: &str| s.chars().map(|c| if c.is_ascii_digit() { '0' } else { c }).collect::<String>();
        let w = 28.0 + l.medir(&fijo(&hora), F_SEMI13) + extra.map_or(0.0, |e| 36.0 + l.medir(&fijo(&e.1), F_SEMI13)) + if voz > 0 { 28.0 } else { 0.0 };
        w.ceil()
    }

    fn destino(&self) -> Tam {
        match (&self.pasajero, self.abierta) {
            (_, true) => ABIERTA,
            (Some(p), _) if p.rapido => RAPIDO,
            (Some(p), _) if p.texto.is_some() => AVISO,
            (Some(_), _) => VOLUMEN,
            _ => (self.ancho_plegada(), ALTO),
        }
    }

    fn pista(&self) -> Option<Pista> {
        self.musica.as_ref().and_then(|m| m.pista())
    }

    /// Vuelve a dibujar si cambio algo de lo que muestra.
    unsafe fn dibujar(&mut self) {
        if self.l.is_none() {
            self.l = Lienzo::nuevo(ALTO as i32, ALTO as i32, self.esc); // para medir los textos
        }
        let a = self.destino();
        let nivel_plegada = if !self.abierta && self.uso.as_ref().map_or(false, |u| !u.mudo && !u.apps.is_empty()) { self.nivel_voz } else { 0 };
        let clave = if self.abierta { self.clave_abierta() } else { format!("{:?}{:?}{a:?}{}{}{}{}", self.pasajero.as_ref().map(|p| (&p.texto, p.icono, p.volumen)), self.resumen(), nivel_plegada, FONDO(), ACENTO(), crate::idioma::actual()) };
        let antes = std::mem::replace(&mut self.res_visto, self.res);
        if clave == self.clave {
            if self.abierta && antes != self.res {
                self.retocar(antes);
                self.presentar();
            }
            return;
        }
        self.clave = clave;
        if a != self.a {
            let ahora = GetTickCount64();
            (self.a, self.desde, self.ultimo_ms) = (a, ahora, ahora);
            self.animando = self.a_la_vista && crate::mezclador::animaciones();
            if self.animando {
                SetTimer(self.hwnd, R_CUADRO, CUADRO_MS, null_mut());
            } else {
                KillTimer(self.hwnd, R_CUADRO);
                self.forma = a;
                self.vel = (0.0, 0.0);
            }
        }
        self.pintar();
        self.presentar();
    }

    fn clave_abierta(&self) -> String {
        let comun = format!("{}{}{:?}{}{}{}", self.pagina, self.pin, self.foco, FONDO(), ACENTO(), crate::idioma::actual());
        let suyo = match self.pagina {
            P_CONTROLES => format!("{:?}{:?}{:?}{}{}{:?}", self.rueda.map(|r| r.0), self.sonido.as_ref().map(|s| (s.vol, s.mudo, s.hay())), self.uso, self.nivel, self.nivel_voz, self.pista().map(|p| (p.titulo.clone(), p.artista.clone(), p.suena, p.va(unsafe { GetTickCount64() }) / 1000, p.caratula.is_some()))),
            P_MICRO => format!("{:?}{}{}", self.micro.as_ref().map(|m| (m.mudo, m.dispositivo.clone(), m.canales.iter().map(|c| (c.nombre.clone(), c.mudo)).collect::<Vec<_>>())), self.nivel, self.nivel_voz),
            P_CALENDARIO => format!("{:?}{}{}", self.mes, agenda::ahora() / DIA, self.agenda.lista.len()),
            P_CLIMA => format!("{}{:?}{:?}{}{}{}{}", self.sin_red, self.tiempo, self.agenda.ciudad, self.campo, self.cursor, self.buscando, self.fallo),
            P_RELOJ => format!("{:?}{}", self.reloj.marcha, agenda::reloj(self.reloj.resta(unsafe { GetTickCount64() }))),
            P_NOTAS => format!("{}{}{}{:?}{}{}{}", self.campo, self.cursor, self.nota, self.agenda.lista, self.primera, self.fallo, agenda::ahora()),
            P_ESTANTE => format!("{:?}{}{}", self.estante.items, self.primera, self.fallo),
            P_PORTA => format!("{:?}{}{}", self.porta.items, self.primera, self.fallo),
            P_TRADU => format!("{}{}{}{:?}{}{:?}{}{:?}{}", self.agenda.traductor, self.campo, self.cursor, (self.tradu.ahora.origen, self.tradu.ahora.destino), self.tradu.salida, (&self.tradu.detectado, &self.tradu.entendido), self.tradu.esperando, self.tradu.fallo, self.sube) + self.fallo,
            _ => format!("{:?}", self.equipo.map(|q| [q.cpu, q.grados, q.memoria, q.gpu, q.disco, q.red / 104_857.6].map(|v| v.round()))),
        };
        comun + &suyo
    }

    /// Solo cambio el boton que tiene el raton encima: se redibujan el de antes y el de ahora. Queda igual que con `pintar`.
    unsafe fn retocar(&mut self, antes: Option<Boton>) {
        let Some(mut l) = self.l.take() else { return };
        let mut trozos: Vec<_> = self.zonas.iter().filter(|z| Some(z.b) == antes || Some(z.b) == self.res).map(|z| match z.b {
            Boton::Pagina(_) | Boton::Fijar if z.x >= 398.0 => (120.0, 0.0, ABIERTA.0 - 120.0, ABIERTA.1), // riel derecho y su rotulo a la izquierda
            _ => (z.x - 8.0, z.y - 8.0, z.w + 16.0, z.h + 16.0),
        }).collect();
        trozos.dedup();
        for t in trozos {
            l.pegar(&self.contenido, 0.0, 0.0, ABIERTA.0, ABIERTA.1);
            l.recortar(Some(t));
            l.fondo(FONDO());
            l.brillo(ABIERTA.0 - 50.0, -10.0, 190.0, ACENTO_2(), if oscuro() { 0.08 } else { 0.06 });
            let mut p = Pluma { l: &mut l, z: Vec::new(), res: self.res, foco: self.foco };
            self.pagina_actual(&mut p);
            p.l.filo(0.0, 0.0, ABIERTA.0, ABIERTA.1, 24.0);
            self.zonas = p.z;
            l.recortar(None);
            self.contenido = l.copiar(0.0, 0.0, ABIERTA.0, ABIERTA.1);
        }
        self.l = Some(l);
    }

    /// Dibuja entero lo que toca, sin recortar.
    unsafe fn pintar(&mut self) {
        // Mientras cambia de tamano hace falta sitio para los dos.
        let (w, h) = if self.animando || self.abierta { ABIERTA } else { self.a };
        let (pw, ph) = ((w * self.esc).round() as i32, (h * self.esc).round() as i32);
        if self.l.as_ref().map_or(true, |l| (l.ancho, l.alto) != (pw, ph)) {
            self.l = Lienzo::nuevo(w as i32, h as i32, self.esc);
        }
        let Some(mut l) = self.l.take() else { return };
        l.limpiar(FONDO());
        if self.abierta {
            l.brillo(w - 50.0, -10.0, 190.0, ACENTO_2(), if oscuro() { 0.08 } else { 0.06 });
        }
        let mut p = Pluma { l: &mut l, z: Vec::new(), res: self.res, foco: self.foco };
        if self.abierta {
            self.pagina_actual(&mut p);
        } else {
            self.pequena(&mut p, ((w - self.a.0) / 2.0, if self.sitio.abajo { h - self.a.1 } else { 0.0 }));
        }
        if self.abierta {
            p.l.filo(0.0, 0.0, w, h, 24.0);
        }
        self.zonas = p.z;
        self.contenido = l.copiar(0.0, 0.0, w, h);
        self.l = Some(l);
    }

    fn pequena(&self, p: &mut Pluma, (x, y): (f64, f64)) {
        if let Some(q) = &self.pasajero {
            let c = color_de(q.color);
            if let Some((titulo, texto)) = &q.texto {
                if q.rapido {
                    p.sello(q.icono, x + 7.0, y + 7.0, 30.0, 15.0, c);
                    p.l.texto_corto(x + 47.0, y + 5.0, titulo, F_SEMI13, TEXTO(), 204.0);
                    p.l.texto_corto(x + 47.0, y + 23.0, texto, F_REG11, SEC(), 204.0);
                } else {
                    p.sello(q.icono, x + 10.0, y + 10.0, 36.0, 18.0, c);
                    p.l.texto_corto(x + 58.0, y + 9.0, titulo, F_SEMI14, TEXTO(), 240.0);
                    p.l.texto_corto(x + 58.0, y + 29.0, texto, F_REG12, SEC(), 240.0);
                }
            } else {
                let mudo = q.color == 2;
                let que = if mudo { t("Silencio").to_string() } else { cifra(format!("{:.0} %", q.volumen * 100.0)) };
                crate::piezas::barra_gruesa(p.l, (x + 5.0, y + 5.0, 278.0, 38.0, 19.0), q.volumen as f64, mudo, false, |l, tinta, _| {
                    l.icono(q.icono, x + 18.0, y + 14.0, if mudo { c } else { tinta });
                    l.texto(x + 268.0, y + 14.0, &que, F_SEMI14, if mudo { c } else { tinta }, true);
                });
            }
            return;
        }
        let (hora, extra, voz) = self.resumen();
        p.l.borde(x + 0.5, y + 0.5, self.a.0 - 1.0, self.a.1 - 1.0, (self.a.1 - 1.0) / 2.0, if voz > 0 { color_de(voz) } else { ACENTO() }, if voz > 0 { 0.70 } else { 0.38 });
        p.l.texto(x + 14.0, y + 7.0, &hora, F_SEMI13, TEXTO(), false);
        let mut cx = x + 14.0 + p.l.medir(&hora, F_SEMI13);
        if let Some((icono, texto)) = extra {
            p.l.icono_de(icono, cx + 12.0, y + 7.5, 17.0, ACENTO_TXT());
            p.l.texto(cx + 34.0, y + 7.0, &texto, F_SEMI13, TEXTO(), false);
            cx += 34.0 + p.l.medir(&texto, F_SEMI13);
        }
        if voz > 0 {
            let _ = cx;
            let (mx, my) = (x + self.a.0 - 29.0, y + 7.5);
            if voz == 2 {
                p.l.icono_de(I_MICRO_MUDO, mx, my, 17.0, color_de(2));
            } else {
                let k = (self.nivel_voz.min(16) as f64) / 16.0;
                let base = if oscuro() { mezcla(FONDO(), BLANCO, 0.78) } else { SEC() };
                let lleno = mezcla(USO(), rgb(74, 222, 128), k);
                p.l.icono_nivel(I_MICRO, mx, my, 17.0, base, lleno, k);
            }
        }
    }

    fn pagina_actual(&self, p: &mut Pluma) {
        match self.pagina {
            P_CONTROLES => self.controles(p),
            P_MICRO => self.pagina_micro(p),
            P_CALENDARIO => self.calendario(p),
            P_CLIMA => self.pagina_clima(p),
            P_RELOJ => self.temporizador(p),
            P_NOTAS => self.recordatorios(p),
            P_ESTANTE => self.pagina_estante(p),
            P_PORTA => self.pagina_porta(p),
            P_TRADU => self.pagina_tradu(p),
            _ => self.pagina_equipo(p),
        }
        // Las diez paginas en un riel 2x5 a la derecha (botones circulares de 28 px), y la chincheta debajo.
        p.ficha(402.0, 14.0, 66.0, 156.0, 18.0);
        let mut rotulo = None;
        for (i, (nombre, icono)) in PAGINAS.iter().enumerate() {
            let (col, row) = (i % 2, i / 2);
            let (x, y) = (406.0 + 30.0 * col as f64, 18.0 + 30.0 * row as f64);
            let (b, sel) = (Boton::Pagina(i as u8), self.pagina == i as u8);
            if sel {
                p.l.realce(x, y, 28.0, 28.0, 14.0);
            } else if p.res == Some(b) {
                p.l.rrect(x, y, 28.0, 28.0, 14.0, CARBON(), 0.10);
            }
            let icono = if i as u8 == P_CLIMA { self.tiempo.map_or(*icono, |t| clima::que(t.codigo, t.dia).1) } else { *icono };
            p.l.icono_de(icono, x + 6.0, y + 6.0, 16.0, if sel { CARBON_FIJO } else { SEC() });
            p.zona((x, y, 28.0, 28.0), 14.0, b);
            if p.res == Some(b) || p.foco == Some(b) {
                rotulo = Some((*nombre, y + 14.0));
            }
        }
        let b = Boton::Fijar;
        p.l.rrect(402.0, 178.0, 66.0, 30.0, 15.0, if self.pin { ACENTO() } else { TARJ() }, 1.0);
        if p.res == Some(b) {
            p.l.rrect(402.0, 178.0, 66.0, 30.0, 15.0, if self.pin { 0xFF_FFFF } else { CARBON() }, if self.pin { 0.18 } else { 0.10 });
        }
        p.l.icono_de(I_FIJAR, 427.0, 185.0, 16.0, if self.pin { CARBON_FIJO } else { SEC() });
        p.zona((402.0, 178.0, 66.0, 30.0), 15.0, b);
        if p.res == Some(b) || p.foco == Some(b) {
            rotulo = Some((if self.pin { "Soltar" } else { "Dejar abierta" }, 193.0));
        }
        // El nombre de la que se senala, a la izquierda del riel: los iconos solos no bastan.
        if let Some((nombre, cy)) = rotulo {
            let w = p.l.medir(nombre, F_REG12) + 20.0;
            let x = (394.0 - w).max(12.0);
            let y = (cy - 12.0).clamp(14.0, 208.0 - 24.0);
            p.l.rrect(x, y, w, 24.0, 12.0, TEXTO(), 1.0);
            p.l.texto(x + 10.0, y + 4.0, nombre, F_REG12, FONDO(), false);
        }
    }

    fn controles(&self, p: &mut Pluma) {
        for y in [78.0, 140.0] {
            p.ficha(20.0, y, 370.0, 54.0, 16.0);
        }
        // Volumen
        let (vol, mudo, hay) = self.sonido.as_ref().map_or((0.0, false, false), |s| (s.vol as f64, s.mudo, s.hay()));
        let que = if !hay { t("Sin salida de sonido").to_string() } else if mudo { t("Silencio").to_string() } else { cifra(format!("{:.0} %", vol * 100.0)) };
        let (x, y, w, h, r) = LINEA;
        crate::piezas::barra_gruesa(p.l, LINEA, vol, mudo, p.res == Some(Boton::Nivel) || self.arrastre, |l, c, d| {
            l.icono(if mudo { I_SILENCIO } else { I_VOLUMEN }, x + 16.0, y + 17.0, if mudo { MUDO() } else { c });
            l.texto(x + 46.0, y + 18.0, "Volumen", F_SEMI13, c, false);
            l.texto(x + w - 18.0, y + 17.0, &que, F_SEMI14, if mudo { d } else { c }, true);
        });
        p.zona((x, y, w, h), r, Boton::Nivel);
        let c = if mudo { MUDO() } else { SEC() };
        p.l.rrect(340.0, y, 50.0, h, r, if mudo { MUDO() } else { TARJ() }, if mudo { 0.20 } else { 1.0 });
        if p.res == Some(Boton::Mudo(SALIDA)) {
            p.l.rrect(340.0, y, 50.0, h, r, CARBON(), 0.10);
        }
        p.l.icono(if mudo { I_SILENCIO } else { I_VOLUMEN }, 355.0, y + 17.0, c);
        p.zona((340.0, y, 50.0, h), r, Boton::Mudo(SALIDA));
        // Microfono
        let uso = self.uso.clone().unwrap_or_default();
        let c = color_de(if uso.mudo { 2 } else if uso.apps.is_empty() { 0 } else { 1 });
        let b = Boton::Pagina(P_MICRO);
        p.l.sello(28.0, 87.0, 36.0, 12.0, Some(c));
        if p.res == Some(b) {
            p.l.rrect(28.0, 87.0, 36.0, 36.0, 12.0, c, 0.14);
        }
        if uso.mudo {
            p.l.icono(I_MICRO_MUDO, 36.0, 95.0, c);
        } else if !uso.apps.is_empty() {
            let k = (self.nivel_voz.min(16) as f64) / 16.0;
            let base = if oscuro() { mezcla(FONDO(), BLANCO, 0.78) } else { SEC() };
            let lleno = mezcla(USO(), rgb(74, 222, 128), k);
            p.l.icono_nivel(I_MICRO, 36.0, 95.0, 20.0, base, lleno, k);
        } else {
            p.l.icono(I_MICRO, 36.0, 95.0, c);
        }
        p.z.push(Zona { x: 28.0, y: 87.0, w: 36.0, h: 36.0, b });
        p.l.texto(76.0, 86.0, "Micrófono", F_SEMI13, TEXTO(), false);
        let oyen = !uso.mudo && !uso.apps.is_empty();
        p.l.texto_corto(76.0, 105.0, &uso.texto(), F_REG12, if uso.mudo { MUDO() } else { SEC() }, if oyen { 168.0 } else { 200.0 });
        if oyen {
            self.medidor(p, 252.0, 112.0);
        }
        if uso.hay {
            p.boton((284.0, 89.0, 94.0, 32.0), if uso.mudo { "Abrir" } else { "Silenciar" }, uso.mudo, Boton::Mudo(MICRO));
        }
        // Musica
        let Some(m) = self.pista() else {
            p.sello(I_MUSICA, 28.0, 149.0, 36.0, 10.0, SEC());
            p.l.texto(76.0, 148.0, "No hay nada sonando", F_SEMI13, TEXTO(), false);
            p.l.texto_corto(76.0, 167.0, "Pon música o un video y lo controlas aquí", F_REG12, SEC(), 304.0);
            return;
        };
        let lado = (36.0 * self.esc).round() as usize;
        // La tarjeta toma algo del color de la caratula; con la rueda encima, se llena con el volumen del programa.
        if let Some(v) = m.caratula.as_ref() {
            p.l.rrect(20.0, 140.0, 370.0, 54.0, 16.0, crate::piezas::medio(v), 0.18);
        }
        if let Some((v, _)) = self.rueda {
            let corte = 20.0 + 370.0 * v as f64;
            let vacia = p.l.copiar(corte, 140.0, 390.0 - corte, 54.0);
            p.l.rrect(20.0, 140.0, 370.0, 54.0, 16.0, ACENTO(), 0.26);
            p.l.pegar(&vacia, corte, 140.0, 390.0 - corte, 54.0);
        }
        match m.caratula.as_ref().filter(|v| v.len() == lado * lado) {
            Some(v) => p.l.imagen(v, lado, 28.0, 149.0),
            None => p.sello(I_MUSICA, 28.0, 149.0, 36.0, 10.0, ACENTO_TXT()),
        }
        p.l.texto_corto(76.0, 145.0, &m.titulo, F_SEMI13, TEXTO(), 180.0);
        let debajo = match self.rueda {
            Some((v, _)) => format!("{}: {}", m.programa, cifra(format!("{:.0} %", v * 100.0))),
            None if m.artista.is_empty() => m.programa.clone(),
            None => m.artista.clone(),
        };
        p.l.texto_corto(76.0, 163.0, &debajo, F_REG12, SEC(), 180.0);
        if m.dura > 0 {
            p.barra(76.0, 183.0, 180.0, 3.0, m.va(unsafe { GetTickCount64() }) as f64 / m.dura as f64, ACENTO());
            if m.mover {
                p.zona((76.0, 179.0, 180.0, 11.0), 4.0, Boton::Pista);
            }
        }
        if m.anterior {
            p.icono(I_ANTERIOR, (264.0, 151.0, 32.0, 32.0), TEXTO(), Boton::Anterior);
        }
        if m.alternar {
            p.l.realce(302.0, 149.0, 36.0, 36.0, 18.0);
            if p.res == Some(Boton::Pausa) {
                p.l.rrect(302.0, 149.0, 36.0, 36.0, 18.0, 0xFF_FFFF, 0.18);
            }
            p.l.icono(if m.suena { I_PAUSA } else { I_PLAY }, 310.0, 157.0, CARBON_FIJO);
            p.zona((302.0, 149.0, 36.0, 36.0), 18.0, Boton::Pausa);
        }
        if m.siguiente {
            p.icono(I_SIGUIENTE, (344.0, 151.0, 32.0, 32.0), TEXTO(), Boton::Siguiente);
        }
    }

    /// Cuatro barras que suben con la voz.
    fn medidor(&self, p: &mut Pluma, x: f64, base: f64) {
        for i in 0..4u8 {
            let h = 5.0 + 3.0 * i as f64;
            p.l.rrect(x + 5.0 * i as f64, base - h, 3.0, h, 1.5, if i < self.nivel { USO() } else { PISTA() }, 1.0);
        }
    }

    fn pagina_micro(&self, p: &mut Pluma) {
        let Some(m) = self.micro.as_ref().filter(|m| m.hay()) else {
            p.sello(I_MICRO, 183.0, 48.0, 44.0, 14.0, SEC());
            p.l.texto_centrado(205.0, 106.0, "No hay micrófono", F_SEMI14, TEXTO());
            p.l.texto_centrado(205.0, 128.0, "Conecta uno y aparecerá aquí", F_REG12, SEC());
            return;
        };
        let c = color_de(if m.mudo { 2 } else if m.canales.is_empty() { 0 } else { 1 });
        p.sello(if m.mudo { I_MICRO_MUDO } else { I_MICRO }, 20.0, 16.0, 44.0, 14.0, c);
        p.l.texto(76.0, 17.0, if m.mudo { "Silenciado" } else if m.canales.is_empty() { "Listo" } else { "En uso" }, F_SEMI14, TEXTO(), false);
        p.l.texto_corto(76.0, 38.0, &m.dispositivo, F_REG12, SEC(), 160.0);
        p.boton((258.0, 20.0, 132.0, 36.0), if m.mudo { "Abrir micrófono" } else { "Silenciar todo" }, true, Boton::Mudo(MICRO));
        p.l.texto(20.0, 73.0, "LO ESTÁN USANDO", F_REG11, SEC(), false);
        if m.canales.is_empty() {
            p.ficha(20.0, 94.0, 370.0, 98.0, 16.0);
            p.l.texto_centrado(205.0, 122.0, "Nadie lo está usando", F_SEMI14, TEXTO());
            p.l.texto_centrado(205.0, 144.0, "Cuando una aplicación lo abra, la verás aquí", F_REG12, SEC());
            return;
        }
        if !m.mudo {
            self.medidor(p, 370.0, 86.0);
        }
        for (i, k) in m.canales.iter().take(3).enumerate() {
            let y = 94.0 + 34.0 * i as f64;
            p.ficha(20.0, y, 370.0, 30.0, 10.0);
            p.l.circulo(35.0, y + 15.0, 3.5, if k.mudo { MUDO() } else { USO() });
            p.l.texto_corto(48.0, y + 6.0, &k.nombre, F_SEMI13, TEXTO(), 210.0);
            let b = Boton::App(i);
            if p.res == Some(b) {
                p.l.rrect(284.0, y + 2.0, 104.0, 26.0, 8.0, CARBON(), 0.09);
            }
            p.l.texto(376.0, y + 6.0, if k.mudo { "Abrir" } else { "Silenciar" }, F_SEMI13, ACENTO_TXT(), true);
            p.zona((284.0, y + 2.0, 104.0, 26.0), 8.0, b);
        }
    }

    fn calendario(&self, p: &mut Pluma) {
        let hoy = agenda::ahora().div_euclid(DIA);
        let (a, m) = self.mes;
        let este = agenda::fecha_de(hoy);
        p.l.rrect(20.0, 16.0, 108.0, 180.0, 20.0, ACENTO(), 0.20);
        p.l.texto_centrado(74.0, 27.0, &mayuscula(&agenda::fecha(agenda::dia_de(a, m, 1), "MMMM")), F_SEMI14, ACENTO_TXT());
        p.l.texto_centrado(74.0, 46.0, &a.to_string(), F_REG12, SEC());
        p.l.texto_centrado(74.0, 62.0, &este.2.to_string(), F_SEMI44, TEXTO());
        p.l.texto_centrado(74.0, 124.0, &mayuscula(&agenda::fecha(hoy, "dddd")), F_REG14, TEXTO());
        for (x, d, s) in [(32.0, -1, "‹"), (80.0, 1, "›")] {
            let b = Boton::Mes(d);
            p.l.rrect(x, 156.0, 36.0, 30.0, 10.0, CARBON(), if p.res == Some(b) { 0.16 } else { 0.07 });
            p.l.texto_centrado(x + 18.0, 155.0, s, F_SEMI20, TEXTO());
            p.zona((x, 156.0, 36.0, 30.0), 10.0, b);
        }
        let lunes = agenda::primer_dia();
        let ini = agenda::hoja(a, m, lunes);
        for i in 0..7 {
            let d = agenda::fecha(ini + i, "ddd").chars().next().map_or(String::new(), |c| c.to_uppercase().collect());
            p.l.texto_centrado(158.0 + 36.0 * i as f64, 14.0, &d, F_REG11, SEC());
        }
        for i in 0..42 {
            let (dia, x, y) = (ini + i, 158.0 + 36.0 * (i % 7) as f64, 36.0 + 27.0 * (i / 7) as f64);
            let (_, mm, d) = agenda::fecha_de(dia);
            let b = Boton::Dia(dia);
            if dia == hoy {
                p.l.rrect(x - 14.0, y - 2.0, 28.0, 24.0, 12.0, ACENTO(), 1.0);
            } else if p.res == Some(b) {
                p.l.rrect(x - 14.0, y - 2.0, 28.0, 24.0, 12.0, CARBON(), 0.12);
            }
            let c = if dia == hoy { CARBON_FIJO } else if mm == m { TEXTO() } else { TENUE() };
            p.l.texto_centrado(x, y + 1.0, &d.to_string(), if dia == hoy { F_SEMI13 } else { F_REG12 }, c);
            if self.agenda.lista.iter().any(|r| r.cuando.div_euclid(DIA) == dia) {
                p.l.circulo(x, y + 18.5, 1.6, if dia == hoy { CARBON_FIJO } else { ACENTO_TXT() });
            }
            p.zona((x - 16.0, y - 2.0, 32.0, 24.0), 12.0, b);
        }
    }

    fn pagina_clima(&self, p: &mut Pluma) {
        let Some(c) = &self.agenda.ciudad else {
            p.l.texto(20.0, 16.0, "¿En qué ciudad estás?", F_SEMI16, TEXTO(), false);
            p.l.texto(20.0, 42.0, "Viene apagado. Al buscar, Ascua envía el nombre de la ciudad a", F_REG12, SEC(), false);
            p.l.texto(20.0, 59.0, "Open-Meteo y luego pide el tiempo cada media hora. Nada más.", F_REG12, SEC(), false);
            p.campo((20.0, 88.0, 262.0, 38.0), &self.campo, self.cursor, "Escribe tu ciudad");
            p.boton((294.0, 89.0, 96.0, 36.0), if self.buscando { "Buscando…" } else { "Buscar" }, true, Boton::Buscar);
            if !self.fallo.is_empty() {
                p.l.texto(20.0, 136.0, self.fallo, F_REG12, MUDO(), false);
            }
            p.l.texto(20.0, 178.0, "Datos del tiempo: Open-Meteo.com", F_REG11, TENUE(), false);
            return;
        };
        p.l.texto_corto(20.0, 14.0, &c.nombre, F_SEMI14, TEXTO(), 200.0);
        p.boton((20.0, 164.0, 122.0, 32.0), "Cambiar ciudad", false, Boton::CambiarCiudad);
        p.icono(I_QUITAR, (150.0, 164.0, 32.0, 32.0), SEC(), Boton::QuitarCiudad);
        let Some(q) = self.tiempo else {
            p.l.texto_corto(20.0, 84.0, if self.sin_red { "Sin conexión: se intentará de nuevo" } else { "Consultando el tiempo…" }, F_REG14, SEC(), 350.0);
            return;
        };
        let (nombre, icono) = clima::que(q.codigo, q.dia);
        p.l.icono_de(icono, 18.0, 45.0, 46.0, ACENTO_TXT());
        p.l.texto(76.0, 34.0, &grados(q.grados), F_SEMI44, TEXTO(), false);
        p.l.texto(20.0, 104.0, nombre, F_SEMI14, TEXTO(), false);
        p.l.texto(20.0, 126.0, &format!("{} {}   {} {}", t("Máx."), grados(q.max), t("Mín."), grados(q.min)), F_REG12, SEC(), false);
        for (i, (k, v)) in [("Viento", format!("{:.0} km/h", q.viento)), ("Sensación", grados(q.sensacion)), ("Humedad", cifra(format!("{:.0} %", q.humedad)))].into_iter().enumerate() {
            let y = 16.0 + 61.0 * i as f64;
            p.ficha(234.0, y, 156.0, 54.0, 14.0);
            p.l.texto(248.0, y + 8.0, k, F_REG12, SEC(), false);
            p.l.texto(248.0, y + 25.0, &v, F_SEMI14, TEXTO(), false);
        }
    }

    fn temporizador(&self, p: &mut Pluma) {
        let ms = unsafe { GetTickCount64() };
        let resta = self.reloj.resta(ms);
        p.l.texto_centrado(205.0, 26.0, &agenda::reloj(resta), F_SEMI44, TEXTO());
        let total = (self.reloj.minutos * 60_000) as f64;
        p.barra(60.0, 106.0, 290.0, 6.0, resta as f64 / total, ACENTO());
        if self.reloj.marcha == Marcha::Quieto {
            for (x, d, s) in [(60.0, -1, "−"), (310.0, 1, "+")] {
                let b = Boton::Minutos(d);
                p.l.circulo(x + 20.0, 54.0, 20.0, PISTA());
                if p.res == Some(b) {
                    p.l.rrect(x, 34.0, 40.0, 40.0, 20.0, CARBON(), 0.10);
                }
                p.l.texto_centrado(x + 20.0, 39.0, s, F_SEMI20, TEXTO());
                p.zona((x, 34.0, 40.0, 40.0), 20.0, b);
            }
            p.boton((125.0, 140.0, 160.0, 40.0), "Empezar", true, Boton::Marcha);
        } else {
            let corre = matches!(self.reloj.marcha, Marcha::Corre(_));
            p.boton((60.0, 140.0, 139.0, 40.0), if corre { "Pausar" } else { "Seguir" }, true, Boton::Marcha);
            p.boton((211.0, 140.0, 139.0, 40.0), "Quitar", false, Boton::Parar);
        }
    }

    /// Cuantos recordatorios caben: tres, o dos y el boton para ver los demas.
    fn a_la_vista(&self) -> usize {
        if self.agenda.lista.len() > 3 { 2 } else { 3 }
    }

    fn recordatorios(&self, p: &mut Pluma) {
        let ahora = agenda::ahora();
        p.campo((20.0, 14.0, 370.0, 38.0), &self.campo, self.cursor, "¿Qué quieres recordar?");
        let paso = |p: &mut Pluma, x: f64, w: f64, texto: &str, f: fn(i8) -> Boton| {
            p.l.rrect(x, 60.0, w, 34.0, 10.0, PISTA(), 1.0);
            p.l.texto_centrado(x + w / 2.0, 68.0, texto, F_SEMI13, TEXTO());
            for (bx, d, s) in [(x, -1, "‹"), (x + w - 28.0, 1, "›")] {
                if p.res == Some(f(d)) {
                    p.l.rrect(bx + 2.0, 62.0, 24.0, 30.0, 8.0, CARBON(), 0.12);
                }
                p.l.texto_centrado(bx + 14.0, 61.0, s, F_SEMI20, SEC());
                p.zona((bx, 60.0, 28.0, 34.0), 10.0, f(d));
            }
        };
        let dia = self.nota.div_euclid(DIA);
        let nombre = match dia - ahora.div_euclid(DIA) {
            0 => t("Hoy").to_string(),
            1 => t("Mañana").to_string(),
            _ => agenda::fecha(dia, "ddd d MMM"),
        };
        paso(p, 20.0, 142.0, &nombre, Boton::NotaDia);
        paso(p, 170.0, 130.0, &agenda::hora(self.nota), Boton::NotaHora);
        p.boton((308.0, 60.0, 82.0, 34.0), "Añadir", true, Boton::Anadir);
        let n = self.agenda.lista.len();
        if !self.fallo.is_empty() || n == 0 {
            p.l.texto_corto(20.0, 106.0, if self.fallo.is_empty() { "Escribe algo, elige cuándo y Ascua te avisa a esa hora." } else { self.fallo }, F_REG12, if self.fallo.is_empty() { SEC() } else { MUDO() }, 370.0);
            return;
        }
        for (k, (i, r)) in self.agenda.lista.iter().enumerate().skip(self.primera).take(self.a_la_vista()).enumerate() {
            let y = 102.0 + 33.0 * k as f64;
            p.ficha(20.0, y, 370.0, 29.0, 10.0);
            let c = if r.cuando <= ahora { MUDO() } else { ACENTO_TXT() };
            p.l.texto_corto(32.0, y + 6.0, &cuando(r.cuando, ahora), F_SEMI13, c, 142.0);
            p.l.texto_corto(182.0, y + 6.0, &r.texto, F_REG12, TEXTO(), 172.0);
            p.icono(I_QUITAR, (358.0, y + 1.0, 30.0, 27.0), SEC(), Boton::Quitar(i));
        }
        if n > 3 {
            let quedan = n.saturating_sub(self.primera + 2);
            let texto = if quedan > 0 { t("Ver {n} más").replace("{n}", &quedan.to_string()) } else { t("Volver al primero").to_string() };
            p.boton((20.0, 168.0, 370.0, 29.0), &texto, false, Boton::VerMas);
        }
    }

    /// Titulo, linea de debajo (o el ultimo aviso) y los dos botones de una lista.
    fn cabecera(&self, p: &mut Pluma, titulo: &str, debajo: &str, (hacer, poner): (&str, Boton), vaciar: Option<Boton>) {
        p.l.texto(20.0, 12.0, titulo, F_SEMI14, TEXTO(), false);
        let (texto, c) = if self.fallo.is_empty() { (debajo, SEC()) } else { (self.fallo, if BIEN.contains(&self.fallo) { USO() } else { MUDO() }) };
        p.l.texto_corto(20.0, 32.0, texto, F_REG12, c, if vaciar.is_some() { 192.0 } else { 280.0 });
        if let Some(b) = vaciar {
            p.boton((222.0, 14.0, 78.0, 32.0), "Vaciar", false, b);
        }
        p.boton((308.0, 14.0, 82.0, 32.0), hacer, true, poner);
    }

    /// Que elementos de una lista de `n` se ven: cuatro, o tres y el boton para seguir.
    fn tanda(&self, n: usize) -> std::ops::Range<usize> {
        if n <= 4 { 0..n } else { self.primera..(self.primera + 3).min(n) }
    }

    fn ver_mas(&self, p: &mut Pluma, n: usize) {
        if n > 4 {
            let quedan = n.saturating_sub(self.primera + 3);
            let texto = if quedan > 0 { t("Ver {n} más").replace("{n}", &quedan.to_string()) } else { t("Volver al primero").to_string() };
            p.boton((20.0, 165.0, 370.0, 32.0), &texto, false, Boton::VerMas);
        }
    }

    fn vacia(&self, p: &mut Pluma, icono: u8, a: &str, b: &str) {
        p.ficha(20.0, 54.0, 370.0, 143.0, 16.0);
        p.sello(icono, 183.0, 70.0, 44.0, 14.0, ACENTO_TXT());
        p.l.texto_centrado(205.0, 126.0, a, F_SEMI14, TEXTO());
        p.l.texto_centrado(205.0, 148.0, b, F_REG12, SEC());
    }

    fn pagina_estante(&self, p: &mut Pluma) {
        let n = self.estante.items.len();
        let debajo = t("{n} de {m} guardados").replace("{n}", &n.to_string()).replace("{m}", &crate::estante::MAX_ARCHIVOS.to_string());
        self.cabecera(p, "Estante", &debajo, ("Pegar", Boton::EstantePegar), (n > 0).then_some(Boton::EstanteLimpiar));
        if n == 0 {
            return self.vacia(p, 46, "Archivos y capturas a mano", "Cópialos en cualquier sitio y pulsa Pegar");
        }
        for (k, i) in self.tanda(n).enumerate() {
            let y = 54.0 + 37.0 * k as f64;
            p.fila(y, 334.0, Boton::EstanteAbrir(i));
            p.ajeno(32.0, y + 7.0, crate::estante::nombre(&self.estante.items[i]), F_SEMI13, TEXTO(), 312.0);
            p.icono(I_QUITAR, (357.0, y + 2.0, 30.0, 28.0), SEC(), Boton::EstanteQuitar(i));
        }
        self.ver_mas(p, n);
    }

    fn pagina_porta(&self, p: &mut Pluma) {
        let n = self.porta.items.len();
        let debajo = t("{n} de {m}. Se borra al salir").replace("{n}", &n.to_string()).replace("{m}", &crate::portapapeles::MAX_TEXTOS.to_string());
        self.cabecera(p, "Portapapeles", &debajo, ("Guardar", Boton::PortaCapturar), (n > 0).then_some(Boton::PortaLimpiar));
        if n == 0 {
            return self.vacia(p, I_PORTA, "Guarda lo que copias", "Copia un texto y pulsa Guardar. Solo queda en memoria");
        }
        for (k, i) in self.tanda(n).enumerate() {
            let y = 54.0 + 37.0 * k as f64;
            p.fila(y, 302.0, Boton::PortaCopiar(i));
            p.ajeno(32.0, y + 8.0, &crate::portapapeles::resumen(&self.porta.items[i]), F_REG12, TEXTO(), 280.0);
            p.icono(I_TRADU, (325.0, y + 2.0, 30.0, 28.0), ACENTO_TXT(), Boton::PortaTraducir(i));
            p.icono(I_QUITAR, (357.0, y + 2.0, 30.0, 28.0), SEC(), Boton::PortaQuitar(i));
        }
        self.ver_mas(p, n);
    }

    fn pagina_tradu(&self, p: &mut Pluma) {
        if !self.agenda.traductor {
            p.l.texto(20.0, 16.0, "Traductor", F_SEMI16, TEXTO(), false);
            for (i, x) in ["Viene apagado. Lo que escribas o pegues aquí se envía a", "MyMemory, un servicio gratuito y sin cuenta que guarda", "los textos que recibe."].iter().enumerate() {
                p.l.texto(20.0, 44.0 + 17.0 * i as f64, x, F_REG12, SEC(), false);
            }
            p.l.texto(20.0, 103.0, "No escribas contraseñas ni datos privados.", F_SEMI13, TEXTO(), false);
            p.boton((20.0, 138.0, 190.0, 36.0), "Encender traductor", true, Boton::TraduEncender);
            p.l.texto_corto(20.0, 184.0, self.fallo, F_REG12, MUDO(), 370.0);
            return;
        }
        let e = &self.tradu;
        let de = match (e.ahora.origen, e.detectado.as_deref()) {
            (0, Some(d)) => format!("{}: {}", t("Detectar"), traductor::nombre(d)),
            (i, _) => t(IDIOMAS[i as usize].1).to_string(),
        };
        p.boton((20.0, 14.0, 162.0, 30.0), &de, false, Boton::TraduOrigen);
        p.l.rrect(188.0, 14.0, 34.0, 30.0, 10.0, PISTA(), 1.0);
        if p.res == Some(Boton::TraduCambiar) {
            p.l.rrect(188.0, 14.0, 34.0, 30.0, 10.0, CARBON(), 0.10);
        }
        p.l.icono_de(I_CAMBIO, 196.0, 20.0, 18.0, TEXTO());
        p.zona((188.0, 14.0, 34.0, 30.0), 10.0, Boton::TraduCambiar);
        p.boton((228.0, 14.0, 162.0, 30.0), IDIOMAS[e.ahora.destino as usize].1, true, Boton::TraduDestino);
        // Lo escrito
        let activo = p.foco == Some(Boton::Campo);
        p.ficha(20.0, 51.0, 370.0, 66.0, 14.0);
        p.l.contorno(20.0, 51.0, 370.0, 66.0, 14.0, if activo { ACENTO() } else { BORDE() }, if activo { 2.0 } else { 1.0 });
        p.z.push(Zona { x: 20.0, y: 51.0, w: 332.0, h: 66.0, b: Boton::Campo });
        let (v, r, k, primero) = self.escrito(p.l);
        if v.is_empty() {
            p.l.texto_corto(TX, Y_ESCRITO, "Escribe o pega un texto", F_REG14, TENUE(), TW);
        }
        p.parrafo(Y_ESCRITO, &v, &r, primero, TEXTO());
        if activo {
            p.l.crudo = true;
            let x = TX + p.l.medir(&v[r[k].0..self.cursor.min(v.len())].iter().collect::<String>(), F_REG14);
            p.l.crudo = false;
            p.l.rrect(x.min(TX + TW), Y_ESCRITO + ALTO_R * (k - primero) as f64 + 1.0, 1.5, 17.0, 0.7, ACENTO_TXT(), 1.0);
        }
        p.icono(I_PORTA, (356.0, 55.0, 28.0, 28.0), SEC(), Boton::TraduPegar);
        if !v.is_empty() {
            p.icono(I_QUITAR, (356.0, 85.0, 28.0, 28.0), SEC(), Boton::TraduLimpiar);
        }
        // La traduccion: la anterior se queda, mas tenue, hasta que llega la nueva
        p.l.rrect(20.0, 123.0, 370.0, 62.0, 14.0, ACENTO(), 0.16);
        if let Some(f) = e.fallo {
            p.l.texto_corto(TX, 145.0, f.texto(), F_REG14, MUDO(), TW);
        } else if e.salida.is_empty() {
            p.l.texto_corto(TX, 127.0, if e.esperando { "Traduciendo…" } else { "La traducción aparece mientras escribes" }, F_REG14, SEC(), TW);
        } else {
            let (v, r) = self.traducido(p.l);
            p.parrafo(127.0, &v, &r, self.sube.min(r.len().saturating_sub(RENGLONES)), if e.esperando { SEC() } else { TEXTO() });
            p.icono(I_COPIAR, (356.0, 127.0, 28.0, 28.0), ACENTO_TXT(), Boton::TraduCopiar);
        }
        // Lo que se entendio, si hubo que ponerlo en limpio: nada se cambia sin decirlo.
        match e.entendido.as_deref().filter(|_| self.fallo.is_empty() && e.fallo.is_none() && !e.salida.is_empty()) {
            Some(x) => p.ajeno(20.0, 188.0, &format!("{}: {}", t("Se entendió"), crate::portapapeles::resumen(x)), F_REG11, SEC(), 300.0),
            None => {
                let (texto, c) = if self.fallo.is_empty() { ("MyMemory, en línea", SEC()) } else { (self.fallo, if BIEN.contains(&self.fallo) { USO() } else { MUDO() }) };
                p.l.texto_corto(20.0, 188.0, texto, F_REG11, c, 250.0);
            }
        }
        let w = p.l.medir("Apagar", F_REG11) + 12.0;
        let b = Boton::TraduApagar;
        p.l.texto(390.0, 188.0, "Apagar", F_REG11, if p.res == Some(b) { TEXTO() } else { ACENTO_TXT() }, true);
        p.zona((390.0 - w, 186.0, w, 20.0), 6.0, b);
    }

    fn traducido(&self, l: &mut Lienzo) -> (Vec<char>, Vec<(usize, usize)>) {
        let v: Vec<char> = self.tradu.salida.chars().collect();
        l.crudo = true;
        let r = l.renglones(&v, F_REG14, TW);
        l.crudo = false;
        (v, r)
    }

    fn pagina_equipo(&self, p: &mut Pluma) {
        let Some(q) = self.equipo else {
            return p.l.texto_centrado(205.0, 96.0, "Leyendo el equipo…", F_REG14, SEC());
        };
        let pc = |v: f64| cifra(format!("{v:.0} %"));
        let red = q.red / 1_048_576.0;
        let v = [
            ("Procesador", pc(q.cpu), q.cpu / 100.0, ACENTO()),
            ("Temperatura", if q.grados > 0.0 { format!("{:.0} °C", q.grados) } else { t("Sin dato").to_string() }, q.grados / 100.0, rgb(245, 158, 11)),
            ("Memoria", pc(q.memoria), q.memoria / 100.0, rgb(139, 92, 246)),
            ("Gráfica", pc(q.gpu), q.gpu / 100.0, rgb(6, 182, 212)),
            ("Disco", pc(q.disco), q.disco / 100.0, rgb(34, 197, 94)),
            ("Red", cifra(format!("{red:.1} MB/s")), red / 12.5, rgb(59, 130, 246)),
        ];
        for (i, (nombre, valor, k, col)) in v.into_iter().enumerate() {
            let (x, y) = (20.0 + 189.0 * (i % 2) as f64, 16.0 + 61.0 * (i / 2) as f64);
            p.ficha(x, y, 181.0, 54.0, 14.0);
            p.l.texto(x + 14.0, y + 10.0, nombre, F_REG12, SEC(), false);
            p.l.texto(x + 167.0, y + 9.0, &valor, F_SEMI13, TEXTO(), true);
            p.barra(x + 14.0, y + 36.0, 153.0, 5.0, k, if k >= 0.9 { MUDO() } else { col });
        }
    }

    /// Un cuadro: recorta lo dibujado a la forma de este momento y lo ensena.
    unsafe fn presentar(&mut self) {
        let (abajo, raw, animando) = (self.sitio.abajo, self.forma, self.animando);
        // Lo nuevo entra con curva suave mientras la pastilla cambia de tamano, no antes.
        let k = if animando { revelado_suave(self.avance()) } else { 1.0 };
        let Some(l) = self.l.as_mut() else { return };
        let forma = (raw.0.clamp(1.0, l.ancho as f64 / self.esc), raw.1.clamp(1.0, l.alto as f64 / self.esc));
        if self.contenido.len() == (l.ancho * l.alto) as usize {
            l.pastilla(&self.contenido, forma, (forma.1 / 2.0).min(28.0), abajo, FONDO(), k);
        }
        self.mostrar();
    }

    fn avance(&self) -> f64 {
        unsafe { GetTickCount64() }.saturating_sub(self.desde) as f64 / ANIMA_MS as f64
    }

    unsafe fn mostrar(&mut self) {
        let ver = self.sitio.visible;
        if let Some(l) = self.l.as_ref().filter(|_| ver && !self.hwnd.is_null()) {
            let s = self.sitio;
            let mut pos = POINT { x: s.centro - l.ancho / 2, y: if s.abajo { s.borde - l.alto } else { s.borde } };
            let (mut tam, mut origen) = (SIZE { cx: l.ancho, cy: l.alto }, POINT { x: 0, y: 0 });
            let mut mezcla = BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA };
            UpdateLayeredWindow(self.hwnd, null_mut(), &mut pos, &mut tam, l.dc(), &mut origen, 0, &mut mezcla, ULW_ALPHA);
        }
        if ver != self.a_la_vista {
            self.a_la_vista = ver;
            ShowWindow(self.hwnd, if ver { SW_SHOWNOACTIVATE } else { SW_HIDE });
            self.ajustar_pulso();
        }
    }

    unsafe fn cuadro(&mut self) {
        let ahora = GetTickCount64();
        let dt = (ahora.saturating_sub(self.ultimo_ms) as f64 / 1000.0).max(0.008);
        self.ultimo_ms = ahora;
        let (pos, vel, quieto) = paso_resorte(self.forma, self.vel, self.a, dt);
        self.forma = pos;
        self.vel = vel;
        if quieto || self.avance() >= 3.0 {
            self.forma = self.a;
            self.vel = (0.0, 0.0);
            self.animando = false;
            KillTimer(self.hwnd, R_CUADRO);
            self.pintar(); // plegada, suelta el lienzo grande
        }
        self.presentar();
    }

    // ---- uso ----

    fn zona_en(&self, x: f64, y: f64) -> Option<Boton> {
        self.zonas.iter().rev().find(|z| x >= z.x && x < z.x + z.w && y >= z.y && y < z.y + z.h).map(|z| z.b)
    }

    unsafe fn activar(&mut self, b: Boton) -> Pide {
        let mut pide = Pide::Nada;
        match b {
            Boton::Pagina(p) => {
                self.ir_a(p);
                if p == P_TRADU && self.agenda.traductor {
                    self.escribir(); // listo para teclear
                } else if self.foco.is_some() {
                    self.foco = Some(b);
                }
            }
            Boton::Nivel | Boton::Mudo(SALIDA) => {
                if let Some(s) = self.sonido.as_mut() {
                    s.poner_mudo(0, !s.mudo);
                }
            }
            Boton::Mudo(_) => {
                if let Some(m) = self.micro.as_mut() {
                    m.poner_mudo(0, !m.mudo);
                    m.leer();
                    if let Some(u) = self.uso.as_mut() {
                        u.mudo = m.mudo;
                    }
                }
                pide = Pide::Micro;
            }
            Boton::App(i) => {
                if let Some(m) = self.micro.as_mut() {
                    if let Some((_, mudo)) = m.estado(i + 1) {
                        m.poner_mudo(i + 1, !mudo);
                    }
                }
            }
            Boton::Anterior | Boton::Pausa | Boton::Siguiente => {
                if let Some(m) = self.musica.as_ref() {
                    m.pedir(match b {
                        Boton::Anterior => Pedido::Anterior,
                        Boton::Pausa => Pedido::Alternar,
                        _ => Pedido::Siguiente,
                    });
                }
            }
            Boton::Pista => {
                if let (Some(m), Some(p)) = (self.musica.as_ref(), self.pista()) {
                    // Con el teclado, diez segundos mas; con el raton, donde se pulso.
                    let ms = if self.foco == Some(b) { p.va(GetTickCount64()) + 10_000 } else { (((self.raton.0 - 76.0) / 180.0).clamp(0.0, 1.0) * p.dura as f64) as i64 };
                    m.pedir(Pedido::Mover(ms.min(p.dura)));
                }
            }
            Boton::Mes(n) => self.mes = agenda::otro_mes(self.mes.0, self.mes.1, n as i64),
            Boton::Dia(d) => {
                let ahora = agenda::ahora();
                self.ir_a(P_NOTAS);
                self.nota = if d * DIA + 540 > ahora { d * DIA + 540 } else { (ahora / 60 + 1) * 60 };
                self.escribir();
            }
            Boton::Campo => self.escribir(),
            Boton::Buscar => {
                let c = agenda::limpio(&self.campo);
                if !c.is_empty() && !self.buscando {
                    (self.buscando, self.fallo) = (true, "");
                    let idioma = ["es", "es", "en", "pt"][crate::idioma::actual() as usize % 4];
                    self.en_otro_hilo(move || Respuesta::Ciudad(clima::buscar(&c, idioma)));
                }
            }
            Boton::CambiarCiudad | Boton::QuitarCiudad => {
                (self.agenda.ciudad, self.tiempo, self.fallo) = (None, None, "");
                self.agenda.guardar();
                if b == Boton::CambiarCiudad {
                    self.escribir();
                }
            }
            Boton::Minutos(n) => self.reloj.cambiar(n > 0),
            Boton::Marcha => {
                self.reloj.pulsar(GetTickCount64());
                if matches!(self.reloj.marcha, Marcha::Corre(_)) {
                    SetTimer(self.hwnd, R_SEGUNDO, 250, null_mut());
                } else {
                    KillTimer(self.hwnd, R_SEGUNDO);
                }
            }
            Boton::Parar => {
                self.reloj.marcha = Marcha::Quieto;
                KillTimer(self.hwnd, R_SEGUNDO);
            }
            Boton::NotaDia(n) => self.mover_nota(n as i64 * DIA),
            Boton::NotaHora(n) => self.mover_nota(n as i64 * 15),
            Boton::Anadir => {
                self.fallo = if agenda::limpio(&self.campo).is_empty() {
                    "Escribe primero qué quieres recordar."
                } else if self.nota <= agenda::ahora() {
                    "Esa hora ya pasó: elige una más tarde."
                } else if !self.agenda.anadir(self.nota, &self.campo) {
                    "La lista está llena: quita alguno."
                } else if !self.agenda.guardar() {
                    "No se pudo guardar en el disco."
                } else {
                    ""
                };
                if self.fallo.is_empty() {
                    self.campo.clear();
                    (self.cursor, self.primera) = (0, 0);
                } else if self.campo.is_empty() {
                    self.escribir();
                }
            }
            Boton::Quitar(i) => {
                if i < self.agenda.lista.len() {
                    self.agenda.lista.remove(i);
                    self.agenda.guardar();
                    self.primera = self.primera.min(self.agenda.lista.len().saturating_sub(1)) / 2 * 2;
                    if self.agenda.lista.len() <= 3 {
                        self.primera = 0;
                    }
                }
            }
            Boton::VerMas => {
                let (paso, n) = match self.pagina {
                    P_ESTANTE => (3, self.estante.items.len()),
                    P_PORTA => (3, self.porta.items.len()),
                    _ => (2, self.agenda.lista.len()),
                };
                self.primera = if self.primera + paso >= n { 0 } else { self.primera + paso };
            }
            Boton::EstantePegar => {
                let rutas = crate::estante::pegar_desde_portapapeles();
                if !rutas.is_empty() {
                    self.cambiar_estante(|e| rutas.iter().rev().for_each(|r| _ = e.agregar(r)));
                    self.dicho("Archivos guardados");
                } else if !self.guardando {
                    match crate::estante::imagen_copiada() {
                        // Hacer el PNG tarda (medio segundo en 4K): fuera de aqui, para que la isla no se quede parada.
                        Some(dib) => {
                            (self.guardando, self.fallo) = (true, "Guardando la captura…");
                            self.en_otro_hilo(move || Respuesta::Captura(crate::estante::guardar_captura(&dib)));
                        }
                        None => self.fallo = "No hay archivos ni capturas",
                    }
                }
                self.primera = 0;
            }
            Boton::EstanteAbrir(i) => {
                self.fallo = "";
                if let Some(r) = self.estante.items.get(i).cloned() {
                    self.en_otro_hilo(move || Respuesta::Abierto(crate::estante::abrir(&r)));
                }
            }
            Boton::EstanteQuitar(i) => self.cambiar_estante(|e| _ = e.quitar(i)),
            Boton::EstanteLimpiar => self.cambiar_estante(|e| _ = e.limpiar()),
            Boton::PortaCapturar => {
                self.fallo = match crate::portapapeles::leer_texto(crate::portapapeles::MAX_BYTES) {
                    None => "No hay texto copiado",
                    Some((t, cortado)) if cortado || t.len() > crate::portapapeles::MAX_BYTES => "Ese texto es demasiado largo",
                    Some((t, _)) => {
                        self.porta.anotar(&t);
                        ""
                    }
                };
                self.primera = 0;
            }
            Boton::PortaCopiar(i) => {
                if let Some(t) = self.porta.items.get(i) {
                    self.fallo = if crate::portapapeles::copiar_texto(self.hwnd, t) { "Copiado" } else { "No se pudo copiar" };
                }
            }
            Boton::PortaQuitar(i) => {
                self.porta.quitar(i);
                self.recolocar(self.porta.items.len());
            }
            Boton::PortaLimpiar => {
                self.porta.limpiar();
                (self.fallo, self.primera) = ("", 0);
            }
            Boton::PortaTraducir(i) => {
                if let Some(t) = self.porta.items.get(i).cloned() {
                    self.ir_a(P_TRADU);
                    self.poner_texto(&t);
                }
            }
            Boton::Fijar => self.pin = !self.pin,
            Boton::TraduOrigen | Boton::TraduDestino => self.girar_idioma(b == Boton::TraduOrigen, true),
            Boton::TraduCambiar => {
                self.tradu.intercambiar();
                let t = self.tradu.ahora.texto.clone();
                self.poner_texto(&t);
            }
            Boton::TraduPegar => {
                self.pegar_en_campo();
                self.escribir();
            }
            Boton::TraduCopiar => {
                if !self.tradu.salida.is_empty() {
                    self.fallo = if crate::portapapeles::copiar_texto(self.hwnd, &self.tradu.salida) { "Copiado" } else { "No se pudo copiar" };
                }
            }
            Boton::TraduLimpiar => {
                self.fallo = "";
                self.poner_texto("");
                self.escribir();
            }
            Boton::TraduEncender => {
                self.agenda.traductor = true;
                self.agenda.guardar();
                self.escribir();
                self.traducir(true); // por si venia un texto del portapapeles
            }
            Boton::TraduApagar => {
                self.tradu.cache.lock().unwrap_or_else(|e| e.into_inner()).cerrada = true; // corta lo que este en camino
                self.agenda.traductor = false;
                self.fallo = if self.agenda.guardar() { "" } else { "No se pudo guardar en el disco." };
                self.tradu = traductor::Estado::nuevo(self.tradu.ahora.destino);
                self.campo.clear();
                (self.cursor, self.foco) = (0, None);
                KillTimer(self.hwnd, R_TRADU);
            }
        }
        pide
    }

    /// Cambia el estante, lo guarda y recoge las capturas que se quedaron fuera.
    unsafe fn cambiar_estante(&mut self, f: impl FnOnce(&mut crate::estante::Estante)) {
        let antes = self.estante.items.clone();
        self.fallo = "";
        f(&mut self.estante);
        if antes != self.estante.items {
            if self.estante.guardar() {
                crate::estante::recoger(&antes, &self.estante.items);
            } else {
                self.fallo = "No se pudo guardar en el disco.";
            }
        }
        self.recolocar(self.estante.items.len());
    }

    /// Aviso de que algo salio bien, si no hay uno peor.
    fn dicho(&mut self, s: &'static str) {
        if self.fallo.is_empty() {
            self.fallo = s;
        }
    }

    /// Tras quitar algo de una lista: que la tanda que se ve no quede vacia.
    fn recolocar(&mut self, n: usize) {
        self.primera = if n <= 4 { 0 } else { self.primera.min(n - 1) / 3 * 3 };
    }

    unsafe fn girar_idioma(&mut self, origen: bool, adelante: bool) {
        if origen { self.tradu.otro_origen(adelante) } else { self.tradu.otro_destino(adelante) }
        // Al pasar por varios idiomas solo se pide el ultimo.
        SetTimer(self.hwnd, R_TRADU, TRADU_MS, null_mut());
    }

    fn mover_nota(&mut self, d: i64) {
        // Nunca antes de hoy.
        if (self.nota + d).div_euclid(DIA) >= agenda::ahora().div_euclid(DIA) {
            self.nota += d;
        }
        self.fallo = "";
    }

    /// Pone el cursor en el campo de texto. Para recibir el teclado la isla tiene que ser la ventana activa.
    unsafe fn escribir(&mut self) {
        (self.foco, self.fija) = (Some(Boton::Campo), true);
        SetForegroundWindow(self.hwnd);
    }

    unsafe fn poner_nivel(&mut self, x: f64) {
        if let Some(s) = self.sonido.as_mut() {
            s.poner_volumen(0, (((x - LINEA.0) / LINEA.2).clamp(0.0, 1.0) * 100.0).round() as f32 / 100.0);
        }
    }

    /// Rueda sobre la cancion: cambia el volumen del programa que suena, y solo el suyo. false si no se encuentra.
    fn volumen_musica(&mut self, giro: f32) -> bool {
        let (Some(p), Some(s)) = (self.pista(), self.sonido.as_mut()) else { return false };
        let Some(i) = s.canales.iter().position(|c| mismo_programa(&p.programa, &c.nombre)) else { return false };
        let v = ((s.canales[i].vol + crate::mezclador::rueda(giro)) * 100.0).round() / 100.0;
        s.poner_volumen(i + 1, v.clamp(0.0, 1.0));
        self.rueda = Some((v.clamp(0.0, 1.0), unsafe { GetTickCount64() }));
        true
    }

    /// Tecla con el cursor en el campo. true si la uso.
    fn tecla_campo(&mut self, k: usize) -> bool {
        let n = self.campo.chars().count();
        match k {
            VK_LEFT => self.cursor = self.cursor.saturating_sub(1),
            VK_RIGHT => self.cursor = (self.cursor + 1).min(n),
            VK_HOME => self.cursor = 0,
            VK_END => self.cursor = n,
            VK_DELETE if self.cursor < n => {
                self.campo = self.campo.chars().enumerate().filter(|(i, _)| *i != self.cursor).map(|c| c.1).collect();
            }
            VK_UP | VK_DOWN if self.pagina == P_TRADU => self.mover_cursor(Ok(k == VK_UP)),
            VK_DELETE | VK_SPACE | VK_BACK => {}
            _ => return false,
        }
        true
    }

    fn letra(&mut self, c: u32) {
        let medio = std::mem::take(&mut self.medio);
        let c = match c {
            0xD800..=0xDBFF => {
                self.medio = c;
                return;
            }
            0xDC00..=0xDFFF if medio != 0 => 0x1_0000 + ((medio - 0xD800) << 10) + (c - 0xDC00),
            _ => c,
        };
        let mut v: Vec<char> = self.campo.chars().collect();
        match char::from_u32(c) {
            Some('\u{8}') if self.cursor > 0 => {
                self.cursor -= 1;
                v.remove(self.cursor);
            }
            // Ctrl + Retroceso: la palabra entera
            Some('\u{7F}') if self.cursor > 0 => {
                let fin = self.cursor;
                while self.cursor > 0 && v[self.cursor - 1].is_whitespace() {
                    self.cursor -= 1;
                }
                while self.cursor > 0 && !v[self.cursor - 1].is_whitespace() {
                    self.cursor -= 1;
                }
                v.drain(self.cursor..fin);
            }
            Some(c) if !c.is_control() && v.len() < self.tope() => {
                v.insert(self.cursor, c);
                self.cursor += 1;
            }
            _ => return,
        }
        self.campo = v.into_iter().collect();
        self.fallo = "";
    }

    /// Rueda sobre los textos del traductor: los recorre si hay contenido desplazable; si no, deja pasar la rueda a las paginas.
    fn rodar(&mut self, arriba: bool, escrito: bool) -> bool {
        if escrito {
            if self.campo.is_empty() {
                return false;
            }
            let antes = self.cursor;
            self.mover_cursor(Ok(arriba));
            return self.cursor != antes;
        }
        let Some(mut l) = self.l.take() else { return false };
        let tope = self.traducido(&mut l).1.len().saturating_sub(RENGLONES);
        self.l = Some(l);
        if tope == 0 {
            return false;
        }
        let antes = self.sube.min(tope);
        self.sube = if arriba { antes.saturating_sub(1) } else { (antes + 1).min(tope) };
        self.sube != antes
    }

    unsafe fn raton_dentro(&self) -> bool {
        let (mut p, mut r) = (POINT::default(), RECT::default());
        GetCursorPos(&mut p);
        GetWindowRect(self.hwnd, &mut r);
        p.x >= r.left - 6 && p.x < r.right + 6 && p.y >= r.top - 10 && p.y < r.bottom + 10
    }

    /// Mensajes de su ventana. None: que lo resuelva Windows.
    pub unsafe fn mensaje(&mut self, m: u32, wp: usize, lp: isize) -> Option<Pide> {
        let punto = ((lp & 0xFFFF) as i16 as f64 / self.esc, ((lp >> 16) & 0xFFFF) as i16 as f64 / self.esc);
        let mut pide = Pide::Nada;
        match m {
            WM_TIMER => {
                match wp {
                    R_CUADRO => {
                        self.cuadro();
                        return Some(Pide::Nada);
                    }
                    R_ABRIR => self.abrir(None, false),
                    R_CERRAR => {
                        if !self.fija && !self.pin && !self.arrastre && !self.raton_dentro() {
                            self.cerrar();
                        }
                        KillTimer(self.hwnd, R_CERRAR);
                        // Con el raton en el aire alrededor no llega otro aviso de salida: se vuelve a mirar.
                        if self.abierta && !self.fija && !self.pin {
                            SetTimer(self.hwnd, R_CERRAR, CERRAR_MS, null_mut());
                        }
                    }
                    R_PASAJERO => {
                        KillTimer(self.hwnd, R_PASAJERO);
                        self.pasajero = None;
                    }
                    R_DATOS => {
                        self.rueda = self.rueda.filter(|r| GetTickCount64() - r.1 < 1200);
                        if !self.arrastre {
                            self.sonido.iter_mut().chain(self.micro.iter_mut()).for_each(|a| a.leer());
                        }
                    }
                    R_TRADU => self.traducir(false),
                    R_PULSO => {
                        let activo = self.micro.as_ref().filter(|m| !m.mudo && (!self.abierta || !m.canales.is_empty()));
                        let nuevo = match activo {
                            None => 0,
                            Some(m) => {
                                let v = (1..=m.canales.len()).map(|i| m.pico(i)).fold(m.pico(0), f32::max);
                                // Puerta de ruido suave (-44 dB) y escala calibrada (-46 a -14 dB) para voz hablada real.
                                let fino = if v > 0.006 { ((v.log10() * 20.0 + 46.0) / 32.0 * 16.0).ceil().clamp(0.0, 16.0) as u8 } else { 0 };
                                if fino >= self.nivel_voz { fino } else { self.nivel_voz.saturating_sub(2) }
                            }
                        };
                        if nuevo == self.nivel_voz {
                            return Some(Pide::Nada);
                        }
                        self.nivel_voz = nuevo;
                        self.nivel = (nuevo + 3) / 4;
                    }
                    R_TECLA => {
                        if !self.revisar_teclas(self.sitio.visible, true) {
                            return Some(Pide::Nada);
                        }
                    }
                    _ => {} // R_SEGUNDO: basta con redibujar; del final se ocupa el tic
                }
            }
            MSG_MUSICA => {}
            MSG_TIEMPO => self.recibir(),
            WM_ACTIVATE if (wp & 0xFFFF) == 0 => {
                if self.pin {
                    (self.fija, self.foco) = (false, None); // sigue abierta, pero ya no recibe el teclado
                } else {
                    self.cerrar();
                }
            }
            WM_MOUSEMOVE => {
                if punto == self.raton && self.foco.is_some() {
                    return Some(Pide::Nada);
                }
                self.raton = punto;
                let mut q = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: self.hwnd, dwHoverTime: 0 };
                TrackMouseEvent(&mut q);
                if !self.abierta {
                    if self.pasajero.is_none() && self.res.is_none() {
                        self.res = Some(Boton::VerMas); // una sola espera por entrada
                        SetTimer(self.hwnd, R_ABRIR, ABRIR_MS, null_mut());
                    }
                    return Some(Pide::Nada);
                }
                KillTimer(self.hwnd, R_CERRAR);
                if self.arrastre {
                    self.poner_nivel(punto.0);
                } else {
                    self.res = self.zona_en(punto.0, punto.1);
                    if self.foco != Some(Boton::Campo) {
                        self.foco = None;
                    }
                }
            }
            WM_MOUSELEAVE => {
                self.res = None;
                KillTimer(self.hwnd, R_ABRIR);
                if self.abierta && !self.fija {
                    SetTimer(self.hwnd, R_CERRAR, CERRAR_MS, null_mut());
                }
            }
            WM_LBUTTONDOWN => {
                if !self.abierta {
                    self.abrir(None, false);
                } else if let Some(b) = self.zona_en(punto.0, punto.1) {
                    self.foco = None;
                    if b == Boton::Nivel {
                        self.arrastre = true;
                        SetCapture(self.hwnd);
                        self.poner_nivel(punto.0);
                    } else {
                        pide = self.activar(b);
                        if b == Boton::Campo && self.pagina == P_TRADU {
                            self.mover_cursor(Err(punto));
                        }
                    }
                }
                // Para que Ctrl + V llegue aqui y no a la ventana de antes.
                if self.abierta && matches!(self.pagina, P_ESTANTE | P_PORTA) && !matches!(self.res, Some(Boton::EstanteAbrir(_))) {
                    SetForegroundWindow(self.hwnd);
                }
            }
            WM_CAPTURECHANGED => {
                self.arrastre = false;
                return Some(Pide::Nada);
            }
            WM_LBUTTONUP => {
                if std::mem::take(&mut self.arrastre) {
                    ReleaseCapture();
                }
            }
            WM_RBUTTONUP => return Some(Pide::Menu),
            WM_MOUSEWHEEL => {
                let giro = (wp >> 16) as u16 as i16 as f32 / 120.0;
                if !self.abierta {
                    KillTimer(self.hwnd, R_ABRIR); // esta cambiando el volumen, no quiere abrirla
                    return Some(Pide::Volumen(crate::mezclador::rueda(giro)));
                }
                match self.res {
                    Some(Boton::Nivel) => {
                        if let Some(s) = self.sonido.as_mut() {
                            s.poner_volumen(0, ((s.vol + crate::mezclador::rueda(giro)) * 100.0).round() / 100.0);
                        }
                    }
                    Some(b @ (Boton::TraduOrigen | Boton::TraduDestino)) => self.girar_idioma(b == Boton::TraduOrigen, giro < 0.0),
                    _ if self.pagina == P_TRADU && self.agenda.traductor && self.raton.0 < DER && (51.0..185.0).contains(&self.raton.1) => {
                        if !self.rodar(giro > 0.0, self.raton.1 < 120.0) {
                            self.ir_a(pasar(self.pagina, giro > 0.0));
                            self.res = self.zona_en(self.raton.0, self.raton.1);
                        }
                    }
                    Some(Boton::Minutos(_)) => self.reloj.cambiar(giro > 0.0),
                    Some(Boton::NotaDia(_)) => self.mover_nota(giro.signum() as i64 * DIA),
                    Some(Boton::NotaHora(_)) => self.mover_nota(giro.signum() as i64 * 5),
                    Some(Boton::Dia(_) | Boton::Mes(_)) => self.mes = agenda::otro_mes(self.mes.0, self.mes.1, -giro.signum() as i64),
                    _ => {
                        let cancion = self.pagina == P_CONTROLES && (140.0..194.0).contains(&self.raton.1) && self.raton.0 < DER;
                        if cancion && self.volumen_musica(giro) {
                            self.dibujar();
                            return Some(Pide::Nada);
                        }
                        self.ir_a(pasar(self.pagina, giro > 0.0));
                        self.res = self.zona_en(self.raton.0, self.raton.1);
                    }
                }
            }
            WM_CHAR if self.foco == Some(Boton::Campo) => {
                let antes = self.campo.clone();
                self.letra(wp as u32);
                if antes != self.campo {
                    self.cambio_campo();
                }
            }
            WM_KEYDOWN => match (wp, self.foco) {
                (VK_ESCAPE, _) => self.cerrar(),
                (0x56, _) if GetKeyState(0x11) < 0 && self.pagina == P_ESTANTE => pide = self.activar(Boton::EstantePegar),
                (0x56, _) if GetKeyState(0x11) < 0 && self.pagina == P_PORTA => pide = self.activar(Boton::PortaCapturar),
                (0x56, Some(Boton::Campo)) if GetKeyState(0x11) < 0 => self.pegar_en_campo(),
                (0x43, _) if GetKeyState(0x11) < 0 && self.pagina == P_TRADU => pide = self.activar(Boton::TraduCopiar),
                (VK_RETURN, Some(Boton::Campo)) if self.pagina == P_TRADU && GetKeyState(VK_SHIFT) < 0 => {
                    let mut v: Vec<char> = self.campo.chars().collect();
                    if v.len() < self.tope() {
                        v.insert(self.cursor, '\n');
                        self.cursor += 1;
                        self.campo = v.into_iter().collect();
                        self.cambio_campo();
                    }
                }
                (VK_RETURN, Some(Boton::Campo)) if self.pagina == P_TRADU => self.traducir(true),
                (VK_RETURN, Some(Boton::Campo)) => pide = self.activar(if self.pagina == P_CLIMA { Boton::Buscar } else { Boton::Anadir }),
                (k, Some(Boton::Campo)) if self.tecla_campo(k) => {
                    if k == VK_DELETE {
                        self.cambio_campo();
                    }
                }
                (0x21 | 0x22, _) => {
                    self.ir_a(pasar(self.pagina, wp == 0x21)); // RePag y AvPag
                    self.foco = Some(Boton::Pagina(self.pagina));
                }
                (VK_LEFT | VK_RIGHT, Some(Boton::Nivel)) => {
                    if let Some(s) = self.sonido.as_mut() {
                        s.poner_volumen(0, ((s.vol + if wp == VK_LEFT { -1.0 } else { 1.0 } * crate::mezclador::PASO) * 100.0).round() / 100.0);
                    }
                }
                (VK_TAB | VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN, _) => {
                    let atras = matches!(wp, VK_LEFT | VK_UP) || wp == VK_TAB && GetKeyState(VK_SHIFT) < 0;
                    let n = self.zonas.len();
                    let k = self.foco.and_then(|f| self.zonas.iter().position(|z| z.b == f));
                    if n > 0 {
                        self.foco = Some(self.zonas[k.map_or(0, |k| (k + if atras { n - 1 } else { 1 }) % n)].b);
                    }
                }
                (VK_RETURN | VK_SPACE, Some(b)) => pide = self.activar(b),
                _ => return None,
            },
            _ => return None,
        }
        self.dibujar();
        Some(pide)
    }

    // ---- lectores de pantalla ----

    pub unsafe fn accesible(&self) -> (String, Vec<Item>) {
        let mut r = RECT::default();
        GetWindowRect(self.hwnd, &mut r);
        let s = self.esc;
        let v = self.zonas.iter().map(|z| {
            let (nombre, tipo) = self.describir(z.b);
            Item { id: numero(z.b), nombre, tipo, lugar: [r.left as f64 + z.x * s, r.top as f64 + z.y * s, z.w * s, z.h * s], foco: self.foco == Some(z.b) }
        });
        (format!("Ascua: {}", t(PAGINAS[self.pagina as usize % PAGINAS.len()].0)), v.collect())
    }

    fn describir(&self, b: Boton) -> (String, Tipo) {
        let solo = |s: &str| (t(s).to_string(), Tipo::Boton);
        let dos = |a: &str, b: &str| (format!("{}: {}", t(a), t(b)), Tipo::Boton);
        match b {
            Boton::Pagina(p) => (t(PAGINAS[p as usize % PAGINAS.len()].0).to_string(), Tipo::Pagina(self.pagina == p)),
            Boton::Nivel => (t("Volumen").to_string(), Tipo::Nivel(self.sonido.as_ref().map_or(0.0, |s| (s.vol as f64 * 100.0).round()))),
            Boton::Mudo(SALIDA) => (format!("{}: {}", t("Silenciar"), t("Volumen")), Tipo::Interruptor(self.sonido.as_ref().map_or(false, |s| s.mudo))),
            Boton::Mudo(_) => (format!("{}: {}", t("Silenciar"), t("Micrófono")), Tipo::Interruptor(self.uso.as_ref().map_or(false, |u| u.mudo))),
            Boton::App(i) => {
                let k = self.micro.as_ref().and_then(|m| m.canales.get(i));
                (format!("{}: {}", t("Silenciar"), k.map_or("", |k| &k.nombre)), Tipo::Interruptor(k.map_or(false, |k| k.mudo)))
            }
            Boton::Anterior => solo("Canción anterior"),
            Boton::Pausa => solo("Reproducir o pausar"),
            Boton::Siguiente => solo("Canción siguiente"),
            Boton::Pista => solo("Avanzar en la canción"),
            Boton::Mes(n) => solo(if n < 0 { "Mes anterior" } else { "Mes siguiente" }),
            Boton::Dia(d) => (agenda::fecha(d, "dddd d MMMM"), Tipo::Boton),
            Boton::Campo => (format!("{} {}", t(match self.pagina { P_CLIMA => "Escribe tu ciudad", P_TRADU => "Escribe o pega un texto", _ => "¿Qué quieres recordar?" }), self.campo), Tipo::Campo),
            Boton::Buscar => solo("Buscar"),
            Boton::CambiarCiudad => solo("Cambiar ciudad"),
            Boton::QuitarCiudad => solo("Quitar la ciudad"),
            Boton::Minutos(n) => solo(if n < 0 { "Menos minutos" } else { "Más minutos" }),
            Boton::Marcha => solo(match self.reloj.marcha {
                Marcha::Quieto => "Empezar",
                Marcha::Corre(_) => "Pausar",
                Marcha::Pausa(_) => "Seguir",
            }),
            Boton::Parar => solo("Quitar"),
            Boton::NotaDia(n) => solo(if n < 0 { "Día anterior" } else { "Día siguiente" }),
            Boton::NotaHora(n) => solo(if n < 0 { "Más temprano" } else { "Más tarde" }),
            Boton::Anadir => solo("Añadir"),
            Boton::Quitar(i) => dos("Quitar", self.agenda.lista.get(i).map_or("", |r| &r.texto)),
            Boton::VerMas => solo("Ver más"),
            Boton::EstantePegar => solo("Pegar"),
            Boton::EstanteAbrir(i) => (format!("{}: {}", t("Abrir"), self.estante.items.get(i).map_or("", |r| crate::estante::nombre(r))), Tipo::Boton),
            Boton::EstanteQuitar(i) => (format!("{}: {}", t("Quitar"), self.estante.items.get(i).map_or("", |r| crate::estante::nombre(r))), Tipo::Boton),
            Boton::EstanteLimpiar => solo("Vaciar"),
            Boton::PortaCapturar => solo("Guardar"),
            Boton::PortaCopiar(i) => (format!("{}: {}", t("Copiar"), self.porta.items.get(i).map(|s| crate::portapapeles::resumen(s)).unwrap_or_default()), Tipo::Boton),
            Boton::PortaQuitar(i) => (format!("{}: {}", t("Quitar"), self.porta.items.get(i).map(|s| crate::portapapeles::resumen(s)).unwrap_or_default()), Tipo::Boton),
            Boton::PortaLimpiar => solo("Vaciar"),
            Boton::PortaTraducir(i) => (format!("{}: {}", t("Traducir"), self.porta.items.get(i).map(|s| crate::portapapeles::resumen(s)).unwrap_or_default()), Tipo::Boton),
            Boton::Fijar => (t("Dejar abierta").to_string(), Tipo::Interruptor(self.pin)),
            Boton::TraduOrigen => dos("Idioma de origen", IDIOMAS[self.tradu.ahora.origen as usize].1),
            Boton::TraduDestino => dos("Idioma de destino", IDIOMAS[self.tradu.ahora.destino as usize].1),
            Boton::TraduCambiar => solo("Intercambiar idiomas"),
            Boton::TraduPegar => solo("Pegar"),
            Boton::TraduCopiar => solo("Copiar traducción"),
            Boton::TraduLimpiar => solo("Limpiar"),
            Boton::TraduEncender => solo("Encender traductor"),
            Boton::TraduApagar => solo("Apagar"),
        }
    }

    pub unsafe fn hacer(&mut self, id: i32, o: Orden) -> Pide {
        let Some(b) = self.zonas.iter().map(|z| z.b).find(|b| numero(*b) == id) else { return Pide::Nada };
        let mut pide = Pide::Nada;
        match (o, b) {
            (Orden::Poner(v), Boton::Nivel) => {
                if let Some(s) = self.sonido.as_mut() {
                    s.poner_volumen(0, v as f32 / 100.0);
                }
            }
            (Orden::Enfocar, Boton::Campo) => self.escribir(),
            (Orden::Enfocar, _) => self.foco = Some(b),
            (Orden::Pulsar, _) => pide = self.activar(b),
            _ => {}
        }
        self.dibujar();
        pide
    }

    pub fn enfocado(&self) -> Option<i32> {
        self.foco.map(numero)
    }
}

impl Drop for Isla {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.hwnd);
        }
    }
}

/// Numero fijo y distinto para cada boton.
fn numero(b: Boton) -> i32 {
    let (familia, k) = match b {
        Boton::Pagina(p) => (1, p as i32),
        Boton::Nivel => (2, 0),
        Boton::Mudo(f) => (3, f as i32),
        Boton::App(i) => (4, i as i32),
        Boton::Anterior => (5, 0),
        Boton::Pausa => (5, 1),
        Boton::Siguiente => (5, 2),
        Boton::Pista => (5, 3),
        Boton::Mes(n) => (6, (n > 0) as i32),
        Boton::Dia(d) => (7, d as i32 & 0xFF_FFFF),
        Boton::Campo => (8, 0),
        Boton::Buscar => (8, 1),
        Boton::CambiarCiudad => (8, 2),
        Boton::QuitarCiudad => (8, 3),
        Boton::Minutos(n) => (9, (n > 0) as i32),
        Boton::Marcha => (9, 2),
        Boton::Parar => (9, 3),
        Boton::NotaDia(n) => (10, (n > 0) as i32),
        Boton::NotaHora(n) => (10, 2 + (n > 0) as i32),
        Boton::Anadir => (10, 4),
        Boton::Quitar(i) => (11, i as i32),
        Boton::VerMas => (10, 5),
        Boton::EstantePegar => (12, 0),
        Boton::EstanteAbrir(i) => (13, i as i32),
        Boton::EstanteQuitar(i) => (14, i as i32),
        Boton::EstanteLimpiar => (12, 1),
        Boton::PortaCapturar => (15, 0),
        Boton::PortaCopiar(i) => (16, i as i32),
        Boton::PortaQuitar(i) => (17, i as i32),
        Boton::PortaLimpiar => (15, 1),
        Boton::PortaTraducir(i) => (18, i as i32),
        Boton::Fijar => (19, 0),
        Boton::TraduOrigen => (20, 0),
        Boton::TraduDestino => (20, 1),
        Boton::TraduCambiar => (20, 2),
        Boton::TraduPegar => (20, 3),
        Boton::TraduCopiar => (20, 4),
        Boton::TraduLimpiar => (20, 5),
        Boton::TraduEncender => (20, 6),
        Boton::TraduApagar => (20, 7),
    };
    familia << 24 | k
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_clima_viejo_o_de_otra_ciudad_no_se_muestra() {
        unsafe {
            let mut i = de_muestra(P_CLIMA);
            let (aqui, otra) = (Ciudad { lat: 1.0, lon: 2.0, nombre: "Aquí".into() }, Ciudad { lat: 3.0, lon: 4.0, nombre: "Otra".into() });
            let bueno = i.tiempo.take().expect("muestra");
            (i.agenda.ciudad, i.clima_ms) = (Some(aqui.clone()), u64::MAX);
            let llega = |i: &mut Isla, r| {
                i.llega.lock().unwrap().push(r);
                i.recibir();
            };
            llega(&mut i, Respuesta::Tiempo(otra, Some(bueno)));
            assert!(i.tiempo.is_none() && !i.sin_red);
            llega(&mut i, Respuesta::Tiempo(aqui.clone(), Some(bueno)));
            assert_eq!(i.tiempo, Some(bueno));
            // Sin red: lo reciente se conserva; lo viejo desaparece.
            llega(&mut i, Respuesta::Tiempo(aqui, None));
            i.clima_ms = u64::MAX;
            i.latido(true);
            assert!(i.tiempo == Some(bueno) && i.sin_red);
            i.tiempo_ms = GetTickCount64().wrapping_sub(CLIMA_VIEJO_MS + 1);
            if i.tiempo_ms < GetTickCount64() {
                i.latido(true);
                assert!(i.tiempo.is_none() && i.resumen().1.is_none());
            }
        }
    }

    #[test]
    fn se_pueden_escribir_emojis() {
        unsafe {
            let mut i = de_muestra(P_NOTAS);
            (i.campo, i.cursor, i.foco) = (String::new(), 0, Some(Boton::Campo));
            // a, emoji, b; medio emoji suelto y otra letra.
            for c in ['a' as usize, 0xD83D, 0xDE0A, 'b' as usize, 0xD83D, 'c' as usize, 0xDE0A] {
                i.mensaje(WM_CHAR, c, 0);
            }
            assert_eq!((i.campo.as_str(), i.cursor), ("a\u{1F60A}bc", 4));
            i.cursor = 2;
            i.mensaje(WM_CHAR, 8, 0);
            assert_eq!((i.campo.as_str(), i.cursor), ("abc", 1), "se borra entero");
        }
    }

    #[test]
    fn la_ciudad_que_llega_tarde_no_toca_otra_pestana() {
        unsafe {
            let mut i = de_muestra(P_NOTAS);
            let c = Ciudad { lat: 1.0, lon: 2.0, nombre: "Aquí".into() };
            (i.campo, i.cursor, i.fallo, i.buscando) = ("a medias".into(), 3, "", true);
            i.llega.lock().unwrap().push(Respuesta::Ciudad(Some(None)));
            i.recibir();
            assert_eq!((i.campo.as_str(), i.cursor, i.fallo, i.buscando), ("a medias", 3, "", false));
            i.poner_ciudad(c.clone());
            assert!(i.agenda.ciudad == Some(c.clone()) && i.campo == "a medias" && i.cursor == 3);
            i.pagina = P_CLIMA;
            i.poner_ciudad(c);
            assert!(i.campo.is_empty() && i.cursor == 0);
            i.llega.lock().unwrap().push(Respuesta::Ciudad(None));
            i.recibir();
            assert_eq!(i.fallo, "No hay conexión a internet");
        }
    }

    #[test]
    fn una_captura_que_falla_no_estropea_otra_pestana() {
        unsafe {
            let mut i = de_muestra(P_NOTAS);
            (i.guardando, i.fallo, i.primera) = (true, "", 2);
            i.llega.lock().unwrap().push(Respuesta::Captura(None));
            i.recibir();
            assert_eq!((i.guardando, i.fallo, i.primera), (false, "", 2));
            (i.pagina, i.guardando) = (P_ESTANTE, true);
            i.llega.lock().unwrap().push(Respuesta::Captura(None));
            i.recibir();
            assert_eq!((i.guardando, i.fallo, i.primera), (false, "No se pudo guardar la captura", 0));
        }
    }

    fn de_muestra(pagina: u8) -> Isla {
        let hoy = agenda::ahora();
        let mut g = Agenda::default();
        let (notas, cancion, artista) = match crate::idioma::actual() {
            crate::idioma::EN => (["Take out the trash", "Project meeting with the whole design team", "Call the bank"], "A song with quite a long title", "Sample artist"),
            crate::idioma::PT => (["Levar o lixo", "Reunião do projeto com toda a equipe de design", "Ligar para o banco"], "Uma canção com um título bem comprido", "Artista de exemplo"),
            _ => (["Sacar la basura", "Reunión del proyecto con todo el equipo de diseño", "Llamar al banco"], "Una canción con un título bastante largo", "Artista de ejemplo"),
        };
        for (d, x) in [(90, notas[0]), (DIA, notas[1]), (3 * DIA, notas[2])] {
            g.anadir(hoy + d, x);
        }
        let mut i = Isla::de(null_mut(), 1.0, g);
        let f = agenda::fecha_de(hoy.div_euclid(DIA));
        (i.abierta, i.pagina, i.mes, i.nota) = (true, pagina, (f.0, f.1), hoy + 120);
        i.agenda.ciudad = Ciudad::de_texto("40.42;-3.7;Madrid");
        i.tiempo = Some(Tiempo { grados: 22.0, max: 24.0, min: 12.0, codigo: 61, dia: true, sensacion: 21.0, humedad: 64.0, viento: 9.0 });
        i.equipo = Some(Equipo { cpu: 12.0, grados: 54.0, memoria: 48.0, gpu: 7.0, disco: 61.0, red: 1_258_291.0 });
        i.uso = Some(Uso { hay: true, mudo: false, apps: vec!["Discord".into()] });
        i.nivel = 3;
        i.musica = Some(Musica::de_muestra(Pista::de_muestra(cancion, artista, "Spotify")));
        i.estante = crate::estante::Estante::de_texto("C:\\notas\\proyecto.pdf\nC:\\fotos\\portada.png\n");
        i.porta = crate::portapapeles::Historial { items: vec!["Texto de muestra".into(), "Segundo texto".into()] };
        i.agenda.traductor = true;
        (i.tradu.ahora.texto, i.tradu.ahora.destino) = ("The meeting starts at nine. Please send me the final version of the design before Friday.".into(), 1);
        (i.tradu.salida, i.tradu.detectado) = ("La reunión empieza a las nueve. Por favor, envíame la versión final del diseño antes del viernes.".into(), Some("en".into()));
        if pagina == P_TRADU {
            i.campo = i.tradu.ahora.texto.clone();
        }
        i
    }

    /// Todas las vistas, para revisarlas y para comprobar que nada se sale ni se pisa.
    fn vistas() -> Vec<(String, Isla)> {
        let mut v: Vec<(String, Isla)> = (0..PAGINAS.len() as u8).map(|p| (format!("pagina{p}"), de_muestra(p))).collect();
        let mut i = de_muestra(P_CLIMA);
        (i.agenda.ciudad, i.tiempo, i.fallo) = (None, None, "No conozco esa ciudad. Prueba con otra cercana.");
        v.push(("clima-apagado".into(), i));
        let mut i = de_muestra(P_RELOJ);
        i.reloj.marcha = Marcha::Pausa(872_000);
        v.push(("reloj-pausa".into(), i));
        let mut i = de_muestra(P_NOTAS);
        (0..4).for_each(|k| _ = i.agenda.anadir(agenda::ahora() - 60 + k, "Tarea pendiente"));
        (i.campo, i.cursor, i.foco) = ("Comprar los regalos de Navidad para toda la familia y envolverlos".into(), 65, Some(Boton::Campo));
        v.push(("notas-llena".into(), i));
        let mut i = de_muestra(P_NOTAS);
        i.agenda = Agenda::default();
        v.push(("notas-vacia".into(), i));
        let mut i = de_muestra(P_CONTROLES);
        i.uso = Some(Uso { hay: true, mudo: true, apps: vec![] });
        v.push(("controles-mudo".into(), i));
        let mut i = de_muestra(P_TRADU);
        (i.agenda.traductor, i.fallo) = (false, "No se pudo guardar en el disco.");
        v.push(("tradu-apagado".into(), i));
        let mut i = de_muestra(P_TRADU);
        i.campo = "donde esta kenji".into();
        (i.tradu.salida, i.tradu.entendido) = ("Where's Kenji?".into(), Some("¿Dónde está Kenji?".into()));
        v.push(("tradu-limpio".into(), i));
        let mut i = de_muestra(P_TRADU);
        i.campo.clear();
        (i.tradu, i.foco) = (traductor::Estado::nuevo(1), Some(Boton::Campo));
        v.push(("tradu-vacio".into(), i));
        for f in [traductor::Fallo::Cupo, traductor::Fallo::Conexion, traductor::Fallo::Mismo, traductor::Fallo::Servicio] {
            let mut i = de_muestra(P_TRADU);
            i.campo = "Una frase larga para llenar el cuadro. ".repeat(12);
            (i.cursor, i.foco, i.tradu.fallo, i.fallo) = (200, Some(Boton::Campo), Some(f), "No cabe entero: se recortó");
            v.push((format!("tradu-{f:?}"), i));
        }
        for (n, p) in [("estante", P_ESTANTE), ("porta", P_PORTA)] {
            let mut i = de_muestra(p);
            i.estante = crate::estante::Estante::de_texto(&(0..9).map(|k| format!("C:\\x\\informe {k} con un nombre de archivo bastante largo de verdad.pdf\n")).collect::<String>());
            i.porta.items = (0..9).map(|k| format!("Nota {k} con un texto copiado que no cabe en una sola linea de la isla")).collect();
            i.fallo = if p == P_PORTA { "Ese texto es demasiado largo" } else { "No se pudo abrir: ¿sigue ahí?" };
            v.push((format!("{n}-llena"), i));
            let mut i = de_muestra(p);
            (i.estante, i.porta) = Default::default();
            (i.res, i.pin) = (Some(if p == P_PORTA { Boton::Fijar } else { Boton::Pagina(P_NOTAS) }), true);
            i.fallo = if p == P_PORTA { "No hay texto copiado" } else { "No hay archivos ni capturas" };
            v.push((format!("{n}-vacia"), i));
        }
        for (k, c) in [(0, 0), (1, 1), (2, 2), (3, 0)] {
            let mut i = de_muestra(0);
            i.abierta = false;
            match k {
                0 => i.uso = None,
                1 => {}
                2 => i.pasajero = Some(Pasajero { icono: I_MICRO_MUDO, texto: Some((t("Micrófono silenciado").into(), t("Ninguna aplicación te oye").into())), color: c, volumen: 0.0, rapido: false }),
                _ => i.pasajero = Some(Pasajero { icono: I_VOLUMEN, texto: None, color: c, volumen: 0.65, rapido: false }),
            }
            v.push((format!("pequena{k}"), i));
        }
        v
    }

    /// Fechas y horas que escribe Windows en su idioma, unidades y datos de muestra.
    fn de_windows(m: &str) -> bool {
        let s = m.rsplit(": ").next().unwrap_or("");
        let muestra = ["Una canción", "Artista", "Reunión", "Llamar", "Sacar", "A song", "Sample", "Project", "Call the", "Take", "Uma canção", "Reunião", "Ligar para", "Levar", "Tarea", "Comprar", "Madrid", "Discord", "proyecto.pdf", "portada.png", "Texto de muestra", "Segundo texto", "Español", "English", "Português", "Français", "Deutsch", "日本語"].iter().any(|d| s.starts_with(d));
        let dias = || (0..12).map(|k| agenda::fecha(k * 31, "MMMM")).chain((0..7).map(|k| agenda::fecha(k, "dddd"))).any(|f| mayuscula(&f) == s);
        muestra || s.chars().count() == 1 || s.contains(|c: char| c.is_ascii_digit()) || dias()
    }

    #[test]
    fn nada_se_sale_ni_se_pisa_en_ningun_idioma() {
        crate::idioma::VISTOS.take();
        let mut mal = std::collections::BTreeSet::new();
        for id in [crate::idioma::ES, crate::idioma::EN, crate::idioma::PT] {
            crate::idioma::elegir(id);
            for (nombre, mut i) in vistas() {
                crate::idioma::CAJAS.with(|c| c.borrow_mut().clear());
                unsafe { i.dibujar() };
                let (w, h) = i.a;
                let cajas = crate::idioma::CAJAS.with(|c| c.borrow().clone());
                let tope = if i.abierta { DER + 1.0 } else { w - 8.0 };
                for (k, a) in cajas.iter().enumerate() {
                    assert!(a.0 >= 8.0 && a.2 <= tope && a.1 >= 0.0 && a.3 <= h, "{nombre} ({id}): «{}» se sale: {a:?} en {w} x {h}", a.4);
                    for b in cajas[..k].iter().filter(|b| b.4 != a.4) {
                        let (x, y) = (a.2.min(b.2) - a.0.max(b.0), a.3.min(b.3) - a.1.max(b.1));
                        assert!(x <= 1.0 || y <= 5.0, "{nombre} ({id}): «{}» pisa «{}» ({x:.0} x {y:.0})", a.4, b.4);
                    }
                }
                // Cada boton, entero dentro y sin tapar a otro.
                for (k, z) in i.zonas.iter().enumerate() {
                    assert!(z.x >= 8.0 && z.y >= 8.0 && z.x + z.w <= w - 8.0 && z.y + z.h <= h - 8.0, "{nombre}: {:?} fuera", z.b);
                    assert_eq!(i.zona_en(z.x + z.w / 2.0, z.y + z.h / 2.0), Some(z.b), "{nombre}");
                    assert!(i.zonas[..k].iter().all(|o| o.b == z.b || numero(o.b) != numero(z.b)));
                    assert!(!i.describir(z.b).0.is_empty());
                }
                mal.extend(crate::idioma::revisar(&nombre, 9999.0, &[]).into_iter().filter(|m| m.contains("sin traducir") && !de_windows(m)));
            }
        }
        crate::idioma::elegir(crate::idioma::ES);
        assert!(mal.is_empty(), "{mal:#?}");
    }

    #[test]
    fn se_escribe_y_se_corrige_en_el_campo() {
        let mut i = de_muestra(P_NOTAS);
        "año".chars().for_each(|c| i.letra(c as u32));
        i.tecla_campo(VK_HOME);
        i.letra('U' as u32);
        assert_eq!((i.campo.as_str(), i.cursor), ("Uaño", 1));
        i.tecla_campo(VK_RIGHT);
        i.tecla_campo(VK_DELETE);
        assert_eq!(i.campo, "Uao");
        i.letra(8);
        i.letra(8);
        i.letra(8);
        assert_eq!((i.campo.as_str(), i.cursor), ("o", 0));
        i.letra(0xD83D); // media letra suelta: se ignora
        i.letra(9);
        assert_eq!(i.campo, "o");
        (0..500).for_each(|_| i.letra('x' as u32));
        assert_eq!(i.campo.chars().count(), agenda::LETRAS);
    }

    #[test]
    fn el_traductor_se_edita_en_varios_renglones() {
        let mut i = de_muestra(P_TRADU);
        unsafe { i.dibujar() };
        i.campo.clear();
        i.cursor = 0;
        "uno dos tres".chars().for_each(|c| i.letra(c as u32));
        i.letra(0x7F);
        assert_eq!((i.campo.as_str(), i.cursor), ("uno dos ", 8));
        i.campo = "abcdef\nxy\nabcdef".into();
        i.cursor = 15; // «abcde|f»
        i.mover_cursor(Ok(true));
        assert_eq!(i.cursor, 9, "el renglon corto para al final");
        i.mover_cursor(Ok(true));
        i.mover_cursor(Ok(true));
        assert!(i.cursor <= 6);
        i.mover_cursor(Err((TX, Y_ESCRITO + ALTO_R * 1.5)));
        assert_eq!(i.cursor, 7);
        i.mover_cursor(Err((TX + 300.0, 500.0)));
        assert_eq!(i.cursor, 16);
        i.campo = "x ".repeat(450);
        i.cursor = 900;
        i.letra('y' as u32);
        assert_eq!(i.campo.chars().count(), traductor::MAX_TEXTO);
        // Apagado no se pide nada, se escriba lo que se escriba.
        i.agenda.traductor = false;
        unsafe { i.traducir(true) };
        assert!(!i.tradu.esperando);
    }

    /// Teclea de verdad, con una ventana que no se ve y frases de ejemplo:
    /// `cargo test --release -- --ignored --nocapture teclear_traduce`
    #[test]
    #[ignore = "usa internet"]
    fn teclear_traduce() {
        unsafe {
            let h = CreateWindowExW(0, w("STATIC").as_ptr(), std::ptr::null(), 0, 0, 0, 1, 1, -3isize as HWND, null_mut(), null_mut(), null_mut());
            assert!(!h.is_null());
            let mut i = de_muestra(P_TRADU);
            (i.hwnd, i.tradu, i.foco) = (h, traductor::Estado::nuevo(1), Some(Boton::Campo));
            i.campo.clear();
            i.cursor = 0;
            let inicio = std::time::Instant::now();
            let mut cola: std::collections::VecDeque<u32> = "Good morning everyone. The train leaves at noon.".chars().map(|c| c as u32).collect();
            let (mut ultima, mut antes) = (inicio, String::new());
            while inicio.elapsed().as_secs() < 25 {
                if ultima.elapsed().as_millis() >= 90 {
                    ultima = std::time::Instant::now();
                    if let Some(c) = cola.pop_front() {
                        i.mensaje(WM_CHAR, c as usize, 0);
                        if i.campo.ends_with("everyone.") {
                            ultima += std::time::Duration::from_millis(1500); // una pausa a mitad
                        }
                    }
                }
                let mut m: MSG = std::mem::zeroed();
                while PeekMessageW(&mut m, h, 0, 0, 1) != 0 {
                    i.mensaje(m.message, m.wParam, m.lParam);
                }
                if antes != i.tradu.salida {
                    antes = i.tradu.salida.clone();
                    println!("{:>5} ms  [{}] -> {antes}", inicio.elapsed().as_millis(), i.campo);
                }
                if cola.is_empty() && !i.tradu.esperando && antes.contains("tren") {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            DestroyWindow(h);
            assert!(antes.contains("tren") && antes.starts_with("Bueno"), "{antes} {:?}", i.tradu.fallo);
        }
    }

    #[test]
    fn abrir_del_estante_no_espera_en_la_ventana() {
        let mut i = de_muestra(P_ESTANTE);
        i.estante = crate::estante::Estante::de_texto("C:\\no existe\\nada.txt\n");
        unsafe { i.activar(Boton::EstanteAbrir(0)) };
        assert_eq!(i.fallo, "");
        while i.llega.lock().unwrap().is_empty() {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        unsafe { i.recibir() };
        assert_eq!(i.fallo, "No se pudo abrir: ¿sigue ahí?");
    }

    #[test]
    fn las_listas_largas_se_recorren_enteras() {
        let mut i = de_muestra(P_PORTA);
        i.porta.items = (0..8).map(|k| k.to_string()).collect();
        let mut vistos = Vec::new();
        for _ in 0..3 {
            vistos.extend(i.tanda(8));
            unsafe { i.activar(Boton::VerMas) };
        }
        assert_eq!((vistos, i.primera), ((0..8).collect(), 0));
        i.primera = 6;
        unsafe { i.activar(Boton::PortaQuitar(7)) };
        unsafe { i.activar(Boton::PortaQuitar(6)) };
        assert_eq!(i.primera, 3);
    }

    #[test]
    fn un_recordatorio_se_anade_y_se_quita() {
        let mut i = de_muestra(P_NOTAS);
        let antes = i.nota;
        i.mover_nota(-400 * DIA);
        assert_eq!(i.nota, antes, "no se puede elegir un dia pasado");
        assert!(mismo_programa("Spotify", "spotify premium") && mismo_programa("Google Chrome", "Chrome") && !mismo_programa("", "x") && !mismo_programa("Discord", "Spotify"));
        let ult = PAGINAS.len() as u8 - 1;
        assert_eq!((pasar(0, true), pasar(ult, false), pasar(2, false)), (ult, 0, 3));
        i.agenda.lista.clear();
        (0..5).for_each(|k| _ = i.agenda.anadir(antes + k, "x"));
        unsafe {
            i.activar(Boton::VerMas);
            i.activar(Boton::VerMas);
            assert_eq!(i.primera, 4);
            i.activar(Boton::VerMas);
        }
        assert_eq!(i.primera, 0);
    }

    #[test]
    fn la_pastilla_queda_redonda_y_transparente_por_fuera() {
        for abajo in [false, true] {
            let mut l = Lienzo::nuevo(448, 212, 1.0).unwrap();
            let v = vec![0x336699; 448 * 212];
            l.pastilla(&v, (120.0, 32.0), 16.0, abajo, 0x111111, 1.0);
            let px = l.copiar(0.0, 0.0, 448.0, 212.0);
            let y0 = if abajo { 180 } else { 0 };
            let a = |x: usize, y: usize| px[(y0 + y) * 448 + x];
            assert_eq!((a(224, 16), a(163, 16), a(284, 16), a(164, 0)), (0xFF33_6699, 0, 0, 0));
            assert_eq!(px.iter().filter(|p| **p != 0).count(), (0..32 * 448).filter(|i| a(i % 448, i / 448) != 0).count());
            assert!((0..32).all(|y| (0..224).all(|x| a(x, y) >> 24 == a(447 - x, y) >> 24)), "no es simetrica");
        }
    }

    /// Pasar el raton de un boton a otro redibuja solo esos dos: tiene que quedar igual que dibujandolo todo.
    #[test]
    fn retocar_un_boton_da_lo_mismo_que_dibujar_todo() {
        let _turno = crate::tema::TURNO.lock().unwrap_or_else(|e| e.into_inner());
        for (nombre, mut i) in vistas() {
            unsafe {
                i.dibujar();
                if !i.abierta {
                    continue;
                }
                i.pintar();
                let botones: Vec<Boton> = i.zonas.iter().map(|z| z.b).collect();
                for b in botones.into_iter().map(Some).chain([None]) {
                    let antes = std::mem::replace(&mut i.res, b);
                    i.retocar(antes);
                    let trozo = std::mem::take(&mut i.contenido);
                    i.pintar();
                    let mal: Vec<_> = (0..trozo.len()).filter(|k| trozo[*k] != i.contenido[*k]).map(|k| (k % ABIERTA.0 as usize, k / ABIERTA.0 as usize)).collect();
                    assert!(mal.is_empty(), "{nombre}, {b:?}: {} pixeles, {:?} a {:?}", mal.len(), mal.first(), mal.last());
                }
            }
        }
    }

    #[test]
    #[ignore = "mide tiempos"]
    fn cronometro_abrir() {
        let mide = |n: &str, f: &mut dyn FnMut()| {
            let a = std::time::Instant::now();
            f();
            println!("paso {n}: {:?}", a.elapsed());
        };
        for _ in 0..3 {
            let (mut s, mut m) = (None, None);
            mide("abrir salida", &mut || s = Audio::abrir(SALIDA));
            mide("abrir micro", &mut || m = Audio::abrir(MICRO));
            mide("releer salida", &mut || s.iter_mut().for_each(|a| a.leer()));
            mide("releer micro", &mut || m.iter_mut().for_each(|a| a.leer()));
        }
        let mut i = de_muestra(0);
        unsafe {
            i.dibujar();
            mide("13 cuadros a media fuerza", &mut || {
                let l = i.l.as_mut().unwrap();
                (0..13).for_each(|k| l.pastilla(&i.contenido, (200.0 + k as f64 * 16.0, 40.0 + k as f64 * 16.0), 20.0, false, FONDO(), 0.5));
            });
        }
    }

    #[test]
    #[ignore = "mide tiempos"]
    fn cronometro_isla() {
        for (nombre, mut i) in vistas().into_iter().filter(|v| v.0.starts_with("pagina")) {
            unsafe {
                i.dibujar();
                let a = std::time::Instant::now();
                (0..40).for_each(|_| i.pintar());
                let b = std::time::Instant::now();
                (0..40).for_each(|_| i.presentar());
                let c = std::time::Instant::now();
                i.res = i.zonas.last().map(|z| z.b);
                (0..40).for_each(|_| i.retocar(None));
                println!("isla {nombre}: pintar {:?}, presentar {:?}, retocar {:?}", (b - a) / 40, (c - b) / 40, c.elapsed() / 40);
            }
        }
    }

    /// Imagenes de todas las vistas en claro y oscuro: `ASCUA_SALIDA=<carpeta> cargo test --release -- --ignored exporta_isla`
    #[test]
    #[ignore = "genera imagenes para revisar"]
    fn exporta_isla() {
        let ruta = std::env::var("ASCUA_SALIDA").expect("ASCUA_SALIDA");
        crate::idioma::de_entorno();
        for (tema, n) in [(crate::config::TEMA_OSCURO, "oscuro"), (crate::config::TEMA_CLARO, "claro")] {
            crate::tema::elegir(tema);
            crate::tema::refrescar();
            for (nombre, mut i) in vistas() {
                if nombre.starts_with("pagina") {
                    // Con programas inventados: los de verdad no deben acabar en una imagen que se publica.
                    let (salida, micro, apps) = match crate::idioma::actual() {
                        crate::idioma::EN => ("Headphones", "Headset microphone", ["Video call", "Game", "Browser", "Recorder"]),
                        crate::idioma::PT => ("Fones de ouvido", "Microfone do fone", ["Videochamada", "Jogo", "Navegador", "Gravador"]),
                        _ => ("Auriculares", "Micrófono de los auriculares", ["Videollamada", "Juego", "Navegador", "Grabadora"]),
                    };
                    (i.sonido, i.micro) = (Audio::abrir(SALIDA), Audio::abrir(MICRO));
                    i.sonido.iter_mut().for_each(|a| a.de_muestra(salida, apps));
                    i.micro.iter_mut().for_each(|a| a.de_muestra(micro, apps));
                    i.uso = i.uso.take().map(|u| Uso { apps: u.apps.iter().map(|_| apps[0].into()).collect(), ..u });
                }
                unsafe { i.dibujar() };
                let l = i.l.as_mut().unwrap();
                let (an, al) = (l.ancho, l.alto);
                let px = l.copiar(0.0, 0.0, an as f64, al as f64);
                let b: Vec<u8> = [an as u32, al as u32].iter().chain(&px).flat_map(|v| v.to_le_bytes()).collect();
                std::fs::write(format!("{ruta}/{n}-{nombre}.bin"), b).unwrap();
            }
        }
    }

    #[test]
    fn el_resorte_converge_suave_y_conserva_velocidad() {
        let mut pos = (160.0, 32.0);
        let mut vel = (0.0, 0.0);
        let dest = ABIERTA;
        let mut quieto = false;
        let mut max_w = 0.0f64;
        for _ in 0..80 {
            let (p, v, q) = paso_resorte(pos, vel, dest, 0.015);
            pos = p;
            vel = v;
            max_w = max_w.max(pos.0);
            if q {
                quieto = true;
                break;
            }
        }
        assert!(quieto, "el resorte debe asentarse en menos de 1.2 s");
        assert_eq!(pos, dest);
        assert!(max_w >= dest.0, "debe alcanzar el destino con un rebote natural");
        assert!(paso_resorte((100.0, 32.0), (500.0, 0.0), (200.0, 60.0), 10.0).0.0.is_finite());
        assert_eq!(revelado_suave(0.0), 0.0);
        assert_eq!(revelado_suave(1.0), 1.0);
        assert!(revelado_suave(0.54) > 0.4 && revelado_suave(0.54) < 0.6);
        assert_eq!((codigo_teclado(0x0C0A), codigo_teclado(0x0409), codigo_teclado(0x0416)), ("ES", "EN", "PT"));
    }

    #[test]
    fn el_riel_derecho_y_el_pulso_de_voz_se_respetan() {
        let mut i = de_muestra(P_CLIMA);
        unsafe { i.dibujar() };
        assert_eq!(i.a, ABIERTA);
        // Todas las paginas y la chincheta quedan a la derecha del contenido y dentro del margen.
        for z in i.zonas.iter().filter(|z| matches!(z.b, Boton::Pagina(_) | Boton::Fijar)) {
            assert!(z.x >= 400.0 && z.x + z.w <= ABIERTA.0 - 8.0, "{:?} fuera del riel derecho: {}/{}", z.b, z.x, z.w);
        }
        // Con el micro activo y plegada, subir `nivel_voz` cambia la clave y redibuja; silenciado no.
        let mut p = de_muestra(P_CONTROLES);
        p.abierta = false;
        p.uso = Some(Uso { hay: true, mudo: false, apps: vec!["Discord".into()] });
        p.nivel_voz = 0;
        unsafe { p.dibujar() };
        let k0 = p.clave.clone();
        p.nivel_voz = 10;
        unsafe { p.dibujar() };
        assert_ne!(p.clave, k0, "con micro activo, un cambio de voz debe redibujar la pastilla");
        p.uso = Some(Uso { hay: true, mudo: true, apps: vec!["Discord".into()] });
        p.nivel_voz = 0;
        unsafe { p.dibujar() };
        let km = p.clave.clone();
        p.nivel_voz = 16;
        unsafe { p.dibujar() };
        assert_eq!(p.clave, km, "silenciado, el nivel no debe provocar repintados");
        // En el traductor vacio, la rueda debe dejar pasar el giro a las paginas siguientes/anteriores.
        let mut tr = de_muestra(P_TRADU);
        tr.agenda.traductor = true;
        tr.campo.clear();
        tr.tradu.salida.clear();
        assert!(!tr.rodar(true, true), "campo vacio no debe atrapar la rueda");
        assert!(!tr.rodar(false, false), "salida vacia no debe atrapar la rueda");
        assert_eq!(pasar(P_TRADU, true), P_PORTA);
        assert_eq!(pasar(P_TRADU, false), P_CONTROLES);
        // WM_MOUSEWHEEL sobre el traductor vacio (coordenadas de cliente) debe volver a Portapapeles o reiniciar en Controles.
        tr.raton = (150.0, 90.0);
        unsafe { tr.mensaje(WM_MOUSEWHEEL, (120u16 as usize) << 16, 0) };
        assert_eq!(tr.pagina, P_PORTA);
        tr.pagina = P_TRADU;
        tr.raton = (420.0, 90.0); // sobre el riel derecho siempre cambia de pagina
        unsafe { tr.mensaje(WM_MOUSEWHEEL, ((-120i16) as u16 as usize) << 16, 0) };
        assert_eq!(tr.pagina, P_CONTROLES);
        // Un aviso rapido nunca debe pisar un recordatorio/temporizador importante.
        let mut av = de_muestra(P_CONTROLES);
        av.abierta = false;
        unsafe {
            av.avisar(I_AVISO, 0, "Recordatorio".into(), "Texto".into());
            av.avisar_rapido(I_MICRO, 1, "Micro".into(), "Abierto".into());
        }
        assert_eq!(av.pasajero.as_ref().and_then(|q| q.texto.as_ref()).map(|t| t.0.as_str()), Some("Recordatorio"));
    }
}
