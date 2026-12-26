//! Mezclador: se abre desde sus iconos junto al reloj, con una pestana para el sonido y otra para el microfono. Las dos son
//! iguales: el volumen general y el de cada aplicacion.
//! Se ve en claro o en oscuro segun el tema elegido.
//! Abierto relee el sonido dos veces por segundo y solo repinta si algo cambio; mientras algo suena, una franja clara se
//! mueve al pie de su barra (solo se tocan esos pixeles). Cerrado no existe.

use crate::accesible::{Item, Orden, Tipo};
use crate::audio::{Audio, MICRO, SALIDA};
use crate::cristal::Cristal;
use crate::lienzo::*;
use crate::programa;
use crate::tema::*;
use crate::win::*;
use std::collections::HashMap;
use std::ptr::null_mut;

const ANCHO: f64 = 360.0;
const CABEZA: f64 = 198.0;
const FILA: f64 = 50.0;
const PIE: f64 = 10.0;
const RADIO: f64 = 24.0;
/// Botones de silencio, a la derecha de cada barra: x y ancho.
const SILENCIO: (f64, f64) = (296.0, 48.0);
/// Las dos pestanas, (x, ancho): «Micrófono» es bastante mas largo que «Sonido» en los tres idiomas.
const VISTAS: [(f64, f64); 2] = [(16.0, 89.0), (105.0, 113.0)];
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
pub const I_MICRO: u8 = 25;
pub const I_MICRO_MUDO: u8 = 26;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Control {
    /// Barra de volumen: 0 la general, 1.. las aplicaciones.
    Nivel(usize),
    Mudo(usize),
    Dispositivos,
    /// Pestana: `SALIDA` o `MICRO`.
    Vista(u32),
}

/// Lo que la ventana pide a quien la aloja.
#[derive(PartialEq)]
pub enum Pide {
    Nada,
    Cerrar,
    Dispositivos,
}

/// Barra de volumen de la fila `i`: x, y, ancho, alto y radio (unidades de diseno).
fn barra(i: usize) -> (f64, f64, f64, f64, f64) {
    if i == 0 { (16.0, 106.0, 272.0, 52.0, 18.0) } else { (16.0, CABEZA + (i - 1) as f64 * FILA, 272.0, 44.0, 14.0) }
}

/// Control bajo el punto, con `n` aplicaciones a la vista.
fn control_en(x: f64, y: f64, n: usize) -> Option<Control> {
    let dentro = |a: f64, b: f64, w: f64, h: f64| x >= a && x < a + w && y >= b && y < b + h;
    if dentro(228.0, 12.0, 116.0, 32.0) {
        return Some(Control::Dispositivos);
    }
    if let Some(v) = [SALIDA, MICRO].into_iter().find(|v| dentro(VISTAS[*v as usize].0, 12.0, VISTAS[*v as usize].1, 32.0)) {
        return Some(Control::Vista(v));
    }
    let i = fila_en(y, n)?;
    let (bx, by, bw, bh, _) = barra(i);
    if dentro(SILENCIO.0, by, SILENCIO.1, bh) {
        Some(Control::Mudo(i))
    } else {
        dentro(bx, by, bw, bh).then_some(Control::Nivel(i))
    }
}

fn fila_en(y: f64, n: usize) -> Option<usize> {
    if (56.0..166.0).contains(&y) {
        return Some(0);
    }
    let k = (y - CABEZA) / FILA;
    (k >= 0.0 && (k as usize) < n).then(|| k as usize + 1)
}

/// Volumen que corresponde a la posicion `x` de una barra, en pasos de 1 %.
fn valor_en(x: f64) -> f32 {
    let (bx, _, bw, ..) = barra(0);
    (((x - bx) / bw).clamp(0.0, 1.0) * 100.0).round() as f32 / 100.0
}

