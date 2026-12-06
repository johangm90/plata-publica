//! Gobernadores y alcaldes en funciones, según el archivo «Autoridades vigentes»
//! que el JNE publica en la Plataforma Nacional de Datos Abiertos.

use anyhow::{Context, Result};
use calamine::{open_workbook_auto, Reader};
use std::{collections::HashMap, path::Path};

pub const PAGINA: &str = "https://www.datosabiertos.gob.pe/dataset/autoridades-vigentes-nivel-nacional-jurado-nacional-de-elecciones";

pub struct Autoridad {
    pub nombre: String,
    pub partido: String,
    pub mujer: bool,
    /// Inicio y fin de su periodo en el cargo ("2023-01-01"); el fin puede venir vacío.
    pub desde: String,
    pub hasta: String,
}

impl Autoridad {
    /// ¿Sigue en el cargo en esa fecha, según el archivo?
    pub fn vigente(&self, fecha: &str) -> bool {
        self.desde.as_str() <= fecha && (self.hasta.is_empty() || self.hasta.as_str() >= fecha)
    }
}

#[derive(Default)]
pub struct Autoridades {
    /// Día del archivo del JNE ("2026-07-30"); vacío si no se pudo bajar.
    pub fecha: String,
    gobernadores: HashMap<String, Autoridad>,
    vices: HashMap<String, Autoridad>,
    /// departamento -> provincia -> distrito ("" para el alcalde provincial).
    alcaldes: HashMap<String, HashMap<String, HashMap<String, Autoridad>>>,
}

/// El JNE usa los códigos de ubicación del RENIEC, distintos de los del INEI que
/// usa el MEF: los lugares se cruzan por nombre, sin tildes ni signos.
pub fn clave(nombre: &str) -> String {
    let c: String = crate::texto::sin_tildes(nombre).chars().filter_map(|c| if c == 'ñ' || c == '¥' { Some('n') } else if c.is_ascii_alphanumeric() { Some(c) } else { None }).collect();
    // El MEF escribe «PROV. CALLAO».
    c.strip_prefix("prov").filter(|r| r.len() > 3).unwrap_or(&c).to_string()
}

/// Letras de diferencia entre dos nombres (distancia de edición).
pub fn diferencia(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut fila: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut diag = fila[0];
        fila[0] = i;
        for j in 1..=b.len() {
            let arriba = fila[j];
            fila[j] = (diag + (a[i - 1] != b[j - 1]) as usize).min(arriba + 1).min(fila[j - 1] + 1);
            diag = arriba;
        }
    }
    fila[b.len()]
}

/// Busca un nombre en un mapa: exacto o, si no, el único que difiere en una o dos
/// letras (el MEF y el JNE no escriben igual «Utcubamba» o «Quispicanchi»).
fn buscar<'a, V>(mapa: &'a HashMap<String, V>, nombre: &str) -> Option<&'a V> {
    if let Some(v) = mapa.get(nombre) {
        return Some(v);
    }
    if nombre.len() < 5 {
        return None;
    }
    let unico = |parecido: &dyn Fn(&str) -> bool| {
        let mut cerca = mapa.iter().filter(|(k, _)| k.len() >= 5 && parecido(k));
        match (cerca.next(), cerca.next()) {
            (Some((_, v)), None) => Some(v),
            _ => None,
        }
    };
    let depurar = |v: Option<&'a V>, regla: &str| {
        if v.is_some() && std::env::var("PLATA_DEPURAR").is_ok() {
            let k = mapa.iter().find(|(_, x)| std::ptr::eq(*x, v.unwrap())).map(|(k, _)| k.as_str()).unwrap_or("");
            eprintln!("aproximado ({regla}): {nombre} -> {k}");
        }
        v
    };
    let unico = |parecido: &dyn Fn(&str) -> bool, regla: &str| depurar(unico(parecido), regla);
    // «Ramón Castilla» / «Mariscal Ramón Castilla», «Pampas» / «Pampas Grande». Va antes
    // que la regla de letras: «Gamarra» es «Mariscal Gamarra», no su vecino «Mamara».
    unico(&|k| k.ends_with(nombre) || k.starts_with(nombre), "parte")
        .or_else(|| unico(&|k| diferencia(k, nombre) <= 2, "letras"))
        // «Daniel A. Carrión» / «Daniel Alcides Carrión»: mismas letras en el mismo orden.
        .or_else(|| unico(&|k| nombre.len() >= 8 && nombre.chars().next() == k.chars().next() && nombre.chars().last() == k.chars().last() && subsecuencia(nombre, k), "abreviado"))
}

/// ¿Están todas las letras de `corta` dentro de `larga`, en el mismo orden?
fn subsecuencia(corta: &str, larga: &str) -> bool {
    let mut resto = larga.chars();
    corta.chars().all(|c| resto.any(|l| l == c))
}

