//! Pone en limpio una frase antes de traducirla: tildes, letras que suenan igual, abreviaturas de chat y nombres propios.
//! Todo ocurre en el equipo, con el corrector que trae Windows; si no esta el del idioma, solo se usa la lista de aqui.
//! Es prudente a proposito: ante una palabra desconocida (un juego, un apodo) no se inventa otra, se deja como esta.

use crate::com::*;
use crate::win::*;
use std::ffi::c_void;
use std::ptr::null_mut;

/// Palabra que el corrector no conoce.
#[derive(Clone, Default, Debug)]
pub struct Duda {
    pub palabra: String,
    /// El cambio que Windows da por seguro.
    pub segura: Option<String>,
    pub ideas: Vec<String>,
}

/// Quien dice que palabras de una frase estan mal en un idioma. Se cambia en las pruebas.
pub type Revisor<'a> = &'a dyn Fn(&str, &str) -> Vec<Duda>;

/// Como se escribe en los chats. Solo lo que no es otra palabra del espanol.
const CHAT: [(&str, &str); 18] = [
    ("q", "que"), ("k", "que"), ("xq", "porque"), ("pq", "porque"), ("xk", "porque"), ("tmb", "también"), ("tbn", "también"), ("tb", "también"), ("dnd", "donde"),
    ("toy", "estoy"), ("tas", "estás"), ("ta", "está"), ("tamos", "estamos"), ("inglish", "inglés"), ("bn", "bien"), ("msj", "mensaje"), ("grax", "gracias"), ("finde", "fin de semana"),
];

/// Lo que sigue a «donde» cuando es una pregunta y no «donde vivo hace frio».
const TRAS_DONDE: [&str; 14] = ["esta", "estan", "estas", "es", "son", "queda", "quedan", "vive", "vives", "viven", "vas", "va", "puedo", "hay"];

fn sin_tilde(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ã' => 'a',
        'é' | 'è' | 'ê' => 'e',
        'í' | 'ì' | 'î' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ñ' => 'n',
        c => c,
    }
}

/// Entre dos que suenan igual (hermano y hermanó) gana la que anade menos marcas.
fn tildes(p: &str) -> usize {
    p.to_lowercase().chars().filter(|c| sin_tilde(*c) != *c).count()
}

fn llana(p: &str) -> String {
    p.to_lowercase().chars().map(sin_tilde).collect()
}

/// Como suena en espanol: dos palabras con el mismo sonido son la misma mal escrita (biene y viene, yama y llama).
fn sonido(p: &str) -> String {
    let v: Vec<char> = llana(p).chars().collect();
    let (mut r, mut i) = (String::new(), 0);
    while i < v.len() {
        let (c, sig) = (v[i], v.get(i + 1).copied().unwrap_or(' '));
        let suave = |c: char| c == 'e' || c == 'i';
        let tras = v.get(i + 2).copied().unwrap_or(' ');
        let (letra, salta) = match c {
            'c' if sig == 'h' => ('C', 2),
            'l' if sig == 'l' => ('y', 2),
            'q' if sig == 'u' && suave(tras) => ('k', 2),
            'g' if sig == 'u' && suave(tras) => ('g', 2),
            'g' if suave(sig) => ('j', 1),
            'c' if suave(sig) => ('s', 1),
            'c' | 'q' => ('k', 1),
            'z' => ('s', 1),
            'v' => ('b', 1),
            'h' => (' ', 1),
            c => (c, 1),
        };
        if letra != ' ' {
            r.push(letra);
        }
        i += salta;
    }
    r
}

/// true si de una a otra solo cambia, sobra o falta una letra.
fn casi(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let ini = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let fin = a[ini..].iter().rev().zip(b[ini..].iter().rev()).take_while(|(x, y)| x == y).count();
    a.len().max(b.len()) - ini - fin <= 1
}

fn con_mayuscula(p: &str) -> String {
    let mut c = p.chars();
    c.next().map_or(String::new(), |x| x.to_uppercase().chain(c).collect())
}

