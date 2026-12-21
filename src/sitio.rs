//! Genera el sitio estático: HTML ya resuelto, con el CSS dentro de cada
//! página para que cargue en una sola petición.

use crate::autoridades::{Autoridad, Autoridades};
use crate::consorcios::Consorcios;
use crate::contratos::{Contrato, Contratos};
use crate::deptos::Depto;
use crate::fetch::{anio, ANIO};
use crate::resumen::{Cierre, Resumen};
use crate::gasto::{Gasto, Monto, Municipalidad};
use crate::obras::{Obra, Obras};
use crate::paralizadas::{Paralizada, Paralizadas};
use crate::penalidades::Penalidad;
use crate::sancionados::{Sancion, Sancionados};
use crate::texto::*;
use anyhow::Result;
use std::{
    collections::{HashMap, HashSet},
    fmt::Write,
    fs,
    path::Path,
};

const NOMBRE: &str = "Plata Pública";
/// Dirección pública del sitio: hace falta completa para la vista previa al compartir.
const SITIO: &str = "https://platapublica.pages.dev/";
const CSS: &str = include_str!("../static/estilo.css");
const FILTRO: &str = include_str!("../static/filtro.js");
/// Contorno de cada departamento: "ancho alto" y luego "código|x|y|trazo".
const MAPA: &str = include_str!("../static/mapa.txt");
/// Íconos de Lucide (licencia ISC): "nombre|contenido del svg". Solo viajan los que la página usa.
const ICONOS: &str = include_str!("../static/iconos.txt");
/// Población proyectada a 2026 por el INEI: "ubigeo|habitantes" (departamentos, provincias y distritos).
/// Indicadores del INEI por departamento (ver scripts/indicadores.py).
const MAPA_JS: &str = include_str!("../static/mapa.js");
const BUSCAR_JS: &str = include_str!("../static/buscar.js");
const OBRAS_JS: &str = include_str!("../static/obras.js");
/// Contorno de las provincias de cada departamento (ver scripts/provincias.py).
const PROVINCIAS: &str = include_str!("../static/provincias.txt");
const DISTRITOS: &str = include_str!("../static/distritos.txt");
const INDICADORES: &str = include_str!("../static/indicadores.txt");
const POBLACION: &str = include_str!("../static/poblacion.txt");

// Páginas oficiales de donde sale cada dato.
const F_GASTO: (&str, &str) = ("MEF, Presupuesto y Ejecución de Gasto", "https://datosabiertos.mef.gob.pe/dataset/presupuesto-y-ejecucion-de-gasto");
const F_OBRAS: (&str, &str) = ("MEF, Detalle de inversiones (Invierte.pe)", "https://datosabiertos.mef.gob.pe/dataset/detalle-de-inversiones");
const F_POBLACION: (&str, &str) = (
    "INEI, población proyectada 2018-2026",
    "https://www.gob.pe/institucion/inei/informes-publicaciones/6894980-peru-poblacion-total-proyectada-al-30-de-junio-de-cada-ano-segun-departamento-provincia-y-distrito-2018-2026",
);
const F_CONTRATOS: (&str, &str) = ("OECE, Contrataciones Abiertas", "https://contratacionesabiertas.oece.gob.pe/");
const PROCESO: &str = "https://contratacionesabiertas.oece.gob.pe/proceso/";
const ENTIDAD: &str = "https://contratacionesabiertas.oece.gob.pe/entidad/";
const PROVEEDOR: &str = "https://apps.oece.gob.pe/perfilprov-ui/ficha/";
/// Cuántos contratos entran en la página de contratos (los de mayor monto).
const MAX_CONTRATOS: usize = 100;
const F_CONSORCIOS: (&str, &str) = (
    "OECE, Proveedores y Consorcios",
    "https://bi.seace.gob.pe/pentaho/api/repos/%3Apublic%3Aportal%3Adatosabiertos.html/content?userid=public&amp;password=key",
);
const F_JNE: (&str, &str) = ("JNE, Autoridades vigentes (datos abiertos)", crate::autoridades::PAGINA);
const F_CONSULTA: (&str, &str) = ("Consulta Amigable del MEF", "https://apps5.mineco.gob.pe/transparencia/Navegador/default.aspx");

/// Línea "Fuente oficial: …" con enlaces, al pie de cada bloque.
fn fuente(fuentes: &[(&str, &str)]) -> String {
    let enlaces: Vec<String> = fuentes.iter().map(|(t, u)| format!("<a href=\"{u}\">{t}</a>")).collect();
    format!("<p class=\"fuente\">Fuente oficial: {}</p>", enlaces.join(" y "))
}

/// Habitantes de un departamento ("040000"), provincia o distrito ("040128").
fn habitantes(ubigeo: &str) -> Option<u64> {
    POBLACION.lines().find_map(|l| l.split_once('|').filter(|(u, _)| *u == ubigeo).and_then(|(_, n)| n.parse().ok()))
}

/// Fila de composición: qué parte del presupuesto es cada cosa.
fn fila_parte(nombre: &str, m: &Monto, total: f64) -> String {
    let p = pct(m.presupuesto, total);
    format!(
        "<li><div class=\"t\"><b>{nombre}</b></div>{}<div class=\"t\"><span class=\"n\"><b>S/ {p}</b> de cada S/ 100</span><span class=\"sub n\">{}</span></div></li>",
        barra(p),
        soles(m.presupuesto),
    )
}

/// Lista de composición con las `n` partes mayores y el resto agrupado.
fn partes_de(lista: &[(String, Monto)], total: f64, n: usize, nombrar: fn(&str) -> (&'static str, String)) -> String {
    let mut h = String::from("<ul>");
    let n = n.min(lista.len());
    for (clave, m) in &lista[..n] {
        let (ic, amigable) = nombrar(clave);
        h.push_str(&fila_parte(&format!("{}{}", icono(ic), esc(&amigable)), m, total));
    }
    let resto: f64 = lista[n..].iter().map(|(_, m)| m.presupuesto).sum();
    if resto > 0.0 {
        h.push_str(&fila_parte(&format!("{}Todo lo demás", icono("ellipsis")), &Monto { presupuesto: resto, gastado: 0.0 }, total));
    }
    h.push_str("</ul>");
    h
}
/// Cuántas obras entran en la página de obras (las de mayor costo).
const MAX_OBRAS: usize = 150;
/// Para "las que menos han gastado" solo se comparan municipalidades con al menos este presupuesto.
const PISO_COMPARACION: f64 = 10_000_000.0;
/// Departamentos demasiado pequeños en el mapa para llevar su cifra encima.
const SIN_ETIQUETA: [&str; 2] = ["07", "24"];

pub struct Region {
    pub depto: &'static Depto,
    pub gasto: Gasto,
    pub obras: Obras,
    pub contratos: Contratos,
    /// Penalidades que las entidades con sede en la región aplicaron este año.
    pub penalidades: Vec<Penalidad>,
}

impl Region {
    /// Lo que se compara entre regiones. En Lima se dejan fuera los ministerios y
    /// entidades nacionales, que registran allí el gasto de todo el país.
    fn comparable(&self) -> Monto {
        let g = &self.gasto;
        if self.depto.codigo == "15" {
            Monto { presupuesto: g.regional.presupuesto + g.municipal.presupuesto, gastado: g.regional.gastado + g.municipal.gastado }
        } else {
            Monto { presupuesto: g.total.presupuesto, gastado: g.total.gastado }
        }
    }

    fn pct(&self) -> u32 {
        let m = self.comparable();
        pct(m.gastado, m.presupuesto)
    }
}

/// Lo que todas las páginas necesitan saber del momento en que se generan.
struct Hoy<'a> {
    fecha: &'a str,
    /// Día en que se bajaron los contratos del OECE (puede ser anterior).
    contratos: &'a str,
    autoridades: &'a Autoridades,
    paralizadas: &'a Paralizadas,
    sancionados: &'a Sancionados,
    control: &'a crate::control::Control,
    /// RUC -> nombre, de los proveedores que aparecen en los contratos.
    proveedores: &'a HashMap<String, String>,
    /// Cómo terminó el año anterior cada región y municipalidad.
    anterior: &'a Resumen,
    /// Todas las municipalidades del país, para comparar cada una con las de su tamaño.
    pares: &'a [Par],
    /// El año que se muestra ya terminó (el MEF todavía no publica el siguiente).
    cerrado: bool,
    mes: usize,
    /// Porcentaje del año que ya transcurrió.
    anio_pct: u32,
    dias_restantes: i64,
}

pub fn generar(pais: &Gasto, regiones: &[Region], varias: &Obras, consorcios: &Consorcios, autoridades: &Autoridades, paralizadas: &Paralizadas, sancionados: &Sancionados, control: &crate::control::Control, proveedores: &HashMap<String, String>, anterior: &Resumen, fecha: &str, fecha_contratos: &str, dist: &Path) -> Result<()> {
    fs::create_dir_all(dist)?;
    fs::write(dist.join("sw.js"), include_str!("../static/sw.js"))?;
    fs::write(dist.join("icono.svg"), include_str!("../static/icono.svg"))?;
    fs::write(dist.join("compartir.png"), include_bytes!("../static/compartir.png"))?;
    fs::write(dist.join("icono-180.png"), include_bytes!("../static/icono-180.png"))?;
    fs::write(dist.join("icono-512.png"), include_bytes!("../static/icono-512.png"))?;
    fs::write(dist.join("manifest.webmanifest"), include_str!("../static/manifest.webmanifest"))?;
    fs::write(dist.join("letra.woff2"), include_bytes!("../static/letra.woff2"))?;
    fs::write(dist.join("_headers"), include_str!("../static/_headers"))?;

    let (mut dia, total) = dia_del_anio(fecha).unwrap_or((365, 365));
    // Primeros días de enero: el MEF aún no publica el año nuevo y se sigue mostrando el anterior, ya completo.
    let cerrado = partes(fecha).is_some_and(|p| p.0 > anio() as i64);
    if cerrado {
        dia = total;
    }
    let pares: Vec<Par> = regiones.iter().flat_map(|r| &r.gasto.municipalidades).filter_map(Par::de).collect();
    let hoy = Hoy {
        pares: &pares,
        control,
        cerrado,
        fecha,
        contratos: fecha_contratos,
        autoridades,
        paralizadas,
        sancionados,
        proveedores,
        anterior,
        mes: partes(fecha).map(|p| p.1).unwrap_or(12),
        anio_pct: (100 * dia / total) as u32,
        dias_restantes: total - dia,
    };

    // De la que más gastó a la que menos; el puesto sale de este orden.
    let mut orden: Vec<&Region> = regiones.iter().collect();
    orden.sort_by(|a, b| {
        let razon = |r: &Region| {
            let m = r.comparable();
            m.gastado / m.presupuesto.max(1.0)
        };
        razon(b).total_cmp(&razon(a))
    });

    // Contratos de cada obra (por su código único), sin importar qué región los firmó.
    let mut por_obra: HashMap<&str, Vec<&Contrato>> = HashMap::new();
    for c in regiones.iter().flat_map(|r| &r.contratos.lista).filter(|c| !c.cui.is_empty()) {
        por_obra.entry(c.cui.as_str()).or_default().push(c);
    }

    let mut peso = escribir(dist, "", &portada(pais, &orden, varias.lista.len(), &hoy), &[])?;
    peso += escribir(dist, "como-leer", &pagina_guia(&hoy), &["Cómo leer estas cifras"])?;
    let mut rutas = vec![String::new(), "como-leer/".to_string()];
    for (i, r) in orden.iter().enumerate() {
        let (s, n) = (r.depto.slug, r.depto.nombre);
        peso += escribir(dist, s, &pagina_region(r, i + 1, orden.len(), &por_obra, consorcios, &hoy), &[n])?;
        peso += escribir(dist, &format!("{s}/municipalidades"), &pagina_municipalidades(r, &hoy), &[n, "Municipalidades"])?;
        let provincias = provincias_de(r);
        let por_provincia = obras_por_provincia(r, &provincias);
        peso += escribir(dist, &format!("{s}/obras"), &pagina_obras(r, &provincias, &por_provincia, &por_obra, &hoy), &[n, "Obras"])?;
        // Todas las obras de la región, para el buscador de su página de obras: se baja al usarlo.
        fs::write(dist.join(s).join("obras/todas.txt"), indice_obras(r, &provincias, &por_provincia, &hoy))?;
        peso += escribir(dist, &format!("{s}/contratos"), &pagina_contratos(r, consorcios, &hoy), &[n, "Contratos"])?;
        rutas.extend([format!("{s}/"), format!("{s}/municipalidades/"), format!("{s}/obras/"), format!("{s}/contratos/")]);
        for (i, p) in provincias.iter().enumerate() {
            let carpeta = format!("{s}/provincias/{}", p.ruta);
            let suyas = &por_provincia[i];
            peso += escribir(dist, &carpeta, &pagina_provincia(p, r, suyas, &hoy), &[n, &format!("Provincia de {}", p.nombre)])?;
            rutas.push(format!("{carpeta}/"));
            if !suyas.is_empty() {
                peso += escribir(dist, &format!("{carpeta}/obras"), &pagina_obras_provincia(p, r, suyas, &por_obra, &hoy), &[n, &format!("Provincia de {}", p.nombre), "Obras"])?;
                rutas.push(format!("{carpeta}/obras/"));
            }
        }
        let rutas_m = rutas_munis(&r.gasto.municipalidades);
        for m in &r.gasto.municipalidades {
            let Some(ruta) = rutas_m.get(m.ejecutora.as_str()) else { continue };

            let carpeta = format!("{s}/municipalidades/{ruta}");
            peso += escribir(dist, &carpeta, &pagina_municipalidad(m, r, &por_obra, consorcios, &hoy), &[n, "Municipalidades", &municipalidad(&m.nombre)])?;
            rutas.push(format!("{carpeta}/"));
        }
    }
    if !varias.lista.is_empty() {
        peso += escribir(dist, "varias-regiones", &pagina_varias(varias, &por_obra, &hoy), &["Obras en varias regiones"])?;
        rutas.push("varias-regiones/".to_string());
    }
    fs::write(dist.join("buscar.txt"), indice(&orden))?;
    // Para los buscadores: la lista de páginas y la fecha de los datos.
    let mut mapa = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?><urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">");
    for ruta in &rutas {
        write!(mapa, "<url><loc>{SITIO}{ruta}</loc><lastmod>{fecha}</lastmod></url>").unwrap();
    }
    mapa.push_str("</urlset>");
    fs::write(dist.join("sitemap.xml"), mapa)?;
    fs::write(dist.join("robots.txt"), format!("User-agent: *\nAllow: /\nSitemap: {SITIO}sitemap.xml\n"))?;
    let perdida = armar(
        Pagina {
            titulo: &format!("Página no encontrada | {NOMBRE}"),
            descripcion: "Esta página no existe.",
            raiz: "/",
            tabs: None,
            cuerpo: "<h1>Esta página no existe</h1><p>Puede que la dirección esté mal escrita o que la página haya cambiado de lugar.</p><p><a class=\"boton comp\" href=\"/\">Ir al mapa de regiones</a></p>",
            guion: "",
        },
        &hoy,
    );
    fs::write(dist.join("404.html"), perdida.replace("<link rel=\"canonical\" href=\"<!--url-->\">", "<meta name=\"robots\" content=\"noindex\">").replace("<!--url-->", SITIO).replace("<!--ld-->", ""))?;
    println!("{} páginas, {} KB en total", rutas.len(), peso / 1024);
    Ok(())
}

/// Guarda una página. `migas` es el camino desde la portada (nombre de cada nivel),
/// que se publica como datos estructurados para los buscadores.
fn escribir(dist: &Path, carpeta: &str, html: &str, migas: &[&str]) -> Result<usize> {
    let dir = dist.join(carpeta);
    fs::create_dir_all(&dir)?;
    let url = if carpeta.is_empty() { SITIO.to_string() } else { format!("{SITIO}{carpeta}/") };
    let ld = if carpeta.is_empty() {
        format!(
            "<script type=\"application/ld+json\">{{\"@context\":\"https://schema.org\",\"@type\":\"WebSite\",\"name\":\"{NOMBRE}\",\"url\":\"{SITIO}\",\"inLanguage\":\"es-PE\",\"description\":\"El presupuesto público del Perú en simple, región por región, con datos oficiales.\"}}</script>"
        )
    } else {
        // Inicio > Arequipa > Obras: cada nivel es un tramo más de la carpeta.
        let mut items = format!("{{\"@type\":\"ListItem\",\"position\":1,\"name\":\"Inicio\",\"item\":\"{SITIO}\"}}");
        let mut ruta = String::new();
        for (i, (tramo, nombre)) in carpeta.split('/').zip(migas).enumerate() {
            write!(ruta, "{tramo}/").unwrap();
            write!(items, ",{{\"@type\":\"ListItem\",\"position\":{},\"name\":\"{}\",\"item\":\"{SITIO}{ruta}\"}}", i + 2, nombre.replace('"', "")).unwrap();
        }
        format!("<script type=\"application/ld+json\">{{\"@context\":\"https://schema.org\",\"@type\":\"BreadcrumbList\",\"itemListElement\":[{items}]}}</script>")
    };
    let html = html.replace("<!--url-->", &url).replace("<!--ld-->", &ld);
    fs::write(dir.join("index.html"), &html)?;
    Ok(html.len())
}

// ---------------------------------------------------------------- piezas

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Resumen,
    Municipios,
    Obras,
    Contratos,
}

struct Pagina<'a> {
    titulo: &'a str,
    descripcion: &'a str,
    /// Ruta relativa hasta la raíz del sitio: "./", "../" o "../../".
    raiz: &'a str,
    /// En las páginas de una región: la pestaña activa y la ruta a su resumen.
    tabs: Option<(Tab, &'a str)>,
    cuerpo: &'a str,
    guion: &'a str,
}

fn armar(p: Pagina, hoy: &Hoy) -> String {
    let raiz = p.raiz;
    let mut h = String::with_capacity(p.cuerpo.len() + 8000);
    write!(
        h,
        "<!doctype html><html lang=\"es-PE\"><head><meta charset=\"utf-8\">\
<meta name=\"viewport\" content=\"width=device-width,initial-scale=1,viewport-fit=cover\">\
<title>{}</title><meta name=\"description\" content=\"{}\">\
<meta name=\"theme-color\" content=\"#0a7d55\">\
<link rel=\"manifest\" href=\"{raiz}manifest.webmanifest\">\
<link rel=\"icon\" href=\"{raiz}icono.svg\" type=\"image/svg+xml\">\
<link rel=\"apple-touch-icon\" href=\"{raiz}icono-180.png\">\
<link rel=\"canonical\" href=\"<!--url-->\"><meta property=\"og:url\" content=\"<!--url-->\"><meta property=\"og:locale\" content=\"es_PE\"><!--ld-->\
<meta property=\"og:type\" content=\"website\"><meta property=\"og:site_name\" content=\"{NOMBRE}\">\
<meta property=\"og:title\" content=\"{}\"><meta property=\"og:description\" content=\"{}\">\
<meta property=\"og:image\" content=\"{SITIO}compartir.png\"><meta property=\"og:image:width\" content=\"1200\"><meta property=\"og:image:height\" content=\"630\">\
<meta name=\"twitter:card\" content=\"summary_large_image\">\
<link rel=\"preload\" href=\"{raiz}letra.woff2\" as=\"font\" type=\"font/woff2\" crossorigin>\
<style>@font-face{{font-family:B;src:url({raiz}letra.woff2) format(\"woff2\");font-weight:700;font-display:swap}}",
        esc(p.titulo),
        esc(p.descripcion),
        esc(p.titulo),
        esc(p.descripcion)
    )
    .unwrap();
    h.push_str(CSS);
    write!(
        h,
        "</style></head><body{}><header><a class=\"marca\" href=\"{raiz}\">{NOMBRE}</a>",
        if p.tabs.is_some() { " class=\"con-tabs\"" } else { "" }
    )
    .unwrap();
    if p.tabs.is_some() {
        write!(h, "<a href=\"{raiz}#b\">Buscar</a>").unwrap();
    }
    h.push_str("</header><main>");
    // "S/" nunca debe quedar solo al final de una línea.
    h.push_str(&p.cuerpo.replace("S/ ", "S/\u{a0}"));
    write!(
        h,
        "</main><footer><p>Datos oficiales del MEF, el OECE, el JNE y el INEI. Los del MEF se tomaron el {}. \
{NOMBRE} es un proyecto ciudadano independiente: no pertenece al Estado.</p>\
<p><a href=\"{raiz}como-leer/\">Cómo leer estas cifras y de dónde salen</a></p></footer>",
        fecha_larga(hoy.fecha),
    )
    .unwrap();
    if let Some((activa, base)) = p.tabs {
        h.push_str("<nav class=\"tabs\" aria-label=\"Secciones de la región\">");
        for (tab, texto, ic, ruta) in [
            (Tab::Resumen, "Resumen", "chart-pie", ""),
            (Tab::Municipios, "Municipios", "building-2", "municipalidades/"),
            (Tab::Obras, "Obras", "construction", "obras/"),
            (Tab::Contratos, "Contratos", "file-text", "contratos/"),
        ] {
            let actual = if tab == activa { " aria-current=\"page\"" } else { "" };
            write!(h, "<a href=\"{base}{ruta}\"{actual}>{}{texto}</a>", icono(ic)).unwrap();
        }
        h.push_str("</nav>");
    }
    let dibujos = simbolos(&h);
    h.push_str(&dibujos);
    write!(h, "<script>if('serviceWorker'in navigator)navigator.serviceWorker.register('{raiz}sw.js')</script>").unwrap();
    if !p.guion.is_empty() {
        write!(h, "<script>{}</script>", p.guion).unwrap();
    }
    h.push_str("</body></html>");
    h
}