/// Cuanto cambia el volumen un giro de la rueda: de 2 en 2, y de 4 en 4 si se gira rapido.
pub fn rueda(giro: f32) -> f32 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static ULTIMO: AtomicU64 = AtomicU64::new(0);
    let ahora = unsafe { GetTickCount64() };
    giro * PASO * if ahora - ULTIMO.swap(ahora, Ordering::Relaxed) < 60 { 2.0 } else { 1.0 }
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
    /// true justo tras ocultarse: ignora solo el primer clic de cierre que llega detras de WM_ACTIVATE.
    pub rebote: bool,
    l: Lienzo,
    audio: Audio,
    iconos: HashMap<String, Option<Vec<u32>>>,
    resaltado: Option<Control>,
    foco: Option<Control>,
    arrastre: Option<usize>,
    raton: f64,
    clave: String,
    /// El control resaltado que ya esta dibujado.
    res_visto: Option<Control>,
    picos: Vec<f32>,
    /// Lo que hay debajo de cada franja de actividad.
    bajo: Vec<Vec<u32>>,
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
    pub unsafe fn nuevo(clase: &[u16], hinst: HANDLE, esc: f64, area: &RECT, x: i32, abajo: bool, vista: u32) -> Option<Mezclador> {
        let m = Self::oculto(clase, hinst, esc, area, x, abajo, vista)?;
        m.mostrarse();
        Some(m)
    }

    /// Ya dibujado, sin salir todavia en pantalla.
    unsafe fn oculto(clase: &[u16], hinst: HANDLE, esc: f64, area: &RECT, x: i32, abajo: bool, vista: u32) -> Option<Mezclador> {
        let audio = Audio::abrir(vista)?;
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
        // Captura solo el alto actual mas un pequeno margen (3 filas extra), en vez de toda la pantalla.
        let filas_foto = (audio.canales.len().max(1) + 3).min(tope);
        let foto_alto = (alto(filas_foto) * esc).round() as i32;
        let cristal = Cristal::de_pantalla(lugar.0, if abajo { lugar.1 - foto_alto } else { lugar.1 }, l.ancho, foto_alto);
        let mut m = Mezclador { hwnd, cierre_ms: 0, rebote: false, l, audio, iconos: HashMap::new(), resaltado: None, foco: None, arrastre: None, raton: 0.0, clave: String::new(), res_visto: None, picos: Vec::new(), bajo: Vec::new(), cristal, base: (Vec::new(), (0, 0)), foto_alto, esc, lugar, tope };
        m.dibujar();
        Some(m)
    }

    /// Prepara el mezclador recien cerrado sin mostrarlo todavia (para poder recolocarlo en el estado antes de `mostrarse`).
    pub unsafe fn preparar_reapertura(&mut self, area: &RECT, x: i32, abajo: bool, vista: u32) {
        self.rebote = false;
        self.resaltado = None;
        self.foco = None;
        self.arrastre = None;
        self.picos.clear();
        let margen = (8.0 * self.esc).round() as i32;
        self.tope = ((((area.bottom - area.top - 2 * margen) as f64 / self.esc - CABEZA - PIE) / FILA) as usize).max(1);
        if vista != self.vista() {
            self.mostrar_vista(vista);
        } else {
            self.audio.leer();
        }
        let nx = (x - self.l.ancho / 2).clamp(area.left + margen, (area.right - self.l.ancho - margen).max(area.left + margen));
        let nuevo_lugar = (nx, if abajo { area.bottom - margen } else { area.top + margen }, abajo);
        let filas_foto = (self.audio.canales.len().max(1) + 3).min(self.tope);
        let nuevo_alto = (alto(filas_foto) * self.esc).round() as i32;
        if nuevo_lugar != self.lugar || self.cristal.is_none() || nuevo_alto > self.foto_alto {
            self.lugar = nuevo_lugar;
            self.foto_alto = nuevo_alto;
            self.cristal = Cristal::de_pantalla(nuevo_lugar.0, if abajo { nuevo_lugar.1 - nuevo_alto } else { nuevo_lugar.1 }, self.l.ancho, nuevo_alto);
            self.base = (Vec::new(), (0, 0));
            self.clave.clear();
        }
        self.dibujar();
    }

    pub unsafe fn mostrarse(&self) {
        let hwnd = self.hwnd;
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        SetTimer(hwnd, RELOJ, RELECTURA_MS, null_mut());
        if animaciones() {
            SetTimer(hwnd, RELOJ_PULSO, PULSO_MS, null_mut());
        }
    }

    /// Lo que muestra ahora.
    pub fn vista(&self) -> u32 {
        self.audio.flujo
    }

    pub unsafe fn poner_vista(&mut self, v: u32) {
        self.mostrar_vista(v);
        self.dibujar();
    }

    fn mostrar_vista(&mut self, v: u32) {
        if v != self.vista() {
            if let Some(a) = Audio::abrir(v) {
                (self.audio, self.arrastre, self.clave) = (a, None, String::new());
                self.picos.clear();
            }
        }
    }

    pub unsafe fn visible(&self) -> bool {
        IsWindowVisible(self.hwnd) != 0
    }

    pub unsafe fn ocultar(&mut self) {
        if self.visible() {
            KillTimer(self.hwnd, RELOJ);
            KillTimer(self.hwnd, RELOJ_PULSO);
            ShowWindow(self.hwnd, SW_HIDE);
            if !self.picos.is_empty() {
                self.picos.clear();
                self.pintar_picos();
                self.mostrar();
            }
            self.cierre_ms = GetTickCount64();
            self.rebote = true;
        }
    }

    fn filas(&self) -> usize {
        self.audio.canales.len().min(self.tope)
    }

    unsafe fn dibujar(&mut self) {
        let n = self.filas();
        let datos: Vec<(String, String, f32, bool)> = self.audio.canales.iter().take(n).map(|k| (k.nombre.clone(), k.ruta.clone(), k.vol, k.mudo)).collect();
        let (hay, micro) = (self.audio.hay(), self.vista() == MICRO);
        let uso = crate::microfono::Uso { hay, mudo: self.audio.mudo, apps: datos.iter().map(|d| d.0.clone()).collect() };
        let clave = format!("{micro}{:?}{:?}{:?}{}{}", self.foco, datos, self.audio.estado(0), self.audio.dispositivo, FONDO());
        // Si solo cambio el boton que tiene el raton encima, basta con el de antes y el de ahora.
        let trozos: Vec<_> = if clave != self.clave {
            vec![None]
        } else if self.resaltado != self.res_visto {
            [self.res_visto, self.resaltado].into_iter().flatten().map(|c| Some(trozo(c))).collect()
        } else {
            return;
        };
        self.res_visto = self.resaltado;
        self.clave = clave;
        let lado = (28.0 * self.esc).round() as i32;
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
        // Las franjas de actividad se quitan antes de retocar: van encima y se vuelven a poner al final.
        for (i, v) in self.bajo.iter().enumerate().filter(|_| trozos[0].is_some()) {
            self.l.pegar(v, 20.0, pie(i), 264.0, 3.0);
        }
        for t in trozos {
            let (res, foco) = (self.resaltado, self.foco);
            let l = &mut self.l;
            l.recortar(t);
            let sirve = (FONDO(), l.alto);
            if self.base.1 == sirve {
                l.pegar(&self.base.0, 0.0, 0.0, ANCHO, al);
            } else {
                match self.cristal.as_ref() {
                    Some(c) => l.esmerilar(c, if self.lugar.2 { (self.foto_alto - l.alto).max(0) as usize } else { 0 }, FONDO(), CRISTAL),
                    None => l.limpiar(FONDO()),
                }
                l.brillo(340.0, 0.0, 240.0, ACENTO_2(), 0.10);
                self.base = (l.copiar(0.0, 0.0, ANCHO, al), sirve);
            }
            l.velo(16.0, 12.0, 202.0, 34.0, 12.0, CARBON(), (0.10, 0.06));
            l.filo(16.0, 12.0, 202.0, 34.0, 12.0);
            for (v, icono, nombre) in [(SALIDA, I_VOLUMEN, "Sonido"), (MICRO, I_MICRO, "Micrófono")] {
                let ((x, ancho), sel) = (VISTAS[v as usize], micro == (v == MICRO));
                if sel {
                    l.realce(x + 3.0, 15.0, ancho - 6.0, 28.0, 9.0);
                } else if res == Some(Control::Vista(v)) {
                    l.rrect(x + 3.0, 15.0, ancho - 6.0, 28.0, 9.0, CARBON(), 0.08);
                }
                let x0 = x + (ancho - l.medir(nombre, F_SEMI13) - 22.0) / 2.0;
                l.icono(icono, x0 - 2.0, 19.0, if sel { CARBON_FIJO } else { SEC() });
                l.texto(x0 + 22.0, 20.0, nombre, F_SEMI13, if sel { CARBON_FIJO } else { SEC() }, false);
                if foco == Some(Control::Vista(v)) {
                    l.contorno(x, 12.0, ancho, 34.0, 12.0, CARBON(), 2.0);
                }
            }
            l.rrect(228.0, 12.0, 116.0, 34.0, 12.0, CARBON(), if res == Some(Control::Dispositivos) { 0.16 } else { 0.08 });
            l.filo(228.0, 12.0, 116.0, 34.0, 12.0);
            l.icono(I_DISPOSITIVOS, 232.0, 19.0, SEC());
            l.texto(254.0, 20.0, "Dispositivos", F_SEMI13, TEXTO(), false);
            if foco == Some(Control::Dispositivos) {
                l.contorno(227.0, 11.0, 118.0, 36.0, 13.0, CARBON(), 2.0);
            }
            let (vol, mudo) = self.audio.estado(0).unwrap_or((0.0, false));
            let (titulo, debajo) = match (micro, hay) {
                (true, _) => ("Micrófono", uso.texto()),
                (_, true) => ("Volumen general", self.audio.dispositivo.clone()),
                _ => ("Volumen general", "Sin salida de sonido".to_string()),
            };
            l.texto(20.0, 59.0, titulo, F_SEMI14, TEXTO(), false);
            l.texto_corto(20.0, 80.0, &debajo, F_REG12, if micro && mudo { MUDO() } else { SEC() }, 320.0);
            let cifra = |v: f32, mudo: bool| if mudo { "Silencio".to_string() } else { crate::idioma::cifra(format!("{:.0} %", v * 100.0)) };
            // Verde: alguien escucha el microfono. Rojo: en silencio.
            let silencio = |l: &mut Lienzo, i: usize, mudo: bool, en_uso: bool| {
                let (_, y, _, h, r) = barra(i);
                let (x, w) = SILENCIO;
                let c = if mudo { MUDO() } else if en_uso { USO() } else { SEC() };
                l.rrect(x, y, w, h, r, if mudo || en_uso { c } else { CARBON() }, if mudo || en_uso { 0.20 } else { 0.08 });
                l.filo(x, y, w, h, r);
                if res == Some(Control::Mudo(i)) {
                    l.rrect(x, y, w, h, r, CARBON(), 0.10);
                }
                l.icono(icono_de(micro, mudo), x + w / 2.0 - 10.0, y + h / 2.0 - 10.0, c);
                if foco == Some(Control::Mudo(i)) || foco == Some(Control::Nivel(i)) {
                    let (x, w) = if foco == Some(Control::Mudo(i)) { (x, w) } else { (barra(i).0, barra(i).2) };
                    l.contorno(x - 2.0, y - 2.0, w + 4.0, h + 4.0, r + 2.0, TEXTO(), 2.0);
                }
            };
            let b0 = barra(0);
            crate::piezas::barra_gruesa(l, b0, vol as f64, mudo, res == Some(Control::Nivel(0)), |l, c, _| {
                l.icono(icono_de(micro, mudo), b0.0 + 16.0, b0.1 + 16.0, if mudo { MUDO() } else { c });
                l.texto(b0.0 + b0.2 - 16.0, b0.1 + 15.0, &cifra(vol, mudo), F_SEMI16, if mudo { MUDO() } else { c }, true);
            });
            silencio(l, 0, mudo, micro && n > 0);
            l.texto(20.0, 173.0, if micro { "LO ESTÁN USANDO" } else { "APLICACIONES" }, F_REG11, SEC(), false);
            if n == 0 {
                l.rrect(16.0, CABEZA, 328.0, 44.0, 14.0, CARBON(), 0.05);
                l.texto_centrado(180.0, CABEZA + 14.0, if micro { "Ninguna aplicación está usando el micrófono" } else { "Ninguna aplicación está usando el sonido" }, F_REG12, SEC());
            }
            for (k, (nombre, ruta, vol, mudo)) in datos.iter().enumerate() {
                let i = k + 1;
                let (x, y, w, h, r) = barra(i);
                l.rrect(x, y, w, h, r, if *mudo { MUDO() } else { TARJ() }, if *mudo { 0.10 } else { 0.62 });
                let corte = x + w * *vol as f64;
                if *vol > 0.0 {
                    let vacia = (*vol < 1.0).then(|| l.copiar(corte, y, x + w - corte, h));
                    l.velo(x, y, w, h, r, if *mudo { CARBON() } else { ACENTO() }, if *mudo { (0.10, 0.06) } else { (0.46, 0.26) });
                    if *vol < 1.0 && corte > x + 2.0 {
                        l.rrect(corte - 1.5, y + 1.0, 1.5, (h - 2.0).max(0.0), 0.75, if *mudo { CARBON() } else { BLANCO }, if oscuro() { 0.22 } else { 0.38 });
                    }
                    if let Some(vacia) = vacia {
                        l.pegar(&vacia, corte, y, x + w - corte, h);
                    }
                }
                l.filo(x, y, w, h, r);
                if res == Some(Control::Nivel(i)) {
                    l.rrect(x, y, w, h, r, CARBON(), 0.05);
                    l.rrect((corte - 7.0).max(x + 3.0), y + 13.0, 3.0, 18.0, 1.5, if *mudo { TENUE() } else { ACENTO_TXT() }, 0.95);
                }
                if let Some(Some(v)) = self.iconos.get(ruta) {
                    l.imagen(v, lado as usize, x + 8.0, y + 8.0);
                } else {
                    l.rrect(x + 8.0, y + 8.0, 28.0, 28.0, 8.0, CARBON(), 0.10);
                    l.icono(icono_de(micro, false), x + 12.0, y + 12.0, SEC());
                }
                l.texto_corto(x + 46.0, y + 12.0, nombre, F_SEMI13, TEXTO(), 150.0);
                l.texto(x + w - 14.0, y + 13.0, &cifra(*vol, *mudo), F_REG12, if *mudo { MUDO() } else { SEC() }, true);
                silencio(l, i, *mudo, micro);
            }
            l.filo(0.0, 0.0, ANCHO, al, RADIO);
            l.finalizar(RADIO);
            l.recortar(None);
        }
        self.bajo = (0..=n).map(|i| self.l.copiar(20.0, pie(i), 264.0, 3.0)).collect();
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
        for i in 0..self.picos.len().min(self.bajo.len()) {
            let ((x, _, w, ..), y) = (barra(i), pie(i));
            self.l.pegar(&self.bajo[i], 20.0, y, 264.0, 3.0);
            let Some((v, false)) = self.audio.estado(i) else { continue };
            let (ini, fin) = (x + 46.0, x + w * v as f64 - 12.0);
            if fin > ini {
                self.l.franja(ini, ini + (fin - ini) * self.picos[i] as f64, y, if i == 0 { 3.0 } else { 2.5 }, if i == 0 { FRANJA() } else { ACENTO() });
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
            let nombre = if i == 0 { t(if self.vista() == MICRO { "Micrófono" } else { "Volumen general" }) } else { t(&self.audio.canales[i - 1].nombre) };
            let (x, y, w, h, _) = barra(i);
            v.push(Item { id: id_de(Control::Nivel(i)), nombre: nombre.to_string(), tipo: Tipo::Nivel((vol as f64 * 100.0).round()), lugar: sitio(x, y, w, h), foco: self.foco == Some(Control::Nivel(i)) });
            v.push(Item { id: id_de(Control::Mudo(i)), nombre: format!("{}: {nombre}", t("Silenciar")), tipo: Tipo::Interruptor(mudo), lugar: sitio(SILENCIO.0, y, SILENCIO.1, h), foco: false });
        }
        v.push(Item { id: id_de(Control::Dispositivos), nombre: t("Dispositivos de sonido").to_string(), tipo: Tipo::Boton, lugar: sitio(228.0, 12.0, 116.0, 32.0), foco: self.foco == Some(Control::Dispositivos) });
        for (k, nombre) in [(SALIDA, "Sonido"), (MICRO, "Micrófono")] {
            v.push(Item { id: id_de(Control::Vista(k)), nombre: t(nombre).to_string(), tipo: Tipo::Pagina(self.vista() == k), lugar: sitio(VISTAS[k as usize].0, 12.0, VISTAS[k as usize].1, 32.0), foco: self.foco == Some(Control::Vista(k)) });
        }
        (t("Mezclador de sonido").to_string(), v)
    }

    /// Lo que pide un lector de pantalla.
    pub unsafe fn hacer(&mut self, id: i32, o: Orden) -> Pide {
        let Some(c) = (0..=self.filas()).flat_map(|i| [Control::Nivel(i), Control::Mudo(i)]).chain([Control::Dispositivos, Control::Vista(SALIDA), Control::Vista(MICRO)]).find(|c| id_de(*c) == id) else { return Pide::Nada };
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
            Control::Vista(v) => self.mostrar_vista(v),
            Control::Mudo(i) | Control::Nivel(i) => {
                if let Some((_, m)) = self.audio.estado(i) {
                    self.audio.poner_mudo(i, !m);
                }
            }
        }
        Pide::Nada
    }

    /// Siguiente control del teclado, en circulo: volumenes, Dispositivos y pestanas.
    fn siguiente(&self, atras: bool) -> Control {
        let orden: Vec<Control> = (0..=self.filas()).map(Control::Nivel).chain([Control::Dispositivos, Control::Vista(SALIDA), Control::Vista(MICRO)]).collect();
        let foco = self.foco.map(|f| if let Control::Mudo(i) = f { Control::Nivel(i) } else { f });
        let Some(k) = foco.and_then(|f| orden.iter().position(|c| *c == f)) else { return orden[0] };
        orden[(k + if atras { orden.len() - 1 } else { 1 }) % orden.len()]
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
                    Some(i) => self.audio.poner_volumen(i, valor_en(x)),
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
                        self.audio.poner_volumen(i, valor_en(x));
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
                    self.mover(i, rueda(giro));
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
        Control::Vista(v) => 100_000 + v as i32,
        Control::Nivel(i) => i as i32 * 2 + 2,
        Control::Mudo(i) => i as i32 * 2 + 3,
    }
}

