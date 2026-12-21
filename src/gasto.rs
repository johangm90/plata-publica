//! Resume el archivo nacional de gasto del MEF (más de diez millones de
//! filas) en lo que cabe en una pantalla de celular, región por región.

use anyhow::{Context, Result};
use std::{collections::HashMap, fs::File, io::BufReader, path::Path};

#[derive(Default, Clone, Copy)]
pub struct Monto {
    /// Presupuesto vigente (PIM).
    pub presupuesto: f64,
    /// Lo ya gastado (devengado).
    pub gastado: f64,
}

impl Monto {
    fn sumar(&mut self, pim: f64, dev: f64) {
        self.presupuesto += pim;
        self.gastado += dev;
    }
    pub fn falta(&self) -> f64 {
        (self.presupuesto - self.gastado).max(0.0)
    }
}

#[derive(Default)]
pub struct Municipalidad {
    /// Código de seis dígitos del distrito donde está la municipalidad.
    pub ubigeo: String,
    pub nombre: String,
    pub provincia: String,
    /// Nombre del distrito donde está (para cruzarla con otras fuentes).
    pub distrito: String,
    /// Código de la unidad ejecutora en el MEF.
    pub ejecutora: String,
    pub total: Monto,
    pub funciones: HashMap<String, Monto>,
    pub tipos: HashMap<String, Monto>,
    /// Por origen de la plata (rubro): canon, Foncomun, impuestos municipales…
    pub fuentes: HashMap<String, Monto>,
    /// Gastado en cada mes; el índice 0 es enero.
    pub meses: [f64; 12],
}

/// El gasto dentro de un territorio: una región o todo el país.
#[derive(Default)]
pub struct Gasto {
    pub total: Monto,
    pub nacional: Monto,
    pub regional: Monto,
    pub municipal: Monto,
    /// Solo proyectos de inversión (obras).
    pub obras: Monto,
    pub funciones: Vec<(String, Monto)>,
    /// Por tipo de gasto (genérica): sueldos, compras, obras…
    pub tipos: Vec<(String, Monto)>,
    /// El nivel regional separado por pliego: en Lima conviven el Gobierno Regional
    /// (provincias) y la Municipalidad Metropolitana, que cumple funciones regionales.
    pub regionales: Vec<(String, Monto)>,
    /// Por origen de la plata (rubro): impuestos, canon, préstamos…
    pub fuentes: Vec<(String, Monto)>,
    /// Gastado en cada mes; el índice 0 es enero.
    pub meses: [f64; 12],
    pub municipalidades: Vec<Municipalidad>,
}

#[derive(Default)]
struct Acumulador {
    g: Gasto,
    funciones: HashMap<String, Monto>,
    tipos: HashMap<String, Monto>,
    fuentes: HashMap<String, Monto>,
    regionales: HashMap<String, Monto>,
    munis: HashMap<String, Municipalidad>,
}

impl Acumulador {
    fn terminar(mut self) -> Gasto {
        self.g.funciones = ordenar(self.funciones);
        self.g.tipos = ordenar(self.tipos);
        self.g.fuentes = ordenar(self.fuentes);
        self.g.regionales = ordenar(self.regionales);
        self.g.municipalidades = self.munis.into_values().collect();
        // Los empates se ordenan por código: el sitio sale igual en cada corrida.
        self.g.municipalidades.sort_by(|a, b| b.total.presupuesto.total_cmp(&a.total.presupuesto).then_with(|| a.ejecutora.cmp(&b.ejecutora)));
        self.g
    }
}

/// De mayor a menor presupuesto.
pub fn ordenar(mapa: HashMap<String, Monto>) -> Vec<(String, Monto)> {
    let mut v: Vec<_> = mapa.into_iter().collect();
    v.sort_by(|a, b| b.1.presupuesto.total_cmp(&a.1.presupuesto).then_with(|| a.0.cmp(&b.0)));
    v

}

fn sumar_en(mapa: &mut HashMap<String, Monto>, clave: &str, pim: f64, dev: f64) {
    match mapa.get_mut(clave) {
        Some(m) => m.sumar(pim, dev),
        None => {
            mapa.insert(clave.to_string(), Monto { presupuesto: pim, gastado: dev });
        }
    }
}

pub struct Pais {
    pub total: Gasto,
    /// Por código de departamento ("04" es Arequipa), según dónde se gasta.
    pub deptos: HashMap<String, Gasto>,
    pub filas: u64,
}

