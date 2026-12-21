//! Todo lo que convierte datos del Estado en palabras y cifras legibles.

use crate::lengua::{t, tx};
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// 10300 -> "10,300" (en el Perú la coma separa los miles).
pub fn miles(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// Montos como se dicen en voz alta: "S/ 8,399 millones", "S/ 4.2 millones", "S/ 350 mil".
pub fn soles(v: f64) -> String {
    let a = v.abs();
    let signo = if v < 0.0 { "−" } else { "" };
    if a >= 99_500_000.0 {
        format!("{signo}S/ {} {}", miles((a / 1e6).round() as u64), t("millones"))
    } else if a >= 1_000_000.0 {
        let m = format!("{:.1}", a / 1e6);
        if m == "1.0" {
            format!("{signo}S/ 1 {}", t("millón"))
        } else {
            format!("{signo}S/ {} {}", m.trim_end_matches(".0"), t("millones"))
        }
    } else if a >= 1_000.0 {
        format!("{signo}S/ {} {}", (a / 1e3).round() as u64, t("mil"))
    } else {
        format!("{signo}S/ {}", a.round() as u64)
    }
}

/// Porcentaje entero de `parte` sobre `total`; 0 si no hay total.
pub fn pct(parte: f64, total: f64) -> u32 {
    if total <= 0.0 {
        0
    } else {
        (100.0 * parte / total).round().clamp(0.0, 999.0) as u32
    }
}

pub fn sin_tildes(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'á' | 'Á' => 'a',
            'é' | 'É' => 'e',
            'í' | 'Í' => 'i',
            'ó' | 'Ó' => 'o',
            'ú' | 'Ú' | 'ü' | 'Ü' => 'u',
            c => c,
        })
        .collect::<String>()
        .to_lowercase()
}

/// Repone la tilde de una palabra en minúsculas que los datos oficiales traen sin
/// ella ("construccion," -> "construcción,"). Solo toca casos seguros: las
/// terminaciones -ción, -sión, -logía, -grafía y una lista de palabras frecuentes.
pub fn acentuar(palabra: &str) -> String {
    static LISTA: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    let lista = LISTA.get_or_init(|| include_str!("../static/acentos.txt").lines().filter_map(|l| l.split_once(' ')).collect());
    let Some(ini) = palabra.find(|c: char| c.is_alphabetic()) else { return palabra.to_string() };
    let fin = palabra.rfind(|c: char| c.is_alphabetic()).map(|i| i + palabra[i..].chars().next().map_or(1, char::len_utf8)).unwrap_or(palabra.len());
    let nucleo = &palabra[ini..fin];
    let nuevo = if let Some(v) = lista.get(nucleo) {
        v.to_string()
    } else if nucleo.len() > 5 && (nucleo.ends_with("cion") || nucleo.ends_with("sion")) {
        format!("{}ón", &nucleo[..nucleo.len() - 2])
    } else if nucleo.len() > 6 && (nucleo.ends_with("logia") || nucleo.ends_with("grafia")) {
        format!("{}ía", &nucleo[..nucleo.len() - 2])
    } else {
        return palabra.to_string();
    };
    format!("{}{nuevo}{}", &palabra[..ini], &palabra[fin..])
}