/// Lo que hay que redibujar cuando el raton entra o sale de un control, con un poco de aire.
fn trozo(c: Control) -> (f64, f64, f64, f64) {
    let (x, y, w, h) = match c {
        Control::Dispositivos => (228.0, 12.0, 116.0, 34.0),
        Control::Vista(v) => (VISTAS[v as usize].0, 12.0, VISTAS[v as usize].1, 34.0),
        Control::Nivel(i) => (barra(i).0, barra(i).1, barra(i).2, barra(i).3),
        Control::Mudo(i) => (SILENCIO.0, barra(i).1, SILENCIO.1, barra(i).3),
    };
    (x - 4.0, y - 4.0, w + 8.0, h + 8.0)
}

fn icono_de(micro: bool, mudo: bool) -> u8 {
    match (micro, mudo) {
        (true, true) => I_MICRO_MUDO,
        (true, _) => I_MICRO,
        (_, true) => I_SILENCIO,
        _ => I_VOLUMEN,
    }
}

fn alto(n: usize) -> f64 {
    CABEZA + n.max(1) as f64 * FILA + PIE
}

/// Altura de la franja de actividad de la fila `i`.
fn pie(i: usize) -> f64 {
    let (_, y, _, h, _) = barra(i);
    y + h - if i == 0 { 9.0 } else { 6.0 }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cada_control_esta_donde_se_dibuja() {
        assert_eq!(control_en(282.0, 28.0, 5), Some(Control::Dispositivos));
        assert_eq!((control_en(40.0, 28.0, 5), control_en(190.0, 28.0, 5)), (Some(Control::Vista(SALIDA)), Some(Control::Vista(MICRO))));
        assert_eq!(control_en(320.0, 130.0, 5), Some(Control::Mudo(0)));
        assert_eq!(control_en(200.0, 128.0, 5), Some(Control::Nivel(0)));
        for i in 1..=5 {
            let (x, y, w, h, _) = barra(i);
            assert_eq!((control_en(x, y, 5), control_en(x + w - 1.0, y + h - 1.0, 5)), (Some(Control::Nivel(i)), Some(Control::Nivel(i))));
            assert_eq!(control_en(326.0, y + 10.0, 5), Some(Control::Mudo(i)));
        }
        assert_eq!(control_en(200.0, barra(3).1 + 9.0, 2), None, "filas que no existen no responden");
        assert_eq!(control_en(200.0, 180.0, 5), None);
    }

    #[test]
    fn retocar_un_boton_da_lo_mismo_que_dibujar_todo() {
        let _turno = crate::tema::TURNO.lock().unwrap_or_else(|e| e.into_inner());
        let a = RECT { left: 0, top: 48, right: 1920, bottom: 1080 };
        for (escala, vista) in [(1.0, SALIDA), (1.25, SALIDA), (1.0, MICRO)] {
            unsafe {
                let Some(mut m) = Mezclador::oculto(&w("STATIC"), null_mut(), escala, &a, 1700, false, vista) else { return };
                let n = m.filas();
                let controles = (0..=n).flat_map(|i| [Control::Nivel(i), Control::Mudo(i)]).chain([Control::Dispositivos, Control::Vista(SALIDA), Control::Vista(MICRO)]);
                m.picos = vec![0.6; n + 1];
                let todo = |m: &mut Mezclador| (m.l.copiar(0.0, 0.0, ANCHO, alto(n)), m.bajo.clone());
                for c in controles.map(Some).chain([None]) {
                    m.resaltado = c;
                    m.dibujar();
                    let retocado = todo(&mut m);
                    m.clave.clear();
                    m.dibujar();
                    assert!(retocado == todo(&mut m), "{c:?} a escala {escala}, vista {vista}");
                }
            }
        }
    }

    /// `cargo test --release --bin ascua cronometro_mezclador -- --ignored --nocapture`
    #[test]
    #[ignore = "mide tiempos"]
    fn cronometro_mezclador() {
        unsafe {
            let a = RECT { left: 0, top: 48, right: 1920, bottom: 1080 };
            let mut m = Mezclador::oculto(&w("STATIC"), null_mut(), 1.0, &a, 1700, false, SALIDA).expect("mezclador");
            for entero in [true, false] {
                let t = std::time::Instant::now();
                for i in 0..40 {
                    m.resaltado = Some(if i % 2 == 0 { Control::Nivel(0) } else { Control::Mudo(0) });
                    if entero {
                        m.clave.clear();
                    }
                    m.dibujar();
                }
                println!("paso {} filas, entero {entero}: {:?}", m.filas(), t.elapsed() / 40);
            }
        }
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
            let mut m = Mezclador::nuevo(&clase, null_mut(), 1.0, &a, 1700, false, SALIDA).expect("mezclador");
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
            let mut audio = Audio::abrir(SALIDA).expect("sonido");
            audio.de_muestra(salida, nombres);
            let cristal = Some(Cristal::reducir(&crate::idioma::detras(an, al, 1536, 66), an as usize, al as usize));
            let l = Lienzo::nuevo(an, al, 1.0).unwrap();
            let mut m = Mezclador { hwnd: null_mut(), cierre_ms: 0, rebote: false, l, audio, iconos: HashMap::new(), resaltado: None, foco: None, arrastre: None, raton: 0.0, clave: String::new(), res_visto: None, picos: vec![0.6, 0.7, 0.5, 0.2, 0.0], bajo: Vec::new(), cristal, base: (Vec::new(), (0, 0)), foto_alto: al, esc: 1.0, lugar: (0, 0, false), tope: 8 };
            unsafe { m.dibujar() };
            let px = m.l.copiar(0.0, 0.0, an as f64, al as f64);
            assert_eq!(px.len(), (an * al) as usize);
            let b: Vec<u8> = [an as u32, al as u32].iter().chain(&px).flat_map(|v| v.to_le_bytes()).collect();
            std::fs::write(format!("{ruta}/mezclador-{nombre}.bin"), b).unwrap();
        }
    }

    #[test]
    fn el_raton_da_volumenes_de_cero_a_cien() {
        assert_eq!((valor_en(-50.0), valor_en(900.0), valor_en(152.0), valor_en(16.0), valor_en(288.0)), (0.0, 1.0, 0.5, 0.0, 1.0));
    }

    #[test]
    fn el_rebote_se_consuma_una_sola_vez() {
        let a = RECT { left: 0, top: 48, right: 1920, bottom: 1080 };
        unsafe {
            let Some(mut m) = Mezclador::oculto(&w("STATIC"), null_mut(), 1.0, &a, 1700, false, SALIDA) else { return };
            assert!(!m.rebote);
            m.rebote = true;
            m.preparar_reapertura(&a, 1700, false, SALIDA);
            assert!(!m.rebote, "preparar_reapertura debe limpiar rebote");
            assert!(m.foto_alto <= (alto(m.tope) * 1.0).round() as i32);
        }
    }
}
