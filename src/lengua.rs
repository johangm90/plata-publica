//! Idiomas del sitio.
//!
//! El español es el original: cada texto visible se escribe en español dentro del código,
//! envuelto en `t("…")` o `tf!("…", nombre = valor)`. Ese mismo texto es la clave con la que
//! se busca su traducción en `textos/<código>.txt`. Si falta una traducción, queda el español,
//! así que envolver un texto nunca cambia el sitio en español.
//!
//! `plata textos <código>` recorre el código y deja en ese archivo todos los textos que hay
//! que traducir, conservando lo ya traducido.

use anyhow::{Context, Result};
use std::{cell::RefCell, collections::HashMap, fmt::Write, fs, path::Path, sync::OnceLock};

pub struct Lengua {
    /// Código ISO 639: "es", "qu", "ay". También es la carpeta del sitio ("qu/").
    pub codigo: &'static str,
    /// Para `<html lang>`.
    pub html: &'static str,
    /// Para `og:locale`.
    pub og: &'static str,
    /// Cómo se llama la lengua en sí misma, para el selector de idioma.
    pub nombre: &'static str,
}

pub const ESPANOL: Lengua = Lengua { codigo: "es", html: "es-PE", og: "es_PE", nombre: "Español" };

/// Lenguas para las que se puede generar el sitio. Una lengua solo se publica si tiene su
/// archivo `textos/<código>.txt` con suficiente avance (ver `MINIMO`).
pub const LENGUAS: [Lengua; 3] = [
    ESPANOL,
    // Quechua sureño (Collao y Chanka), con la escritura del Ministerio de Educación.
    Lengua { codigo: "qu", html: "qu-PE", og: "qu_PE", nombre: "Runasimi" },
    Lengua { codigo: "ay", html: "ay-PE", og: "ay_PE", nombre: "Aymar aru" },
];

/// Parte de los textos que debe estar traducida (y revisada) para publicar una lengua.
pub const MINIMO: f64 = 0.95;

/// Lenguas que se publican en esta corrida, en orden: el español primero.
static PUBLICADAS: OnceLock<Vec<&'static Lengua>> = OnceLock::new();

/// Las lenguas que se publican (el español siempre). Fuera de `generar`, solo el español.
pub fn publicadas() -> &'static [&'static Lengua] {
    PUBLICADAS.get().map(Vec::as_slice).unwrap_or(&[&ESPANOL])
}

/// El código donde hay textos para traducir, más los textos de los archivos de datos.
pub fn fuentes() -> Vec<String> {
    let mut f: Vec<String> = [include_str!("sitio.rs"), include_str!("texto.rs")].iter().map(|s| s.to_string()).collect();
    // Los nombres de los indicadores del INEI: `#id|nombre;detalle|…`.
    let mut datos = String::new();
    for cab in include_str!("../static/indicadores.txt").lines().filter_map(|l| l.strip_prefix('#')) {
        let Some(titulo) = cab.split('|').nth(1) else { continue };
        let (nombre, detalle) = titulo.split_once(';').unwrap_or((titulo, ""));
        for texto in [nombre, detalle].into_iter().filter(|t| !t.is_empty()) {
            writeln!(datos, "tx(\"{}\")", texto.replace('\\', "\\\\").replace('"', "\\\"")).unwrap();
        }
    }
    f.push(datos);
    f
}

/// Decide qué lenguas se publican: el español y cada una cuyo archivo `textos/<código>.txt`
/// tenga traducido al menos `MINIMO` de los textos. Devuelve cada una con sus textos.
pub fn elegir(carpeta: &Path) -> Result<Vec<(&'static Lengua, HashMap<String, String>)>> {
    let fuentes = fuentes();
    let fuentes: Vec<&str> = fuentes.iter().map(String::as_str).collect();
    let todos = textos_del_codigo(&fuentes);
    let mut elegidas = vec![(&LENGUAS[0], HashMap::new())];
    for l in &LENGUAS[1..] {
        let ruta = carpeta.join(format!("{}.txt", l.codigo));
        if !ruta.exists() {
            continue;
        }
        let textos = leer(&ruta)?;
        let hechos = todos.iter().filter(|es| textos.contains_key(&desescapar(es))).count();
        let avance = hechos as f64 / todos.len().max(1) as f64;
        if avance >= MINIMO {
            elegidas.push((l, textos));
        } else {
            println!("{} ({}) no se publica: tiene {hechos} de {} textos traducidos", l.nombre, l.codigo, todos.len());
        }
    }
    PUBLICADAS.set(elegidas.iter().map(|(l, _)| *l).collect()).ok();
    Ok(elegidas)
}

