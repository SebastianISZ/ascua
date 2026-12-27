//! Ventanas de interfaz de Ascua: el desplegable de la bandeja y la ventana de gestion.
//! El desplegable resume lo principal; la ventana tiene una pagina por tema:
//! Mirador, Barra de tareas, Isla dinamica, Sonido y microfono, Apariencia, Perfiles, Rendimiento, Avisos y atajos, y General.
//! Todo existe en claro y en oscuro.
//! Ambas son ventanas en capas dibujadas por `Lienzo`; los clics se resuelven con una lista de zonas.

use crate::accesible::Tipo;
use crate::config::*;
use crate::idioma::t;
use crate::lienzo::*;
use crate::win::*;

pub const FLY_ANCHO: i32 = 360;
pub const FLY_ALTO: i32 = 542;
pub const GES_ANCHO: i32 = 960;
pub const GES_ALTO: i32 = 600;
/// Columna de contenido de la ventana de gestion.
const CX: f64 = 281.0;
const CW: f64 = 648.0;

pub const P_BARRA: u8 = 1;
const P_ISLA: u8 = 2;
const P_SONIDO: u8 = 3;
const P_APARIENCIA: u8 = 4;
const P_PERFILES: u8 = 5;
pub const P_RENDIMIENTO: u8 = 6;
pub const P_AVISOS: u8 = 7;
pub const P_GENERAL: u8 = 8;
/// Las primeras van bajo PERSONALIZAR; el resto, bajo SISTEMA.
const PERSONALES: usize = 6;
/// Paginas en el orden de la barra lateral: nombre e icono.
const PAGINAS: [(&str, u8); 9] = [("Mirador", 0), ("Barra de tareas", 1), ("Isla dinámica", 45), ("Sonido y micrófono", 2), ("Apariencia", 15), ("Perfiles", 19), ("Rendimiento", 3), ("Avisos y atajos", 20), ("General", 4)];
/// Nombres de los perfiles, en el orden de `Config::perfiles`.
pub const NOMBRES_PERFIL: [&str; PERFILES] = ["Trabajo", "Juego", "Descanso"];
/// Letras de los atajos (con Ctrl + Alt + Mayus), en el orden de los bits de `Contexto::ocupados`.
pub const LETRAS: [char; 5] = ['M', 'V', 'P', 'C', 'S'];

/// Lo que la ventana de gestion muestra y no esta en la configuracion.
#[derive(Clone, Copy, PartialEq, Default)]
pub struct Contexto {
    pub pagina: u8,
    /// Lado de la pantalla donde esta la barra de tareas (`posicion.rs`).
    pub lado: u8,
    /// Si este Windows deja elegir ese lado; None mientras se averigua.
    pub movible: Option<bool>,
    /// La placa tiene sensores que Ascua sabe leer; si no, no se mencionan.
    pub placa: bool,
    pub sensores: bool,
    pub arranque: crate::arranque::Arranque,
    /// El equipo tiene bateria.
    pub bateria: bool,
    /// Se esta moviendo el Mirador.
    pub moviendo: bool,
    /// Perfil que se va a reemplazar si se pulsa otra vez.
    pub confirmar: Option<u8>,
    /// Atajos que otro programa ya tenia: un bit por letra.
    pub ocupados: u8,
}

/// Consumo propio de Ascua, ya formateado para mostrar.
#[derive(Default, Clone)]
pub struct Consumo {
    pub ram: String,
    pub cpu: String,
    pub hist: Vec<f32>,
}
const RADIO: f64 = 16.0;
/// Opacidad del color sobre el vidrio de estas ventanas: mas texto que en el mezclador, algo menos transparente.
pub const VIDRIO: f64 = 0.70;

use crate::tema::*;

