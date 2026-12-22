//! Traductor de la isla. Viene apagado: al encenderlo, lo que se escribe o se pega en el va por HTTPS a MyMemory
//! (`api.mymemory.translated.net`, gratuito y sin cuenta, con un cupo diario), que guarda lo que recibe. Lo que llega se
//! trata como dato ajeno. El texto y lo ya traducido viven solo en memoria.
//! Se traduce frase a frase: al seguir escribiendo solo viaja la frase que cambio, y el cupo dura mucho mas.

use crate::clima::{cadena, dentro, para_url, pedir_o_codigo};
use crate::ortografia::{self, Revisor};
use std::sync::Mutex;

/// Letras que caben en el cuadro.
pub const MAX_TEXTO: usize = 900;
/// El servicio admite 500 bytes por consulta.
const MAX_TRAMO: usize = 480;
const MAX_CACHE: usize = 80;

/// Idiomas disponibles: `(codigo, nombre)`. El primero solo sirve de origen.
pub const IDIOMAS: [(&str, &str); 7] = [("auto", "Detectar"), ("es", "Español"), ("en", "English"), ("pt", "Português"), ("fr", "Français"), ("de", "Deutsch"), ("ja", "日本語")];

#[derive(Clone, PartialEq, Debug)]
pub struct Resultado {
    pub texto: String,
    pub detectado: Option<String>,
    /// Lo que se tradujo, si antes hubo que ponerlo en limpio.
    pub entendido: Option<String>,
    /// A que idioma se tradujo: no es el pedido si el texto ya estaba en el.
    pub destino: String,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fallo {
    Conexion,
    Cupo,
    /// El texto ya esta en el idioma pedido.
    Mismo,
    Servicio,
}

impl Fallo {
    pub fn texto(self) -> &'static str {
        match self {
            Fallo::Conexion => "Sin conexión para traducir",
            Fallo::Cupo => "Se acabó el cupo gratuito de hoy",
            Fallo::Mismo => "El texto ya está en ese idioma",
            Fallo::Servicio => "El servicio no pudo traducirlo",
        }
    }
}

/// Parte principal de un codigo: `en-US` -> `en`.
fn base(codigo: &str) -> String {
    codigo.split(['-', '_']).next().unwrap_or(codigo).to_ascii_lowercase()
}

/// Lugar en `IDIOMAS` de un codigo.
pub fn indice(codigo: &str) -> Option<u8> {
    let b = base(codigo);
    IDIOMAS.iter().position(|(c, _)| *c == b).map(|i| i as u8)
}

/// Nombre legible de un codigo de idioma (`en-US` -> `English`).
pub fn nombre(codigo: &str) -> &str {
    indice(codigo).map_or(codigo, |i| IDIOMAS[i as usize].1)
}

/// A donde traducir lo que ya esta en el idioma de destino.
fn alternativa(destino: &str) -> &'static str {
    if base(destino) == "en" { "es" } else { "en" }
}

fn sin_entidades(s: &str) -> String {
    [("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&#39;", "'"), ("&apos;", "'"), ("&#10;", " "), ("&amp;", "&")].iter().fold(s.to_string(), |t, (a, b)| t.replace(a, b))
}

/// Frases del texto, cada una con los espacios que la siguen, de `MAX_TRAMO` bytes como mucho. Unidas dan el texto entero.
fn tramos(t: &str) -> Vec<&str> {
    let mut v = Vec::new();
    let (mut ini, mut fin_frase, mut hueco) = (0, false, None);
    for (i, c) in t.char_indices() {
        if !c.is_whitespace() && (fin_frase || t[ini..i].ends_with('\n')) && t[..i].ends_with(|a: char| a.is_whitespace() || "。！？".contains(a)) {
            v.push(&t[ini..i]);
            (ini, hueco) = (i, None);
        }
        if i + c.len_utf8() - ini > MAX_TRAMO {
            let corte = hueco.filter(|h| *h > ini).unwrap_or(i);
            v.push(&t[ini..corte]);
            (ini, hueco) = (corte, None);
        }
        if c.is_whitespace() {
            hueco = Some(i + c.len_utf8());
        } else {
            fin_frase = ".!?…。！？".contains(c);
        }
    }
    if ini < t.len() {
        v.push(&t[ini..]);
    }
    v
}