/// Referencia a un ícono; `armar` añade al final su dibujo una sola vez por página.
/// Codifica un texto para ponerlo en una dirección web.
fn para_url(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

fn icono(nombre: &str) -> String {
    format!("<svg class=\"ic\" aria-hidden=\"true\"><use href=\"#i-{nombre}\"/></svg>")
}

/// Dibujos de los íconos que aparecen en `html`, como símbolos reutilizables.
fn simbolos(html: &str) -> String {
    let mut h = String::from("<svg hidden>");
    for linea in ICONOS.lines() {
        if let Some((nombre, dibujo)) = linea.split_once('|') {
            if html.contains(&format!("#i-{nombre}\"")) {
                write!(h, "<symbol id=\"i-{nombre}\" viewBox=\"0 0 24 24\">{dibujo}</symbol>").unwrap();
            }
        }
    }
    h.push_str("</svg>");
    h
}

fn chip(gastado_pct: u32, hoy: &Hoy) -> String {
    let (clase, ic, texto) = ritmo(gastado_pct, hoy.anio_pct);
    format!("<span class=\"chip {clase}\">{}{texto}</span>", icono(ic))
}

/// Comparación con el año anterior: cuánto llevaba a esta fecha y en cuánto cerró.
fn anio_pasado(clave: &str, gastado_pct: u32, hoy: &Hoy) -> String {
    let Some(c) = hoy.anterior.get(clave).filter(|c: &&Cierre| c.presupuesto > 0.0) else { return String::new() };
    let Some((a, m, d)) = (if hoy.cerrado { Some((anio() as i64, 12, 31)) } else { partes(hoy.fecha) }) else { return String::new() };
    let dias = [31, if a % 4 == 0 { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][m - 1];
    let (entonces, cierre) = (pct(c.hasta(m, d, dias), c.presupuesto), pct(c.gastado(), c.presupuesto));
    let antes = anio() - 1;
    if hoy.cerrado {
        return format!("<p class=\"sub\">El año anterior, {antes}, terminó en S/ {cierre} de cada S/ 100.</p>");
    }
    let ritmo = match gastado_pct as i64 - entonces as i64 {
        d if d >= 3 => "Este año va más rápido.",
        d if d <= -3 => "Este año va más lento.",
        _ => "Este año va parecido.",
    };
    format!(
        "<p class=\"sub\">A esta fecha de {antes} iba en S/ {entonces} de cada S/ 100 y terminó ese año en S/ {cierre}. {ritmo}</p>"
    )
}

fn barra(porcentaje: u32) -> String {
    format!("<div class=\"b\"><i style=\"width:{}%\"></i></div>", porcentaje.min(100))
}

/// Barra gruesa de lo gastado, con una raya en el punto del año en que estamos.
fn medidor(gastado_pct: u32, hoy: &Hoy) -> String {
    format!(
        "<div class=\"med\" role=\"img\" aria-label=\"Gastado: {g}%. Año transcurrido: {a}%\"><i style=\"width:{g}%\"></i><b style=\"left:{a}%\"></b></div>\
<p class=\"sub\">La raya marca cuánto del año ya pasó: {a}%.</p>",
        g = gastado_pct.min(100),
        a = hoy.anio_pct.min(100),
    )
}

fn trio(m: &Monto) -> String {
    let mut h = String::from("<div class=\"trio\">");
    for (etiqueta, valor) in [("Tiene", m.presupuesto), ("Gastó", m.gastado), ("Le falta gastar", m.falta())] {
        let (n, unidad) = soles_partes(valor);
        write!(h, "<div><span>{etiqueta}</span><b class=\"n\">{n}</b><span>{unidad}</span></div>").unwrap();
    }
    h.push_str("</div>");
    h
}

/// Fila con nombre, porcentaje, barra y "Gastó X de Y".
fn fila(nombre: &str, m: &Monto, extra: &str, busqueda: Option<&str>) -> String {
    let p = pct(m.gastado, m.presupuesto);
    let attr = busqueda.map(|b| format!(" data-q=\"{}\"", esc(b))).unwrap_or_default();
    format!(
        "<li{attr}><div class=\"t\"><b>{nombre}</b><span class=\"n\">{p}%</span></div>{}<p class=\"sub\">Gastó {} de {}{extra}</p></li>",
        barra(p),
        soles(m.gastado),
        soles(m.presupuesto),
    )
}

/// El alcalde de una municipalidad, si el archivo del JNE lo trae y sigue en el cargo.
fn alcalde_de<'a>(m: &Municipalidad, depto: &str, hoy: &Hoy<'a>) -> Option<&'a Autoridad> {
    let provincial = m.nombre.contains("PROVINCIAL") || m.nombre.contains("METROPOLITANA");
    if provincial {
        return hoy.autoridades.alcalde(depto, &m.provincia, &[]).filter(|a| a.vigente(hoy.fecha));
    }
    // El distrito según su columna y según el nombre de la municipalidad («… DE HEROES ALBARRACIN - CHUCATAMANI»).
    let del_nombre = m.nombre.trim().trim_start_matches("MUNICIPALIDAD DISTRITAL DE ").trim_start_matches("MUNICIPALIDAD DISTRITAL ");
    let sin_capital = del_nombre.split(" - ").next().unwrap_or(del_nombre);
    let hallado = hoy.autoridades.alcalde(depto, &m.provincia, &[&m.distrito, del_nombre, sin_capital]);
    if hallado.is_none() && std::env::var("PLATA_DEPURAR").is_ok() {
        eprintln!("sin alcalde: {depto} | {} | {} | {}", m.provincia, m.distrito, m.nombre);
    }
    hallado.filter(|a| a.vigente(hoy.fecha))
}

/// Carpeta de cada municipalidad de la región (por su código de ejecutora): "cerro-colorado",
/// "arequipa-provincial". Si dos se llaman igual, se añade la provincia.
fn rutas_munis(munis: &[Municipalidad]) -> HashMap<&str, String> {
    let base = |m: &Municipalidad| ruta_de(&municipalidad(&m.nombre));
    let mut veces: HashMap<String, usize> = HashMap::new();
    for m in munis {
        *veces.entry(base(m)).or_default() += 1;
    }
    let mut usadas: HashSet<String> = HashSet::new();
    let mut salida = HashMap::new();
    for m in munis {
        let mut ruta = base(m);
        if veces[&ruta] > 1 {
            ruta = format!("{ruta}-{}", ruta_de(&m.provincia));
        }
        if ruta.is_empty() || !usadas.insert(ruta.clone()) {
            ruta = format!("{ruta}-{}", m.ejecutora);
            usadas.insert(ruta.clone());
        }
        salida.insert(m.ejecutora.as_str(), ruta);
    }
    salida
}

/// "Arequipa (provincial)" -> "arequipa-provincial".
fn ruta_de(nombre: &str) -> String {
    let mut r = String::new();
    for c in sin_tildes(nombre).chars() {
        let c = if c == 'ñ' || c == '¥' { 'n' } else { c };
        if c.is_ascii_alphanumeric() {
            r.push(c);
        } else if !r.ends_with('-') && !r.is_empty() {
            r.push('-');
        }
    }
    r.trim_end_matches('-').to_string()
}

fn fila_municipalidad(m: &Municipalidad, depto: &str, hoy: &Hoy, enlace: &str, con_busqueda: bool) -> String {
    let nombre = municipalidad(&m.nombre);
    let p = pct(m.total.gastado, m.total.presupuesto);
    let alcalde = alcalde_de(m, depto, hoy);
    let attr = if con_busqueda {
        format!(" data-q=\"{}\"", esc(&sin_tildes(&format!("{nombre} {} {}", m.provincia, alcalde.map(|a| a.nombre.as_str()).unwrap_or("")))))
    } else {
        String::new()
    };
    format!(
        "<li{attr}><div class=\"t\"><b><a href=\"{enlace}/\">{}</a></b><span class=\"n\">{p}%</span></div>{}\
<div class=\"t\"><p class=\"sub\">Gastó {} de {}{}<br>Provincia de {}{}</p>{}</div></li>",
        esc(&nombre),
        barra(p),
        soles(m.total.gastado),
        soles(m.total.presupuesto),
        match habitantes(&m.ubigeo) {
            Some(h) if h > 0 => format!("<br>{} por habitante del distrito", soles_exactos(m.total.presupuesto / h as f64)),
            _ => String::new(),
        },
        esc(&nombre_propio(&m.provincia)),
        match alcalde {
            Some(a) => format!("<br>{}: {}", if a.mujer { "Alcaldesa" } else { "Alcalde" }, esc(&nombre_propio(&a.nombre))),
            None => String::new(),
        },
        chip(p, hoy),
    )
}

/// Una fila de «¿Quién gobierna?»: cargo, nombre, agrupación y desde cuándo.
fn fila_autoridad(cargo: &str, a: &Autoridad, inicio_periodo: &str) -> String {
    let mut nota = format!("Llegó con {}.", esc(&titulo(&a.partido)));
    // Quien asumió después del inicio del periodo reemplaza a la autoridad elegida.
    if a.desde.as_str() > inicio_periodo {
        write!(nota, " En el cargo desde el {}, en reemplazo de la autoridad anterior.", fecha_larga(&a.desde)).unwrap();
    }
    format!("<li><p class=\"sub\">{}{cargo}</p><div class=\"t\"><b>{}</b></div><p class=\"sub\">{nota}</p></li>", icono("user-round"), esc(&nombre_propio(&a.nombre)))
}

/// Gobernador, vicegobernador y, en Lima, el alcalde metropolitano.
fn gobierno(r: &Region, hoy: &Hoy) -> String {
    let aut = hoy.autoridades;
    let depto = r.depto.mef;
    let vigente = |a: &&Autoridad| a.vigente(hoy.fecha);
    let (gob, vice) = (aut.gobernador(depto).filter(vigente), aut.vicegobernador(depto).filter(vigente));
    let metropolitano = if es_lima(r) { aut.alcalde(depto, "LIMA", &[]).filter(vigente) } else { None };
    if aut.fecha.is_empty() {
        return String::new();
    }
    let mut h = String::from("<div class=\"carta\" id=\"gobierno\"><h2>¿Quién gobierna?</h2>");
    let Some(g) = gob else {
        // El archivo todavía trae a las autoridades del periodo anterior.
        write!(h, "<p class=\"sub\">El JNE todavía no publica en sus datos abiertos quién ocupa hoy el gobierno regional. Aparecerá aquí cuando lo haga.</p>{}</div>", fuente(&[F_JNE])).unwrap();
        return h;
    };
    // El periodo empieza el 1 de enero del año siguiente a la elección; quien figura desde antes o desde ese día fue elegido.
    let inicio = [gob, vice, metropolitano].iter().flatten().map(|a| a.desde.as_str()).min().unwrap_or("").to_string();
    h.push_str("<ul>");
    h.push_str(&fila_autoridad(if es_lima(r) { if g.mujer { "Gobernadora regional (Lima Provincias)" } else { "Gobernador regional (Lima Provincias)" } } else if g.mujer { "Gobernadora regional" } else { "Gobernador regional" }, g, &inicio));
    if let Some(a) = metropolitano {
        h.push_str(&fila_autoridad(if a.mujer { "Alcaldesa de Lima Metropolitana" } else { "Alcalde de Lima Metropolitana" }, a, &inicio));
    }
    if let Some(v) = vice {
        h.push_str(&fila_autoridad(if v.mujer { "Vicegobernadora regional" } else { "Vicegobernador regional" }, v, &inicio));
    }
    h.push_str("</ul>");
    if let Some((anio, _, _)) = partes(&g.hasta) {
        write!(h, "<p class=\"sub\">Su periodo termina el {}.", fecha_larga(&g.hasta)).unwrap();
        if anio == crate::fetch::anio() as i64 {
            h.push_str(" Las autoridades elegidas para el periodo siguiente aparecerán aquí cuando el JNE las publique.");
        }
        h.push_str("</p>");
    }
    write!(h, "<p class=\"sub\">Los alcaldes están en la <a href=\"municipalidades/\">lista de municipalidades</a>. Archivo del JNE del {}.</p>{}</div>", fecha_larga(&aut.fecha), fuente(&[F_JNE])).unwrap();
    h
}

/// "INCUMPLIMIENTO DE CONTRATO" -> "incumplimiento de contrato", con sus tildes.
fn minusculas(s: &str) -> String {
    s.split_whitespace().map(|p| acentuar(&p.to_lowercase())).collect::<Vec<_>>().join(" ")
}

const F_PARALIZADAS: (&str, &str) = ("Contraloría, informes de obras paralizadas", crate::paralizadas::COLECCION);

/// Los nombres de la Contraloría son larguísimos: se quita el código SNIP del final
/// y se corta en unas tres líneas; el nombre completo está en la ficha oficial.
fn nombre_breve(s: &str, maximo: usize) -> String {
    let bajo = s.to_lowercase();
    let fin = ["código snip", "codigo snip", "snip n", "snip:"].iter().filter_map(|m| bajo.rfind(m)).min().filter(|i| *i > 30 && s.is_char_boundary(*i)).unwrap_or(s.len());
    // "…del distrito de X de la provincia de Y del departamento de Z": el lugar ya va en la línea de abajo.
    let fin = ["del distrito de", "en el distrito de", "distrito de"]
        .iter()
        .filter_map(|m| bajo[..fin].rfind(m))
        .min()
        .filter(|i| *i > 30 && s.is_char_boundary(*i) && bajo[*i..fin].contains("provincia"))
        .unwrap_or(fin);
    // Sin signos ni preposiciones colgando al final: "…riesgo de desastres de".
    let mut limpio = s[..fin].trim_end_matches(|c: char| c.is_whitespace() || "-,.(".contains(c));
    while let Some((antes, ultima)) = limpio.rsplit_once(' ') {
        if !["de", "del", "en", "el", "la", "los", "las", "y", "a"].contains(&ultima.to_lowercase().as_str()) {
            break;
        }
        limpio = antes.trim_end_matches(|c: char| c.is_whitespace() || "-,.(".contains(c));
    }
    if limpio.chars().count() <= maximo {
        return limpio.to_string();
    }
    let corte: String = limpio.chars().take(maximo).collect();
    let corte = corte.rsplit_once(' ').map_or(corte.as_str(), |(a, _)| a);
    format!("{}…", corte.trim_end_matches(|c: char| "-,.(:".contains(c) || c.is_whitespace()))
}

fn fila_paralizada(p: &Paralizada, lugares: &HashSet<String>) -> String {
    let avance = p.avance.round() as u32;
    let mut datos = Vec::new();
    // Hay costos de S/ 1 o S/ 2 que son errores de registro.
    if p.costo >= 1000.0 {
        datos.push(format!("Costo: {}", soles(p.costo)));
    }
    if !p.causa.is_empty() && p.causa != "OTROS" {
        datos.push(format!("Causa: {}", minusculas(&p.causa)));
    }
    if p.anio_inicio.len() == 4 {
        datos.push(format!("Empezó en {}", p.anio_inicio));
    }
    let ficha = if p.cui.is_empty() { String::new() } else { format!(" <a href=\"https://ofi5.mef.gob.pe/ssi/Ssi/Index?codigo={c}&amp;tipo=2\">Ficha oficial {c}</a>", c = esc(&p.cui)) };
    format!(
        "<li><b>{}</b><p class=\"sub\">{}. {}, provincia de {}</p><div class=\"t\" style=\"margin-top:.5rem\"><span>Avance de la obra</span><span class=\"n\">{avance}%</span></div>\
<div class=\"b fis\"><i style=\"width:{avance}%\"></i></div><p class=\"sub\">{}{ficha}</p></li>",
        esc(&nombre_breve(&oracion(&p.nombre, lugares), 110)),
        esc(&titulo(&p.entidad)),
        esc(&nombre_propio(&p.distrito)),
        esc(&nombre_propio(&p.provincia)),
        datos.iter().map(|d| format!("{d}. ")).collect::<String>().trim_end(),
    )
}

/// Tarjeta con las obras paralizadas de una lista: resumen, las más grandes y el resto plegado.
fn bloque_paralizadas(lista: &[&Paralizada], donde: &str, lugares: &HashSet<String>, hoy: &Hoy) -> String {
    if lista.is_empty() || hoy.paralizadas.corte.is_empty() {
        return String::new();
    }
    let costo: f64 = lista.iter().map(|p| p.costo).sum();
    let mut causas: HashMap<&str, usize> = HashMap::new();
    for p in lista {
        *causas.entry(p.causa.as_str()).or_default() += 1;
    }
    let mut causas: Vec<(&str, usize)> = causas.into_iter().filter(|(c, _)| !c.is_empty() && *c != "OTROS").collect();
    causas.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    let mut h = format!(
        "<div class=\"carta\" id=\"paralizadas\"><h2>Obras paralizadas</h2><p class=\"sub\">La Contraloría registra {} en {donde} a {}, con un costo de {} en total.</p>",
        plural(lista.len(), "obra paralizada", "obras paralizadas"),
        hoy.paralizadas.corte,
        soles(costo)
    );
    if lista.len() >= 5 && !causas.is_empty() {
        let principales: Vec<String> = causas.iter().take(3).map(|(c, n)| format!("{} ({n})", minusculas(c))).collect();
        write!(h, "<p class=\"sub\">Causas más frecuentes: {}.</p>", principales.join(", ")).unwrap();
    }
    h.push_str("<ul>");
    for p in lista.iter().take(5) {
        h.push_str(&fila_paralizada(p, lugares));
    }
    h.push_str("</ul>");
    if lista.len() > 5 {
        write!(h, "<details class=\"mas\"><summary>Ver las otras {}</summary><ul>", lista.len() - 5).unwrap();
        for p in lista.iter().skip(5).take(200) {
            h.push_str(&fila_paralizada(p, lugares));
        }
        h.push_str("</ul></details>");
    }
    write!(h, "<p class=\"sub\"><a href=\"{}\">Informe de la Contraloría a {}</a></p>{}</div>", hoy.paralizadas.informe, hoy.paralizadas.corte, fuente(&[F_PARALIZADAS])).unwrap();
    h
}

/// Señales de una obra que vale la pena preguntar: (clave para filtrar, etiqueta, explicación).
/// No son acusaciones: un costo puede subir porque la obra creció, y un plazo, por lluvias.
fn senales(o: &Obra, hoy: &Hoy) -> Vec<(&'static str, String, String)> {
    let fecha = hoy.fecha;
    let mut s = Vec::new();
    if let Some(causa) = hoy.paralizadas.causa(&o.codigo) {
        let causa = if causa.is_empty() || causa == "OTROS" { String::new() } else { format!(" Causa: {}.", minusculas(causa)) };
        s.push(("alerta-paralizada", "Paralizada".to_string(), format!("La Contraloría la registra como obra paralizada a {}.{causa}", hoy.paralizadas.corte)));
    }
    if o.costo_inicial >= 100_000.0 && o.costo >= o.costo_inicial * 2.0 {
        s.push(("alerta-costo", format!("Costo x{:.1}", o.costo / o.costo_inicial), format!("Se aprobó con un costo de {} y hoy va en {}.", soles(o.costo_inicial), soles(o.costo))));
    }
    if let (Some(f), Some(fin)) = (o.avance_fisico, o.fin_fisico.get(..10)) {
        if fin < fecha && f < 99.5 && partes(fin).is_some() {
            s.push(("alerta-plazo", "Plazo vencido".to_string(), format!("La obra debía estar terminada en {} y va en {:.0}%.", mes_y_anio(fin).unwrap_or_default(), f)));
        }
    }
    if o.laudos > 0.0 {
        s.push(("alerta-arbitraje", "Arbitraje".to_string(), format!("Su costo incluye {} por arbitrajes: disputas con contratistas que resolvió un árbitro.", soles(o.laudos))));
    }
    s
}

/// "Yanahuara, provincia de Arequipa", o vacío si la obra no dice dónde está.
fn lugar_obra(o: &Obra) -> String {
    match (o.distrito.is_empty(), o.provincia.is_empty()) {
        (false, false) => format!("{}, provincia de {}", nombre_propio(&o.distrito), nombre_propio(&o.provincia)),
        (true, false) => format!("Provincia de {}", nombre_propio(&o.provincia)),
        _ => String::new(),
    }
}

