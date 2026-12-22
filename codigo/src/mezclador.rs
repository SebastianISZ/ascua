//! Mezclador de sonido: se abre desde su icono junto al reloj, con el volumen general y el de cada aplicacion.
//! Se ve en claro o en oscuro segun el tema elegido.
//! Abierto relee el sonido dos veces por segundo y solo repinta si algo cambio; mientras algo suena, una franja clara se
//! mueve dentro de su barra (solo se tocan esos pixeles). Cerrado no existe.

use crate::accesible::{Item, Orden, Tipo};
use crate::audio::Audio;
use crate::cristal::Cristal;
use crate::lienzo::*;
use crate::programa;
use crate::tema::*;
use crate::win::*;
use std::collections::HashMap;
use std::ptr::null_mut;

const ANCHO: f64 = 360.0;
const CABEZA: f64 = 182.0;
const FILA: f64 = 56.0;
const PIE: f64 = 12.0;
const RELOJ: usize = 1;
const RELECTURA_MS: u32 = 500;
const RELOJ_PULSO: usize = 2;
const PULSO_MS: u32 = 50;
/// Opacidad del color sobre el vidrio: deja intuir lo de detras sin perder contraste (lo comprueba una prueba de `tema.rs`).
pub const CRISTAL: f64 = 0.58;
pub const PASO: f32 = 0.02; // rueda del raton y flechas
const I_VOLUMEN: u8 = 13;
const I_SILENCIO: u8 = 14;
const I_DISPOSITIVOS: u8 = 18;
const CREMA: Color = rgb(255, 244, 228);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Control {
    /// Barra de volumen: 0 la general, 1.. las aplicaciones.
    Nivel(usize),
    Mudo(usize),
    Dispositivos,
}

/// Lo que la ventana pide a quien la aloja.
#[derive(PartialEq)]
pub enum Pide {
    Nada,
    Cerrar,
    Dispositivos,
}

/// Linea de volumen de la fila `i`: x inicial, ancho y centro vertical (unidades de diseno).
fn linea(i: usize) -> (f64, f64, f64) {
    if i == 0 { (32.0, 296.0, 128.0) } else { (64.0, 236.0, CABEZA + (i - 1) as f64 * FILA + 38.0) }
}

/// Control bajo el punto, con `n` aplicaciones a la vista.
fn control_en(x: f64, y: f64, n: usize) -> Option<Control> {
    let dentro = |a: f64, b: f64, w: f64, h: f64| x >= a && x < a + w && y >= b && y < b + h;
    if dentro(222.0, 12.0, 122.0, 32.0) {
        return Some(Control::Dispositivos);
    }
    let i = fila_en(y, n)?;
    let (lx, lw, ly) = linea(i);
    let (mx, my, lado) = if i == 0 { (28.0, 66.0, 40.0) } else { (308.0, ly - 28.0, 36.0) };
    if dentro(mx, my, lado, lado) {
        Some(Control::Mudo(i))
    } else {
        dentro(lx - 8.0, ly - 14.0, lw + 16.0, 28.0).then_some(Control::Nivel(i))
    }
}

fn fila_en(y: f64, n: usize) -> Option<usize> {
    if (56.0..148.0).contains(&y) {
        return Some(0);
    }
    let k = (y - CABEZA) / FILA;
    (k >= 0.0 && (k as usize) < n).then(|| k as usize + 1)
}

/// Volumen que corresponde a la posicion `x` en la fila `i`, en pasos de 1 %.
fn valor_en(x: f64, i: usize) -> f32 {
    let (lx, lw, _) = linea(i);
    (((x - lx) / lw).clamp(0.0, 1.0) * 100.0).round() as f32 / 100.0
}

/// La actividad sube de golpe y baja suave.
fn caida(antes: f32, ahora: f32) -> f32 {
    let v = ahora.max(antes * 0.75);
    if v < 0.01 { 0.0 } else { v }
}

/// true si Windows tiene activadas las animaciones; quien las apaga no ve la actividad moverse.
pub unsafe fn animaciones() -> bool {
    let mut v = 1i32;
    SystemParametersInfoW(0x1042, 0, &mut v as *mut i32 as *mut std::ffi::c_void, 0); // SPI_GETCLIENTAREAANIMATION
    v != 0
}

