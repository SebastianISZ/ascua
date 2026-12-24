//! El tiempo que hace, de Open-Meteo (gratuito, sin cuenta ni clave). Es lo unico de Ascua que usa internet y viene apagado:
//! no hay consulta hasta que se escribe una ciudad, y despues una cada media hora. Se envia el nombre de la ciudad al
//! buscarla y sus coordenadas redondeadas al pedir el tiempo; nada mas. Lo que llega se trata como datos ajenos.

use crate::win::*;
use std::ffi::c_void;
use std::ptr::{null, null_mut};

const TOPE: usize = 64 * 1024;

#[derive(Clone, PartialEq, Debug)]
pub struct Ciudad {
    pub lat: f64,
    pub lon: f64,
    pub nombre: String,
}

impl Ciudad {
    fn nueva(lat: f64, lon: f64, nombre: &str) -> Option<Ciudad> {
        // Dos decimales (un kilometro) bastan para el tiempo.
        let r = |v: f64| (v * 100.0).round() / 100.0;
        let nombre = crate::agenda::limpio(nombre);
        (lat.abs() <= 90.0 && lon.abs() <= 180.0 && !nombre.is_empty()).then(|| Ciudad { lat: r(lat), lon: r(lon), nombre })
    }

    pub fn de_texto(t: &str) -> Option<Ciudad> {
        let mut p = t.splitn(3, ';');
        let mut n = || p.next()?.trim().parse::<f64>().ok();
        let (lat, lon) = (n()?, n()?);
        Ciudad::nueva(lat, lon, p.next()?)
    }

    pub fn a_texto(&self) -> String {
        format!("{};{};{}", self.lat, self.lon, self.nombre)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Tiempo {
    pub grados: f64,
    pub max: f64,
    pub min: f64,
    pub codigo: u16,
    pub dia: bool,
    pub sensacion: f64,
    /// Por ciento.
    pub humedad: f64,
    /// Kilometros por hora.
    pub viento: f64,
}

/// Nombre e icono de un codigo meteorologico (tabla WMO 4677, la que usa el servicio).
pub fn que(codigo: u16, dia: bool) -> (&'static str, u8) {
    match codigo {
        0 | 1 => ("Despejado", if dia { 33 } else { 34 }),
        2 => ("Algo nublado", 35),
        3 => ("Nublado", 35),
        45 | 48 => ("Niebla", 39),
        51..=57 => ("Llovizna", 36),
        61..=67 | 80..=82 => ("Lluvia", 36),
        71..=77 | 85 | 86 => ("Nieve", 37),
        95..=99 => ("Tormenta", 38),
        _ => ("Tiempo", 35),
    }
}

/// Objeto o lista que sigue a `"clave":`, hasta que se cierra.
pub(crate) fn dentro<'a>(j: &'a str, clave: &str) -> Option<&'a str> {
    let r = j[j.find(&format!("\"{clave}\":"))? + clave.len() + 3..].trim_start();
    let (mut hondo, mut cadena, mut salto) = (0usize, false, false);
    for (i, c) in r.char_indices() {
        match c {
            _ if salto => salto = false,
            '\\' if cadena => salto = true,
            '"' => cadena = !cadena,
            '{' | '[' if !cadena => hondo += 1,
            '}' | ']' if !cadena => {
                hondo = hondo.checked_sub(1)?;
                if hondo == 0 {
                    return Some(&r[..=i]);
                }
            }
            _ => {}
        }
        if hondo == 0 {
            return None; // no es un objeto ni una lista
        }
    }
    None
}

/// Numero de `clave`, o el primero si es una lista.
fn numero(j: &str, clave: &str) -> Option<f64> {
    let r = j[j.find(&format!("\"{clave}\":"))? + clave.len() + 3..].trim_start_matches([' ', '[']);
    let fin = r.find(|c: char| !(c.is_ascii_digit() || "+-.eE".contains(c))).unwrap_or(r.len());
    r[..fin].parse::<f64>().ok().filter(|v| v.is_finite())
}