/// Lo que el buscador de una obra necesita además de lo que se ve: su código y sus señales.
fn busqueda_obra(o: &Obra, senales: &[(&'static str, String, String)]) -> String {
    let claves: Vec<&str> = senales.iter().map(|s| s.0).collect();
    format!("{} {}", o.codigo, claves.join(" "))
}

const FICHA: &str = "https://ofi5.mef.gob.pe/ssi/Ssi/Index?codigo=";

/// Fila corta de una obra, para las listas largas: nombre, quién la hace, cuánto cuesta y cómo va.
fn fila_obra(o: &Obra, lugares: &HashSet<String>, hoy: &Hoy) -> String {
    let senales = senales(o, hoy);
    let lugar = lugar_obra(o);
    let mut h = format!(
        "<li data-q=\"{}\"><b>{}</b><p class=\"sub\">{}{}</p><p class=\"sub\">{}</p>",
        esc(&busqueda_obra(o, &senales)),
        esc(&nombre_breve(&oracion(&o.nombre, lugares), 160)),
        esc(&titulo(&o.entidad)),
        if lugar.is_empty() { String::new() } else { format!(". {}", esc(&lugar)) },
        resumen_obra(o),
    );
    chips_obra(&mut h, &senales);
    write!(h, "<p class=\"sub\"><a href=\"{FICHA}{c}&amp;tipo=2\">Ficha oficial {c}</a></p></li>", c = esc(&o.codigo)).unwrap();
    h
}

/// "Cuesta S/ 2,3 millones. Pagado: 40%. Avance de obra: 35%."
fn resumen_obra(o: &Obra) -> String {
    let mut s = format!("Cuesta {}. Pagado: {}%.", soles(o.costo), pct(o.pagado, o.costo));
    if let Some(f) = o.avance_fisico {
        write!(s, " Avance de obra: {}%.", f.round() as u32).unwrap();
    }
    s
}

fn chips_obra(h: &mut String, senales: &[(&'static str, String, String)]) {
    if senales.is_empty() {
        return;
    }
    h.push_str("<div class=\"fila-chip\" style=\"margin-top:.4rem\">");
    for (clave, etiqueta, _) in senales {
        let clase = if *clave == "alerta-paralizada" { "lento" } else { "reg" };
        write!(h, "<span class=\"chip {clase}\">{}{etiqueta}</span>", icono("circle-dot")).unwrap();
    }
    h.push_str("</div>");
}

/// Las obras de la región repartidas entre sus provincias (en el orden de `provincias`),
/// de mayor a menor costo. Se ubican por el ubigeo y, si no lo traen o es de otra región,
/// por el nombre de la provincia (que el MEF a veces escribe distinto: «Nasca», «Nazca»).
/// Las que no se pueden ubicar no entran.
fn obras_por_provincia<'a>(r: &'a Region, provincias: &[Provincia]) -> Vec<Vec<&'a Obra>> {
    let clave = crate::autoridades::clave;
    let por_codigo: HashMap<&str, usize> = provincias.iter().enumerate().map(|(i, p)| (p.codigo.as_str(), i)).collect();
    let por_nombre: HashMap<String, usize> = provincias.iter().enumerate().map(|(i, p)| (clave(&p.nombre), i)).collect();
    let mut salida = vec![Vec::new(); provincias.len()];
    for o in &r.obras.lista {
        let i = o.ubigeo.get(..4).and_then(|c| por_codigo.get(c)).or_else(|| (!o.provincia.is_empty()).then(|| por_nombre.get(&clave(&o.provincia))).flatten());
        if let Some(i) = i {
            salida[*i].push(o);
        }
    }
    salida
}

/// Todas las obras de la región para el buscador de su página de obras, una por línea:
/// `código|nombre|entidad y lugar|dirección|claves de sus señales|costo|pagado|avance|señales`.
fn indice_obras(r: &Region, provincias: &[Provincia], por_provincia: &[Vec<&Obra>], hoy: &Hoy) -> String {
    let lugares = lugares_de(r);
    let limpio = |s: &str| s.replace(['|', '\n'], " ");
    let mut destino: HashMap<&str, String> = HashMap::new();
    for (p, obras) in provincias.iter().zip(por_provincia) {
        for o in obras {
            destino.insert(o.codigo.as_str(), format!("../provincias/{}/obras/", p.ruta));
        }
    }
    let mut h = String::new();
    for o in &r.obras.lista {
        let senales = senales(o, hoy);
        let etiquetas: Vec<String> = senales.iter().map(|s| format!("{}{}", if s.0 == "alerta-paralizada" { "!" } else { "" }, s.1.replace(',', "."))).collect();
        writeln!(
            h,
            "{}|{}|{}|{}|{}|{}|{}|{}|{}",
            o.codigo,
            limpio(&nombre_breve(&oracion(&o.nombre, &lugares), 160)),
            limpio(&[titulo(&o.entidad), lugar_obra(o)].iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(". ")),
            destino.get(o.codigo.as_str()).cloned().unwrap_or_else(|| format!("{FICHA}{}&tipo=2", o.codigo)),
            senales.iter().map(|s| s.0).collect::<Vec<_>>().join(" "),
            soles(o.costo),
            pct(o.pagado, o.costo),
            o.avance_fisico.map(|f| (f.round() as u32).to_string()).unwrap_or_default(),
            etiquetas.join(","),
        )
        .unwrap();
    }
    h
}

/// Tarjeta "Obras para preguntar": cuántas obras de la lista tienen cada señal,
/// con un botón que las filtra.
fn alertas_obras(obras: &[&Obra], de_cuales: &str, hoy: &Hoy) -> String {
    let cuenta = |clave: &str| obras.iter().filter(|o| senales(o, hoy).iter().any(|s| s.0 == clave)).count();
    let filas: Vec<String> = [
        ("alerta-paralizada", "Están paralizadas", "según la Contraloría"),
        ("alerta-costo", "Su costo se duplicó o más", "desde que se aprobaron"),
        ("alerta-plazo", "Ya pasó su fecha de fin", "y la obra no está terminada"),
        ("alerta-arbitraje", "Tienen arbitrajes", "disputas con contratistas que subieron el costo"),
    ]
    .iter()
    .filter_map(|(clave, que, nota)| {
        let k = cuenta(clave);
        (k > 0).then(|| format!("<li><button class=\"todo fil\" data-f=\"{clave}\"><div class=\"t\"><b>{que}</b><span class=\"n dato\">{}</span></div><p class=\"sub\">{nota}. Toca para verlas.</p></button></li>", miles(k as u64)))
    })
    .collect();
    if filas.is_empty() {
        return String::new();
    }
    format!(
        "<div class=\"carta\" id=\"alertas\"><h2>Obras para preguntar</h2><p class=\"sub\">{de_cuales} No son acusaciones: un costo puede subir porque la obra creció y un plazo puede vencer por lluvias. Pero son las primeras por las que vale la pena preguntar.</p><ul>{}</ul>\
<p><button class=\"boton fil\" data-f=\"\" style=\"width:100%;border:0;font:inherit;font-weight:650;color:var(--verde);cursor:pointer\">Ver todas las obras</button></p>{}</div>",
        filas.join(""),
        fuente(&[F_OBRAS])
    )
}

fn tarjeta_obra(o: &Obra, lugares: &HashSet<String>, por_obra: &HashMap<&str, Vec<&Contrato>>, hoy: &Hoy, con_busqueda: bool) -> String {
    let senales = senales(o, hoy);
    let lugar = lugar_obra(o);
    let p = pct(o.pagado, o.costo);
    let attr = if con_busqueda { format!(" data-q=\"{}\"", esc(&busqueda_obra(o, &senales))) } else { String::new() };
    let mut h = format!("<li{attr}><b>{}</b><p class=\"sub\">{}", esc(&nombre_breve(&oracion(&o.nombre, lugares), 160)), esc(&titulo(&o.entidad)));
    if !lugar.is_empty() {
        write!(h, ". {}", esc(&lugar)).unwrap();
    }
    write!(
        h,
        "</p><div class=\"t\" style=\"margin-top:.6rem\"><span>Plata pagada</span><span class=\"n\">{p}%</span></div>{}\
<p class=\"sub\">{} de un costo de {}</p>",
        barra(p),
        soles(o.pagado),
        soles(o.costo),
    )
    .unwrap();
    if let Some(f) = o.avance_fisico {
        let f = f.round() as u32;
        write!(
            h,
            "<div class=\"t\" style=\"margin-top:.5rem\"><span>Avance de la obra</span><span class=\"n\">{f}%</span></div>\
<div class=\"b fis\"><i style=\"width:{f}%\"></i></div><p class=\"sub\">Según lo que declara la entidad</p>"
        )
        .unwrap();
    }
    if !senales.is_empty() {
        chips_obra(&mut h, &senales);
        for (_, _, texto) in &senales {
            write!(h, "<p class=\"sub\">{texto}</p>").unwrap();
        }
    }
    let mut datos = vec![format!("Este año: gastó {} de {}", soles(o.gastado_anio), soles(o.presupuesto_anio))];
    if o.beneficiarios > 0 {
        datos.push(format!("Según el proyecto, beneficia a {} personas", miles(o.beneficiarios)));
    }
    // La fecha de inicio la declara la entidad y puede ser una estimación a futuro:
    // si todavía no llega, la obra no ha empezado aunque ya tenga pagos (estudios, expediente).
    if let Some((a, _, _)) = partes(&o.inicio) {
        if o.inicio.get(..10).is_some_and(|d| d > hoy.fecha) {
            datos.push(format!("Todavía no empieza: su inicio está programado para {}", mes_y_anio(&o.inicio).unwrap_or_else(|| a.to_string())));
        } else if o.avance_fisico.is_some_and(|v| v > 0.0) {
            datos.push(format!("Empezó en {a}"));
        } else {
            // Sin avance físico declarado no se puede afirmar que la obra arrancó.
            datos.push(format!("Inicio declarado: {a}, pero la entidad no reporta avance de obra"));
        }
    }
    if let Some(f) = mes_y_anio(&o.fin) {
        datos.push(format!("Fin programado: {f}"));
    }
    write!(
        h,
        "<p class=\"sub\" style=\"margin-top:.5rem\">{}. <a href=\"{FICHA}{c}&amp;tipo=2\">Ficha oficial {c}</a></p>",
        datos.join(". "),
        c = esc(&o.codigo)
    )
    .unwrap();
    if let Some(contratos) = por_obra.get(o.codigo.as_str()) {
        write!(h, "<details class=\"mas\"><summary>{} en {ANIO} para esta obra</summary>", plural(contratos.len(), "contrato firmado", "contratos firmados")).unwrap();
        for c in contratos.iter().take(5) {
            write!(h, "<p class=\"sub\"><a href=\"{PROCESO}{}\">{}</a>, {}</p>", esc(&c.ocid), esc(&titulo(&c.proveedor)), soles(c.monto)).unwrap();
        }
        if contratos.len() > 5 {
            write!(h, "<p class=\"sub\">y {} más.</p>", contratos.len() - 5).unwrap();
        }
        h.push_str("</details>");
    }
    h.push_str("</li>");
    h
}

/// Nombres de lugar de la región, para devolverles la mayúscula en los nombres de obras.
fn lugares_de(r: &Region) -> HashSet<String> {
    let obras = r.obras.lista.iter().take(MAX_OBRAS * 4).flat_map(|o| [o.distrito.as_str(), o.provincia.as_str()]);
    palabras_de_lugar(obras.chain([r.depto.mef, "PERU"]))
}

fn grafico_meses(g: &Gasto, hoy: &Hoy) -> String {
    let max = g.meses.iter().cloned().fold(1.0, f64::max);
    let mut h = String::from("<div class=\"meses\" role=\"img\" aria-label=\"Gasto de cada mes\">");
    for (i, v) in g.meses.iter().enumerate() {
        let clase = if i + 1 == hoy.mes { " class=\"hoy\"" } else { "" };
        write!(h, "<i{clase} style=\"height:{:.0}%\" title=\"{}: {}\"></i>", 100.0 * v / max, titulo(mes(i + 1)), soles(*v)).unwrap();
    }
    h.push_str("</div><div class=\"ejes\" aria-hidden=\"true\">");
    for inicial in ["E", "F", "M", "A", "M", "J", "J", "A", "S", "O", "N", "D"] {
        write!(h, "<span>{inicial}</span>").unwrap();
    }
    h.push_str("</div>");
    if let Some((i, v)) = g.meses.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)) {
        write!(h, "<p class=\"sub\">El mes de más gasto fue {}, con {}. {} aún no termina.</p>", mes(i + 1), soles(*v), titulo(mes(hoy.mes))).unwrap();
    }
    h.push_str("<details><summary>Ver la cifra de cada mes</summary><ul>");
    for (i, v) in g.meses.iter().enumerate().take(hoy.mes) {
        write!(h, "<li class=\"t\"><span>{}</span><span class=\"n\">{}</span></li>", titulo(mes(i + 1)), soles(*v)).unwrap();
    }
    h.push_str("</ul></details>");
    h
}

/// Mapa del Perú: cada región es un enlace y su color dice cuánto ha gastado.
fn mapa(orden: &[&Region]) -> String {
    let (min, max) = orden.iter().fold((100, 0), |(lo, hi), r| (lo.min(r.pct()), hi.max(r.pct())));
    let paso = ((max - min) as f64 / 5.0).max(1.0);
    let tramo = |p: u32| (((p - min) as f64 / paso) as usize).min(4);

    let mut lineas = MAPA.lines();
    let (ancho, alto) = lineas.next().and_then(|l| l.split_once(' ')).unwrap_or(("300", "440"));
    let mut formas = String::new();
    let mut cifras = String::new();
    for linea in lineas {
        let campos: Vec<&str> = linea.splitn(4, '|').collect();
        let [codigo, x, y, trazo] = campos[..] else { continue };
        let Some(r) = orden.iter().find(|r| r.depto.codigo == codigo) else { continue };
        let (p, t) = (r.pct(), tramo(r.pct()));
        write!(
            formas,
            "<a href=\"{}/\" data-c=\"{codigo}\" data-n=\"{}\" aria-label=\"{}: gastó {p}%\"><path fill=\"var(--m{})\" d=\"{trazo}\"/></a>",
            r.depto.slug,
            r.depto.nombre,
            r.depto.nombre,
            t + 1
        )
        .unwrap();
        // Las regiones más pequeñas solo muestran su número al acercar el mapa.
        let clase = if t >= 3 { " class=\"osc\"" } else { "" };
        let oculto = if SIN_ETIQUETA.contains(&codigo) { " data-h" } else { "" };
        write!(cifras, "<text{clase}{oculto} data-c=\"{codigo}\" x=\"{x}\" y=\"{y}\" dy=\"3\">{p}</text>").unwrap();
    }
    let mut h = format!("<svg class=\"mapa\" id=\"pe\" viewBox=\"-2 -2 {} {}\" role=\"group\" aria-label=\"Mapa del Perú por regiones\"><g>{formas}</g>{cifras}</svg><div class=\"esc\" aria-hidden=\"true\">", ancho.parse::<u32>().unwrap_or(300) + 4, alto.parse::<u32>().unwrap_or(440) + 4);
    for i in 1..=5 {
        write!(h, "<i style=\"background:var(--m{i})\"></i>").unwrap();
    }
    write!(h, "</div><div class=\"esc-t\"><span id=\"e0\">Gastó menos ({min}%)</span><span id=\"e1\">Gastó más ({max}%)</span></div>\
<p class=\"sub\" style=\"text-align:center;margin-top:.7rem\">Toca una región para entrar. Para las pequeñas, acerca el mapa con dos dedos o con el botón +.</p>\
<div id=\"mn\" hidden><details><summary>Ver la lista, de mejor a peor</summary><ol id=\"ml\"></ol></details>\
<p class=\"fuente\">Fuente: <a id=\"mu\" href=\"https://www.inei.gob.pe/estadisticas/indice-tematico/\">INEI, cuadro oficial</a>. Toca una región para ver todos sus resultados.</p></div>").unwrap();
    h
}

/// Un contorno del archivo de provincias o de distritos.
struct Forma {
    codigo: &'static str,
    x: &'static str,
    y: &'static str,
    area: f64,
    trazo: &'static str,
}

/// Ancho, alto y formas del bloque `codigo` ("04" en provincias.txt, "0405" en distritos.txt).
fn contornos(archivo: &'static str, codigo: &str) -> Option<(u32, u32, Vec<Forma>)> {
    let marca = format!("#{codigo} ");
    let mut lineas = archivo.lines().skip_while(|l| !l.starts_with(&marca));
    let mut medidas = lineas.next()?[marca.len()..].split(' ').filter_map(|n| n.parse::<u32>().ok());
    let (ancho, alto) = (medidas.next()?, medidas.next()?);
    let formas = lineas
        .take_while(|l| !l.starts_with('#'))
        .filter_map(|l| {
            let c: Vec<&str> = l.splitn(6, '|').collect();
            let [codigo, _, x, y, area, trazo] = c[..] else { return None };
            Some(Forma { codigo, x, y, area: area.parse().unwrap_or(0.0), trazo })
        })
        .collect();
    Some((ancho, alto, formas))
}

/// Una zona del mapa: una provincia dentro de su región o un distrito dentro de su provincia.
struct Zona {
    codigo: String,
    nombre: String,
    total: Monto,
    /// A dónde lleva tocarla.
    destino: String,
}

/// Mapa pintado según cuánto gastó cada zona, con su escala. Tocar una zona lleva a su página.
/// `None` si hay menos de dos zonas con dibujo.
fn mapa_gasto(archivo: &'static str, bloque: &str, zonas: &[Zona], aria: &str) -> Option<String> {
    let (ancho, alto, formas) = contornos(archivo, bloque)?;
    let dibujables: Vec<(&Forma, &Zona)> = formas.iter().filter_map(|f| zonas.iter().find(|z| z.codigo == f.codigo).map(|z| (f, z))).collect();
    if dibujables.len() < 2 {
        return None;
    }
    let de = |z: &Zona| pct(z.total.gastado, z.total.presupuesto);
    let (min, max) = dibujables.iter().fold((100, 0), |(lo, hi), (_, z)| (lo.min(de(z)), hi.max(de(z))));
    let paso = ((max - min) as f64 / 5.0).max(1.0);
    let (mut trazos, mut cifras) = (String::new(), String::new());
    for (f, z) in &dibujables {
        let (v, t) = (de(z), (((de(z) - min) as f64 / paso) as usize).min(4));
        write!(trazos, "<a href=\"{}\" aria-label=\"{}: gastó {v}%\"><path fill=\"var(--m{})\" d=\"{}\"/></a>", z.destino, esc(&z.nombre), t + 1, f.trazo).unwrap();
        // En los dibujos pequeños el número solo se muestra al acercar el mapa (data-h).
        // Área 0: el centro cae fuera de la forma y no hay dónde ponerlo.
        if f.area > 0.0 {
            let clase = if t >= 3 { " class=\"osc\"" } else { "" };
            let oculto = if f.area >= 700.0 { "" } else { " data-h" };
            write!(cifras, "<text{clase}{oculto} x=\"{}\" y=\"{}\" dy=\"3\">{v}</text>", f.x, f.y).unwrap();
        }
    }
    let mut h = format!(
        "<svg class=\"mapa llega\" viewBox=\"-3 -3 {} {}\" role=\"group\" aria-label=\"{aria}\"><g>{trazos}</g>{cifras}</svg><div class=\"esc\" aria-hidden=\"true\">",
        ancho + 6,
        alto + 6
    );
    for i in 1..=5 {
        write!(h, "<i style=\"background:var(--m{i})\"></i>").unwrap();
    }
    write!(h, "</div><div class=\"esc-t\"><span>Gastó menos ({min}%)</span><span>Gastó más ({max}%)</span></div>").unwrap();
    Some(h)
}

/// Lista de las zonas de un mapa, de la que más gastó a la que menos: es donde se leen los nombres.
fn lista_zonas(zonas: &[Zona]) -> String {
    let mut orden: Vec<&Zona> = zonas.iter().collect();
    orden.sort_by(|a, b| (b.total.gastado / b.total.presupuesto.max(1.0)).total_cmp(&(a.total.gastado / a.total.presupuesto.max(1.0))));
    let mut h = String::from("<ol class=\"zonas\">");
    for (i, z) in orden.iter().enumerate() {
        write!(
            h,
            "<li class=\"t\"><span><span class=\"puesto\">{}</span><a href=\"{}\">{}</a></span><span class=\"n\">{}%</span></li>",
            i + 1,
            z.destino,
            esc(&z.nombre),
            pct(z.total.gastado, z.total.presupuesto)
        )
        .unwrap();
    }
    h.push_str("</ol>");
    h
}

/// Una provincia: sus municipalidades y lo que gastaron juntas.
struct Provincia<'a> {
    /// Código de cuatro dígitos (departamento y provincia).
    codigo: String,
    nombre: String,
    ruta: String,
    munis: Vec<&'a Municipalidad>,
    total: Monto,
}

fn provincias_de(r: &Region) -> Vec<Provincia<'_>> {
    let mut salida: Vec<Provincia> = Vec::new();
    for m in &r.gasto.municipalidades {
        let Some(codigo) = m.ubigeo.get(..4) else { continue };
        let i = match salida.iter().position(|p| p.codigo == codigo) {
            Some(i) => i,
            None => {
                salida.push(Provincia { codigo: codigo.to_string(), nombre: nombre_propio(&m.provincia), ruta: ruta_de(&m.provincia), munis: Vec::new(), total: Monto::default() });
                salida.len() - 1
            }
        };
        salida[i].munis.push(m);
        salida[i].total.presupuesto += m.total.presupuesto;
        salida[i].total.gastado += m.total.gastado;
    }
    salida.sort_by(|a, b| a.codigo.cmp(&b.codigo));
    salida
}

/// Mapa de las provincias de una región. Vacío si tiene una sola.
fn mapa_provincias(r: &Region) -> String {
    let provincias = provincias_de(r);
    let zonas: Vec<Zona> = provincias.iter().map(|p| Zona { codigo: p.codigo.clone(), nombre: p.nombre.clone(), total: p.total, destino: format!("provincias/{}/", p.ruta) }).collect();
    let Some(mapa) = mapa_gasto(PROVINCIAS, r.depto.codigo, &zonas, &format!("Mapa de {} por provincias", r.depto.nombre)) else { return String::new() };
    format!(
        "<div class=\"carta\" id=\"provincias\"><h2>Sus provincias</h2><p class=\"sub\">El número es cuánto gastaron, de cada S/ 100, las municipalidades de cada provincia. Toca una provincia para entrar. Puedes acercar el mapa con dos dedos o con el botón +.</p>{mapa}{}{}</div>",
        lista_zonas(&zonas),
        fuente(&[F_GASTO, F_MAPA])
    )
}

