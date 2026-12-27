//! Configuracion de Ascua: una lista de interruptores guardada en `ascua.cfg` (ver `carpeta_datos`).
//! Escritura atomica (archivo temporal y renombrado). Un archivo ausente o corrupto devuelve los valores por defecto.

pub const MIRADOR: usize = 0;
pub const CPU: usize = 1;
pub const MEM: usize = 2;
pub const GPU: usize = 3;
pub const DISCO: usize = 4;
pub const RED: usize = 5;
pub const PROC: usize = 6;
pub const CONG_TAPADO: usize = 7;
pub const CONG_PANT: usize = 8;
pub const N: usize = 9;

const CLAVES: [&str; N] = ["mirador", "cpu", "memoria", "gpu", "disco", "red", "procesos", "congelar_tapado", "congelar_pantalla"];

/// Tonos fijos del selector (nombre, color). Indice de tono: 0 automatico, 1..=6 estos colores, 7 sin tinte, 255 propio (archivo).
pub const TONOS: [(&str, &str); 6] = [("Violeta", "#9B4FC4"), ("Rosa", "#E0568F"), ("Naranja", "#E8742A"), ("Azul", "#3E7BD6"), ("Verde", "#3FA37A"), ("Turquesa", "#2AA8B8")];
pub const TONO_AUTO: u8 = 0;
pub const TONO_NINGUNO: u8 = 7;
pub const TONO_PROPIO: u8 = 255;

/// Cuantos estilos de barra de tareas hay.
pub const ESTILOS: u8 = 12;

/// Tema: 0 sincronizado con Windows, 1 claro, 2 oscuro.
pub const TEMA_WINDOWS: u8 = 0;
pub const TEMA_CLARO: u8 = 1;
pub const TEMA_OSCURO: u8 = 2;

/// Lugar del Mirador: 0 a 3 las esquinas (arriba izquierda, arriba derecha, abajo izquierda, abajo derecha), 4 donde se solto.
pub const ESQUINA: u8 = 1;
pub const LIBRE: u8 = 4;
/// Tamanos del Mirador: pequeno, normal y grande.
pub const TAMANOS: [f64; 3] = [0.85, 1.0, 1.25];
/// Desde cuanto se avisa: grados y porcentaje de disco ocupado.
pub const GRADOS: [u8; 4] = [80, 85, 90, 95];
pub const LLENO: [u8; 4] = [80, 85, 90, 95];
pub const PERFILES: usize = 3;

/// Opacidad de la barra en cada nivel de transparencia. Se aplica a toda ella, iconos incluidos: con menos, no se leen.
pub const OPACIDAD: [u8; 4] = [255, 217, 178, 128];

#[derive(Clone, Copy, PartialEq)]
pub struct Config {
    pub v: [bool; N],
    pub tono: u8,
    pub tema: u8,
    /// Estilo de la barra de tareas: 0 normal, 1 transparente, 2 vidrio, 3 solido, 4 islas, 5 pildoras, 6 flotante, 7 pestanas, 8 capsula, 9 cristal, 10 cinta, 11 arco.
    pub barra: u8,
    /// Transparencia de la barra: 0 ninguna, 1 suave, 2 media, 3 alta.
    pub traslucida: u8,
    /// Ocultar la barra de tareas mientras no se usa.
    pub ocultar: bool,
    /// Estilizar Menu Inicio y Busqueda de Windows 11 con vidrio traslucido y margen superior.
    pub inicio_estilo: bool,
    /// Icono del mezclador de sonido junto al reloj.
    pub mezclador: bool,
    /// Icono del microfono junto al reloj.
    pub microfono: bool,
    /// Isla: 0 apagada, 1 se aparta de las ventanas maximizadas, 2 siempre a la vista.
    pub isla: u8,
    /// 0 en el lado de la barra de tareas, 1 arriba, 2 abajo.
    pub isla_lugar: u8,
    /// Idioma: 0 el de Windows, 1 español, 2 ingles, 3 portugues.
    pub idioma: u8,
    /// Grafica del ultimo minuto en el Mirador.
    pub graficas: bool,
    /// Bateria en el Mirador (solo si el equipo tiene).
    pub bateria: bool,
    pub esquina: u8,
    /// Donde se solto el Mirador; con una esquina elegida, en que pantalla esta.
    pub punto: Option<(i32, i32)>,
    pub tamano: u8,
    pub aviso_temp: bool,
    pub temp_max: u8,
    pub aviso_disco: bool,
    pub disco_max: u8,
    /// Discos de los que ya se aviso: un bit por letra.
    pub avisados: u32,
    pub atajos: bool,
    pub perfiles: [Option<Perfil>; PERFILES],
}

