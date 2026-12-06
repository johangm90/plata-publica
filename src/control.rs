//! Informes de control de la Contraloría publicados en el año, por entidad.
//!
//! Salen del "Buscador de informes de servicios de control". De cada informe se
//! guarda qué se revisó, a quién, de qué tipo fue y cuántos funcionarios quedaron
//! con presunta responsabilidad. El buscador también entrega sus nombres y DNI:
//! eso no se guarda ni se publica aquí.

use anyhow::{Context, Result};
use std::{collections::HashMap, fs, path::Path, time::Duration};

/// Página del buscador, para citarlo como fuente.
pub const BUSCADOR: &str = "https://appbp.contraloria.gob.pe/BuscadorCGR/Informes/inicio.html";
const SERVICIO: &str = "https://appbp.contraloria.gob.pe/BuscadorCGR/Informes/BusquedaInformesCGR.ashx";
const RESUMEN: &str = "https://apps8.contraloria.gob.pe/SPIC/srvDownload/ViewPDF?TIPOARCHIVO=RE&CRES_CODIGO=";
const POR_PAGINA: usize = 1000;

#[derive(Clone, Default)]
pub struct Informe {
    pub codigo: String,
    /// Día en que se publicó, "2026-12-04".
    pub publicado: String,
    pub departamento: String,
    pub provincia: String,
    pub distrito: String,
    pub entidad: String,
    /// "AUDITORIA CUMPLIMIENTO", "VISITA DE CONTROL"…
    pub modalidad: String,
    /// Control previo, simultáneo o posterior.
    pub servicio: String,
    /// Tipos de presunta responsabilidad: P (penal), C (civil), A (administrativa).
    pub responsabilidad: String,
    /// Funcionarios con presunta responsabilidad.
    pub funcionarios: u32,
    pub titulo: String,
}

impl Informe {
    /// Resumen ejecutivo oficial, en PDF.
    pub fn resumen(&self) -> String {
        format!("{RESUMEN}{}", self.codigo)
    }

    fn linea(&self) -> String {
        let l = |s: &str| s.replace(['|', '\n', '\r'], " ").trim().to_string();
        format!(
            "{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
            l(&self.codigo),
            self.publicado,
            l(&self.departamento),
            l(&self.provincia),
            l(&self.distrito),
            l(&self.entidad),
            l(&self.modalidad),
            l(&self.servicio),
            self.responsabilidad,
            self.funcionarios,
            l(&self.titulo)
        )
    }

    fn de_linea(l: &str) -> Option<Informe> {
        let f: Vec<&str> = l.splitn(11, '|').collect();
        (f.len() == 11).then(|| Informe {
            codigo: f[0].into(),
            publicado: f[1].into(),
            departamento: f[2].into(),
            provincia: f[3].into(),
            distrito: f[4].into(),
            entidad: f[5].into(),
            modalidad: f[6].into(),
            servicio: f[7].into(),
            responsabilidad: f[8].into(),
            funcionarios: f[9].parse().unwrap_or(0),
            titulo: f[10].into(),
        })
    }
}

#[derive(Default)]
pub struct Control {
    /// Día del informe más reciente. Vacío si no hay datos.
    pub corte: String,
    /// Informes por entidad, del más reciente al más antiguo.
    por_entidad: HashMap<String, Vec<Informe>>,
    pub total: usize,
}

impl Control {
    /// Informes sobre una municipalidad, ubicada por su departamento, provincia y distrito.
    pub fn municipal(&self, departamento: &str, provincia: &str, distrito: &str, provincial: bool) -> &[Informe] {
        let llave = if provincial { format!("p|{}|{}", clave(departamento), clave(provincia)) } else { format!("d|{}|{}|{}", clave(departamento), clave(provincia), clave(distrito)) };
        self.por_entidad.get(&llave).map(Vec::as_slice).unwrap_or(&[])
    }

    /// Informes sobre el gobierno regional y sus dependencias.
    pub fn regional(&self, departamento: &str) -> &[Informe] {
        self.por_entidad.get(&format!("r|{}", clave(departamento))).map(Vec::as_slice).unwrap_or(&[])
    }
}