/// La página de una provincia: el mapa de sus distritos y sus municipalidades.
fn pagina_provincia(p: &Provincia, r: &Region, obras: &[&Obra], hoy: &Hoy) -> String {
    let (region, n) = (r.depto.nombre, p.munis.len());
    let v = pct(p.total.gastado, p.total.presupuesto);
    let rutas = rutas_munis(&r.gasto.municipalidades);
    let mut c = format!(
        "<p class=\"sub\" style=\"margin-top:1rem\"><a href=\"../../\">{region}</a></p><h1 style=\"margin-top:.3rem\">Provincia de {}</h1><div class=\"fila-chip\">{}<span class=\"sub\">{}</span></div>",
        esc(&p.nombre),
        chip(v, hoy),
        plural(n, "municipalidad", "municipalidades")
    );
    // Cada distrito se pinta con lo que gastó la municipalidad que tiene allí su sede.
    let zonas: Vec<Zona> = p
        .munis
        .iter()
        .map(|m| Zona { codigo: m.ubigeo.clone(), nombre: municipalidad(&m.nombre), total: m.total, destino: format!("../../municipalidades/{}/", rutas[m.ejecutora.as_str()]) })
        .collect();
    if let Some(mapa) = mapa_gasto(DISTRITOS, &p.codigo, &zonas, &format!("Mapa de la provincia de {} por distritos", p.nombre)) {
        write!(
            c,
            "<div class=\"carta\" id=\"distritos\"><h2>Sus distritos</h2><p class=\"sub\">El número es cuánto gastó, de cada S/ 100, la municipalidad de cada distrito. Toca un distrito para entrar. Para los pequeños, acerca el mapa con dos dedos o con el botón +.</p>{mapa}{}</div>",
            fuente(&[F_GASTO, F_MAPA])
        )
        .unwrap();
    }
    write!(
        c,
        "<div class=\"carta\"><p class=\"sub\">Presupuesto {ANIO} de {}, al {}</p><p class=\"grande\">{} S/ {v} de cada S/ 100</p>{}{}",
        if n == 1 { "su municipalidad".to_string() } else { format!("sus {n} municipalidades") },
        fecha_larga(hoy.fecha),
        if n == 1 { "Gastó" } else { "Gastaron" },
        medidor(v, hoy),
        trio(&p.total)
    )
    .unwrap();
    let mut datos = Vec::new();
    if let Some(h) = habitantes(&format!("{}00", p.codigo)).filter(|h| *h > 0) {
        datos.push(format!("La provincia tiene {} habitantes: el presupuesto de sus municipalidades equivale a <b>{} por persona</b>.", miles(h), soles_exactos(p.total.presupuesto / h as f64)));
    }
    let todas = provincias_de(r);
    if todas.len() >= 3 {
        let razon = |t: &Monto| if t.presupuesto > 0.0 { t.gastado / t.presupuesto } else { 0.0 };
        let puesto = todas.iter().filter(|x| razon(&x.total) > razon(&p.total)).count() + 1;
        datos.push(format!("Es la número {puesto} de las {} provincias de {region} por cuánto gastaron sus municipalidades de cada S/ 100.", todas.len()));
    }
    let clave = crate::autoridades::clave;
    let paradas = hoy.paralizadas.de(r.depto.mef).iter().filter(|o| clave(&o.provincia) == clave(&p.nombre)).count();
    if paradas > 0 {
        datos.push(format!("La Contraloría registra {} en la provincia a {}.", plural(paradas, "obra paralizada", "obras paralizadas"), hoy.paralizadas.corte));
    }
    for d in datos {
        write!(c, "<p>{d}</p>").unwrap();
    }
    write!(c, "{}</div>", fuente(&[F_GASTO, F_POBLACION, F_PARALIZADAS])).unwrap();

    if !obras.is_empty() {
        let costo: f64 = obras.iter().map(|o| o.costo).sum();
        write!(
            c,
            "<div class=\"carta\" id=\"obras\"><h2>Sus obras</h2><p>En la provincia hay {} con presupuesto en {ANIO}, que cuestan {} en total, las haga quien las haga: municipalidades, Gobierno Regional o ministerios.</p><a class=\"boton\" href=\"obras/\">Ver {}</a>{}</div>",
            plural(obras.len(), "obra", "obras"),
            soles(costo),
            if obras.len() == 1 { "la obra".to_string() } else { format!("las {} obras", miles(obras.len() as u64)) },
            fuente(&[F_OBRAS])
        )
        .unwrap();
    }

    c.push_str("<div class=\"carta\" id=\"municipalidades\"><h2>Sus municipalidades</h2><ul>");
    let mut munis = p.munis.clone();
    munis.sort_by(|a, b| b.total.presupuesto.total_cmp(&a.total.presupuesto));
    for m in munis {
        c.push_str(&fila_municipalidad(m, r.depto.mef, hoy, &format!("../../municipalidades/{}", rutas[m.ejecutora.as_str()]), false));
    }
    write!(c, "</ul>{}</div>", fuente(&[F_GASTO, F_POBLACION, F_JNE])).unwrap();
    armar(
        Pagina {
            titulo: &format!("Provincia de {}, {region}: mapa y gasto de sus municipalidades {ANIO}", p.nombre),
            descripcion: &format!(
                "Las municipalidades de la provincia de {} ({region}) gastaron S/ {v} de cada S/ 100 de su presupuesto {ANIO}. Mira el mapa de sus distritos y entra a cada municipalidad.",
                p.nombre
            ),
            raiz: "../../../",
            tabs: Some((Tab::Municipios, "../../")),
            cuerpo: &c,
            guion: MAPA_JS,
        },
        hoy,
    )
}

const F_MAPA: (&str, &str) = ("Contornos: peru-geojson", "https://github.com/juaneladio/peru-geojson");

/// Botones para cambiar lo que pinta el mapa, y los datos de cada opción para el guion.
fn datos_mapa(orden: &[&Region]) -> (String, String) {
    const CORTOS: [(&str, &str); 7] =
        [("pobreza", "Pobreza"), ("anemia", "Anemia"), ("desnutricion", "Desnutrición"), ("agua", "Agua"), ("luz", "Luz"), ("internet", "Internet"), ("analfabetismo", "Leer y escribir")];
    let mut botones = String::from("<div class=\"ops\" id=\"mo\" role=\"group\" aria-label=\"Qué mostrar en el mapa\" hidden><button aria-pressed=\"true\" data-k=\"gasto\">Gasto</button>");
    let gasto: Vec<String> = orden.iter().map(|r| format!("\"{}\":{}", r.depto.codigo, r.pct())).collect();
    let mut datos = format!(
        "gasto:{{m:1,h:\"Cuánto gastó cada región\",s:\"El número es cuánto gastó de cada S/ 100 que tiene este año. Lima se cuenta sin los ministerios.\",v:{{{}}}}}",
        gasto.join(",")
    );
    for cab in INDICADORES.lines().filter_map(|l| l.strip_prefix('#')) {
        let campos: Vec<&str> = cab.split('|').collect();
        let [id, nombre, mejor, _, cuadro, _] = campos[..] else { continue };
        let Some((_, corto)) = CORTOS.iter().find(|(i, _)| *i == id) else { continue };
        let (nombre, detalle) = nombre.split_once(';').unwrap_or((nombre, ""));
        let mut valores = Vec::new();
        let (mut anio, mut pais) = (0, 0.0);
        for l in INDICADORES.lines() {
            let c: Vec<&str> = l.split('|').collect();
            let [i, ambito, serie] = c[..] else { continue };
            let Some((a, v, _)) = ultimo(serie) else { continue };
            if i != id {
                continue;
            }
            match ambito {
                "00" => (anio, pais) = (a, v),
                // El mapa tiene una sola forma para Lima: lleva el dato de Lima Metropolitana.
                "15M" => valores.push(format!("\"15\":{v}")),
                _ => valores.push(format!("\"{ambito}\":{v}")),
            }
        }
        // Sin el dato de cada región del mapa no se ofrece la opción.
        if orden.iter().any(|r| !valores.iter().any(|v| v.starts_with(&format!("\"{}\"", r.depto.codigo)))) {
            continue;
        }
        write!(botones, "<button aria-pressed=\"false\" data-k=\"{id}\">{corto}</button>").unwrap();
        write!(
            datos,
            ",{id}:{{m:{},h:\"{nombre}\",s:\"{}Porcentaje en cada región, dato de {anio}. En todo el Perú: {pais:.1}%. El verde más oscuro es la mejor situación. En Lima se muestra Lima Metropolitana.\",u:\"{cuadro}\",v:{{{}}}}}",
            (mejor == "+") as u8,
            if detalle.is_empty() { String::new() } else { format!("{detalle}. ") },
            valores.join(",")
        )
        .unwrap();
    }
    botones.push_str("</div>");
    (botones, datos)
}

/// Índice del buscador de la portada: una línea `tipo|nombre|detalle|dirección` por
/// región, provincia, municipalidad, obra y empresa. El orden es el de aparición.
fn indice(orden: &[&Region]) -> String {
    let limpio = |s: &str| s.replace(['|', '\n'], " ");
    let (mut reg, mut prov, mut muni, mut obra, mut emp) = (String::new(), String::new(), String::new(), String::new(), String::new());
    for r in orden {
        let (s, n) = (r.depto.slug, r.depto.nombre);
        writeln!(reg, "r|{n}||{s}/").unwrap();
        for p in provincias_de(r) {
            writeln!(prov, "p|{}|{n}|{s}/provincias/{}/", limpio(&p.nombre), p.ruta).unwrap();
        }
        let lugares = lugares_de(r);
        let provincias = provincias_de(r);
        let mut destino: HashMap<&str, String> = HashMap::new();
        for (p, obras) in provincias.iter().zip(obras_por_provincia(r, &provincias)) {
            for o in obras {
                destino.insert(o.codigo.as_str(), format!("{s}/provincias/{}/obras/", p.ruta));
            }
        }
        let rutas = rutas_munis(&r.gasto.municipalidades);
        for m in &r.gasto.municipalidades {
            let Some(ruta) = rutas.get(m.ejecutora.as_str()) else { continue };
            writeln!(muni, "m|{}|Provincia de {}, {n}|{s}/municipalidades/{ruta}/", limpio(&municipalidad(&m.nombre)), nombre_propio(&m.provincia)).unwrap();
        }
        for o in r.obras.lista.iter().take(MAX_OBRAS) {
            let lugar = if o.distrito.is_empty() { n.to_string() } else { format!("{}, {n}", nombre_propio(&o.distrito)) };
            let pagina = destino.get(o.codigo.as_str()).cloned().unwrap_or_else(|| format!("{s}/obras/"));
            writeln!(obra, "o|{}|{lugar}|{pagina}#q={}", limpio(&nombre_breve(&oracion(&o.nombre, &lugares), 110)), o.codigo).unwrap();
        }
        let mut vistas: Vec<&str> = Vec::new();
        for k in r.contratos.lista.iter().take(MAX_CONTRATOS) {
            if !vistas.contains(&k.proveedor.as_str()) {
                vistas.push(&k.proveedor);
                let q = sin_tildes(&k.proveedor).replace(['|', '#', '%'], " ");
                writeln!(emp, "e|{}|Contratos en {n}|{s}/contratos/#q={}", limpio(&titulo(&k.proveedor)), q.trim()).unwrap();
            }
        }
    }
    reg + &prov + &muni + &obra + &emp
}

// ---------------------------------------------------------------- páginas

fn portada(pais: &Gasto, orden: &[&Region], varias: usize, hoy: &Hoy) -> String {
    let p = pct(pais.total.gastado, pais.total.presupuesto);
    // Arriba va lo mínimo, para que el mapa se vea sin bajar: título, buscador y mapa.
    let mut c = String::from("<h1>¿Cómo se gasta la plata de tu región?</h1><div class=\"busca\"><input id=\"b\" type=\"search\" autocomplete=\"off\" enterkeyhint=\"search\" aria-label=\"Busca un distrito, una obra o una empresa\" placeholder=\"Busca tu distrito, una obra o una empresa\"><ul id=\"br\" hidden></ul><p class=\"sub\" id=\"bc\" aria-live=\"polite\"></p></div><div class=\"carta\"><h2 id=\"mt\">Cuánto gastó cada región</h2>");
    let (opciones, datos) = datos_mapa(orden);
    c.push_str(&opciones);
    c.push_str(&mapa(orden));
    c.push_str("<p class=\"sub\" id=\"ms\">El número es cuánto gastó de cada S/ 100 que tiene este año. Lima se cuenta sin los ministerios.</p>");
    write!(
        c,
        "</div><div class=\"carta\"><p class=\"sub\">Todo el Perú, al {}</p><p class=\"grande\">El Estado gastó S/ {p} de cada S/ 100</p>{}{}</div>",
        fecha_larga(hoy.fecha),
        format!("{}{}", medidor(p, hoy), anio_pasado("pais", p, hoy)),
        format!("{}{}", trio(&pais.total), fuente(&[F_GASTO, F_CONSULTA]))
    )
    .unwrap();
    write!(c, "<div class=\"carta\"><h2>Las {} regiones, de la que más gastó a la que menos</h2><ol>", orden.len()).unwrap();
    for (i, r) in orden.iter().enumerate() {
        let p = r.pct();
        write!(
            c,
            "<li><a class=\"todo\" href=\"{}/\"><div class=\"t\"><b><span class=\"puesto\">{}</span>{}</b><span class=\"n\">{p}%</span></div>{}\
<div class=\"t\"><p class=\"sub\">Gastó {} de {}{}</p>{}</div></a></li>",
            r.depto.slug,
            i + 1,
            r.depto.nombre,
            barra(p),
            soles(r.comparable().gastado),
            soles(r.comparable().presupuesto),
            if es_lima(r) { " (sin ministerios)" } else { "" },
            chip(p, hoy),
        )
        .unwrap();
    }
    c.push_str("</ol>");
    if varias > 0 {
        write!(c, "<p class=\"sub\">Además hay <a href=\"varias-regiones/\">{}</a>, como carreteras y redes nacionales.</p>", plural(varias, "obra que abarca varias regiones", "obras que abarcan varias regiones")).unwrap();
    }
    c.push_str("</div>");
    armar(
        Pagina {
            titulo: &format!("{NOMBRE}: presupuesto y gasto público del Perú, región por región"),
            descripcion: &format!("El presupuesto público del Perú {ANIO} en simple: cuánto tiene cada región, cuánto ha gastado, cómo van sus obras, quién gobierna y qué resultados se ven. Con datos oficiales."),
            raiz: "./",
            tabs: None,
            cuerpo: &c,
            guion: &format!("const D={{{datos}}};{MAPA_JS}{BUSCAR_JS}"),
        },
        hoy,
    )
}

/// Explica las palabras, los límites de los datos y de dónde sale cada cosa.
fn pagina_guia(hoy: &Hoy) -> String {
    let (a, b, l) = (hoy.anio_pct, hoy.anio_pct.saturating_sub(10), hoy.anio_pct.saturating_sub(25));
    let mut c = String::from("<h1>Cómo leer estas cifras</h1><p>Qué significa cada palabra, qué no dicen los datos y de dónde sale cada uno.</p><!--idx-->");
    write!(
        c,
        "<div class=\"carta\" id=\"palabras\"><h2>Las palabras</h2><ul>\
<li><b>Presupuesto</b><p class=\"sub\">La plata disponible para el año: lo aprobado al inicio más lo que se añadió después. Cambia durante el año. El MEF lo llama PIM.</p></li>\
<li><b>Gastado</b><p class=\"sub\">Lo que ya se recibió y debe pagarse: obras avanzadas, compras entregadas, sueldos del mes. El MEF lo llama devengado.</p></li>\
<li><b>S/ 80 de cada S/ 100</b><p class=\"sub\">Es el porcentaje gastado dicho en soles: de cada S/ 100 que la entidad tiene este año, ya gastó S/ 80.</p></li>\
<li><b>Va bien, va regular, va lento</b><p class=\"sub\">Compara lo gastado con el tiempo transcurrido. Hoy ya pasó el {a}% del año: «va bien» es haber gastado al menos {b}%, y «va lento» es estar por debajo de {l}%.</p></li>\
<li><b>Por persona</b><p class=\"sub\">El presupuesto dividido entre los habitantes que el INEI calcula para este año. Sirve para comparar lugares de distinto tamaño.</p></li>\
<li><b>Obra: pagado y avance</b><p class=\"sub\">«Pagado» es cuánta plata del costo total ya se gastó. «Avance» es cuánto de la obra está hecho, según lo registra la propia entidad. Si se pagó mucho y se avanzó poco, vale la pena preguntar.</p></li>\
<li><b>Obras para preguntar</b><p class=\"sub\">Cuatro señales: la Contraloría la registra como paralizada, el costo se duplicó o más desde que se aprobó, ya pasó la fecha prevista de fin y no está terminada, o el costo incluye arbitrajes con contratistas. Las tres últimas salen de los datos del MEF y no prueban nada malo por sí solas.</p></li>\
<li><b>Sin concurso</b><p class=\"sub\">Contratación directa: la entidad elige al proveedor sin competencia. La ley la permite en casos como emergencias o cuando hay un único proveedor. Se marca cuando pasa de S/ 20 de cada S/ 100 contratados.</p></li>\
<li><b>Un proveedor concentra</b><p class=\"sub\">Un solo proveedor recibió la mitad o más de lo que la entidad contrató en el año. A veces es solo una obra grande.</p></li>\
<li><b>Penalidad</b><p class=\"sub\">Descuento que la entidad le aplica al contratista por entregar tarde (mora) o por otro incumplimiento previsto en el contrato.</p></li>\
<li><b>Proveedor inhabilitado</b><p class=\"sub\">El Tribunal de Contrataciones le prohibió contratar con el Estado por un tiempo o para siempre. Casi siempre la sanción llega después de la firma: el contrato sigue siendo válido, pero conviene saber con quién se contrató.</p></li>\
<li><b>Contrato</b><p class=\"sub\">Un acuerdo firmado este año entre una entidad pública y una empresa o persona. Se muestra quién lo ganó, por cuánto y con qué tipo de concurso.</p></li>\
<li><b>Consorcio</b><p class=\"sub\">Varias empresas que se juntan para ganar un contrato. Aquí se puede ver cuáles son.</p></li>\
</ul></div>"
    )
    .unwrap();
    c.push_str(
        "<div class=\"carta\" id=\"cuidado\"><h2>Lo que las cifras no dicen</h2><ul>\
<li><b>Gastar rápido no es gastar bien</b><p class=\"sub\">El ritmo de gasto es una guía, no una nota. Una entidad puede gastar todo y gastar mal, o ir lento por una buena razón.</p></li>\
<li><b>No todo es del gobierno regional</b><p class=\"sub\">Las cifras de una región suman lo que gastan dentro de ella los ministerios, el gobierno regional y las municipalidades. Cada página lo separa en «¿Quién maneja la plata?».</p></li>\
<li><b>Lima se cuenta distinto</b><p class=\"sub\">Los ministerios registran en Lima gasto que es de todo el país. Por eso, al comparar regiones, Lima va sin los ministerios.</p></li>\
<li><b>Los resultados llegan con retraso</b><p class=\"sub\">La pobreza, la anemia o el acceso al agua salen de encuestas del INEI de uno o dos años atrás. Ponerlos junto al presupuesto de hoy ayuda a hacer preguntas, pero no prueba que una cosa cause la otra.</p></li>\
<li><b>Algunos datos son poco precisos</b><p class=\"sub\">En regiones pequeñas las encuestas tienen pocos casos. Cuando el INEI lo advierte, la página lo dice.</p></li>\
</ul></div>",
    );
    let fuentes: [(&str, String, (&str, &str)); 12] = [
        ("Presupuesto y gasto", format!("Se actualiza cada noche. Datos al {}.", fecha_larga(hoy.fecha)), F_GASTO),
        ("Obras", "Se actualiza cada noche. Costo, pagos y avance de cada inversión.".to_string(), F_OBRAS),
        ("Contratos", format!("Datos al {}. Se actualizan a mano cada cierto tiempo, porque el portal no permite la descarga automática.", fecha_larga(hoy.contratos)), F_CONTRATOS),
        ("Integrantes de consorcios", "Se actualiza cada noche.".to_string(), F_CONSORCIOS),
        (
            "Gobernadores y alcaldes",
            if hoy.autoridades.fecha.is_empty() { "Cada noche se busca el archivo más reciente del JNE.".to_string() } else { format!("Cada noche se busca el archivo más reciente; el actual es del {}.", fecha_larga(&hoy.autoridades.fecha)) },
            F_JNE,
        ),
        (
            "Obras paralizadas",
            if hoy.paralizadas.corte.is_empty() { "Informe trimestral de la Contraloría.".to_string() } else { format!("Informe trimestral de la Contraloría; el actual es a {}. Cada noche se busca si hay uno nuevo.", hoy.paralizadas.corte) },
            F_PARALIZADAS,
        ),
        (
            "Proveedores inhabilitados",
            if hoy.sancionados.corte.is_empty() { "Listado semanal del OECE.".to_string() } else { format!("Listado del Tribunal de Contrataciones que el OECE renueva cada semana; el actual es al {}.", fecha_larga(&hoy.sancionados.corte)) },
            F_SANCIONADOS,
        ),
        ("Penalidades a contratistas", "Las que cada entidad registró en el sistema de contrataciones; el OECE renueva el archivo cada semana.".to_string(), F_PENALIDADES),
        (
            "Año pasado",
            format!("La comparación con {} sale del mismo archivo de gasto del MEF de ese año. El MEF publica totales por mes, así que «a esta fecha» es una aproximación: los meses completos más la parte proporcional del mes en curso, sobre el presupuesto con que cerró ese año.", anio() - 1),
            F_GASTO,
        ),
        ("Población", "Proyección del INEI para cada distrito.".to_string(), F_POBLACION),
        ("Pobreza", "Informe anual del INEI; sale cada mayo con el dato del año anterior.".to_string(), ("INEI, cifras de pobreza 2025", "https://www.gob.pe/institucion/inei/informes-publicaciones/8087825-cifras-de-pobreza-2025")),
        ("Anemia, agua, luz y otros", "Series anuales del INEI por departamento: anemia, desnutrición, agua, luz, internet y analfabetismo.".to_string(), ("INEI, índice temático de estadísticas", "https://www.inei.gob.pe/estadisticas/indice-tematico/")),
    ];
    c.push_str("<div class=\"carta\" id=\"fuentes\"><h2>De dónde sale cada dato</h2><p class=\"sub\">Todo viene de fuentes oficiales y públicas. Cada bloque del sitio enlaza a la suya.</p><ul>");
    for (que, nota, (nombre, url)) in fuentes {
        write!(c, "<li><b>{que}</b><p class=\"sub\">{nota}</p><p class=\"sub\"><a href=\"{url}\">{nombre}</a></p></li>").unwrap();
    }
    write!(
        c,
        "</ul><p class=\"sub\">El total del país y el de cada región se compararon con la <a href=\"{}\">{}</a> y coinciden. Los contratos no se han contrastado con una segunda fuente.</p></div>",
        F_CONSULTA.1, F_CONSULTA.0
    )
    .unwrap();
    c.push_str(
        "<div class=\"carta\" id=\"quien\"><h2>Quién hace este sitio</h2>\
<p>Es un proyecto ciudadano independiente. No pertenece al Estado ni a ningún partido, y no recibe plata de ninguno.</p>\
<p>No pide registro ni usa cookies. El programa que arma el sitio es abierto: cualquiera puede revisarlo, copiarlo o avisar de un error.</p>\
<p><a class=\"boton\" href=\"https://github.com/johangm90/plata-publica\">Ver el código o avisar de un error</a></p></div>",
    );
    let c = con_indice(c, &[("palabras", "Las palabras"), ("cuidado", "Lo que no dicen"), ("fuentes", "De dónde salen"), ("quien", "Quién lo hace")]);
    armar(
        Pagina {
            titulo: &format!("Cómo leer las cifras de {NOMBRE} y de dónde salen"),
            descripcion: "Qué significan presupuesto, gastado y avance, qué no dicen los datos y de qué fuente oficial sale cada uno.",
            raiz: "../",
            tabs: None,
            cuerpo: &c,
            guion: "",
        },
        hoy,
    )
}

