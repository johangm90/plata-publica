//! Inversiones (obras) registradas en Invierte.pe para un departamento.

use anyhow::{Context, Result};
use std::{collections::HashMap, path::Path};

pub struct Obra {
    /// Código único de inversión (CUI).
    pub codigo: String,
    pub nombre: String,
    pub entidad: String,
    /// Código de la unidad que ejecuta la obra (el mismo que usa el archivo de gasto).
    pub ejecutora: String,
    pub provincia: String,
    pub distrito: String,
    /// Ubigeo del INEI del lugar de la obra ("030506"); vacío si no lo trae.
    pub ubigeo: String,
    /// Costo total actualizado de la obra.
    pub costo: f64,
    /// Todo lo pagado desde que empezó, incluido este año.
    pub pagado: f64,
    pub presupuesto_anio: f64,
    pub gastado_anio: f64,
    /// Avance físico declarado por la entidad, si lo reportó.
    pub avance_fisico: Option<f64>,
    pub inicio: String,
    pub fin: String,
    /// Costo con el que se aprobó (declaró viable) la inversión.
    pub costo_inicial: f64,
    /// Parte del costo que viene de laudos arbitrales.
    pub laudos: f64,
    /// Fecha prevista para terminar la obra física ("2026-11-11 00:00:00").
    pub fin_fisico: String,
    /// Personas que el proyecto dice beneficiar.
    pub beneficiarios: u64,
}

#[derive(Default)]
pub struct Obras {
    /// Obras activas con presupuesto este año, de mayor a menor costo.
    pub lista: Vec<Obra>,
    /// Cuántas inversiones activas tiene registradas el departamento en total.
    pub registradas: usize,
}

/// Devuelve las obras de cada departamento, por su nombre en mayúsculas ("AREQUIPA").
pub fn leer(ruta: &Path) -> Result<HashMap<String, Obras>> {
    let mut lector = csv::Reader::from_path(ruta).with_context(|| format!("no pude abrir {}", ruta.display()))?;
    let cabecera = lector.headers()?.clone();
    let col = |nombre: &str| -> Result<usize> {
        cabecera.iter().position(|h| h.trim_start_matches('\u{feff}') == nombre).with_context(|| format!("falta la columna {nombre}"))
    };
    let (c_cui, c_nombre, c_entidad, c_estado) = (col("CODIGO_UNICO")?, col("NOMBRE_INVERSION")?, col("ENTIDAD")?, col("ESTADO")?);
    let (c_prov, c_dist, c_dep, c_ubigeo) = (col("PROVINCIA")?, col("DISTRITO")?, col("DEPARTAMENTO")?, col("UBIGEO")?);
    let (c_costo, c_antes, c_dev, c_pim) =
        (col("COSTO_ACTUALIZADO")?, col("DEVEN_ACUMUL_ANIO_ANT")?, col("DEV_ANIO_ACTUAL")?, col("PIM_ANIO_ACTUAL")?);
    let (c_tiene, c_fisico) = (col("TIENE_AVAN_FISICO")?, col("AVANCE_FISICO")?);
    let c_ejec = col("SEC_EJEC")?;
    let (c_ini, c_fin) = (col("FEC_INI_EJECUCION")?, col("FEC_FIN_EJECUCION")?);
    let (c_viable, c_laudo, c_fin_fis, c_benef) = (col("MONTO_VIABLE")?, col("MONTO_LAUDO")?, col("FEC_FIN_EJEC_FISICA")?, col("NUM_HABITANTES_BENEF")?);

    let mut deptos: HashMap<String, Obras> = HashMap::new();
    for fila in lector.records() {
        let f = fila?;
        let txt = |i: usize| f.get(i).unwrap_or("").trim();
        let num = |i: usize| txt(i).parse::<f64>().unwrap_or(0.0);
        if txt(c_estado) != "ACTIVO" {
            continue;
        }
        let d = deptos.entry(txt(c_dep).to_string()).or_default();
        d.registradas += 1;
        let (pim, dev) = (num(c_pim), num(c_dev));
        if pim <= 0.0 && dev <= 0.0 {
            continue;
        }
        let limpio = |i: usize| if txt(i).starts_with('-') { String::new() } else { txt(i).to_string() };
        d.lista.push(Obra {
            codigo: txt(c_cui).to_string(),
            nombre: txt(c_nombre).to_string(),
            entidad: txt(c_entidad).to_string(),
            ejecutora: txt(c_ejec).trim_end_matches(".0").to_string(),
            provincia: limpio(c_prov),
            distrito: limpio(c_dist),
            ubigeo: txt(c_ubigeo).trim_end_matches(".0").to_string(),
            costo: num(c_costo),
            pagado: num(c_antes) + dev,
            presupuesto_anio: pim,
            gastado_anio: dev,
            avance_fisico: (txt(c_tiene) == "SI").then(|| num(c_fisico).clamp(0.0, 100.0)),
            inicio: txt(c_ini).to_string(),
            fin: txt(c_fin).to_string(),
            costo_inicial: num(c_viable),
            laudos: num(c_laudo),
            fin_fisico: txt(c_fin_fis).to_string(),
            beneficiarios: num(c_benef).max(0.0) as u64,
        });
    }
    for d in deptos.values_mut() {
        d.lista.sort_by(|a, b| b.costo.total_cmp(&a.costo));
    }
    Ok(deptos)
}