fn mayuscula_inicial(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(p) => p.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// "CERRO COLORADO" -> "Cerro Colorado"; "MARIANO NICOLAS VALCARCEL" -> "Mariano Nicolas Valcarcel".
pub fn titulo(s: &str) -> String {
    titulo_con(s, true)
}

/// Como `titulo`, para nombres de personas y lugares: ahí «ANA» es un nombre, no una sigla.
pub fn nombre_propio(s: &str) -> String {
    titulo_con(s, false)
}

fn titulo_con(s: &str, siglas: bool) -> String {
    const MENORES: [&str; 9] = ["de", "del", "la", "las", "el", "los", "y", "en", "a"];
    // Algunos nombres del MEF traen la «Ñ» como «¥».
    let s = s.replace('¥', "Ñ");
    s.split_whitespace()
        .enumerate()
        .map(|(i, p)| {
            let l = p.to_lowercase();
            let l = acentuar(&l);
            if siglas && es_sigla(p) {
                p.to_string()
            } else if i > 0 && MENORES.contains(&l.as_str()) {
                l
            } else {
                mayuscula_inicial(&l)
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Los portales de contrataciones publican la «Ñ» como «¿» ("COMPA¿IA"):
/// se repone cuando está entre letras.
pub fn reponer_enie(s: &str) -> String {
    let letras: Vec<char> = s.chars().collect();
    letras
        .iter()
        .enumerate()
        .map(|(i, &c)| {
            let entre_letras = i > 0 && i + 1 < letras.len() && letras[i - 1].is_alphabetic() && letras[i + 1].is_alphabetic();
            if c == '¿' && entre_letras {
                'Ñ'
            } else {
                c
            }
        })
        .collect()
}

/// Siglas que deben quedar en mayúsculas dentro de un nombre.
fn es_sigla(p: &str) -> bool {
    const SIGLAS: [&str; 16] = [
        "PSI", "UGEL", "MINSA", "MINEDU", "PRONIED", "ESSALUD", "SEDAPAR", "AUTODEMA", "INIA", "ANA", "UNSA", "COPASA", "SAC", "SA", "EIRL",
        "SAA",
    ];
    // "S.A.C.", "E.I.R.L.": letras sueltas separadas por puntos.
    if p.contains('.') && p.split('.').all(|parte| parte.chars().count() <= 1) {
        return true;
    }
    let letras: String = p.chars().filter(|c| c.is_alphabetic()).collect();
    let sin_vocales = letras.len() >= 2 && letras.len() <= 5 && !letras.chars().any(|c| "AEIOUÁÉÍÓÚ".contains(c));
    let romano = letras.len() >= 2 && letras.chars().all(|c| "IVX".contains(c));
    sin_vocales || romano || SIGLAS.contains(&letras.as_str())
}

/// Nombres largos de obras: minúsculas con mayúscula inicial, conservando
/// códigos ("AR-116", "I.E."), siglas y los nombres de lugar que estén en `lugares`.
pub fn oracion(s: &str, lugares: &HashSet<String>) -> String {
    let texto = s
        .split_whitespace()
        .map(|p| {
            let es_codigo = p.chars().any(|c| c.is_ascii_digit()) || (p.contains('.') && p.len() <= 6);
            if es_codigo || es_sigla(p) {
                return p.to_string();
            }
            let l = acentuar(&p.to_lowercase());
            let clave: String = sin_tildes(&l).chars().filter(|c| c.is_alphabetic()).collect();
            if lugares.contains(&clave) {
                // "(cayma" -> "(Cayma": la mayúscula va en la primera letra, no en el signo.
                match l.char_indices().find(|(_, c)| c.is_alphabetic()) {
                    Some((i, _)) => format!("{}{}", &l[..i], mayuscula_inicial(&l[i..])),
                    None => l,
                }
            } else {
                l
            }
        })
        .collect::<Vec<_>>()
        .join(" ");
    mayuscula_inicial(&texto)
}

/// Palabras de nombres de lugar ("CERRO COLORADO" -> cerro, colorado) para `oracion`.
pub fn palabras_de_lugar<'a>(nombres: impl Iterator<Item = &'a str>) -> HashSet<String> {
    nombres
        .flat_map(|n| n.split_whitespace())
        .map(|p| sin_tildes(p).chars().filter(|c| c.is_alphabetic()).collect::<String>())
        .filter(|p| p.chars().count() > 3)
        .collect()
}

/// "MUNICIPALIDAD DISTRITAL DE CERRO COLORADO" -> "Cerro Colorado".
pub fn municipalidad(nombre: &str) -> String {
    let n = nombre.trim();
    if let Some(r) = n.strip_prefix("MUNICIPALIDAD DISTRITAL DE ") {
        nombre_propio(r)
    } else if let Some(r) = n.strip_prefix("MUNICIPALIDAD PROVINCIAL DE ") {
        tf!("{nombre} (provincial)", nombre = nombre_propio(r))
    } else {
        titulo(n)
    }
}

/// Las funciones del presupuesto, dichas como las diría un vecino: (ícono de Lucide, nombre).
pub fn funcion(nombre: &str) -> (&'static str, String) {
    let clave = sin_tildes(nombre).to_uppercase();
    let (icono, amigable) = match clave.as_str() {
        "EDUCACION" => ("book-open", t("Educación")),
        "SALUD" => ("hospital", t("Salud")),
        "TRANSPORTE" => ("route", t("Pistas, carreteras y transporte")),
        "PLANEAMIENTO, GESTION Y RESERVA DE CONTINGENCIA" => ("landmark", t("Administración del Estado")),
        "PREVISION SOCIAL" => ("hand-coins", t("Pensiones")),
        "ORDEN PUBLICO Y SEGURIDAD" => ("shield", t("Seguridad y policía")),
        "AGROPECUARIA" => ("wheat", t("Agricultura y riego")),
        "JUSTICIA" => ("scale", t("Justicia")),
        "CULTURA Y DEPORTE" => ("trophy", t("Cultura y deporte")),
        "AMBIENTE" => ("recycle", t("Limpieza pública y ambiente")),
        "PROTECCION SOCIAL" => ("hand-heart", t("Programas sociales")),
        "SANEAMIENTO" => ("droplet", t("Agua y desagüe")),
        "VIVIENDA Y DESARROLLO URBANO" => ("house", t("Vivienda y desarrollo urbano")),
        "ENERGIA" => ("zap", t("Electricidad y energía")),
        "DEFENSA Y SEGURIDAD NACIONAL" => ("shield-check", t("Defensa")),
        "DEUDA PUBLICA" => ("credit-card", t("Pago de deudas")),
        "MINERIA" => ("pickaxe", t("Minería")),
        "COMUNICACIONES" => ("wifi", t("Internet y comunicaciones")),
        "TURISMO" => ("compass", t("Turismo")),
        "COMERCIO" => ("shopping-cart", t("Comercio")),
        "TRABAJO" => ("hard-hat", t("Trabajo")),
        "PESCA" => ("fish", t("Pesca")),
        "INDUSTRIA" => ("factory", t("Industria")),
        "RELACIONES EXTERIORES" => ("globe", t("Relaciones exteriores")),
        "LEGISLATIVA" => ("scroll-text", t("Congreso")),
        _ => return ("circle-dot", titulo(nombre)),
    };
    (icono, amigable.to_string())
}

/// Tipos de gasto (genérica del MEF) en palabras comunes: (ícono, nombre).
pub fn tipo_de_gasto(nombre: &str) -> (&'static str, String) {
    let (icono, amigable) = match sin_tildes(nombre).to_uppercase().as_str() {
        "ADQUISICION DE ACTIVOS NO FINANCIEROS" => ("construction", t("Obras y equipamiento")),
        "PERSONAL Y OBLIGACIONES SOCIALES" => ("users", t("Sueldos del personal")),
        "BIENES Y SERVICIOS" => ("shopping-cart", t("Compras y servicios")),
        "PENSIONES Y OTRAS PRESTACIONES SOCIALES" => ("hand-coins", t("Pensiones y ayudas sociales")),
        "SERVICIO DE LA DEUDA PUBLICA" => ("credit-card", t("Pago de deudas")),
        "DONACIONES Y TRANSFERENCIAS" => ("arrow-left-right", t("Transferencias a otras entidades")),
        "ADQUISICION DE ACTIVOS FINANCIEROS" => ("piggy-bank", t("Inversiones financieras")),
        "OTROS GASTOS" => ("ellipsis", t("Otros gastos")),
        _ => return ("circle-dot", titulo(nombre)),
    };
    (icono, amigable.to_string())
}

/// Origen de la plata (rubro del MEF) en palabras comunes: (ícono, nombre).
pub fn fuente_de_plata(nombre: &str) -> (&'static str, String) {
    let (icono, amigable) = match sin_tildes(nombre).to_uppercase().as_str() {
        "RECURSOS ORDINARIOS" => ("receipt", t("Impuestos de todo el país")),
        "CANON Y SOBRECANON, REGALIAS, RENTA DE ADUANAS Y PARTICIPACIONES" => ("pickaxe", t("Canon, regalías y aduanas")),
        "RECURSOS POR OPERACIONES OFICIALES DE CREDITO" => ("landmark", t("Préstamos")),
        "RECURSOS DIRECTAMENTE RECAUDADOS" => ("store", t("Cobros propios (tasas y multas)")),
        "CONTRIBUCIONES A FONDOS" => ("piggy-bank", t("Aportes para pensiones y salud")),
        "FONDO DE COMPENSACION MUNICIPAL" => ("building-2", t("Foncomun (reparto a municipios)")),
        "FONDO DE COMPENSACION REGIONAL - FONCOR" => ("globe", t("Foncor (reparto a regiones)")),
        "IMPUESTOS MUNICIPALES" => ("house", t("Impuestos municipales")),
        "DONACIONES Y TRANSFERENCIAS" => ("gift", t("Donaciones y transferencias")),
        _ => return ("circle-dot", titulo(nombre)),
    };
    (icono, amigable.to_string())
}

/// Monto con todos sus dígitos, para cifras por persona: "S/ 6,217".
pub fn soles_exactos(v: f64) -> String {
    format!("S/ {}", miles(v.round().max(0.0) as u64))
}

/// "1.7 millones" o "50,632", para contar personas.
pub fn personas(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1} {}", n as f64 / 1e6, t("millones"))
    } else {
        miles(n)
    }
}

/// Monto partido para una ficha pequeña: ("S/ 10,300", "millones").
pub fn soles_partes(v: f64) -> (String, &'static str) {
    let s = soles(v);
    for unidad in [t("millones"), t("millón"), t("mil")] {
        if let Some(n) = s.strip_suffix(unidad) {
            return (n.trim_end().to_string(), unidad);
        }
    }
    (s, t("soles"))
}

/// Cómo va el gasto comparado con el tiempo del año que ya pasó:
/// (clase CSS, ícono, etiqueta). El ícono cambia de forma para no depender del color.
pub fn ritmo(gastado_pct: u32, anio_pct: u32) -> (&'static str, &'static str, &'static str) {
    let atraso = anio_pct as i64 - gastado_pct as i64;
    if atraso <= 10 {
        ("bien", "trending-up", t("Va bien"))
    } else if atraso <= 25 {
        ("reg", "minus", t("Va regular"))
    } else {
        ("lento", "trending-down", t("Va lento"))
    }
}

const MESES: [&str; 12] = [
    tx("enero"),
    tx("febrero"),
    tx("marzo"),
    tx("abril"),
    tx("mayo"),
    tx("junio"),
    tx("julio"),
    tx("agosto"),
    tx("septiembre"),
    tx("octubre"),
    tx("noviembre"),
    tx("diciembre"),
];

pub fn mes(n: usize) -> &'static str {
    MESES.get(n.wrapping_sub(1)).map(|m| t(m)).unwrap_or("")
}

/// Fecha "2026-12-05" partida en (año, mes, día).
pub fn partes(fecha: &str) -> Option<(i64, usize, i64)> {
    let mut p = fecha.get(..10)?.split('-');
    Some((p.next()?.parse().ok()?, p.next()?.parse().ok()?, p.next()?.parse().ok()?))
}

/// "2026-12-05" -> "5 de diciembre de 2026".
pub fn fecha_larga(fecha: &str) -> String {
    match partes(fecha) {
        Some((a, m, d)) => tf!("{dia} de {mes} de {anio}", dia = d, mes = mes(m), anio = a),
        None => fecha.to_string(),
    }
}

/// "2036-12-30 00:00:00" -> "diciembre de 2036".
pub fn mes_y_anio(fecha: &str) -> Option<String> {
    let (a, m, _) = partes(fecha)?;
    Some(tf!("{mes} de {anio}", mes = mes(m), anio = a))
}

fn bisiesto(a: i64) -> bool {
    (a % 4 == 0 && a % 100 != 0) || a % 400 == 0
}

pub fn dias_del_mes(a: i64, m: usize) -> i64 {
    [31, if bisiesto(a) { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][(m - 1) % 12]
}

/// Día del año (1..=366) y total de días de ese año.
pub fn dia_del_anio(fecha: &str) -> Option<(i64, i64)> {
    let (a, m, d) = partes(fecha)?;
    let dias = [31, if bisiesto(a) { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let antes: i64 = dias.iter().take(m.checked_sub(1)?).sum();
    Some((antes + d, if bisiesto(a) { 366 } else { 365 }))
}

/// Fecha de hoy en Lima (UTC−5), sin dependencias.
pub fn hoy_en_lima() -> String {
    let seg = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0) - 5 * 3600;
    fecha_de_dias(seg.div_euclid(86_400))
}

/// La fecha de `n` días antes: ("2026-12-05", 10) -> "2026-11-25".
pub fn dias_antes(fecha: &str, n: i64) -> String {
    let Some((a, m, d)) = partes(fecha) else { return fecha.to_string() };
    // Fecha civil -> días desde 1970 (Howard Hinnant).
    let (a, m) = (if m <= 2 { a - 1 } else { a }, m as i64);
    let era = a.div_euclid(400);
    let yoe = a - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    fecha_de_dias(era * 146_097 + doe - 719_468 - n)
}

/// Días desde el 1 de enero de 1970 -> "2026-12-05".
pub fn fecha_de_dias(dias: i64) -> String {
    // Algoritmo de fecha civil de Howard Hinnant.
    let z = dias + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let a = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{a:04}-{m:02}-{d:02}")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn montos() {
        assert_eq!(soles(10_300_001_107.0), "S/ 10,300 millones");
        assert_eq!(soles(8_400_000.0), "S/ 8.4 millones");
        assert_eq!(soles(1_000_000.0), "S/ 1 millón");
        assert_eq!(soles(3_000_000.0), "S/ 3 millones");
        assert_eq!(soles(350_400.0), "S/ 350 mil");
        assert_eq!(soles(950.0), "S/ 950");
    }

    #[test]
    fn nombres() {
        assert_eq!(municipalidad("MUNICIPALIDAD DISTRITAL DE CERRO COLORADO"), "Cerro Colorado");
        assert_eq!(municipalidad("MUNICIPALIDAD PROVINCIAL DE AREQUIPA"), "Arequipa (provincial)");
        assert_eq!(funcion("EDUCACIÓN").1, "Educación");
        assert_eq!(funcion("ALGO NUEVO").1, "Algo Nuevo");
        assert_eq!(soles_partes(10_300_000_000.0), ("S/ 10,300".to_string(), "millones"));
        assert_eq!(soles_exactos(6217.4), "S/ 6,217");
        assert_eq!(personas(1_656_746), "1.7 millones");
        assert_eq!(tipo_de_gasto("BIENES Y SERVICIOS").1, "Compras y servicios");
        assert_eq!(fuente_de_plata("RECURSOS ORDINARIOS").0, "receipt");
        assert_eq!(ritmo(82, 93).0, "reg");
        assert_eq!(ritmo(60, 93).0, "lento");
        assert_eq!(ritmo(90, 93).0, "bien");
        let lugares = palabras_de_lugar(["AREQUIPA", "MAJES"].into_iter());
        assert_eq!(oracion("MEJORAMIENTO DE LA VIA AR-116 I.E. (AREQUIPA)", &lugares), "Mejoramiento de la vía AR-116 I.E. (Arequipa)");
        assert_eq!(oracion("MAJES SIGUAS - II ETAPA", &lugares), "Majes siguas - II etapa");
        assert_eq!(titulo("AKROS CONSTRUCCIONES S.R.L."), "Akros Construcciones S.R.L.");
        assert_eq!(titulo("MEDICAL CHANNEL S.A.C."), "Medical Channel S.A.C.");
        assert_eq!(reponer_enie("COMPA¿IA LIMITADA ¿QUE?"), "COMPAÑIA LIMITADA ¿QUE?");
        assert_eq!(titulo("MINISTERIO DE TRANSPORTES Y COMUNICACIONES - MTC"), "Ministerio de Transportes y Comunicaciones - MTC");
    }

    #[test]
    fn tildes() {
        assert_eq!(acentuar("construccion,"), "construcción,");
        assert_eq!(acentuar("(publica)"), "(pública)");
        assert_eq!(acentuar("construcción"), "construcción");
        assert_eq!(acentuar("naciones"), "naciones");
        assert_eq!(acentuar("2024"), "2024");
        assert_eq!(titulo("JOSE LUIS BUSTAMANTE Y RIVERO"), "José Luis Bustamante y Rivero");
        assert_eq!(titulo("ANGEL DEL PERU S.A."), "Ángel del Perú S.A.");
    }

    #[test]
    fn fechas() {
        assert_eq!(fecha_larga("2026-12-05"), "5 de diciembre de 2026");
        assert_eq!(fecha_de_dias(44_927 - 25_569), "2023-01-01");
        assert_eq!(fecha_de_dias(46_387 - 25_569), "2026-12-31");
        assert_eq!(dia_del_anio("2026-12-05"), Some((339, 365)));
        assert_eq!(mes_y_anio("2036-12-30 00:00:00").as_deref(), Some("diciembre de 2036"));
    }
}
