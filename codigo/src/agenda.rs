//! Fechas, recordatorios y temporizador. Los recordatorios y la ciudad del clima se guardan en `centro.txt`, junto a los
//! ajustes, en texto que se puede leer y corregir a mano. Todo en hora local y sin salir del equipo.

use crate::clima::Ciudad;
use crate::win::*;

/// Recordatorios y letras de cada uno: el archivo se lee entero, asi que no puede crecer sin fin.
pub const MAXIMO: usize = 200;
pub const LETRAS: usize = 120;
pub const DIA: i64 = 1440;

/// Dias desde el 1 de enero de 1970 (calendario gregoriano).
pub fn dia_de(a: i64, m: i64, d: i64) -> i64 {
    let a = a - (m <= 2) as i64;
    let siglo = a.div_euclid(400);
    let resto = a.rem_euclid(400);
    let del_anio = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    siglo * 146_097 + resto * 365 + resto / 4 - resto / 100 + del_anio - 719_468
}

/// Anio, mes y dia del mes.
pub fn fecha_de(dia: i64) -> (i64, i64, i64) {
    let z = dia + 719_468;
    let siglo = z.div_euclid(146_097);
    let e = z.rem_euclid(146_097);
    let a = (e - e / 1460 + e / 36_524 - e / 146_096) / 365;
    let del_anio = e - (365 * a + a / 4 - a / 100);
    let k = (5 * del_anio + 2) / 153;
    let m = if k < 10 { k + 3 } else { k - 9 };
    (a + siglo * 400 + (m <= 2) as i64, m, del_anio - (153 * k + 2) / 5 + 1)
}

/// 0 lunes, 6 domingo.
pub fn semana(dia: i64) -> i64 {
    (dia + 3).rem_euclid(7)
}

/// Primer dia que se ve en la hoja del mes (seis semanas) si la semana empieza en `primero`.
pub fn hoja(a: i64, m: i64, primero: i64) -> i64 {
    let d = dia_de(a, m, 1);
    d - (semana(d) - primero).rem_euclid(7)
}

/// El mes que queda `n` meses despues.
pub fn otro_mes(a: i64, m: i64, n: i64) -> (i64, i64) {
    let t = a * 12 + m - 1 + n;
    (t.div_euclid(12), t.rem_euclid(12) + 1)
}

#[derive(Clone, PartialEq, Debug)]
pub struct Recordatorio {
    /// Minutos desde 1970, en hora local.
    pub cuando: i64,
    pub texto: String,
}

#[derive(Default)]
pub struct Agenda {
    /// En orden de fecha.
    pub lista: Vec<Recordatorio>,
    pub ciudad: Option<Ciudad>,
    /// Se acepto que el traductor envie lo que se escribe en el.
    pub traductor: bool,
    /// Minuto hasta el que ya se aviso.
    pub avisado: i64,
    /// El archivo existe pero no se pudo leer: no se escribe encima.
    intocable: bool,
}

/// Una sola linea, sin caracteres de control y de largo acotado.
pub fn limpio(t: &str) -> String {
    let t: String = t.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    t.trim().chars().take(LETRAS).collect::<String>().trim_end().to_string()
}

fn cuando(fecha: &str, hora: &str) -> Option<i64> {
    let n = |s: Option<&str>| s?.parse::<i64>().ok();
    let (mut f, mut h) = (fecha.split('-'), hora.split(':'));
    let (a, m, d) = (n(f.next())?, n(f.next())?, n(f.next())?);
    let (hh, mm) = (n(h.next())?, n(h.next())?);
    if !(1970..=9999).contains(&a) || !(1..=12).contains(&m) || !(0..24).contains(&hh) || !(0..60).contains(&mm) {
        return None;
    }
    let dia = dia_de(a, m, d);
    // Un 31 de febrero daria otro dia: se descarta.
    (fecha_de(dia) == (a, m, d)).then_some(dia * DIA + hh * 60 + mm)
}

