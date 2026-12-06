//! Penalidades que las entidades aplicaron a sus contratistas (por atraso u otro
//! incumplimiento), según el archivo que el OECE publica en CONOSCE.

use anyhow::Result;
use std::{collections::HashMap, path::Path};

pub const ARCHIVO: &str = "https://conosce.osce.gob.pe/buscador/assets/67ae6c4a/reportes/penalidades/penalidades.csv";

pub struct Penalidad {
    pub ruc: String,
    /// Verdadero si fue por atraso ("Por Mora").
    pub mora: bool,
    pub entidad: String,
    pub monto: f64,
}

/// Penalidades del año, agrupadas por la entidad que las aplicó (clave del nombre).
pub fn leer(dir: &Path, anio: u16) -> Result<HashMap<String, Vec<Penalidad>>> {
    let mut salida: HashMap<String, Vec<Penalidad>> = HashMap::new();
    let Ok(bytes) = std::fs::read(dir.join("penalidades.csv")) else { return Ok(salida) };
    // Latin-1, separado por barras verticales; la fecha viene como "10/03/26".
    let texto: String = bytes.iter().map(|&b| b as char).collect();
    let sufijo = format!("/{:02}", anio % 100);
    for linea in texto.lines().skip(1) {
        let f: Vec<&str> = linea.split('|').map(str::trim).collect();
        // El motivo puede traer barras: el monto es siempre el último campo.
        if f.len() < 8 || !f[5].ends_with(&sufijo) {
            continue;
        }
        // Algunos montos traen coma decimal: "57937,5".
        let monto: f64 = f[f.len() - 1].replace(',', ".").parse().unwrap_or(0.0);
        if monto <= 0.0 {
            continue;
        }
        salida.entry(crate::autoridades::clave(f[4])).or_default().push(Penalidad { ruc: f[1].to_string(), mora: f[2].eq_ignore_ascii_case("por mora"), entidad: f[4].to_string(), monto });
    }
    Ok(salida)
}
