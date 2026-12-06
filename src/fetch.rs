//! Descarga los archivos nacionales: gasto e inversiones del MEF (~900 MB)
//! y los contratos mensuales del OECE.

use anyhow::{Context, Result};
use std::{fs, io, path::Path, time::Duration};

/// Año fiscal que se publica. Al cambiar de año basta actualizar este número:
/// el MEF nombra el archivo de gasto con el año.
pub const ANIO: u16 = 2026;

const BASE: &str = "https://fs.datosabiertos.mef.gob.pe/datastorefiles";
const AGENTE: &str = "plata-publica/0.1 (sitio ciudadano hecho con datos abiertos)";

pub fn bajar(dir: &Path) -> Result<()> {
    fs::create_dir_all(dir)?;
    // "Presupuesto y Ejecución de Gasto", archivo diario del año.
    archivo(&format!("{BASE}/{ANIO}-Gasto-Diario.zip"), &dir.join("gasto.zip"))?;
    // "Detalle de inversiones" de Invierte.pe.
    archivo(&format!("{BASE}/DETALLE_INVERSIONES.csv"), &dir.join("inversiones.csv"))?;
    let hoy = crate::texto::hoy_en_lima();
    fs::write(dir.join("fecha.txt"), &hoy)?;

    // Contrataciones abiertas del OECE: un zip por mes de convocatoria. Se bajan
    // el año anterior y el actual porque un proceso convocado el año pasado
    // puede firmar su contrato este año.
    let contratos = dir.join("contratos");
    fs::create_dir_all(&contratos)?;
    let (anio, mes_actual, _) = crate::texto::partes(&hoy).context("fecha inválida")?;
    for a in [ANIO - 1, ANIO] {
        for m in 1..=12usize {
            if a as i64 == anio && m > mes_actual {
                break;
            }
            let url = format!("https://contratacionesabiertas.oece.gob.pe/api/v1/file/seace_v3/csv/{a}/{m:02}/es");
            archivo(&url, &contratos.join(format!("{a}-{m:02}.zip")))?;
        }
    }

    // Integrantes de consorcios (CONOSCE, OECE). La carpeta "67ae6c4a" de la
    // dirección es un código del portal: si la descarga falla, hay que buscar
    // la dirección nueva en bi.seace.gob.pe (Proveedores y Consorcios).
    let consorcios = dir.join("consorcios");
    fs::create_dir_all(&consorcios)?;
    for a in [ANIO - 1, ANIO] {
        let url = format!("https://conosce.osce.gob.pe/buscador/assets/67ae6c4a/reportes/consorcios/{a}/CONSORCIO{a}_0.xlsx");
        archivo(&url, &consorcios.join(format!("{a}.xlsx")))?;
    }
    Ok(())
}

fn archivo(url: &str, destino: &Path) -> Result<()> {
    let agente = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(30))
        .timeout_read(Duration::from_secs(120))
        .user_agent(AGENTE)
        .build();
    let nombre = destino.file_name().unwrap().to_string_lossy().to_string();
    let resp = agente.get(url).call().with_context(|| format!("al pedir {nombre}"))?;
    let tmp = destino.with_extension("parcial");
    let bytes = io::copy(&mut resp.into_reader(), &mut fs::File::create(&tmp)?)?;
    fs::rename(&tmp, destino)?;
    println!("  {nombre}: {} MB", bytes / 1_000_000);
    Ok(())
}