#[derive(Clone, Copy, PartialEq)]
pub enum Accion {
    Alt(usize),
    Tema(u8),
    Tono(u8),
    Barra(u8),
    Traslucida(u8),
    Ocultar,
    InicioEstilo,
    Graficas,
    Bateria,
    Esquina(u8),
    Tamano(u8),
    Mover,
    UsarPerfil(u8),
    GuardarPerfil(u8),
    AvisoTemp,
    TempMax(u8),
    AvisoDisco,
    DiscoMax(u8),
    ProbarAviso,
    Atajos,
    Novedades,
    Pagina(u8),
    Mezclador,
    AbrirMezclador,
    Micro,
    AbrirMicro,
    /// Saca los iconos de la flecha de iconos ocultos.
    Fijar,
    Isla(u8),
    IslaLugar(u8),
    VerIsla(u8),
    Lado(u8),
    Dispositivos,
    Sensores,
    Arranque,
    Idioma(u8),
    Carpeta,
    Gestion,
    Salir,
    Cerrar,
    Minimizar,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Dir {
    Izq,
    Der,
    Arriba,
    Abajo,
}

/// Control enfocado con el teclado. Lo que el raton tenga debajo no cuenta: ni se parte de ahi ni Intro lo activa.
pub fn foco(teclado: bool, resaltado: Option<Accion>) -> Option<Accion> {
    resaltado.filter(|_| teclado)
}

/// Control al que lleva una flecha: el mas cercano en esa direccion, con preferencia por los alineados.
/// Si no hay ninguno hacia ese lado, el foco no se mueve. Sin foco previo, el primero.
pub fn vecino(zonas: &[Zona], actual: Option<Accion>, dir: Dir) -> Option<Accion> {
    let Some(o) = actual.and_then(|a| zonas.iter().find(|z| z.a == a)) else { return zonas.first().map(|z| z.a) };
    // Distancia entre bordes en cada eje: 0 si se solapan.
    let hueco = |a: f64, la: f64, b: f64, lb: f64| (b - (a + la)).max(a - (b + lb)).max(0.0);
    let centro = |z: &Zona| (z.x + z.w / 2.0, z.y + z.h / 2.0);
    let (ox, oy) = centro(o);
    let mut mejor: Option<(f64, Accion)> = None;
    for z in zonas.iter().filter(|z| z.a != o.a) {
        let (zx, zy) = centro(z);
        let (hx, hy) = (hueco(o.x, o.w, z.x, z.w), hueco(o.y, o.h, z.y, z.h));
        let (hacia, avance, desvio, lateral) = match dir {
            Dir::Izq => (z.x + z.w <= o.x + 1.0, hx, hy, (zy - oy).abs()),
            Dir::Der => (z.x >= o.x + o.w - 1.0, hx, hy, (zy - oy).abs()),
            Dir::Arriba => (z.y + z.h <= o.y + 1.0, hy, hx, (zx - ox).abs()),
            Dir::Abajo => (z.y >= o.y + o.h - 1.0, hy, hx, (zx - ox).abs()),
        };
        if !hacia {
            continue;
        }
        let coste = avance + desvio * 3.0 + lateral * 0.1;
        if mejor.map_or(true, |(m, _)| coste < m) {
            mejor = Some((coste, z.a));
        }
    }
    Some(mejor.map_or(o.a, |(_, a)| a))
}

pub struct Zona {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub a: Accion,
}

pub struct Ventana {
    pub hwnd: HWND,
    pub gestion: bool,
    pub l: Lienzo,
    pub zonas: Vec<Zona>,
    pub hover: Option<Accion>,
    pub rastreando: bool,
    pub cierre_ms: u64,
    pub rebote: bool,
    pub esc: f64,
    /// Lo ultimo dibujado de forma completa: si no cambia, solo se repinta lo vivo (cifras y grafico).
    pub clave: Option<(Config, Contexto, Option<Accion>, bool, String)>,
    pub pagina: u8,
    /// true si el foco se movio con el teclado (se dibuja el anillo); el raton lo apaga.
    pub teclado: bool,
    /// Ultima posicion del raton: Windows repite WM_MOUSEMOVE al repintar aunque no se haya movido.
    pub raton: (i32, i32),
    pub fondos: Vec<Vec<u32>>,
    /// Lo que hay detras, desenfocado, cuando se tomo y el color con el que se compuso.
    cristal: Option<crate::cristal::Cristal>,
    pub foto_ms: u64,
    tinte: Color,
}

/// Zonas que cambian con el tiempo (diseno): en la gestion la tarjeta En vivo (la primera) y el consumo de la pagina
/// Rendimiento; en el desplegable las cifras.
const REG_GES: [(f64, f64, f64, f64); 4] = [(20.0, 531.0, 200.0, 28.0), (300.0, 146.0, 240.0, 30.0), (300.0, 202.0, 240.0, 30.0), (570.0, 166.0, 332.0, 79.0)];
const REG_FLY: [(f64, f64, f64, f64); 1] = [(182.0, 12.0, 164.0, 26.0)];

/// Anillo de foco de teclado (2 px, carbon, contraste 15:1): solo se dibuja al navegar con Tab o flechas.
fn anillo(l: &mut Lienzo, activo: bool, x: f64, y: f64, w: f64, h: f64, r: f64) {
    if activo && l.foco {
        l.contorno(x - 1.0, y - 1.0, w + 2.0, h + 2.0, r + 1.0, CARBON(), 2.0);
    }
}

fn interruptor(l: &mut Lienzo, x: f64, y: f64, on: bool) {
    #[cfg(test)]
    crate::idioma::CAJAS.with(|c| c.borrow_mut().push((x - 6.0, y, x + 40.0, y + 22.0, "interruptor".into())));
    l.palanca(x, y, on);
}

fn boton(l: &mut Lienzo, x: f64, y: f64, w: f64, h: f64, txt: &str, primario: bool, hover: bool) {
    if primario {
        l.realce(x, y, w, h, 14.0);
        if hover {
            l.rrect(x, y, w, h, 14.0, rgb(255, 255, 255), 0.18);
        }
        l.texto_centrado(x + w / 2.0, y + h / 2.0 - 10.0, txt, F_SEMI14, OSCURO);
    } else {
        let a = if hover { 0.06 } else { 0.0 };
        l.velo(x, y, w, h, 14.0, CARBON(), (0.12 + a, 0.07 + a));
        l.filo(x, y, w, h, 14.0);
        l.texto_centrado(x + w / 2.0, y + h / 2.0 - 10.0, txt, F_SEMI14, TEXTO());
    }
    anillo(l, hover, x, y, w, h, 14.0);
}

/// Interruptor de una seccion de Mirador en el desplegable: icono sobre su nombre.
fn seccion(l: &mut Lienzo, z: &mut Vec<Zona>, hover: Option<Accion>, x: f64, ico: u8, nombre: &str, on: bool, idx: usize) {
    let (y, a) = (134.0, Accion::Alt(idx));
    l.sello(x, y, 44.0, 12.0, on.then(ACENTO));
    if hover == Some(a) {
        l.rrect(x, y, 44.0, 44.0, 12.0, CARBON(), 0.08);
    }
    anillo(l, hover == Some(a), x, y, 44.0, 44.0, 12.0);
    l.icono(ico, x + 12.0, y + 12.0, if on { ACENTO_TXT() } else { TENUE() });
    l.texto_centrado(x + 22.0, 182.0, nombre, F_REG11, if on { TEXTO() } else { TENUE() });
    z.push(Zona { x, y, w: 44.0, h: 66.0, a });
}

/// Fondo de toda tarjeta: liso; encendida o elegida lleva un velo del acento y su borde.
fn carta(l: &mut Lienzo, (x, y, w, h, r): (f64, f64, f64, f64, f64), on: bool, encima: bool) {
    l.sombra(x, y, w, h, r, CARBON_FIJO, if oscuro() { 0.16 } else { 0.05 });
    l.rrect(x, y, w, h, r, TARJ(), l.capa());
    if on {
        l.velo(x, y, w, h, r, ACENTO(), (0.22, 0.10));
        l.borde(x, y, w, h, r, ACENTO(), 0.55);
    } else {
        l.filo(x, y, w, h, r);
    }
    if encima {
        l.rrect(x, y, w, h, r, CARBON(), 0.06);
    }
    anillo(l, encima, x, y, w, h, r);
}

/// Carcasa de una tarjeta del desplegable.
fn tarjeta(l: &mut Lienzo, (x, y, w, h): (f64, f64, f64, f64), on: bool, encima: bool) {
    carta(l, (x, y, w, h, 16.0), on, encima);
}

pub fn dibujar_flyout(l: &mut Lienzo, cfg: &Config, ctx: &Contexto, estado: &str, hover: Option<Accion>) -> Vec<Zona> {
    let mut z = Vec::new();
    l.fondo(FONDO());
    l.brillo(340.0, 0.0, 240.0, ACENTO_2(), 0.10);
    l.marca(16.0, 16.0, 36.0);
    l.texto(62.0, 11.0, "ascua", F_SEMI20, TEXTO(), false);
    l.texto(62.0, 38.0, estado, F_REG12, SEC(), false);

    // Mirador y sus secciones
    let (on, a) = (cfg.v[MIRADOR], Accion::Alt(MIRADOR));
    tarjeta(l, (16.0, 72.0, 328.0, 140.0), on, false);
    if hover == Some(a) {
        l.rrect(20.0, 76.0, 320.0, 52.0, 12.0, CARBON(), 0.05);
    }
    anillo(l, hover == Some(a), 20.0, 76.0, 320.0, 52.0, 12.0);
    l.sello(28.0, 84.0, 36.0, 10.0, on.then(ACENTO));
    l.icono(0, 36.0, 92.0, if on { ACENTO_TXT() } else { TENUE() });
    l.texto(76.0, 82.0, "Mirador", F_SEMI14, TEXTO(), false);
    l.texto(76.0, 103.0, "Elige qué secciones muestra", F_REG12, SEC(), false);
    interruptor(l, 292.0, 91.0, on);
    z.push(Zona { x: 20.0, y: 76.0, w: 320.0, h: 52.0, a });
    let items: [(usize, u8, &str); 6] = [(CPU, 5, "CPU"), (MEM, 6, "RAM"), (GPU, 7, "GPU"), (DISCO, 8, "Disco"), (RED, 9, "Red"), (PROC, 10, "Procesos")];
    for (i, (idx, ic, n)) in items.into_iter().enumerate() {
        seccion(l, &mut z, hover, 28.0 + i as f64 * 52.0, ic, n, cfg.v[idx], idx);
    }

    // Estilo de la barra de tareas
    let estilo_mostrado = match hover {
        Some(Accion::Barra(i)) => i,
        _ => cfg.barra,
    };
    tarjeta(l, (16.0, 224.0, 328.0, 158.0), false, false);
    l.sello(28.0, 236.0, 36.0, 10.0, None);
    l.icono(1, 36.0, 244.0, SEC());
    l.texto(76.0, 234.0, "Barra de tareas", F_SEMI14, TEXTO(), false);
    l.texto(76.0, 255.0, &format!("{}: {}", t("Estilo"), t(ESTILOS[estilo_mostrado as usize % ESTILOS.len()].0)), F_REG12, if hover.is_some_and(|h| matches!(h, Accion::Barra(_))) { ACENTO_TXT() } else { SEC() }, false);
    for i in 0..crate::barra::ESTILOS {
        let (x, y) = (28.0 + (i % 4) as f64 * 78.0, 282.0 + (i / 4) as f64 * 30.0);
        eleccion(l, &mut z, hover, (x, y, 70.0, 26.0, 8.0), cfg.barra == i, Accion::Barra(i));
        miniatura(l, (x + 4.0, y + 3.0, 62.0, 20.0, 4.0), i, 0, ctx.lado);
    }

    let accesos = [(Accion::AbrirMezclador, 2, "Mezclador", false), (Accion::AbrirMicro, 25, "Micrófono", false), (Accion::VerIsla(crate::isla::P_CONTROLES), 45, "Isla", false), (Accion::Alt(CONG_TAPADO), 11, "Pausa", false)];
    for (i, (a, ico, n, on)) in accesos.into_iter().enumerate() {
        let x = 16.0 + i as f64 * 84.0;
        eleccion(l, &mut z, hover, (x, 394.0, 76.0, 72.0, 16.0), on, a);
        l.sello(x + 21.0, 401.0, 34.0, 10.0, Some(ACENTO()));
        l.icono(ico, x + 28.0, 408.0, ACENTO_TXT());
        l.texto_centrado(x + 38.0, 441.0, n, F_REG12, TEXTO());
    }

    boton(l, 16.0, 482.0, 236.0, 44.0, "Abrir gestión", true, hover == Some(Accion::Gestion));
    z.push(Zona { x: 16.0, y: 482.0, w: 236.0, h: 44.0, a: Accion::Gestion });
    boton(l, 262.0, 482.0, 82.0, 44.0, "Salir", false, hover == Some(Accion::Salir));
    z.push(Zona { x: 262.0, y: 482.0, w: 82.0, h: 44.0, a: Accion::Salir });
    z
}

/// Cifras vivas del desplegable: memoria y procesador de Ascua junto al nombre.
fn vivo_flyout(l: &mut Lienzo, con: &Consumo) {
    let chip = |l: &mut Lienzo, x: f64, w: f64, c: Color, t: &str| {
        l.rrect(x, 14.0, w, 22.0, 11.0, CARBON(), 0.07);
        l.circulo(x + 11.0, 25.0, 3.0, c);
        l.texto(x + 20.0, 17.0, t, F_REG12, TEXTO(), false);
    };
    chip(l, 184.0, 76.0, ACENTO(), &con.ram);
    chip(l, 268.0, 76.0, ACENTO_2(), &con.cpu);
}

fn nav(l: &mut Lienzo, z: &mut Vec<Zona>, hover: Option<Accion>, y: f64, ico: u8, txt: &str, activo: bool, a: Accion) {
    let (x, w, h) = (12.0, 216.0, 36.0);
    if activo {
        l.velo(x, y, w, h, 12.0, ACENTO(), (0.28, 0.16));
        l.filo(x, y, w, h, 12.0);
    } else if hover == Some(a) {
        l.rrect(x, y, w, h, 12.0, CARBON(), 0.06);
    }
    anillo(l, hover == Some(a), x, y, w, h, 12.0);
    if activo {
        l.realce(17.0, y + 5.0, 26.0, 26.0, 8.0);
    } else {
        l.sello(17.0, y + 5.0, 26.0, 8.0, None);
    }
    l.icono_de(ico, 20.5, y + 8.5, 19.0, if activo { CARBON_FIJO } else { SEC() });
    l.texto(54.0, y + 8.0, txt, if activo { F_SEMI14 } else { F_REG14 }, if activo { TEXTO() } else { SEC() }, false);
    z.push(Zona { x, y, w, h, a });
}

/// Teja de una parte del Mirador: icono, nombre e interruptor. Toda la teja es zona de clic.
fn teja(l: &mut Lienzo, z: &mut Vec<Zona>, hover: Option<Accion>, (x, y, w): (f64, f64, f64), ico: u8, nombre: &str, on: bool, a: Accion) {
    let h = 56.0;
    carta(l, (x, y, w, h, 14.0), on, hover == Some(a));
    l.sello(x + 10.0, y + 10.0, 36.0, 10.0, on.then(ACENTO));
    l.icono(ico, x + 18.0, y + 18.0, if on { ACENTO_TXT() } else { TENUE() });
    interruptor(l, x + w - 52.0, y + 17.0, on);
    l.texto(x + 56.0, y + 19.0, nombre, F_SEMI13, if on { TEXTO() } else { SEC() }, false);
    z.push(Zona { x, y, w, h, a });
}

/// Tarjeta de opcion con interruptor: toda la tarjeta responde. Con `estado` muestra ese texto en vez del interruptor.
fn opcion(l: &mut Lienzo, z: &mut Vec<Zona>, hover: Option<Accion>, (x, y, w): (f64, f64, f64), ico: u8, nombre: &str, desc: &str, on: bool, estado: Option<&str>, a: Option<Accion>) {
    let h = 72.0;
    let encima = a.is_some() && hover == a;
    carta(l, (x, y, w, h, 16.0), on, encima);
    l.sello(x + 16.0, y + 18.0, 36.0, 10.0, on.then(ACENTO));
    l.icono(ico, x + 24.0, y + 26.0, if on { ACENTO_TXT() } else { TENUE() });
    l.texto(x + 64.0, y + 15.0, nombre, F_SEMI14, TEXTO(), false);
    l.texto(x + 64.0, y + 37.0, desc, F_REG12, SEC(), false);
    match estado {
        Some(t) => l.texto(x + w - 24.0, y + 27.0, t, F_SEMI13, if on { ACENTO_TXT() } else { SEC() }, true),
        None => interruptor(l, x + w - 56.0, y + 25.0, on),
    }
    if let Some(a) = a {
        z.push(Zona { x, y, w, h, a });
    }
}

/// Carcasa de una tarjeta que se elige entre varias (estilo, tema, tono).
fn eleccion(l: &mut Lienzo, z: &mut Vec<Zona>, hover: Option<Accion>, (x, y, w, h, r): (f64, f64, f64, f64, f64), sel: bool, a: Accion) {
    carta(l, (x, y, w, h, r), sel, hover == Some(a));
    z.push(Zona { x, y, w, h, a });
}

/// Fila de opciones cortas de la misma medida: solo el nombre, centrado.
fn fila(l: &mut Lienzo, z: &mut Vec<Zona>, hover: Option<Accion>, (x, y, w, h, paso): (f64, f64, f64, f64, f64), nombres: &[&str], ahora: u8, a: fn(u8) -> Accion) {
    for (i, n) in nombres.iter().enumerate() {
        let (x, sel) = (x + i as f64 * paso, ahora == i as u8);
        eleccion(l, z, hover, (x, y, w, h, 12.0), sel, a(i as u8));
        l.texto_centrado(x + w / 2.0, y + h / 2.0 - 9.0, n, if sel { F_SEMI13 } else { F_REG12 }, if sel { TEXTO() } else { SEC() });
    }
}

const ESTILOS: [(&str, &str); crate::barra::ESTILOS as usize] = [
    ("Normal", "Como la trae Windows"),
    ("Transparente", "Se ve tu fondo de pantalla detrás"),
    ("Vidrio", "Translúcida, con un toque de tu color"),
    ("Sólido", "Un solo color, el de tu tono"),
    ("Islas", "Bloques separados sobre tu fondo de pantalla"),
    ("Píldoras", "Bloques con los extremos redondos"),
    ("Flotante", "Una sola pieza separada de los bordes"),
    ("Pestañas", "Bloques pegados al borde de la pantalla"),
    ("Cápsula", "Una barra continua con extremos redondos"),
    ("Cristal", "Islas con brillo de vidrio y tu acento"),
    ("Cinta", "Una pieza continua pegada al borde"),
    ("Arco", "Bloques suaves con fino contorno de color"),
];

fn cabecera(l: &mut Lienzo, titulo: &str, sub: &str) {
    l.texto(CX, 56.0, titulo, F_SEMI26, TEXTO(), false);
    l.texto(CX, 94.0, sub, F_REG14, SEC(), false);
}

fn rotulo(l: &mut Lienzo, y: f64, t: &str) {
    l.texto(CX, y, t, F_REG11, SEC(), false);
}

fn accion_boton(l: &mut Lienzo, z: &mut Vec<Zona>, hover: Option<Accion>, x: f64, y: f64, w: f64, t: &str, primario: bool, a: Accion) {
    boton(l, x, y, w, 40.0, t, primario, hover == Some(a));
    z.push(Zona { x, y, w, h: 40.0, a });
}

const NOMBRES_TRASLUCIDA: [&str; 4] = ["Ninguna", "Suave", "Media", "Alta"];

/// Pantalla en miniatura con la barra de tareas en el estilo `modo`, del lado y con el color que tiene de verdad.
fn miniatura(l: &mut Lienzo, (x, y, w, h, r): (f64, f64, f64, f64, f64), modo: u8, traslucida: u8, lado: u8) {
    let abajo = lado == crate::posicion::ABAJO;
    let op = crate::barra::OPACIDAD[traslucida as usize % 4] as f64 / 255.0;
    l.rrect(x, y, w, h, r, FONDO(), 1.0);
    l.rrect_deg(x, y, w, h, r, ACENTO(), ACENTO_2(), if oscuro() { 0.42 } else { 0.50 }); // el fondo de pantalla, con su color
    let g = w > 300.0;
    let k = if g { 1.0 } else { w / 96.0 };
    let (bh, m, t, paso, n, rb) = if g { (26.0, 6.0, 12.0, 20.0, 7, 3.0) } else { (12.0 * k, 3.0 * k, 5.0 * k, 8.0 * k, 4, 1.5 * k) };
    let by = if abajo { y + h - bh } else { y };
    let osc = barra_oscura();
    let base = if osc { rgb(32, 30, 28) } else { rgb(243, 240, 236) };
    let (cr, cg, cb) = color_barra();
    if lado >= crate::posicion::IZQUIERDA {
        let der = lado == crate::posicion::DERECHA;
        let bx = if der { x + w - bh } else { x };
        let (c, o) = match modo {
            crate::barra::TRANSPARENTE => (base, 0.0),
            crate::barra::VIDRIO => (rgb(cr, cg, cb), 0.55 * op),
            crate::barra::SOLIDO => (rgb(cr, cg, cb), op),
            _ => (base, op),
        };
        if crate::barra::recortada(modo) {
            use crate::barra::{ARCO, CAPSULA, CINTA, CRISTAL, PILDORAS};
            // Los mismos bloques, uno encima de otro.
            let aire = (bh * 0.12).max(1.0);
            let una = [(y + aire, h - 2.0 * aire)];
            let tres = [(y + aire, h * 0.18), (y + h * 0.31, h * 0.38), (y + h * 0.76, h * 0.24 - aire)];
            let ancho = bh - 2.0 * aire;
            let redondo = match modo {
                PILDORAS | CAPSULA => ancho / 2.0,
                ARCO => (ancho / 2.0).min(5.0 * k),
                CRISTAL => (ancho / 2.0).min(4.0 * k),
                _ => ancho / 4.0,
            };
            let fill = if modo == CRISTAL { rgb(cr, cg, cb) } else { base };
            let fo = if modo == CRISTAL { (0.65 * op).max(0.25) } else { op };
            for &(by, al) in if crate::barra::continua(modo) { &una[..] } else { &tres[..] } {
                let bx0 = if modo == CINTA && der { bx + aire } else if modo == CINTA { bx } else { bx + aire };
                let an0 = if modo == CINTA { bh - aire } else { ancho };
                l.rrect(bx0, by, an0, al, redondo, fill, fo);
                if g && (modo == ARCO || modo == CRISTAL) {
                    l.borde(bx0, by, an0, al, redondo, ACENTO(), if modo == ARCO { 0.70 } else { 0.45 });
                }
            }
        } else {
            l.rrect(bx, y, bh, h, r.min(bh / 2.0), c, o);
            l.rrect(if der { bx } else { bx + bh / 2.0 }, y, bh / 2.0, h, 0.0, c, o);
        }
        let (n, d) = (3, h / 4.0);
        for i in 0..n {
            let t = t.min(d * 0.7);
            l.rrect(bx + (bh - t) / 2.0, y + d * (i + 1) as f64 - t / 2.0, t, t, rb, [rgb(62, 123, 214), rgb(232, 116, 42), rgb(63, 163, 122)][i], 1.0);
        }
        return l.borde(x, y, w, h, r, BORDE(), 1.0);
    }
    match modo {
        crate::barra::NORMAL => l.tapa(x, by, w, bh, r, base, op, abajo),
        crate::barra::TRANSPARENTE => l.borde(x + 1.0, by + 1.0, w - 2.0, bh - 2.0, r.min(bh / 2.0), if osc { rgb(255, 255, 255) } else { CARBON_FIJO }, 0.42),
        crate::barra::VIDRIO => {
            l.tapa(x, by, w, bh, r, rgb(cr, cg, cb), 0.50 * op, abajo);
            l.rrect(x + 2.0, by + if abajo { 1.0 } else { bh - 2.0 }, (w - 4.0).max(2.0), 1.5, 0.75, BLANCO, if osc { 0.25 } else { 0.45 });
        }
        crate::barra::SOLIDO => {
            l.tapa(x, by, w, bh, r, mezcla(rgb(cr, cg, cb), ACENTO(), 0.28), op, abajo);
            l.borde(x + 0.5, by + 0.5, w - 1.0, bh - 1.0, r.min(bh / 2.0), ACENTO(), 0.55);
        }
        _ => {}
    }
    let ancho_ap = (n - 1) as f64 * paso + t;
    let ini = x + (w - ancho_ap) / 2.0;
    let (izq, der) = if g { (74.0, 110.0) } else { (18.0 * k, 26.0 * k) };
    if crate::barra::recortada(modo) {
        use crate::barra::{ARCO, CAPSULA, CINTA, CRISTAL, PESTANAS, PILDORAS};
        let aire = if g { 3.0 } else { 2.0 * k };
        let (alto, r0) = (bh - 2.0 * aire, if g { 7.0 } else { 3.0 * k });
        let pegada = matches!(modo, PESTANAS | CINTA);
        // En Pestanas y Cinta, los bloques de los extremos se apartan de la esquina redondeada de la pantalla.
        let e = if pegada { (r * 0.7).max(m) } else { m };
        let tres = [(x + e, izq - e + m), (ini - m, ancho_ap + 2.0 * m), (x + w - m - der, der + m - e)];
        let una = [(x + e, w - 2.0 * e)];
        let fill = if modo == CRISTAL { rgb(cr, cg, cb) } else { base };
        let fo = if modo == CRISTAL { (0.68 * op).max(0.30) } else { op };
        for &(bx, bw) in if crate::barra::continua(modo) { &una[..] } else { &tres[..] } {
            let rr = match modo {
                PILDORAS | CAPSULA => alto / 2.0,
                ARCO => if g { 10.0 } else { 4.8 * k },
                CRISTAL => if g { 8.5 } else { 3.8 * k },
                CINTA => if g { 9.0 } else { 4.2 * k },
                _ => r0,
            };
            if pegada {
                l.tapa(bx, if abajo { by + aire } else { by }, bw, bh - aire, rr, fill, fo, !abajo);
            } else {
                l.rrect(bx, by + aire, bw, alto, rr, fill, fo);
                if modo == CRISTAL {
                    l.rrect(bx + rr * 0.35, by + aire + 1.0, (bw - rr * 0.7).max(2.0), (alto * 0.34).max(1.5), 1.0, BLANCO, if osc { 0.22 } else { 0.38 });
                }
            }
            let (bc, ba) = match modo {
                ARCO => (ACENTO(), if g { 0.85 } else { 0.80 }),
                CRISTAL => (ACENTO(), if g { 0.62 } else { 0.58 }),
                PILDORAS | CAPSULA => (if osc { rgb(255, 255, 255) } else { CARBON_FIJO }, if g { 0.30 } else { 0.26 }),
                _ => (if osc { rgb(255, 255, 255) } else { CARBON_FIJO }, if g { 0.24 } else { 0.20 }),
            };
            if !pegada {
                l.borde(bx, by + aire, bw, alto, rr, bc, ba);
            }
        }
    }
    let ty = by + (bh - t) / 2.0;
    for i in 0..n {
        let c = [rgb(62, 123, 214), rgb(196, 186, 172), rgb(242, 179, 61), rgb(42, 168, 184), rgb(232, 116, 42), rgb(63, 163, 122), rgb(155, 79, 196)][i as usize];
        l.rrect(ini + i as f64 * paso, ty, t, t, rb, c, 1.0);
    }
    let letra = if osc { rgb(255, 255, 255) } else { CARBON_FIJO };
    l.rrect(x + 2.0 * m, ty, izq - 2.0 * m, t, rb, letra, 0.5);
    l.rrect(x + w - der, ty, der - 2.0 * m, t, rb, letra, 0.5);
    l.borde(x, y, w, h, r, BORDE(), 1.0);
}

pub fn dibujar_gestion(l: &mut Lienzo, cfg: &Config, ctx: &Contexto, hover: Option<Accion>) -> Vec<Zona> {
    let mut z = Vec::new();
    l.fondo(FONDO());
    l.brillo(830.0, -30.0, 340.0, ACENTO_2(), 0.22); // brasa de fondo, arriba a la derecha
    l.rrect(0.0, 41.0, 240.0, GES_ALTO as f64 - 41.0, 0.0, LATERAL(), l.capa());
    // barra de titulo
    l.marca(14.0, 8.0, 24.0);
    l.texto(46.0, 9.0, "ascua", F_SEMI16, TEXTO(), false);
    let min_h = hover == Some(Accion::Minimizar);
    let cer_h = hover == Some(Accion::Cerrar);
    if min_h {
        l.rrect(884.0, 4.0, 32.0, 32.0, 8.0, CARBON(), 0.08);
    }
    if cer_h {
        l.rrect(920.0, 4.0, 32.0, 32.0, 8.0, rgb(248, 113, 113), 0.9);
    }
    anillo(l, min_h, 884.0, 4.0, 32.0, 32.0, 8.0);
    anillo(l, cer_h, 920.0, 4.0, 32.0, 32.0, 8.0);
    l.rrect(892.0, 19.0, 16.0, 2.0, 1.0, SEC(), 1.0);
    for i in 0..16 {
        let d = i as f64;
        l.circulo(928.0 + d * 0.9 + 0.5, 12.5 + d * 0.9, 1.0, if cer_h { TEXTO() } else { SEC() });
        l.circulo(928.0 + d * 0.9 + 0.5, 27.0 - d * 0.9, 1.0, if cer_h { TEXTO() } else { SEC() });
    }
    l.rrect(0.0, 40.0, 960.0, 1.0, 0.0, BORDE(), 1.0);
    l.rrect(240.0, 41.0, 1.0, GES_ALTO as f64 - 41.0, 0.0, BORDE(), 1.0);
    // navegacion
    l.texto(24.0, 56.0, "PERSONALIZAR", F_REG11, SEC(), false);
    l.texto(24.0, 314.0, "SISTEMA", F_REG11, SEC(), false);
    for (i, (nombre, ico)) in PAGINAS.iter().enumerate() {
        let y = if i < PERSONALES { 78.0 + i as f64 * 38.0 } else { 336.0 + (i - PERSONALES) as f64 * 38.0 };
        nav(l, &mut z, hover, y, *ico, nombre, ctx.pagina == i as u8, Accion::Pagina(i as u8));
    }
    // tarjeta En vivo: carcasa y rotulos fijos (las cifras se pintan aparte)
    carta(l, (12.0, 504.0, 216.0, 80.0, 14.0), false, false);
    l.circulo(28.0, 524.0, 3.5, ACENTO());
    l.texto(40.0, 517.0, "EN VIVO", F_REG11, SEC(), false);
    l.texto(28.0, 561.0, "RAM", F_REG11, TENUE(), false);
    l.texto(124.0, 561.0, "CPU", F_REG11, TENUE(), false);

    match ctx.pagina {
        P_BARRA => pagina_barra(l, &mut z, cfg, ctx, hover),
        P_ISLA => pagina_isla(l, &mut z, cfg, ctx, hover),
        P_SONIDO => pagina_sonido(l, &mut z, cfg, hover),
        P_APARIENCIA => pagina_apariencia(l, &mut z, cfg, hover),
        P_RENDIMIENTO => pagina_rendimiento(l, &mut z, cfg, ctx, hover),
        P_PERFILES => pagina_perfiles(l, &mut z, cfg, ctx, hover),
        P_AVISOS => pagina_avisos(l, &mut z, cfg, ctx, hover),
        P_GENERAL => pagina_general(l, &mut z, cfg, ctx, hover),
        _ => pagina_mirador(l, &mut z, cfg, ctx, hover),
    }
    // Al final: Tab recorre primero la navegacion y los controles, y termina en los botones de la ventana.
    z.push(Zona { x: 884.0, y: 4.0, w: 32.0, h: 32.0, a: Accion::Minimizar });
    z.push(Zona { x: 920.0, y: 4.0, w: 32.0, h: 32.0, a: Accion::Cerrar });
    z
}

fn pagina_mirador(l: &mut Lienzo, z: &mut Vec<Zona>, cfg: &Config, ctx: &Contexto, hover: Option<Accion>) {
    let y = 60.0;
    l.rrect_deg(CX, y, CW, 100.0, 20.0, ACENTO(), ACENTO_2(), 1.0);
    l.brillo(CX + CW - 66.0, y + 40.0, 58.0, BLANCO, 0.30); // luz tras la marca, sin salirse de la tarjeta
    l.filo(CX, y, CW, 100.0, 20.0);
    l.marca(CX + CW - 104.0, y + 12.0, 76.0);
    l.texto(CX + 28.0, y + 12.0, "Mirador", F_SEMI26, CARBON_FIJO, false);
    l.texto(CX + 28.0, y + 51.0, "Panel de monitoreo del escritorio", F_REG14, CARBON_FIJO, false);
    let (on, a) = (cfg.v[MIRADOR], Accion::Alt(MIRADOR));
    let (px, py) = (CX + CW - 268.0, y + 32.0);
    l.rrect(px, py, 130.0, 36.0, 18.0, CARBON_FIJO, 1.0);
    if hover == Some(a) {
        l.rrect(px, py, 130.0, 36.0, 18.0, BLANCO, 0.10);
        if l.foco {
            l.contorno(px - 3.0, py - 3.0, 136.0, 42.0, 21.0, CARBON_FIJO, 2.0); // siempre sobre naranja: carbon en los dos temas
        }
    }
    interruptor(l, px + 7.0, py + 7.0, on);
    l.texto(px + 57.0, py + 9.0, if on { "Visible" } else { "Oculto" }, F_SEMI13, rgb(255, 244, 228), false);
    z.push(Zona { x: px, y: py, w: 130.0, h: 36.0, a });

    rotulo(l, 176.0, "SECCIONES VISIBLES");
    l.texto(CX + CW, 175.0, &cuantas(&cfg.secciones()), F_REG12, SEC(), true);
    for (i, (idx, ic, n)) in SECCIONES.iter().enumerate() {
        let (col, fila) = ((i % 3) as f64, (i / 3) as f64);
        teja(l, z, hover, (CX + col * 220.0, 198.0 + fila * 66.0, 208.0), *ic, n, cfg.v[*idx], Accion::Alt(*idx));
    }
    // Sin bateria en el equipo no se habla de ella.
    teja(l, z, hover, (CX, 330.0, if ctx.bateria { 318.0 } else { CW }), 21, "Gráfica del último minuto", cfg.graficas, Accion::Graficas);
    if ctx.bateria {
        teja(l, z, hover, (CX + 330.0, 330.0, 318.0), 22, "Batería", cfg.bateria, Accion::Bateria);
    }

    rotulo(l, 402.0, "POSICIÓN Y TAMAÑO");
    for i in 0..LIBRE {
        let x = CX + i as f64 * 82.0;
        eleccion(l, z, hover, (x, 422.0, 72.0, 56.0, 10.0), cfg.esquina == i, Accion::Esquina(i));
        l.rrect(x + 12.0, 434.0, 48.0, 32.0, 4.0, PISTA(), 1.0);
        l.borde(x + 12.0, 434.0, 48.0, 32.0, 4.0, TRAZO(), 1.0);
        l.rrect(x + if i % 2 == 0 { 15.0 } else { 48.0 }, if i < 2 { 437.0 } else { 451.0 }, 9.0, 12.0, 2.0, ACENTO(), 1.0);
    }
    for (i, n) in NOMBRES_TAMANO.iter().enumerate() {
        let (x, sel) = (CX + 330.0 + i as f64 * 110.0, cfg.tamano == i as u8);
        eleccion(l, z, hover, (x, 422.0, 98.0, 56.0, 10.0), sel, Accion::Tamano(i as u8));
        l.texto_centrado(x + 49.0, 441.0, n, if sel { F_SEMI13 } else { F_REG12 }, if sel { TEXTO() } else { SEC() });
    }
    accion_boton(l, z, hover, CX, 490.0, 318.0, if ctx.moviendo { "Cancelar" } else { "Mover con el ratón" }, ctx.moviendo, Accion::Mover);
    l.texto(CX + 330.0, 501.0, if ctx.moviendo { "Arrastra el panel de borde naranja y suéltalo." } else { "Arrástralo donde quieras, también a otra pantalla." }, F_REG12, SEC(), false);
    l.texto(CX, 548.0, "El panel se detiene solo cuando no se ve. Se ajusta en Rendimiento.", F_REG12, TENUE(), false);
}

/// Partes del panel: indice en la configuracion, icono y nombre.
const SECCIONES: [(usize, u8, &str); 6] = [(CPU, 5, "CPU y hilos"), (MEM, 6, "Memoria"), (GPU, 7, "GPU"), (DISCO, 8, "Discos"), (RED, 9, "Red"), (PROC, 10, "Procesos")];
const NOMBRES_ESQUINA: [&str; 4] = ["Arriba a la izquierda", "Arriba a la derecha", "Abajo a la izquierda", "Abajo a la derecha"];
const NOMBRES_TAMANO: [&str; TAMANOS.len()] = ["Pequeño", "Normal", "Grande"];

fn cuantas(sec: &[bool; 6]) -> String {
    t("{n} de 6 secciones").replace("{n}", &sec.iter().filter(|s| **s).count().to_string())
}

fn pagina_perfiles(l: &mut Lienzo, z: &mut Vec<Zona>, cfg: &Config, ctx: &Contexto, hover: Option<Accion>) {
    cabecera(l, "Perfiles", "Guarda cómo tienes Ascua y vuelve a dejarla así con un clic");
    for (i, nombre) in NOMBRES_PERFIL.iter().enumerate() {
        let (x, k) = (CX + i as f64 * 220.0, i as u8);
        let p = cfg.perfiles[i];
        let en_uso = p == Some(cfg.perfil());
        carta(l, (x, 132.0, 208.0, 292.0, 16.0), en_uso, false);
        l.texto(x + 16.0, 145.0, nombre, F_SEMI16, TEXTO(), false);
        let marco = (x + 16.0, 178.0, 176.0, 88.0, 10.0);
        let Some(p) = p else {
            l.rrect(marco.0, marco.1, marco.2, marco.3, marco.4, PISTA(), 1.0);
            l.borde(marco.0, marco.1, marco.2, marco.3, marco.4, BORDE(), 1.0);
            l.texto_centrado(x + 104.0, 213.0, "Vacío", F_SEMI13, SEC());
            l.texto(x + 16.0, 279.0, "Pon Ascua a tu gusto", F_REG12, SEC(), false);
            l.texto(x + 16.0, 297.0, "y guárdala aquí.", F_REG12, SEC(), false);
            accion_boton(l, z, hover, x + 16.0, 374.0, 176.0, "Guardar aquí", false, Accion::GuardarPerfil(k));
            continue;
        };
        if en_uso {
            l.texto(x + 192.0, 148.0, "En uso", F_REG12, ACENTO_TXT(), true);
        }
        miniatura(l, marco, p.barra, p.traslucida, ctx.lado);
        let color = TONOS.get((p.tono as usize).wrapping_sub(1)).and_then(|t| u32::from_str_radix(&t.1[1..], 16).ok());
        l.circulo(x + 22.0, 288.0, 6.0, if p.tono == TONO_NINGUNO { SEC() } else { color.unwrap_or(ACENTO()) });
        l.texto(x + 36.0, 279.0, ESTILOS[p.barra as usize % ESTILOS.len()].0, F_SEMI13, TEXTO(), false);
        let sec = [p.v[CPU], p.v[MEM], p.v[GPU], p.v[DISCO], p.v[RED], p.v[PROC]];
        l.texto(x + 16.0, 301.0, &if p.v[MIRADOR] { cuantas(&sec) } else { t("Mirador apagado").to_string() }, F_REG12, SEC(), false);
        if en_uso {
            l.rrect(x + 16.0, 328.0, 176.0, 40.0, 14.0, ACENTO(), 0.14);
            l.borde(x + 16.0, 328.0, 176.0, 40.0, 14.0, ACENTO(), 0.35);
            l.texto_centrado(x + 104.0, 338.0, "Activo", F_SEMI13, ACENTO_TXT());
        } else {
            accion_boton(l, z, hover, x + 16.0, 328.0, 176.0, "Usar", true, Accion::UsarPerfil(k));
        }
        accion_boton(l, z, hover, x + 16.0, 374.0, 176.0, if ctx.confirmar == Some(k) { "Pulsa otra vez" } else { "Reemplazar" }, false, Accion::GuardarPerfil(k));
    }
    l.texto(CX, 443.0, "Cada perfil recuerda la barra de tareas, el tema, el tono y el Mirador.", F_REG14, TEXTO(), false);
    l.texto(CX, 467.0, "También se eligen con clic derecho en el icono de Ascua, junto al reloj.", F_REG14, TEXTO(), false);
}

/// Fila de umbrales bajo una opcion de avisos.
fn umbrales(l: &mut Lienzo, z: &mut Vec<Zona>, hover: Option<Accion>, y: f64, valores: [u8; 4], ahora: u8, texto: fn(u8) -> String, a: fn(u8) -> Accion) {
    l.texto(345.0, y + 9.0, "Avisar desde", F_REG12, SEC(), false);
    for (i, v) in valores.into_iter().enumerate() {
        let (x, sel) = (497.0 + i as f64 * 108.0, ahora == v);
        eleccion(l, z, hover, (x, y, 100.0, 36.0, 10.0), sel, a(v));
        l.texto_centrado(x + 50.0, y + 9.0, &texto(v), if sel { F_SEMI13 } else { F_REG12 }, if sel { TEXTO() } else { SEC() });
    }
}

fn grados(v: u8) -> String {
    format!("{v} °C")
}

fn por_ciento(v: u8) -> String {
    crate::idioma::cifra(format!("{v} %"))
}

fn pagina_avisos(l: &mut Lienzo, z: &mut Vec<Zona>, cfg: &Config, ctx: &Contexto, hover: Option<Accion>) {
    cabecera(l, "Avisos y atajos", "Te avisa a tiempo y responde desde el teclado");
    opcion(l, z, hover, (CX, 132.0, CW), 17, "Temperatura alta", "Si el procesador o la gráfica siguen calientes durante medio minuto", cfg.aviso_temp, None, Some(Accion::AvisoTemp));
    umbrales(l, z, hover, 212.0, GRADOS, cfg.temp_max, grados, Accion::TempMax);
    opcion(l, z, hover, (CX, 264.0, CW), 8, "Disco casi lleno", "Una vez por disco, cuando le queda poco espacio", cfg.aviso_disco, None, Some(Accion::AvisoDisco));
    umbrales(l, z, hover, 344.0, LLENO, cfg.disco_max, por_ciento, Accion::DiscoMax);
    accion_boton(l, z, hover, CX, 394.0, 164.0, "Probar aviso", false, Accion::ProbarAviso);
    l.texto(461.0, 405.0, "Sale como una notificación de Windows.", F_REG12, SEC(), false);
    rotulo(l, 450.0, "TECLADO");
    opcion(l, z, hover, (CX, 470.0, CW), 23, "Atajos de teclado", "Funcionan desde cualquier programa", cfg.atajos, None, Some(Accion::Atajos));
    let ocupadas: Vec<String> = LETRAS.iter().enumerate().filter(|(i, _)| ctx.ocupados >> i & 1 == 1).map(|(_, c)| c.to_string()).collect();
    if ocupadas.is_empty() {
        l.texto(CX, 553.0, "Ctrl + Alt + Mayús y:   M Mirador  ·  V Mezclador  ·  P Perfil  ·  C Isla  ·  S Silenciar el micrófono", F_REG12, SEC(), false);
    } else {
        l.texto(CX, 553.0, &t("Otro programa ya usa Ctrl + Alt + Mayús + {a}. El resto funciona.").replace("{a}", &ocupadas.join(", ")), F_REG12, ACENTO_TXT(), false);
    }
}

/// Lo que un lector de pantalla dice de cada control: su nombre y de que tipo es.
pub fn describir(a: Accion, cfg: &Config, ctx: &Contexto) -> (String, Tipo) {
    let par = |a: &str, b: &str| format!("{}: {}", t(a), t(b));
    let solo = |s: &str| t(s).to_string();
    match a {
        Accion::Alt(MIRADOR) => (par("Mirador", "Visible"), Tipo::Interruptor(cfg.v[MIRADOR])),
        Accion::Alt(CONG_TAPADO) => (solo("Parar si algo lo tapa"), Tipo::Interruptor(cfg.v[CONG_TAPADO])),
        Accion::Alt(CONG_PANT) => (solo("Parar con juegos"), Tipo::Interruptor(cfg.v[CONG_PANT])),
        Accion::Alt(i) => (par("Mirador", SECCIONES.iter().find(|s| s.0 == i).map_or("", |s| s.2)), Tipo::Interruptor(cfg.v[i])),
        Accion::Tema(m) => (par("Tema", ["Sincronizado", "Claro", "Oscuro"][m as usize % 3]), Tipo::Opcion(cfg.tema == m)),
        Accion::Tono(m) => (par("Tono", if m == TONO_AUTO { "Automático" } else { TONOS.get((m as usize).wrapping_sub(1)).map_or("Sin tinte", |t| t.0) }), Tipo::Opcion(cfg.tono == m)),
        Accion::Barra(m) => (par("Barra de tareas", ESTILOS[m as usize % ESTILOS.len()].0), Tipo::Opcion(cfg.barra == m)),
        Accion::Idioma(i) => (par("Idioma", ["El de Windows", "Español", "English", "Português"][i as usize % 4]), Tipo::Opcion(cfg.idioma == i)),
        Accion::Pagina(p) => (solo(PAGINAS[p as usize % PAGINAS.len()].0), Tipo::Pagina(ctx.pagina == p)),
        Accion::Esquina(i) => (par("Posición", NOMBRES_ESQUINA[i as usize % 4]), Tipo::Opcion(cfg.esquina == i)),
        Accion::Traslucida(i) => (par("Transparencia", NOMBRES_TRASLUCIDA[i as usize % 4]), Tipo::Opcion(cfg.traslucida == i)),
        Accion::Tamano(i) => (par("Tamaño", NOMBRES_TAMANO[i as usize % 3]), Tipo::Opcion(cfg.tamano == i)),
        Accion::TempMax(v) => (format!("{}: {} {}", t("Temperatura alta"), t("Avisar desde"), grados(v)), Tipo::Opcion(cfg.temp_max == v)),
        Accion::DiscoMax(v) => (format!("{}: {} {}", t("Disco casi lleno"), t("Avisar desde"), por_ciento(v)), Tipo::Opcion(cfg.disco_max == v)),
        Accion::Ocultar => (solo("Ocultar barra"), Tipo::Interruptor(cfg.ocultar)),
        Accion::InicioEstilo => (solo("Inicio y Búsqueda"), Tipo::Interruptor(cfg.inicio_estilo)),
        Accion::Graficas => (solo("Gráfica del último minuto"), Tipo::Interruptor(cfg.graficas)),
        Accion::Bateria => (solo("Batería"), Tipo::Interruptor(cfg.bateria)),
        Accion::AvisoTemp => (solo("Temperatura alta"), Tipo::Interruptor(cfg.aviso_temp)),
        Accion::AvisoDisco => (solo("Disco casi lleno"), Tipo::Interruptor(cfg.aviso_disco)),
        Accion::Atajos => (solo("Atajos de teclado"), Tipo::Interruptor(cfg.atajos)),
        Accion::Mezclador => (solo("Mezclador junto al reloj"), Tipo::Interruptor(cfg.mezclador)),
        Accion::Micro => (solo("Micrófono junto al reloj"), Tipo::Interruptor(cfg.microfono)),
        Accion::AbrirMicro => (solo("Abrir micrófono"), Tipo::Boton),
        Accion::Fijar => (solo("Dejarlos en la barra"), Tipo::Boton),
        Accion::Isla(i) => (par("Isla dinámica", ISLA[i as usize % 3].0), Tipo::Opcion(cfg.isla == i)),
        Accion::IslaLugar(i) => (par("Lugar", ISLA_LUGAR[i as usize % 3]), Tipo::Opcion(cfg.isla_lugar == i)),
        Accion::VerIsla(i) => (par("Abrir", crate::isla::PAGINAS[i as usize % crate::isla::PAGINAS.len()].0), Tipo::Boton),
        Accion::Lado(i) => (par("Posición de la barra", LADOS[i as usize % 4]), Tipo::Opcion(ctx.lado == i)),
        Accion::Arranque => (solo("Abrir con Windows"), if ctx.arranque == crate::arranque::Arranque::Bloqueado { Tipo::Boton } else { Tipo::Interruptor(ctx.arranque == crate::arranque::Arranque::Si) }),
        Accion::UsarPerfil(i) => (par("Usar", NOMBRES_PERFIL[i as usize % PERFILES]), Tipo::Boton),
        Accion::GuardarPerfil(i) => {
            let que = if ctx.confirmar == Some(i) { "Pulsa otra vez" } else if cfg.perfiles[i as usize % PERFILES].is_some() { "Reemplazar" } else { "Guardar aquí" };
            (par(que, NOMBRES_PERFIL[i as usize % PERFILES]), Tipo::Boton)
        }
        Accion::Mover => (solo(if ctx.moviendo { "Cancelar" } else { "Mover con el ratón" }), Tipo::Boton),
        Accion::ProbarAviso => (solo("Probar aviso"), Tipo::Boton),
        Accion::Novedades => (solo("Buscar versión nueva"), Tipo::Boton),
        Accion::AbrirMezclador => (solo("Abrir mezclador"), Tipo::Boton),
        Accion::Dispositivos => (solo("Dispositivos de sonido"), Tipo::Boton),
        Accion::Sensores => (solo("Activar sensores de la placa (pide permiso)"), Tipo::Boton),
        Accion::Carpeta => (solo("Abrir carpeta de ajustes"), Tipo::Boton),
        Accion::Gestion => (solo("Abrir gestión"), Tipo::Boton),
        Accion::Salir => (solo("Salir de Ascua"), Tipo::Boton),
        Accion::Cerrar => (solo("Cerrar"), Tipo::Boton),
        Accion::Minimizar => (solo("Minimizar"), Tipo::Boton),
    }
}

/// Numero fijo de cada control: el lector de pantalla lo reconoce aunque la pagina se vuelva a dibujar.
pub fn numero(a: Accion) -> i32 {
    let (familia, k) = match a {
        Accion::Alt(i) => (1, i as i32),
        Accion::Tema(i) => (2, i as i32),
        Accion::Tono(i) => (3, i as i32),
        Accion::Barra(i) => (4, i as i32),
        Accion::Idioma(i) => (5, i as i32),
        Accion::Pagina(i) => (6, i as i32),
        Accion::Esquina(i) => (7, i as i32),
        Accion::Tamano(i) => (8, i as i32),
        Accion::TempMax(i) => (9, i as i32),
        Accion::DiscoMax(i) => (10, i as i32),
        Accion::UsarPerfil(i) => (11, i as i32),
        Accion::GuardarPerfil(i) => (12, i as i32),
        Accion::Ocultar => (13, 0),
        Accion::Graficas => (14, 0),
        Accion::Bateria => (15, 0),
        Accion::Mover => (16, 0),
        Accion::AvisoTemp => (17, 0),
        Accion::AvisoDisco => (18, 0),
        Accion::ProbarAviso => (19, 0),
        Accion::Atajos => (20, 0),
        Accion::Novedades => (21, 0),
        Accion::Mezclador => (22, 0),
        Accion::AbrirMezclador => (23, 0),
        Accion::Dispositivos => (24, 0),
        Accion::Sensores => (25, 0),
        Accion::Arranque => (26, 0),
        Accion::Carpeta => (27, 0),
        Accion::Gestion => (28, 0),
        Accion::Salir => (29, 0),
        Accion::Cerrar => (30, 0),
        Accion::Minimizar => (31, 0),
        Accion::Traslucida(i) => (32, i as i32),
        Accion::Micro => (33, 0),
        Accion::AbrirMicro => (34, 0),
        Accion::Isla(i) => (35, i as i32),
        Accion::IslaLugar(i) => (36, i as i32),
        Accion::VerIsla(i) => (37, i as i32),
        Accion::Lado(i) => (38, i as i32),
        Accion::Fijar => (39, 0),
        Accion::InicioEstilo => (40, 0),
    };
    familia << 8 | k
}

fn pagina_barra(l: &mut Lienzo, z: &mut Vec<Zona>, cfg: &Config, ctx: &Contexto, hover: Option<Accion>) {
    cabecera(l, "Barra de tareas", "Elige cómo se ve, dónde va y si se esconde");
    miniatura(l, (CX, 128.0, CW, 68.0, 14.0), cfg.barra, cfg.traslucida, ctx.lado);
    let vy = [131.0, 151.0, 140.0, 140.0][ctx.lado as usize % 4];
    l.rrect(441.0, vy, 328.0, 42.0, 12.0, FONDO(), 0.94);
    let (nombre, que) = ESTILOS[cfg.barra as usize % ESTILOS.len()];
    l.texto(457.0, vy + 3.0, &format!("{}: {}", t("Así se ve"), t(nombre)), F_SEMI13, TEXTO(), false);
    l.texto(457.0, vy + 20.0, que, F_REG12, SEC(), false);
    rotulo(l, 205.0, "ESTILO");
    for (i, (t, _)) in ESTILOS.iter().enumerate() {
        let (x, y, m) = (CX + (i % 4) as f64 * 165.0, 222.0 + (i / 4) as f64 * 58.0, i as u8);
        eleccion(l, z, hover, (x, y, 153.0, 52.0, 12.0), cfg.barra == m, Accion::Barra(m));
        miniatura(l, (x + 12.0, y + 5.0, 129.0, 24.0, 6.0), m, 0, ctx.lado);
        l.texto_centrado(x + 76.5, y + 31.0, t, if cfg.barra == m { F_SEMI13 } else { F_REG12 }, if cfg.barra == m { TEXTO() } else { SEC() });
    }
    l.texto(CX, 409.0, "Posición", F_SEMI14, TEXTO(), false);
    if ctx.movible == Some(true) {
        for (i, t) in LADOS.iter().enumerate() {
            let (x, sel, y) = (446.0 + i as f64 * 123.0, ctx.lado == i as u8, 402.0);
            eleccion(l, z, hover, (x, y, 114.0, 34.0, 12.0), sel, Accion::Lado(i as u8));
            l.rrect(x + 11.0, y + 10.0, 20.0, 14.0, 3.0, TRAZO(), 1.0);
            let (dx, dy, w, h) = [(0.0, 10.0, 20.0, 4.0), (0.0, 0.0, 20.0, 4.0), (0.0, 0.0, 5.0, 14.0), (15.0, 0.0, 5.0, 14.0)][i];
            l.rrect(x + 11.0 + dx, y + 10.0 + dy, w, h, 1.5, ACENTO_TXT(), 1.0);
            l.texto(x + 39.0, y + 8.0, t, if sel { F_SEMI13 } else { F_REG12 }, if sel { TEXTO() } else { SEC() }, false);
        }
    } else if ctx.movible == Some(false) {
        l.texto(446.0, 410.0, "Tu versión de Windows no deja moverla.", F_REG12, SEC(), false);
    }
    l.texto(CX, 451.0, "Transparencia", F_SEMI14, TEXTO(), false);
    fila(l, z, hover, (446.0, 444.0, 114.0, 34.0, 123.0), &NOMBRES_TRASLUCIDA, cfg.traslucida, Accion::Traslucida);
    opcion(l, z, hover, (CX, 488.0, 318.0), 1, "Ocultar barra", "Aparece al llevar el ratón al borde.", cfg.ocultar, None, Some(Accion::Ocultar));
    opcion(l, z, hover, (CX + 330.0, 488.0, 318.0), 15, "Inicio y Búsqueda", "Vidrio traslúcido y margen.", cfg.inicio_estilo, None, Some(Accion::InicioEstilo));
    l.texto(CX, 568.0, "Si Ascua se cierra por un fallo, la barra vuelve sola a la normalidad.", F_REG12, SEC(), false);
}

/// Lados de la pantalla, en el orden de `posicion.rs`.
const LADOS: [&str; 4] = ["Abajo", "Arriba", "Izquierda", "Derecha"];
const ISLA: [(&str, &str); 3] = [("Apagada", "No aparece"), ("Se aparta", "Deja sitio a las ventanas"), ("Siempre", "Encima de las ventanas")];
const ISLA_LUGAR: [&str; 3] = ["Según la barra", "Arriba", "Abajo"];

fn pagina_isla(l: &mut Lienzo, z: &mut Vec<Zona>, cfg: &Config, ctx: &Contexto, hover: Option<Accion>) {
    cabecera(l, "Isla dinámica", "Una píldora con la hora que se abre al acercar el ratón");
    miniatura(l, (CX, 132.0, CW, 84.0, 16.0), cfg.barra, cfg.traslucida, ctx.lado);
    if cfg.isla > 0 {
        let abajo = match cfg.isla_lugar {
            1 => false,
            2 => true,
            _ => ctx.lado == crate::posicion::ABAJO,
        };
        let con_barra = ctx.lado == if abajo { crate::posicion::ABAJO } else { crate::posicion::ARRIBA };
        let hueco = if con_barra { 32.0 } else { 6.0 };
        let (x, y) = (CX + CW / 2.0 - 64.0, if abajo { 216.0 - hueco - 28.0 } else { 132.0 + hueco });
        l.rrect(x, y, 128.0, 28.0, 14.0, FONDO(), 1.0);
        l.texto(x + 16.0, y + 5.0, "10:24", F_SEMI13, TEXTO(), false);
        l.icono(33, x + 64.0, y + 4.0, ACENTO_TXT());
        l.texto(x + 112.0, y + 5.0, "24°", F_REG12, SEC(), true);
    }
    rotulo(l, 230.0, "CUÁNDO SE VE");
    for (i, (n, d)) in ISLA.iter().enumerate() {
        let (x, sel) = (CX + i as f64 * 220.0, cfg.isla == i as u8);
        eleccion(l, z, hover, (x, 250.0, 208.0, 64.0, 14.0), sel, Accion::Isla(i as u8));
        l.texto(x + 16.0, 261.0, n, F_SEMI14, TEXTO(), false);
        l.texto(x + 16.0, 283.0, d, F_REG12, SEC(), false);
    }
    rotulo(l, 330.0, "LUGAR");
    fila(l, z, hover, (CX, 350.0, 208.0, 40.0, 220.0), &ISLA_LUGAR, cfg.isla_lugar, Accion::IslaLugar);
    rotulo(l, 406.0, "QUÉ TRAE");
    for (i, (n, ico)) in crate::isla::PAGINAS.iter().enumerate() {
        let (col, fila_i) = (i % 5, i / 5);
        let (x, y, a) = (CX + col as f64 * 131.0, 424.0 + fila_i as f64 * 56.0, Accion::VerIsla(i as u8));
        eleccion(l, z, hover, (x, y, 124.0, 48.0, 14.0), false, a);
        l.sello(x + 8.0, y + 9.0, 30.0, 9.0, Some(ACENTO()));
        l.icono_de(*ico, x + 14.0, y + 15.0, 18.0, ACENTO_TXT());
        l.texto_corto(x + 44.0, y + 16.0, n, F_REG11, TEXTO(), 76.0);
    }
    l.texto(CX, 538.0, "Púlsalas para abrirla en esa página. Dentro, la rueda del ratón pasa de una a otra.", F_REG12, SEC(), false);
    l.texto(CX, 560.0, "Sobre la canción, la rueda cambia el volumen de ese programa. El clima se enciende al escribir tu ciudad.", F_REG12, SEC(), false);
}

fn pagina_sonido(l: &mut Lienzo, z: &mut Vec<Zona>, cfg: &Config, hover: Option<Accion>) {
    cabecera(l, "Sonido y micrófono", "Volumen de cada aplicación y quién te escucha");
    opcion(l, z, hover, (CX, 132.0, CW), 2, "Mezclador junto al reloj", "Un icono de altavoz abre el volumen de cada aplicación", cfg.mezclador, None, Some(Accion::Mezclador));
    opcion(l, z, hover, (CX, 212.0, CW), 25, "Micrófono junto al reloj", "Verde si alguien te escucha, rojo en silencio. Con un clic se silencia para todos.", cfg.microfono, None, Some(Accion::Micro));
    accion_boton(l, z, hover, CX, 300.0, 208.0, "Abrir mezclador", true, Accion::AbrirMezclador);
    accion_boton(l, z, hover, CX + 220.0, 300.0, 208.0, "Abrir micrófono", false, Accion::AbrirMicro);
    accion_boton(l, z, hover, CX + 440.0, 300.0, 208.0, "Dispositivos de sonido", false, Accion::Dispositivos);
    rotulo(l, 360.0, "CÓMO SE USA");
    let ayudas = [("Rueda del ratón", "De 2 en 2; rápido, de 4 en 4", 0.6, 0.0), ("Clic en el altavoz", "Silencia y devuelve el sonido", 0.4, -1.0), ("Franja clara", "Se mueve con lo que suena", 0.75, 0.6)];
    for (i, (t, d, vol, pico)) in ayudas.into_iter().enumerate() {
        let (x, y) = (CX + i as f64 * 220.0, 382.0);
        carta(l, (x, y, 208.0, 100.0, 16.0), false, false);
        crate::piezas::barra_gruesa(l, (x + 12.0, y + 12.0, 184.0, 30.0, 11.0), vol, pico < 0.0, false, |l, c, _| {
            l.icono(if pico < 0.0 { 14 } else { 13 }, x + 20.0, y + 17.0, if pico < 0.0 { MUDO() } else { c });
        });
        if pico > 0.0 {
            l.rrect(x + 22.0, y + 36.0, 120.0 * pico, 3.0, 1.5, FRANJA(), 1.0);
        }
        l.texto(x + 16.0, y + 51.0, t, F_SEMI14, TEXTO(), false);
        l.texto(x + 16.0, y + 73.0, d, F_REG12, SEC(), false);
    }
    rotulo(l, 498.0, "SI NO VES LOS ICONOS");
    l.texto(CX, 518.0, "Windows guarda los iconos nuevos en la flecha que está junto al reloj.", F_REG14, TEXTO(), false);
    l.texto(CX, 540.0, "Con este botón quedan siempre a la vista.", F_REG14, TEXTO(), false);
    accion_boton(l, z, hover, CX + 440.0, 514.0, 208.0, "Dejarlos en la barra", false, Accion::Fijar);
}

fn pagina_apariencia(l: &mut Lienzo, z: &mut Vec<Zona>, cfg: &Config, hover: Option<Accion>) {
    let muestra = |l: &mut Lienzo, x: f64, w: f64, osc: bool| {
        let (f, lat, tinta) = if osc { (rgb(24, 20, 17), rgb(44, 36, 30), rgb(255, 244, 228)) } else { (rgb(255, 244, 228), rgb(251, 233, 208), CARBON_FIJO) };
        l.rrect(x, 166.0, w, 56.0, 8.0, f, 1.0);
        l.borde(x, 166.0, w, 56.0, 8.0, BORDE(), 1.0);
        l.rrect(x + 8.0, 176.0, 28.0, 36.0, 4.0, lat, 1.0);
        let (a, b) = if w > 100.0 { (60.0, 90.0) } else { (30.0, 38.0) };
        l.rrect(x + 44.0, 178.0, a, 6.0, 3.0, tinta, 1.0);
        l.rrect(x + 44.0, 191.0, b, 6.0, 3.0, tinta, 0.5);
        l.rrect(x + 44.0, 204.0, 26.0, 8.0, 4.0, ACENTO(), 1.0);
    };
    cabecera(l, "Apariencia", "Tema y color de las ventanas de Ascua");
    rotulo(l, 132.0, "TEMA");
    for (i, (t, d, m)) in [("Sincronizado", "Sigue a Windows", TEMA_WINDOWS), ("Claro", "Fondo crema", TEMA_CLARO), ("Oscuro", "Fondo carbón", TEMA_OSCURO)].into_iter().enumerate() {
        let x = CX + i as f64 * 220.0;
        eleccion(l, z, hover, (x, 154.0, 208.0, 128.0, 16.0), cfg.tema == m, Accion::Tema(m));
        if m == TEMA_WINDOWS {
            muestra(l, x + 12.0, 90.0, false);
            muestra(l, x + 106.0, 90.0, true);
        } else {
            muestra(l, x + 12.0, 184.0, m == TEMA_OSCURO);
        }
        l.texto(x + 16.0, 233.0, t, F_SEMI14, TEXTO(), false);
        l.texto(x + 16.0, 255.0, d, F_REG12, SEC(), false);
    }
    rotulo(l, 302.0, "TONO");
    for (i, (t, m)) in [("Automático", TONO_AUTO), ("Sin tinte", TONO_NINGUNO)].into_iter().enumerate() {
        let (x, sel) = (CX + i as f64 * 220.0, cfg.tono == m);
        eleccion(l, z, hover, (x, 324.0, 208.0, 40.0, 10.0), sel, Accion::Tono(m));
        l.texto_centrado(x + 104.0, 335.0, t, if sel { F_SEMI13 } else { F_REG12 }, if sel { TEXTO() } else { SEC() });
    }
    for (k, (nombre, hex)) in TONOS.iter().enumerate() {
        let (i, d) = (k as u8 + 1, 40.0);
        let (x, y, a) = (CX + k as f64 * 110.0 + 29.0, 384.0, Accion::Tono(i));
        let (sel, encima) = (cfg.tono == i, hover == Some(a));
        if sel {
            l.contorno(x - 4.0, y - 4.0, d + 8.0, d + 8.0, (d + 8.0) / 2.0, TEXTO(), 2.0);
        } else if encima {
            l.contorno(x - 3.0, y - 3.0, d + 6.0, d + 6.0, (d + 6.0) / 2.0, TRAZO(), 1.5);
        }
        l.circulo(x + d / 2.0, y + d / 2.0, d / 2.0, u32::from_str_radix(&hex[1..], 16).unwrap_or(0));
        if sel {
            // Punto: distingue el color elegido del que solo tiene el foco (ambos llevan aro).
            l.circulo(x + d / 2.0, y + d / 2.0, 6.0, CARBON_FIJO);
        }
        anillo(l, encima, x, y, d, d, d / 2.0);
        l.texto_centrado(x + d / 2.0, 432.0, nombre, if sel { F_SEMI13 } else { F_REG12 }, if sel { TEXTO() } else { SEC() });
        z.push(Zona { x: x - 9.0, y, w: d + 18.0, h: 64.0, a });
    }
    let nota = match cfg.tono {
        TONO_AUTO => "Automático toma el color de tu fondo de pantalla.",
        TONO_NINGUNO => "Colores originales de Ascua, sin mezclar.",
        TONO_PROPIO => "Usas un tono propio escrito en ascua.cfg.",
        _ => "Color fijo: no cambia aunque cambies el fondo de pantalla.",
    };
    l.texto(CX, 470.0, nota, F_REG12, TENUE(), false);
}

fn pagina_rendimiento(l: &mut Lienzo, z: &mut Vec<Zona>, cfg: &Config, ctx: &Contexto, hover: Option<Accion>) {
    cabecera(l, "Rendimiento", "Lo que gasta Ascua y cuándo se detiene");
    carta(l, (CX, 132.0, CW, 132.0, 16.0), false, false);
    l.texto(CX + 24.0, 177.0, "Memoria", F_REG12, SEC(), false);
    l.texto(CX + 24.0, 233.0, "Procesador de todo el equipo", F_REG12, SEC(), false);
    l.texto(571.0, 144.0, "PROCESADOR, ÚLTIMAS LECTURAS", F_REG11, TENUE(), false);
    l.rrect(571.0, 246.0, 330.0, 1.0, 0.0, BORDE(), 1.0);
    rotulo(l, 284.0, "AHORRO DE RECURSOS");
    opcion(l, z, hover, (CX, 306.0, 318.0), 11, "Parar si algo lo tapa", "No mide ni dibuja si no se ve", cfg.v[CONG_TAPADO], None, Some(Accion::Alt(CONG_TAPADO)));
    opcion(l, z, hover, (CX + 330.0, 306.0, 318.0), 12, "Parar con juegos", "A pantalla completa", cfg.v[CONG_PANT], None, Some(Accion::Alt(CONG_PANT)));
    if !ctx.placa && !ctx.sensores {
        return;
    }
    rotulo(l, 398.0, "SENSORES DE LA PLACA");
    let (d, e, a) = if ctx.sensores { ("Los lee Ascua directamente, sin programas extra", "Activos", None) } else { ("Tu placa los ofrece. Windows te pedirá permiso.", "Activar", Some(Accion::Sensores)) };
    opcion(l, z, hover, (CX, 420.0, CW), 17, "Temperatura y ventilador del procesador", d, ctx.sensores, Some(e), a);
    l.texto(CX, 506.0, "Solo lectura: Ascua nunca cambia nada en la placa.", F_REG12, TENUE(), false);
}

fn pagina_general(l: &mut Lienzo, z: &mut Vec<Zona>, cfg: &Config, ctx: &Contexto, hover: Option<Accion>) {
    use crate::arranque::Arranque;
    cabecera(l, "General", "Arranque, idioma y privacidad");
    let (d, e) = match ctx.arranque {
        Arranque::Bloqueado => ("Lo apagaste en Windows: se vuelve a encender allí", Some("Abrir ajustes")),
        _ => ("Ascua arranca sola al iniciar sesión", None),
    };
    opcion(l, z, hover, (CX, 132.0, CW), 16, "Abrir con Windows", d, ctx.arranque == Arranque::Si, e, Some(Accion::Arranque));
    rotulo(l, 224.0, "ACERCA DE");
    carta(l, (CX, 246.0, CW, 152.0, 16.0), false, false);
    l.marca(309.0, 274.0, 96.0);
    l.texto(433.0, 264.0, "ascua", F_SEMI26, TEXTO(), false);
    l.texto(433.0, 303.0, &format!("{} {} · {} {}", t("Versión"), env!("CARGO_PKG_VERSION"), t("Creada por"), env!("CARGO_PKG_AUTHORS")), F_REG14, SEC(), false);
    l.texto(433.0, 335.0, "Sin cuenta ni rastreo. Internet, solo si enciendes el clima o el traductor.", F_REG14, TEXTO(), false);
    l.texto(433.0, 357.0, &format!("© 2026 {}. {}", env!("CARGO_PKG_AUTHORS"), t("Todos los derechos reservados.")), F_REG14, TEXTO(), false);
    accion_boton(l, z, hover, CX, 414.0, 212.0, "Abrir carpeta de ajustes", false, Accion::Carpeta);
    accion_boton(l, z, hover, CX + 224.0, 414.0, 232.0, "Buscar versión nueva", false, Accion::Novedades);
    rotulo(l, 474.0, "IDIOMA");
    // Cada idioma en su propio idioma: se tiene que reconocer aunque la ventana este en otro.
    for (i, n) in ["El de Windows", "Español", "English", "Português"].into_iter().enumerate() {
        let (x, sel) = (CX + i as f64 * 164.0, cfg.idioma == i as u8);
        eleccion(l, z, hover, (x, 496.0, 156.0, 40.0, 10.0), sel, Accion::Idioma(i as u8));
        l.texto_centrado(x + 78.0, 507.0, n, if sel { F_SEMI13 } else { F_REG12 }, if sel { TEXTO() } else { SEC() });
    }
}

/// Cifras vivas de la ventana de gestion: tarjeta En vivo y, en Rendimiento, el consumo con su grafico.
/// Lo que hay que volver a dibujar cuando el raton pasa de un control a otro: los dos, con sitio para su sombra.
fn trozos(zonas: &[Zona], antes: Option<Accion>, ahora: Option<Accion>) -> Vec<(f64, f64, f64, f64)> {
    zonas.iter().filter(|z| Some(z.a) == antes || Some(z.a) == ahora).map(|z| (z.x - 8.0, z.y - 8.0, z.w + 16.0, z.h + 16.0)).collect()
}

fn se_tocan(a: (f64, f64, f64, f64), b: (f64, f64, f64, f64)) -> bool {
    a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
}

/// Redibuja solo un trozo de la gestion. Queda igual que si se hubiera dibujado entera.
fn retocar(l: &mut Lienzo, cfg: &Config, ctx: &Contexto, hover: Option<Accion>, trozo: (f64, f64, f64, f64)) {
    l.recortar(Some(trozo));
    dibujar_gestion(l, cfg, ctx, hover);
    l.finalizar(RADIO);
    l.recortar(None);
}

fn vivo_gestion(l: &mut Lienzo, con: &Consumo, pagina: u8) {
    l.texto(28.0, 534.0, &con.ram, F_SEMI16, TEXTO(), false);
    l.texto(124.0, 534.0, &con.cpu, F_SEMI16, TEXTO(), false);
    if pagina != P_RENDIMIENTO {
        return;
    }
    l.texto(CX + 24.0, 148.0, &con.ram, F_SEMI20, TEXTO(), false);
    l.texto(CX + 24.0, 204.0, &con.cpu, F_SEMI20, TEXTO(), false);
    let (gx, gy, gw, gh) = (571.0, 168.0, 330.0, 76.0);
    let max = con.hist.iter().cloned().fold(1.0_f32, f32::max) * 1.25;
    let paso = gw / 60.0;
    let n = con.hist.len();
    for (i, v) in con.hist.iter().enumerate() {
        let alto = ((*v / max) as f64 * gh).clamp(3.0, gh);
        let bx = gx + gw - (n - i) as f64 * paso;
        l.rrect_deg(bx, gy + gh - alto, paso - 1.6, alto, 1.5, ACENTO(), ACENTO_TXT(), 1.0);
    }
}

impl Drop for Ventana {
    fn drop(&mut self) {
        // Al soltar la ventana se libera su lienzo (varios MB): se destruye apenas se oculta.
        unsafe {
            DestroyWindow(self.hwnd);
        }
    }
}

impl Ventana {
    pub unsafe fn nueva(clase: &[u16], hinst: HANDLE, gestion: bool, esc: f64) -> Option<Ventana> {
        let (aw, al) = if gestion { (GES_ANCHO, GES_ALTO) } else { (FLY_ANCHO, FLY_ALTO) };
        let l = Lienzo::nuevo(aw, al, esc)?;
        let ex = WS_EX_LAYERED | if gestion { WS_EX_APPWINDOW } else { WS_EX_TOOLWINDOW | WS_EX_TOPMOST };
        let hwnd = CreateWindowExW(ex, clase.as_ptr(), w(if gestion { "Ascua" } else { "Ascua - Desplegable" }).as_ptr(), WS_POPUP, 0, 0, l.ancho, l.alto, std::ptr::null_mut(), std::ptr::null_mut(), hinst, std::ptr::null_mut());
        if hwnd.is_null() {
            return None;
        }
        Some(Ventana { hwnd, gestion, l, zonas: Vec::new(), hover: None, rastreando: false, cierre_ms: 0, rebote: false, esc, clave: None, pagina: 0, teclado: false, raton: (i32::MIN, i32::MIN), fondos: Vec::new(), cristal: None, foto_ms: 0, tinte: 0 })
    }