/// Lo que guarda un perfil: todo lo que se ve. Idioma, avisos y atajos son del equipo y no cambian con el.
#[derive(Clone, Copy, PartialEq)]
pub struct Perfil {
    pub v: [bool; N],
    pub tono: u8,
    pub tema: u8,
    pub barra: u8,
    pub traslucida: u8,
    pub ocultar: bool,
    pub inicio_estilo: bool,
    pub mezclador: bool,
    pub microfono: bool,
    pub isla: u8,
    pub isla_lugar: u8,
    pub graficas: bool,
    pub bateria: bool,
    pub esquina: u8,
    pub punto: Option<(i32, i32)>,
    pub tamano: u8,
}

/// Ascua recien instalada.
pub const INICIAL: Config = Config {
    v: [true; N],
    tono: TONO_AUTO,
    tema: TEMA_WINDOWS,
    barra: 0,
    traslucida: 0,
    ocultar: false,
    inicio_estilo: false,
    mezclador: true,
    microfono: true,
    isla: 1,
    isla_lugar: 0,
    idioma: 0,
    graficas: false,
    bateria: true,
    esquina: ESQUINA,
    punto: None,
    tamano: 1,
    aviso_temp: false,
    temp_max: 90,
    aviso_disco: false,
    disco_max: 90,
    avisados: 0,
    atajos: false,
    perfiles: [None; PERFILES],
};

impl Config {
    pub fn secciones(&self) -> [bool; 6] {
        [self.v[CPU], self.v[MEM], self.v[GPU], self.v[DISCO], self.v[RED], self.v[PROC]]
    }

    /// Como se ve Ascua ahora.
    pub fn perfil(&self) -> Perfil {
        let c = self;
        Perfil { v: c.v, tono: c.tono, tema: c.tema, barra: c.barra, traslucida: c.traslucida, ocultar: c.ocultar, inicio_estilo: c.inicio_estilo, mezclador: c.mezclador, microfono: c.microfono, isla: c.isla, isla_lugar: c.isla_lugar, graficas: c.graficas, bateria: c.bateria, esquina: c.esquina, punto: c.punto, tamano: c.tamano }
    }

    /// Deja Ascua como en el perfil. Un tono propio esta escrito a mano en el archivo: no se puede cambiar desde aqui.
    pub fn usar(&mut self, p: &Perfil) {
        let tono = if p.tono == TONO_PROPIO { self.tono } else { p.tono };
        *self = Config { v: p.v, tono, tema: p.tema, barra: p.barra, traslucida: p.traslucida, ocultar: p.ocultar, inicio_estilo: p.inicio_estilo, mezclador: p.mezclador, microfono: p.microfono, isla: p.isla, isla_lugar: p.isla_lugar, graficas: p.graficas, bateria: p.bateria, esquina: p.esquina, punto: p.punto, tamano: p.tamano, ..*self };
    }
}

/// Portatil (Ascua\app\ascua.exe): Ascua\datos. Instalada en otro sitio, como Archivos de programa, donde no se puede
/// escribir: %LOCALAPPDATA%\Ascua. Sin esa variable, junto al ejecutable.
fn carpeta_datos(dir: &std::path::Path, local: Option<std::path::PathBuf>) -> std::path::PathBuf {
    match (dir.file_name().and_then(|n| n.to_str()), dir.parent(), local) {
        (Some("app"), Some(raiz), _) => raiz.join("datos"),
        (_, _, Some(l)) if l.is_absolute() => l.join("Ascua"),
        _ => dir.to_path_buf(),
    }
}

/// Carpeta donde vive `ascua.cfg`; se crea al guardar.
pub fn carpeta() -> std::path::PathBuf {
    let exe = std::env::current_exe().unwrap_or_default();
    let local = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from);
    let datos = carpeta_datos(exe.parent().unwrap_or(std::path::Path::new("")), local);
    datos
}

