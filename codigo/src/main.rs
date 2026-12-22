//! Ascua: gestor propio de personalizacion de Windows. Hoy aloja un modulo, Mirador (el panel de monitoreo);
//! el nucleo se encarga de las ventanas, la bandeja, la configuracion, el congelado cuando no se ve y la
//! prioridad baja, para que un modulo nuevo (barra de tareas, etc.) herede el ahorro de recursos sin
//! reescribirlo. Sin dependencias de terceros.
//! Uso: ascua.exe          arranca Ascua
//!      ascua.exe --salir  cierra la instancia en marcha
#![windows_subsystem = "windows"]

mod accesible;
mod arranque;
mod avisos;
mod bandeja;
mod config;
mod cristal;
mod cubierta;
mod datos;
mod filo;
mod gestion;
mod guardia;
mod lienzo;
mod lugar;
mod barra;
mod amd;
mod audio;
mod com;
mod disco;
mod hwinfo;
mod islas;
mod mezclador;
mod ocultar;
mod placa;
mod procesos;
mod programa;
mod recorte;
mod tema;
mod uia;
mod volumen;
mod ui;
mod win;
mod idioma;
mod equipo;
// El instalador es otro ejecutable (bin/instalar.rs); aqui solo se prueban sus piezas.
#[cfg(test)]
#[allow(dead_code)]
mod asistente;
#[cfg(test)]
#[allow(dead_code)]
mod instalacion;

use config::Config;
use gestion::{Accion, Dir, Ventana};
use std::ffi::c_void;
use std::ptr::null_mut;
use win::*;

const CLASE: &str = "AscuaVentana";
const CLASE_GUI: &str = "AscuaInterfaz";
const CLASE_BORDE: &str = "AscuaBorde";
const ID_GESTION: usize = 1;
const ID_SALIR: usize = 2;
const ID_PLACA: usize = 3;
const ID_MEZCLADOR: usize = 4;
const ID_DISPOSITIVOS: usize = 5;
/// Y los dos siguientes: uno por perfil.
const ID_PERFIL: usize = 10;
const NOVEDADES: &str = "https://github.com/SebastianISZ/ascua/releases/latest";
/// Cada cuanto se miran la temperatura y los discos para los avisos.
const AVISO_CALOR_MS: u64 = 10_000;
const AVISO_DISCO_MS: u64 = 60_000;
/// Sin arrastrarlo en este tiempo, el Mirador vuelve a su sitio.
const MOVER_MS: u64 = 60_000;
const TIC_NORMAL: u32 = 1000;
const TIC_CONGELADO: u32 = 2000;
const MSG_GESTION: u32 = WM_APP + 2;
const MSG_ISLAS: u32 = WM_APP + 3;
/// Tras abrir o cerrar un programa la barra se anima: se relee unas cuantas veces seguidas y se para.
const RELOJ_ISLAS: usize = 2;
const RAFAGA_MS: u32 = 250;
const RAFAGA: u8 = 3;
/// Barra oculta: espera en el borde, vigia mientras asoma y cuadros de la animacion.
const RELOJ_BORDE: usize = 3;
const RELOJ_VIGIA: usize = 4;
const RELOJ_CORTINA: usize = 5;
/// Los avisos de volumen llegan a rafagas: el icono se redibuja una vez cuando pasan.
const RELOJ_SONIDO: usize = 6;
const SONIDO_MS: u32 = 60;

struct Estado {
    lector: datos::Lector,
    pintor: ui::Pintor,
    hwnd: HWND,
    pos: POINT,
    rect: RECT,
    cpu_nombre: String,
    cfg: Config,
    icono: HANDLE,
    icono_g: HANDLE,
    cons_ms: u64,
    cons_cpu: u64,
    cons_hist: Vec<f32>,
    cons_raw: Vec<f32>,
    cons_salto: bool,
    consumo: gestion::Consumo,
    msg_barra: u32,
    en_bandeja: bool,
    icono_sonido: HANDLE,
    sonido_en_bandeja: bool,
    /// Lo que muestra ahora el icono del mezclador: barras y texto.
    sonido: Option<(bandeja::Nivel, String)>,
    volumen: Option<volumen::Vigia>,
    /// Zona del icono mientras se escucha la rueda del raton sobre el.
    rueda: Option<RECT>,
    mezclador: Option<mezclador::Mezclador>,
    congelado: bool,
    esc: f64,
    hinst: HANDLE,
    clase_gui: Vec<u16>,
    flyout: Option<Ventana>,
    gestion: Option<Ventana>,
    islas: Option<islas::Islas>,
    filo: Option<filo::Filo>,
    oculta: Option<ocultar::Ocultar>,
    guardia: guardia::Guardia,
    msg_shell: u32,
    rafaga: u8,
    historia: ui::Historia,
    /// Cuantos discos y si hay bateria: de ello depende el alto del panel.
    discos: usize,
    bateria: bool,
    moviendo: Option<Mover>,
    confirmar: Option<u8>,
    calor: [avisos::Calor; 2],
    calor_ms: u64,
    disco_ms: u64,
    atajos: bool,
    ocupados: u8,
}

/// El Mirador se esta moviendo.
struct Mover {
    desde: u64,
    /// Punto del panel por el que lo tiene cogido el raton.
    agarre: Option<(i32, i32)>,
}

static mut ESTADO: Option<Estado> = None;

unsafe fn estado() -> Option<&'static mut Estado> {
    (*std::ptr::addr_of_mut!(ESTADO)).as_mut()
}

/// Ascua cede el procesador a todo lo demas, salvo si algo suyo debe responder al instante (`atento`): la barra oculta, que
/// tiene que salir al llegar al borde aunque un juego ocupe la maquina, o el mezclador abierto. Gasta lo mismo; solo no espera.
unsafe fn prioridad(atento: bool) {
    static AHORA: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(2);
    if AHORA.swap(atento as u8, std::sync::atomic::Ordering::Relaxed) == atento as u8 {
        return;
    }
    let yo = GetCurrentProcess();
    SetPriorityClass(yo, if atento { NORMAL_PRIORITY_CLASS } else { IDLE_PRIORITY_CLASS });
    let st = PROCESS_POWER_THROTTLING_STATE { Version: 1, ControlMask: 1, StateMask: !atento as u32 };
    SetProcessInformation(yo, PROCESS_POWER_THROTTLING, &st as *const _ as *const c_void, std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32);
}

/// Lo que muestra el panel con estos ajustes, la escala a la que cabe en su pantalla y donde queda.
unsafe fn medidas(cfg: &Config, discos: usize, bateria: bool, esc: f64) -> (ui::Forma, f64, POINT) {
    let forma = ui::Forma { sec: cfg.secciones(), discos, graficas: cfg.graficas, bateria: cfg.bateria && bateria };
    let m = lugar::pantalla(cfg.punto);
    let esc = lugar::escala(esc * config::TAMANOS[cfg.tamano as usize % config::TAMANOS.len()], forma.alto(), &m);
    let px = |v: i32| (v as f64 * esc).round() as i32;
    let (x, y) = lugar::colocar(&m, px(ui::ANCHO), px(forma.alto()), esc, cfg.esquina, cfg.punto);
    (forma, esc, POINT { x, y })
}