    /// Renueva el vidrio con lo que hay ahora detras de la ventana, puesta en `x, y`. No salen en la foto ni ella ni `otras`.
    pub unsafe fn fotografiar(&mut self, x: i32, y: i32, otras: &[HWND]) {
        let propias: Vec<HWND> = otras.iter().copied().chain([self.hwnd]).collect();
        self.foto_ms = GetTickCount64();
        let Some(foto) = crate::cristal::sin(&propias, || crate::cristal::Cristal::de_pantalla(x, y, self.l.ancho, self.l.alto)) else { return };
        self.cristal = foto;
        self.tinte = 0;
        self.clave = None;
    }

    /// Compone el vidrio si cambio la foto o el tema.
    fn componer(&mut self) {
        let c = FONDO() | 0xFF00_0000;
        if self.tinte == c {
            return;
        }
        self.tinte = c;
        self.l.vidrio = match self.cristal.as_ref() {
            Some(v) => {
                self.l.esmerilar(v, 0, FONDO(), VIDRIO);
                let (w, h) = (self.l.ancho as f64 / self.l.s, self.l.alto as f64 / self.l.s);
                self.l.copiar(0.0, 0.0, w, h)
            }
            None => Vec::new(),
        };
    }

    /// true si lo unico que cambio desde el ultimo dibujo es el control que tiene el raton encima.
    fn solo_raton(&self, clave: &(Config, Contexto, Option<Accion>, bool, String)) -> bool {
        self.tinte == FONDO() | 0xFF00_0000
            && self.clave.as_ref().map_or(false, |c| c.2 != clave.2 && !c.3 && !clave.3 && (&c.0, &c.1, &c.4) == (&clave.0, &clave.1, &clave.4))
    }

