//! Contratos del Estado publicados por el OECE en formato de contrataciones
//! abiertas (OCDS). Cada zip mensual agrupa los procesos convocados ese mes
//! y se va actualizando a medida que se firman sus contratos.

use anyhow::{Context, Result};
use std::{
    collections::HashMap,
    fs::File,
    io::{BufReader, Read, Seek},
    path::Path,
};

pub struct Contrato {
    /// Identificador del proceso (OCID), para enlazar a su ficha oficial.
    pub ocid: String,
    pub descripcion: String,
    pub comprador: String,
    pub comprador_id: String,
    pub proveedor: String,
    /// "PE-RUC-20604750866" o un código interno si es un consorcio.
    pub proveedor_id: String,
    pub monto: f64,
    /// Fecha de firma, "2026-11-12".
    pub firma: String,
    pub metodo: String,
    /// Código único de inversión, si el contrato pertenece a una obra.
    pub cui: String,
}

#[derive(Default)]
pub struct Contratos {
    /// Contratos en soles firmados en el año, de mayor a menor monto.
    pub lista: Vec<Contrato>,
    /// Contratos en otra moneda, que no entran en las sumas.
    pub otras_monedas: usize,
}

/// Lo que los contratos dicen de entidades y proveedores, para cruzar otros archivos del OECE.
#[derive(Default)]
pub struct Directorio {
    /// Nombre de la entidad (clave sin tildes ni signos) -> departamento de su sede.
    pub sedes: HashMap<String, String>,
    /// RUC -> nombre del proveedor.
    pub proveedores: HashMap<String, String>,
}

/// Lee una tabla CSV de dentro del zip y entrega, fila por fila, las columnas pedidas.
fn tabla<R: Read + Seek>(zip: &mut zip::ZipArchive<R>, nombre: &str, columnas: &[&str], mut cada: impl FnMut(&[&str])) -> Result<()> {
    let entrada = zip.by_name(nombre).with_context(|| format!("falta {nombre} en el zip"))?;
    let mut lector = csv::ReaderBuilder::new().flexible(true).from_reader(BufReader::new(entrada));
    let cabecera = lector.headers()?.clone();
    let mut pos = Vec::new();
    for c in columnas {
        pos.push(cabecera.iter().position(|h| h.trim_start_matches('\u{feff}') == *c).with_context(|| format!("falta la columna «{c}» en {nombre}"))?);
    }
    let mut fila = csv::StringRecord::new();
    while lector.read_record(&mut fila)? {
        let campos: Vec<&str> = pos.iter().map(|&i| fila.get(i).unwrap_or("").trim()).collect();
        cada(&campos);
    }
    Ok(())
}

/// Lee todos los zips de `dir` y devuelve los contratos en soles firmados en `anio`,
/// por el departamento (en mayúsculas) donde tiene su sede la entidad compradora.
pub fn leer(dir: &Path, anio: u16) -> Result<(HashMap<String, Contratos>, Directorio)> {
    let mut salida: HashMap<String, Contratos> = HashMap::new();
    let mut directorio = Directorio::default();
    let Ok(entradas) = std::fs::read_dir(dir) else { return Ok((salida, directorio)) };
    let prefijo = format!("{anio}-");
    let p = "Entrega compilada:";

    for entrada in entradas {
        let ruta = entrada?.path();
        if ruta.extension().and_then(|e| e.to_str()) != Some("zip") {
            continue;
        }
        let mut zip = zip::ZipArchive::new(BufReader::new(File::open(&ruta)?)).with_context(|| format!("zip dañado: {}", ruta.display()))?;

        // Proceso -> (comprador, nombre, método, obra).
        let mut procesos: HashMap<String, (String, String, String, String)> = HashMap::new();
        tabla(
            &mut zip,
            "Registros.csv",
            &[
                "Open Contracting ID",
                &format!("{p}Comprador:ID de Organización"),
                &format!("{p}Comprador:Nombre de la Organización"),
                &format!("{p}Licitación:Detalles del método de contratación"),
                &format!("{p}Planeación:Presupuesto:Identificador de proyecto"),
            ],
            |f| {
                procesos.insert(f[0].to_string(), (f[1].to_string(), f[2].to_string(), f[3].to_string(), f[4].to_string()));
            },
        )?;

        // Entidad compradora -> departamento de su sede.
        let mut sedes: HashMap<String, String> = HashMap::new();
        tabla(
            &mut zip,
            "Ent_PartesInvolucradas.csv",
            &[
                &format!("{p}Partes involucradas:ID de Entidad"),
                &format!("{p}Partes involucradas:Roles de las partes"),
                &format!("{p}Partes involucradas:Dirección:Departamento"),
            ],
            |f| {
                if f[1].contains("buyer") && !sedes.contains_key(f[0]) {
                    sedes.insert(f[0].to_string(), f[2].to_string());
                }
            },
        )?;

        for (id, nombre, _, _) in procesos.values() {
            if let Some(depto) = sedes.get(id) {
                directorio.sedes.insert(crate::autoridades::clave(nombre), depto.clone());
            }
        }

        // Adjudicación -> proveedor ganador.
        let mut ganadores: HashMap<String, (String, String)> = HashMap::new();
        tabla(
            &mut zip,
            "Ent_Adj_Proveedores.csv",
            &[
                &format!("{p}Adjudicaciones:ID de Adjudicación"),
                &format!("{p}Adjudicaciones:Proveedores:ID de Organización"),
                &format!("{p}Adjudicaciones:Proveedores:Nombre de la Organización"),
            ],
            |f| {
                ganadores.insert(f[0].to_string(), (f[1].to_string(), f[2].to_string()));
                if let Some(ruc) = f[1].strip_prefix("PE-RUC-") {
                    directorio.proveedores.insert(ruc.to_string(), f[2].to_string());
                }
            },
        )?;

        tabla(
            &mut zip,
            "Ent_Contratos.csv",
            &[
                "Open Contracting ID",
                &format!("{p}Contratos:ID de Adjudicación"),
                &format!("{p}Contratos:Descripción del contrato"),
                &format!("{p}Contratos:Valor:Monto"),
                &format!("{p}Contratos:Valor:Moneda"),
                &format!("{p}Contratos:Fecha de firma"),
            ],
            |f| {
                if !f[5].starts_with(&prefijo) {
                    return;
                }
                let Some((comprador_id, comprador, metodo, cui)) = procesos.get(f[0]) else { return };
                let depto = sedes.get(comprador_id).cloned().unwrap_or_default();
                let grupo = salida.entry(depto).or_default();
                if f[4] != "PEN" {
                    grupo.otras_monedas += 1;
                    return;
                }
                let (proveedor_id, proveedor) = ganadores.get(f[1]).cloned().unwrap_or_default();
                grupo.lista.push(Contrato {
                    ocid: f[0].to_string(),
                    descripcion: f[2].to_string(),
                    comprador: comprador.clone(),
                    comprador_id: comprador_id.clone(),
                    proveedor,
                    proveedor_id,
                    monto: f[3].parse().unwrap_or(0.0),
                    firma: f[5].chars().take(10).collect(),
                    metodo: metodo.clone(),
                    cui: cui.clone(),
                });
            },
        )?;
    }
    for grupo in salida.values_mut() {
        grupo.lista.sort_by(|a, b| b.monto.total_cmp(&a.monto));
    }
    Ok((salida, directorio))
}
