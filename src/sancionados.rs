//! Proveedores inhabilitados para contratar con el Estado por el Tribunal de
//! Contrataciones Públicas, según el listado que el OECE publica en CONOSCE.

use anyhow::Result;
use std::{collections::HashMap, path::Path};

/// Portal donde el OECE publica el listado ("Sanciones, inhabilitaciones y penalidades").
pub const PORTAL: &str = "https://bi.seace.gob.pe/pentaho/api/repos/:public:portal:datosabiertos.html/content?userid=public&password=key";
pub const ARCHIVO: &str = "https://conosce.osce.gob.pe/buscador/assets/67ae6c4a/reportes/sancionados/sancionados.csv";

pub struct Sancion {
    /// "2026-03-15".
    pub desde: String,
    /// Vacío si la inhabilitación es definitiva.
    pub hasta: String,
    pub resolucion: String,
    pub motivo: String,
}

impl Sancion {
    /// ¿Estaba en vigor ese día ("2026-11-12")?
    pub fn vigente(&self, dia: &str) -> bool {
        !dia.is_empty() && self.desde.as_str() <= dia && (self.hasta.is_empty() || dia <= self.hasta.as_str())
    }
}

#[derive(Default)]
pub struct Sancionados {
    /// Fecha de corte del listado, "2026-11-28". Vacía si no hay datos.
    pub corte: String,
    por_ruc: HashMap<String, Vec<Sancion>>,
}

impl Sancionados {
    pub fn de(&self, ruc: &str) -> &[Sancion] {
        self.por_ruc.get(ruc).map(Vec::as_slice).unwrap_or(&[])
    }
}

/// "20260315" -> "2026-03-15".
fn fecha(s: &str) -> String {
    if s.len() == 8 && s.bytes().all(|b| b.is_ascii_digit()) {
        format!("{}-{}-{}", &s[..4], &s[4..6], &s[6..])
    } else {
        String::new()
    }
}

pub fn leer(dir: &Path) -> Result<Sancionados> {
    let mut salida = Sancionados::default();
    let Ok(bytes) = std::fs::read(dir.join("sancionados.csv")) else { return Ok(salida) };
    // El archivo viene en Latin-1 y separado por barras verticales.
    let texto: String = bytes.iter().map(|&b| b as char).collect();
    for linea in texto.lines().skip(1) {
        let f: Vec<&str> = linea.split('|').map(str::trim).collect();
        if f.len() < 8 || fecha(f[3]).is_empty() {
            continue;
        }
        if salida.corte.is_empty() {
            salida.corte = fecha(f[0]);
        }
        // Las causas vienen con su inciso delante: "c) Contratar con el Estado…".
        let motivo = f[7].split_once(") ").filter(|(a, _)| a.len() <= 2).map_or(f[7], |(_, m)| m).trim_end_matches('.').to_string();
        salida.por_ruc.entry(f[1].to_string()).or_default().push(Sancion { desde: fecha(f[3]), hasta: fecha(f[4]), resolucion: f[5].to_string(), motivo });
    }
    for lista in salida.por_ruc.values_mut() {
        lista.sort_by(|a, b| b.desde.cmp(&a.desde));
    }
    Ok(salida)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn vigencia() {
        let s = Sancion { desde: "2026-03-01".into(), hasta: "2026-09-01".into(), resolucion: String::new(), motivo: String::new() };
        assert!(s.vigente("2026-03-01") && s.vigente("2026-09-01") && !s.vigente("2026-09-02") && !s.vigente("2026-02-28"));
        let d = Sancion { desde: "1998-08-06".into(), hasta: String::new(), resolucion: String::new(), motivo: String::new() };
        assert!(d.vigente("2026-01-01") && !d.vigente(""));
        assert_eq!(fecha("20261128"), "2026-11-28");
    }
}