/// La lengua de un código: "qu" -> quechua.
pub fn por_codigo(codigo: &str) -> Option<&'static Lengua> {
    LENGUAS.iter().find(|l| l.codigo == codigo)
}

struct Actual {
    lengua: &'static Lengua,
    textos: HashMap<&'static str, &'static str>,
}

thread_local! {
    static ACTUAL: RefCell<Actual> = RefCell::new(Actual { lengua: &ESPANOL, textos: HashMap::new() });
}

/// La lengua en la que se está generando el sitio.
pub fn lengua() -> &'static Lengua {
    ACTUAL.with(|a| a.borrow().lengua)
}

/// Cambia la lengua de lo que se genere después. Los textos traducidos viven hasta el final
/// del programa (se generan unas pocas lenguas, una vez).
pub fn fijar(lengua: &'static Lengua, textos: HashMap<String, String>) {
    let textos = textos.into_iter().map(|(k, v)| (&*Box::leak(k.into_boxed_str()), &*Box::leak(v.into_boxed_str()))).collect();
    ACTUAL.with(|a| *a.borrow_mut() = Actual { lengua, textos });
}

/// Carpeta de la lengua actual dentro del sitio: "" para el español, "qu/" para el quechua.
pub fn carpeta_lengua() -> String {
    let l = lengua();
    if l.codigo == ESPANOL.codigo { String::new() } else { format!("{}/", l.codigo) }
}