pub(crate) fn cadena(j: &str, clave: &str) -> Option<String> {
    let r = j[j.find(&format!("\"{clave}\":"))? + clave.len() + 3..].trim_start().strip_prefix('"')?;
    let (mut s, mut c) = (String::new(), r.chars());
    loop {
        match c.next()? {
            '"' => return Some(s),
            '\\' => match c.next()? {
                'u' => {
                    let cuatro = |c: &mut std::str::Chars| u32::from_str_radix(&c.by_ref().take(4).collect::<String>(), 16).ok();
                    let a = cuatro(&mut c)?;
                    // Un emoji viene partido en dos codigos seguidos: se juntan.
                    let mut sigue = c.clone();
                    let doble = (0xD800..0xDC00).contains(&a) && sigue.next() == Some('\\') && sigue.next() == Some('u');
                    match doble.then(|| cuatro(&mut sigue)).flatten().filter(|b| (0xDC00..0xE000).contains(b)) {
                        Some(b) => {
                            c = sigue;
                            s.push(char::from_u32(0x1_0000 + ((a - 0xD800) << 10) + (b - 0xDC00)).unwrap_or(' '));
                        }
                        None => s.push(char::from_u32(a).unwrap_or(' ')),
                    }
                }
                o => s.push(if o.is_ascii_alphabetic() { ' ' } else { o }),
            },
            o => s.push(o),
        }
    }
}

fn leer_ciudad(j: &str) -> Option<Ciudad> {
    let r = dentro(j, "results")?;
    let nombre = cadena(r, "name")?;
    let nombre = cadena(r, "country").map_or(nombre.clone(), |p| format!("{nombre}, {p}"));
    Ciudad::nueva(numero(r, "latitude")?, numero(r, "longitude")?, &nombre)
}

fn leer_tiempo(j: &str) -> Option<Tiempo> {
    let (a, d) = (dentro(j, "current")?, dentro(j, "daily")?);
    let grados = |j: &str, k: &str| numero(j, k).filter(|g| g.abs() < 100.0);
    Some(Tiempo {
        grados: grados(a, "temperature_2m")?,
        max: grados(d, "temperature_2m_max")?,
        min: grados(d, "temperature_2m_min")?,
        codigo: numero(a, "weather_code")?.clamp(0.0, 999.0) as u16,
        dia: numero(a, "is_day") != Some(0.0),
        sensacion: grados(a, "apparent_temperature")?,
        humedad: numero(a, "relative_humidity_2m")?.clamp(0.0, 100.0),
        viento: numero(a, "wind_speed_10m")?.clamp(0.0, 999.0),
    })
}

