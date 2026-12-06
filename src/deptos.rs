//! Los 25 departamentos tal como los codifica el MEF (código de ubigeo).

pub struct Depto {
    /// Código de dos dígitos que usa el MEF en DEPARTAMENTO_META.
    pub codigo: &'static str,
    /// Nombre en mayúsculas y sin tildes, como aparece en los datos de inversiones.
    pub mef: &'static str,
    /// Nombre para mostrar.
    pub nombre: &'static str,
    /// Carpeta y dirección web.
    pub slug: &'static str,
}

const fn d(codigo: &'static str, mef: &'static str, nombre: &'static str, slug: &'static str) -> Depto {
    Depto { codigo, mef, nombre, slug }
}

pub const DEPTOS: [Depto; 25] = [
    d("01", "AMAZONAS", "Amazonas", "amazonas"),
    d("02", "ANCASH", "Áncash", "ancash"),
    d("03", "APURIMAC", "Apurímac", "apurimac"),
    d("04", "AREQUIPA", "Arequipa", "arequipa"),
    d("05", "AYACUCHO", "Ayacucho", "ayacucho"),
    d("06", "CAJAMARCA", "Cajamarca", "cajamarca"),
    d("07", "CALLAO", "Callao", "callao"),
    d("08", "CUSCO", "Cusco", "cusco"),
    d("09", "HUANCAVELICA", "Huancavelica", "huancavelica"),
    d("10", "HUANUCO", "Huánuco", "huanuco"),
    d("11", "ICA", "Ica", "ica"),
    d("12", "JUNIN", "Junín", "junin"),
    d("13", "LA LIBERTAD", "La Libertad", "la-libertad"),
    d("14", "LAMBAYEQUE", "Lambayeque", "lambayeque"),
    d("15", "LIMA", "Lima", "lima"),
    d("16", "LORETO", "Loreto", "loreto"),
    d("17", "MADRE DE DIOS", "Madre de Dios", "madre-de-dios"),
    d("18", "MOQUEGUA", "Moquegua", "moquegua"),
    d("19", "PASCO", "Pasco", "pasco"),
    d("20", "PIURA", "Piura", "piura"),
    d("21", "PUNO", "Puno", "puno"),
    d("22", "SAN MARTIN", "San Martín", "san-martin"),
    d("23", "TACNA", "Tacna", "tacna"),
    d("24", "TUMBES", "Tumbes", "tumbes"),
    d("25", "UCAYALI", "Ucayali", "ucayali"),
];