fn pagina_region(r: &Region, puesto: usize, de: usize, por_obra: &HashMap<&str, Vec<&Contrato>>, consorcios: &Consorcios, hoy: &Hoy) -> String {
    let (g, nombre) = (&r.gasto, r.depto.nombre);
    let p = pct(g.total.gastado, g.total.presupuesto);
    let mut c = String::new();

    write!(
        c,
        "<h1>{nombre}</h1><div class=\"fila-chip\">{}<span class=\"sub\">Puesto {puesto} de {de} regiones en gasto{}</span></div><!--idx-->",
        chip(r.pct(), hoy),
        if es_lima(r) { ", sin contar ministerios" } else { "" }
    )
    .unwrap();
    c.push_str(&mapa_provincias(r));
    write!(
        c,
        "<div class=\"carta\"><p class=\"sub\">Presupuesto {ANIO}, al {}</p><p class=\"grande\">Gastó S/ {p} de cada S/ 100</p>{}{}<p class=\"sub\">{}</p>",
        fecha_larga(hoy.fecha),
        format!("{}{}", medidor(p, hoy), anio_pasado(&format!("d{}", r.depto.codigo), p, hoy)),
        trio(&g.total),
        match hoy.dias_restantes {
            0 if hoy.cerrado => format!("El año {ANIO} ya terminó. Estas cifras se siguen ajustando unas semanas; las de {} aparecerán cuando el MEF las publique.", anio() + 1),
            0 => "Hoy es el último día del año.".to_string(),
            1 => "Queda 1 día para que termine el año.".to_string(),
            n => format!("Quedan {n} días para que termine el año."),
        }
    )
    .unwrap();
    if es_lima(r) {
        write!(
            c,
            "<p><b>Lima no se compara igual que las demás regiones.</b> Aquí se registra gran parte del gasto del gobierno central: de cada S/ 100, S/ {} los manejan ministerios y entidades nacionales con sede en la capital.</p>",
            pct(g.nacional.presupuesto, g.total.presupuesto)
        )
        .unwrap();
    }
    match habitantes(&format!("{}0000", r.depto.codigo)) {
        Some(h) if h > 0 => {
            write!(
                c,
                "<p>{nombre} tiene {} de habitantes: {} equivale a <b>{} por persona</b>.</p>{}</div>",
                personas(h),
                if es_lima(r) { "el presupuesto de su gobierno regional y sus municipalidades" } else { "el presupuesto" },
                soles_exactos(r.comparable().presupuesto / h as f64),
                fuente(&[F_GASTO, F_POBLACION])
            )
            .unwrap();
        }
        _ => write!(c, "{}</div>", fuente(&[F_GASTO])).unwrap(),
    }
    let mensaje = format!("Mira cómo se gasta la plata de {nombre}: va gastando S/ {p} de cada S/ 100 de este año. {SITIO}{}/", r.depto.slug);
    write!(c, "<a class=\"boton comp\" href=\"https://wa.me/?text={}\">{}Compartir por WhatsApp</a>", para_url(&mensaje), icono("share-2")).unwrap();
    c.push_str(
        "<div class=\"dos\"><a href=\"municipalidades/\">Busca tu municipalidad<span>Cuánto tiene y cuánto gastó tu distrito</span></a>\
<a href=\"obras/\">Mira las obras<span>Cuánto cuestan y cuánto han avanzado</span></a></div>",
    );

    c.push_str(&gobierno(r, hoy));
    c.push_str("<div class=\"carta\" id=\"quien\"><h2>¿Quién maneja la plata?</h2><ul>");
    // Nivel regional: un pliego por fila si pesa al menos 1% (en Lima son dos; en otras
    // regiones a veces un gobierno regional vecino ejecuta una obra compartida).
    let mut otros = Monto::default();
    for (pliego, m) in &g.regionales {
        if m.presupuesto >= g.regional.presupuesto * 0.01 {
            c.push_str(&fila(&esc(&nombre_pliego(pliego)), m, "", None));
        } else {
            otros.presupuesto += m.presupuesto;
            otros.gastado += m.gastado;
        }
    }
    // Menos de 1% del nivel regional es ruido para el lector: no se muestra.
    if otros.presupuesto >= g.regional.presupuesto * 0.01 {
        c.push_str(&fila("Otros gobiernos regionales", &otros, "", None));
    }
    if es_lima(r) {
        for (grupo, texto) in [(true, "de Lima Metropolitana"), (false, "de Lima Provincias")] {
            let (n, m) = suma_municipal(&g.municipalidades, grupo);
            c.push_str(&fila(&format!("Las {n} municipalidades {texto}"), &m, "", None));
        }
    } else {
        c.push_str(&fila(&format!("Las {} municipalidades", g.municipalidades.len()), &g.municipal, "", None));
    }
    c.push_str(&fila("Ministerios y entidades nacionales", &g.nacional, "", None));
    write!(c, "</ul>{}</div>", fuente(&[F_GASTO])).unwrap();

    c.push_str("<div class=\"carta\" id=\"en-que\"><h2>¿En qué se gasta?</h2><ul>");
    let principales = 8.min(g.funciones.len());
    for (f, m) in &g.funciones[..principales] {
        let (ic, amigable) = funcion(f);
        c.push_str(&fila(&format!("{}{}", icono(ic), esc(&amigable)), m, "", None));
    }
    let resto = g.funciones[principales..].iter().fold(Monto::default(), |mut a, (_, m)| {
        a.presupuesto += m.presupuesto;
        a.gastado += m.gastado;
        a
    });
    if resto.presupuesto > 0.0 {
        c.push_str(&fila(&format!("{}Todo lo demás", icono("ellipsis")), &resto, "", None));
    }
    write!(c, "</ul>{}</div>", fuente(&[F_GASTO])).unwrap();
    c.push_str(&resultados(r));

    write!(
        c,
        "<div class=\"carta\" id=\"tipo\"><h2>¿Sueldos, compras u obras?</h2><p class=\"sub\">Cómo se reparte el presupuesto según el tipo de gasto.</p>{}{}</div>",
        partes_de(&g.tipos, g.total.presupuesto, 4, tipo_de_gasto),
        fuente(&[F_GASTO])
    )
    .unwrap();
    write!(
        c,
        "<div class=\"carta\" id=\"origen\"><h2>¿De dónde viene la plata?</h2><p class=\"sub\">El origen de cada S/ 100 del presupuesto.</p>{}{}</div>",
        partes_de(&g.fuentes, g.total.presupuesto, 6, fuente_de_plata),
        fuente(&[F_GASTO])
    )
    .unwrap();

    c.push_str(&bloque_control(hoy.control.regional(r.depto.nombre), "el gobierno regional y sus dependencias", &lugares_de(r), hoy));
    c.push_str("<div class=\"carta\" id=\"meses\"><h2>¿Cuánto se gastó cada mes?</h2>");
    c.push_str(&grafico_meses(g, hoy));
    write!(c, "{}</div>", fuente(&[F_GASTO])).unwrap();

    let munis = &g.municipalidades;
    let mut lentas: Vec<&Municipalidad> = munis.iter().filter(|m| m.total.presupuesto >= PISO_COMPARACION).collect();
    lentas.sort_by(|a, b| (a.total.gastado / a.total.presupuesto).total_cmp(&(b.total.gastado / b.total.presupuesto)));
    if lentas.len() > 3 {
        write!(c, "<div class=\"carta\" id=\"municipios\"><h2>Las municipalidades que menos han gastado</h2><p class=\"sub\">Entre las {} que tienen más de {}.</p><ul>", lentas.len(), soles(PISO_COMPARACION)).unwrap();
        let rutas = rutas_munis(munis);
        for m in lentas.iter().take(4) {
            c.push_str(&fila_municipalidad(m, r.depto.mef, hoy, &format!("municipalidades/{}", rutas[m.ejecutora.as_str()]), false));
        }
        write!(c, "</ul><a class=\"boton\" href=\"municipalidades/\">Ver las {} municipalidades</a>{}</div>", munis.len(), fuente(&[F_GASTO, F_POBLACION])).unwrap();
    }

    let obras = &r.obras.lista;
    if !obras.is_empty() {
        let lugares = lugares_de(r);
        write!(
            c,
            "<div class=\"carta\" id=\"obras\"><h2>Las obras con más plata este año</h2><p class=\"sub\">Para obras hay {} y se gastó el {}%. Son {} obras con presupuesto.</p><ul>",
            soles(g.obras.presupuesto),
            pct(g.obras.gastado, g.obras.presupuesto),
            miles(obras.len() as u64),
        )
        .unwrap();
        let mut por_anio: Vec<&Obra> = obras.iter().collect();
        por_anio.sort_by(|a, b| b.presupuesto_anio.total_cmp(&a.presupuesto_anio));
        for o in por_anio.iter().take(3) {
            c.push_str(&tarjeta_obra(o, &lugares, por_obra, hoy, false));
        }
        c.push_str("</ul>");
        let paradas = hoy.paralizadas.de(r.depto.mef).len();
        if paradas > 0 {
            write!(c, "<p class=\"sub\">La Contraloría registra <a href=\"obras/#paralizadas\">{} en {nombre}</a> a {}.</p>", plural(paradas, "obra paralizada", "obras paralizadas"), hoy.paralizadas.corte).unwrap();
        }
        write!(c, "<a class=\"boton\" href=\"obras/\">Ver {}</a>{}</div>", if obras.len() == 1 { "la obra".to_string() } else { format!("las {} obras", miles(obras.len() as u64)) }, fuente(&[F_OBRAS])).unwrap();
    }

    let empresas = agrupar(&r.contratos.lista, |c| (c.proveedor_id.as_str(), c.proveedor.as_str()));
    if !empresas.is_empty() {
        write!(
            c,
            "<div class=\"carta\" id=\"empresas\"><h2>Las empresas que más contrataron</h2><p class=\"sub\">Con entidades públicas que tienen su sede en {nombre}, en {ANIO}.</p><ul>"
        )
        .unwrap();
        for e in empresas.iter().take(3) {
            c.push_str(&fila_empresa(e, consorcios));
        }
        write!(c, "</ul><a class=\"boton\" href=\"contratos/\">Ver los contratos de {nombre}</a>{}</div>", fuente(&[F_CONTRATOS, F_CONSORCIOS])).unwrap();
    }

    let c = con_indice(c, &[("gobierno", "Quién gobierna"), ("quien", "Quién la maneja"), ("en-que", "En qué se gasta"), ("resultados", "Resultados"), ("tipo", "Sueldos u obras"), ("origen", "De dónde viene"), ("control", "Contraloría"), ("meses", "Mes a mes"), ("municipios", "Municipios lentos"), ("obras", "Obras"), ("empresas", "Empresas")]);
    armar(
        Pagina {
            titulo: &format!("Presupuesto de {nombre} {ANIO}: cuánto tiene y cuánto ha gastado"),
            descripcion: &format!(
                "{nombre} gastó {} de {} de su presupuesto público {ANIO}. Mira quién gobierna, quién gasta la plata, en qué, cómo van las obras y qué resultados se ven.",
                soles(g.total.gastado),
                soles(g.total.presupuesto)
            ),
            raiz: "../",
            tabs: Some((Tab::Resumen, "./")),
            cuerpo: &c,
            guion: MAPA_JS,
        },
        hoy,
    )
}

/// Resumen de los contratos de una entidad: (total, sin concurso, mayor proveedor: id, nombre, monto, contratos).
struct Compras<'a> {
    total: f64,
    contratos: usize,
    directa: f64,
    mayor: (&'a str, &'a str, f64),
}

fn compras<'a>(contratos: impl Iterator<Item = &'a Contrato>) -> Compras<'a> {
    let mut r = Compras { total: 0.0, contratos: 0, directa: 0.0, mayor: ("", "", 0.0) };
    let mut por_proveedor: HashMap<&str, (&str, f64)> = HashMap::new();
    for k in contratos {
        r.total += k.monto;
        r.contratos += 1;
        if k.metodo == "Contratación Directa" {
            r.directa += k.monto;
        }
        por_proveedor.entry(k.proveedor_id.as_str()).or_insert((k.proveedor.as_str(), 0.0)).1 += k.monto;
    }
    if let Some((id, (nombre, monto))) = por_proveedor.into_iter().max_by(|a, b| a.1 .1.total_cmp(&b.1 .1).then_with(|| b.0.cmp(a.0))) {
        r.mayor = (id, nombre, monto);
    }
    r
}

/// Tarjeta con las penalidades de una lista: total y los contratistas más penalizados.
fn bloque_penalidades(lista: &[&Penalidad], quien: &str, hoy: &Hoy) -> String {
    if lista.is_empty() {
        return String::new();
    }
    let total: f64 = lista.iter().map(|p| p.monto).sum();
    // RUC -> (monto, penalidades, por atraso, entidades).
    let mut por_ruc: HashMap<&str, (f64, usize, usize, HashSet<&str>)> = HashMap::new();
    for p in lista {
        let e = por_ruc.entry(p.ruc.as_str()).or_default();
        e.0 += p.monto;
        e.1 += 1;
        e.2 += p.mora as usize;
        e.3.insert(p.entidad.as_str());
    }
    let mut por_ruc: Vec<(&str, (f64, usize, usize, HashSet<&str>))> = por_ruc.into_iter().collect();
    por_ruc.sort_by(|a, b| b.1 .0.total_cmp(&a.1 .0).then(a.0.cmp(b.0)));
    let mut h = format!(
        "<div class=\"carta\" id=\"penalidades\"><h2>Penalidades a contratistas</h2><p class=\"sub\">En {ANIO} {quien} {} por {} a {}, por atrasos u otros incumplimientos del contrato. Solo aparecen las que cada entidad registró en el sistema de contrataciones: que no haya penalidades no significa que no hubo atrasos.</p><ul>",
        plural(lista.len(), "penalidad", "penalidades"),
        soles(total),
        plural(por_ruc.len(), "contratista", "contratistas")
    );
    let fila = |(ruc, (monto, n, mora, entidades)): &(&str, (f64, usize, usize, HashSet<&str>))| {
        let nombre = hoy.proveedores.get(*ruc).map(|n| titulo(&reponer_enie(n))).unwrap_or_else(|| format!("RUC {ruc}"));
        let ficha = if es_ruc(ruc) { format!(" <a href=\"{PROVEEDOR}{ruc}\">Ficha oficial del proveedor</a>") } else { String::new() };
        let de = if entidades.len() == 1 { esc(&titulo(entidades.iter().next().unwrap())) } else { format!("{} entidades", entidades.len()) };
        let atraso = if *mora == 0 { String::new() } else if mora == n { " Por atraso.".to_string() } else { format!(" {mora} por atraso.") };
        format!("<li><div class=\"t\"><b>{}</b><span class=\"n\">{}</span></div><p class=\"sub\">{} de {de}.{atraso}{ficha}</p></li>", esc(&nombre), soles(*monto), plural(*n, "penalidad", "penalidades"))
    };
    for e in por_ruc.iter().take(5) {
        h.push_str(&fila(e));
    }
    h.push_str("</ul>");
    if por_ruc.len() > 5 {
        write!(h, "<details class=\"mas\"><summary>Ver {} más</summary><ul>", (por_ruc.len() - 5).min(20)).unwrap();
        for e in por_ruc.iter().skip(5).take(20) {
            h.push_str(&fila(e));
        }
        h.push_str("</ul></details>");
    }
    write!(h, "{}</div>", fuente(&[F_PENALIDADES])).unwrap();
    h
}

const F_PENALIDADES: (&str, &str) = ("OECE, contratos con penalidades", crate::sancionados::PORTAL);

const F_SANCIONADOS: (&str, &str) = ("OECE, proveedores sancionados por el Tribunal de Contrataciones", crate::sancionados::PORTAL);

/// Un proveedor inhabilitado que tiene contratos en la lista.
struct Inhabilitado<'a> {
    ruc: &'a str,
    nombre: &'a str,
    sancion: &'a Sancion,
    /// Contratos firmados con la inhabilitación en vigor, y los firmados antes de ella.
    durante: Vec<&'a Contrato>,
    antes: Vec<&'a Contrato>,
    /// Nombre del consorcio, si contrató como integrante de uno.
    consorcio: Option<&'a str>,
}

/// Cruza los contratos con el listado de inhabilitados: por el RUC del proveedor
/// o, si es un consorcio, por el de cada integrante.
fn inhabilitados<'a>(contratos: impl Iterator<Item = &'a Contrato>, consorcios: &'a Consorcios, hoy: &Hoy<'a>) -> Vec<Inhabilitado<'a>> {
    let corte = hoy.sancionados.corte.as_str();
    let mut por_ruc: HashMap<&str, Inhabilitado> = HashMap::new();
    if corte.is_empty() {
        return Vec::new();
    }
    for k in contratos {
        let id = k.proveedor_id.trim_start_matches("PE-RUC-");
        let mut partes: Vec<(&str, &str, Option<&str>)> = Vec::new();
        if es_ruc(id) {
            partes.push((id, k.proveedor.as_str(), None));
        } else {
            for m in consorcios.get(id).into_iter().flatten() {
                partes.push((m.ruc.as_str(), m.nombre.as_str(), Some(k.proveedor.as_str())));
            }
        }
        for (ruc, nombre, consorcio) in partes {
            let lista = hoy.sancionados.de(ruc);
            // Vale la inhabilitación en vigor el día de la firma; si no hay, la que rige hoy.
            let en_firma = lista.iter().find(|s| s.vigente(&k.firma));
            let Some(sancion) = en_firma.or_else(|| lista.iter().find(|s| s.vigente(corte) && s.desde.as_str() > k.firma.as_str())) else { continue };
            let e = por_ruc.entry(ruc).or_insert(Inhabilitado { ruc, nombre, sancion, durante: Vec::new(), antes: Vec::new(), consorcio });
            if en_firma.is_some() {
                if e.durante.is_empty() {
                    e.sancion = sancion;
                }
                e.durante.push(k);
            } else {
                e.antes.push(k);
            }
        }
    }
    let mut salida: Vec<Inhabilitado> = por_ruc.into_values().collect();
    let monto = |l: &[&Contrato]| l.iter().map(|k| k.monto).sum::<f64>();
    salida.sort_by(|a, b| monto(&b.durante).total_cmp(&monto(&a.durante)).then(monto(&b.antes).total_cmp(&monto(&a.antes))).then(a.ruc.cmp(b.ruc)));
    salida
}

fn fila_inhabilitado(i: &Inhabilitado) -> String {
    let monto = |l: &[&Contrato]| l.iter().map(|k| k.monto).sum::<f64>();
    let s = i.sancion;
    let periodo = if s.hasta.is_empty() { format!("desde el {}, definitiva", fecha_larga(&s.desde)) } else { format!("del {} al {}", fecha_larga(&s.desde), fecha_larga(&s.hasta)) };
    let mut h = format!("<li><div class=\"t\"><b>{}</b><span class=\"n\">{}</span></div>", esc(&titulo(&reponer_enie(i.nombre))), soles(monto(&i.durante) + monto(&i.antes)));
    if let Some(c) = i.consorcio {
        write!(h, "<p class=\"sub\">Contrató como integrante de {}; el monto es el del contrato completo.</p>", esc(&titulo(&reponer_enie(c)))).unwrap();
    }
    let enlaces = |l: &[&Contrato]| l.iter().take(3).map(|k| format!("<a href=\"{PROCESO}{}\">{}</a>", esc(&k.ocid), fecha_larga(&k.firma))).collect::<Vec<_>>().join(", ");
    if !i.durante.is_empty() {
        write!(h, "<div class=\"fila-chip\"><span class=\"chip lento\">{}Firma dentro de la inhabilitación</span></div><p class=\"sub\">{} por {} con fecha de firma dentro del periodo de inhabilitación, según el listado: {}.</p>", icono("circle-dot"), plural(i.durante.len(), "contrato", "contratos"), soles(monto(&i.durante)), enlaces(&i.durante)).unwrap();
    }
    if !i.antes.is_empty() {
        write!(h, "<div class=\"fila-chip\"><span class=\"chip reg\">{}Inhabilitado después de firmar</span></div><p class=\"sub\">{} por {} {} antes de la sanción: {}.</p>", icono("circle-dot"), plural(i.antes.len(), "contrato", "contratos"), soles(monto(&i.antes)), if i.antes.len() == 1 { "firmado" } else { "firmados" }, enlaces(&i.antes)).unwrap();
    }
    let motivo = motivo_breve(&s.motivo);
    let motivo = if motivo.is_empty() { String::new() } else { format!(" Motivo: {}.", esc(&motivo)) };
    write!(h, "<p class=\"sub\">Inhabilitación {periodo} (resolución {}).{motivo} <a href=\"{PROVEEDOR}{}\">Ficha oficial del proveedor</a></p></li>", esc(&s.resolucion), i.ruc).unwrap();
    h
}

/// Las causas de la ley son largas y a veces vienen varias juntas: se resumen las más comunes.
fn motivo_breve(s: &str) -> String {
    let m = s.to_lowercase();
    let mut partes = Vec::new();
    for (clave, breve) in [
        ("documentos falsos", "presentar documentos falsos o adulterados"),
        ("información inexacta", "presentar información inexacta"),
        ("estando impedido", "contratar con el Estado estando impedido"),
        ("resuelva el contrato", "ocasionar que la entidad resuelva el contrato"),
        ("perfeccionar el contrato", "no firmar el contrato que ganó"),
    ] {
        if m.contains(clave) {
            partes.push(breve.to_string());
        }
    }
    if partes.is_empty() && !m.is_empty() {
        // Otra causa: su primera frase.
        let corta = s.split(['*', ',']).next().unwrap_or(s).trim();
        let mut c = corta.chars();
        partes.push(c.next().map(|p| p.to_lowercase().collect::<String>() + c.as_str()).unwrap_or_default());
    }
    partes.join(" y ")
}

