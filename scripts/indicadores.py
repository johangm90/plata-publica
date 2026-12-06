#!/usr/bin/env python3
"""Arma static/indicadores.txt con series del INEI por departamento.

Las series salen del «Índice temático» del INEI (https://www.inei.gob.pe/estadisticas/indice-tematico/),
que se actualiza una vez al año. La pobreza por departamento no está en ese índice:
sale del cuadro III.1 del informe técnico anual de pobreza monetaria (PDF), y hay que
poner aquí la dirección del informe nuevo cada mayo. Uso (requiere openpyxl y pdftotext):

    python3 scripts/indicadores.py carpeta_temporal > static/indicadores.txt
"""
import re, subprocess, sys, unicodedata, urllib.request, os
import openpyxl

BASE = "https://www.inei.gob.pe/media/MenuRecursivo/indices_tematicos/"
# id, archivo, nombre llano y precisión (separados por ;), qué es mejor (+ más, - menos), función del MEF relacionada, página de la fuente
SERIES = [
    ("anemia", "c1_21_1.xlsx", "Niños con anemia;De 6 meses a 5 años", "-", "SALUD", "health"),
    ("desnutricion", "c11_3_1.xlsx", "Niños con desnutrición crónica;Menores de 5 años", "-", "SALUD", "health"),
    ("agua", "74_5.xlsx", "Acceso a agua segura;Personas con agua de una fuente mejorada", "+", "SANEAMIENTO", "medio-ambiente"),
    ("luz", "cuadro-9_5.xlsx", "Hogares con luz eléctrica;De red pública", "+", "ENERGIA", "poblacion-y-vivienda"),
    ("internet", "c7_1_2.xlsx", "Hogares con internet;", "+", "COMUNICACIONES", "tecnologias-de-la-informacion-y-telecomunicaciones"),
    ("analfabetismo", "cd1_93.xlsx", "No saben leer ni escribir;Personas de 15 años a más", "-", "EDUCACION", "education"),
]
# Informe técnico «Perú: Evolución de la Pobreza Monetaria 2016-2025» (INEI, mayo de 2026).
POBREZA_PDF = "https://cdn.www.gob.pe/uploads/document/file/9911234/8087825-informe-tecnico-de-pobreza-monetaria-2016-2025.pdf"
POBREZA_PAGINA = "https://www.gob.pe/institucion/inei/informes-publicaciones/8087825-cifras-de-pobreza-2025"
DEPTOS = "AMAZONAS ANCASH APURIMAC AREQUIPA AYACUCHO CAJAMARCA CALLAO CUSCO HUANCAVELICA HUANUCO ICA JUNIN LA_LIBERTAD LAMBAYEQUE LIMA LORETO MADRE_DE_DIOS MOQUEGUA PASCO PIURA PUNO SAN_MARTIN TACNA TUMBES UCAYALI".split()
CODIGO = {d.replace("_", " "): f"{i:02}" for i, d in enumerate(DEPTOS, 1)}


def ambito(celda):
    s = unicodedata.normalize("NFD", str(celda)).encode("ascii", "ignore").decode().upper()
    s = re.sub(r"\d+/", "", s)
    s = re.sub(r"\s+", " ", s).strip()
    if s in ("TOTAL", "NACIONAL"):
        return "00"
    if s.startswith("LIMA METROPOLITANA"):
        return "15M"
    if s.startswith("REGION LIMA") or s == "LIMA PROVINCIAS":
        return "15R"
    if "CALLAO" in s and "LIMA" not in s:
        return "07"
    return CODIGO.get(s)


def valor(celda):
    """(número, es_referencial) o None. El INEI pone entre paréntesis los valores poco precisos."""
    if celda is None:
        return None
    if isinstance(celda, (int, float)):
        return float(celda), False
    s = str(celda).strip()
    ref = s.startswith("(")
    s = s.strip("()* ").replace(",", ".")
    try:
        return float(s), ref
    except ValueError:
        return None


def bajar(url, ruta):
    if not os.path.exists(ruta):
        pedido = urllib.request.Request(url, headers={"User-Agent": "Mozilla/5.0 plata-publica"})
        open(ruta, "wb").write(urllib.request.urlopen(pedido, timeout=120).read())