#[derive(PartialEq, Debug)]
enum Respuesta {
    Bien(String, Option<String>),
    /// Supo el idioma pero no tradujo: hay que decirselo.
    SoloIdioma(String),
    Mal(Fallo),
}

/// El servicio contesta 200 aunque falle, con el error en el sitio de la traduccion: se mira su propio estado.
fn interpretar(json: &str) -> Respuesta {
    let valor = |clave: &str| {
        let i = json.find(&format!("\"{clave}\":"))? + clave.len() + 3;
        Some(json[i..].trim_start().trim_start_matches('"'))
    };
    let Some(datos) = dentro(json, "responseData") else { return Respuesta::Mal(Fallo::Servicio) };
    let texto = cadena(datos, "translatedText").map(|t| sin_entidades(t.trim())).unwrap_or_default();
    let estado: String = valor("responseStatus").unwrap_or("").chars().take_while(|c| c.is_ascii_digit()).collect();
    if estado == "429" || valor("quotaFinished").map_or(false, |v| v.starts_with("true")) || texto.starts_with("MYMEMORY WARNING") {
        return Respuesta::Mal(Fallo::Cupo);
    }
    if estado != "200" {
        return Respuesta::Mal(if texto.contains("DISTINCT LANGUAGES") { Fallo::Mismo } else { Fallo::Servicio });
    }
    let idioma = cadena(datos, "detectedLanguage").map(|d| d.trim().to_string()).filter(|d| (2..=12).contains(&d.len()) && d.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') && !d.to_ascii_lowercase().starts_with("auto"));
    match (texto.is_empty(), idioma) {
        (false, i) => Respuesta::Bien(texto, i),
        (true, Some(i)) => Respuesta::SoloIdioma(i),
        _ => Respuesta::Mal(Fallo::Servicio),
    }
}

/// Quien trae la respuesta a (frase, par de idiomas). Se cambia en las pruebas.
type Traer<'a> = &'a dyn Fn(&str, &str) -> Result<String, Fallo>;

/// `onlyprivate` deja fuera las frases que aporta cualquiera (para «hola» en portugues ofrecian «por favor») y queda
/// solo la traduccion automatica.
fn ruta(frase: &str, par: &str) -> String {
    format!("/get?mt=1&onlyprivate=1&q={}&langpair={}", para_url(frase), para_url(par))
}

fn de_internet(frase: &str, par: &str) -> Result<String, Fallo> {
    unsafe { pedir_o_codigo("api.mymemory.translated.net", &ruta(frase, par)) }.map_err(|c| match c {
        0 => Fallo::Conexion,
        429 => Fallo::Cupo,
        _ => Fallo::Servicio,
    })
}

type Clave = (String, String, String);

/// Lo ultimo traducido: `(frase, origen, destino)` -> `(traduccion, idioma detectado)`.
#[derive(Default)]
pub struct Cache {
    hechas: Vec<(Clave, (String, Option<String>))>,
    /// Se apago el traductor: lo que quedara a medias no envia nada mas.
    pub cerrada: bool,
}

/// Una frase, de la memoria o del servicio.
fn una(frase: &str, origen: &str, destino: &str, cache: &Mutex<Cache>, traer: Traer) -> Result<(String, Option<String>), Fallo> {
    if origen != "auto" && base(origen) == base(destino) {
        return Err(Fallo::Mismo);
    }
    let clave = (frase.to_string(), origen.to_string(), destino.to_string());
    {
        let c = cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, r)) = c.hechas.iter().find(|(k, _)| *k == clave) {
            return Ok(r.clone());
        }
        if c.cerrada {
            return Err(Fallo::Conexion);
        }
    }
    let r = match interpretar(&traer(frase, &format!("{}|{destino}", if origen == "auto" { "Autodetect" } else { origen }))?) {
        Respuesta::Bien(t, i) => (t, i),
        Respuesta::SoloIdioma(i) if origen == "auto" => (una(frase, &i, destino, cache, traer)?.0, Some(i)),
        Respuesta::SoloIdioma(_) => return Err(Fallo::Servicio),
        Respuesta::Mal(f) => return Err(f),
    };
    let mut c = cache.lock().unwrap_or_else(|e| e.into_inner());
    c.hechas.insert(0, (clave, r.clone()));
    c.hechas.truncate(MAX_CACHE);
    Ok(r)
}