    pub unsafe fn dibujar(&mut self, cfg: &Config, ctx: &Contexto, estado: &str, con: &Consumo, x: i32, y: i32) {
        let regs: &[(f64, f64, f64, f64)] = match (self.gestion, ctx.pagina) {
            (true, P_RENDIMIENTO) => &REG_GES,
            (true, _) => &REG_GES[..1],
            _ => &REG_FLY,
        };
        let clave = (*cfg, *ctx, self.hover, self.teclado, estado.to_string());
        self.l.foco = self.teclado;
        if self.gestion && self.solo_raton(&clave) {
            let trozos = trozos(&self.zonas, self.clave.as_ref().and_then(|c| c.2), self.hover);
            // Si pisa una zona viva se dibuja todo: su fondo guardado tendria que rehacerse.
            if !trozos.iter().any(|t| regs.iter().any(|r| se_tocan(*t, *r))) {
                let (tam, origen, pos) = (SIZE { cx: self.l.ancho, cy: self.l.alto }, POINT { x: 0, y: 0 }, POINT { x, y });
                let mezcla = BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA };
                for t in trozos {
                    retocar(&mut self.l, cfg, ctx, self.hover, t);
                    let sucio = self.l.rect_win(t.0, t.1, t.2, t.3);
                    let info = UPDATELAYEREDWINDOWINFO { cbSize: std::mem::size_of::<UPDATELAYEREDWINDOWINFO>() as u32, hdcDst: std::ptr::null_mut(), pptDst: &pos, psize: &tam, hdcSrc: self.l.dc(), pptSrc: &origen, crKey: 0, pblend: &mezcla, dwFlags: ULW_ALPHA, prcDirty: &sucio };
                    UpdateLayeredWindowIndirect(self.hwnd, &info);
                }
                self.clave = Some(clave);
                return;
            }
        }
        let completo = self.clave.as_ref() != Some(&clave);
        if completo {
            self.componer();
            // Cambio algo que no es una cifra: se dibuja todo y se guarda el fondo de las zonas vivas.
            self.zonas = if self.gestion { dibujar_gestion(&mut self.l, cfg, ctx, self.hover) } else { dibujar_flyout(&mut self.l, cfg, ctx, estado, self.hover) };
            self.l.finalizar(RADIO);
            let l = &mut self.l;
            self.fondos = regs.iter().map(|r| l.copiar(r.0, r.1, r.2, r.3)).collect();
            self.clave = Some(clave);
        } else {
            for (r, f) in regs.iter().zip(self.fondos.iter()) {
                self.l.pegar(f, r.0, r.1, r.2, r.3);
            }
        }
        if self.gestion {
            vivo_gestion(&mut self.l, con, ctx.pagina);
        } else {
            vivo_flyout(&mut self.l, con);
        }
        for r in regs {
            self.l.opacar(r.0, r.1, r.2, r.3);
        }
        let tam = SIZE { cx: self.l.ancho, cy: self.l.alto };
        let origen = POINT { x: 0, y: 0 };
        let pos = POINT { x, y };
        let mezcla = BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA };
        if completo {
            let (mut tam, mut origen, mut pos, mut mezcla) = (tam, origen, pos, mezcla);
            UpdateLayeredWindow(self.hwnd, std::ptr::null_mut(), &mut pos, &mut tam, self.l.dc(), &mut origen, 0, &mut mezcla, ULW_ALPHA);
        } else {
            // Solo cambiaron las cifras: el sistema copia unicamente esos rectangulos.
            for r in regs {
                let sucio = self.l.rect_win(r.0, r.1, r.2, r.3);
                let info = UPDATELAYEREDWINDOWINFO { cbSize: std::mem::size_of::<UPDATELAYEREDWINDOWINFO>() as u32, hdcDst: std::ptr::null_mut(), pptDst: &pos, psize: &tam, hdcSrc: self.l.dc(), pptSrc: &origen, crKey: 0, pblend: &mezcla, dwFlags: ULW_ALPHA, prcDirty: &sucio };
                UpdateLayeredWindowIndirect(self.hwnd, &info);
            }
        }
    }
    pub fn zona_en(&self, px: i32, py: i32) -> Option<Accion> {
        let (x, y) = (px as f64 / self.esc, py as f64 / self.esc);
        self.zonas.iter().rev().find(|z| x >= z.x && x < z.x + z.w && y >= z.y && y < z.y + z.h).map(|z| z.a)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const CFG: Config = INICIAL;

    const DESPLEGABLE: u8 = PAGINAS.len() as u8;

    #[test]
    #[ignore]
    fn cronometro() {
        let mut l = Lienzo::nuevo(GES_ANCHO, GES_ALTO, 1.0).expect("lienzo");
        let ctx = Contexto { movible: Some(true), ..Default::default() };
        let mut t = [std::time::Duration::ZERO; 3];
        for _ in 0..50 {
            let a = std::time::Instant::now();
            dibujar_gestion(&mut l, &CFG, &ctx, None);
            let b = std::time::Instant::now();
            l.finalizar(RADIO);
            let c = std::time::Instant::now();
            std::hint::black_box(l.copiar(0.0, 0.0, GES_ANCHO as f64, GES_ALTO as f64));
            t = [t[0] + (b - a), t[1] + (c - b), t[2] + c.elapsed()];
        }
        let a = std::time::Instant::now();
        (0..50).for_each(|_| retocar(&mut l, &CFG, &ctx, None, (280.0, 200.0, 224.0, 72.0)));
        println!("lienzo retocar un trozo {:?}", a.elapsed() / 50);
        println!("lienzo {}x{}; dibujar {:?}, finalizar {:?}, copiar todo {:?} (media de 50)", GES_ANCHO, GES_ALTO, t[0] / 50, t[1] / 50, t[2] / 50);
    }

    /// Al pasar el raton se redibuja solo un trozo: tiene que quedar igual que dibujandolo todo, en cada pagina y control.
    #[test]
    fn retocar_un_trozo_da_lo_mismo_que_dibujar_todo() {
        let _turno = crate::tema::TURNO.lock().unwrap_or_else(|e| e.into_inner());
        let todo = |l: &mut Lienzo| l.copiar(0.0, 0.0, GES_ANCHO as f64, GES_ALTO as f64);
        for (escala, paginas) in [(1.0, 0..PAGINAS.len() as u8), (1.25, 0..1)] {
            for pagina in paginas {
                let ctx = Contexto { pagina, movible: Some(true), ..Default::default() };
                let (mut l, mut entero) = (Lienzo::nuevo(GES_ANCHO, GES_ALTO, escala).expect("lienzo"), Lienzo::nuevo(GES_ANCHO, GES_ALTO, escala).expect("lienzo"));
                let vidrio: Vec<u32> = (0..(l.ancho * l.alto) as u32).map(|i| i.wrapping_mul(2_654_435_761) & 0x3F_3F3F).collect();
                (l.vidrio, entero.vidrio) = (vidrio.clone(), vidrio);
                let zonas = dibujar_gestion(&mut l, &CFG, &ctx, None);
                l.finalizar(RADIO);
                let mut antes = None;
                for (n, ahora) in zonas.iter().map(|z| Some(z.a)).chain([None]).enumerate() {
                    for t in trozos(&zonas, antes, ahora) {
                        retocar(&mut l, &CFG, &ctx, ahora, t);
                    }
                    dibujar_gestion(&mut entero, &CFG, &ctx, ahora);
                    entero.finalizar(RADIO);
                    assert!(todo(&mut l) == todo(&mut entero), "pagina {pagina} a {escala}: control {n}");
                    antes = ahora;
                }
            }
        }
    }

    fn zonas_gestion(pagina: u8) -> Vec<Zona> {
        if pagina == DESPLEGABLE {
            let mut l = Lienzo::nuevo(FLY_ANCHO, FLY_ALTO, 1.0).expect("lienzo");
            return dibujar_flyout(&mut l, &CFG, &Default::default(), "", None);
        }
        let mut l = Lienzo::nuevo(GES_ANCHO, GES_ALTO, 1.0).expect("lienzo");
        dibujar_gestion(&mut l, &CFG, &Contexto { pagina, movible: Some(true), ..Default::default() }, None)
    }

    /// Diagnostico: guarda cada pagina en claro y oscuro como BMP sin abrir la ventana.
    /// `ASCUA_SALIDA=<carpeta> cargo test --release -- --ignored exporta_gestion`
    #[test]
    #[ignore]
    fn exporta_gestion() {
        crate::idioma::de_entorno();
        let Ok(ruta) = std::env::var("ASCUA_SALIDA") else { return };
        for (tema, nombre) in [(TEMA_OSCURO, "oscuro"), (TEMA_CLARO, "claro")] {
            crate::tema::elegir(tema);
            crate::tema::refrescar();
            for pagina in 0..=DESPLEGABLE {
                let (an, al) = if pagina == DESPLEGABLE { (FLY_ANCHO, FLY_ALTO) } else { (GES_ANCHO, GES_ALTO) };
                let esc = std::env::var("ASCUA_ESCALA").ok().and_then(|v| v.parse().ok()).unwrap_or(1.0);
                let mut l = Lienzo::nuevo(an, al, esc).expect("lienzo");
                let (an, al) = (l.ancho, l.alto);
                let foto = crate::idioma::detras(an, al, if pagina == DESPLEGABLE { 1480 } else { 440 }, if pagina == DESPLEGABLE { 60 } else { 240 });
                l.esmerilar(&crate::cristal::Cristal::reducir(&foto, an as usize, al as usize), 0, FONDO(), VIDRIO);
                l.vidrio = l.copiar(0.0, 0.0, an as f64 / esc + 1.0, al as f64 / esc + 1.0);
                let mut cfg = Config { barra: crate::barra::ISLAS, tono: 6, tema, graficas: true, aviso_temp: true, aviso_disco: true, atajos: true, ..CFG };
                let mut v = [true; N];
                (v[GPU], v[DISCO], v[RED], v[PROC]) = (false, false, false, false);
                cfg.perfiles = [Some(cfg.perfil()), Some(Config { v, tono: 3, tema, ..CFG }.perfil()), None];
                let con = Consumo { ram: crate::idioma::cifra("10.9 MB".into()), cpu: crate::idioma::cifra("0.02 %".into()), hist: (0..40).map(|i| (i * 7 % 10) as f32 / 9.0).collect() };
                let ctx = Contexto { pagina, placa: true, sensores: true, bateria: true, lado: std::env::var("ASCUA_LADO").ok().and_then(|v| v.parse().ok()).unwrap_or(1), movible: Some(true), ..Default::default() };
                if pagina == DESPLEGABLE {
                    dibujar_flyout(&mut l, &Config { v: std::array::from_fn(|i| i != DISCO), ..cfg }, &ctx, &t("Activo · {n} secciones visibles").replace("{n}", "5"), None);
                    vivo_flyout(&mut l, &con);
                } else {
                    dibujar_gestion(&mut l, &cfg, &ctx, None);
                    vivo_gestion(&mut l, &con, pagina);
                }
                let px = l.copiar(0.0, 0.0, an as f64 / esc + 2.0, al as f64 / esc + 2.0);
                let mut b = Vec::from(*b"BM");
                for v in [54 + px.len() as u32 * 4, 0, 54, 40, an as u32, (-al) as u32, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] {
                    b.extend_from_slice(&v.to_le_bytes());
                }
                px.iter().for_each(|p| b.extend_from_slice(&(p | 0xFF00_0000).to_le_bytes()));
                std::fs::write(format!("{ruta}/{nombre}-{pagina}.bmp"), b).unwrap();
            }
        }
    }

    /// 150 aperturas del desplegable con su vidrio e icono: los objetos graficos de Windows no pueden ir en aumento.
    /// Las demas pruebas corren a la vez y usan los suyos: por eso el margen, muy por debajo de uno por apertura.
    #[test]
    fn abrir_y_cerrar_no_deja_recursos_sin_soltar() {
        let objetos = || unsafe { GetGuiResources(GetCurrentProcess(), 0) + GetGuiResources(GetCurrentProcess(), 1) };
        let una = || unsafe {
            let mut l = Lienzo::nuevo(FLY_ANCHO, FLY_ALTO, 0.5).expect("lienzo");
            if let Some(v) = crate::cristal::Cristal::de_pantalla(0, 0, l.ancho, l.alto) {
                l.esmerilar(&v, 0, FONDO(), VIDRIO);
            }
            dibujar_flyout(&mut l, &CFG, &Default::default(), "", None);
            DestroyIcon(crate::bandeja::crear_icono(16));
        };
        una();
        let antes = objetos();
        (0..150).for_each(|_| una());
        assert!(antes > 0 && crate::idioma::baja_de(objetos, antes + 100), "de {antes} a {}", objetos());
    }

    #[test]
    fn flechas_van_hacia_donde_apuntan() {
        let ir = |p, a, d| vecino(&zonas_gestion(p), Some(a), d).unwrap();
        // Navegacion: arriba y abajo cambian de pagina; a la derecha se entra en el contenido y a la izquierda se vuelve.
        assert!(ir(0, Accion::Pagina(3), Dir::Abajo) == Accion::Pagina(4));
        assert!(ir(P_BARRA, Accion::Pagina(P_BARRA), Dir::Der) != Accion::Pagina(P_BARRA));
        assert!(matches!(ir(P_BARRA, Accion::Barra(0), Dir::Izq), Accion::Pagina(_)));
        // Tema y tono.
        assert!(ir(P_APARIENCIA, Accion::Tema(0), Dir::Der) == Accion::Tema(1));
        assert!(ir(P_APARIENCIA, Accion::Tema(0), Dir::Abajo) == Accion::Tono(TONO_AUTO));
        assert!(ir(P_APARIENCIA, Accion::Tono(1), Dir::Der) == Accion::Tono(2));
        assert!(ir(P_APARIENCIA, Accion::Tono(1), Dir::Arriba) == Accion::Tono(TONO_AUTO));
        // Secciones: cuadricula de 3 x 2.
        assert!(ir(0, Accion::Alt(CPU), Dir::Der) == Accion::Alt(MEM));
        assert!(ir(0, Accion::Alt(CPU), Dir::Abajo) == Accion::Alt(DISCO));
        assert!(ir(0, Accion::Alt(PROC), Dir::Izq) == Accion::Alt(RED));
        // En el borde el foco se queda.
        assert!(ir(0, Accion::Alt(GPU), Dir::Der) == Accion::Alt(GPU));
        assert!(ir(0, Accion::Esquina(0), Dir::Der) == Accion::Esquina(1) && ir(0, Accion::Esquina(0), Dir::Abajo) == Accion::Mover);
        assert!(ir(P_AVISOS, Accion::TempMax(80), Dir::Der) == Accion::TempMax(85) && ir(P_AVISOS, Accion::TempMax(80), Dir::Abajo) == Accion::AvisoDisco);
        assert!(ir(P_BARRA, Accion::Barra(2), Dir::Abajo) == Accion::Barra(6) && ir(P_BARRA, Accion::Barra(6), Dir::Abajo) == Accion::Barra(10) && matches!(ir(P_BARRA, Accion::Barra(10), Dir::Abajo), Accion::Lado(_)) && ir(P_BARRA, Accion::Lado(1), Dir::Abajo) == Accion::Traslucida(1));
        assert!(ir(P_BARRA, Accion::Traslucida(1), Dir::Der) == Accion::Traslucida(2) && ir(P_BARRA, Accion::Traslucida(0), Dir::Abajo) == Accion::Ocultar && ir(P_BARRA, Accion::Ocultar, Dir::Der) == Accion::InicioEstilo);
    }

    #[test]
    fn todo_control_se_alcanza_con_flechas() {
        for p in 0..=DESPLEGABLE {
            let z = zonas_gestion(p);
            let mut vistos = vec![z[0].a];
            let mut i = 0;
            while i < vistos.len() {
                for d in [Dir::Izq, Dir::Der, Dir::Arriba, Dir::Abajo] {
                    let s = vecino(&z, Some(vistos[i]), d).unwrap();
                    if !vistos.contains(&s) {
                        vistos.push(s);
                    }
                }
                i += 1;
            }
            assert_eq!(vistos.len(), z.len(), "pagina {p}");
        }
    }

    /// Ningun control se sale de la ventana ni pisa a otro, en ninguna pagina.
    #[test]
    fn los_controles_no_se_pisan() {
        for p in 0..=DESPLEGABLE {
            let z = zonas_gestion(p);
            for (i, a) in z.iter().enumerate() {
                assert!(a.x >= 0.0 && a.y >= 0.0 && a.x + a.w <= GES_ANCHO as f64 && a.y + a.h <= GES_ALTO as f64);
                for b in &z[i + 1..] {
                    assert!(a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y, "pagina {p}");
                }
            }
        }
    }

    /// En los tres idiomas y con todos los estilos y tonos: nada sin traducir, cortado ni encima de otro texto.
    #[test]
    fn los_tres_idiomas_caben() {
        use crate::arranque::Arranque;
        let mut mal = std::collections::BTreeSet::new();
        for idioma in crate::idioma::ES..=crate::idioma::PT {
            crate::idioma::elegir(idioma);
            for pagina in 0..=DESPLEGABLE {
                for k in 0..8u8 {
                    crate::idioma::CAJAS.take();
                    let par = k % 2 == 0;
                    let mut cfg = Config { v: [par; N], tono: if k == 7 { TONO_PROPIO } else { k }, barra: k, graficas: par, aviso_temp: par, aviso_disco: par, atajos: par, ..CFG };
                    cfg.perfiles = [Some(cfg.perfil()), (k > 3).then(|| CFG.perfil()), None];
                    let ctx = Contexto { pagina, placa: true, sensores: k % 2 == 0, arranque: if par { Arranque::Si } else { Arranque::Bloqueado }, bateria: k > 2, moviendo: par, confirmar: (k < 4).then_some(0), ocupados: k, lado: k % 4, movible: [Some(true), Some(false)][k as usize / 6] };
                    (cfg.isla, cfg.isla_lugar) = (k % 3, k % 3);
                    let (an, z) = if pagina == DESPLEGABLE {
                        let mut l = Lienzo::nuevo(FLY_ANCHO, FLY_ALTO, 1.0).expect("lienzo");
                        (FLY_ANCHO, dibujar_flyout(&mut l, &cfg, &ctx, "En pausa: el panel no se ve", None))
                    } else {
                        let mut l = Lienzo::nuevo(GES_ANCHO, GES_ALTO, 1.0).expect("lienzo");
                        (GES_ANCHO, dibujar_gestion(&mut l, &cfg, &ctx, None))
                    };
                    let z: Vec<_> = z.iter().map(|z| (z.x, z.y, z.w, z.h)).collect();
                    mal.extend(crate::idioma::revisar(&format!("idioma {idioma} pagina {pagina}"), an as f64, &z));
                }
            }
        }
        assert!(mal.is_empty(), "{mal:#?}");
    }

    /// Un lector de pantalla encuentra en cada control un nombre propio, traducido y que no se confunde con otro.
    #[test]
    fn cada_control_tiene_nombre_para_el_lector_de_pantalla() {
        let mut dichos = Vec::new();
        for idioma in crate::idioma::ES..=crate::idioma::PT {
            crate::idioma::elegir(idioma);
            crate::idioma::VISTOS.take();
            for p in 0..=DESPLEGABLE {
                let ctx = Contexto { pagina: p, ..Default::default() };
                let z = zonas_gestion(p);
                let nombres: Vec<String> = z.iter().map(|z| describir(z.a, &CFG, &ctx).0).collect();
                let numeros: Vec<i32> = z.iter().map(|z| numero(z.a)).collect();
                for i in 0..z.len() {
                    assert!(nombres[i].trim().len() > 1 && !nombres[i].ends_with(": "), "pagina {p}: control sin nombre");
                    assert!(!nombres[..i].contains(&nombres[i]) && !numeros[..i].contains(&numeros[i]), "pagina {p}: repetido {}", nombres[i]);
                }
                dichos.extend(nombres);
            }
            let mal = crate::idioma::revisar("nombres", 9999.0, &[]);
            assert!(mal.iter().all(|m| !m.contains("sin traducir")), "{mal:#?}");
            crate::idioma::CAJAS.take();
        }
    }

    #[test]
    fn el_raton_no_da_foco_de_teclado() {
        assert!(foco(false, Some(Accion::Alt(GPU))).is_none());
        assert!(foco(true, Some(Accion::Alt(GPU))) == Some(Accion::Alt(GPU)));
    }

    #[test]
    fn sin_foco_o_sin_zonas() {
        let z = zonas_gestion(0);
        assert!(vecino(&z, None, Dir::Abajo) == Some(z[0].a));
        assert!(z[0].a == Accion::Pagina(0), "Tab empieza por la navegacion, no por la barra de titulo");
        assert!(vecino(&[], None, Dir::Izq).is_none());
    }
}