fn ruta() -> std::path::PathBuf {
    carpeta().join("ascua.cfg")
}

fn contenido() -> String {
    std::fs::read_to_string(ruta()).unwrap_or_default()
}

pub fn leer() -> Config {
    interpretar(&contenido())
}

/// El Bloc de notas y PowerShell pueden guardar con marca BOM: sin quitarla se perdia la primera linea.
fn sin_bom(t: &str) -> &str {
    t.trim_start_matches('\u{feff}')
}

fn interpretar(t: &str) -> Config {
    let t = sin_bom(t);
    let si = |k: &str| valor(t, k).as_deref() == Some("1");
    let numero = |k: &str| valor(t, k).and_then(|v| v.parse::<u8>().ok());
    let mut c = Config { ocultar: si("ocultar"), inicio_estilo: si("inicio_estilo"), mezclador: valor(t, "mezclador").as_deref() != Some("0"), microfono: valor(t, "microfono").as_deref() != Some("0"), graficas: si("graficas"), bateria: valor(t, "bateria").as_deref() != Some("0"), aviso_temp: si("aviso_temperatura"), aviso_disco: si("aviso_disco"), atajos: si("atajos"), ..INICIAL };
    c.temp_max = numero("temperatura_max").filter(|n| GRADOS.contains(n)).unwrap_or(c.temp_max);
    c.disco_max = numero("disco_max").filter(|n| LLENO.contains(n)).unwrap_or(c.disco_max);
    c.avisados = valor(t, "disco_avisado").and_then(|v| v.parse().ok()).unwrap_or(0);
    c.traslucida = numero("transparencia").filter(|n| (*n as usize) < OPACIDAD.len()).unwrap_or(0);
    c.isla = numero("isla").filter(|n| *n < 3).unwrap_or(c.isla);
    c.isla_lugar = numero("isla_lugar").filter(|n| *n < 3).unwrap_or(c.isla_lugar);
    c.tamano = numero("tamano").filter(|n| (*n as usize) < TAMANOS.len()).unwrap_or(c.tamano);
    c.punto = valor(t, "posicion").and_then(|v| {
        let (x, y) = v.split_once(',')?;
        let n = |s: &str| s.trim().parse::<i32>().ok().filter(|n| n.abs() < 100_000);
        Some((n(x)?, n(y)?))
    });
    // Sin punto no hay sitio libre: se vuelve a la esquina de siempre.
    c.esquina = numero("esquina").filter(|n| *n < LIBRE || (*n == LIBRE && c.punto.is_some())).unwrap_or(c.esquina);
    for (i, p) in c.perfiles.iter_mut().enumerate() {
        *p = valor(t, &format!("perfil{}", i + 1)).map(|v| interpretar(&v.replace(';', "\n")).perfil());
    }
    c.idioma = valor(t, "idioma").and_then(|v| crate::idioma::CLAVES.iter().position(|k| *k == v)).unwrap_or(0) as u8;
    c.tema = match valor(t, "tema").as_deref() {
        Some("claro") => TEMA_CLARO,
        Some("oscuro") => TEMA_OSCURO,
        _ => TEMA_WINDOWS,
    };
    c.barra = valor(t, "barra").and_then(|v| v.parse::<u8>().ok()).filter(|b| *b < ESTILOS).unwrap_or(0);
    c.tono = match valor(t, "tono").as_deref() {
        None => TONO_AUTO,
        Some("none") => TONO_NINGUNO,
        Some(v) => TONOS.iter().position(|t| t.1.eq_ignore_ascii_case(v)).map_or(TONO_PROPIO, |i| i as u8 + 1),
    };
    for l in t.lines().take(64) {
        if let Some((k, val)) = l.trim().split_once('=') {
            let k = match k.trim() {
                "mostrar" => "mirador",
                "congelar_si_tapado" => "congelar_tapado",
                otro => otro,
            };
            if let Some(i) = CLAVES.iter().position(|x| *x == k) {
                match val.trim() {
                    "0" => c.v[i] = false,
                    "1" => c.v[i] = true,
                    _ => {}
                }
            }
        }
    }
    c
}

