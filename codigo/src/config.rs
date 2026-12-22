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
pub const ESTILOS: u8 = 8;

/// Tema: 0 sincronizado con Windows, 1 claro, 2 oscuro.
pub const TEMA_WINDOWS: u8 = 0;
pub const TEMA_CLARO: u8 = 1;
pub const TEMA_OSCURO: u8 = 2;

#[derive(Clone, Copy, PartialEq)]
pub struct Config {
    pub v: [bool; N],
    pub tono: u8,
    pub tema: u8,
    /// Estilo de la barra de tareas: 0 normal, 1 transparente, 2 vidrio, 3 solido, 4 islas, 5 pildoras, 6 flotante, 7 pestanas.
    pub barra: u8,
    /// Ocultar la barra de tareas mientras no se usa.
    pub ocultar: bool,
    /// Icono del mezclador de sonido junto al reloj.
    pub mezclador: bool,
    /// Idioma: 0 el de Windows, 1 español, 2 ingles, 3 portugues.
    pub idioma: u8,
}

impl Config {
    pub fn secciones(&self) -> [bool; 6] {
        [self.v[CPU], self.v[MEM], self.v[GPU], self.v[DISCO], self.v[RED], self.v[PROC]]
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
    let mut c = Config { v: [true; N], tono: TONO_AUTO, tema: TEMA_WINDOWS, barra: 0, ocultar: valor(t, "ocultar").as_deref() == Some("1"), mezclador: valor(t, "mezclador").as_deref() != Some("0"), idioma: 0 };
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
    sin_bom(t).lines().take(64).find_map(|l| l.trim().strip_prefix(pre.as_str()).map(|v| v.trim().to_string())).filter(|v| !v.is_empty() && v.len() < 400)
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
    fn datos_corruptos_dan_los_valores_por_defecto() {
        let c = interpretar("basura\ncpu=quizas\nbarra=99\ntema=azul\n=\n");
        assert!(c.v.iter().all(|v| *v));
        assert!(c.mezclador && !interpretar("mezclador=0").mezclador);
        assert!(!c.ocultar && interpretar("ocultar=1").ocultar && !interpretar("ocultar=si").ocultar);
        assert_eq!((interpretar("barra=7").barra, interpretar("barra=8").barra), (7, 0));
        assert_eq!((c.tono, c.tema, c.barra), (TONO_AUTO, TEMA_WINDOWS, 0));
        assert_eq!((interpretar("tema=claro").tema, interpretar("tema=oscuro").tema), (TEMA_CLARO, TEMA_OSCURO));
    }
}

pub fn guardar(c: &Config) {
    let _ = std::fs::create_dir_all(carpeta());
    let mut t = String::new();
    for i in 0..N {
        t.push_str(&format!("{}={}\n", CLAVES[i], c.v[i] as u8));
    }
    match c.tono {
        TONO_AUTO => {}
        TONO_NINGUNO => t.push_str("tono=none\n"),
        TONO_PROPIO => {
            if let Some(v) = tono() {
                t.push_str(&format!("tono={}\n", v)); // color o imagen escritos a mano: se conservan
            }
        }
        i => t.push_str(&format!("tono={}\n", TONOS[(i as usize - 1).min(TONOS.len() - 1)].1)),
    }
    match c.tema {
        TEMA_CLARO => t.push_str("tema=claro\n"),
        TEMA_OSCURO => t.push_str("tema=oscuro\n"),
        _ => {}
    }
    if c.barra != 0 {
        t.push_str(&format!("barra={}\n", c.barra));
    }
    if !c.mezclador {
        t.push_str("mezclador=0\n");
    }
    if c.ocultar {
        t.push_str("ocultar=1\n");
    }
    if let Some(k) = crate::idioma::CLAVES.get(c.idioma as usize).filter(|k| !k.is_empty()) {
        t.push_str(&format!("idioma={k}\n"));
    }
    let r = ruta();
    let tmp = r.with_extension("cfg.tmp");
    if std::fs::write(&tmp, t).is_ok() {
        let _ = std::fs::rename(&tmp, &r);
    }
}