fn bloque_inhabilitados(lista: &[Inhabilitado], hoy: &Hoy) -> String {
    if lista.is_empty() {
        return String::new();
    }
    let mut h = format!(
        "<div class=\"carta\" id=\"sancionados\"><h2>Proveedores inhabilitados</h2><p class=\"sub\">Empresas y personas con contratos de {ANIO} que figuran en el listado de inhabilitados para contratar con el Estado del Tribunal de Contrataciones, al {}. Una sanción puede estar suspendida por un juez o en revisión: la ficha oficial tiene el estado al día.</p><ul>",
        fecha_larga(&hoy.sancionados.corte)
    );
    for i in lista.iter().take(5) {
        h.push_str(&fila_inhabilitado(i));
    }
    h.push_str("</ul>");
    if lista.len() > 5 {
        write!(h, "<details class=\"mas\"><summary>Ver los otros {}</summary><ul>", lista.len() - 5).unwrap();
        for i in lista.iter().skip(5).take(100) {
            h.push_str(&fila_inhabilitado(i));
        }
        h.push_str("</ul></details>");
    }
    write!(h, "{}</div>", fuente(&[F_SANCIONADOS, F_CONTRATOS, F_CONSORCIOS])).unwrap();
    h
}

/// Con menos contratos que estos no tiene sentido hablar de concentración.
const MIN_CONTRATOS: usize = 5;

/// Contratos firmados por una municipalidad. El OECE no usa los códigos del MEF: se
/// cruza por nombre, y solo si ese nombre no se repite en la región.
fn contratos_de<'a>(m: &Municipalidad, r: &'a Region) -> Vec<&'a Contrato> {
    // (¿es provincial?, palabras del nombre sin «municipalidad distrital de»).
    let limpio = |n: &str| {
        let n: String = sin_tildes(n).chars().map(|c| if c == 'ñ' || c == '¥' { 'n' } else if c.is_ascii_alphanumeric() { c } else { ' ' }).collect();
        let provincial = n.contains("provincial") || n.contains("metropolitana");
        let palabras: Vec<String> = n.split_whitespace().skip_while(|p| ["municipalidad", "distrital", "provincial", "de"].contains(p)).map(str::to_string).collect();
        (provincial, palabras)
    };
    let (prov, mio) = limpio(&m.nombre);
    if mio.is_empty() || r.gasto.municipalidades.iter().filter(|o| limpio(&o.nombre) == (prov, mio.clone())).count() != 1 {
        return Vec::new();
    }
    // Compradores de la región que son municipalidades del mismo tipo.
    let mut compradores: HashMap<&str, Vec<String>> = HashMap::new();
    for c in &r.contratos.lista {
        if !compradores.contains_key(c.comprador_id.as_str()) && sin_tildes(&c.comprador).starts_with("municipalidad") {
            let (p, n) = limpio(&c.comprador);
            if p == prov {
                compradores.insert(c.comprador_id.as_str(), n);
            }
        }
    }
    // El mismo nombre; o con un artículo o «villa de» delante («La Villa de Cayma» es
    // Cayma); o con una sola letra distinta en un nombre largo («Ccapacmarca»).
    const RELLENO: [&str; 7] = ["la", "el", "los", "las", "de", "del", "villa"];
    let igual = |n: &Vec<String>| *n == mio;
    let con_relleno = |n: &Vec<String>| {
        let (largo, corto) = if n.len() > mio.len() { (n, &mio) } else { (&mio, n) };
        largo.len() > corto.len() && largo.ends_with(corto) && largo[..largo.len() - corto.len()].iter().all(|p| RELLENO.contains(&p.as_str()))
    };
    let casi = |n: &Vec<String>| {
        let (a, b) = (n.concat(), mio.concat());
        a.len() >= 8 && crate::autoridades::diferencia(&a, &b) == 1
    };
    let reglas: [&dyn Fn(&Vec<String>) -> bool; 3] = [&igual, &con_relleno, &casi];
    for (i, regla) in reglas.iter().enumerate() {
        let hallados: Vec<&str> = compradores.iter().filter(|(_, n)| regla(n)).map(|(id, _)| *id).collect();
        match hallados[..] {
            [] => continue,
            [id] => {
                if i > 0 && std::env::var("PLATA_DEPURAR").is_ok() {
                    eprintln!("contratos aproximado: {} -> {}", m.nombre, compradores[id].join(" "));
                }
                return r.contratos.lista.iter().filter(|c| c.comprador_id == id).collect();
            }
            _ => return Vec::new(),
        }
    }
    Vec::new()
}

/// La página de una municipalidad: su plata, su alcalde, sus obras y sus contratos.
fn pagina_municipalidad(m: &Municipalidad, r: &Region, por_obra: &HashMap<&str, Vec<&Contrato>>, consorcios: &Consorcios, hoy: &Hoy) -> String {
    let nombre = nombre_propio(&m.nombre);
    let region = r.depto.nombre;
    let p = pct(m.total.gastado, m.total.presupuesto);
    let provincial = m.nombre.contains("PROVINCIAL") || m.nombre.contains("METROPOLITANA");
    let mut c = format!(
        "<p class=\"sub\" style=\"margin-top:1rem\"><a href=\"../\">Municipalidades de {region}</a></p><h1 style=\"margin-top:.3rem\">{}</h1><div class=\"fila-chip\">{}<span class=\"sub\"><a href=\"../../provincias/{}/\">Provincia de {}</a>, {region}</span></div><!--idx-->",
        esc(&nombre),
        chip(p, hoy),
        ruta_de(&m.provincia),
        esc(&nombre_propio(&m.provincia))
    );
    write!(c, "<div class=\"carta\"><p class=\"sub\">Presupuesto {ANIO}, al {}</p><p class=\"grande\">Gastó S/ {p} de cada S/ 100</p>{}{}", fecha_larga(hoy.fecha), format!("{}{}", medidor(p, hoy), anio_pasado(&format!("m{}", m.ejecutora), p, hoy)), trio(&m.total)).unwrap();
    // La provincial atiende a toda la provincia; la distrital, a su distrito.
    let (ubigeo, de_donde) = if provincial { (format!("{}00", &m.ubigeo[..4.min(m.ubigeo.len())]), "de la provincia") } else { (m.ubigeo.clone(), "del distrito") };
    if let Some(h) = habitantes(&ubigeo).filter(|h| *h > 0) {
        write!(c, "<p>Son {} habitantes {de_donde}: el presupuesto equivale a <b>{} por persona</b>.</p>", miles(h), soles_exactos(m.total.presupuesto / h as f64)).unwrap();
    }
    let municipal = &r.gasto.municipal;
    write!(
        c,
        "<p class=\"sub\">Todas las municipalidades de {region} juntas gastaron S/ {} de cada S/ 100.</p>{}</div>",
        pct(municipal.gastado, municipal.presupuesto),
        fuente(&[F_GASTO, F_POBLACION])
    )
    .unwrap();

    c.push_str(&bloque_comparada(m, r, hoy));

    // Quién gobierna.
    if !hoy.autoridades.fecha.is_empty() {
        c.push_str("<div class=\"carta\" id=\"alcalde\"><h2>¿Quién gobierna?</h2>");
        match alcalde_de(m, r.depto.mef, hoy) {
            Some(a) => {
                let cargo = match (a.mujer, provincial) {
                    (true, true) => "Alcaldesa provincial",
                    (true, false) => "Alcaldesa distrital",
                    (false, true) => "Alcalde provincial",
                    (false, false) => "Alcalde distrital",
                };
                // El periodo municipal dura cuatro años y termina un 31 de diciembre.
                let inicio = partes(&a.hasta).map(|(anio, _, _)| format!("{}-01-01", anio - 3)).unwrap_or_else(|| a.desde.clone());
                write!(c, "<ul>{}</ul>", fila_autoridad(cargo, a, &inicio)).unwrap();
                if !a.hasta.is_empty() {
                    write!(c, "<p class=\"sub\">Su periodo termina el {}.</p>", fecha_larga(&a.hasta)).unwrap();
                }
            }
            None => c.push_str("<p class=\"sub\">El archivo del JNE no trae a quien ocupa hoy la alcaldía. Aparecerá aquí cuando lo publique.</p>"),
        }
        write!(c, "<p class=\"sub\">Archivo del JNE del {}.</p>{}</div>", fecha_larga(&hoy.autoridades.fecha), fuente(&[F_JNE])).unwrap();
    }

    // En qué y en qué tipo de cosas.
    let funciones = crate::gasto::ordenar(m.funciones.clone());
    if !funciones.is_empty() {
        write!(c, "<div class=\"carta\" id=\"en-que\"><h2>¿En qué se gasta?</h2><p class=\"sub\">De cada S/ 100 de su presupuesto, cuánto va a cada cosa.</p>{}{}</div>", partes_de(&funciones, m.total.presupuesto, 6, funcion), fuente(&[F_GASTO])).unwrap();
    }
    let fuentes = crate::gasto::ordenar(m.fuentes.clone());
    if !fuentes.is_empty() {
        let canon = canon_de(m);
        // El canon llega según lo que se extrae en la zona, no según cuánta gente vive allí.
        let nota = if canon.presupuesto >= 0.2 * m.total.presupuesto {
            let por_persona = poblacion_de(m).map(|h| format!(", unos {} por persona", soles_exactos(canon.presupuesto / h as f64))).unwrap_or_default();
            format!(
                "<p>De cada S/ 100 de su presupuesto, <b>S/ {} vienen del canon y las regalías</b>{por_persona}: plata que llega sobre todo por la minería, el gas, el petróleo u otros recursos que se explotan en su región (y, en algunas zonas, por las aduanas), y que por ley se usa sobre todo en obras. De esa plata gastó S/ {} de cada S/ 100.</p>",
                pct(canon.presupuesto, m.total.presupuesto),
                pct(canon.gastado, canon.presupuesto)
            )
        } else {
            String::new()
        };
        write!(c, "<div class=\"carta\" id=\"origen\"><h2>¿De dónde viene la plata?</h2><p class=\"sub\">El origen de cada S/ 100 de su presupuesto.</p>{nota}{}{}</div>", partes_de(&fuentes, m.total.presupuesto, 5, fuente_de_plata), fuente(&[F_GASTO])).unwrap();
    }
    let tipos = crate::gasto::ordenar(m.tipos.clone());
    if !tipos.is_empty() {
        write!(c, "<div class=\"carta\" id=\"tipo\"><h2>¿Sueldos, compras u obras?</h2>{}{}</div>", partes_de(&tipos, m.total.presupuesto, 5, tipo_de_gasto), fuente(&[F_GASTO])).unwrap();
    }

    // Obras que ejecuta esta municipalidad.
    let obras: Vec<&Obra> = r.obras.lista.iter().filter(|o| o.ejecutora == m.ejecutora).collect();
    if !obras.is_empty() {
        let lugares = lugares_de(r);
        let con = |clave: &str| obras.iter().filter(|o| senales(o, hoy).iter().any(|s| s.0 == clave)).count();
        let mut avisos = Vec::new();
        for (clave, uno, varios) in [("alerta-paralizada", "está paralizada", "están paralizadas"), ("alerta-costo", "duplicó su costo", "duplicaron su costo"), ("alerta-plazo", "tiene el plazo vencido", "tienen el plazo vencido"), ("alerta-arbitraje", "tiene arbitrajes", "tienen arbitrajes")] {
            match con(clave) {
                0 => {}
                1 => avisos.push(format!("1 {uno}")),
                n => avisos.push(format!("{n} {varios}")),
            }
        }
        write!(
            c,
            "<div class=\"carta\" id=\"obras\"><h2>Sus obras</h2><p class=\"sub\">Tiene {} con presupuesto este año.{}{}</p><ul>",
            plural(obras.len(), "obra", "obras"),
            if avisos.is_empty() { String::new() } else { format!(" De ellas, {}.", avisos.join(", ")) },
            if obras.len() > 5 { " Primero van las cinco de mayor costo." } else { "" }
        )
        .unwrap();
        for o in obras.iter().take(5) {
            c.push_str(&tarjeta_obra(o, &lugares, por_obra, hoy, false));
        }
        c.push_str("</ul>");
        if obras.len() > 5 {
            let resto = obras.len() - 5;
            let resumen = if resto > 100 { "Ver 100 obras más".to_string() } else { format!("Ver las otras {resto}") };
            write!(c, "<details class=\"mas\"><summary>{resumen}</summary><ul>").unwrap();
            // Hay municipalidades con cientos de obras (las del canon minero): pasado un punto, la lista sigue en su provincia.
            for o in obras.iter().skip(5).take(100) {
                c.push_str(&fila_obra(o, &lugares, hoy));
            }
            if obras.len() > 105 {
                write!(c, "<li><p class=\"sub\">Y {} más, en la lista de la provincia.</p></li>", miles((obras.len() - 105) as u64)).unwrap();
            }
            c.push_str("</ul></details>");
        }
        write!(c, "<a class=\"boton\" href=\"../../provincias/{}/obras/\">Ver todas las obras de la provincia de {}</a>{}</div>", ruta_de(&m.provincia), esc(&nombre_propio(&m.provincia)), fuente(&[F_OBRAS])).unwrap();
    }

    // Obras paralizadas ubicadas en su distrito, las ejecute quien las ejecute.
    let clave = crate::autoridades::clave;
    let aqui: Vec<&Paralizada> =
        hoy.paralizadas.de(r.depto.mef).iter().filter(|p| !m.distrito.is_empty() && clave(&p.distrito) == clave(&m.distrito) && clave(&p.provincia) == clave(&m.provincia)).collect();
    c.push_str(&bloque_paralizadas(&aqui, &format!("el distrito de {}", nombre_propio(&m.distrito)), &lugares_de(r), hoy));

    c.push_str(&bloque_control(hoy.control.municipal(r.depto.nombre, &m.provincia, &m.distrito, es_provincial(m)), "esta municipalidad", &lugares_de(r), hoy));

    // Contratos que firmó este año.
    let contratos = contratos_de(m, r);
    if !contratos.is_empty() {
        let total: f64 = contratos.iter().map(|k| k.monto).sum();
        let mut empresas: HashMap<&str, (&str, f64, usize)> = HashMap::new();
        for k in &contratos {
            let e = empresas.entry(k.proveedor_id.as_str()).or_insert((k.proveedor.as_str(), 0.0, 0));
            e.1 += k.monto;
            e.2 += 1;
        }
        let mut empresas: Vec<(&str, (&str, f64, usize))> = empresas.into_iter().collect();
        empresas.sort_by(|a, b| b.1 .1.total_cmp(&a.1 .1).then_with(|| a.0.cmp(b.0)));
        write!(
            c,
            "<div class=\"carta\" id=\"contratos\"><h2>A quién le contrató</h2><p class=\"sub\">En {ANIO} firmó {} por {} con {}. Datos al {}.</p>",
            plural(contratos.len(), "contrato", "contratos"),
            soles(total),
            plural(empresas.len(), "proveedor", "proveedores"),
            fecha_larga(hoy.contratos)
        )
        .unwrap();
        let k = compras(contratos.iter().copied());
        if k.contratos >= MIN_CONTRATOS {
            let mut etiquetas = String::new();
            let mut notas = String::new();
            if k.mayor.2 >= 0.5 * k.total {
                write!(etiquetas, "<span class=\"chip reg\">{}Un proveedor concentra</span>", icono("circle-dot")).unwrap();
                write!(notas, "<p class=\"sub\">Un solo proveedor recibió S/ {} de cada S/ 100 contratados. Puede ser una obra grande; vale la pena mirar cuál.</p>", pct(k.mayor.2, k.total)).unwrap();
            }
            if k.directa >= 0.2 * k.total {
                write!(etiquetas, "<span class=\"chip reg\">{}Mucho sin concurso</span>", icono("circle-dot")).unwrap();
                write!(notas, "<p class=\"sub\">S/ {} de cada S/ 100 se contrataron de forma directa, sin concurso. La ley lo permite en casos como emergencias.</p>", pct(k.directa, k.total)).unwrap();
            } else if k.directa > 0.0 {
                write!(notas, "<p class=\"sub\">Sin concurso (contratación directa): {}.</p>", soles(k.directa)).unwrap();
            }
            if !etiquetas.is_empty() {
                write!(c, "<div class=\"fila-chip\">{etiquetas}</div>").unwrap();
            }
            c.push_str(&notas);
        }
        c.push_str("<ul>");
        for (id, (empresa, monto, n)) in empresas.iter().take(5) {
            let ruc = id.trim_start_matches("PE-RUC-");
            let ficha = if es_ruc(ruc) { format!(" <a href=\"{PROVEEDOR}{ruc}\">Ficha oficial del proveedor</a>") } else { String::new() };
            write!(
                c,
                "<li><div class=\"t\"><b>{}</b><span class=\"n\">{}</span></div><p class=\"sub\">{}: S/ {} de cada S/ 100 que contrató.{ficha}</p>{}</li>",
                esc(&titulo(&reponer_enie(empresa))),
                soles(*monto),
                plural(*n, "contrato", "contratos"),
                pct(*monto, total),
                integrantes(id, consorcios)
            )
            .unwrap();
        }
        c.push_str("</ul><details class=\"mas\"><summary>Ver sus contratos más grandes</summary>");
        for k in contratos.iter().take(8) {
            write!(c, "<p class=\"sub\"><a href=\"{PROCESO}{}\">{}</a>, {}</p>", esc(&k.ocid), esc(&titulo(&reponer_enie(&k.proveedor))), soles(k.monto)).unwrap();
        }
        write!(c, "</details><a class=\"boton\" href=\"../../contratos/\">Ver los contratos de {region}</a>{}</div>", fuente(&[F_CONTRATOS])).unwrap();
        c.push_str(&bloque_inhabilitados(&inhabilitados(contratos.iter().copied(), consorcios, hoy), hoy));
        let nombres: HashSet<String> = contratos.iter().map(|k| crate::autoridades::clave(&k.comprador)).collect();
        let suyas: Vec<&Penalidad> = r.penalidades.iter().filter(|p| nombres.contains(&crate::autoridades::clave(&p.entidad))).collect();
        c.push_str(&bloque_penalidades(&suyas, "registró", hoy));
    }

    let c = con_indice(c, &[("comparada", "Frente a otras"), ("alcalde", "Quién gobierna"), ("en-que", "En qué se gasta"), ("origen", "De dónde viene"), ("tipo", "Sueldos u obras"), ("obras", "Obras"), ("paralizadas", "Paralizadas"), ("control", "Contraloría"), ("contratos", "Contratos"), ("sancionados", "Inhabilitados"), ("penalidades", "Penalidades")]);
    armar(
        Pagina {
            titulo: &format!("{nombre}: presupuesto, alcalde y obras {ANIO}"),
            descripcion: &format!(
                "La {nombre} ({region}) gastó {} de {} en {ANIO}. Mira quién es su alcalde, en qué gasta, cómo van sus obras y a quién le contrata.",
                soles(m.total.gastado),
                soles(m.total.presupuesto)
            ),
            raiz: "../../../",
            tabs: Some((Tab::Municipios, "../../")),
            cuerpo: &c,
            guion: "",
        },
        hoy,
    )
}

fn pagina_municipalidades(r: &Region, hoy: &Hoy) -> String {
    let (nombre, munis) = (r.depto.nombre, &r.gasto.municipalidades);
    let mut c = format!("<h1>Municipalidades de {nombre}</h1>");
    write!(
        c,
        "<p>Son {}. Juntas tienen {} para {ANIO} y gastaron {}.</p>\
<div class=\"busca\"><label for=\"q\">Busca tu distrito o provincia</label><input id=\"q\" type=\"search\" autocomplete=\"off\" placeholder=\"Escribe un nombre\"></div>\
<p class=\"sub\" id=\"c\" aria-live=\"polite\"></p>",
        munis.len(),
        soles(r.gasto.municipal.presupuesto),
        soles(r.gasto.municipal.gastado)
    )
    .unwrap();
    if es_lima(r) {
        c.push_str("<div class=\"carta\"><h2>Lima Metropolitana y Lima Provincias</h2><ul>");
        for (grupo, texto) in [(true, "Lima Metropolitana"), (false, "Lima Provincias")] {
            let (n, m) = suma_municipal(munis, grupo);
            c.push_str(&fila(&format!("{texto}: {n} municipalidades"), &m, "", None));
        }
        write!(c, "</ul><p class=\"sub\">Las de Lima Metropolitana son las de la provincia de Lima.</p>{}</div>", fuente(&[F_GASTO])).unwrap();
    }
    c.push_str("<div class=\"carta\"><ul>");
    let rutas = rutas_munis(munis);
    for m in munis {
        c.push_str(&fila_municipalidad(m, r.depto.mef, hoy, &rutas[m.ejecutora.as_str()], true));
    }
    if !hoy.autoridades.fecha.is_empty() {
        write!(c, "</ul><p class=\"sub\">Alcaldes según el archivo del JNE del {}. Donde no aparece el alcalde, ese archivo no trae a quien ocupa hoy el cargo.</p><ul hidden>", fecha_larga(&hoy.autoridades.fecha)).unwrap();
    }
    write!(c, "</ul>{}</div>", fuente(&[F_GASTO, F_POBLACION, F_JNE])).unwrap();
    armar(
        Pagina {
            titulo: &format!("Municipalidades de {nombre}: presupuesto, gasto y alcaldes {ANIO}"),
            descripcion: &format!("Cuánto presupuesto tiene, cuánto ha gastado y quién es el alcalde de cada municipalidad de {nombre} en {ANIO}. Busca tu distrito."),
            raiz: "../../",
            tabs: Some((Tab::Municipios, "../")),
            cuerpo: &c,
            guion: FILTRO,
        },
        hoy,
    )
}