/// Letras y cifras tal cual; lo demas, con %.
pub(crate) fn para_url(t: &str) -> String {
    t.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// None: sin conexion o respuesta que no sirve. Some(None): el servicio no conoce esa ciudad.
pub fn buscar(ciudad: &str, idioma: &str) -> Option<Option<Ciudad>> {
    let j = unsafe { pedir("geocoding-api.open-meteo.com", &format!("/v1/search?name={}&count=1&format=json&language={}", para_url(ciudad), para_url(idioma))) }?;
    Some(leer_ciudad(&j))
}

pub fn leer(c: &Ciudad) -> Option<Tiempo> {
    leer_tiempo(&unsafe { pedir("api.open-meteo.com", &format!("/v1/forecast?latitude={}&longitude={}&current=temperature_2m,weather_code,is_day,apparent_temperature,relative_humidity_2m,wind_speed_10m&daily=temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=1", c.lat, c.lon)) }?)
}

struct Asa(*mut c_void);
impl Drop for Asa {
    fn drop(&mut self) {
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}
fn asa(p: *mut c_void) -> Option<Asa> {
    (!p.is_null()).then(|| Asa(p))
}

/// GET por HTTPS con el certificado comprobado por Windows. Espera: se llama fuera del hilo de las ventanas.
unsafe fn pedir(servidor: &str, ruta: &str) -> Option<String> {
    pedir_o_codigo(servidor, ruta).ok()
}

/// Lo mismo, con el codigo HTTP si el servidor dijo que no (0: no se llego a el).
pub(crate) unsafe fn pedir_o_codigo(servidor: &str, ruta: &str) -> Result<String, u32> {
    let s = asa(WinHttpOpen(w("Ascua").as_ptr(), 4, null(), null(), 0)).ok_or(0u32)?; // proxy automatico
    WinHttpSetTimeouts(s.0, 5000, 5000, 5000, 5000);
    let c = asa(WinHttpConnect(s.0, w(servidor).as_ptr(), 443, 0)).ok_or(0u32)?;
    let r = asa(WinHttpOpenRequest(c.0, w("GET").as_ptr(), w(ruta).as_ptr(), null(), null(), null(), 0x80_0000)).ok_or(0u32)?; // WINHTTP_FLAG_SECURE
    if WinHttpSendRequest(r.0, null(), 0, null(), 0, 0, 0) == 0 || WinHttpReceiveResponse(r.0, null_mut()) == 0 {
        return Err(0);
    }
    let (mut codigo, mut tam) = (0u32, 4u32);
    // Codigo de estado, como numero.
    if WinHttpQueryHeaders(r.0, 19 | 0x2000_0000, null(), &mut codigo as *mut u32 as *mut c_void, &mut tam, null_mut()) == 0 || codigo != 200 {
        return Err(codigo);
    }
    let (mut todo, mut b) = (Vec::new(), [0u8; 4096]);
    loop {
        let mut n = 0u32;
        if WinHttpReadData(r.0, b.as_mut_ptr() as *mut c_void, b.len() as u32, &mut n) == 0 || todo.len() + n as usize > TOPE {
            return Err(0);
        }
        if n == 0 {
            return String::from_utf8(todo).map_err(|_| 0);
        }
        todo.extend_from_slice(&b[..(n as usize).min(b.len())]);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_entienden_las_respuestas() {
        let j = r#"{"results":[{"id":1,"name":"C\u00f3rdoba","latitude":37.89155,"longitude":-4.77845,"admin1":"[x]}","country":"Espa\u00f1a"}],"generationtime_ms":0.5}"#;
        assert_eq!(leer_ciudad(j), Some(Ciudad { lat: 37.89, lon: -4.78, nombre: "Córdoba, España".into() }));
        assert_eq!(leer_ciudad(r#"{"generationtime_ms":0.5}"#), None);
        let j = r#"{"latitude":4.6,"current_units":{"temperature_2m":"°C"},"current":{"time":"2026-12-22T08:00","temperature_2m":-1.5,"weather_code":61,"is_day":0,"apparent_temperature":-3.1,"relative_humidity_2m":81,"wind_speed_10m":9.4},"daily_units":{"temperature_2m_max":"°C"},"daily":{"time":["2026-12-22"],"temperature_2m_max":[21.0],"temperature_2m_min":[12.25]}}"#;
        assert_eq!(leer_tiempo(j), Some(Tiempo { grados: -1.5, max: 21.0, min: 12.25, codigo: 61, dia: false, sensacion: -3.1, humedad: 81.0, viento: 9.4 }));
    }

    #[test]
    fn los_emojis_no_se_pierden() {
        let de = |j: &str| cadena(&format!("{{\"t\":\"{j}\"}}"), "t");
        assert_eq!(de(r"hola \ud83d\ude0a adi\u00f3s").as_deref(), Some("hola \u{1F60A} adiós"));
        assert_eq!(de(r"\ud83d\ude0a\ud83d\ude0a").as_deref(), Some("\u{1F60A}\u{1F60A}"));
        // Medio emoji suelto: un espacio, y lo que sigue se conserva.
        assert_eq!(de(r"a\ud83db \ud83d\u00f3 \ude0a \ud83d\n").as_deref(), Some("a b  ó     "));
        assert_eq!((de(r"\ud83d\ude"), de(r"\ud83")), (None, None));
    }

    #[test]
    fn una_respuesta_rara_no_da_nada() {
        for j in ["", "{", "\"current\":", "\"current\":{\"temperature_2m\":", "{\"current\":5,\"daily\":[]}", "{\"results\":[}]", "{\"results\":[{\"name\":\"\\", "{\"current\":{\"temperature_2m\":1e999,\"weather_code\":1},\"daily\":{}}"] {
            assert!(leer_tiempo(j).is_none() && leer_ciudad(j).is_none(), "{j}");
        }
        assert!(Ciudad::de_texto("200;0;x").is_none() && Ciudad::de_texto("NaN;0;x").is_none() && Ciudad::de_texto("1;2;").is_none());
    }

    #[test]
    fn la_ciudad_no_puede_cambiar_la_consulta() {
        assert_eq!(para_url("São a&b=1/#"), "S%C3%A3o%20a%26b%3D1%2F%23");
    }

    #[test]
    fn cada_codigo_tiene_nombre_e_icono() {
        assert_eq!((que(0, true).1, que(0, false).1, que(63, true).0, que(96, true).0), (33, 34, "Lluvia", "Tormenta"));
        assert!((0..1000).all(|c| (33..40).contains(&que(c, true).1)));
    }

    /// Consulta real con una ciudad cualquiera: `cargo test --release -- --ignored --nocapture clima_real`
    #[test]
    #[ignore = "usa internet"]
    fn clima_real() {
        let c = buscar("París", "es").expect("sin conexion").expect("ciudad");
        println!("{c:?} {:?}", leer(&c));
        assert!((c.lat - 48.85).abs() < 0.1 && leer(&c).is_some());
        assert_eq!(buscar("zzqxqzzx", "es"), Some(None));
    }
}
