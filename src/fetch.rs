//! Descarga los archivos nacionales: gasto e inversiones del MEF (~900 MB)
//! los contratos mensuales del OECE
//! y las autoridades vigentes del JNE.

use anyhow::{Context, Result};
use std::{fs, io, path::Path, time::Duration};

use std::sync::atomic::{AtomicU16, Ordering};

/// Año fiscal que se publica. Lo decide `bajar`: el año en curso en Lima si el
/// MEF ya publicó su archivo de gasto, o el anterior mientras no lo haya hecho.
static ANIO_FISCAL: AtomicU16 = AtomicU16::new(0);

pub fn anio() -> u16 {
    ANIO_FISCAL.load(Ordering::Relaxed)
}

pub fn fijar_anio(a: u16) {
    ANIO_FISCAL.store(a, Ordering::Relaxed);
}

/// Para escribir el año dentro de un texto: `format!("Presupuesto {ANIO}")`.
pub struct Anio;
pub const ANIO: Anio = Anio;

impl std::fmt::Display for Anio {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{}", anio())
    }
}

const BASE: &str = "https://fs.datosabiertos.mef.gob.pe/datastorefiles";
const AGENTE: &str = "plata-publica/0.1 (sitio ciudadano hecho con datos abiertos)";

pub fn bajar(dir: &Path) -> Result<()> {
    fs::create_dir_all(dir)?;
    // "Presupuesto y Ejecución de Gasto", archivo diario del año.
    // El MEF reescribe este archivo cada día; si se baja mientras lo está subiendo
    // llega a medias. Se comprueba que el zip abra y, si no, se espera y se reintenta.
    let gasto = dir.join("gasto.zip");
    let hoy = crate::texto::hoy_en_lima();
    let (anio_actual, mes_actual, _) = crate::texto::partes(&hoy).context("fecha inválida")?;
    // En los primeros días de enero el archivo del año nuevo todavía no existe:
    // se sigue con el del año anterior hasta que aparezca.
    let nuevo = format!("{BASE}/{anio_actual}-Gasto-Diario.zip");
    let existe = !matches!(agente().head(&nuevo).call(), Err(ureq::Error::Status(404, _)));
    fijar_anio(if existe { anio_actual as u16 } else { anio_actual as u16 - 1 });
    if !existe {
        println!("  aviso: el MEF aún no publica el gasto de {anio_actual}; sigo con {ANIO}");
    }
    fs::write(dir.join("anio.txt"), anio().to_string())?;
    let mut intento = 1;
    loop {
        archivo(&format!("{BASE}/{ANIO}-Gasto-Diario.zip"), &gasto)?;
        if zip::ZipArchive::new(fs::File::open(&gasto)?).is_ok() {
            break;
        }
        anyhow::ensure!(intento < 8, "el archivo de gasto del MEF sigue incompleto después de {intento} intentos");
        println!("  aviso: el archivo de gasto llegó incompleto (el MEF lo está actualizando); reintento en 3 minutos");
        std::thread::sleep(Duration::from_secs(180));
        intento += 1;
    }
    // "Detalle de inversiones" de Invierte.pe.
    archivo(&format!("{BASE}/DETALLE_INVERSIONES.csv"), &dir.join("inversiones.csv"))?;
    fs::write(dir.join("fecha.txt"), &hoy)?;

    // El año anterior se sigue ajustando unos meses después de cerrar (pagos de
    // diciembre que se registran tarde): hasta marzo se vuelve a bajar para que
    // su resumen quede con las cifras finales.
    let anterior = dir.join("gasto-anterior.zip");
    if anio() as i64 == anio_actual && mes_actual <= 3 {
        if let Err(e) = archivo(&format!("{BASE}/{}-Gasto-Diario.zip", anio() - 1), &anterior) {
            println!("  aviso: no pude bajar el gasto del año anterior ({e:#})");
        }
    }

    // Contrataciones abiertas del OECE: un zip por mes de convocatoria. Se bajan
    // el año anterior y el actual porque un proceso convocado el año pasado
    // puede firmar su contrato este año.
    let contratos = dir.join("contratos");
    fs::create_dir_all(&contratos)?;
    // El portal del OECE rechaza las descargas desde algunos servidores (por
    // ejemplo, los de GitHub). Si un mes falla y ya hay una copia anterior, se
    // usa esa copia; `contratos/fecha.txt` dice de qué día son los datos.
    let mut completos = true;
    for a in [anio() - 1, anio()] {
        for m in 1..=12usize {
            if a as i64 == anio_actual && m > mes_actual {
                break;
            }
            let url = format!("https://contratacionesabiertas.oece.gob.pe/api/v1/file/seace_v3/csv/{a}/{m:02}/es");
            let destino = contratos.join(format!("{a}-{m:02}.zip"));
            if !completos && destino.exists() {
                continue; // el portal no responde: no insistir mes por mes
            }
            if let Err(e) = archivo(&url, &destino) {
                if !destino.exists() {
                    return Err(e.context("el OECE no responde y no hay una copia anterior de los contratos"));
                }
                println!("  aviso: no pude actualizar los contratos ({e:#}); uso la copia anterior");
                completos = false;
            }
        }
    }
    if completos {
        fs::write(contratos.join("fecha.txt"), &hoy)?;
    }

    // Integrantes de consorcios (CONOSCE, OECE). La carpeta "67ae6c4a" de la
    // dirección es un código del portal: si la descarga falla, hay que buscar
    // la dirección nueva en bi.seace.gob.pe (Proveedores y Consorcios).
    let consorcios = dir.join("consorcios");
    fs::create_dir_all(&consorcios)?;
    for a in [anio() - 1, anio()] {
        let url = format!("https://conosce.osce.gob.pe/buscador/assets/67ae6c4a/reportes/consorcios/{a}/CONSORCIO{a}_0.xlsx");
        archivo(&url, &consorcios.join(format!("{a}.xlsx")))?;
    }

    // Autoridades vigentes (JNE). El archivo cambia de nombre con cada actualización:
    // se busca el más reciente en la página del conjunto de datos. Si falla, el
    // sitio se genera con la copia anterior o sin autoridades.
    if let Err(e) = autoridades(dir) {
        println!("  aviso: no pude actualizar las autoridades ({e:#})");
    }
    // Obras paralizadas (Contraloría): un informe por trimestre, cada uno en su página.
    if let Err(e) = paralizadas(dir) {
        println!("  aviso: no pude actualizar las obras paralizadas ({e:#})");
    }
    // Proveedores inhabilitados (OECE, CONOSCE): el listado se renueva cada semana.
    if let Err(e) = archivo(crate::sancionados::ARCHIVO, &dir.join("sancionados.csv")) {
        println!("  aviso: no pude actualizar los proveedores sancionados ({e:#})");
    }
    // Informes de control (Contraloría): se suman los publicados en los últimos días.
    if let Err(e) = crate::control::bajar(dir, anio(), &hoy, &agente()) {
        println!("  aviso: no pude actualizar los informes de control ({e:#})");
    }
    if let Err(e) = archivo(crate::penalidades::ARCHIVO, &dir.join("penalidades.csv")) {
        println!("  aviso: no pude actualizar las penalidades ({e:#})");
    }
    Ok(())
}

