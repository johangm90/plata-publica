//! Obras públicas paralizadas, según el informe trimestral de la Contraloría
//! (anexo 1: base de datos con la lista de obras).

use anyhow::{Context, Result};
use calamine::{open_workbook_auto, Reader};
use std::{collections::HashMap, path::Path};

/// Donde la Contraloría reúne sus informes de obras paralizadas.
pub const COLECCION: &str = "https://www.gob.pe/institucion/contraloria/colecciones/18230-obras-paralizadas-documentos";

pub struct Paralizada {
    /// Código único de inversión; vacío si la Contraloría no lo consigna.
    pub cui: String,
    pub nombre: String,
    pub entidad: String,
    pub provincia: String,
    pub distrito: String,
    pub costo: f64,
    /// Avance físico en porcentaje.
    pub avance: f64,
    pub anio_inicio: String,
    pub causa: String,
}

#[derive(Default)]
pub struct Paralizadas {
    /// Mes del informe, como lo escribe la Contraloría: "setiembre de 2026". Vacío si no hay datos.
    pub corte: String,
    /// Página del informe en gob.pe.
    pub informe: String,
    /// Por departamento (clave sin tildes ni signos), de mayor a menor costo.
    deptos: HashMap<String, Vec<Paralizada>>,
    /// CUI -> causa.
    causas: HashMap<String, String>,
}

impl Paralizadas {
    pub fn de(&self, depto: &str) -> &[Paralizada] {
        self.deptos.get(&crate::autoridades::clave(depto)).map(Vec::as_slice).unwrap_or(&[])
    }
    /// La causa de paralización, si esa inversión figura en la lista.
    pub fn causa(&self, cui: &str) -> Option<&str> {
        self.causas.get(cui).map(String::as_str)
    }
    pub fn total(&self) -> usize {
        self.deptos.values().map(Vec::len).sum()
    }
}

pub fn leer(dir: &Path) -> Result<Paralizadas> {
    let ruta = dir.join("paralizadas.xlsx");
    if !ruta.exists() {
        return Ok(Paralizadas::default());
    }
    let mut salida = Paralizadas::default();
    // paralizadas.txt: primera línea el mes del informe, segunda su página.
    let nota = std::fs::read_to_string(dir.join("paralizadas.txt")).unwrap_or_default();
    let mut lineas = nota.lines();
    salida.corte = lineas.next().unwrap_or("").trim().to_string();
    salida.informe = lineas.next().unwrap_or(COLECCION).trim().to_string();

    let mut libro = open_workbook_auto(&ruta).with_context(|| format!("no pude abrir {}", ruta.display()))?;
    let hoja = libro.worksheet_range_at(0).context("el Excel de obras paralizadas no tiene hojas")??;
    let mut filas = hoja.rows();
    // Los títulos traen aclaraciones en una segunda línea: vale el comienzo.
    let cab: Vec<String> = filas.next().context("el Excel de obras paralizadas está vacío")?.iter().map(|c| c.to_string().trim().to_uppercase()).collect();
    let col = |n: &str| cab.iter().position(|c| c.starts_with(n)).with_context(|| format!("falta la columna {n} en obras paralizadas"));
    let (cui, obra, inversion, entidad) = (col("CUI")?, col("DESCRIPCION OBRA")?, col("DESCRIPCION DE INVERSION")?, col("ENTIDAD")?);
    let (costo, depto, prov, dist) = (col("COSTO ACTUALIZADO")?, col("DEPARTAMENTO")?, col("PROVINCIA")?, col("DISTRITO")?);
    let (anio, avance, causa) = (col("AÑO INICIO OBRA")?, col("AVANCE F")?, col("CAUSAL DE PARALIZ")?);
    for f in filas {
        let t = |i: usize| f.get(i).map(|c| c.to_string().trim().to_string()).unwrap_or_default();
        let n = |i: usize| t(i).parse::<f64>().unwrap_or(0.0);
        let departamento = t(depto);
        if departamento.is_empty() {
            continue;
        }
        // "P. C. DEL CALLAO" es el Callao.
        let clave = if departamento.contains("CALLAO") { "callao".to_string() } else { crate::autoridades::clave(&departamento) };
        let codigo = t(cui).trim_end_matches(".0").to_string();
        let codigo = if codigo == "0" { String::new() } else { codigo };
        let nombre = if t(obra).is_empty() { t(inversion) } else { t(obra) };
        if !codigo.is_empty() {
            salida.causas.insert(codigo.clone(), t(causa));
        }
        salida.deptos.entry(clave).or_default().push(Paralizada {
            cui: codigo,
            nombre,
            entidad: t(entidad),
            provincia: t(prov),
            distrito: t(dist),
            costo: n(costo),
            avance: n(avance).clamp(0.0, 100.0),
            anio_inicio: t(anio).trim_end_matches(".0").to_string(),
            causa: t(causa),
        });
    }
    for lista in salida.deptos.values_mut() {
        lista.sort_by(|a, b| b.costo.total_cmp(&a.costo));
    }
    Ok(salida)
}