/// El texto en la lengua actual; en español, o si falta su traducción, el mismo texto.
pub fn t(es: &'static str) -> &'static str {
    ACTUAL.with(|a| a.borrow().textos.get(es).copied().unwrap_or(es))
}

/// Marca un texto para traducir sin traducirlo aún: para constantes que se traducen al
/// mostrarse, con `td`. `plata textos` las recoge igual que `t`.
pub const fn tx(es: &'static str) -> &'static str {
    es
}

/// Un texto que viene de un archivo de datos (no del código), como los nombres de los
/// indicadores del INEI. `plata textos` también los recoge (ver `textos_de_datos`).
pub fn td(es: &str) -> String {
    ACTUAL.with(|a| a.borrow().textos.get(es).map(|t| t.to_string()).unwrap_or_else(|| es.to_string()))
}

/// Pone los valores en una plantilla ya traducida: "Obras de {nombre}".
pub fn rellenar(plantilla: &str, valores: &[(&str, String)]) -> String {
    let mut salida = String::with_capacity(plantilla.len() + 32);
    let mut resto = plantilla;
    while let Some(i) = resto.find('{') {
        salida.push_str(&resto[..i]);
        let Some(fin) = resto[i..].find('}') else { break };
        let nombre = &resto[i + 1..i + fin];
        match valores.iter().find(|(n, _)| *n == nombre) {
            Some((_, v)) => salida.push_str(v),
            // Una llave que no es variable (por ejemplo, en CSS) queda tal cual.
            None => salida.push_str(&resto[i..=i + fin]),
        }
        resto = &resto[i + fin + 1..];
    }
    salida.push_str(resto);
    salida
}

/// `tf!("Obras de {nombre}", nombre = r.depto.nombre)`: traduce la plantilla y pone los valores.
/// Cada `{variable}` de la plantilla tiene que ir nombrada después.
#[macro_export]
macro_rules! tf {
    ($plantilla:literal $(, $nombre:ident = $valor:expr)* $(,)?) => {
        $crate::lengua::rellenar($crate::lengua::t($plantilla), &[$((stringify!($nombre), ($valor).to_string())),*])
    };
}

/// Lee `textos/<código>.txt`: pares de líneas `es: …` y `tr: …`, separados por una línea en
/// blanco. Las líneas que empiezan con `#` son notas para quien traduce.
pub fn leer(ruta: &Path) -> Result<HashMap<String, String>> {
    let texto = fs::read_to_string(ruta).with_context(|| format!("no pude leer {}", ruta.display()))?;
    let mut textos = HashMap::new();
    let mut original: Option<String> = None;
    for (n, linea) in texto.lines().enumerate() {
        if let Some(es) = linea.strip_prefix("es: ") {
            original = Some(desescapar(es));
        } else if let Some(tr) = linea.strip_prefix("tr: ") {
            let es = original.take().with_context(|| format!("{}:{}: «tr:» sin su «es:»", ruta.display(), n + 1))?;
            if !tr.trim().is_empty() {
                textos.insert(es, desescapar(tr));
            }
        }
    }
    Ok(textos)
}

/// Los textos del código tienen `\"` y `\n` escritos como en Rust; en el archivo van igual.
fn desescapar(s: &str) -> String {
    s.replace("\\\"", "\"").replace("\\n", "\n").replace("\\\\", "\\")
}

/// Todos los textos traducibles del código, en el orden en que aparecen, sin repetir.
/// El texto tiene que ir escrito dentro de la llamada: `t("…")`, `tx("…")` o `tf!("…", …)`,
/// aunque sea en la línea siguiente.
pub fn textos_del_codigo(fuentes: &[&str]) -> Vec<String> {
    let mut vistos = Vec::new();
    for fuente in fuentes {
        for marca in ["t(", "tx(", "tf!("] {
            let mut resto = *fuente;
            while let Some(i) = resto.find(marca) {
                // `t(` también aparece dentro de otras palabras: "alert(", "sort(".
                let antes = resto[..i].chars().last();
                resto = &resto[i + marca.len()..];
                if antes.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                    continue;
                }
                let Some(literal) = resto.trim_start().strip_prefix('"') else { continue };
                let Some(fin) = literal_hasta(literal) else { break };
                let texto = literal[..fin].to_string();
                if !vistos.contains(&texto) {
                    vistos.push(texto);
                }
                resto = &literal[fin..];
            }
        }
    }
    vistos
}

/// Dónde termina un literal de Rust que empieza en `s` (sin la comilla de apertura).
fn literal_hasta(s: &str) -> Option<usize> {
    let mut escapado = false;
    for (i, c) in s.char_indices() {
        match c {
            '\\' if !escapado => escapado = true,
            '"' if !escapado => return Some(i),
            _ => escapado = false,
        }
    }
    None
}

/// Escribe (o pone al día) el archivo de textos de una lengua: conserva lo traducido, añade
/// los textos nuevos sin traducir y quita los que ya no están en el código.
/// Devuelve (traducidos, total).
pub fn actualizar(ruta: &Path, lengua: &Lengua, fuentes: &[&str]) -> Result<(usize, usize)> {
    let hechos = if ruta.exists() { leer(ruta)? } else { HashMap::new() };
    let todos = textos_del_codigo(fuentes);
    let mut salida = format!(
        "# Textos de Plata Pública en {nombre} ({codigo}).\n\
# Cada texto en español («es:») va seguido de su traducción («tr:»). Deja «tr:» vacío si aún no está.\n\
# Lo que va entre llaves, como {{nombre}} o {{n}}, es un dato: déjalo igual, en el lugar que pida la frase.\n\
# Las marcas como <b>, </b> o <a href=\"…\"> también van igual, alrededor de las palabras que correspondan.\n\
# Este archivo lo pone al día `plata textos {codigo}`.\n",
        nombre = lengua.nombre,
        codigo = lengua.codigo
    );
    let mut traducidos = 0;
    for es in &todos {
        let clave = desescapar(es);
        let tr = hechos.get(&clave).map(String::as_str).unwrap_or("");
        traducidos += !tr.is_empty() as usize;
        write!(salida, "\nes: {es}\ntr: {}\n", tr.replace('\\', "\\\\").replace('\n', "\\n").replace('"', "\\\"")).unwrap();
    }
    fs::write(ruta, salida)?;
    Ok((traducidos, todos.len()))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn rellena_plantillas() {
        assert_eq!(rellenar("Obras de {nombre} en {anio}", &[("nombre", "Puno".into()), ("anio", "2026".into())]), "Obras de Puno en 2026");
        assert_eq!(rellenar("a{b}c{z}", &[("b", "B".into())]), "aBc{z}");
    }

    #[test]
    fn encuentra_los_textos() {
        let codigo = r#"let a = t("Ver todas"); let b = tf!("Obras de {n}", n = x); v.sort("no"); let c = t("Dijo \"hola\""); let d = tf!(
            "En {anio}", anio = 1); let e = t(x);"#;
        assert_eq!(textos_del_codigo(&[codigo]), vec!["Ver todas", "Dijo \\\"hola\\\"", "Obras de {n}", "En {anio}"]);
    }

    #[test]
    fn sin_traduccion_queda_el_espanol() {
        fijar(&ESPANOL, HashMap::new());
        assert_eq!(t("Va bien"), "Va bien");
        let mut m = HashMap::new();
        m.insert("Va bien".to_string(), "[qu] Va bien".to_string());
        fijar(&LENGUAS[1], m);
        assert_eq!(t("Va bien"), "[qu] Va bien");
        assert_eq!(tf!("{n} obras", n = 3), "3 obras");
        fijar(&ESPANOL, HashMap::new());
    }
}