/// Nombre sin tildes, signos ni espacios, para cruzar con el MEF.
fn clave(s: &str) -> String {
    // La Contraloría escribe «P. C. DEL CALLAO».
    if s.to_uppercase().contains("CALLAO") && s.contains('.') {
        return "callao".to_string();
    }
    crate::autoridades::clave(s)
}

/// Bajo qué llave se guarda un informe: municipalidad distrital, provincial o gobierno regional.
fn llave(i: &Informe) -> Option<String> {
    let e = crate::texto::sin_tildes(&i.entidad).to_uppercase();
    if e.starts_with("MUNICIPALIDAD PROVINCIAL") || e.starts_with("MUNICIPALIDAD METROPOLITANA") {
        Some(format!("p|{}|{}", clave(&i.departamento), clave(&i.provincia)))
    } else if e.starts_with("MUNICIPALIDAD DISTRITAL") {
        Some(format!("d|{}|{}|{}", clave(&i.departamento), clave(&i.provincia), clave(&i.distrito)))
    } else if e.starts_with("GOBIERNO REGIONAL") {
        Some(format!("r|{}", clave(&i.departamento)))
    } else {
        None
    }
}

fn archivo(dir: &Path, anio: u16) -> std::path::PathBuf {
    dir.join(format!("control-{anio}.txt"))
}

pub fn leer(dir: &Path, anio: u16) -> Control {
    let mut c = Control::default();
    let Ok(texto) = fs::read_to_string(archivo(dir, anio)) else { return c };
    for i in texto.lines().filter_map(Informe::de_linea) {
        if i.publicado > c.corte {
            c.corte = i.publicado.clone();
        }
        c.total += 1;
        if let Some(l) = llave(&i) {
            c.por_entidad.entry(l).or_default().push(i);
        }
    }
    for v in c.por_entidad.values_mut() {
        v.sort_by(|a, b| b.publicado.cmp(&a.publicado));
    }
    c
}