impl Agenda {
    fn interpretar(t: &str) -> Agenda {
        let mut g = Agenda::default();
        for l in t.trim_start_matches('\u{feff}').lines().map(str::trim) {
            if let Some(c) = l.strip_prefix("ciudad=") {
                g.ciudad = Ciudad::de_texto(c);
                continue;
            }
            if l == "traductor=1" {
                g.traductor = true;
                continue;
            }
            if let Some(n) = l.strip_prefix("avisado=") {
                g.avisado = n.parse().unwrap_or(0);
                continue;
            }
            let mut p = l.splitn(3, ' ');
            if let (Some(f), Some(h), Some(x)) = (p.next(), p.next(), p.next()) {
                if let (Some(cuando), x) = (cuando(f, h), limpio(x)) {
                    if g.lista.len() < MAXIMO && !x.is_empty() {
                        g.lista.push(Recordatorio { cuando, texto: x });
                    }
                }
            }
        }
        g.lista.sort_by_key(|r| r.cuando);
        g
    }

    fn texto(&self) -> String {
        let mut t = self.ciudad.as_ref().map_or(String::new(), |c| format!("ciudad={}\n", c.a_texto()));
        if self.traductor {
            t.push_str("traductor=1\n");
        }
        if self.avisado > 0 {
            t.push_str(&format!("avisado={}\n", self.avisado));
        }
        for r in &self.lista {
            let (a, m, d) = fecha_de(r.cuando.div_euclid(DIA));
            let h = r.cuando.rem_euclid(DIA);
            t.push_str(&format!("{a:04}-{m:02}-{d:02} {:02}:{:02} {}\n", h / 60, h % 60, r.texto));
        }
        t
    }

    fn ruta() -> std::path::PathBuf {
        crate::config::carpeta().join("centro.txt")
    }