fn pagina_obras(r: &Region, provincias: &[Provincia], por_provincia: &[Vec<&Obra>], por_obra: &HashMap<&str, Vec<&Contrato>>, hoy: &Hoy) -> String {
    let (nombre, obras) = (r.depto.nombre, &r.obras.lista);
    let n = MAX_OBRAS.min(obras.len());
    let lugares = lugares_de(r);
    let total = miles(obras.len() as u64);
    let mut c = format!("<h1>Obras de {nombre}</h1>");
    write!(
        c,
        "<p>{nombre} tiene {total} obras con presupuesto en {ANIO}. Aquí puedes buscar entre todas; abajo están las {n} de mayor costo y cada provincia tiene su lista completa.</p>\
<div class=\"busca\"><label for=\"q\">Busca por nombre, distrito, entidad o código</label><input id=\"q\" type=\"search\" autocomplete=\"off\" placeholder=\"Por ejemplo: hospital\"></div>\
<p class=\"sub\" id=\"c\" aria-live=\"polite\"></p><div class=\"carta\" hidden><ul id=\"res\"></ul></div>"
    )
    .unwrap();
    let todas: Vec<&Obra> = obras.iter().collect();
    c.push_str(&alertas_obras(&todas, &format!("De sus {total} obras con presupuesto."), hoy));
    // Lista de provincias con cuántas obras tiene cada una.
    let mut filas: Vec<(usize, String)> = Vec::new();
    for (p, suyas) in provincias.iter().zip(por_provincia) {
        if suyas.is_empty() {
            continue;
        }
        let costo: f64 = suyas.iter().map(|o| o.costo).sum();
        filas.push((
            suyas.len(),
            format!(
                "<li><a class=\"todo\" href=\"../provincias/{}/obras/\"><div class=\"t\"><b>{}</b><span class=\"n\">{}</span></div><p class=\"sub\">Cuestan {} en total</p></a></li>",
                p.ruta,
                esc(&p.nombre),
                plural(suyas.len(), "obra", "obras"),
                soles(costo)
            ),
        ));
    }
    if filas.len() > 1 {
        filas.sort_by(|a, b| b.0.cmp(&a.0));
        write!(
            c,
            "<div class=\"carta\" id=\"provincias\"><h2>Obras por provincia</h2><p class=\"sub\">Toca una provincia para ver todas sus obras.</p><ul>{}</ul>{}</div>",
            filas.into_iter().map(|f| f.1).collect::<String>(),
            fuente(&[F_OBRAS])
        )
        .unwrap();
    }
    let paralizadas: Vec<&Paralizada> = hoy.paralizadas.de(r.depto.mef).iter().collect();
    c.push_str(&bloque_paralizadas(&paralizadas, nombre, &lugares, hoy));
    c.push_str("<div class=\"carta\" id=\"top\"><h2>Las obras más grandes</h2><ul>");
    for o in obras.iter().take(n) {
        c.push_str(&tarjeta_obra(o, &lugares, por_obra, hoy, false));
    }
    write!(c, "</ul>{}</div>", fuente(&[F_OBRAS])).unwrap();
    // Las que no dicen en qué provincia están no entran en ninguna lista de provincia.
    let ubicadas: HashSet<&str> = por_provincia.iter().flatten().map(|o| o.codigo.as_str()).collect();
    let sueltas: Vec<&Obra> = obras.iter().filter(|o| !ubicadas.contains(o.codigo.as_str())).collect();
    if !sueltas.is_empty() {
        write!(
            c,
            "<div class=\"carta\" id=\"sin-provincia\"><h2>Sin provincia registrada</h2><p class=\"sub\">{} no dice en qué provincia está, o dice una que no aparece en el presupuesto de las municipalidades.</p><ul>",
            if sueltas.len() == 1 { "Esta obra".to_string() } else { format!("Estas {} obras: el registro", sueltas.len()) }
        )
        .unwrap();
        for o in &sueltas {
            c.push_str(&fila_obra(o, &lugares, hoy));
        }
        write!(c, "</ul>{}</div>", fuente(&[F_OBRAS])).unwrap();
    }
    write!(c, "<p class=\"sub\">En total, el Estado registra {} inversiones activas en {nombre}, incluidas las que este año no tienen presupuesto.</p>", miles(r.obras.registradas as u64)).unwrap();
    armar(
        Pagina {
            titulo: &format!("Obras públicas de {nombre} {ANIO}: costo, pagos y avance"),
            descripcion: &format!("Las {total} obras públicas con presupuesto en {nombre}: cuánto cuestan, cuánto se ha pagado y cuánto han avanzado. Busca la de tu distrito."),
            raiz: "../../",
            tabs: Some((Tab::Obras, "../")),
            cuerpo: &c,
            guion: &format!("const TX={};{OBRAS_JS}", textos_obras_js()),
        },
        hoy,
    )
}

/// Textos que usa el buscador de obras de la región (static/obras.js).
fn textos_obras_js() -> String {
    let t = [
        ("cargando", "Cargando las obras…"),
        ("error", "No se pudieron cargar las obras. Revisa tu conexión y vuelve a intentar."),
        ("una", "1 obra coincide."),
        ("varias", "# obras coinciden."),
        ("muestra", "Se muestran las primeras 100: escribe más para afinar."),
        ("nada", "Nada coincide con esa búsqueda. Prueba con otra palabra."),
        ("cuesta", "Cuesta"),
        ("pagado", "Pagado"),
        ("avance", "Avance de obra"),
        ("ficha", "Ficha oficial"),
        ("ver", "Ver en su provincia"),
        ("numeros", "es-PE"),
    ];
    format!("{{{}}}", t.iter().map(|(k, v)| format!("{k}:\"{}\"", v.replace('"', "\\\""))).collect::<Vec<_>>().join(","))
}

/// Cuántas tarjetas completas lleva la lista de obras de una provincia; el resto va en filas cortas.
const TARJETAS_PROVINCIA: usize = 20;

/// Todas las obras con presupuesto de una provincia.
fn pagina_obras_provincia(p: &Provincia, r: &Region, obras: &[&Obra], por_obra: &HashMap<&str, Vec<&Contrato>>, hoy: &Hoy) -> String {
    let (region, nombre) = (r.depto.nombre, esc(&p.nombre));
    let lugares = lugares_de(r);
    let total = miles(obras.len() as u64);
    let mut c = format!(
        "<p class=\"sub\" style=\"margin-top:1rem\"><a href=\"../../../\">{region}</a> · <a href=\"../\">Provincia de {nombre}</a></p><h1 style=\"margin-top:.3rem\">Obras de la provincia de {nombre}</h1>\
<p>{} con presupuesto en {ANIO}, de la de mayor costo a la de menor. Incluye las que hacen el Gobierno Regional, los ministerios y las municipalidades.</p>\
<div class=\"busca\"><label for=\"q\">Busca por nombre, distrito, entidad o código</label><input id=\"q\" type=\"search\" autocomplete=\"off\" placeholder=\"Por ejemplo: colegio\"></div>\
<p class=\"sub\" id=\"c\" aria-live=\"polite\"></p>",
        if obras.len() == 1 { "Tiene 1 obra".to_string() } else { format!("Tiene {total} obras") }
    );
    c.push_str(&alertas_obras(obras, &format!("De sus {total} obras con presupuesto."), hoy));
    let clave = crate::autoridades::clave;
    let paralizadas: Vec<&Paralizada> = hoy.paralizadas.de(r.depto.mef).iter().filter(|o| clave(&o.provincia) == clave(&p.nombre)).collect();
    c.push_str(&bloque_paralizadas(&paralizadas, &format!("la provincia de {}", p.nombre), &lugares, hoy));
    let n = TARJETAS_PROVINCIA.min(obras.len());
    c.push_str("<div class=\"carta\"><h2>Las obras más grandes</h2><ul>");
    for o in &obras[..n] {
        c.push_str(&tarjeta_obra(o, &lugares, por_obra, hoy, true));
    }
    c.push_str("</ul>");
    if obras.len() > n {
        write!(c, "</div><div class=\"carta\" id=\"demas\"><h2>Las otras {}</h2><ul>", miles((obras.len() - n) as u64)).unwrap();
        for o in &obras[n..] {
            c.push_str(&fila_obra(o, &lugares, hoy));
        }
        c.push_str("</ul>");
    }
    write!(c, "{}</div>", fuente(&[F_OBRAS])).unwrap();
    armar(
        Pagina {
            titulo: &format!("Obras públicas de la provincia de {}, {region} {ANIO}", p.nombre),
            descripcion: &format!("Las {total} obras públicas con presupuesto en la provincia de {} ({region}): cuánto cuestan, cuánto se ha pagado y cuánto han avanzado.", p.nombre),
            raiz: "../../../../",
            tabs: Some((Tab::Obras, "../../../")),
            cuerpo: &c,
            guion: &format!("{FILTRO}for(const b of document.querySelectorAll('.fil'))b.onclick=()=>{{q.value=b.dataset.f;q.oninput();q.scrollIntoView()}}"),
        },
        hoy,
    )
}

/// Obras que abarcan varios departamentos: no son de ninguna región.
fn pagina_varias(varias: &Obras, por_obra: &HashMap<&str, Vec<&Contrato>>, hoy: &Hoy) -> String {
    let lugares = palabras_de_lugar(["PERU"].into_iter());
    let mut c = format!(
        "<h1>Obras en varias regiones</h1><p>Estas {} obras no están en una sola región: el Estado las registra como de varios departamentos. Suelen ser carreteras, redes o programas nacionales.</p><div class=\"carta\"><ul>",
        varias.lista.len()
    );
    for o in &varias.lista {
        c.push_str(&tarjeta_obra(o, &lugares, por_obra, hoy, false));
    }
    write!(c, "</ul>{}</div>", fuente(&[F_OBRAS])).unwrap();
    armar(
        Pagina {
            titulo: &format!("Obras públicas en varias regiones del Perú {ANIO}"),
            descripcion: "Las obras públicas que abarcan varios departamentos: cuánto cuestan, cuánto se ha pagado y cuánto han avanzado.",
            raiz: "../",
            tabs: None,
            cuerpo: &c,
            guion: "",
        },
        hoy,
    )
}

/// Último dato de una serie "2019:29.6,2024:32.2r": (año, valor, es referencial).
fn ultimo(serie: &str) -> Option<(u32, f64, bool)> {
    punto(serie.rsplit(',').next()?)
}

fn punto(p: &str) -> Option<(u32, f64, bool)> {
    let (anio, v) = p.split_once(':')?;
    Some((anio.parse().ok()?, v.trim_end_matches('r').parse().ok()?, v.ends_with('r')))
}

/// El dato de unos cinco años antes del último (el más cercano que exista, mínimo tres años atrás).
/// Se salta 2020: el año de la cuarentena no sirve como punto de comparación.
fn antes(serie: &str, anio: u32) -> Option<(u32, f64, bool)> {
    let puntos: Vec<_> = serie.split(',').filter_map(punto).filter(|p| p.0 + 3 <= anio && p.0 != 2020).collect();
    puntos.into_iter().min_by_key(|p| (p.0 as i64 - (anio as i64 - 5)).abs())
}

/// Resultados que mide el INEI en la región, junto a la plata del rubro relacionado.
fn resultados(r: &Region) -> String {
    let codigo = r.depto.codigo;
    // En Lima el INEI mide por separado Lima Metropolitana y el resto del departamento.
    let ambitos: Vec<(String, &str)> = if es_lima(r) {
        vec![("15M".into(), "Lima Metropolitana"), ("15R".into(), "Lima Provincias")]
    } else {
        vec![(codigo.to_string(), "")]
    };
    let habitantes = habitantes(&format!("{codigo}0000")).unwrap_or(0);
    let serie = |id: &str, ambito: &str| {
        let inicio = format!("{id}|{ambito}|");
        INDICADORES.lines().find_map(|l| l.strip_prefix(inicio.as_str()))
    };
    let mut filas = String::new();
    for cab in INDICADORES.lines().filter_map(|l| l.strip_prefix('#')) {
        let campos: Vec<&str> = cab.split('|').collect();
        let [id, titulo_ind, mejor, funcion_mef, cuadro, _pagina] = campos[..] else { continue };
        let Some((_, pais, _)) = serie(id, "00").and_then(ultimo) else { continue };
        let (ic, rubro) = funcion(funcion_mef);
        let (titulo_ind, detalle) = titulo_ind.split_once(';').unwrap_or((titulo_ind, ""));
        let mut cuerpo = String::new();
        for (ambito, etiqueta) in &ambitos {
            let Some(s) = serie(id, ambito) else { continue };
            let Some((anio, v, referencial)) = ultimo(s) else { continue };
            // Mejor o peor que el país, según si en este indicador conviene más o menos.
            let ventaja = if mejor == "+" { v - pais } else { pais - v };
            let (clase, ic_chip, texto) = if ventaja > 1.0 {
                ("bien", "trending-up", "Mejor que el Perú")
            } else if ventaja < -1.0 {
                ("lento", "trending-down", "Peor que el Perú")
            } else {
                ("reg", "minus", "Como el Perú")
            };
            if !etiqueta.is_empty() {
                write!(cuerpo, "<p class=\"sub\" style=\"margin-top:.5rem\">{etiqueta}</p>").unwrap();
            }
            write!(
                cuerpo,
                "<div class=\"t\"><span class=\"n dato\">{v:.1}%</span><span class=\"chip {clase}\">{}{texto}</span></div>{}",
                icono(ic_chip),
                barra(v.round() as u32)
            )
            .unwrap();
            let mut nota = format!("{}Dato de {anio}. En todo el Perú: {pais:.1}%.", if detalle.is_empty() { String::new() } else { format!("{detalle}. ") });
            if let Some((a0, v0, _)) = antes(s, anio) {
                let cambio = if mejor == "+" { v - v0 } else { v0 - v };
                let como = if cambio > 1.0 { "mejoró" } else if cambio < -1.0 { "empeoró" } else { "casi no cambió" };
                write!(nota, " En {a0} era {v0:.1}%: {como}.").unwrap();
            }
            if referencial {
                nota.push_str(" El INEI advierte que este dato es poco preciso.");
            }
            write!(cuerpo, "<p class=\"sub\">{nota}</p>").unwrap();
        }
        if cuerpo.is_empty() {
            continue;
        }
        // La plata del rubro relacionado, por persona.
        let plata = r.gasto.funciones.iter().find(|(f, _)| f == funcion_mef).map(|(_, m)| m.presupuesto).unwrap_or(0.0);
        // En Lima ese presupuesto incluye el de los ministerios para todo el país: no se muestra.
        if plata > 0.0 && habitantes > 0 && !es_lima(r) {
            write!(
                cuerpo,
                "<p class=\"sub\">Presupuesto {ANIO} para {}: {} por persona.</p>",
                rubro.to_lowercase(),
                soles_exactos(plata / habitantes as f64)
            )
            .unwrap();
        }
        write!(filas, "<li><div class=\"t\"><b>{}{}</b></div>{cuerpo}<p class=\"sub\"><a href=\"{cuadro}\">{}</a></p></li>", icono(ic), esc(titulo_ind), if cuadro.ends_with(".pdf") { "Informe oficial del INEI (PDF, cuadro III.1)" } else { "Cuadro oficial del INEI (Excel)" }).unwrap();
    }
    if filas.is_empty() {
        return String::new();
    }
    format!(
        "<div class=\"carta\" id=\"resultados\"><h2>¿Y qué resultados se ven?</h2>\
<p class=\"sub\">Lo que el INEI mide en la gente de {}. Los datos salen de encuestas y llegan con uno o dos años de retraso; la plata de este año no explica el resultado de ayer, pero ayuda a hacer preguntas.</p><ul>{filas}</ul>{}</div>",
        r.depto.nombre,
        fuente(&[("INEI, índice temático de estadísticas", "https://www.inei.gob.pe/estadisticas/indice-tematico/"), ("INEI, cifras de pobreza 2025", "https://www.gob.pe/institucion/inei/informes-publicaciones/8087825-cifras-de-pobreza-2025"), F_GASTO, F_POBLACION])
    )
}

const F_CONTROL: (&str, &str) = ("Contraloría, buscador de informes de control", crate::control::BUSCADOR);

/// "ORIENTACIÓN DE OFICIO" -> cómo se le explica a quien no conoce los términos de la Contraloría.
fn modalidad_control(m: &str) -> String {
    match sin_tildes(m).to_uppercase().as_str() {
        "ORIENTACION DE OFICIO" => "Aviso de un riesgo (orientación de oficio)".into(),
        "ACCION OFICIO POSTERIOR" => "Revisión de un hecho ya ocurrido (acción de oficio)".into(),
        "VISITA DE CONTROL" => "Visita de control".into(),
        "CONTROL CONCURRENTE" => "Control mientras se ejecuta (concurrente)".into(),
        "AUDITORIA FINANCIERA" => "Auditoría de sus cuentas".into(),
        "AUDITORIA CUMPLIMIENTO" => "Auditoría de cumplimiento".into(),
        "SERVICIO DE CONTROL ESPECIFICO A HECHOS CON PRESUNTA IRREGULARIDAD" => "Control específico por presunta irregularidad".into(),
        _ => mayuscula(&minusculas(m)),
    }
}

