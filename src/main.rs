#[macro_use]
mod lengua;
mod autoridades;
mod consorcios;
mod contratos;
mod control;
mod deptos;
mod fetch;
mod gasto;
mod obras;
mod paralizadas;
mod penalidades;
mod resumen;
mod sancionados;
mod sitio;
mod texto;

use anyhow::{Context, Result};
use std::{env, fs, path::Path, time::Instant};

const AYUDA: &str = "Uso:
  plata bajar     descarga los datos del año del MEF y del OECE (algo más de 1 GB)
  plata generar   crea el sitio en dist/ con las 25 regiones, en cada lengua lista
  plata textos qu pone al día textos/qu.txt, los textos que hay que traducir al quechua
                  (lenguas: qu quechua, ay aimara)";

fn main() -> Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    let crudo = Path::new("data/raw/nacional");
    match args.first().map(String::as_str) {
        Some("bajar") => {
            println!("Bajando los datos del MEF…");
            fetch::bajar(crudo)
        }
        // Solo los informes de control, sin volver a bajar lo demás.
        Some("control") => {
            let hoy = texto::hoy_en_lima();
            let anio: u16 = fs::read_to_string(crudo.join("anio.txt")).ok().and_then(|a| a.trim().parse().ok()).unwrap_or(hoy[..4].parse()?);
            control::bajar(crudo, anio, &hoy, &fetch::agente())
        }
        Some("textos") => {
            let codigo = args.get(1).map(String::as_str).unwrap_or("");
            let l = lengua::por_codigo(codigo).filter(|l| l.codigo != "es").context("di qué lengua: plata textos qu (o ay)")?;
            fs::create_dir_all("textos")?;
            let ruta = Path::new("textos").join(format!("{codigo}.txt"));
            let fuentes = lengua::fuentes();
            let (hechos, total) = lengua::actualizar(&ruta, l, &fuentes.iter().map(String::as_str).collect::<Vec<_>>())?;
            println!("{}: {hechos} de {total} textos traducidos. Para publicarse necesita {:.0}%.", ruta.display(), lengua::MINIMO * 100.0);
            Ok(())
        }
        Some("generar") => {
            let inicio = Instant::now();
            let fecha = fs::read_to_string(crudo.join("fecha.txt")).context("no hay datos; primero ejecuta: plata bajar")?;
            // El año lo dejó escrito `bajar`; con datos antiguos, es el de la fecha.
            let anio = fs::read_to_string(crudo.join("anio.txt")).ok().and_then(|a| a.trim().parse().ok()).or_else(|| fecha.get(..4)?.parse().ok()).context("no sé de qué año son los datos")?;
            fetch::fijar_anio(anio);
            let mut pais = gasto::leer(&crudo.join("gasto.zip"))?;
            // Resumen del año en curso (queda guardado para el año que viene) y del anterior.
            resumen::escribir(&crudo.join(format!("resumen-{anio}.txt")), &resumen::de(&pais))?;
            let ruta_anterior = crudo.join(format!("resumen-{}.txt", anio - 1));
            let zip_anterior = crudo.join("gasto-anterior.zip");
            if zip_anterior.exists() {
                match gasto::leer(&zip_anterior) {
                    Ok(p) => resumen::escribir(&ruta_anterior, &resumen::de(&p))?,
                    Err(e) => println!("aviso: no pude leer el gasto del año anterior ({e:#})"),
                }
            }
            let anterior = resumen::leer(&ruta_anterior);
            println!("resumen de {}: {} entidades", anio - 1, texto::miles(anterior.len() as u64));
            let mut obras = obras::leer(&crudo.join("inversiones.csv"))?;
            let (mut contratos, directorio) = contratos::leer(&crudo.join("contratos"), fetch::anio())?;
            println!("{} contratos firmados en {}", texto::miles(contratos.values().map(|c| c.lista.len() as u64).sum()), fetch::anio());
            println!("{} filas de gasto leídas en {} s", texto::miles(pais.filas), inicio.elapsed().as_secs());
            let consorcios = consorcios::leer(&crudo.join("consorcios"))?;
            println!("{} consorcios con integrantes conocidos", texto::miles(consorcios.len() as u64));
            let autoridades = autoridades::leer(crudo)?;
            println!("{} alcaldes en el archivo del JNE ({})", texto::miles(autoridades.alcaldes() as u64), autoridades.fecha);
            let paralizadas = paralizadas::leer(crudo)?;
            println!("{} obras paralizadas según la Contraloría ({})", texto::miles(paralizadas.total() as u64), paralizadas.corte);
            let sancionados = sancionados::leer(crudo)?;
            // Las penalidades no dicen de qué región son: se ubican por la sede de la entidad que las aplicó.
            let mut penalidades: std::collections::HashMap<String, Vec<penalidades::Penalidad>> = std::collections::HashMap::new();
            let (mut ubicadas, mut sin_sede) = (0, 0);
            for (entidad, lista) in penalidades::leer(crudo, fetch::anio())? {
                match directorio.sedes.get(&entidad) {
                    Some(depto) => {
                        ubicadas += lista.len();
                        penalidades.entry(depto.clone()).or_default().extend(lista);
                    }
                    None => sin_sede += lista.len(),
                }
            }
            println!("{} penalidades a contratistas en {} ({} sin entidad reconocida)", texto::miles(ubicadas as u64), fetch::anio(), sin_sede);
            let mut regiones = Vec::new();
            for d in &deptos::DEPTOS {
                let gasto = pais.deptos.remove(d.codigo).with_context(|| format!("no hay gasto para {}", d.nombre))?;
                let obras = obras.remove(d.mef).unwrap_or_default();
                let contratos = contratos.remove(d.mef).unwrap_or_default();
                let penalidades = penalidades.remove(d.mef).unwrap_or_default();
                regiones.push(sitio::Region { depto: d, gasto, obras, contratos, penalidades });
            }
            let fecha_contratos = fs::read_to_string(crudo.join("contratos/fecha.txt")).unwrap_or_else(|_| fecha.clone());
            let control = control::leer(crudo, fetch::anio());
            println!("{} informes de control de la Contraloría", texto::miles(control.total as u64));
            // Las que abarcan varios departamentos no son de ninguna región.
            let varias = obras.remove("-MUL.DEP-").unwrap_or_default();
            for (l, textos) in lengua::elegir(Path::new("textos"))? {
                lengua::fijar(l, textos);
                sitio::generar(&pais.total, &regiones, &varias, &consorcios, &autoridades, &paralizadas, &sancionados, &control, &directorio.proveedores, &anterior, fecha.trim(), fecha_contratos.trim(), Path::new("dist"))?;
            }
            Ok(())
        }
        _ => {
            println!("{AYUDA}");
            Ok(())
        }
    }
}