/// La palabra en limpio, o None si se queda como esta.
fn palabra(p: &str, antes: &str, es: bool, dudas: &[Duda]) -> Option<String> {
    if p.chars().skip(usize::from(antes.is_empty())).any(char::is_uppercase) {
        return None; // un nombre o unas siglas: tal cual
    }
    let baja = p.to_lowercase();
    let buena = if es && baja == "tan" && ["donde", "como"].contains(&llana(antes).as_str()) {
        Some("están".to_string())
    } else if es && baja == "esta" && llana(antes) == "donde" {
        Some("está".to_string())
    } else if let Some((_, b)) = CHAT.iter().filter(|_| es).find(|(m, _)| *m == baja) {
        Some(b.to_string())
    } else {
        let d = dudas.iter().find(|d| d.palabra == p)?;
        let suena = sonido(p);
        d.segura.clone().or_else(|| d.ideas.iter().filter(|i| es && !i.contains(' ') && sonido(i) == suena).min_by_key(|i| tildes(i)).cloned()).or_else(|| {
            // Se parece a un nombre: es un nombre que el corrector no conoce.
            let nombre = d.ideas.iter().any(|i| i.starts_with(char::is_uppercase) && casi(&llana(i), &llana(p)));
            nombre.then(|| con_mayuscula(p))
        })
    }?;
    let buena = if p.starts_with(char::is_uppercase) { con_mayuscula(&buena) } else { buena };
    (buena != p).then_some(buena)
}

/// La frase en limpio, o None si no habia nada que cambiar.
pub fn limpiar(frase: &str, idioma: &str, revisor: Revisor) -> Option<String> {
    let es = idioma.split('-').next() == Some("es");
    let dudas = revisor(frase, idioma);
    let (mut sale, mut antes, mut resto) = (String::new(), String::new(), frase);
    let (mut cambio, mut cuantas, mut pregunta) = (false, 0, false);
    while let Some(c) = resto.chars().next() {
        let letras = c.is_alphanumeric();
        let fin = resto.char_indices().find(|(_, c)| c.is_alphanumeric() != letras).map_or(resto.len(), |(i, _)| i);
        let (p, sigue) = resto.split_at(fin);
        // Lo que va pegado a otros signos es una direccion, un correo o un archivo: no se toca.
        let suelta = !sale.ends_with(|c: char| !c.is_whitespace() && !"¿¡(«\"".contains(c)) && !sigue.trim_start_matches(['.', ',', ';', ':', '!', '?', ')', '»', '"', '…']).starts_with(|c: char| !c.is_whitespace());
        match palabra(p, &antes, es, &dudas).filter(|_| letras && suelta) {
            Some(b) => {
                sale.push_str(&b);
                cambio = true;
            }
            None => sale.push_str(p),
        }
        if letras {
            cuantas += 1;
            let ya = sale.split_whitespace().last().unwrap_or("");
            pregunta |= cuantas == 2 && llana(&antes) == "donde" && TRAS_DONDE.contains(&llana(ya).as_str());
            antes = ya.to_string();
        }
        resto = sigue;
    }
    if es && pregunta && cuantas <= 8 && sale.chars().all(|c| c.is_alphanumeric() || c == ' ') {
        sale = format!("¿Dónde{}?", sale.trim().chars().skip(5).collect::<String>());
        cambio = true;
    }
    cambio.then_some(sale)
}

const CLSID_FABRICA: Guid = Guid(0x7AB36653, 0x1796, 0x484B, [0xBD, 0xFA, 0xE7, 0x4F, 0x1D, 0xB7, 0xC1, 0xDC]);
const IID_FABRICA: Guid = Guid(0x8E018A9D, 0x2415, 0x4677, [0xBF, 0x08, 0x79, 0x4E, 0xA6, 0x1F, 0x94, 0xBB]);

/// El corrector de Windows para un idioma. Se crea y se usa en el mismo hilo.
struct Corrector(Com);