fn mayuscula(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|p| p.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// "PA" -> "penal y administrativa".
fn tipos_responsabilidad(r: &str) -> String {
    let t: Vec<&str> = [('P', "penal"), ('C', "civil"), ('A', "administrativa")].iter().filter(|(l, _)| r.contains(*l)).map(|(_, n)| *n).collect();
    match t.len() {
        0 => String::new(),
        1 => t[0].to_string(),
        n => format!("{} y {}", t[..n - 1].join(", "), t[n - 1]),
    }
}

/// Informes que la Contraloría publicó este año sobre una entidad.
fn bloque_control(informes: &[crate::control::Informe], de_quien: &str, lugares: &HashSet<String>, hoy: &Hoy) -> String {
    if informes.is_empty() {
        return String::new();
    }
    let con: Vec<&crate::control::Informe> = informes.iter().filter(|i| !i.responsabilidad.is_empty()).collect();
    let mut h = format!(
        "<div class=\"carta\" id=\"control\"><h2>Lo que revisó la Contraloría</h2><p class=\"sub\">En {ANIO} publicó {} sobre {de_quien}. Datos al {}.</p>",
        plural(informes.len(), "informe", "informes"),
        fecha_larga(&hoy.control.corte)
    );
    if con.is_empty() {
        h.push_str("<p>En ninguno señaló presunta responsabilidad de funcionarios. La mayoría de informes son avisos de riesgos para que la entidad corrija a tiempo.</p>");
    } else {
        let funcionarios: u32 = con.iter().map(|i| i.funcionarios).sum();
        let penales = con.iter().filter(|i| i.responsabilidad.contains('P')).count();
        write!(
            h,
            "<p><span class=\"chip lento\">{}{}</span></p><p>En {} la Contraloría señaló presunta responsabilidad de {}{}. «Presunta» quiere decir que falta investigar o sancionar: no es una condena.</p>",
            icono("circle-dot"),
            if con.len() == 1 { "1 informe con presunta responsabilidad".to_string() } else { format!("{} informes con presunta responsabilidad", con.len()) },
            if con.len() == 1 { "ese informe".to_string() } else { "esos informes".to_string() },
            plural(funcionarios as usize, "funcionario", "funcionarios"),
            match penales {
                0 => String::new(),
                1 if con.len() == 1 => ", de tipo penal (posible delito)".to_string(),
                1 => "; en 1 de ellos, de tipo penal (posible delito)".to_string(),
                n => format!("; en {n} de ellos, de tipo penal (posible delito)"),
            }
        )
        .unwrap();
    }
    // Primero los que señalan responsabilidad; dentro de cada grupo, del más reciente al más antiguo.
    let mut orden: Vec<&crate::control::Informe> = con.clone();
    orden.extend(informes.iter().filter(|i| i.responsabilidad.is_empty()));
    const MAXIMO: usize = 20;
    let n = orden.len().min(MAXIMO);
    h.push_str("<ul>");
    for (k, i) in orden.iter().take(n).enumerate() {
        h.push_str(pliegue(k, n));
        let resp = if i.responsabilidad.is_empty() {
            String::new()
        } else {
            format!(" Presunta responsabilidad {} de {}.", tipos_responsabilidad(&i.responsabilidad), plural(i.funcionarios as usize, "funcionario", "funcionarios"))
        };
        write!(
            h,
            "<li><b>{}</b><p class=\"sub\">{}. Publicado el {}.{resp} <a href=\"{}\">Resumen oficial (PDF)</a></p></li>",
            esc(&mayuscula(&nombre_breve(&oracion(i.titulo.trim_matches(|c: char| "\"'“”«» ".contains(c)), lugares), 140))),
            esc(&modalidad_control(&i.modalidad)),
            fecha_larga(&i.publicado),
            esc(&i.resumen())
        )
        .unwrap();
    }
    h.push_str(&cierre(n));
    if orden.len() > n {
        write!(h, "<p class=\"sub\">Se muestran {n} de {}. Los demás están en el buscador de la Contraloría.</p>", orden.len()).unwrap();
    }
    write!(h, "{}</div>", fuente(&[F_CONTROL])).unwrap();
    h
}

/// Una municipalidad vista para compararla con las demás del país.
struct Par {
    provincial: bool,
    /// Parte del presupuesto que ya gastó, de 0 a 1.
    razon: f64,
    habitantes: u64,
    por_persona: f64,
}

/// Lo que la municipalidad tiene y gastó de canon, sobrecanon, regalías y aduanas.
fn canon_de(m: &Municipalidad) -> Monto {
    m.fuentes.iter().find(|(k, _)| k.starts_with("CANON")).map(|(_, v)| *v).unwrap_or_default()
}

fn es_provincial(m: &Municipalidad) -> bool {
    m.nombre.contains("PROVINCIAL") || m.nombre.contains("METROPOLITANA")
}

/// Habitantes a los que atiende: la provincial, toda su provincia; la distrital, su distrito.
fn poblacion_de(m: &Municipalidad) -> Option<u64> {
    let ubigeo = if es_provincial(m) { format!("{}00", m.ubigeo.get(..4)?) } else { m.ubigeo.clone() };
    habitantes(&ubigeo).filter(|h| *h > 0)
}

impl Par {
    fn de(m: &Municipalidad) -> Option<Par> {
        let h = poblacion_de(m)?;
        (m.total.presupuesto > 0.0).then(|| Par { provincial: es_provincial(m), razon: m.total.gastado / m.total.presupuesto, habitantes: h, por_persona: m.total.presupuesto / h as f64 })
    }
}

/// Redondea a dos cifras: 1,974 -> 2,000; 243,679 -> 240,000.
fn redondo(n: f64) -> u64 {
    if n < 100.0 {
        return n.round() as u64;
    }
    let paso = 10f64.powi(n.log10().floor() as i32 - 1);
    ((n / paso).round() * paso) as u64
}

fn mediana(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

/// Cómo va la municipalidad frente a las de su provincia y a las de su tamaño en todo el país.
fn bloque_comparada(m: &Municipalidad, r: &Region, hoy: &Hoy) -> String {
    let razon = |x: &Municipalidad| if x.total.presupuesto > 0.0 { x.total.gastado / x.total.presupuesto } else { 0.0 };
    let mia = razon(m);
    let mut filas = String::new();
    // En su provincia: todas las municipalidades de la provincia, de la que más gastó a la que menos.
    let mut vecinas: Vec<&Municipalidad> = r.gasto.municipalidades.iter().filter(|x| x.provincia == m.provincia).collect();
    if vecinas.len() >= 3 {
        vecinas.sort_by(|a, b| razon(b).total_cmp(&razon(a)));
        let puesto = vecinas.iter().position(|x| x.ejecutora == m.ejecutora).unwrap_or(0) + 1;
        let rutas = rutas_munis(&r.gasto.municipalidades);
        let enlace = |x: &Municipalidad| format!("<a href=\"../{}/\">{}</a> (S/ {})", rutas[x.ejecutora.as_str()], esc(&municipalidad(&x.nombre)), pct(x.total.gastado, x.total.presupuesto));
        write!(
            filas,
            "<li><div class=\"t\"><b>En su provincia</b><span class=\"n\">{puesto} de {}</span></div><p class=\"sub\">Puesto entre las municipalidades de la provincia de {}; la 1 es la que más gastó de cada S/ 100. La que más: {}. La que menos: {}.</p></li>",
            vecinas.len(),
            esc(&nombre_propio(&m.provincia)),
            enlace(vecinas[0]),
            enlace(vecinas[vecinas.len() - 1])
        )
        .unwrap();
    }
    // Entre las de su tamaño: mismo tipo y entre la mitad y el doble de habitantes.
    if let Some(yo) = Par::de(m) {
        let (min, max) = (redondo(yo.habitantes as f64 / 2.0), redondo(yo.habitantes as f64 * 2.0));
        let grupo: Vec<&Par> = hoy.pares.iter().filter(|p| p.provincial == yo.provincial && (min..=max).contains(&p.habitantes)).collect();
        if grupo.len() >= 10 {
            let puesto = grupo.iter().filter(|p| p.razon > mia).count() + 1;
            let medio = mediana(grupo.iter().map(|p| p.razon).collect());
            write!(
                filas,
                "<li><div class=\"t\"><b>Entre municipios parecidos</b><span class=\"n\">{puesto} de {}</span></div><p class=\"sub\">Puesto entre las {} municipalidades {} del Perú que atienden a entre {} y {} habitantes. La del medio gastó S/ {} de cada S/ 100; esta, S/ {}.</p></li>",
                grupo.len(),
                grupo.len(),
                if yo.provincial { "provinciales" } else { "distritales" },
                miles(min),
                miles(max),
                (medio * 100.0).round() as u32,
                pct(m.total.gastado, m.total.presupuesto)
            )
            .unwrap();
            let medio = mediana(grupo.iter().map(|p| p.por_persona).collect());
            let veces = yo.por_persona / medio;
            let nota = if veces >= 2.0 {
                {
                    let canon = canon_de(m);
                    let por_que = if canon.presupuesto >= 0.2 * m.total.presupuesto {
                        format!("Aquí pesa el canon: S/ {} de cada S/ 100 de su presupuesto vienen de allí", pct(canon.presupuesto, m.total.presupuesto))
                    } else {
                        "Un presupuesto alto por persona puede venir de transferencias o de una obra grande".to_string()
                    };
                    format!("esta tiene {} veces eso. {por_que}", if veces >= 10.0 { format!("{veces:.0}") } else { format!("{veces:.1}").trim_end_matches(".0").to_string() })
                }
            } else if veces >= 1.2 {
                "esta tiene más".to_string()
            } else if veces > 0.83 {
                "esta tiene algo parecido".to_string()
            } else {
                "esta tiene menos".to_string()
            };
            write!(
                filas,
                "<li><div class=\"t\"><b>Presupuesto por persona</b><span class=\"n\">{}</span></div><p class=\"sub\">En ese mismo grupo, la del medio tiene {} por persona; {nota}.</p></li>",
                soles_exactos(yo.por_persona),
                soles_exactos(medio)
            )
            .unwrap();
        }
    }
    if filas.is_empty() {
        return String::new();
    }
    format!("<div class=\"carta\" id=\"comparada\"><h2>¿Cómo va frente a otras?</h2><ul>{filas}</ul>{}</div>", fuente(&[F_GASTO, F_POBLACION]))
}

/// Pone en `<!--idx-->` una fila de accesos a las secciones que la página sí tiene.
fn con_indice(cuerpo: String, secciones: &[(&str, &str)]) -> String {
    let mut h = String::from("<nav class=\"idx\" aria-label=\"En esta página\">");
    for (id, texto) in secciones {
        if cuerpo.contains(&format!("id=\"{id}\"")) {
            write!(h, "<a href=\"#{id}\">{texto}</a>").unwrap();
        }
    }
    h.push_str("</nav>");
    cuerpo.replace("<!--idx-->", &h)
}

fn es_lima(r: &Region) -> bool {
    r.depto.codigo == "15"
}

/// En el departamento de Lima, la provincia de Lima (ubigeo 1501) es Lima Metropolitana.
fn es_metropolitana(m: &Municipalidad) -> bool {
    m.ubigeo.starts_with("1501")
}

/// Cuántas municipalidades y cuánta plata suman las de Lima Metropolitana (`true`) o las de provincias.
fn suma_municipal(munis: &[Municipalidad], metropolitana: bool) -> (usize, Monto) {
    munis.iter().filter(|m| es_metropolitana(m) == metropolitana).fold((0, Monto::default()), |(n, mut a), m| {
        a.presupuesto += m.total.presupuesto;
        a.gastado += m.total.gastado;
        (n + 1, a)
    })
}

/// "GOBIERNO REGIONAL DEL DEPARTAMENTO DE AREQUIPA" -> "Gobierno Regional de Arequipa".
fn nombre_pliego(pliego: &str) -> String {
    if pliego.starts_with("MUNICIPALIDAD METROPOLITANA") {
        return format!("{} (funciones regionales)", titulo(pliego));
    }
    titulo(&pliego.replace(" DEL DEPARTAMENTO DE ", " DE ").replace(" DE LA PROVINCIA CONSTITUCIONAL DEL ", " DEL "))
}

/// Suma de contratos de una empresa o de una entidad.
struct Grupo<'a> {
    id: &'a str,
    nombre: &'a str,
    monto: f64,
    contratos: usize,
    /// Con cuántas contrapartes distintas (entidades para una empresa, empresas para una entidad).
    contrapartes: usize,
}

/// Agrupa contratos por la clave que devuelve `de` (id, nombre), de mayor a menor monto.
fn agrupar<'a>(lista: &'a [Contrato], de: fn(&'a Contrato) -> (&'a str, &'a str)) -> Vec<Grupo<'a>> {
    let mut mapa: HashMap<&str, (Grupo, HashSet<&str>)> = HashMap::new();
    for c in lista {
        let (id, nombre) = de(c);
        if id.is_empty() {
            continue;
        }
        let otra = if id == c.proveedor_id { c.comprador_id.as_str() } else { c.proveedor_id.as_str() };
        let (g, vistas) = mapa.entry(id).or_insert_with(|| (Grupo { id, nombre, monto: 0.0, contratos: 0, contrapartes: 0 }, HashSet::new()));
        g.monto += c.monto;
        g.contratos += 1;
        vistas.insert(otra);
    }
    let mut v: Vec<Grupo> = mapa
        .into_values()
        .map(|(mut g, vistas)| {
            g.contrapartes = vistas.len();
            g
        })
        .collect();
    v.sort_by(|a, b| b.monto.total_cmp(&a.monto).then_with(|| a.id.cmp(b.id)));
    v
}

fn plural(n: usize, uno: &str, varios: &str) -> String {
    format!("{} {}", miles(n as u64), if n == 1 { uno } else { varios })
}

fn es_ruc(s: &str) -> bool {
    s.len() == 11 && s.chars().all(|c| c.is_ascii_digit())
}

/// "Lo integran: A, B y C", con enlace a la ficha oficial de cada empresa; vacío si no es un consorcio conocido.
fn integrantes(proveedor_id: &str, consorcios: &Consorcios) -> String {
    let Some(miembros) = consorcios.get(proveedor_id.trim_start_matches("PE-RUC-")) else { return String::new() };
    let nombres: Vec<String> = miembros
        .iter()
        .map(|m| {
            let nombre = esc(&titulo(&reponer_enie(&m.nombre)));
            if es_ruc(&m.ruc) {
                format!("<a href=\"{PROVEEDOR}{}\">{nombre}</a>", m.ruc)
            } else {
                nombre
            }
        })
        .collect();
    format!(
        "<details class=\"mas\"><summary>Consorcio de {}: ver quiénes son</summary><p class=\"sub\">{}.</p></details>",
        plural(nombres.len(), "empresa", "empresas"),
        nombres.join("; ")
    )
}

fn fila_empresa(e: &Grupo, consorcios: &Consorcios) -> String {
    // Los consorcios no tienen RUC propio: solo se enlaza la ficha cuando hay un RUC de 11 dígitos.
    let ruc = e.id.trim_start_matches("PE-RUC-");
    let ficha = if es_ruc(ruc) { format!(" <a href=\"{PROVEEDOR}{ruc}\">Ficha oficial del proveedor</a>") } else { String::new() };
    format!(
        "<li><div class=\"t\"><b>{}</b><span class=\"n\">{}</span></div><p class=\"sub\">{} con {}.{ficha}</p>{}</li>",
        esc(&titulo(&reponer_enie(e.nombre))),
        soles(e.monto),
        plural(e.contratos, "contrato", "contratos"),
        plural(e.contrapartes, "entidad", "entidades"),
        integrantes(e.id, consorcios),
    )
}

/// Las listas largas muestran cinco filas y pliegan el resto.
const VISIBLES: usize = 5;

/// Lo que va antes de la fila `i` de una lista de `total` filas.
fn pliegue(i: usize, total: usize) -> &'static str {
    if i == VISIBLES && total > VISIBLES {
        "</ul><details class=\"mas\"><summary>Ver más</summary><ul>"
    } else {
        ""
    }
}

fn cierre(total: usize) -> &'static str {
    if total > VISIBLES {
        "</ul></details>"
    } else {
        "</ul>"
    }
}

fn pagina_contratos(r: &Region, consorcios: &Consorcios, hoy: &Hoy) -> String {
    let (nombre, lista) = (r.depto.nombre, &r.contratos.lista);
    let total: f64 = lista.iter().map(|c| c.monto).sum();
    let mut c = format!("<h1>Contratos de {nombre}</h1>");
    write!(
        c,
        "<p>Las entidades públicas con sede en {nombre} firmaron {} en {ANIO} por {}. Datos al {}.</p>\
<p class=\"sub\">Son los contratos registrados en el sistema de contrataciones del Estado (SEACE) de procesos convocados desde {}. Las compras menores no pasan por ese sistema, y no se cuentan los ministerios con sede en Lima aunque compren para {nombre}.</p><!--idx-->",
        plural(lista.len(), "contrato", "contratos"),
        soles(total),
        fecha_larga(hoy.contratos),
        anio() - 1,
    )
    .unwrap();

    // Cómo se eligió al proveedor.
    let mut metodos: HashMap<&str, Monto> = HashMap::new();
    for k in lista {
        metodos.entry(k.metodo.as_str()).or_default().presupuesto += k.monto;
    }
    let mut metodos: Vec<(String, Monto)> = metodos
        .into_iter()
        .map(|(m, v)| (if m == "Contratación Directa" { "Contratación directa (sin concurso)".to_string() } else { m.to_string() }, v))
        .collect();
    metodos.sort_by(|a, b| b.1.presupuesto.total_cmp(&a.1.presupuesto));
    if !metodos.is_empty() {
        write!(
            c,
            "<div class=\"carta\" id=\"como\"><h2>¿Cómo se eligió al proveedor?</h2><p class=\"sub\">De cada S/ 100 contratados, cuánto se adjudicó por cada vía.</p>{}{}</div>",
            partes_de(&metodos, total, 5, |m| ("file-text", m.to_string())),
            fuente(&[F_CONTRATOS, F_CONSORCIOS])
        )
        .unwrap();
    }

    let empresas = agrupar(lista, |k| (k.proveedor_id.as_str(), k.proveedor.as_str()));
    if !empresas.is_empty() {
        c.push_str("<div class=\"carta\" id=\"empresas\"><h2>Las empresas que más contrataron</h2><ul>");
        for (i, e) in empresas.iter().take(10).enumerate() {
            c.push_str(pliegue(i, empresas.len()));
            c.push_str(&fila_empresa(e, consorcios));
        }
        write!(c, "{}{}</div>", cierre(empresas.len()), fuente(&[F_CONTRATOS, F_CONSORCIOS])).unwrap();
    }

    // Empresas que aparecen en varios consorcios ganadores: (nombre, contratos, monto de esos contratos).
    let mut detras: HashMap<&str, (&str, usize, f64)> = HashMap::new();
    for k in lista {
        for m in consorcios.get(k.proveedor_id.trim_start_matches("PE-RUC-")).into_iter().flatten() {
            let e = detras.entry(m.ruc.as_str()).or_insert((m.nombre.as_str(), 0, 0.0));
            e.1 += 1;
            e.2 += k.monto;
        }
    }
    let mut detras: Vec<(&str, (&str, usize, f64))> = detras.into_iter().filter(|(_, v)| v.1 >= 2).collect();
    detras.sort_by(|a, b| b.1 .2.total_cmp(&a.1 .2).then_with(|| a.0.cmp(b.0)));

    if !detras.is_empty() {
        c.push_str(
            "<div class=\"carta\" id=\"consorcios\"><h2>Empresas que están en varios consorcios</h2>\
<p class=\"sub\">El monto es el total de los contratos de los consorcios donde participa, no la parte que le toca a cada empresa.</p><ul>",
        );
        for (i, (ruc, (nombre, n, monto))) in detras.iter().take(10).enumerate() {
            c.push_str(pliegue(i, detras.len()));
            let ficha = if es_ruc(ruc) { format!(" <a href=\"{PROVEEDOR}{ruc}\">Ficha oficial del proveedor</a>") } else { String::new() };
            write!(
                c,
                "<li><div class=\"t\"><b>{}</b><span class=\"n\">{}</span></div><p class=\"sub\">Participa en {} contratos de consorcios.{ficha}</p></li>",
                esc(&titulo(&reponer_enie(nombre))),
                soles(*monto),
                n,
            )
            .unwrap();
        }
        write!(c, "{}{}</div>", cierre(detras.len()), fuente(&[F_CONTRATOS, F_CONSORCIOS])).unwrap();
    }

    let entidades = agrupar(lista, |k| (k.comprador_id.as_str(), k.comprador.as_str()));
    // Dos señales por entidad: cuánto contrató sin concurso y cuánto se lleva su mayor proveedor.
    let resumenes: Vec<(&Grupo, Compras)> = entidades
        .iter()
        .filter(|e| e.contratos >= MIN_CONTRATOS && e.monto >= 1_000_000.0)
        .map(|e| (e, compras(lista.iter().filter(|k| k.comprador_id == e.id))))
        .collect();
    let mut directas: Vec<&(&Grupo, Compras)> = resumenes.iter().filter(|(_, k)| k.directa >= 0.2 * k.total).collect();
    directas.sort_by(|a, b| (b.1.directa / b.1.total).total_cmp(&(a.1.directa / a.1.total)));
    if !directas.is_empty() {
        c.push_str(
            "<div class=\"carta\" id=\"directa\"><h2>Más compras sin concurso</h2>\
<p class=\"sub\">Entidades con mayor parte de lo contratado este año por contratación directa. La ley la permite en casos como emergencias o proveedor único; cuando pesa mucho, vale la pena preguntar por qué. Solo entidades con al menos 5 contratos y S/ 1 millón.</p><ul>",
        );
        for (i, (e, k)) in directas.iter().take(10).enumerate() {
            c.push_str(pliegue(i, directas.len()));
            let p = pct(k.directa, k.total);
            write!(
                c,
                "<li><div class=\"t\"><b>{}</b></div>{}<p><b>S/ {p}</b> de cada S/ 100, sin concurso</p><p class=\"sub\">{} de {}. <a href=\"{ENTIDAD}{}\">Ficha oficial de la entidad</a></p></li>",
                esc(&titulo(e.nombre)),
                barra(p),
                soles(k.directa),
                soles(k.total),
                esc(e.id),
            )
            .unwrap();
        }
        write!(c, "{}{}</div>", cierre(directas.len()), fuente(&[F_CONTRATOS])).unwrap();
    }
    let mut concentradas: Vec<&(&Grupo, Compras)> = resumenes.iter().filter(|(_, k)| k.mayor.2 >= 0.5 * k.total).collect();
    concentradas.sort_by(|a, b| b.1.mayor.2.total_cmp(&a.1.mayor.2));
    if !concentradas.is_empty() {
        c.push_str(
            "<div class=\"carta\" id=\"concentrado\"><h2>Un proveedor concentra</h2>\
<p class=\"sub\">Entidades donde un solo proveedor recibió la mitad o más de lo contratado este año. Puede ser una obra grande que pesa mucho; por eso es una pregunta, no una acusación. Solo entidades con al menos 5 contratos y S/ 1 millón.</p><ul>",
        );
        for (i, (e, k)) in concentradas.iter().take(10).enumerate() {
            c.push_str(pliegue(i, concentradas.len()));
            let p = pct(k.mayor.2, k.total);
            write!(
                c,
                "<li><div class=\"t\"><b>{}</b></div>{}<p><b>S/ {p}</b> de cada S/ 100, a un solo proveedor</p><p class=\"sub\">{}: {} de {}.</p>{}</li>",
                esc(&titulo(e.nombre)),
                barra(p),
                esc(&titulo(&reponer_enie(k.mayor.1))),
                soles(k.mayor.2),
                soles(k.total),
                integrantes(k.mayor.0, consorcios),
            )
            .unwrap();
        }
        write!(c, "{}{}</div>", cierre(concentradas.len()), fuente(&[F_CONTRATOS, F_CONSORCIOS])).unwrap();
    }
    let sancionados = inhabilitados(lista.iter(), consorcios, hoy);
    if std::env::var("PLATA_DEPURAR").is_ok() {
        for i in &sancionados {
            println!("inhabilitado: {nombre} | {} {} | durante {} antes {} | {}..{}", i.ruc, i.nombre, i.durante.len(), i.antes.len(), i.sancion.desde, i.sancion.hasta);
        }
    }
    c.push_str(&bloque_inhabilitados(&sancionados, hoy));
    let penalidades: Vec<&Penalidad> = r.penalidades.iter().collect();
    c.push_str(&bloque_penalidades(&penalidades, &format!("las entidades con sede en {nombre} registraron"), hoy));
    if !entidades.is_empty() {
        c.push_str("<div class=\"carta\" id=\"entidades\"><h2>Las entidades que más contrataron</h2><ul>");
        for (i, e) in entidades.iter().take(10).enumerate() {
            c.push_str(pliegue(i, entidades.len()));
            write!(
                c,
                "<li><div class=\"t\"><b>{}</b><span class=\"n\">{}</span></div><p class=\"sub\">{} con {}. <a href=\"{ENTIDAD}{}\">Ficha oficial de la entidad</a></p></li>",
                esc(&titulo(e.nombre)),
                soles(e.monto),
                plural(e.contratos, "contrato", "contratos"),
                plural(e.contrapartes, "proveedor", "proveedores"),
                esc(e.id),
            )
            .unwrap();
        }
        write!(c, "{}{}</div>", cierre(entidades.len()), fuente(&[F_CONTRATOS, F_CONSORCIOS])).unwrap();
    }

    let n = MAX_CONTRATOS.min(lista.len());
    if n > 0 {
        let lugares = lugares_de(r);
        write!(
            c,
            "<h2 id=\"lista\" style=\"margin-top:2rem\">Los {n} contratos más grandes</h2>\
<label for=\"q\">Busca por empresa, entidad o descripción</label><input id=\"q\" type=\"search\" autocomplete=\"off\" placeholder=\"Por ejemplo: municipalidad\">\
<p class=\"sub\" id=\"c\" aria-live=\"polite\"></p><div class=\"carta\"><ul>"
        )
        .unwrap();
        for k in lista.iter().take(n) {
            let q = sin_tildes(&format!("{} {} {}", k.proveedor, k.comprador, k.descripcion));
            write!(
                c,
                "<li data-q=\"{}\"><div class=\"t\"><b>{}</b><span class=\"n\">{}</span></div>\
{}<p class=\"sub\">Contrató: {}</p><p style=\"margin-top:.4rem\">{}</p>\
<p class=\"sub\" style=\"margin-top:.4rem\">Firmado el {}. {}. <a href=\"{PROCESO}{}\">Ver el proceso oficial</a></p></li>",
                esc(&q),
                esc(&titulo(&reponer_enie(&k.proveedor))),
                soles(k.monto),
                integrantes(&k.proveedor_id, consorcios),
                esc(&titulo(&k.comprador)),
                // El OECE publica algunas comillas como «¿»: se quitan si no abren una pregunta.
                esc(&oracion(&if k.descripcion.contains('?') { k.descripcion.clone() } else { k.descripcion.replace('¿', "") }, &lugares)),
                fecha_larga(&k.firma),
                esc(&k.metodo),
                esc(&k.ocid),
            )
            .unwrap();
        }
        write!(c, "</ul>{}</div>", fuente(&[F_CONTRATOS, F_CONSORCIOS])).unwrap();
    }
    if r.contratos.otras_monedas > 0 {
        write!(c, "<p class=\"sub\">No se suman {} en dólares u otra moneda.</p>", plural(r.contratos.otras_monedas, "contrato", "contratos")).unwrap();
    }

    let c = con_indice(c, &[("como", "Cómo se eligió"), ("empresas", "Empresas"), ("consorcios", "En varios consorcios"), ("directa", "Sin concurso"), ("concentrado", "Un solo proveedor"), ("sancionados", "Inhabilitados"), ("penalidades", "Penalidades"), ("entidades", "Entidades"), ("lista", "Los contratos")]);
    armar(
        Pagina {
            titulo: &format!("Contratos del Estado en {nombre} {ANIO}: empresas y montos"),
            descripcion: &format!("Qué empresas contratan con las entidades públicas de {nombre}, por cuánto y cómo fueron elegidas."),
            raiz: "../../",
            tabs: Some((Tab::Contratos, "../")),
            cuerpo: &c,
            guion: FILTRO,
        },
        hoy,
    )
}