    pub fn leer() -> Agenda {
        match std::fs::read(Self::ruta()) {
            Ok(b) if b.len() < 1 << 20 => Self::interpretar(&String::from_utf8_lossy(&b)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Agenda::default(),
            _ => Agenda { intocable: true, ..Default::default() },
        }
    }

    /// false si no se pudo guardar.
    pub fn guardar(&self) -> bool {
        if self.intocable {
            return false;
        }
        let r = Self::ruta();
        let tmp = r.with_extension("txt.tmp");
        let _ = std::fs::create_dir_all(crate::config::carpeta());
        std::fs::write(&tmp, self.texto()).is_ok() && std::fs::rename(&tmp, &r).is_ok()
    }

    /// false si no cabe o no dice nada.
    pub fn anadir(&mut self, cuando: i64, texto: &str) -> bool {
        let texto = limpio(texto);
        if texto.is_empty() || self.lista.len() >= MAXIMO {
            return false;
        }
        let i = self.lista.partition_point(|r| r.cuando <= cuando);
        self.lista.insert(i, Recordatorio { cuando, texto });
        // Si el reloj se atraso (viaje, cambio de hora), «ya avisado hasta» queda en el futuro y este no sonaria.
        self.avisado = self.avisado.min(cuando - 1);
        true
    }

    /// Cuantos tocan ya (tambien los que pasaron con Ascua cerrada): son los primeros de la lista.
    pub fn vencidos(&self, ahora: i64) -> usize {
        self.lista.partition_point(|r| r.cuando <= ahora)
    }

    /// Los que tocan y aun no se avisaron: cada uno sale una sola vez, aunque se quede en la lista hasta que se quite.
    pub fn por_avisar(&mut self, ahora: i64) -> Vec<Recordatorio> {
        let v: Vec<Recordatorio> = self.lista[..self.vencidos(ahora)].iter().filter(|r| r.cuando > self.avisado).cloned().collect();
        if !v.is_empty() {
            self.avisado = ahora;
        }
        v
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Marcha {
    Quieto,
    /// Reloj de Windows (ms) en el que acaba. Cuenta tambien el tiempo con el equipo suspendido.
    Corre(u64),
    /// Lo que quedaba al pausarlo.
    Pausa(u64),
}

pub struct Temporizador {
    pub minutos: u64,
    pub marcha: Marcha,
}

impl Default for Temporizador {
    fn default() -> Self {
        Temporizador { minutos: 25, marcha: Marcha::Quieto }
    }
}

impl Temporizador {
    /// Milisegundos que quedan.
    pub fn resta(&self, ahora: u64) -> u64 {
        match self.marcha {
            Marcha::Quieto => self.minutos * 60_000,
            Marcha::Corre(fin) => fin.saturating_sub(ahora),
            Marcha::Pausa(r) => r,
        }
    }

    /// Empezar, pausar o seguir.
    pub fn pulsar(&mut self, ahora: u64) {
        let r = self.resta(ahora);
        self.marcha = if let Marcha::Corre(_) = self.marcha { Marcha::Pausa(r) } else { Marcha::Corre(ahora + r) };
    }

    /// De 5 en 5 minutos; por debajo de 5, de uno en uno.
    pub fn cambiar(&mut self, mas: bool) {
        let m = self.minutos;
        self.minutos = if mas { if m < 5 { m + 1 } else { (m + 5).min(180) } } else if m <= 5 { m.saturating_sub(1).max(1) } else { m - 5 };
    }

    /// true una sola vez, cuando se cumple el tiempo.
    pub fn acabo(&mut self, ahora: u64) -> bool {
        let si = matches!(self.marcha, Marcha::Corre(fin) if ahora >= fin);
        if si {
            self.marcha = Marcha::Quieto;
        }
        si
    }
}

/// 25:00, 9:05 o 1:30:00. Se redondea hacia arriba: mientras quede algo no se ve 0:00.
pub fn reloj(ms: u64) -> String {
    let s = ms.div_ceil(1000);
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

/// Minutos desde 1970 de este momento, en hora local.
pub fn ahora() -> i64 {
    let mut t = SYSTEMTIME::default();
    unsafe { GetLocalTime(&mut t) }
    dia_de(t.wYear as i64, t.wMonth as i64, t.wDay as i64) * DIA + t.wHour as i64 * 60 + t.wMinute as i64
}

fn de_windows(f: impl FnOnce(*mut u16, i32) -> i32) -> String {
    let mut b = [0u16; 80];
    let n = f(b.as_mut_ptr(), 80);
    String::from_utf16_lossy(&b[..(n.clamp(1, 80) - 1) as usize])
}

/// Fecha con un patron de Windows («dddd», «d MMM»...) en el idioma de Ascua.
pub fn fecha(dia: i64, patron: &str) -> String {
    let (a, m, d) = fecha_de(dia);
    let t = SYSTEMTIME { wYear: a as u16, wMonth: m as u16, wDay: d as u16, ..Default::default() };
    let idioma = ["es", "es", "en", "pt"][crate::idioma::actual() as usize % 4];
    de_windows(|s, n| unsafe { GetDateFormatEx(w(idioma).as_ptr(), 0, &t, w(patron).as_ptr(), s, n, std::ptr::null()) })
}

/// Hora con el formato elegido en Windows (12 o 24 horas).
pub fn hora(minuto: i64) -> String {
    let m = minuto.rem_euclid(DIA);
    let t = SYSTEMTIME { wYear: 2026, wMonth: 1, wDay: 1, wHour: (m / 60) as u16, wMinute: (m % 60) as u16, ..Default::default() };
    de_windows(|s, n| unsafe { GetTimeFormatEx(std::ptr::null(), 2, &t, std::ptr::null(), s, n) })
}

/// Dia en que empieza la semana segun Windows: 0 lunes, 6 domingo.
pub fn primer_dia() -> i64 {
    de_windows(|s, n| unsafe { GetLocaleInfoEx(std::ptr::null(), 0x100C, s, n) }).parse().ok().filter(|d| (0..7).contains(d)).unwrap_or(0)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn con_el_reloj_atrasado_los_recordatorios_suenan_una_vez() {
        let mut g = Agenda::default();
        g.anadir(900, "a las 15:00");
        assert_eq!(g.por_avisar(900).len(), 1);
        g.lista.clear();
        g.anadir(840, "a las 14:00");
        assert_eq!((g.por_avisar(839).len(), g.por_avisar(840).len(), g.por_avisar(841).len()), (0, 1, 0));
        // Sin atrasos, anadir uno no repite los ya avisados.
        g.anadir(1000, "mas tarde");
        assert_eq!((g.por_avisar(850).len(), g.por_avisar(1000).len()), (0, 1));
    }

    #[test]
    fn las_fechas_van_y_vuelven() {
        assert_eq!((dia_de(1970, 1, 1), dia_de(2000, 3, 1), dia_de(2026, 12, 22)), (0, 11_017, 20_809));
        assert_eq!((semana(0), semana(dia_de(2026, 12, 22)), semana(dia_de(2024, 2, 29))), (3, 1, 3));
        let mut d = dia_de(1969, 12, 1);
        while d < dia_de(2101, 1, 1) {
            let (a, m, x) = fecha_de(d);
            assert_eq!(dia_de(a, m, x), d);
            assert_eq!(fecha_de(d + 1).2 == 1, x == dia_de(otro_mes(a, m, 1).0, otro_mes(a, m, 1).1, 1) - dia_de(a, m, 1), "fin de mes {a}-{m}");
            d += 1;
        }
    }

    #[test]
    fn la_hoja_del_mes_empieza_donde_toca() {
        assert_eq!(fecha_de(hoja(2026, 12, 0)), (2026, 11, 30));
        assert_eq!(fecha_de(hoja(2026, 12, 6)), (2026, 11, 29)); // semana desde el domingo
        assert_eq!(fecha_de(hoja(2027, 2, 0)), (2027, 2, 1));
        assert_eq!((otro_mes(2026, 12, 1), otro_mes(2026, 1, -1), otro_mes(2026, 5, -17)), ((2027, 1), (2025, 12), (2024, 12)));
        for (a, m) in (2020..2040).flat_map(|a| (1..=12).map(move |m| (a, m))) {
            let h = hoja(a, m, 0);
            assert!(h <= dia_de(a, m, 1) && h + 42 > dia_de(otro_mes(a, m, 1).0, otro_mes(a, m, 1).1, 1) - 1, "{a}-{m} no cabe");
        }
    }

    #[test]
    fn lo_guardado_se_lee_igual() {
        let mut g = Agenda { ciudad: Some(Ciudad { lat: 37.89, lon: -4.78, nombre: "Córdoba, España".into() }), ..Default::default() };
        let t = dia_de(2026, 12, 24) * DIA + 870;
        assert!(g.anadir(t, "  Comprar\r\nlos regalos ") && g.anadir(t - 5, "antes") && !g.anadir(t, " \n "));
        assert_eq!(g.lista[1].texto, "Comprar  los regalos");
        assert!(g.texto().contains("\n2026-12-24 14:30 Comprar"), "{}", g.texto());
        let h = Agenda::interpretar(&format!("\u{feff}{}", g.texto()));
        assert!(h.lista == g.lista && h.ciudad == g.ciudad);
        assert_eq!((h.vencidos(t - 6), h.vencidos(t - 5), h.vencidos(t)), (0, 1, 2));
        let mut h = h;
        assert_eq!((h.por_avisar(t - 5).len(), h.por_avisar(t - 5).len()), (1, 0));
        let mut k = Agenda::interpretar(&h.texto()); // tras reiniciar Ascua no se repite el primero
        assert_eq!((k.por_avisar(t).len(), k.por_avisar(t + 9).len(), k.lista.len()), (1, 0, 2));
    }

    #[test]
    fn un_archivo_danado_no_rompe_nada() {
        let g = Agenda::interpretar("basura\n2026-02-31 10:00 no existe\n2026-13-01 10:00 x\n2026-01-01 25:00 x\n2026-01-01\n99999999999999999999-1-1 1:1 x\nciudad=;;\n2026-01-01 08:05 bien\n");
        assert_eq!((g.lista.len(), g.ciudad.is_none()), (1, true));
        let muchos = "2026-01-01 08:05 x\n".repeat(MAXIMO + 50);
        let mut g = Agenda::interpretar(&muchos);
        assert!(g.lista.len() == MAXIMO && !g.anadir(0, "otro"));
        assert_eq!(limpio(&"á".repeat(500)).chars().count(), LETRAS);
    }

    #[test]
    fn el_temporizador_para_sigue_y_avisa_una_vez() {
        let mut t = Temporizador::default();
        t.pulsar(1000);
        assert_eq!((t.resta(61_000), t.acabo(61_000)), (24 * 60_000, false));
        t.pulsar(61_000);
        assert_eq!((t.resta(9_999_999), t.acabo(9_999_999)), (24 * 60_000, false)); // en pausa no corre
        t.pulsar(100_000);
        assert!(t.acabo(100_000 + 24 * 60_000) && !t.acabo(u64::MAX) && t.marcha == Marcha::Quieto);
        for _ in 0..60 { t.cambiar(false) }
        assert_eq!(t.minutos, 1);
        for _ in 0..60 { t.cambiar(true) }
        assert_eq!(t.minutos, 180);
        assert_eq!([0, 1, 60_000, 305_000, 5_400_000].map(reloj), ["0:00", "0:01", "1:00", "5:05", "1:30:00"]);
    }
}