/// Tono de la interfaz indicado por el usuario en `ascua.cfg`: `tono=#RRGGBB` o `tono=<ruta de una imagen>`.
pub fn tono() -> Option<String> {
    valor(&contenido(), "tono")
}

fn valor(t: &str, clave: &str) -> Option<String> {
    let pre = format!("{clave}=");
    sin_bom(t).lines().take(64).find_map(|l| l.trim().strip_prefix(pre.as_str()).map(|v| v.trim().to_string())).filter(|v| !v.is_empty() && v.len() < 800)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lee_la_configuracion_con_marca_bom() {
        let c = interpretar("\u{feff}mirador=0\r\ngpu=0\r\ntono=none\r\nbarra=2\r\n");
        assert!(!c.v[MIRADOR] && !c.v[GPU] && c.v[CPU]);
        assert_eq!((c.tono, c.barra), (TONO_NINGUNO, 2));
        assert_eq!(valor("\u{feff}tono=#123456", "tono").as_deref(), Some("#123456"));
    }

    #[test]
    fn la_configuracion_va_donde_se_puede_escribir() {
        use std::path::{Path, PathBuf};
        let local = Some(PathBuf::from("C:\\U\\Local"));
        assert_eq!(carpeta_datos(Path::new("C:\\X\\Ascua\\app"), local.clone()), PathBuf::from("C:\\X\\Ascua\\datos"));
        assert_eq!(carpeta_datos(Path::new("C:\\Program Files\\Ascua"), local), PathBuf::from("C:\\U\\Local\\Ascua"));
        assert_eq!(carpeta_datos(Path::new("C:\\X"), None), PathBuf::from("C:\\X"));
        assert_eq!(carpeta_datos(Path::new("C:\\X"), Some(PathBuf::new())), PathBuf::from("C:\\X"));
    }

    #[test]
    fn lo_guardado_se_lee_igual() {
        let mut c = Config { graficas: true, bateria: false, esquina: LIBRE, punto: Some((-1200, 40)), tamano: 2, aviso_temp: true, temp_max: 85, aviso_disco: true, disco_max: 95, avisados: 12, atajos: true, idioma: 2, barra: 4, traslucida: 2, ocultar: true, inicio_estilo: true, tono: 3, microfono: false, isla: 2, isla_lugar: 1, ..INICIAL };
        c.v[GPU] = false;
        let juego = Config { barra: 0, tono: TONO_NINGUNO, tema: TEMA_OSCURO, mezclador: false, ..INICIAL }.perfil();
        c.perfiles = [Some(c.perfil()), None, Some(juego)];
        assert!(interpretar(&texto(&c, None)) == c, "{}", texto(&c, None));
        // Un perfil cambia lo que se ve y nada mas.
        let mut d = c;
        d.usar(&juego);
        assert!(d.perfil() == juego && d.perfiles == c.perfiles && (d.idioma, d.temp_max, d.atajos) == (2, 85, true));
    }

    #[test]
    fn un_tono_propio_no_se_pierde_al_usar_un_perfil() {
        let mut c = Config { tono: TONO_PROPIO, ..INICIAL };
        c.perfiles[0] = Some(c.perfil());
        let t = texto(&c, Some("C:\\fotos\\mar.jpg".into()));
        let mut d = interpretar(&t);
        assert!(d == c && t.contains("tono=C:\\fotos\\mar.jpg\n"));
        d.tono = 2;
        d.usar(&c.perfil());
        assert_eq!(d.tono, 2, "el color escrito a mano ya no esta: se queda el de ahora");
    }

    #[test]
    fn numeros_fuera_de_rango_se_ignoran() {
        let c = interpretar("esquina=4\ntamano=9\ntransparencia=4\ntemperatura_max=300\ndisco_max=1\nposicion=99999999999,3\n");
        assert_eq!((c.esquina, c.tamano, c.traslucida, c.temp_max, c.disco_max, c.punto), (ESQUINA, 1, 0, 90, 90, None));
        assert!(interpretar("perfil1=basura;;=;tono").perfiles[0] == Some(Config { tono: TONO_AUTO, ..INICIAL }.perfil()));
        assert_eq!(interpretar("posicion=5").punto, None);
    }

    #[test]
    fn datos_corruptos_dan_los_valores_por_defecto() {
        let c = interpretar("basura\ncpu=quizas\nbarra=99\ntema=azul\n=\n");
        assert!(c.v.iter().all(|v| *v));
        assert!(c.mezclador && !interpretar("mezclador=0").mezclador);
        assert!(!c.ocultar && interpretar("ocultar=1").ocultar && !interpretar("ocultar=si").ocultar);
        assert_eq!((interpretar("barra=7").barra, interpretar("barra=8").barra, interpretar("barra=11").barra, interpretar("barra=12").barra), (7, 8, 11, 0));
        assert_eq!((c.tono, c.tema, c.barra), (TONO_AUTO, TEMA_WINDOWS, 0));
        assert_eq!((interpretar("tema=claro").tema, interpretar("tema=oscuro").tema), (TEMA_CLARO, TEMA_OSCURO));
    }
}

