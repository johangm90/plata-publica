mod autoridades;
mod consorcios;
mod contratos;
mod deptos;
mod fetch;
mod gasto;
mod obras;
mod paralizadas;
mod penalidades;
mod sancionados;
mod sitio;
mod texto;

use anyhow::{Context, Result};
use std::{env, fs, path::Path, time::Instant};

const AYUDA: &str = "Uso:
  plata bajar     descarga los datos del año del MEF y del OECE (algo más de 1 GB)
  plata generar   crea el sitio en dist/ con las 25 regiones";

fn main() -> Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    let crudo = Path::new("data/raw/nacional");
    match args.first().map(String::as_str) {
        Some("bajar") => {
            println!("Bajando los datos del MEF…");
            fetch::bajar(crudo)
        }
        Some("generar") => {
            let inicio = Instant::now();
            let fecha = fs::read_to_string(crudo.join("fecha.txt")).context("no hay datos; primero ejecuta: plata bajar")?;
            let mut pais = gasto::leer(&crudo.join("gasto.zip"))?;
            let mut obras = obras::leer(&crudo.join("inversiones.csv"))?;
            let (mut contratos, directorio) = contratos::leer(&crudo.join("contratos"), fetch::ANIO)?;
            println!("{} contratos firmados en {}", texto::miles(contratos.values().map(|c| c.lista.len() as u64).sum()), fetch::ANIO);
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
            for (entidad, lista) in penalidades::leer(crudo, fetch::ANIO)? {
                match directorio.sedes.get(&entidad) {
                    Some(depto) => {
                        ubicadas += lista.len();
                        penalidades.entry(depto.clone()).or_default().extend(lista);
                    }
                    None => sin_sede += lista.len(),
                }
            }
            println!("{} penalidades a contratistas en {} ({} sin entidad reconocida)", texto::miles(ubicadas as u64), fetch::ANIO, sin_sede);
            let mut regiones = Vec::new();
            for d in &deptos::DEPTOS {
                let gasto = pais.deptos.remove(d.codigo).with_context(|| format!("no hay gasto para {}", d.nombre))?;
                let obras = obras.remove(d.mef).unwrap_or_default();
                let contratos = contratos.remove(d.mef).unwrap_or_default();
                let penalidades = penalidades.remove(d.mef).unwrap_or_default();
                regiones.push(sitio::Region { depto: d, gasto, obras, contratos, penalidades });
            }
            let fecha_contratos = fs::read_to_string(crudo.join("contratos/fecha.txt")).unwrap_or_else(|_| fecha.clone());
            sitio::generar(&pais.total, &regiones, &consorcios, &autoridades, &paralizadas, &sancionados, &directorio.proveedores, fecha.trim(), fecha_contratos.trim(), Path::new("dist"))
        }
        _ => {
            println!("{AYUDA}");
            Ok(())
        }
    }
}