/// Traduce por HTTPS. Espera: se llama fuera del hilo de las ventanas. `pista`: idioma ya detectado en lo que se escribia.
pub fn traducir(texto: &str, origen: &str, destino: &str, pista: Option<String>, cache: &Mutex<Cache>) -> Result<Resultado, Fallo> {
    ortografia::con_windows(|r| con(texto, origen, destino, pista, cache, &de_internet, r))
}

#[allow(clippy::too_many_arguments)]
fn con(texto: &str, origen: &str, destino: &str, pista: Option<String>, cache: &Mutex<Cache>, traer: Traer, revisor: Revisor) -> Result<Resultado, Fallo> {
    let v = tramos(texto);
    // Sin saber el idioma no se puede corregir nada.
    let en_limpio = |t: &str, idioma: &str| if idioma == "auto" { None } else { ortografia::limpiar(t, idioma, revisor).filter(|l| l.len() <= MAX_TRAMO) };
    let (mut origen, mut destino) = (origen.to_string(), destino.to_string());
    let (mut guia, mut detectado) = (("", String::new()), None);
    if origen == "auto" {
        // La frase mas larga dice en que idioma esta el resto: una palabra suelta engana.
        let g = v.iter().map(|t| t.trim()).max_by_key(|t| t.len()).unwrap_or("");
        let de = pista.unwrap_or(origen);
        let limpio = en_limpio(g, &de);
        let pide = limpio.as_deref().unwrap_or(g);
        let r = match una(pide, &de, &destino, cache, traer) {
            Err(Fallo::Mismo) => {
                destino = alternativa(&destino).into();
                una(pide, &de, &destino, cache, traer)?
            }
            r => r?,
        };
        detectado = r.1.or((de != "auto").then_some(de));
        origen = detectado.clone().unwrap_or("auto".into());
        // Recien sabido el idioma: si habia algo que corregir, se deja para el repaso de abajo.
        if limpio.is_some() || base(&origen) == base(&destino) || en_limpio(g, &origen).is_none() {
            guia = (g, r.0);
        }
    }
    let (mut salida, mut entendido, mut corregido) = (String::new(), String::new(), false);
    for t in v {
        let limpio = t.trim();
        let i = t.len() - t.trim_start().len();
        salida.push_str(&t[..i]);
        let mejor = if limpio.is_empty() { None } else { en_limpio(limpio, &origen) };
        corregido |= mejor.is_some();
        let mejor = mejor.as_deref().unwrap_or(limpio);
        entendido.push_str(&t[..i]);
        entendido.push_str(mejor);
        entendido.push_str(&t[i + limpio.len()..]);
        if !limpio.is_empty() && limpio == guia.0 {
            salida.push_str(&guia.1);
        } else if limpio.chars().any(|c| c.is_alphabetic()) {
            salida.push_str(&una(mejor, &origen, &destino, cache, traer)?.0);
        } else {
            salida.push_str(limpio);
        }
        salida.push_str(&t[i + limpio.len()..]);
    }
    Ok(Resultado { texto: salida, detectado, entendido: corregido.then_some(entendido), destino })
}

/// Lo que se pide de una vez: texto, origen y destino.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Encargo {
    pub texto: String,
    pub origen: u8,
    pub destino: u8,
}

/// Lo que hay en la pagina del traductor.
#[derive(Default)]
pub struct Estado {
    /// Lo escrito ahora.
    pub ahora: Encargo,
    /// Lo ultimo que se pidio, para saber si la respuesta sigue valiendo.
    pedido: Option<Encargo>,
    pub esperando: bool,
    pub salida: String,
    pub detectado: Option<String>,
    pub entendido: Option<String>,
    pub fallo: Option<Fallo>,
    pub cache: std::sync::Arc<Mutex<Cache>>,
}