/// Lleva el panel a la forma, el tamano y el sitio que tocan. true si hubo que crear otro lienzo (aun sin dibujar).
unsafe fn ajustar_panel(e: &mut Estado) -> bool {
    let (forma, esc, pos) = medidas(&e.cfg, e.discos, e.bateria, e.esc);
    let otro = e.pintor.forma != forma || e.pintor.s != esc;
    if otro {
        e.pintor = ui::Pintor::nuevo(esc, forma);
    }
    if e.moviendo.is_none() {
        e.pos = pos;
        SetWindowPos(e.hwnd, null_mut(), pos.x, pos.y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
    }
    e.rect = RECT { left: e.pos.x, top: e.pos.y, right: e.pos.x + e.pintor.ancho, bottom: e.pos.y + e.pintor.alto };
    otro
}

/// Deja el Mirador en manos del raton: encima de todo, con borde naranja y sin pausas.
unsafe fn empezar_mover(e: &mut Estado) {
    e.moviendo = Some(Mover { desde: GetTickCount64(), agarre: None });
    if e.congelado {
        e.congelado = false;
        e.lector.cebar(e.cfg.secciones());
        SetTimer(e.hwnd, 1, TIC_NORMAL, null_mut());
    }
    SetWindowLongW(e.hwnd, GWL_EXSTYLE, GetWindowLongW(e.hwnd, GWL_EXSTYLE) & !(WS_EX_TRANSPARENT as i32));
    SetWindowPos(e.hwnd, -1isize as HWND, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    dibujar_panel(e);
}

/// Lo deja donde se solto (`aqui`) o lo devuelve a su sitio, otra vez al fondo y sin recibir clics.
unsafe fn acabar_mover(e: &mut Estado, aqui: bool) {
    if e.moviendo.take().is_none() {
        return;
    }
    ReleaseCapture();
    if aqui {
        let (an, al) = (e.pintor.ancho, e.pintor.alto);
        let centro = (e.pos.x + an / 2, e.pos.y + al / 2);
        let m = lugar::pantalla(Some(centro));
        let p = lugar::imantar((e.pos.x, e.pos.y), &m, an, al, e.pintor.s);
        // Soltado en una esquina, se queda con ella aunque cambien el tamano o las secciones; el punto dice en que pantalla.
        let esquina = (0..config::LIBRE).find(|i| lugar::colocar(&m, an, al, e.pintor.s, *i, None) == p);
        e.cfg.esquina = esquina.unwrap_or(config::LIBRE);
        e.cfg.punto = Some(if esquina.is_some() { centro } else { p });
        config::guardar(&e.cfg);
    }
    SetWindowLongW(e.hwnd, GWL_EXSTYLE, GetWindowLongW(e.hwnd, GWL_EXSTYLE) | WS_EX_TRANSPARENT as i32);
    SetWindowPos(e.hwnd, 1 as HWND, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    colocar_panel(e);
    refrescar_gui(e);
}

unsafe fn presentar(e: &mut Estado) {
    let mut tam = SIZE { cx: e.pintor.ancho, cy: e.pintor.alto };
    let mut origen = POINT { x: 0, y: 0 };
    let mut pos = e.pos;
    let mut mezcla = BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA };
    UpdateLayeredWindow(e.hwnd, null_mut(), &mut pos, &mut tam, e.pintor.dc(), &mut origen, 0, &mut mezcla, ULW_ALPHA);
}

/// Hora (sin segundos) y fecha corta con el formato elegido en Windows: las mismas que muestra la barra de tareas.
unsafe fn hora_y_fecha(t: &SYSTEMTIME) -> (String, String) {
    let texto = |b: &[u16], n: i32| String::from_utf16_lossy(&b[..(n.max(1) - 1) as usize]);
    let mut h = [0u16; 80];
    let mut f = [0u16; 80];
    let n = GetTimeFormatEx(std::ptr::null(), 0x2, t, std::ptr::null(), h.as_mut_ptr(), 80); // TIME_NOSECONDS
    let m = GetDateFormatEx(std::ptr::null(), 0x1, t, std::ptr::null(), f.as_mut_ptr(), 80, std::ptr::null()); // DATE_SHORTDATE
    let hora = if n > 1 { texto(&h, n) } else { format!("{:02}:{:02}", t.wHour, t.wMinute) };
    let fecha = if m > 1 { texto(&f, m) } else { format!("{:02}/{:02}/{}", t.wDay, t.wMonth, t.wYear) };
    (hora, fecha)
}

/// Crea o quita la barra en islas segun el modo elegido. Al quitarla, la barra de Windows recupera su forma.
unsafe fn ajustar_islas(e: &mut Estado) {
    let quiere = barra::en_bloques(e.cfg.barra);
    if quiere && e.islas.is_none() {
        e.islas = Some(islas::Islas::nueva(e.hwnd, MSG_ISLAS));
        RegisterShellHookWindow(e.hwnd);
    } else if !quiere && e.islas.is_some() {
        DeregisterShellHookWindow(e.hwnd);
        KillTimer(e.hwnd, RELOJ_ISLAS);
        e.islas = None;
    }
    if e.cfg.ocultar && e.oculta.is_none() {
        e.oculta = ocultar::Ocultar::nueva(&w(CLASE_BORDE), e.hinst, Some(ventana_activa));
        if e.oculta.is_some() {
            SetTimer(e.hwnd, RELOJ_VIGIA, ocultar::VIGIA_MS, null_mut()); // asomada: se guarda sola si no se usa
        }
    } else if !e.cfg.ocultar && e.oculta.is_some() {
        for r in RELOJ_BORDE..=RELOJ_CORTINA {
            KillTimer(e.hwnd, r);
        }
        e.oculta = None;
        recorte::restaurar(); // y colocar_barra vuelve a poner las islas si tocan
    }
    if barra::recortada(e.cfg.barra) != e.filo.is_some() {
        e.filo = if e.filo.is_none() { Some(filo::Filo::nuevo(&w(CLASE_BORDE), e.hinst)) } else { None };
    }
    let tocada = barra::recortada(e.cfg.barra) || e.cfg.traslucida > 0 || e.oculta.is_some();
    e.guardia.ajustar(tocada);
    if !barra::recortada(e.cfg.barra) && e.oculta.is_none() {
        recorte::restaurar();
    }
}

/// true si el desplegable o el mezclador estan abiertos: la barra de la que cuelgan no se guarda.
unsafe fn colgando(e: &Estado) -> bool {
    e.flyout.as_ref().map_or(false, |v| IsWindowVisible(v.hwnd) != 0) || e.mezclador.as_ref().map_or(false, |m| m.visible())
}

/// Hace asomar la barra oculta y empieza a vigilar cuando se puede volver a guardar.
unsafe fn asomar(e: &mut Estado) {
    let Some(o) = e.oculta.as_mut().filter(|o| !o.asomada) else { return };
    o.asomar();
    if let Some(i) = e.islas.as_ref() {
        i.pedir();
    }
    if let Some((h, _)) = recorte::barra() {
        // Windows la manda detras si creyo que habia una aplicacion a pantalla completa.
        SetWindowPos(h, -1isize as HWND, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
    SetTimer(e.hwnd, RELOJ_VIGIA, ocultar::VIGIA_MS, null_mut());
    // El primer cuadro sale ya, sin esperar al reloj de la animacion.
    if !mover_cortina(e) {
        SetTimer(e.hwnd, RELOJ_CORTINA, ocultar::CUADRO_MS, null_mut());
    }
}

/// Un cuadro de la animacion de la barra (o todos de golpe, con las animaciones de Windows apagadas). true si termino.
unsafe fn mover_cortina(e: &mut Estado) -> bool {
    let Some(o) = e.oculta.as_mut() else { return true };
    let mut fin = o.avanzar();
    if !fin && !mezclador::animaciones() {
        while !fin {
            fin = o.avanzar();
        }
    }
    colocar_barra(e);
    fin
}

/// Windows avisa de que cambio la ventana activa: Inicio y los paneles de la barra la hacen asomar.
unsafe extern "system" fn ventana_activa(_: HANDLE, _: u32, h: HWND, _: i32, _: i32, _: u32, _: u32) {
    if let Some(e) = estado().filter(|e| e.oculta.is_some()) {
        if ocultar::abre_la_barra(h) {
            asomar(e);
        }
        colocar_barra(e); // al entrar o salir de pantalla completa no se espera al tic
    }
}

/// Ajusta forma, visibilidad y espacio de la barra a como este ahora.
unsafe fn colocar_barra(e: &mut Estado) {
    if !barra::recortada(e.cfg.barra) && e.oculta.is_none() {
        return;
    }
    let tapada = cubierta::pantalla_completa();
    let Some((h, r)) = recorte::barra() else {
        if let Some(f) = e.filo.as_mut() {
            f.ocultar();
        }
        return recorte::restaurar();
    };
    if let Some(o) = e.oculta.as_mut() {
        o.colocar_zona(&r, tapada);
    }
    if let Some(f) = e.filo.as_mut().filter(|_| tapada) {
        f.ocultar();
    }
    if tapada {
        return; // con un juego a pantalla completa la barra no se ve: no se trabaja
    }
    let (asoma, guardada) = e.oculta.as_ref().map_or((1.0, false), |o| (o.asoma(), o.oculta()));
    let modo = e.cfg.barra;
    let bloques = match e.islas.as_mut() {
        Some(i) => i.bloques(h, &r, e.esc, modo, guardada),
        None if modo == barra::FLOTANTE => islas::entera(&r, e.esc),
        None => Vec::new(),
    };
    recorte::aplicar(h, &r, modo, &bloques, e.esc, asoma);
    if let Some(f) = e.filo.as_mut() {
        // Mientras la barra se desliza no hay bordes: dura una decima de segundo.
        if asoma < 1.0 { f.ocultar() } else { f.poner(h, &r, filo::Trazo { caja: recorte::caja(modo, r.bottom - r.top, e.esc, recorte::arriba(&r)), bloques, grosor: recorte::grosor(e.esc), opacidad: barra::OPACIDAD[e.cfg.traslucida as usize % 4], oscura: tema::barra_oscura() }) }
    }
    if e.oculta.is_some() {
        recorte::ceder(&r, true);
    }
}

/// Mide y dibuja el panel; presenta solo si algo visible cambio.
unsafe fn dibujar_panel(e: &mut Estado) {
    let m = e.lector.muestrear(e.cfg.secciones());
    let discos = if e.cfg.v[config::DISCO] { m.discos.len().max(1) } else { e.discos };
    if (discos, m.bateria.is_some()) != (e.discos, e.bateria) {
        (e.discos, e.bateria) = (discos, m.bateria.is_some()); // se conecto o se quito un disco
        ajustar_panel(e);
    }
    if e.cfg.graficas {
        e.historia.anotar(&m);
    }
    let mut t = SYSTEMTIME::default();
    GetLocalTime(&mut t);
    let ms = GetTickCount64();
    let (hora, fecha) = hora_y_fecha(&t);
    let activo = idioma::t("activo {d} d {h} h").replace("{d}", &(ms / 86_400_000).to_string()).replace("{h}", &((ms / 3_600_000) % 24).to_string());
    let vista = ui::Vista { hora: &hora, fecha: &fecha, activo: &activo, cpu_nombre: &e.cpu_nombre, historia: e.cfg.graficas.then_some(&e.historia), moviendo: e.moviendo.is_some() };
    if e.pintor.render(&m, &vista) {
        presentar(e);
    }
}

/// Mide lo que gasta Ascua: RAM privada y CPU (porcentaje de toda la maquina desde la medicion anterior).
unsafe fn medir_consumo(e: &mut Estado) {
    let yo = GetCurrentProcess();
    let mut mem = PROCESS_MEMORY_COUNTERS_EX::default();
    mem.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
    let mut c = FILETIME::default();
    let (mut s, mut n, mut u) = (c, c, c);
    let mut ram = "sin dato".to_string();
    if K32GetProcessMemoryInfo(yo, &mut mem, mem.cb) != 0 {
        ram = idioma::cifra(format!("{:.1} MB", mem.PrivateUsage as f64 / 1_048_576.0));
    }
    let ahora = GetTickCount64();
    let mut cpu = "-- %".to_string();
    if GetProcessTimes(yo, &mut c, &mut s, &mut n, &mut u) != 0 {
        let total = n.valor() + u.valor(); // unidades de 100 ns
        if e.cons_ms != 0 && ahora > e.cons_ms {
            let nucleos = std::thread::available_parallelism().map_or(1, |v| v.get()) as f64;
            let usado_ms = total.saturating_sub(e.cons_cpu) as f64 / 10_000.0;
            let pct = usado_ms / ((ahora - e.cons_ms) as f64 * nucleos) * 100.0;
            // La primera lectura tras abrir una ventana incluye crearla y dibujarla: se descarta.
            // El resto se promedia sobre las ultimas 3 para no mostrar los escalones del reloj de 15,6 ms.
            if e.cons_salto {
                e.cons_salto = false;
            } else {
                e.cons_raw.push(pct as f32);
                if e.cons_raw.len() > 3 {
                    e.cons_raw.remove(0);
                }
                let prom = e.cons_raw.iter().sum::<f32>() / e.cons_raw.len() as f32;
                cpu = idioma::cifra(format!("{:.2} %", prom));
                e.cons_hist.push(prom);
                if e.cons_hist.len() > 60 {
                    e.cons_hist.remove(0);
                }
            }
        }
        e.cons_cpu = total;
        e.cons_ms = ahora;
    }
    e.consumo = gestion::Consumo { ram, cpu, hist: e.cons_hist.clone() };
}

unsafe fn tick() {
    let Some(e) = estado() else { return };
    // Las ventanas de interfaz solo existen mientras se ven: al ocultarse se destruyen y devuelven su memoria.
    let ahora = GetTickCount64();
    // Con el tema sincronizado, el modo sigue al de Windows: si cambio, se repinta todo.
    if tema::refrescar() {
        e.pintor.invalidar();
        e.sonido_en_bandeja = false; // el altavoz es blanco o negro segun la barra
        if let Some(v) = e.gestion.as_mut() {
            v.clave = None;
        }
        if let Some(v) = e.flyout.as_mut() {
            v.clave = None;
        }
    }
    barra::aplicar(e.cfg.barra);
    barra::opacidad(e.cfg.traslucida);
    ajustar_islas(e);
    if !e.en_bandeja {
        e.en_bandeja = bandeja::anadir(e.hwnd, bandeja::ASCUA, e.icono, "Ascua");
    }
    ajustar_sonido(e);
    let mut liberado = false;
    if e.mezclador.as_ref().map_or(false, |v| !v.visible() && ahora.saturating_sub(v.cierre_ms) > 1000) {
        drop(e.mezclador.take());
        liberado = true;
    }
    prioridad(e.oculta.is_some() || e.mezclador.is_some());
    if e.flyout.as_ref().map_or(false, |v| IsWindowVisible(v.hwnd) == 0 && ahora.saturating_sub(v.cierre_ms) > 1000) {
        drop(e.flyout.take()); // se saca del estado antes de soltarla: al destruirse, Windows vuelve a llamar aqui
        liberado = true;
    }
    if e.gestion.as_ref().map_or(false, |v| IsWindowVisible(v.hwnd) == 0) {
        drop(e.gestion.take());
        liberado = true;
    }
    if liberado {
        SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
    // Con la ventana de gestion visible se mide y se redibuja una vez por tic; oculta, no cuesta nada.
    let gestion_visible = e.gestion.as_ref().map_or(false, |v| IsWindowVisible(v.hwnd) != 0 && IsIconic(v.hwnd) == 0);
    let fly_visible = e.flyout.as_ref().map_or(false, |v| IsWindowVisible(v.hwnd) != 0);
    if gestion_visible || fly_visible {
        medir_consumo(e);
        if gestion_visible {
            pintar_gui(e, true);
        }
        if fly_visible {
            pintar_gui(e, false);
        }
    } else {
        e.cons_ms = 0;
        e.cons_salto = true;
        e.cons_raw.clear();
    }
    revisar_avisos(e, ahora);
    if e.moviendo.as_ref().map_or(false, |m| m.agarre.is_none() && ahora - m.desde > MOVER_MS) {
        acabar_mover(e, false);
    }
    let mirador = e.cfg.v[config::MIRADOR];
    // Con Mirador apagado no hay nada que proteger: se evita recorrer la lista de ventanas.
    let oculto = mirador && e.moviendo.is_none() && ((e.cfg.v[config::CONG_TAPADO] && cubierta::panel_tapado(e.hwnd, e.rect)) || (e.cfg.v[config::CONG_PANT] && cubierta::pantalla_completa()));
    if !mirador || oculto {
        if !e.congelado {
            e.congelado = true;
            e.historia.olvidar();
            // Al congelar se devuelve la memoria al sistema (queda en un par de MB).
            SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
            SetTimer(e.hwnd, 1, TIC_CONGELADO, null_mut());
        }
        colocar_barra(e); // el panel no se ve, pero la barra si
        return;
    }
    if e.congelado {
        e.congelado = false;
        e.lector.cebar(e.cfg.secciones()); // punto de referencia: la lectura real llega en el siguiente tic
        SetTimer(e.hwnd, 1, TIC_NORMAL, null_mut());
        return;
    }
    dibujar_panel(e);
    colocar_barra(e);
    // Mantener la ventana al fondo (por debajo de las demas, sin tomar el foco).
    if e.moviendo.is_some() {
        return;
    }
    SetWindowPos(e.hwnd, 1 as HWND, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
}

/// Ajusta el panel tras un cambio de secciones, tamano, sitio o pantalla, y lo dibuja si se ve.
unsafe fn colocar_panel(e: &mut Estado) {
    ajustar_panel(e);
    e.pintor.invalidar();
    if e.cfg.v[config::MIRADOR] && !e.congelado {
        dibujar_panel(e);
    }
}

/// Mira si hay algo de lo que avisar. Funciona tambien con el Mirador apagado o en pausa.
unsafe fn revisar_avisos(e: &mut Estado, ahora: u64) {
    if e.cfg.aviso_temp && ahora.saturating_sub(e.calor_ms) >= AVISO_CALOR_MS {
        e.calor_ms = ahora;
        let (cpu, gpu) = e.lector.grados();
        for (i, (v, titulo)) in [(cpu, "El procesador está a {n} °C"), (gpu, "La gráfica está a {n} °C")].into_iter().enumerate() {
            if e.calor[i].anotar(ahora, v, e.cfg.temp_max) {
                bandeja::avisar(e.hwnd, e.icono_g, &idioma::t(titulo).replace("{n}", &format!("{v:.0}")), idioma::t("Lleva medio minuto así. Revisa la ventilación o cierra lo que más usa."));
            }
        }
    }
    if e.cfg.aviso_disco && ahora.saturating_sub(e.disco_ms) >= AVISO_DISCO_MS {
        e.disco_ms = ahora;
        let antes = e.cfg.avisados;
        for d in datos::discos() {
            if avisos::disco(&mut e.cfg.avisados, d.letra, d.lleno(), e.cfg.disco_max) {
                bandeja::avisar(e.hwnd, e.icono_g, &idioma::t("Queda poco espacio en {d}:").replace("{d}", &d.letra.to_string()), &idioma::cifra(idioma::t("Está al {n} %. Libera espacio para que Windows siga bien.").replace("{n}", &format!("{:.0}", d.lleno()))));
            }
        }
        if e.cfg.avisados != antes {
            config::guardar(&e.cfg);
        }
    }
}

/// Pone o quita los atajos de teclado y anota los que ya tenia otro programa.
unsafe fn ajustar_atajos(e: &mut Estado) {
    if e.cfg.atajos == e.atajos {
        return;
    }
    (e.atajos, e.ocupados) = (e.cfg.atajos, 0);
    for (i, letra) in gestion::LETRAS.into_iter().enumerate() {
        if !e.atajos {
            UnregisterHotKey(e.hwnd, i as i32 + 1);
        } else if RegisterHotKey(e.hwnd, i as i32 + 1, 0x4007, letra as u32) == 0 {
            e.ocupados |= 1 << i; // 0x4007: Alt + Ctrl + Mayus, sin repetir al mantenerlas
        }
    }
}

/// Aplica todo lo que cambio respecto a `antes` (al usar un perfil cambia mucho a la vez).
unsafe fn renovar(antes: Config) {
    let Some(e) = estado() else { return };
    config::guardar(&e.cfg);
    if (antes.tema, antes.tono) != (e.cfg.tema, e.cfg.tono) {
        tema::elegir(e.cfg.tema);
        tema::releer();
        tema::refrescar();
        e.sonido_en_bandeja &= !e.cfg.mezclador; // el altavoz puede cambiar de color
    }
    if antes.v[config::MIRADOR] != e.cfg.v[config::MIRADOR] {
        mostrar_mirador(e);
    }
    ajustar_sonido(e);
    barra::aplicar(e.cfg.barra);
    barra::opacidad(e.cfg.traslucida);
    ajustar_islas(e);
    colocar_barra(e);
    e.lector.cebar(e.cfg.secciones());
    colocar_panel(e);
    for v in [e.gestion.as_mut(), e.flyout.as_mut()].into_iter().flatten() {
        v.clave = None;
    }
    tick();
    if let Some(e) = estado() {
        refrescar_gui(e);
    }
}

/// Muestra o esconde el panel segun el ajuste.
unsafe fn mostrar_mirador(e: &mut Estado) {
    if e.cfg.v[config::MIRADOR] {
        e.congelado = true; // al reanudar se ceba el lector antes de leer
        ShowWindow(e.hwnd, SW_SHOWNOACTIVATE);
        SetTimer(e.hwnd, 1, TIC_NORMAL, null_mut());
    } else {
        ShowWindow(e.hwnd, SW_HIDE);
    }
}

fn texto_estado(e: &Estado) -> String {
    if !e.cfg.v[config::MIRADOR] {
        "Mirador apagado".to_string()
    } else if e.congelado {
        "En pausa: el panel no se ve".to_string()
    } else {
        let n = e.cfg.secciones().iter().filter(|s| **s).count();
        if n == 1 { "Activo · 1 sección visible".to_string() } else { idioma::t("Activo · {n} secciones visibles").replace("{n}", &n.to_string()) }
    }
}

unsafe fn posicion(h: HWND) -> (i32, i32) {
    let mut r = RECT::default();
    GetWindowRect(h, &mut r);
    (r.left, r.top)
}

/// true si la barra de tareas esta en el borde inferior (o no se encuentra: es lo normal en Windows).
unsafe fn barra_abajo() -> bool {
    recorte::barra().map_or(true, |(_, r)| !recorte::arriba(&r))
}

unsafe fn pintar_gui(e: &mut Estado, gestion: bool) {
    let cfg = e.cfg;
    let txt = texto_estado(e);
    let con = e.consumo.clone();
    let v = if gestion { e.gestion.as_mut() } else { e.flyout.as_mut() };
    if let Some(v) = v {
        let (x, y) = posicion(v.hwnd);
        // Cada pagina consulta solo lo que muestra.
        let ctx = gestion::Contexto {
            pagina: v.pagina,
            abajo: barra_abajo(),
            placa: gestion && v.pagina == gestion::P_RENDIMIENTO && equipo::placa_asus(),
            sensores: gestion && v.pagina == gestion::P_RENDIMIENTO && placa::leer().cpu_temp > 0.0,
            arranque: if gestion && v.pagina == gestion::P_GENERAL { arranque::leer() } else { Default::default() },
            bateria: e.bateria,
            moviendo: e.moviendo.is_some(),
            confirmar: e.confirmar,
            ocupados: e.ocupados,
        };
        v.dibujar(&cfg, &ctx, &txt, &con, x, y);
    }
}

unsafe fn refrescar_gui(e: &mut Estado) {
    for g in [false, true] {
        let visible = if g { e.gestion.as_ref().map_or(false, |v| IsWindowVisible(v.hwnd) != 0 && IsIconic(v.hwnd) == 0) } else { e.flyout.as_ref().map_or(false, |v| IsWindowVisible(v.hwnd) != 0) };
        if visible {
            pintar_gui(e, g);
        }
    }
}

unsafe fn area_trabajo() -> RECT {
    let mut r = RECT { left: 0, top: 0, right: GetSystemMetrics(0), bottom: GetSystemMetrics(1) };
    SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut r as *mut RECT as *mut c_void, 0);
    r
}

/// Area de trabajo sin la franja de la barra: con la barra oculta el area es toda la pantalla, y lo que se abre desde
/// ella no debe quedar debajo.
unsafe fn area_libre(e: &Estado) -> RECT {
    let mut a = area_trabajo();
    if let Some((_, r)) = recorte::barra().filter(|_| e.oculta.is_some()) {
        if recorte::arriba(&r) {
            a.top = a.top.max(r.bottom);
        } else {
            a.bottom = a.bottom.min(r.top);
        }
    }
    a
}

unsafe fn ocultar_flyout(e: &mut Estado) {
    if let Some(v) = e.flyout.as_mut() {
        if IsWindowVisible(v.hwnd) != 0 {
            ShowWindow(v.hwnd, SW_HIDE);
            v.cierre_ms = GetTickCount64();
        }
    }
}

/// Pone o quita el icono del mezclador segun la configuracion.
unsafe fn ajustar_sonido(e: &mut Estado) {
    if e.cfg.mezclador && !e.sonido_en_bandeja {
        if e.volumen.is_none() {
            e.volumen = volumen::Vigia::nueva(e.hwnd);
        }
        e.sonido = None;
        mostrar_volumen(e);
    } else if !e.cfg.mezclador && e.sonido_en_bandeja {
        bandeja::quitar(e.hwnd, bandeja::SONIDO);
        e.sonido_en_bandeja = false;
        drop(e.volumen.take());
    }
}

/// Lleva el volumen de ahora al icono junto al reloj; no hace nada si ya lo muestra.
unsafe fn mostrar_volumen(e: &mut Estado) {
    let (nivel, texto) = match e.volumen.as_ref().and_then(|v| v.estado()) {
        Some((v, mudo)) => {
            let que = if mudo { idioma::t("Sonido silenciado").to_string() } else { idioma::cifra(format!("{}: {:.0} %", idioma::t("Volumen"), v * 100.0)) };
            (bandeja::Nivel::de(v, mudo), que + "\n" + idioma::t("Rueda: subir o bajar\nClic central: silenciar"))
        }
        None => (bandeja::Nivel::Barras(0), idioma::t("Mezclador de sonido").to_string()),
    };
    let nuevo = Some((nivel, texto));
    if !e.cfg.mezclador || (e.sonido_en_bandeja && e.sonido == nuevo) {
        return;
    }
    if !e.sonido_en_bandeja || e.sonido.as_ref().map(|s| s.0) != Some(nivel) {
        let viejo = e.icono_sonido;
        e.icono_sonido = bandeja::crear_icono_sonido(GetSystemMetrics(SM_CXSMICON).clamp(16, 64), tema::barra_oscura(), nivel);
        DestroyIcon(viejo);
    }
    e.sonido = nuevo;
    let texto = e.sonido.as_ref().map_or("", |s| &s.1);
    if e.sonido_en_bandeja {
        bandeja::cambiar(e.hwnd, bandeja::SONIDO, e.icono_sonido, texto);
    } else {
        e.sonido_en_bandeja = bandeja::anadir(e.hwnd, bandeja::SONIDO, e.icono_sonido, texto);
    }
}

/// Abre una carpeta o una pagina de Configuracion.
unsafe fn abrir(que: &str) {
    ShellExecuteW(null_mut(), w("open").as_ptr(), w(que).as_ptr(), std::ptr::null(), std::ptr::null(), 1);
}

/// Abre el mezclador centrado en `x` (sin ella, donde esta el raton); si ya esta abierto, lo cierra.
unsafe fn alternar_mezclador(x: Option<i32>) {
    let Some(e) = estado() else { return };
    if let Some(m) = e.mezclador.as_mut() {
        if m.visible() {
            return m.ocultar();
        }
        if GetTickCount64().saturating_sub(m.cierre_ms) < 300 {
            return; // el clic que lo cerro al perder el foco no debe reabrirlo
        }
    }
    drop(e.mezclador.take());
    // Bajar el volumen suele hacer falta justo cuando un juego ocupa el procesador: abierto, responde con prioridad normal.
    prioridad(true);
    let mut p = POINT::default();
    GetCursorPos(&mut p);
    p.x = x.unwrap_or(p.x);
    let a = area_libre(e);
    // Abierto desde el desplegable, este sigue a la vista: que no salga en el vidrio.
    let fly = e.flyout.as_ref().map_or(null_mut(), |v| v.hwnd);
    let nuevo = |e: &Estado| mezclador::Mezclador::nuevo(&e.clase_gui, e.hinst, e.esc, &a, p.x, barra_abajo());
    e.mezclador = match cristal::sin(&[fly], || nuevo(e)) {
        Some(m) => m,
        None => {
            ocultar_flyout(e);
            nuevo(e)
        }
    };
}

/// Abre el desplegable junto al icono (junto al cursor, dentro del area de trabajo); si ya esta abierto, lo cierra.
unsafe fn alternar_flyout() {
    let Some(e) = estado() else { return };
    let a = area_libre(e);
    if e.flyout.is_none() {
        // Igual que la gestion: en una pantalla baja o con mucha escala se reduce hasta caber entero (con 8 de margen).
        let esc = e.esc.min((a.bottom - a.top) as f64 / (gestion::FLY_ALTO + 16) as f64);
        e.flyout = Ventana::nueva(&e.clase_gui, e.hinst, false, esc);
    }
    let (visible, cierre) = match e.flyout.as_ref() {
        Some(v) => (IsWindowVisible(v.hwnd) != 0, v.cierre_ms),
        None => return,
    };
    if visible {
        ocultar_flyout(e);
        return;
    }
    if GetTickCount64().saturating_sub(cierre) < 300 {
        return; // el clic que cerro el desplegable al perder el foco no debe reabrirlo
    }
    let mut p = POINT::default();
    GetCursorPos(&mut p);
    let Some((ancho, alto, margen)) = e.flyout.as_ref().map(|v| (v.l.ancho, v.l.alto, (8.0 * v.esc) as i32)) else { return };
    let x = (p.x - ancho / 2).clamp(a.left + margen, (a.right - ancho - margen).max(a.left + margen));
    let y = if p.y < (a.top + a.bottom) / 2 { a.top + margen } else { (a.bottom - alto - margen).max(a.top) };
    e.cons_ms = 0;
    medir_consumo(e);
    if let Some(v) = e.flyout.as_mut() {
        v.hover = None;
        SetWindowPos(v.hwnd, -1isize as HWND, x, y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
        v.fotografiar(x, y, &[]);
    }
    pintar_gui(e, false);
    if let Some(v) = e.flyout.as_ref() {
        ShowWindow(v.hwnd, SW_SHOW);
        SetForegroundWindow(v.hwnd);
    }
}

/// Cambio la pantalla: el desplegable y el mezclador se cierran (su icono ya no esta donde estaba) y la ventana de gestion
/// vuelve a quedar entera a la vista.
unsafe fn recolocar_ventanas(e: &mut Estado) {
    ocultar_flyout(e);
    if let Some(m) = e.mezclador.as_mut().filter(|m| m.visible()) {
        m.ocultar();
    }
    let a = area_libre(e);
    let Some((h, ancho, alto)) = e.gestion.as_ref().map(|v| (v.hwnd, v.l.ancho, v.l.alto)).filter(|v| IsIconic(v.0) == 0) else { return };
    let (x, y) = posicion(h);
    let (nx, ny) = (x.min(a.right - ancho).max(a.left), y.min(a.bottom - alto).max(a.top));
    if (nx, ny) != (x, y) {
        SetWindowPos(h, null_mut(), nx, ny, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
    }
    renovar_vidrio(e);
}

/// Vuelve a mirar que hay detras de la ventana de gestion.
unsafe fn renovar_vidrio(e: &mut Estado) {
    let Some(v) = e.gestion.as_mut().filter(|v| IsWindowVisible(v.hwnd) != 0 && IsIconic(v.hwnd) == 0) else { return };
    let (x, y) = posicion(v.hwnd);
    v.fotografiar(x, y, &[]);
    pintar_gui(e, true);
}

unsafe fn abrir_gestion() {
    let Some(e) = estado() else { return };
    if e.gestion.is_none() {
        let a = area_libre(e);
        // Con escala alta (1080p al 150 %) la ventana no cabia en pantalla: se reduce hasta entrar en el area de trabajo.
        let esc = e.esc.min((a.right - a.left) as f64 / gestion::GES_ANCHO as f64).min((a.bottom - a.top) as f64 / gestion::GES_ALTO as f64);
        e.gestion = Ventana::nueva(&e.clase_gui, e.hinst, true, esc);
        if let Some(v) = e.gestion.as_ref() {
            let (ancho, alto) = (v.l.ancho, v.l.alto);
            let x = a.left + ((a.right - a.left - ancho) / 2).max(0);
            let y = a.top + ((a.bottom - a.top - alto) / 2).max(0);
            SetWindowPos(v.hwnd, null_mut(), x, y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }
    e.cons_ms = 0;
    medir_consumo(e);
    let fly = e.flyout.as_ref().map_or(null_mut(), |v| v.hwnd);
    // Mostrar o restaurar una ventana hace que Windows vuelva a llamar aqui: no se hace con ella tomada del estado.
    let Some(h) = e.gestion.as_ref().map(|v| v.hwnd) else { return };
    if IsIconic(h) != 0 {
        ShowWindow(h, SW_RESTORE); // minimizada no tiene posicion: antes de la foto
    }
    if let Some(v) = e.gestion.as_mut() {
        v.hover = None;
        let (x, y) = posicion(h);
        v.fotografiar(x, y, &[fly]);
    }
    pintar_gui(e, true);
    ShowWindow(h, SW_SHOW);
    SetForegroundWindow(h);
    // Despues, no antes: al cerrar el desplegable primero, el foco saltaba un instante a otro programa.
    ocultar_flyout(e);
}

unsafe fn aplicar(a: Accion) {
    if let Some(e) = estado() {
        if a != Accion::Mover {
            acabar_mover(e, false);
        }
        if !matches!(a, Accion::GuardarPerfil(_)) {
            e.confirmar = None;
        }
    }
    match a {
        Accion::Mover => {
            let Some(e) = estado() else { return };
            if e.moviendo.is_some() {
                return acabar_mover(e, false);
            }
            if !e.cfg.v[config::MIRADOR] {
                e.cfg.v[config::MIRADOR] = true;
                config::guardar(&e.cfg);
                mostrar_mirador(e);
            }
            empezar_mover(e);
            refrescar_gui(e);
        }
        Accion::Esquina(_) | Accion::Tamano(_) | Accion::Graficas | Accion::Bateria => {
            let Some(e) = estado() else { return };
            match a {
                Accion::Esquina(i) => e.cfg.esquina = i,
                Accion::Tamano(i) => e.cfg.tamano = i,
                Accion::Graficas => e.cfg.graficas = !e.cfg.graficas,
                _ => e.cfg.bateria = !e.cfg.bateria,
            }
            e.historia.olvidar();
            config::guardar(&e.cfg);
            colocar_panel(e);
            tick();
            if let Some(e) = estado() {
                refrescar_gui(e);
            }
        }
        Accion::UsarPerfil(i) => {
            let Some(e) = estado() else { return };
            let antes = e.cfg;
            if let Some(p) = antes.perfiles[i as usize % config::PERFILES] {
                e.cfg.usar(&p);
                renovar(antes);
            }
        }
        Accion::GuardarPerfil(i) => {
            let Some(e) = estado() else { return };
            let k = i as usize % config::PERFILES;
            // Reemplazar uno guardado pide una segunda pulsacion: no se puede deshacer.
            if e.cfg.perfiles[k].is_some() && e.confirmar != Some(i) {
                e.confirmar = Some(i);
            } else {
                e.confirmar = None;
                e.cfg.perfiles[k] = Some(e.cfg.perfil());
                config::guardar(&e.cfg);
            }
            refrescar_gui(e);
        }
        Accion::AvisoTemp | Accion::AvisoDisco | Accion::TempMax(_) | Accion::DiscoMax(_) => {
            let Some(e) = estado() else { return };
            match a {
                Accion::AvisoTemp => e.cfg.aviso_temp = !e.cfg.aviso_temp,
                Accion::AvisoDisco => e.cfg.aviso_disco = !e.cfg.aviso_disco,
                Accion::TempMax(v) => e.cfg.temp_max = v,
                Accion::DiscoMax(v) => e.cfg.disco_max = v,
                _ => {}
            }
            // Cambiar el ajuste es empezar de nuevo: se mira ya y se puede volver a avisar.
            if matches!(a, Accion::AvisoTemp | Accion::TempMax(_)) {
                (e.calor, e.calor_ms) = (Default::default(), 0);
            } else {
                (e.cfg.avisados, e.disco_ms) = (0, 0);
            }
            config::guardar(&e.cfg);
            refrescar_gui(e);
        }
        Accion::ProbarAviso => {
            if let Some(e) = estado() {
                bandeja::avisar(e.hwnd, e.icono_g, idioma::t("Así te avisará Ascua"), idioma::t("Todo está bien: es solo una prueba."));
            }
        }
        Accion::Atajos => {
            let Some(e) = estado() else { return };
            e.cfg.atajos = !e.cfg.atajos;
            config::guardar(&e.cfg);
            ajustar_atajos(e);
            refrescar_gui(e);
        }
        Accion::Novedades => abrir(NOVEDADES),
        Accion::Alt(i) => {
            let Some(e) = estado() else { return };
            e.cfg.v[i] = !e.cfg.v[i];
            config::guardar(&e.cfg);
            if i == config::MIRADOR {
                mostrar_mirador(e);
            } else if (config::CPU..=config::PROC).contains(&i) {
                colocar_panel(e);
            }
            tick();
            if let Some(e) = estado() {
                refrescar_gui(e);
            }
        }
        Accion::Tema(_) | Accion::Tono(_) => {
            let Some(e) = estado() else { return };
            let antes = (e.cfg.tema, e.cfg.tono);
            match a {
                Accion::Tema(t) => e.cfg.tema = t,
                Accion::Tono(t) => e.cfg.tono = t,
                _ => {}
            }
            if antes == (e.cfg.tema, e.cfg.tono) {
                return;
            }
            config::guardar(&e.cfg);
            tema::elegir(e.cfg.tema);
            tema::releer();
            tema::refrescar();
            e.pintor.invalidar();
            if let Some(v) = e.gestion.as_mut() {
                v.clave = None;
            }
            if let Some(v) = e.flyout.as_mut() {
                v.clave = None;
            }
            tick();
            if let Some(e) = estado() {
                refrescar_gui(e);
            }
        }
        Accion::Idioma(i) => {
            let Some(e) = estado() else { return };
            if e.cfg.idioma == i {
                return;
            }
            e.cfg.idioma = i;
            config::guardar(&e.cfg);
            idioma::elegir(i);
            e.pintor.invalidar();
            mostrar_volumen(e);
            tick();
            if let Some(e) = estado() {
                refrescar_gui(e);
            }
        }
        Accion::Barra(m) => {
            let Some(e) = estado() else { return };
            if e.cfg.barra == m {
                return;
            }
            e.cfg.barra = m;
            config::guardar(&e.cfg);
            barra::aplicar(m);
            ajustar_islas(e);
            colocar_barra(e);
            if let Some(v) = e.gestion.as_mut() {
                v.clave = None;
            }
            refrescar_gui(e);
        }
        Accion::Traslucida(i) => {
            let Some(e) = estado() else { return };
            e.cfg.traslucida = i;
            config::guardar(&e.cfg);
            barra::opacidad(i);
            ajustar_islas(e);
            colocar_barra(e);
            refrescar_gui(e);
        }
        Accion::Ocultar => {
            let Some(e) = estado() else { return };
            e.cfg.ocultar = !e.cfg.ocultar;
            config::guardar(&e.cfg);
            ajustar_islas(e);
            colocar_barra(e);
            refrescar_gui(e);
        }
        Accion::Pagina(p) => {
            let Some(e) = estado() else { return };
            if let Some(v) = e.gestion.as_mut() {
                v.pagina = p;
            }
            pintar_gui(e, true);
        }
        Accion::Mezclador => {
            let Some(e) = estado() else { return };
            e.cfg.mezclador = !e.cfg.mezclador;
            config::guardar(&e.cfg);
            ajustar_sonido(e);
            refrescar_gui(e);
        }
        Accion::AbrirMezclador => alternar_mezclador(None),
        Accion::Dispositivos => abrir("ms-settings:sound"),
        Accion::Sensores => activar_sensores(),
        Accion::Arranque => {
            if arranque::leer() == arranque::Arranque::Bloqueado {
                abrir("ms-settings:startupapps");
            } else {
                arranque::alternar();
            }
            if let Some(e) = estado() {
                refrescar_gui(e);
            }
        }
        Accion::Carpeta => {
            let c = config::carpeta();
            let _ = std::fs::create_dir_all(&c); // aun no existe si nunca se cambio un ajuste
            abrir(&c.to_string_lossy());
        }
        Accion::Gestion => abrir_gestion(),
        Accion::Salir => {
            if let Some(e) = estado() {
                PostMessageW(e.hwnd, WM_CLOSE, 0, 0);
            }
        }
        Accion::Cerrar => {
            if let Some(e) = estado() {
                if let Some(v) = e.gestion.as_ref() {
                    ShowWindow(v.hwnd, SW_HIDE);
                }
            }
        }
        Accion::Minimizar => {
            if let Some(e) = estado() {
                if let Some(v) = e.gestion.as_ref() {
                    ShowWindow(v.hwnd, SW_MINIMIZE);
                }
            }
        }
    }
}

/// Abre el ayudante que lee la placa. Windows pide permiso de administrador; si se niega, no pasa nada.
unsafe fn activar_sensores() {
    let Ok(yo) = std::env::current_exe() else { return };
    let ayudante = yo.with_file_name("ascua-placa.exe");
    let pid = std::process::id().to_string();
    ShellExecuteW(null_mut(), w("runas").as_ptr(), w(&ayudante.to_string_lossy()).as_ptr(), w(&pid).as_ptr(), std::ptr::null(), 0);
}

unsafe fn menu_contextual(sonido: bool) {
    let (hwnd, mezcla) = match estado() {
        Some(e) => (e.hwnd, e.cfg.mezclador),
        None => return,
    };
    let menu = CreatePopupMenu();
    if sonido {
        AppendMenuW(menu, MF_STRING, ID_DISPOSITIVOS, w(idioma::t("Dispositivos de sonido")).as_ptr());
    }
    AppendMenuW(menu, if mezcla { MF_CHECKED } else { MF_STRING }, ID_MEZCLADOR, w(idioma::t("Mezclador de sonido junto al reloj")).as_ptr());
    AppendMenuW(menu, MF_STRING, ID_GESTION, w(idioma::t("Abrir gestión")).as_ptr());
    if equipo::placa_asus() && placa::leer().cpu_temp <= 0.0 {
        AppendMenuW(menu, MF_STRING, ID_PLACA, w(idioma::t("Activar sensores de la placa (pide permiso)")).as_ptr());
    }
    if let Some(c) = estado().map(|e| e.cfg).filter(|c| !sonido && c.perfiles.iter().any(Option::is_some)) {
        AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
        for (i, p) in c.perfiles.iter().enumerate().filter_map(|(i, p)| p.map(|p| (i, p))) {
            let nombre = format!("{}: {}", idioma::t("Usar"), idioma::t(gestion::NOMBRES_PERFIL[i]));
            AppendMenuW(menu, if p == c.perfil() { MF_CHECKED } else { MF_STRING }, ID_PERFIL + i, w(&nombre).as_ptr());
        }
    }
    AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
    AppendMenuW(menu, MF_STRING, ID_SALIR, w(idioma::t("Salir de Ascua")).as_ptr());
    let mut p = POINT::default();
    GetCursorPos(&mut p);
    SetForegroundWindow(hwnd);
    let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, 0, hwnd, std::ptr::null());
    PostMessageW(hwnd, WM_NULL, 0, 0);
    DestroyMenu(menu);
    match cmd as usize {
        ID_GESTION => aplicar(Accion::Gestion),
        ID_SALIR => aplicar(Accion::Salir),
        ID_PLACA => activar_sensores(),
        ID_DISPOSITIVOS => aplicar(Accion::Dispositivos),
        ID_MEZCLADOR => aplicar(Accion::Mezclador),
        i if (ID_PERFIL..ID_PERFIL + config::PERFILES).contains(&i) => aplicar(Accion::UsarPerfil((i - ID_PERFIL) as u8)),
        _ => {}
    }
}

unsafe extern "system" fn proc_ventana(h: HWND, m: u32, wp: usize, lp: isize) -> isize {
    if let Some(e) = estado() {
        if m == e.msg_barra && m != 0 {
            e.sonido_en_bandeja = false;
            e.en_bandeja = bandeja::anadir(h, bandeja::ASCUA, e.icono, "Ascua"); // el Explorador se reinicio: volver a poner el icono
            // La barra es otra ventana, sin forma ni color: se le devuelven ya, sin esperar al tic.
            barra::aplicar(e.cfg.barra);
            barra::opacidad(e.cfg.traslucida);
            if let Some(i) = e.islas.as_ref() {
                i.pedir();
            }
            colocar_barra(e);
            return 0;
        }
        // Aviso de Windows: ventana creada (1) o cerrada (2). Cambiar de ventana no mueve los botones.
        if m == e.msg_shell && m != 0 && e.islas.is_some() {
            if matches!(wp, 1 | 2) && e.oculta.as_ref().map_or(true, |o| !o.oculta()) {
                e.rafaga = RAFAGA;
                SetTimer(h, RELOJ_ISLAS, RAFAGA_MS, null_mut());
            }
            return 0;
        }
    }
    let punto = || {
        let mut p = POINT::default();
        GetCursorPos(&mut p);
        p
    };
    match m {
        WM_SETCURSOR if estado().map_or(false, |e| e.moviendo.is_some()) => {
            SetCursor(LoadCursorW(null_mut(), 32646)); // las cuatro flechas de mover
            1
        }
        WM_LBUTTONDOWN => {
            if let Some(e) = estado() {
                let (p, pos) = (punto(), (e.pos.x, e.pos.y));
                if let Some(v) = e.moviendo.as_mut() {
                    v.agarre = Some((p.x - pos.0, p.y - pos.1));
                    SetCapture(h);
                }
            }
            0
        }
        WM_MOUSEMOVE => {
            if let Some(e) = estado() {
                if let Some((dx, dy)) = e.moviendo.as_ref().and_then(|v| v.agarre) {
                    let p = punto();
                    e.pos = POINT { x: p.x - dx, y: p.y - dy };
                    SetWindowPos(h, null_mut(), e.pos.x, e.pos.y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
                }
            }
            0
        }
        WM_LBUTTONUP => {
            if let Some(e) = estado().filter(|e| e.moviendo.as_ref().map_or(false, |v| v.agarre.is_some())) {
                acabar_mover(e, true);
            }
            0
        }
        // Algo le quito el raton a medio camino: se puede volver a coger.
        WM_CAPTURECHANGED => {
            if let Some(v) = estado().and_then(|e| e.moviendo.as_mut()) {
                (v.agarre, v.desde) = (None, GetTickCount64());
            }
            0
        }
        WM_HOTKEY => {
            match wp {
                1 => aplicar(Accion::Alt(config::MIRADOR)),
                2 => {
                    // Junto a su icono si se ve; si no, en la esquina de la bandeja.
                    let x = bandeja::rect_sonido(h).map_or(GetSystemMetrics(0), |r| (r.left + r.right) / 2);
                    alternar_mezclador(Some(x));
                }
                3 => {
                    let Some(c) = estado().map(|e| e.cfg) else { return 0 };
                    let ahora = c.perfiles.iter().position(|p| *p == Some(c.perfil()));
                    let sig = (1..=config::PERFILES).map(|k| (ahora.unwrap_or(config::PERFILES - 1) + k) % config::PERFILES).find(|i| c.perfiles[*i].is_some());
                    if let Some(i) = sig.filter(|i| Some(*i) != ahora) {
                        aplicar(Accion::UsarPerfil(i as u8));
                    }
                }
                _ => {}
            }
            0
        }
        WM_TIMER if wp == RELOJ_SONIDO => {
            KillTimer(h, RELOJ_SONIDO);
            if let Some(e) = estado() {
                mostrar_volumen(e);
            }
            0
        }
        WM_TIMER if wp == RELOJ_ISLAS => {
            if let Some(e) = estado() {
                e.rafaga = e.rafaga.saturating_sub(1);
                if e.rafaga == 0 {
                    KillTimer(h, RELOJ_ISLAS);
                }
                if let Some(i) = e.islas.as_ref() {
                    i.pedir();
                }
            }
            0
        }
        WM_TIMER if (RELOJ_BORDE..=RELOJ_CORTINA).contains(&wp) => {
            let Some(e) = estado() else { return 0 };
            let franja = recorte::barra().map(|b| b.1);
            let mut parar = true;
            let abierta = colgando(e);
            if let Some(o) = e.oculta.as_mut().filter(|_| wp == RELOJ_BORDE) {
                o.esperando = false; // siempre: si la barra no esta (el Explorador se reinicia), el borde debe volver a avisar
            }
            if let Some(o) = e.oculta.as_mut() {
                match (wp, franja) {
                    (RELOJ_BORDE, Some(r)) => {
                        if o.en_borde(&r) {
                            asomar(e);
                        }
                    }
                    (RELOJ_VIGIA, Some(r)) => {
                        parar = o.guardar(&r, abierta);
                        if parar {
                            SetTimer(h, RELOJ_CORTINA, ocultar::CUADRO_MS, null_mut());
                        }
                    }
                    // Sin barra (el Explorador se reinicia) el vigia sigue: si parara aqui, la barra ya no volveria a guardarse.
                    (RELOJ_VIGIA, None) => parar = false,
                    (RELOJ_CORTINA, _) => parar = mover_cortina(e),
                    _ => {}
                }
            }
            if parar {
                KillTimer(h, wp);
            }
            0
        }
        WM_TIMER => {
            tick();
            0
        }
        MSG_ISLAS => {
            if let Some(e) = estado() {
                colocar_barra(e);
            }
            0
        }
        bandeja::CALLBACK => {
            match (lp as u32) & 0xFFFF {
                WM_LBUTTONUP if wp as u32 == bandeja::SONIDO => alternar_mezclador(None),
                WM_MBUTTONUP if wp as u32 == bandeja::SONIDO => {
                    if let Some(v) = estado().and_then(|e| e.volumen.as_ref()) {
                        v.alternar_mudo();
                    }
                }
                WM_MOUSEMOVE if wp as u32 == bandeja::SONIDO => {
                    if let Some(e) = estado().filter(|e| e.rueda.is_none()) {
                        e.rueda = bandeja::rect_sonido(h);
                        if e.rueda.is_some() {
                            bandeja::oir_rueda(h, true);
                        }
                    }
                }
                WM_LBUTTONUP => alternar_flyout(),
                bandeja::CLIC_AVISO => {
                    abrir_gestion();
                    aplicar(Accion::Pagina(gestion::P_AVISOS));
                }
                WM_RBUTTONUP => menu_contextual(wp as u32 == bandeja::SONIDO),
                _ => {}
            }
            0
        }
        WM_INPUT => {
            if let Some(e) = estado() {
                let mut p = POINT::default();
                GetCursorPos(&mut p);
                if e.rueda.map_or(true, |r| p.x < r.left || p.x >= r.right || p.y < r.top || p.y >= r.bottom) {
                    e.rueda = None;
                    bandeja::oir_rueda(h, false);
                } else if let (Some(v), g) = (e.volumen.as_ref(), bandeja::giro(lp)) {
                    if g != 0.0 {
                        v.mover(g * mezclador::PASO);
                    }
                }
            }
            DefWindowProcW(h, m, wp, lp) // Windows libera aqui los datos de la entrada
        }
        volumen::CAMBIO => {
            if let Some(v) = estado().filter(|_| wp == 1).and_then(|e| e.volumen.as_mut()) {
                v.conectar(); // otra salida de sonido, por ejemplo unos auriculares
            }
            SetTimer(h, RELOJ_SONIDO, SONIDO_MS, null_mut());
            0
        }
        MSG_GESTION => {
            abrir_gestion();
            0
        }
        WM_DISPLAYCHANGE => {
            // Cambio de resolucion o de monitores (tambien lo provoca un juego al cambiar la resolucion): recolocar el panel.
            if let Some(e) = estado() {
                acabar_mover(e, false);
                colocar_panel(e);
                recolocar_ventanas(e);
            }
            0
        }
        WM_CLOSE => {
            barra::restaurar();
            if let Some(e) = estado() {
                e.islas = None;
                e.filo = None;
                e.oculta = None;
            }
            recorte::restaurar();
            KillTimer(h, 1);
            DestroyWindow(h);
            0
        }
        WM_DESTROY => {
            bandeja::quitar(h, bandeja::ASCUA);
            bandeja::quitar(h, bandeja::SONIDO);
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}

/// Borde sensible de la pantalla: con la barra oculta, llegar a el con el raton la hace asomar.
unsafe extern "system" fn proc_borde(h: HWND, m: u32, wp: usize, lp: isize) -> isize {
    match m {
        0x21 => 3, // WM_MOUSEACTIVATE, MA_NOACTIVATE: no le quita el foco a nadie
        WM_MOUSEMOVE => {
            // Una sola espera aunque el raton siga moviendose por el borde: cada SetTimer la empezaria de nuevo.
            if let Some(e) = estado() {
                if e.oculta.as_mut().map_or(false, |o| !std::mem::replace(&mut o.esperando, true)) {
                    SetTimer(e.hwnd, RELOJ_BORDE, ocultar::ESPERA_MS, null_mut());
                }
            }
            0
        }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}

/// Controles de la gestion, el desplegable y el mezclador, para los lectores de pantalla.
static CONTROLES: accesible::Fuente = accesible::Fuente { leer: leer_controles, hacer: usar_control };

unsafe fn leer_controles(h: HWND) -> Option<(String, Vec<accesible::Item>)> {
    let e = estado()?;
    if let Some(m) = e.mezclador.as_ref().filter(|m| m.hwnd == h) {
        return Some(m.accesible());
    }
    let v = [e.gestion.as_ref(), e.flyout.as_ref()].into_iter().flatten().find(|v| v.hwnd == h)?;
    let (cfg, ctx, ..) = v.clave.as_ref()?;
    let (x, y) = posicion(h);
    let con_foco = gestion::foco(v.teclado, v.hover);
    let items = v.zonas.iter().map(|z| {
        let (nombre, tipo) = gestion::describir(z.a, cfg, ctx);
        accesible::Item { id: gestion::numero(z.a), nombre, tipo, lugar: [x as f64 + z.x * v.esc, y as f64 + z.y * v.esc, z.w * v.esc, z.h * v.esc], foco: con_foco == Some(z.a) }
    });
    let nombre = if v.gestion { format!("Ascua: {}", gestion::describir(Accion::Pagina(ctx.pagina), cfg, ctx).0) } else { "Ascua".to_string() };
    Some((nombre, items.collect()))
}

unsafe fn usar_control(h: HWND, id: i32, o: accesible::Orden) {
    let Some(e) = estado() else { return };
    if let Some(m) = e.mezclador.as_mut().filter(|m| m.hwnd == h) {
        if m.hacer(id, o) == mezclador::Pide::Dispositivos {
            m.ocultar();
            abrir("ms-settings:sound");
        }
        return;
    }
    let es_gestion = e.gestion.as_ref().map_or(false, |v| v.hwnd == h);
    let Some(v) = (if es_gestion { e.gestion.as_mut() } else { e.flyout.as_mut().filter(|v| v.hwnd == h) }) else { return };
    let Some(a) = v.zonas.iter().map(|z| z.a).find(|a| gestion::numero(*a) == id) else { return };
    if o == accesible::Orden::Enfocar {
        (v.hover, v.teclado) = (Some(a), true);
        pintar_gui(e, es_gestion);
        accesible::foco(h, id, &CONTROLES);
    } else {
        aplicar(a);
    }
}

/// Procedimiento comun del desplegable y la ventana de gestion.
unsafe extern "system" fn proc_gui(h: HWND, m: u32, wp: usize, lp: isize) -> isize {
    match m {
        WM_GETOBJECT => return accesible::responder(h, wp, lp, &CONTROLES).unwrap_or_else(|| DefWindowProcW(h, m, wp, lp)),
        WM_DESTROY => accesible::olvidar(h),
        _ => {}
    }
    let Some(e) = estado() else { return DefWindowProcW(h, m, wp, lp) };
    if let Some(v) = e.mezclador.as_mut().filter(|v| v.hwnd == h) {
        let (antes, pide) = (v.enfocado(), v.mensaje(m, wp, lp));
        if let Some(id) = v.enfocado().filter(|_| m == WM_KEYDOWN) {
            if antes == Some(id) { accesible::cambio(h, id, &CONTROLES) } else { accesible::foco(h, id, &CONTROLES) }
        }
        let Some(v) = estado().and_then(|e| e.mezclador.as_mut()) else { return 0 };
        match pide {
            None => return DefWindowProcW(h, m, wp, lp),
            Some(mezclador::Pide::Nada) => {}
            Some(mezclador::Pide::Cerrar) => v.ocultar(),
            Some(mezclador::Pide::Dispositivos) => {
                v.ocultar();
                abrir("ms-settings:sound");
            }
        }
        return 0;
    }
    let es_gestion = e.gestion.as_ref().map_or(false, |v| v.hwnd == h);
    let es_flyout = e.flyout.as_ref().map_or(false, |v| v.hwnd == h);
    if !es_gestion && !es_flyout {
        return DefWindowProcW(h, m, wp, lp);
    }
    let xl = (lp & 0xFFFF) as i16 as i32;
    let yl = ((lp >> 16) & 0xFFFF) as i16 as i32;
    match m {
        WM_NCHITTEST => {
            // En la ventana de gestion, la franja superior (fuera de los botones) arrastra la ventana.
            let (x0, y0) = posicion(h);
            let (cx, cy) = (xl - x0, yl - y0);
            if es_gestion {
                if let Some(v) = e.gestion.as_ref() {
                    if (cy as f64) < 40.0 * v.esc && v.zona_en(cx, cy).is_none() {
                        return 2; // HTCAPTION
                    }
                }
            }
            1 // HTCLIENT
        }
        WM_MOUSEMOVE => {
            let v = if es_gestion { e.gestion.as_mut() } else { e.flyout.as_mut() };
            let mut cambio = false;
            if let Some(v) = v {
                if v.teclado && v.raton == (xl, yl) {
                    return 0; // no se movio: el teclado conserva el foco
                }
                v.raton = (xl, yl);
                let nuevo = v.zona_en(xl, yl);
                if nuevo != v.hover {
                    v.hover = nuevo;
                    cambio = true;
                }
                if v.teclado {
                    v.teclado = false; // el raton retoma el control: se apaga el anillo de teclado
                    cambio = true;
                }
                if !v.rastreando {
                    let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
                    TrackMouseEvent(&mut t);
                    v.rastreando = true;
                }
            }
            if cambio {
                pintar_gui(e, es_gestion);
            }
            0
        }
        WM_MOUSELEAVE => {
            let v = if es_gestion { e.gestion.as_mut() } else { e.flyout.as_mut() };
            let mut cambio = false;
            if let Some(v) = v {
                v.rastreando = false;
                if v.hover.is_some() && !v.teclado {
                    v.hover = None;
                    cambio = true;
                }
            }
            if cambio {
                pintar_gui(e, es_gestion);
            }
            0
        }
        WM_LBUTTONDOWN => {
            let accion = if es_gestion { e.gestion.as_ref().and_then(|v| v.zona_en(xl, yl)) } else { e.flyout.as_ref().and_then(|v| v.zona_en(xl, yl)) };
            if let Some(a) = accion {
                aplicar(a);
            }
            0
        }
        WM_ACTIVATE => {
            if es_flyout && (wp & 0xFFFF) == 0 {
                ocultar_flyout(e);
            } else if es_gestion && (wp & 0xFFFF) != 0 && e.gestion.as_ref().map_or(false, |v| GetTickCount64().saturating_sub(v.foto_ms) > 500) {
                renovar_vidrio(e); // al volver a ella, detras puede haber otra cosa
            }
            0
        }
        WM_EXITSIZEMOVE => {
            renovar_vidrio(e); // se arrastro a otro sitio
            0
        }
        WM_SIZE if es_gestion && wp == 0 && e.gestion.as_ref().map_or(false, |v| v.foto_ms != 0 && GetTickCount64().saturating_sub(v.foto_ms) > 500) => {
            renovar_vidrio(e); // vuelve de estar minimizada: Windows la activa cuando aun no tiene posicion
            0
        }
        WM_KEYDOWN => {
            match wp {
                VK_ESCAPE => {
                    if e.moviendo.is_some() {
                        acabar_mover(e, false);
                    } else if es_flyout {
                        ocultar_flyout(e);
                    } else {
                        ShowWindow(h, SW_HIDE);
                    }
                }
                // Teclado: Tab recorre los controles en orden y las flechas van al control de ese lado
                // (el foco se dibuja como el resaltado del raton); Intro y Espacio activan.
                VK_LEFT | VK_UP | VK_RIGHT | VK_DOWN => {
                    let dir = match wp {
                        VK_LEFT => Dir::Izq,
                        VK_RIGHT => Dir::Der,
                        VK_UP => Dir::Arriba,
                        _ => Dir::Abajo,
                    };
                    if let Some(v) = if es_gestion { e.gestion.as_mut() } else { e.flyout.as_mut() } {
                        v.hover = gestion::vecino(&v.zonas, gestion::foco(v.teclado, v.hover), dir);
                        v.teclado = true;
                    }
                    pintar_gui(e, es_gestion);
                }
                VK_TAB => {
                    let atras = GetKeyState(VK_SHIFT) < 0;
                    if let Some(v) = if es_gestion { e.gestion.as_mut() } else { e.flyout.as_mut() } {
                        let mut orden: Vec<Accion> = Vec::new();
                        for z in &v.zonas {
                            if !orden.contains(&z.a) {
                                orden.push(z.a);
                            }
                        }
                        let n = orden.len();
                        if n > 0 {
                            let actual = gestion::foco(v.teclado, v.hover).and_then(|a| orden.iter().position(|x| *x == a));
                            let sig = match (actual, atras) {
                                (None, false) => 0,
                                (None, true) => n - 1,
                                (Some(i), false) => (i + 1) % n,
                                (Some(i), true) => (i + n - 1) % n,
                            };
                            v.hover = Some(orden[sig]);
                        }
                        v.teclado = true;
                    }
                    pintar_gui(e, es_gestion);
                }
                VK_RETURN | VK_SPACE => {
                    let enfocado = if es_gestion { e.gestion.as_ref() } else { e.flyout.as_ref() }.and_then(|v| gestion::foco(v.teclado, v.hover));
                    if let Some(a) = enfocado {
                        aplicar(a);
                        accesible::cambio(h, gestion::numero(a), &CONTROLES);
                    }
                }
                _ => {}
            }
            if matches!(wp, VK_LEFT | VK_UP | VK_RIGHT | VK_DOWN | VK_TAB) {
                if let Some(a) = if es_gestion { e.gestion.as_ref() } else { e.flyout.as_ref() }.and_then(|v| v.hover) {
                    accesible::foco(h, gestion::numero(a), &CONTROLES);
                }
            }
            0
        }
        WM_CLOSE => {
            if es_gestion {
                ShowWindow(h, SW_HIDE);
            }
            0
        }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}

fn main() {
    unsafe {
        let clase = w(CLASE);
        let arg = std::env::args().nth(1);
        if arg.as_deref() == Some(guardia::ARGUMENTO) {
            if let Some(pid) = std::env::args().nth(2).and_then(|p| p.parse().ok()) {
                guardia::vigilar(pid);
            }
            return;
        }
        if arg.as_deref() == Some("--salir") || arg.as_deref() == Some("--gestion") {
            // Habla con la instancia en marcha: cerrarla o abrir la ventana de gestion.
            let h = FindWindowW(clase.as_ptr(), std::ptr::null());
            if !h.is_null() {
                PostMessageW(h, if arg.as_deref() == Some("--salir") { WM_CLOSE } else { MSG_GESTION }, 0, 0);
                return;
            }
            if arg.as_deref() == Some("--salir") {
                return;
            }
        }
        // Una sola instancia.
        let _mutex = CreateMutexW(null_mut(), 0, w("Local\\AscuaInstancia").as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            // Abrir Ascua estando ya abierta muestra su ventana, en vez de no hacer nada.
            let h = FindWindowW(clase.as_ptr(), std::ptr::null());
            if !h.is_null() {
                AllowSetForegroundWindow(u32::MAX); // este proceso tiene el permiso de venir al frente: se lo cede
                PostMessageW(h, MSG_GESTION, 0, 0);
            }
            return;
        }
        prioridad(false);
        SetProcessDPIAware();
        let escala = (GetDpiForSystem() as f64 / 96.0).max(1.0);
        let hinst = GetModuleHandleW(std::ptr::null());
        let clase_gui = w(CLASE_GUI);
        // Iconos de la aplicacion: el grande lo usa la barra de tareas y Alt+Tab, el pequeno la bandeja y la barra de titulo.
        let icono_g = bandeja::crear_icono(64);
        let icono = bandeja::crear_icono(GetSystemMetrics(SM_CXSMICON).clamp(16, 64));
        let mut wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(proc_ventana),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: icono_g,
            hCursor: null_mut(),
            hbrBackground: null_mut(),
            lpszMenuName: std::ptr::null(),
            lpszClassName: clase.as_ptr(),
            hIconSm: icono,
        };
        if RegisterClassExW(&wc) == 0 {
            return;
        }
        wc.lpfnWndProc = Some(proc_gui);
        wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
        wc.lpszClassName = clase_gui.as_ptr();
        if RegisterClassExW(&wc) == 0 {
            return;
        }
        // Un fallo interno cierra Ascua en seco: antes, la barra de Windows recupera su forma.
        std::panic::set_hook(Box::new(|_| {
            recorte::restaurar();
            barra::restaurar();
        }));
        let clase_borde = w(CLASE_BORDE);
        wc.lpfnWndProc = Some(proc_borde);
        wc.lpszClassName = clase_borde.as_ptr();
        if RegisterClassExW(&wc) == 0 {
            return;
        }
        recorte::recuperar();
        barra::opaca();
        let cfg = config::leer();
        idioma::elegir(cfg.idioma);
        tema::elegir(cfg.tema);
        tema::refrescar();
        let (discos, bateria) = (datos::discos().len().max(1), datos::bateria().is_some());
        let (forma, esc_panel, pos) = medidas(&cfg, discos, bateria, escala);
        let pintor = ui::Pintor::nuevo(esc_panel, forma);
        let rect = RECT { left: pos.x, top: pos.y, right: pos.x + pintor.ancho, bottom: pos.y + pintor.alto };
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT,
            clase.as_ptr(),
            w("Ascua - Mirador").as_ptr(),
            WS_POPUP,
            pos.x,
            pos.y,
            pintor.ancho,
            pintor.alto,
            null_mut(),
            null_mut(),
            hinst,
            null_mut(),
        );
        if hwnd.is_null() {
            return;
        }
        let lector = match datos::Lector::nuevo() {
            Ok(l) => l,
            Err(_) => return,
        };
        let msg_barra = RegisterWindowMessageW(w("TaskbarCreated").as_ptr());
        *std::ptr::addr_of_mut!(ESTADO) = Some(Estado {
            lector,
            pintor,
            hwnd,
            pos,
            rect,
            cpu_nombre: ui::nombre_cpu(),
            cfg,
            icono,
            icono_g,
            cons_ms: 0,
            cons_cpu: 0,
            cons_hist: Vec::new(),
            cons_raw: Vec::new(),
            cons_salto: true,
            consumo: gestion::Consumo::default(),
            msg_barra,
            en_bandeja: bandeja::anadir(hwnd, bandeja::ASCUA, icono, "Ascua"),
            icono_sonido: null_mut(),
            sonido_en_bandeja: false,
            sonido: None,
            volumen: None,
            rueda: None,
            mezclador: None,
            congelado: false,
            esc: escala,
            hinst,
            clase_gui,
            flyout: None,
            gestion: None,
            islas: None,
            filo: None,
            oculta: None,
            guardia: Default::default(),
            msg_shell: RegisterWindowMessageW(w("SHELLHOOK").as_ptr()),
            rafaga: 0,
            historia: Default::default(),
            discos,
            bateria,
            moviendo: None,
            confirmar: None,
            calor: Default::default(),
            calor_ms: 0,
            disco_ms: 0,
            atajos: false,
            ocupados: 0,
        });
        if let Some(e) = estado() {
            ajustar_atajos(e);
        }
        if cfg.v[config::MIRADOR] {
            // Primer cuadro inmediato para que el panel aparezca ya dibujado.
            if let Some(e) = estado() {
                dibujar_panel(e);
            }
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        } else if let Some(e) = estado() {
            e.congelado = true;
        }
        SetTimer(hwnd, 1, if cfg.v[config::MIRADOR] { TIC_NORMAL } else { TIC_CONGELADO }, null_mut());
        if arg.as_deref() == Some("--gestion") {
            abrir_gestion();
        }
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if let Some(e) = estado() {
            DestroyIcon(e.icono);
            DestroyIcon(e.icono_sonido);
            DestroyIcon(e.icono_g);
        }
        // Se saca antes de soltarlo: las ventanas que se destruyen aun reciben mensajes y no deben ver un estado a medias.
        drop((*std::ptr::addr_of_mut!(ESTADO)).take());
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Diagnostico: cuanto tarda cada parte de un tic que no es leer sensores. `cargo test --release -- --ignored --nocapture coste`
    #[test]
    #[ignore]
    fn coste_por_tic() {
        let medir = |nombre: &str, f: &mut dyn FnMut()| {
            f();
            let mut v: Vec<f64> = (0..15)
                .map(|_| {
                    std::thread::sleep(std::time::Duration::from_millis(40));
                    let t = std::time::Instant::now();
                    f();
                    t.elapsed().as_secs_f64() * 1000.0
                })
                .collect();
            v.sort_by(|a, b| a.partial_cmp(b).unwrap());
            println!("{nombre:<22} {:7.2} ms", v[v.len() / 2]);
        };
        unsafe {
            let sec = [true; 6];
            let mut p = ui::Pintor::nuevo(1.0, ui::Forma::de(sec));
            let mut l = datos::Lector::nuevo().unwrap();
            l.cebar(sec);
            std::thread::sleep(std::time::Duration::from_millis(300));
            let mut m = l.muestrear(sec);
            let r = RECT { left: 1584, top: 64, right: 1584 + p.ancho, bottom: 64 + p.alto };
            medir("panel tapado", &mut || {
                cubierta::panel_tapado(null_mut(), r);
            });
            medir("pantalla completa", &mut || {
                cubierta::pantalla_completa();
            });
            medir("tema", &mut || {
                tema::refrescar();
            });
            medir("barra", &mut || {
                FindWindowW(w("Shell_TrayWnd").as_ptr(), std::ptr::null());
                FindWindowExW(null_mut(), null_mut(), w("Shell_SecondaryTrayWnd").as_ptr(), std::ptr::null());
            });
            let mut t = SYSTEMTIME::default();
            GetLocalTime(&mut t);
            medir("hora", &mut || {
                let _ = hora_y_fecha(&t);
            });
            let mut k = 0.0;
            medir("dibujar panel", &mut || {
                k += 7.0;
                m.cpu_total = k % 100.0;
                for (i, h) in m.hilos.iter_mut().enumerate() {
                    *h = (k + i as f64 * 9.0) % 100.0;
                }
                p.render(&m, &ui::Vista { hora: "10:00", fecha: "x", activo: "x", cpu_nombre: "x", ..Default::default() });
            });
        }
    }
}
