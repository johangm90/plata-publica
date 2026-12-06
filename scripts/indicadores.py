#!/usr/bin/env python3
"""Arma static/indicadores.txt con series del INEI por departamento.

Las series salen del «Índice temático» del INEI (https://www.inei.gob.pe/estadisticas/indice-tematico/),
que se actualiza una vez al año. Uso (requiere openpyxl):

    python3 scripts/indicadores.py carpeta_temporal > static/indicadores.txt
"""
import re, sys, unicodedata, urllib.request, os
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


def main(tmp):
    os.makedirs(tmp, exist_ok=True)
    for ident, archivo, nombre, mejor, funcion, pagina in SERIES:
        ruta = os.path.join(tmp, archivo)
        if not os.path.exists(ruta):
            pedido = urllib.request.Request(BASE + archivo, headers={"User-Agent": "Mozilla/5.0 plata-publica"})
            open(ruta, "wb").write(urllib.request.urlopen(pedido, timeout=60).read())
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