pub struct Mezclador {
    pub hwnd: HWND,
    pub cierre_ms: u64,
    l: Lienzo,
    audio: Audio,
    iconos: HashMap<String, Option<Vec<u32>>>,
    resaltado: Option<Control>,
    foco: Option<Control>,
    arrastre: Option<usize>,
    raton: f64,
    clave: String,
    picos: Vec<f32>,
    /// Lo que habia detras al abrir, desenfocado, y su alto en pixeles.
    cristal: Option<Cristal>,
    /// Vidrio ya compuesto y para que tema y alto vale: al mover el raton no se vuelve a calcular.
    base: (Vec<u32>, (Color, i32)),
    foto_alto: i32,
    esc: f64,
    /// x, y del borde anclado y si crece hacia arriba (barra de tareas abajo).
    lugar: (i32, i32, bool),
    tope: usize,
}

impl Mezclador {
    /// `area`: donde cabe; se abre centrado en `x`, pegado al borde de la barra de tareas.
    pub unsafe fn nuevo(clase: &[u16], hinst: HANDLE, esc: f64, area: &RECT, x: i32, abajo: bool) -> Option<Mezclador> {
        let audio = Audio::abrir()?;
        let margen = (8.0 * esc).round() as i32;
        let tope = ((((area.bottom - area.top - 2 * margen) as f64 / esc - CABEZA - PIE) / FILA) as usize).max(1);
        let l = Lienzo::nuevo(ANCHO as i32, alto(audio.canales.len().min(tope)) as i32, esc)?;
        let ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST;
        let hwnd = CreateWindowExW(ex, clase.as_ptr(), w("Ascua - Mezclador de sonido").as_ptr(), WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), hinst, null_mut());
        if hwnd.is_null() {
            return None;
        }
        let x = (x - l.ancho / 2).clamp(area.left + margen, (area.right - l.ancho - margen).max(area.left + margen));
        let lugar = (x, if abajo { area.bottom - margen } else { area.top + margen }, abajo);
        // Se toma antes de mostrarse y con el alto maximo, por si aparecen mas aplicaciones con la ventana abierta.
        let foto_alto = (alto(tope) * esc).round() as i32;
        let cristal = Cristal::de_pantalla(lugar.0, if abajo { lugar.1 - foto_alto } else { lugar.1 }, l.ancho, foto_alto);
        let mut m = Mezclador { hwnd, cierre_ms: 0, l, audio, iconos: HashMap::new(), resaltado: None, foco: None, arrastre: None, raton: 0.0, clave: String::new(), picos: Vec::new(), cristal, base: (Vec::new(), (0, 0)), foto_alto, esc, lugar, tope };
        m.dibujar();
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        SetTimer(hwnd, RELOJ, RELECTURA_MS, null_mut());
        if animaciones() {
            SetTimer(hwnd, RELOJ_PULSO, PULSO_MS, null_mut());
        }
        Some(m)
    }

    pub unsafe fn visible(&self) -> bool {
        IsWindowVisible(self.hwnd) != 0
    }

    pub unsafe fn ocultar(&mut self) {
        if self.visible() {
            KillTimer(self.hwnd, RELOJ);
            KillTimer(self.hwnd, RELOJ_PULSO);
            ShowWindow(self.hwnd, SW_HIDE);
            self.cierre_ms = GetTickCount64();
        }
    }

    fn filas(&self) -> usize {
        self.audio.canales.len().min(self.tope)
    }

    unsafe fn dibujar(&mut self) {
        let n = self.filas();
        let datos: Vec<(String, String, f32, bool)> = self.audio.canales.iter().take(n).map(|k| (k.nombre.clone(), k.ruta.clone(), k.vol, k.mudo)).collect();
        let salida = self.audio.hay_salida();
        let clave = format!("{:?}{:?}{:?}{:?}{}{}", self.resaltado, self.foco, datos, self.audio.estado(0), self.audio.dispositivo, FONDO());
        if clave == self.clave {
            return;
        }
        self.clave = clave;
        let lado = (32.0 * self.esc).round() as i32;
        for d in &datos {
            if !self.iconos.contains_key(&d.1) {
                self.iconos.insert(d.1.clone(), programa::icono(&d.1, lado));
            }
        }
        let al = alto(n);
        if self.l.alto != (al * self.esc).round() as i32 {
            match Lienzo::nuevo(ANCHO as i32, al as i32, self.esc) {
                Some(l) => self.l = l,
                None => return,
            }
        }
        let (res, foco) = (self.resaltado, self.foco);
        let l = &mut self.l;
        let sirve = (FONDO(), l.alto);
        if self.base.1 == sirve {
            l.pegar(&self.base.0, 0.0, 0.0, ANCHO, al);
        } else {
            match self.cristal.as_ref() {
                Some(c) => l.esmerilar(c, if self.lugar.2 { (self.foto_alto - l.alto).max(0) as usize } else { 0 }, FONDO(), CRISTAL),
                None => l.limpiar(FONDO()),
            }
            l.brillo(340.0, 0.0, 240.0, AMBAR, 0.10);
            self.base = (l.copiar(0.0, 0.0, ANCHO, al), sirve);
        }
        l.texto(16.0, 12.0, "Sonido", F_SEMI20, TEXTO(), false);
        l.rrect(222.0, 12.0, 122.0, 32.0, 10.0, CARBON(), if res == Some(Control::Dispositivos) { 0.12 } else { 0.05 });
        l.borde(222.0, 12.0, 122.0, 32.0, 10.0, CARBON(), 0.14);
        l.icono(I_DISPOSITIVOS, 232.0, 18.0, SEC());
        l.texto(258.0, 20.0, "Dispositivos", F_REG12, TEXTO(), false);
        if foco == Some(Control::Dispositivos) {
            l.contorno(221.0, 11.0, 124.0, 34.0, 11.0, CARBON(), 2.0);
        }
        l.rrect(16.0, 56.0, 328.0, 92.0, 16.0, TARJ(), 0.55);
        l.borde(16.0, 56.0, 328.0, 92.0, 16.0, NARANJA, 0.40);
        l.rrect(28.0, 66.0, 40.0, 40.0, 12.0, NARANJA, if res == Some(Control::Mudo(0)) { 0.30 } else { 0.18 });
        let (vol, mudo) = self.audio.estado(0).unwrap_or((0.0, false));
        l.icono(if mudo { I_SILENCIO } else { I_VOLUMEN }, 38.0, 76.0, NARANJA_TXT());
        l.texto(80.0, 65.0, "Volumen general", F_SEMI14, TEXTO(), false);
        l.texto_corto(80.0, 86.0, if salida { &self.audio.dispositivo } else { "Sin salida de sonido" }, F_REG12, SEC(), if mudo { 150.0 } else { 180.0 });
        nivel(l, 0, vol, mudo, res, foco);
        l.texto(24.0, 160.0, "APLICACIONES", F_REG11, SEC(), false);
        if n == 0 {
            l.texto(24.0, CABEZA + 14.0, "Ninguna aplicación está usando el sonido", F_REG12, SEC(), false);
        }
        for (k, (nombre, ruta, vol, mudo)) in datos.iter().enumerate() {
            let (i, y) = (k + 1, CABEZA + k as f64 * FILA);
            if matches!(res, Some(Control::Nivel(j) | Control::Mudo(j)) if j == i) {
                l.rrect(12.0, y + 2.0, 336.0, 52.0, 12.0, CARBON(), 0.05);
            }
            if let Some(Some(v)) = self.iconos.get(ruta) {
                l.imagen(v, lado as usize, 20.0, y + 12.0);
            } else {
                l.rrect(20.0, y + 12.0, 32.0, 32.0, 8.0, CARBON(), 0.10);
                l.icono(I_VOLUMEN, 26.0, y + 18.0, SEC());
            }
            l.texto_corto(64.0, y + 5.0, nombre, F_SEMI13, TEXTO(), 172.0);
            nivel(l, i, *vol, *mudo, res, foco);
            if res == Some(Control::Mudo(i)) {
                l.rrect(308.0, y + 10.0, 36.0, 36.0, 10.0, CARBON(), 0.09);
            }
            l.icono(if *mudo { I_SILENCIO } else { I_VOLUMEN }, 316.0, y + 18.0, if *mudo { NARANJA_TXT() } else { SEC() });
        }
        l.finalizar(16.0);
        self.pintar_picos();
        self.mostrar();
    }

    /// Lee cuanto suena cada fila y repinta solo las franjas, si alguna se movio al menos un pixel.
    unsafe fn pulso(&mut self) {
        let n = self.filas() + 1;
        self.picos.resize(n, 0.0);
        let mut cambio = false;
        for i in 0..n {
            let p = if self.audio.estado(i).map_or(true, |e| e.1) { 0.0 } else { self.audio.pico(i) };
            let nuevo = caida(self.picos[i], p);
            cambio |= (nuevo * 250.0).round() != (self.picos[i] * 250.0).round();
            self.picos[i] = nuevo;
        }
        if cambio {
            self.pintar_picos();
            self.mostrar();
        }
    }

    fn pintar_picos(&mut self) {
        let claro = if oscuro() { 0xFFE3C8 } else { 0x9C3D08 };
        for i in 0..self.picos.len().min(self.filas() + 1) {
            let (x, w, y) = linea(i);
            let Some((v, false)) = self.audio.estado(i) else { continue };
            let (ini, fin) = (x + 3.0, x + w * v as f64 - 8.0);
            if fin > ini {
                self.l.franja(ini, fin, y - 2.0, 4.0, NARANJA);
                self.l.franja(ini, ini + (fin - ini) * self.picos[i] as f64, y - 2.0, 4.0, claro);
            }
        }
    }

    unsafe fn mostrar(&self) {
        let l = &self.l;
        let (x, y, abajo) = self.lugar;
        let mut pos = POINT { x, y: if abajo { y - l.alto } else { y } };
        let (mut tam, mut origen) = (SIZE { cx: l.ancho, cy: l.alto }, POINT { x: 0, y: 0 });
        let mut mezcla = BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA };
        UpdateLayeredWindow(self.hwnd, null_mut(), &mut pos, &mut tam, l.dc(), &mut origen, 0, &mut mezcla, ULW_ALPHA);
    }

    /// Controles para un lector de pantalla: volumen y silencio de cada fila, y Dispositivos.
    pub unsafe fn accesible(&self) -> (String, Vec<Item>) {
        let t = crate::idioma::t;
        let (mut r, s) = (RECT::default(), self.esc);
        GetWindowRect(self.hwnd, &mut r);
        let sitio = |x: f64, y: f64, w: f64, h: f64| [r.left as f64 + x * s, r.top as f64 + y * s, w * s, h * s];
        let mut v = Vec::new();
        for i in 0..=self.filas() {
            let Some((vol, mudo)) = self.audio.estado(i) else { continue };
            let nombre = if i == 0 { t("Volumen general") } else { t(&self.audio.canales[i - 1].nombre) };
            let (x, w, y) = linea(i);
            v.push(Item { id: id_de(Control::Nivel(i)), nombre: nombre.to_string(), tipo: Tipo::Nivel((vol as f64 * 100.0).round()), lugar: sitio(x - 8.0, y - 14.0, w + 16.0, 28.0), foco: self.foco == Some(Control::Nivel(i)) });
            let (x, y, lado) = if i == 0 { (28.0, 66.0, 40.0) } else { (308.0, y - 28.0, 36.0) };
            v.push(Item { id: id_de(Control::Mudo(i)), nombre: format!("{}: {nombre}", t("Silenciar")), tipo: Tipo::Interruptor(mudo), lugar: sitio(x, y, lado, lado), foco: false });
        }
        v.push(Item { id: id_de(Control::Dispositivos), nombre: t("Dispositivos de sonido").to_string(), tipo: Tipo::Boton, lugar: sitio(222.0, 12.0, 122.0, 32.0), foco: self.foco == Some(Control::Dispositivos) });
        (t("Mezclador de sonido").to_string(), v)
    }

    /// Lo que pide un lector de pantalla.
    pub unsafe fn hacer(&mut self, id: i32, o: Orden) -> Pide {
        let Some(c) = (0..=self.filas()).flat_map(|i| [Control::Nivel(i), Control::Mudo(i)]).chain([Control::Dispositivos]).find(|c| id_de(*c) == id) else { return Pide::Nada };
        let pide = match (o, c) {
            (Orden::Poner(v), Control::Nivel(i)) => {
                self.audio.poner_volumen(i, v as f32 / 100.0);
                Pide::Nada
            }
            (Orden::Enfocar, _) => {
                self.foco = Some(c);
                Pide::Nada
            }
            (Orden::Pulsar, _) => self.activar(c),
            _ => Pide::Nada,
        };
        self.dibujar();
        pide
    }

    pub fn enfocado(&self) -> Option<i32> {
        self.foco.map(id_de)
    }

    fn mover(&mut self, i: usize, d: f32) {
        if let Some((v, _)) = self.audio.estado(i) {
            self.audio.poner_volumen(i, ((v + d) * 100.0).round() / 100.0);
        }
    }

    fn activar(&mut self, c: Control) -> Pide {
        match c {
            Control::Dispositivos => return Pide::Dispositivos,
            Control::Mudo(i) | Control::Nivel(i) => {
                if let Some((_, m)) = self.audio.estado(i) {
                    self.audio.poner_mudo(i, !m);
                }
            }
        }
        Pide::Nada
    }

    /// Siguiente control del teclado: General, aplicaciones y Dispositivos, en circulo.
    fn siguiente(&self, atras: bool) -> Control {
        let n = self.filas() + 2;
        let ahora = match self.foco {
            Some(Control::Nivel(i)) | Some(Control::Mudo(i)) => i.min(n - 2),
            Some(Control::Dispositivos) => n - 1,
            None => return Control::Nivel(0),
        };
        let k = (ahora + if atras { n - 1 } else { 1 }) % n;
        if k == n - 1 { Control::Dispositivos } else { Control::Nivel(k) }
    }

    /// Mensajes de su ventana. None: que lo resuelva Windows.
    pub unsafe fn mensaje(&mut self, m: u32, wp: usize, lp: isize) -> Option<Pide> {
        let x = (lp & 0xFFFF) as i16 as f64 / self.esc;
        let y = ((lp >> 16) & 0xFFFF) as i16 as f64 / self.esc;
        let mut pide = Pide::Nada;
        match m {
            WM_TIMER if wp == RELOJ_PULSO => {
                self.pulso();
                return Some(Pide::Nada);
            }
            WM_TIMER => {
                if self.arrastre.is_none() {
                    self.audio.leer();
                }
            }
            WM_ACTIVATE if (wp & 0xFFFF) == 0 => return Some(Pide::Cerrar),
            WM_MOUSEMOVE => {
                self.raton = y;
                match self.arrastre {
                    Some(i) => self.audio.poner_volumen(i, valor_en(x, i)),
                    None => self.resaltado = control_en(x, y, self.filas()),
                }
                let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: self.hwnd, dwHoverTime: 0 };
                TrackMouseEvent(&mut t);
            }
            WM_MOUSELEAVE => self.resaltado = None,
            WM_LBUTTONDOWN => {
                self.foco = None;
                match control_en(x, y, self.filas()) {
                    Some(Control::Nivel(i)) => {
                        self.arrastre = Some(i);
                        SetCapture(self.hwnd);
                        self.audio.poner_volumen(i, valor_en(x, i));
                    }
                    Some(c) => pide = self.activar(c),
                    None => {}
                }
            }
            // Al soltar la captura Windows llama aqui otra vez: entonces no hay nada que hacer.
            WM_CAPTURECHANGED => {
                self.arrastre = None;
                return Some(Pide::Nada);
            }
            WM_LBUTTONUP => {
                if self.arrastre.take().is_some() {
                    ReleaseCapture();
                }
            }
            WM_MOUSEWHEEL => {
                let giro = (wp >> 16) as u16 as i16 as f32 / 120.0;
                if let Some(i) = fila_en(self.raton, self.filas()) {
                    self.mover(i, giro * PASO);
                }
            }
            WM_KEYDOWN => match (wp, self.foco) {
                (VK_ESCAPE, _) => return Some(Pide::Cerrar),
                (VK_TAB, _) => self.foco = Some(self.siguiente(GetKeyState(VK_SHIFT) < 0)),
                (VK_DOWN, _) => self.foco = Some(self.siguiente(false)),
                (VK_UP, _) => self.foco = Some(self.siguiente(true)),
                (VK_LEFT, Some(Control::Nivel(i))) => self.mover(i, -PASO),
                (VK_RIGHT, Some(Control::Nivel(i))) => self.mover(i, PASO),
                (VK_RETURN | VK_SPACE, Some(c)) => pide = self.activar(c),
                _ => return None,
            },
            _ => return None,
        }
        self.dibujar();
        Some(pide)
    }
}