impl Estado {
    pub fn nuevo(destino: u8) -> Estado {
        Estado { ahora: Encargo { destino: destino.clamp(1, IDIOMAS.len() as u8 - 1), ..Default::default() }, ..Default::default() }
    }

    /// Lo siguiente que hay que pedir, si hace falta: solo una consulta a la vez, y ninguna mas tras acabarse el cupo
    /// hasta que se pida a mano.
    pub fn toca(&mut self, a_mano: bool) -> Option<(Encargo, Option<String>)> {
        if self.ahora.texto.trim().chars().count() < 2 {
            (self.salida, self.detectado, self.fallo, self.pedido) = (String::new(), None, None, None);
            return None;
        }
        let repetido = self.pedido.as_ref() == Some(&self.ahora) && self.fallo.is_none();
        if self.esperando || repetido || !a_mano && self.fallo == Some(Fallo::Cupo) {
            return None;
        }
        // Al seguir escribiendo lo mismo, el idioma ya se sabe: no se gasta otra consulta en averiguarlo.
        let sigue = |p: &Encargo| p.origen == 0 && p.texto.chars().count() >= 20 && self.ahora.texto.chars().take(20).eq(p.texto.chars().take(20));
        let pista = self.detectado.clone().filter(|_| self.pedido.as_ref().map_or(false, sigue));
        (self.esperando, self.pedido) = (true, Some(self.ahora.clone()));
        Some((self.ahora.clone(), pista))
    }

    /// Anota la respuesta. true si mientras tanto cambio lo escrito y hay que pedir otra vez.
    pub fn llego(&mut self, de: Encargo, r: Result<Resultado, Fallo>) -> bool {
        self.esperando = false;
        if self.pedido.as_ref() != Some(&de) {
            return self.ahora.texto.trim().chars().count() >= 2; // se borro o se cambio todo: esta ya no vale
        }
        let vigente = self.ahora == de;
        match r {
            Ok(r) => {
                (self.salida, self.detectado, self.entendido, self.fallo) = (r.texto, r.detectado, r.entendido, None);
                if let Some(i) = indice(&r.destino).filter(|i| vigente && *i != de.destino) {
                    self.ahora.destino = i;
                    self.pedido = Some(self.ahora.clone());
                }
            }
            Err(f) => {
                self.fallo = Some(f);
                if vigente {
                    self.salida.clear();
                }
            }
        }
        !vigente
    }

    pub fn otro_origen(&mut self, adelante: bool) {
        self.ahora.origen = girar(self.ahora.origen, 0, adelante);
        if self.ahora.origen == self.ahora.destino {
            self.ahora.origen = girar(self.ahora.origen, 0, adelante);
        }
    }

    pub fn otro_destino(&mut self, adelante: bool) {
        self.ahora.destino = girar(self.ahora.destino, 1, adelante);
        if self.ahora.origen == self.ahora.destino {
            self.ahora.destino = girar(self.ahora.destino, 1, adelante);
        }
    }

    /// Cambia los idiomas y deja la traduccion como texto de partida.
    pub fn intercambiar(&mut self) {
        let era = match self.ahora.origen {
            0 => self.detectado.as_deref().and_then(indice).filter(|i| *i != self.ahora.destino).or(indice(alternativa(IDIOMAS[self.ahora.destino as usize].0))).unwrap_or(1),
            i => i,
        };
        (self.ahora.origen, self.ahora.destino) = (self.ahora.destino, era);
        if !self.salida.is_empty() {
            self.ahora.texto = std::mem::take(&mut self.salida).chars().take(MAX_TEXTO).collect();
        }
        (self.detectado, self.entendido) = (None, None);
    }
}