impl Autoridades {
    pub fn gobernador(&self, depto: &str) -> Option<&Autoridad> {
        self.gobernadores.get(&clave(depto))
    }
    pub fn vicegobernador(&self, depto: &str) -> Option<&Autoridad> {
        self.vices.get(&clave(depto))
    }
    /// Alcalde provincial si `distritos` va vacío; si no, el del primer nombre de
    /// distrito que se encuentre (el MEF no siempre lo escribe igual en todas sus columnas).
    pub fn alcalde(&self, depto: &str, provincia: &str, distritos: &[&str]) -> Option<&Autoridad> {
        let provincias = self.alcaldes.get(&clave(depto))?;
        let provincia = buscar(provincias, &clave(provincia))?;
        if distritos.is_empty() {
            return provincia.get("");
        }
        distritos.iter().map(|d| clave(d)).filter(|d| !d.is_empty()).find_map(|d| buscar(provincia, &d))
    }
    pub fn alcaldes(&self) -> usize {
        self.alcaldes.values().flat_map(|p| p.values()).map(|d| d.len()).sum()
    }
}

/// Número de fecha de Excel (días desde el 30-12-1899) -> "2023-01-01".
fn fecha(celda: &str) -> String {
    match celda.parse::<f64>() {
        Ok(n) if n > 1.0 => crate::texto::fecha_de_dias(n as i64 - 25_569),
        _ => String::new(),
    }
}

pub fn leer(dir: &Path) -> Result<Autoridades> {
    let ruta = dir.join("autoridades.xls");
    if !ruta.exists() {
        return Ok(Autoridades::default());
    }
    let mut salida = Autoridades { fecha: std::fs::read_to_string(dir.join("autoridades-fecha.txt")).unwrap_or_default().trim().to_string(), ..Default::default() };
    let mut libro = open_workbook_auto(&ruta).with_context(|| format!("no pude abrir {}", ruta.display()))?;
    let hoja = libro.worksheet_range_at(0).context("el Excel de autoridades no tiene hojas")??;
    let mut filas = hoja.rows();
    let cab: Vec<String> = filas.next().context("el Excel de autoridades está vacío")?.iter().map(|c| c.to_string()).collect();
    let col = |n: &str| cab.iter().position(|c| c == n).with_context(|| format!("falta la columna {n} en autoridades"));
    let (nombres, paterno, materno, partido, cargo) = (col("NOMBRES")?, col("APELLIDOPATERNO")?, col("APELLIDOMATERNO")?, col("ORGANIZACIONPOLITICA")?, col("CARGO")?);
    let (region, provincia, distrito, inicio, fin, genero) = (col("REGION")?, col("PROVINCIA")?, col("DISTRITO")?, col("FEINICIOVIGENCIA")?, col("FEFINVIGENCIA")?, col("GENERO")?);
    for f in filas {
        let t = |i: usize| f.get(i).map(|c| c.to_string().trim().to_string()).unwrap_or_default();
        let a = || Autoridad {
            nombre: format!("{} {} {}", t(nombres), t(paterno), t(materno)).trim().to_string(),
            partido: t(partido),
            mujer: t(genero) == "F",
            desde: fecha(&t(inicio)),
            hasta: fecha(&t(fin)),
        };
        match t(cargo).as_str() {
            "GOBERNADOR REGIONAL" => drop(salida.gobernadores.insert(clave(&t(region)), a())),
            "VICEGOBERNADOR REGIONAL" => drop(salida.vices.insert(clave(&t(region)), a())),
            c @ ("ALCALDE PROVINCIAL" | "ALCALDE DISTRITAL") => {
                let distrito = if c == "ALCALDE PROVINCIAL" { String::new() } else { clave(&t(distrito)) };
                salida.alcaldes.entry(clave(&t(region))).or_default().entry(clave(&t(provincia))).or_default().insert(distrito, a());
            }
            _ => {}
        }
    }
    Ok(salida)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cruce_de_nombres() {
        assert_eq!(clave("PROV. CALLAO"), "callao");
        assert_eq!(clave("QUEQUE¥A"), clave("Quequeña"));
        assert_eq!(diferencia("uctubamba", "utcubamba"), 2);
        let mapa: HashMap<String, u8> = [("utcubamba".to_string(), 1), ("bagua".to_string(), 2)].into();
        assert_eq!(buscar(&mapa, "uctubamba"), Some(&1));
        assert_eq!(buscar(&mapa, "luya"), None);
        let mapa: HashMap<String, u8> = [(clave("DANIEL ALCIDES CARRION"), 1), (clave("PASCO"), 2), (clave("OXAPAMPA"), 3)].into();
        assert_eq!(buscar(&mapa, &clave("DANIEL A. CARRION")), Some(&1));
        let mapa: HashMap<String, u8> = [(clave("MARISCAL RAMON CASTILLA"), 1), (clave("MAYNAS"), 2)].into();
        assert_eq!(buscar(&mapa, &clave("RAMON CASTILLA")), Some(&1));
        let mapa: HashMap<String, u8> = [(clave("MARISCAL GAMARRA"), 1), (clave("MAMARA"), 2)].into();
        assert_eq!(buscar(&mapa, &clave("GAMARRA")), Some(&1));
        let mapa: HashMap<String, u8> = [(clave("QUISPICANCHI"), 1), (clave("CANCHIS"), 2)].into();
        assert_eq!(buscar(&mapa, &clave("QUISPICANCHIS")), Some(&1));
    }
}