/// Trae los informes publicados en el año. La primera vez baja todo el año; después,
/// solo los últimos días, y los suma a lo que ya tenía.
pub fn bajar(dir: &Path, anio: u16, hoy: &str, agente: &ureq::Agent) -> Result<()> {
    let ruta = archivo(dir, anio);
    let mut informes: HashMap<String, Informe> = fs::read_to_string(&ruta).unwrap_or_default().lines().filter_map(Informe::de_linea).map(|i| (i.codigo.clone(), i)).collect();
    let ultimo = informes.values().map(|i| i.publicado.as_str()).max().unwrap_or("").to_string();
    // Se vuelve unos días atrás por si algún informe se publicó con fecha anterior.
    let desde = if ultimo.is_empty() { format!("01/01/{anio}") } else { dia_peruano(&crate::texto::dias_antes(&ultimo, 10)).unwrap_or(format!("01/01/{anio}")) };
    let desde = if desde.ends_with(&anio.to_string()) { desde } else { format!("01/01/{anio}") };
    let hasta = if hoy.starts_with(&anio.to_string()) { dia_peruano(hoy).context("fecha inválida")? } else { format!("31/12/{anio}") };
    let antes = informes.len();
    // Se pide mes por mes: el buscador se corta cuando una sola consulta trae demasiadas páginas.
    let (m_ini, m_fin): (usize, usize) = (desde[3..5].parse()?, hasta[3..5].parse()?);
    let mut fallo = None;
    'meses: for m in m_ini..=m_fin {
        let ini = if m == m_ini { desde.clone() } else { format!("01/{m:02}/{anio}") };
        let fin = if m == m_fin { hasta.clone() } else { format!("{}/{m:02}/{anio}", crate::texto::dias_del_mes(anio as i64, m)) };
        let mut pagina = 1;
        loop {
            let mut intento = 1;
            let (lote, paginas) = loop {
                match pedir(agente, &ini, &fin, pagina) {
                    Ok(r) => break r,
                    // Si ni la primera consulta responde, el portal no acepta esta conexión: no se insiste.
                    Err(e) if intento >= 4 || (m == m_ini && pagina == 1) => {
                        fallo = Some(e.context(format!("al pedir los informes de control del {ini} al {fin}, página {pagina}")));
                        break 'meses;
                    }
                    Err(_) => {
                        std::thread::sleep(Duration::from_secs(5 * intento));
                        intento += 1;
                    }
                }
            };
            let n = lote.len();
            for i in lote {
                informes.insert(i.codigo.clone(), i);
            }
            if n < POR_PAGINA || pagina >= paginas {
                break;
            }
            pagina += 1;
            std::thread::sleep(Duration::from_millis(300));
        }
    }
    let mut lista: Vec<&Informe> = informes.values().collect();
    lista.sort_by(|a, b| b.publicado.cmp(&a.publicado).then(a.codigo.cmp(&b.codigo)));
    let texto: String = lista.iter().map(|i| i.linea() + "\n").collect();
    fs::write(&ruta, texto)?;
    println!("  informes de control: {} ({} nuevos)", informes.len(), informes.len() - antes);
    // Lo que sí llegó queda guardado; la próxima vez se completa lo que faltó.
    match fallo {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

/// "2026-12-04" -> "04/12/2026".
fn dia_peruano(d: &str) -> Option<String> {
    let (a, m, dia) = crate::texto::partes(d)?;
    Some(format!("{dia:02}/{m:02}/{a}"))
}

fn pedir(agente: &ureq::Agent, desde: &str, hasta: &str, pagina: usize) -> Result<(Vec<Informe>, usize)> {
    let (tam, pag) = (POR_PAGINA.to_string(), pagina.to_string());
    let mut campos: Vec<(&str, &str)> = vec![
        ("ActionPage", "TransportType"),
        ("Action", "loadInformesElastic"),
        ("PageSize", &tam),
        ("PageNumber", &pag),
        ("pFechaInicio", desde),
        ("pFechaHasta", hasta),
        ("pFechaInicioEjec", "01/01/1800"),
        ("pFechaFinEjec", "01/01/3000"),
    ];
    for vacio in ["pGeneral", "pAnio", "pEntidad", "pSector", "pModalidadServicio", "pReconstruccion", "pReconstruccionDepa", "pServicio", "pDepartamento", "pResponsabilidad", "pCovid", "pCovidDepa", "pNivelGobierno", "pProvincia", "pDistrito", "pAnioFinEjec", "pEsConResponsabilidad", "pEvento", "pOperativo"] {
        campos.push((vacio, ""));
    }
    let texto = agente.post(SERVICIO).send_form(&campos)?.into_string()?;
    let datos: serde_json::Value = serde_json::from_str(&texto).context("la Contraloría no devolvió una lista de informes")?;
    let filas = datos.as_array().context("la Contraloría no devolvió una lista de informes")?;
    let mut paginas = 1;
    let mut salida = Vec::new();
    for f in filas {
        let t = |k: &str| f.get(k).and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
        // El total llega unas veces como número y otras como texto.
        if let Some(p) = f.get("TotalPages").and_then(|v| v.as_u64().or_else(|| v.as_str()?.trim().parse().ok())) {
            paginas = p as usize;
        }
        let codigo = t("CodigoInforme");
        let publicado = t("FechaPublicacion").replace('/', "-");
        if codigo.is_empty() || publicado.len() != 10 || !codigo.bytes().all(|b| b.is_ascii_alphanumeric()) {
            continue;
        }
        let crudo = t("Responsabilidad").to_uppercase();
        let mut responsabilidad = String::new();
        for (marca, letra) in [("PENAL", 'P'), ("CIVIL", 'C'), ("ADMINISTRATIV", 'A')] {
            if crudo.contains(marca) {
                responsabilidad.push(letra);
            }
        }
        // De los funcionarios solo se guarda cuántos son.
        salida.push(Informe {
            codigo,
            publicado,
            departamento: t("Departamento"),
            provincia: t("Provincia"),
            distrito: t("Distrito"),
            entidad: t("Entidad"),
            modalidad: t("ModalidadServicio"),
            servicio: t("ServicioControl"),
            responsabilidad,
            funcionarios: t("TotalFuncionarios").parse().unwrap_or(0),
            titulo: t("Descripcion"),
        });
    }
    Ok((salida, paginas))
}