fn girar(i: u8, primero: u8, adelante: bool) -> u8 {
    let n = IDIOMAS.len() as u8 - primero;
    primero + (i - primero + if adelante { 1 } else { n - 1 }) % n
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::cell::RefCell;

    fn nada(_: &str, _: &str) -> Vec<ortografia::Duda> {
        Vec::new()
    }

    fn bien(t: &str, i: &str) -> String {
        format!(r#"{{"responseData":{{"translatedText":"{t}","match":1,"detectedLanguage":"{i}"}},"quotaFinished":false,"responseDetails":"","responseStatus":200,"matches":[]}}"#)
    }
    /// Contestan asi de verdad (comprobado el 2026-12-22).
    const MISMO: &str = r#"{"responseData":{"translatedText":"PLEASE SELECT TWO DISTINCT LANGUAGES"},"quotaFinished":null,"responseDetails":"PLEASE SELECT TWO DISTINCT LANGUAGES","responseStatus":"403","matches":""}"#;
    const SOLO: &str = r#"{"responseData":{"translatedText":null,"match":null,"detectedLanguage":"es"},"quotaFinished":false,"responseDetails":"","responseStatus":200}"#;

    #[test]
    fn un_error_nunca_se_muestra_como_traduccion() {
        assert_eq!(interpretar(&bien("Hola &amp;lt; adi\\u00f3s", "en-US")), Respuesta::Bien("Hola &lt; adiós".into(), Some("en-US".into())));
        assert_eq!(interpretar(MISMO), Respuesta::Mal(Fallo::Mismo));
        assert_eq!(interpretar(SOLO), Respuesta::SoloIdioma("es".into()));
        assert_eq!(interpretar(&bien("x", "en").replace("quotaFinished\":false", "quotaFinished\":true")), Respuesta::Mal(Fallo::Cupo));
        assert_eq!(interpretar(&bien("MYMEMORY WARNING: YOU USED ALL", "en")), Respuesta::Mal(Fallo::Cupo));
        assert_eq!(interpretar(&MISMO.replace("403", "429")), Respuesta::Mal(Fallo::Cupo));
        assert_eq!(interpretar(&bien("x", "a b/c")), Respuesta::Bien("x".into(), None));
        for j in ["", "no es json", "{}", r#"{"responseData":{"translatedText":""},"responseStatus":200}"#, r#"{"responseData":{"translatedText":"QUERY LENGTH LIMIT EXCEEDED"},"responseStatus":"403"}"#] {
            assert_eq!(interpretar(j), Respuesta::Mal(Fallo::Servicio), "{j}");
        }
    }

    #[test]
    fn no_se_usan_las_frases_que_aporta_cualquiera() {
        let r = ruta("¿Qué & tal?", "es|pt");
        assert!(r.contains("onlyprivate=1") && r.contains("mt=1") && r.contains("langpair=es%7Cpt"), "{r}");
        assert_eq!(r.matches('&').count(), 3, "lo escrito no puede anadir parametros: {r}");
    }

    #[test]
    fn las_frases_unidas_dan_el_texto() {
        let largo = format!("{} fin", "ñandú ".repeat(200));
        for t in ["", "Hola", "Son 3.5 kg. ¿Vale?  Sí!\nOtra línea\n\nfin", "今日は。元気？", &largo, &"é".repeat(700), "   ", "a.\n"] {
            let v = tramos(t);
            assert_eq!(v.concat(), t);
            assert!(v.iter().all(|x| !x.is_empty() && x.len() <= MAX_TRAMO), "{t}");
        }
        assert_eq!(tramos("Son 3.5 kg. ¿Vale?  Sí!\nOtra"), ["Son 3.5 kg. ", "¿Vale?  ", "Sí!\n", "Otra"]);
        assert_eq!(tramos("今日は。元気？").len(), 2);
    }

    #[test]
    fn solo_viaja_la_frase_que_cambia() {
        let (c, pedidas) = (Mutex::new(Cache::default()), RefCell::new(Vec::new()));
        let traer = |f: &str, p: &str| {
            pedidas.borrow_mut().push(format!("{f}|{p}"));
            Ok(bien(&f.to_uppercase(), "en"))
        };
        let r = con("Good morning everyone. How", "auto", "es", None, &c, &traer, &nada).unwrap();
        assert_eq!((r.texto.as_str(), r.detectado.as_deref(), r.destino.as_str()), ("GOOD MORNING EVERYONE. HOW", Some("en"), "es"));
        assert_eq!(pedidas.take(), ["Good morning everyone.|Autodetect|es", "How|en|es"]);
        con("Good morning everyone. How are\n12 !", "auto", "es", None, &c, &traer, &nada).unwrap();
        assert_eq!(pedidas.take(), ["How are|en|es"], "ni lo ya traducido ni las cifras se vuelven a pedir");
        (0..200).for_each(|i| _ = una(&format!("f{i}"), "en", "es", &c, &traer));
        assert_eq!(c.lock().unwrap().hechas.len(), MAX_CACHE);
    }

    #[test]
    fn se_corrige_antes_de_traducir_y_se_cuenta() {
        let (c, pedidas) = (Mutex::new(Cache::default()), RefCell::new(Vec::new()));
        let traer = |f: &str, p: &str| {
            pedidas.borrow_mut().push(format!("{f}|{p}"));
            Ok(bien(&f.to_uppercase(), "es"))
        };
        let r = con("q haces. Todo bien", "es", "en", None, &c, &traer, &nada).unwrap();
        assert_eq!((r.texto.as_str(), r.entendido.as_deref()), ("QUE HACES. TODO BIEN", Some("que haces. Todo bien")));
        assert_eq!(pedidas.take(), ["que haces.|es|en", "Todo bien|es|en"]);
        // Sin idioma elegido, se corrige en cuanto se sabe cual es, y con el idioma ya sabido no se pregunta dos veces.
        let r = con("tmb voy", "auto", "en", None, &c, &traer, &nada).unwrap();
        assert_eq!((r.texto.as_str(), r.entendido.as_deref()), ("TAMBIÉN VOY", Some("también voy")));
        assert_eq!(pedidas.take(), ["tmb voy|Autodetect|en", "también voy|es|en"]);
        con("tmb voy ya", "auto", "en", Some("es".into()), &c, &traer, &nada).unwrap();
        assert_eq!(pedidas.take(), ["también voy ya|es|en"]);
        assert_eq!(con("todo bien aqui", "es", "en", None, &c, &traer, &nada).unwrap().entendido, None);
    }

    #[test]
    fn al_apagarlo_no_sale_nada_mas() {
        let (c, n) = (Mutex::new(Cache::default()), RefCell::new(0));
        let traer = |f: &str, _: &str| {
            *n.borrow_mut() += 1;
            c.lock().unwrap().cerrada = true; // se apaga con la primera frase en camino
            Ok(bien(f, "en"))
        };
        assert_eq!(con("One thing here. Two things. Three things.", "en", "es", None, &c, &traer, &nada), Err(Fallo::Conexion));
        assert_eq!(n.take(), 1);
    }

    #[test]
    fn un_idioma_detectado_absurdo_no_da_vueltas() {
        let c = Mutex::new(Cache::default());
        for i in ["auto", "AUTO", "Autodetect"] {
            assert_eq!(con("Hola", "auto", "en", None, &c, &|_, _| Ok(SOLO.replace("\"es\"", &format!("\"{i}\""))), &nada), Err(Fallo::Servicio));
        }
    }

    #[test]
    fn lo_que_ya_esta_en_ese_idioma_va_al_otro() {
        let c = Mutex::new(Cache::default());
        let traer = |_: &str, p: &str| Ok(match p {
            "Autodetect|es" => MISMO.to_string(),
            "Autodetect|en" => SOLO.to_string(),
            "es|en" => bien("Good morning", ""),
            _ => panic!("{p}"),
        });
        let r = con("Buenos días", "auto", "es", None, &c, &traer, &nada).unwrap();
        assert_eq!((r.texto.as_str(), r.detectado.as_deref(), r.destino.as_str()), ("Good morning", Some("es"), "en"));
        assert_eq!(con("Hola", "es", "es", None, &c, &traer, &nada), Err(Fallo::Mismo));
        assert_eq!(con("Hola", "auto", "es", None, &c, &|_, _| Err(Fallo::Conexion), &nada), Err(Fallo::Conexion));
    }

    #[test]
    fn se_traduce_mientras_se_escribe_sin_pedir_de_mas() {
        let mut e = Estado::nuevo(0);
        assert_eq!(e.ahora.destino, 1);
        e.ahora.texto = "a".into();
        assert!(e.toca(false).is_none());
        e.ahora.texto = "This is a long enough".into();
        let (p, pista) = e.toca(false).unwrap();
        assert!(pista.is_none() && e.toca(true).is_none(), "una consulta a la vez");
        e.ahora.texto.push_str(" sentence");
        let ok = |t: &str, d: &str| Ok(Resultado { texto: t.into(), entendido: None, detectado: Some("en".into()), destino: d.into() });
        assert!(e.llego(p, ok("Esto es", "es")), "cambio mientras tanto: hay que volver a pedir");
        assert_eq!(e.salida, "Esto es");
        let (p, pista) = e.toca(false).unwrap();
        assert_eq!(pista.as_deref(), Some("en"));
        assert!(!e.llego(p, ok("Esto es una frase", "es")) && e.toca(false).is_none() && e.toca(true).is_none());
        // Cambia solo de destino cuando el texto ya estaba en el.
        e.ahora.texto = "Buenos días a todos".into();
        let (p, _) = e.toca(false).unwrap();
        assert!(!e.llego(p, ok("Good morning", "en")));
        assert_eq!((IDIOMAS[e.ahora.destino as usize].0, e.toca(false)), ("en", None));
        // Una respuesta que llega tras borrarlo todo no reaparece.
        e.ahora.texto = "otra cosa".into();
        let (p, _) = e.toca(false).unwrap();
        e.ahora.texto.clear();
        assert!(e.toca(false).is_none() && !e.llego(p, ok("something", "en")) && e.salida.is_empty());
        // Sin cupo no insiste sola.
        e.ahora.texto = "otra cosa".into();
        let (p, _) = e.toca(false).unwrap();
        e.llego(p, Err(Fallo::Cupo));
        e.ahora.texto.push('s');
        assert!(e.toca(false).is_none() && e.toca(true).is_some());
    }

    #[test]
    fn los_idiomas_giran_y_nunca_coinciden() {
        let mut e = Estado::nuevo(1);
        for i in 0..60 {
            if i % 3 == 0 { e.otro_origen(i % 2 == 0) } else { e.otro_destino(i % 2 == 0) }
            assert!(e.ahora.origen != e.ahora.destino && e.ahora.destino > 0 && (e.ahora.destino as usize) < IDIOMAS.len());
        }
        let mut e = Estado::nuevo(1);
        (e.salida, e.detectado) = ("Hola".into(), Some("en-US".into()));
        e.intercambiar();
        assert_eq!((e.ahora.origen, e.ahora.destino, e.ahora.texto.as_str()), (1, 2, "Hola"));
        assert_eq!((nombre("en-US"), nombre("xx")), ("English", "xx"));
    }

    /// Contra el servicio de verdad, con frases de ejemplo: `cargo test --release -- --ignored --nocapture traduce_de_verdad`
    #[test]
    #[ignore = "usa internet"]
    fn traduce_de_verdad() {
        let c = Mutex::new(Cache::default());
        for (t, o, d, bien) in [("hola", "es", "pt", "olá"), ("buenas noches", "es", "pt", "boa noite"), ("The train leaves at noon.", "en", "es", "mediodía"), ("gracias", "auto", "en", "thank"), ("Donde tan los aiko", "es", "en", "aiko"), ("donde esta la caza de kenji", "auto", "en", "kenji"), ("aiko dise que no puede", "es", "en", "aiko"), ("q haces kenji", "es", "en", "kenji"), ("tmb voy xq kiero", "auto", "pt", "também"), ("were is my frend kenji", "en", "es", "kenji")] {
            let r = traducir(t, o, d, None, &c).unwrap();
            println!("{t} -> {:?} -> {}", r.entendido, r.texto);
            assert!(r.texto.to_lowercase().contains(bien), "{t} -> {}", r.texto);
        }
        for (t, o, d) in [("The meeting starts at five. Bring the documents, please.", "auto", "es"), ("Buenos días a todos", "auto", "es"), ("Bom dia", "pt", "ja")] {
            println!("{t} -> {:?}", traducir(t, o, d, None, &c));
        }
    }
}