impl Corrector {
    unsafe fn nuevo(idioma: &str) -> Option<Corrector> {
        let fabrica = crear(&CLSID_FABRICA, &IID_FABRICA, 1)?;
        let variantes: &[&str] = match idioma.split('-').next().unwrap_or("") {
            "es" => &["es-ES", "es-MX"],
            "en" => &["en-US", "en-GB"],
            "pt" => &["pt-BR", "pt-PT"],
            "fr" => &["fr-FR"],
            "de" => &["de-DE"],
            _ => return None,
        };
        let abre: unsafe extern "system" fn(Obj, *const u16, *mut Obj) -> i32 = std::mem::transmute(metodo(fabrica.0, 5)); // CreateSpellChecker
        variantes.iter().find_map(|v| {
            let mut p: Obj = null_mut();
            obj(abre(fabrica.0, w(v).as_ptr(), &mut p), p).map(Corrector)
        })
    }

    /// (donde empieza, cuanto ocupa, cambio seguro) de cada palabra desconocida, en letras de 16 bits.
    unsafe fn errores(&self, frase: &str) -> Vec<(usize, usize, Option<String>)> {
        let mut lista: Obj = null_mut();
        let mira: unsafe extern "system" fn(Obj, *const u16, *mut Obj) -> i32 = std::mem::transmute(metodo(self.0 .0, 4)); // Check
        let Some(lista) = obj(mira(self.0 .0, w(frase).as_ptr(), &mut lista), lista) else { return Vec::new() };
        let sigue: unsafe extern "system" fn(Obj, *mut Obj) -> i32 = std::mem::transmute(metodo(lista.0, 3));
        let mut v = Vec::new();
        while v.len() < 60 {
            let mut e: Obj = null_mut();
            let Some(e) = obj(sigue(lista.0, &mut e), e) else { break };
            let numero = |i: usize| {
                let mut n = 0u32;
                let f: unsafe extern "system" fn(Obj, *mut u32) -> i32 = std::mem::transmute(metodo(e.0, i));
                (f(e.0, &mut n) >= 0).then_some(n)
            };
            let (Some(ini), Some(largo), Some(que)) = (numero(3), numero(4), numero(5)) else { continue };
            let mut t: *mut u16 = null_mut();
            let cambio: unsafe extern "system" fn(Obj, *mut *mut u16) -> i32 = std::mem::transmute(metodo(e.0, 6));
            let seguro = (que == 2 && cambio(e.0, &mut t) >= 0).then(|| tomar(t)).flatten(); // 2: sustituir
            v.push((ini as usize, largo as usize, seguro));
        }
        v
    }

    unsafe fn ideas(&self, palabra: &str) -> Vec<String> {
        let mut lista: Obj = null_mut();
        let pide: unsafe extern "system" fn(Obj, *const u16, *mut Obj) -> i32 = std::mem::transmute(metodo(self.0 .0, 5)); // Suggest
        let Some(lista) = obj(pide(self.0 .0, w(palabra).as_ptr(), &mut lista), lista) else { return Vec::new() };
        let sigue: unsafe extern "system" fn(Obj, u32, *mut *mut u16, *mut u32) -> i32 = std::mem::transmute(metodo(lista.0, 3));
        let mut v = Vec::new();
        while v.len() < 12 {
            let (mut t, mut n): (*mut u16, u32) = (null_mut(), 0);
            if sigue(lista.0, 1, &mut t, &mut n) != 0 || n == 0 {
                break;
            }
            v.extend(tomar(t));
        }
        // La hache que falta al principio no siempre la propone.
        let con_h = format!("h{palabra}");
        if self.errores(&con_h).is_empty() {
            v.push(con_h);
        }
        v
    }
}

/// Texto que Windows entrega y hay que devolver.
unsafe fn tomar(p: *mut u16) -> Option<String> {
    if p.is_null() {
        return None;
    }
    let n = (0..200).take_while(|i| *p.add(*i) != 0).count();
    let t = String::from_utf16_lossy(std::slice::from_raw_parts(p, n));
    CoTaskMemFree(p as *mut c_void);
    (!t.is_empty()).then_some(t)
}