impl Drop for Mezclador {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.hwnd);
        }
    }
}

fn id_de(c: Control) -> i32 {
    match c {
        Control::Dispositivos => 1,
        Control::Nivel(i) => i as i32 * 2 + 2,
        Control::Mudo(i) => i as i32 * 2 + 3,
    }
}

fn alto(n: usize) -> f64 {
    CABEZA + n.max(1) as f64 * FILA + PIE
}

/// Cifra y barra de volumen de una fila. Silenciada pierde el naranja y lo dice con palabras, no solo con color.
fn nivel(l: &mut Lienzo, i: usize, v: f32, mudo: bool, res: Option<Control>, foco: Option<Control>) {
    let (x, w, y) = linea(i);
    let cifra = if mudo { "Silencio".to_string() } else { crate::idioma::cifra(format!("{:.0} %", v * 100.0)) };
    if i == 0 {
        l.texto(332.0, 66.0, &cifra, F_SEMI20, TEXTO(), true);
    } else {
        l.texto(x + w, y - 32.0, &cifra, F_REG12, SEC(), true);
    }
    let c = if mudo { TENUE() } else { NARANJA };
    l.rrect(x, y - 3.0, w, 6.0, 3.0, TRAZO(), 0.8);
    l.rrect(x, y - 3.0, (w * v as f64).max(6.0), 6.0, 3.0, c, 1.0);
    let p = x + w * v as f64;
    if res == Some(Control::Nivel(i)) {
        l.rrect(p - 12.0, y - 12.0, 24.0, 24.0, 12.0, c, 0.24);
    }
    l.circulo(p, y, 8.0, c);
    l.circulo(p, y, 3.0, CREMA);
    if foco == Some(Control::Nivel(i)) {
        l.contorno(x - 10.0, y - 12.0, w + 20.0, 24.0, 12.0, CARBON(), 2.0);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cada_control_esta_donde_se_dibuja() {
        assert_eq!(control_en(282.0, 28.0, 5), Some(Control::Dispositivos));
        assert_eq!(control_en(48.0, 86.0, 5), Some(Control::Mudo(0)));
        assert_eq!(control_en(200.0, 128.0, 5), Some(Control::Nivel(0)));
        for i in 1..=5 {
            let (x, w, y) = linea(i);
            assert_eq!(control_en(x + w, y, 5), Some(Control::Nivel(i)));
            assert_eq!(control_en(326.0, y - 10.0, 5), Some(Control::Mudo(i)));
        }
        assert_eq!(control_en(200.0, linea(3).2, 2), None, "filas que no existen no responden");
        assert_eq!(control_en(200.0, 165.0, 5), None);
    }

    #[test]
    fn la_actividad_baja_suave_y_se_apaga() {
        assert_eq!((caida(0.0, 0.8), caida(0.8, 0.0)), (0.8, 0.6));
        assert_eq!((0..40).fold(1.0, |v, _| caida(v, 0.0)), 0.0);
    }

    /// Captura de la ventana con el sonido real, sobre blanco y negro: `ASCUA_SALIDA=<bmp> cargo test --release -- --ignored exporta_mezclador`
    #[test]
    #[ignore = "genera una imagen para revisar"]
    fn exporta_mezclador() {
        crate::idioma::de_entorno();
        unsafe {
            let clase = w("STATIC");
            let a = RECT { left: 0, top: 48, right: 1920, bottom: 1080 };
            let mut m = Mezclador::nuevo(&clase, null_mut(), 1.0, &a, 1700, false).expect("mezclador");
            m.picos = vec![0.6; m.filas() + 1];
            let (an, al) = (m.l.ancho as usize, m.l.alto as usize);
            let mut fin: Vec<Vec<u32>> = Vec::new();
            for osc in [true, false] {
                crate::tema::elegir(if osc { crate::config::TEMA_OSCURO } else { crate::config::TEMA_CLARO });
                crate::tema::refrescar();
                m.dibujar();
                fin.push(m.l.copiar(0.0, 0.0, ANCHO, alto(m.filas())));
            }
            let mut b: Vec<u8> = Vec::new();
            let (tw, tam) = (an * 2, an * 2 * al * 4);
            b.extend(b"BM");
            for v in [54 + tam as u32, 0, 54, 40, tw as u32, (al as i32).wrapping_neg() as u32, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] {
                b.extend(v.to_le_bytes());
            }
            for y in 0..al {
                for (k, f) in fin.iter().enumerate() {
                    for x in 0..an {
                        let (p, d) = (f[y * an + x], if (y / 60 + k) % 2 == 0 { 255.0 } else { 0.0 });
                        let q = 1.0 - (p >> 24) as f64 / 255.0;
                        b.extend([0, 8, 16].map(|i| (((p >> i) & 255) as f64 + d * q).round().min(255.0) as u8));
                        b.push(255);
                    }
                }
            }
            std::fs::write(std::env::var("ASCUA_SALIDA").expect("ASCUA_SALIDA"), b).unwrap();
        }
    }

    /// El mezclador con aplicaciones inventadas, sin abrir ninguna ventana: `ASCUA_SALIDA=<carpeta>`, en crudo con transparencia.
    #[test]
    #[ignore = "genera imagenes para revisar"]
    fn exporta_muestra() {
        let ruta = std::env::var("ASCUA_SALIDA").expect("ASCUA_SALIDA");
        crate::idioma::de_entorno();
        let (salida, nombres) = match crate::idioma::actual() {
            crate::idioma::EN => ("Headphones", ["Browser", "Music", "Video call", "Game"]),
            crate::idioma::PT => ("Fones de ouvido", ["Navegador", "Música", "Videochamada", "Jogo"]),
            _ => ("Auriculares", ["Navegador", "Música", "Videollamada", "Juego"]),
        };
        let (an, al) = (ANCHO as i32, alto(4) as i32);
        for (tema, nombre) in [(crate::config::TEMA_OSCURO, "oscuro"), (crate::config::TEMA_CLARO, "claro")] {
            crate::tema::elegir(tema);
            crate::tema::refrescar();
            let mut audio = Audio::abrir().expect("sonido");
            audio.de_muestra(salida, nombres);
            let cristal = Some(Cristal::reducir(&crate::idioma::detras(an, al, 1536, 66), an as usize, al as usize));
            let l = Lienzo::nuevo(an, al, 1.0).unwrap();
            let mut m = Mezclador { hwnd: null_mut(), cierre_ms: 0, l, audio, iconos: HashMap::new(), resaltado: None, foco: None, arrastre: None, raton: 0.0, clave: String::new(), picos: vec![0.6, 0.7, 0.5, 0.2, 0.0], cristal, base: (Vec::new(), (0, 0)), foto_alto: al, esc: 1.0, lugar: (0, 0, false), tope: 8 };
            unsafe { m.dibujar() };
            let px = m.l.copiar(0.0, 0.0, an as f64, al as f64);
            assert_eq!(px.len(), (an * al) as usize);
            let b: Vec<u8> = [an as u32, al as u32].iter().chain(&px).flat_map(|v| v.to_le_bytes()).collect();
            std::fs::write(format!("{ruta}/mezclador-{nombre}.bin"), b).unwrap();
        }
    }

    #[test]
    fn el_raton_da_volumenes_de_cero_a_cien() {
        assert_eq!((valor_en(-50.0, 0), valor_en(900.0, 0), valor_en(180.0, 0)), (0.0, 1.0, 0.5));
        assert_eq!((valor_en(64.0, 2), valor_en(300.0, 2)), (0.0, 1.0));
    }
}
