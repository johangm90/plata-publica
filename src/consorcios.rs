//! Integrantes de los consorcios que ganaron contratos, según el portal de
//! datos abiertos CONOSCE del OECE (un Excel por año de convocatoria).

use anyhow::{Context, Result};
use calamine::{open_workbook_auto, Data, Reader};
use std::{collections::HashMap, path::Path};

pub struct Miembro {
    pub ruc: String,
    pub nombre: String,
}

/// Código del consorcio (el mismo número que usa el OECE en sus contratos) -> integrantes.
pub type Consorcios = HashMap<String, Vec<Miembro>>;

fn texto(celda: &Data) -> String {
    match celda {
        Data::Float(f) => format!("{f:.0}"),
        otra => otra.to_string().trim().to_string(),
    }
}

pub fn leer(dir: &Path) -> Result<Consorcios> {
    let mut salida = Consorcios::new();
    let Ok(entradas) = std::fs::read_dir(dir) else { return Ok(salida) };
    for entrada in entradas {
        let ruta = entrada?.path();
        if ruta.extension().and_then(|e| e.to_str()) != Some("xlsx") {
            continue;
        }
        let mut libro = open_workbook_auto(&ruta).with_context(|| format!("no pude abrir {}", ruta.display()))?;
        let hoja = libro.worksheet_range_at(0).context("el Excel de consorcios no tiene hojas")??;
        // Columnas: AÑO, RUC_CONSORCIO, CONSORCIO, RUC_MIEMBRO, MIEMBRO.
        for fila in hoja.rows().skip(1) {
            if fila.len() < 5 {
                continue;
            }
            let (consorcio, ruc, nombre) = (texto(&fila[1]), texto(&fila[3]), texto(&fila[4]));
            if consorcio.is_empty() || nombre.is_empty() {
                continue;
            }
            let miembros = salida.entry(consorcio).or_default();
            if !miembros.iter().any(|m| m.ruc == ruc) {
                miembros.push(Miembro { ruc, nombre });
            }
        }
    }
    Ok(salida)
}