def pobreza(tmp):
    """Cuadro III.1 del informe: incidencia de la pobreza por departamento, serie de diez años."""
    ruta = os.path.join(tmp, "pobreza.pdf")
    bajar(POBREZA_PDF, ruta)
    texto = subprocess.run(["pdftotext", "-layout", ruta, "-"], capture_output=True, text=True, check=True).stdout
    ini = texto.index("EVOLUCIÓN DE LA INCIDENCIA DE LA POBREZA, SEGÚN ÁMBITO GEOGRÁFICO Y DEPARTAMENTO")
    bloque = texto[ini : texto.index("CUADRO Nº III.2", ini)]
    anios = [int(a) for a in re.findall(r"\b(20\d\d)\b", bloque.split("Nacional")[0])]
    primero, ultimo = min(anios), max(anios)
    n = ultimo - primero + 1
    sin_espacios = {k.replace(" ", ""): v for k, v in CODIGO.items()}
    print(f"#pobreza|Personas en pobreza;No les alcanza para la canasta básica de consumo|-|PROTECCION SOCIAL|{POBREZA_PDF}|{POBREZA_PAGINA}")
    vistos = set()
    en_deptos = False
    for linea in bloque.splitlines():
        m = re.match(r"\s*([A-Za-zÁÉÍÓÚáéíóúñ][^\d]*?)\s+(\d+/\s+)?(\d+,\d.*)$", linea)
        if not m:
            en_deptos = en_deptos or linea.strip() == "Departamentos"
            continue
        # pdftotext parte algunas palabras («Ay acucho», «Prov . Const.»): se comparan sin espacios.
        nombre = unicodedata.normalize("NFD", m.group(1)).encode("ascii", "ignore").decode().upper().replace(" ", "")
        if nombre == "NACIONAL":
            a = "00"
        elif not en_deptos:
            continue
        elif nombre == "LIMAMETROPOLITANA":
            a = "15M"
        elif nombre == "LIMA":
            a = "15R"
        elif "CALLAO" in nombre:
            a = "07"
        else:
            a = sin_espacios.get(nombre)
        if not a or a in vistos:
            continue
        nums = [float(x.replace(",", ".")) for x in re.findall(r"\d+,\d", m.group(3))]
        if len(nums) < n + 3:
            continue
        cv = nums[n + 2]  # tras la estimación vienen el intervalo (dos cifras) y el coeficiente de variación
        vistos.add(a)
        serie = [f"{primero + i}:{v:.1f}" for i, v in enumerate(nums[:n])]
        if cv > 15:
            serie[-1] += "r"  # el INEI considera referencial la estimación con C.V. mayor a 15%
        print(f"pobreza|{a}|{','.join(serie)}")
    falta = [c for c in list(CODIGO.values()) + ["00", "15M", "15R"] if c not in vistos and c != "15"]
    if falta:
        print(f"aviso: pobreza sin datos para {falta}", file=sys.stderr)


def main(tmp):
    os.makedirs(tmp, exist_ok=True)
    pobreza(tmp)
    for ident, archivo, nombre, mejor, funcion, pagina in SERIES:
        ruta = os.path.join(tmp, archivo)
        bajar(BASE + archivo, ruta)
        hoja = openpyxl.load_workbook(ruta, data_only=True).worksheets[0]
        filas = list(hoja.iter_rows(values_only=True))
        cab = next(
            i
            for i, f in enumerate(filas)
            if f[0] and str(f[0]).strip().lower().startswith(("ámbito", "ambito")) and any(re.match(r"\s*20\d\d", str(c or "")) for c in f[1:])
        )
        anios = {}  # año -> columna (si un año se repite, vale la última: es la serie con el método vigente)
        for j, c in enumerate(filas[cab][1:], 1):
            m = re.match(r"\s*(20\d\d)", str(c or ""))
            if m:
                anios[int(m.group(1))] = j
        print(f"#{ident}|{nombre}|{mejor}|{funcion}|{BASE}{archivo}|https://www.inei.gob.pe/estadisticas/indice-tematico/{pagina}/")
        vistos, lineas = set(), {}
        for f in filas[cab + 1 :]:
            a = ambito(f[0]) if f[0] else None
            if not a or a in vistos:
                continue
            serie = []
            for anio, j in sorted(anios.items()):
                v = valor(f[j]) if j < len(f) else None
                if v:
                    serie.append(f"{anio}:{v[0]:.1f}{'r' if v[1] else ''}")
            if serie:
                vistos.add(a)
                lineas[a] = ",".join(serie)
        # «Lima» a secas es la Región Lima cuando el cuadro no la trae aparte; si trae
        # las dos partes, la fila del departamento completo sobra (suele estar incompleta).
        if "15" in lineas and "15M" in lineas:
            resto = lineas.pop("15")
            lineas.setdefault("15R", resto)
        for a, serie in lineas.items():
            print(f"{ident}|{a}|{serie}")
        falta = [c for c in list(CODIGO.values()) + ["00"] if c not in vistos and c != "15"]
        if falta:
            print(f"aviso: {ident} sin datos para {falta}", file=sys.stderr)


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "/tmp/inei")