fn autoridades(dir: &Path) -> Result<()> {
    let pagina = agente().get(crate::autoridades::PAGINA).call().context("al pedir la página del JNE")?.into_string()?;
    // Enlaces como ".../autoridades_vigentes_20260730.xls": vale el de fecha mayor.
    const MARCA: &str = "autoridades_vigentes_";
    let mut mejor: Option<(String, String)> = None;
    for (i, _) in pagina.match_indices(MARCA) {
        let dia: String = pagina[i + MARCA.len()..].chars().take(8).collect();
        let (Some(ini), Some(largo)) = (pagina[..i].rfind("https://"), pagina[i..].find(".xls")) else { continue };
        if dia.len() == 8 && dia.chars().all(|c| c.is_ascii_digit()) && mejor.as_ref().is_none_or(|(d, _)| *d < dia) {
            mejor = Some((dia, pagina[ini..i + largo + 4].to_string()));
        }
    }
    let (dia, url) = mejor.context("no encontré el archivo de autoridades vigentes en la página del JNE")?;
    archivo(&url, &dir.join("autoridades.xls"))?;
    fs::write(dir.join("autoridades-fecha.txt"), format!("{}-{}-{}", &dia[..4], &dia[4..6], &dia[6..]))?;
    Ok(())
}

fn paralizadas(dir: &Path) -> Result<()> {
    let coleccion = agente().get(crate::paralizadas::COLECCION).call().context("al pedir la lista de informes de la Contraloría")?.into_string()?;
    // Enlaces como "/institucion/contraloria/informes-publicaciones/8855208-informe-de-obras-paralizadas-…-a-setiembre-de-2026":
    // el número crece con cada publicación, así que el mayor es el más reciente.
    const MARCA: &str = "/institucion/contraloria/informes-publicaciones/";
    let mut mejor: Option<(u64, String)> = None;
    for (i, _) in coleccion.match_indices(MARCA) {
        let resto = &coleccion[i..];
        let ruta = &resto[..resto.find('"').unwrap_or(resto.len())];
        let numero: String = ruta[MARCA.len()..].chars().take_while(|c| c.is_ascii_digit()).collect();
        let Ok(numero) = numero.parse::<u64>() else { continue };
        if ruta.contains("obras-paralizadas") && mejor.as_ref().is_none_or(|(n, _)| *n < numero) {
            mejor = Some((numero, ruta.to_string()));
        }
    }
    let (_, ruta) = mejor.context("no encontré informes de obras paralizadas en la página de la Contraloría")?;
    let url = format!("https://www.gob.pe{ruta}");
    let pagina = agente().get(&url).call().context("al pedir el informe de la Contraloría")?.into_string()?;
    // El anexo 1 es la base de datos con la lista de obras.
    let fin = pagina.to_lowercase().match_indices(".xlsx").map(|(i, _)| i + 5).find(|fin| {
        pagina[..*fin].rfind("https://").is_some_and(|ini| pagina[ini..*fin].contains("anexo-n-01") && !pagina[ini..*fin].contains('"'))
    });
    let fin = fin.context("el informe de la Contraloría no trae el anexo con la lista de obras")?;
    let ini = pagina[..fin].rfind("https://").unwrap();
    archivo(&pagina[ini..fin], &dir.join("paralizadas.xlsx"))?;
    // "…-a-setiembre-de-2026" -> "setiembre de 2026".
    let corte = ruta.rsplit("-a-").next().unwrap_or("").replace('-', " ");
    let corte = if corte.contains(" de ") { corte } else { corte.replacen(' ', " de ", 1) };
    fs::write(dir.join("paralizadas.txt"), format!("{corte}\n{url}\n"))?;
    Ok(())
}

pub fn agente() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(30)).timeout_read(Duration::from_secs(120)).user_agent(AGENTE).build()
}

fn archivo(url: &str, destino: &Path) -> Result<()> {
    let agente = agente();
    let nombre = destino.file_name().unwrap().to_string_lossy().to_string();
    let resp = agente.get(url).call().with_context(|| format!("al pedir {nombre}"))?;
    let tmp = destino.with_extension("parcial");
    let bytes = io::copy(&mut resp.into_reader(), &mut fs::File::create(&tmp)?)?;
    fs::rename(&tmp, destino)?;
    println!("  {nombre}: {} MB", bytes / 1_000_000);
    Ok(())
}