/// Lee el CSV directamente desde el zip, sin descomprimirlo en disco (son 10 GB).
pub fn leer(zip: &Path) -> Result<Pais> {
    let archivo = File::open(zip).with_context(|| format!("no pude abrir {}", zip.display()))?;
    let mut zip = zip::ZipArchive::new(BufReader::new(archivo))?;
    let entrada = zip.by_index(0)?;
    let mut lector = csv::Reader::from_reader(BufReader::with_capacity(1 << 20, entrada));

    let cabecera = lector.headers()?.clone();
    let col = |nombre: &str| -> Result<usize> {
        cabecera.iter().position(|h| h.trim_start_matches('\u{feff}') == nombre).with_context(|| format!("falta la columna {nombre}"))
    };
    let (c_mes, c_nivel, c_ejec, c_ejec_nom) = (col("MES_EJE")?, col("NIVEL_GOBIERNO")?, col("SEC_EJEC")?, col("EJECUTORA_NOMBRE")?);
    let (c_dep_ejec, c_prov, c_dep) = (col("DEPARTAMENTO_EJECUTORA")?, col("PROVINCIA_EJECUTORA_NOMBRE")?, col("DEPARTAMENTO_META")?);
    let (c_tipo, c_funcion) = (col("TIPO_ACT_PROY_NOMBRE")?, col("FUNCION_NOMBRE")?);
    let (c_generica, c_rubro, c_pliego) = (col("GENERICA_NOMBRE")?, col("RUBRO_NOMBRE")?, col("PLIEGO_NOMBRE")?);
    let (c_prov_cod, c_dist_cod) = (col("PROVINCIA_EJECUTORA")?, col("DISTRITO_EJECUTORA")?);
    let c_dist = col("DISTRITO_EJECUTORA_NOMBRE")?;
    let (c_pim, c_dev) = (col("MONTO_PIM")?, col("MONTO_DEVENGADO")?);

    let mut pais = Acumulador::default();
    let mut deptos: HashMap<String, Acumulador> = HashMap::new();
    let mut filas = 0u64;
    let mut fila = csv::ByteRecord::new();

    while lector.read_byte_record(&mut fila)? {
        let txt = |i: usize| std::str::from_utf8(fila.get(i).unwrap_or(b"")).unwrap_or("");
        let num = |i: usize| txt(i).parse::<f64>().unwrap_or(0.0);
        let (pim, dev) = (num(c_pim), num(c_dev));
        filas += 1;
        if pim == 0.0 && dev == 0.0 {
            continue;
        }
        let es_obra = txt(c_tipo) == "PROYECTO";
        let mes = txt(c_mes).parse::<usize>().unwrap_or(0);
        let depto = txt(c_dep);
        if !deptos.contains_key(depto) {
            deptos.insert(depto.to_string(), Acumulador::default());
        }
        for (a, es_region) in [(&mut pais, false), (deptos.get_mut(depto).unwrap(), true)] {
            a.g.total.sumar(pim, dev);
            if es_obra {
                a.g.obras.sumar(pim, dev);
            }
            match txt(c_nivel) {
                "E" => a.g.nacional.sumar(pim, dev),
                "R" => {
                    a.g.regional.sumar(pim, dev);
                    sumar_en(&mut a.regionales, txt(c_pliego), pim, dev);
                }
                "M" => {
                    a.g.municipal.sumar(pim, dev);
                    // Solo municipalidades del propio departamento: las de fuera que
                    // gastan algo aquí cuentan en el total, pero no en la lista.
                    if es_region && txt(c_dep_ejec) == depto && txt(c_ejec_nom).starts_with("MUNICIPALIDAD") {
                        if !a.munis.contains_key(txt(c_ejec)) {
                            a.munis.insert(
                                txt(c_ejec).to_string(),
                                Municipalidad {
                                    ubigeo: format!("{depto}{}{}", txt(c_prov_cod), txt(c_dist_cod)),
                                    nombre: txt(c_ejec_nom).to_string(),
                                    provincia: txt(c_prov).to_string(),
                                    distrito: txt(c_dist).to_string(),
                                    ejecutora: txt(c_ejec).to_string(),
                                    ..Default::default()
                                },
                            );
                        }
                        let muni = a.munis.get_mut(txt(c_ejec)).unwrap();
                        muni.total.sumar(pim, dev);
                        sumar_en(&mut muni.funciones, txt(c_funcion), pim, dev);
                        sumar_en(&mut muni.tipos, txt(c_generica), pim, dev);
                        sumar_en(&mut muni.fuentes, txt(c_rubro), pim, dev);
                        if (1..=12).contains(&mes) {
                            muni.meses[mes - 1] += dev;
                        }
                    }
                }
                _ => {}
            }
            sumar_en(&mut a.funciones, txt(c_funcion), pim, dev);
            sumar_en(&mut a.tipos, txt(c_generica), pim, dev);
            sumar_en(&mut a.fuentes, txt(c_rubro), pim, dev);
            if (1..=12).contains(&mes) {
                a.g.meses[mes - 1] += dev;
            }
        }
    }

    Ok(Pais { total: pais.terminar(), deptos: deptos.into_iter().map(|(k, a)| (k, a.terminar())).collect(), filas })
}