/// Llama a `f` con el corrector de Windows. Se llama fuera del hilo de las ventanas.
pub fn con_windows<R>(f: impl FnOnce(Revisor) -> R) -> R {
    let com = unsafe { CoInitializeEx(null_mut(), 0) } >= 0;
    let r = {
        let abierto: std::cell::RefCell<Option<(String, Option<Corrector>)>> = Default::default();
        f(&|frase, idioma| unsafe {
            let mut a = abierto.borrow_mut();
            if a.as_ref().map_or(true, |(i, _)| i != idioma) {
                *a = Some((idioma.to_string(), Corrector::nuevo(idioma)));
            }
            let Some((_, Some(c))) = a.as_ref() else { return Vec::new() };
            let u: Vec<u16> = frase.encode_utf16().collect();
            let trozo = |i: usize, n: usize| u.get(i..i.checked_add(n)?).map(String::from_utf16_lossy);
            c.errores(frase).into_iter().filter_map(|(i, n, segura)| {
                let palabra = trozo(i, n)?;
                Some(Duda { ideas: c.ideas(&palabra), palabra, segura })
            }).collect()
        })
    };
    if com {
        unsafe { CoUninitialize() };
    }
    r
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Lo que propone el corrector de Windows de verdad (apuntado el 2026-12-22).
    fn de_muestra(frase: &str, _: &str) -> Vec<Duda> {
        [("inglish", "inglés ingles inglesa"), ("aiko", "Aiko Akio Aiki"), ("kenji", "Kenyi Benji Genji Kenia"), ("biene", "viene"), ("estan", "están"), ("yama", "llama yame yema"), ("ermano", "remano hermanó hermano"), ("contrasena", "contraseña contraseñas"), ("roblox", "roblo robló robles"), ("adrian", "Adrian Adrián")]
            .iter().filter(|(p, _)| frase.split(|c: char| !c.is_alphanumeric()).any(|x| x == *p))
            .map(|(p, i)| Duda { palabra: p.to_string(), segura: None, ideas: i.split(' ').map(String::from).collect() }).collect()
    }
    fn limpia(f: &str) -> String {
        limpiar(f, "es", &de_muestra).unwrap_or(f.into())
    }

    #[test]
    fn corrige_lo_que_suena_igual_y_reconoce_nombres() {
        for (mal, bien) in [
            ("Donde tan los aiko", "¿Dónde están los Aiko?"),
            ("donde estan los libros", "¿Dónde están los libros?"),
            ("donde esta kenji", "¿Dónde está Kenji?"),
            ("como se yama tu ermano", "como se llama tu hermano"),
            ("quiero aprender inglish", "quiero aprender inglés"),
            ("kenji no biene, q haces?", "Kenji no viene, que haces?"),
            ("la contrasena", "la contraseña"),
            ("toy en casa de adrian", "estoy en casa de Adrian"),
        ] {
            assert_eq!(limpia(mal), bien);
        }
    }

    #[test]
    fn no_toca_lo_que_no_sabe() {
        for t in ["", "   ", "vamos a jugar roblox", "Hola Aiko", "donde vivo hace frio", "es tan alto", "mira kenji.com/q y aiko@correo.com", "C:\\aiko\\q.txt", "TB y PQ", "今日は", "😀 q"] {
            let esperado = if t.ends_with("😀 q") { "😀 que" } else { t };
            assert_eq!(limpia(t), esperado);
        }
        assert_eq!(limpiar("q tb kenji", "en", &de_muestra).as_deref(), Some("q tb Kenji"), "la lista de chat es solo del espanol");
    }

    /// Con el corrector de este equipo: `cargo test --release -- --ignored --nocapture limpia_de_verdad`
    #[test]
    #[ignore = "depende de los idiomas de Windows"]
    fn limpia_de_verdad() {
        con_windows(|r| {
            for f in ["Donde tan los aiko", "donde estan los libros marco", "ayer hable con kenji y me dijo que no biene", "como se yama tu ermano", "no entiendo porqe ase eso", "vamos a jugar roblox con kenji", "ola wey q tal", "tengo ambre, vamos a zenar", "la exselente jente de peru", "se me olbido la contrasena del wifi", "jajaja nose bro", "pasame el link del discord porfa"] {
                let a = std::time::Instant::now();
                let l = limpiar(f, "es", r);
                println!("{f} -> {l:?} {} ms", a.elapsed().as_millis());
            }
            println!("{:?}", limpiar("were is my frend kenji and teh dog", "en", r));
        });
    }
}