/// Las lineas de lo que se ve: las comparten el archivo y cada perfil.
fn aspecto(c: &Config, propio: Option<String>) -> String {
    let mut t = String::new();
    let mut l = |k: &str, v: String| t.push_str(&format!("{k}={v}\n"));
    for i in 0..N {
        l(CLAVES[i], (c.v[i] as u8).to_string());
    }
    match c.tono {
        TONO_AUTO => {}
        TONO_NINGUNO => l("tono", "none".into()),
        TONO_PROPIO => l("tono", propio.unwrap_or("propio".into())),
        i => l("tono", TONOS[(i as usize - 1).min(TONOS.len() - 1)].1.into()),
    }
    match c.tema {
        TEMA_CLARO => l("tema", "claro".into()),
        TEMA_OSCURO => l("tema", "oscuro".into()),
        _ => {}
    }
    // Solo se escribe lo que no es lo de siempre.
    for (k, v, inicial) in [("barra", c.barra, INICIAL.barra), ("transparencia", c.traslucida, 0), ("mezclador", c.mezclador as u8, 1), ("microfono", c.microfono as u8, 1), ("isla", c.isla, INICIAL.isla), ("isla_lugar", c.isla_lugar, 0), ("ocultar", c.ocultar as u8, 0), ("inicio_estilo", c.inicio_estilo as u8, 0), ("graficas", c.graficas as u8, 0), ("bateria", c.bateria as u8, 1), ("esquina", c.esquina, ESQUINA), ("tamano", c.tamano, INICIAL.tamano)] {
        if v != inicial {
            l(k, v.to_string());
        }
    }
    if let Some((x, y)) = c.punto {
        l("posicion", format!("{x},{y}"));
    }
    t
}

/// Contenido de `ascua.cfg`. `propio`: tono escrito a mano en el archivo, que se conserva.
fn texto(c: &Config, propio: Option<String>) -> String {
    let mut t = aspecto(c, propio);
    for (k, si) in [("aviso_temperatura", c.aviso_temp), ("aviso_disco", c.aviso_disco), ("atajos", c.atajos)] {
        if si {
            t.push_str(&format!("{k}=1\n"));
        }
    }
    for (k, v, inicial) in [("temperatura_max", c.temp_max, INICIAL.temp_max), ("disco_max", c.disco_max, INICIAL.disco_max)] {
        if v != inicial {
            t.push_str(&format!("{k}={v}\n"));
        }
    }
    if c.avisados != 0 {
        t.push_str(&format!("disco_avisado={}\n", c.avisados));
    }
    if let Some(k) = crate::idioma::CLAVES.get(c.idioma as usize).filter(|k| !k.is_empty()) {
        t.push_str(&format!("idioma={k}\n"));
    }
    for (i, p) in c.perfiles.iter().enumerate() {
        if let Some(p) = p {
            let mut solo = INICIAL;
            (solo.tono, solo.perfiles) = (p.tono, [None; PERFILES]);
            solo.usar(p);
            t.push_str(&format!("perfil{}={}\n", i + 1, aspecto(&solo, None).trim_end().replace('\n', ";")));
        }
    }
    t
}

pub fn guardar(c: &Config) {
    let _ = std::fs::create_dir_all(carpeta());
    let t = texto(c, tono());
    let r = ruta();
    let tmp = r.with_extension("cfg.tmp");
    if std::fs::write(&tmp, t).is_ok() {
        let _ = std::fs::rename(&tmp, &r);
    }
}
