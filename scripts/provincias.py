#!/usr/bin/env python3
"""Genera static/provincias.txt y static/distritos.txt: el contorno de las provincias
de cada departamento y el de los distritos de cada provincia.

Fuente: peru_provincial_simple.geojson y peru_distrital_simple.geojson del repositorio
https://github.com/juaneladio/peru-geojson (Mozilla Public License 2.0).

Uso: python3 scripts/provincias.py peru_provincial_simple.geojson peru_distrital_simple.geojson

Ese archivo es anterior a 2014 y no trae la provincia de Putumayo (Loreto), que
se separó de Maynas. scripts/putumayo.geojson corrige las dos: sale de unir los
distritos de peru_distrital_simple.geojson (mismo repositorio) con mapshaper:

    mapshaper peru_distrital_simple.geojson -filter 'IDPROV=="1601"' \
      -each 'FIRST_IDPR=(IDDIST=="160109"||IDDIST=="160114")?"1608":"1601", NOMBPROV=FIRST_IDPR=="1608"?"PUTUMAYO":"MAYNAS"' \
      -dissolve FIRST_IDPR copy-fields=NOMBPROV -o scripts/putumayo.geojson precision=0.0001

(Putumayo y Teniente Manuel Clavero eran distritos de Maynas; de ellos salieron
los cuatro distritos de la provincia nueva.)

Formato de salida, un bloque por departamento:
    #04 300 262            (código, ancho y alto del dibujo)
    0401|AREQUIPA|x|y|área|M…Z  (código de provincia, nombre, punto para la etiqueta, área del dibujo, trazo)
"""
import json, math, sys
from collections import defaultdict

ANCHO, ALTO_MAX = 300, 340

def anillos(geom):
    polis = geom["coordinates"] if geom["type"] == "MultiPolygon" else [geom["coordinates"]]
    return [p[0] for p in polis]  # solo el borde exterior de cada parte

def area_y_centro(a):
    s = cx = cy = 0.0
    for (x0, y0), (x1, y1) in zip(a, a[1:] + a[:1]):
        k = x0 * y1 - x1 * y0
        s += k; cx += (x0 + x1) * k; cy += (y0 + y1) * k
    return (abs(s) / 2, (cx / (3 * s), cy / (3 * s))) if s else (0, a[0])

def dentro(pt, a):
    x, y = pt; c = False
    for (x0, y0), (x1, y1) in zip(a, a[1:] + a[:1]):
        if (y0 > y) != (y1 > y) and x < (x1 - x0) * (y - y0) / (y1 - y0) + x0:
            c = not c
    return c

def escribir(grupos, destino):
    """grupos: código del bloque -> código de la forma -> {nombre, anillos}."""
    salida = []
    for bloque in sorted(grupos):
        formas = grupos[bloque]
        pts = [pt for v in formas.values() for a in v["anillos"] for pt in a]
        lat_media = math.radians(sum(p[1] for p in pts) / len(pts))
        k = math.cos(lat_media)  # un grado de longitud mide menos lejos del ecuador
        x0, x1 = min(p[0] for p in pts) * k, max(p[0] for p in pts) * k
        y0, y1 = min(p[1] for p in pts), max(p[1] for p in pts)
        esc = min(ANCHO / (x1 - x0), ALTO_MAX / (y1 - y0))
        proy = lambda p: ((p[0] * k - x0) * esc, (y1 - p[1]) * esc)
        salida.append(f"#{bloque} {round((x1 - x0) * esc)} {round((y1 - y0) * esc)}")
        for cod in sorted(formas):
            trazo, mayor = "", (0, (0, 0))
            for a in formas[cod]["anillos"]:
                xy, ultimo = [], None
                for p in map(proy, a):
                    q = (round(p[0], 1), round(p[1], 1))
                    if q != ultimo:
                        xy.append(q); ultimo = q
                if len(xy) < 3:
                    continue
                area, centro = area_y_centro(xy)
                # En una forma alargada o curva el centro cae fuera: sin etiqueta (área 0).
                mayor = max(mayor, (area if dentro(centro, xy) else 0, centro))
                trazo += "M" + "L".join(f"{x:g},{y:g}" for x, y in xy) + "Z"
            cx, cy = mayor[1]
            salida.append(f"{cod}|{formas[cod]['nombre']}|{cx:.1f}|{cy:.1f}|{mayor[0]:.0f}|{trazo}")
    open(destino, "w", encoding="utf-8").write("\n".join(salida) + "\n")
    print(destino, len(salida), "líneas")

def main(provincial, distrital):
    import os
    nuevo = lambda: defaultdict(lambda: defaultdict(lambda: {"nombre": "", "anillos": []}))
    arreglo = json.load(open(os.path.join(os.path.dirname(__file__), "putumayo.geojson"), encoding="utf-8"))["features"]
    rehechas = {f["properties"]["FIRST_IDPR"] for f in arreglo}
    originales = [f for f in json.load(open(provincial, encoding="utf-8"))["features"] if f["properties"]["FIRST_IDPR"] not in rehechas]
    deptos = nuevo()
    for f in originales + arreglo:
        p = f["properties"]
        d = deptos[p["FIRST_IDPR"][:2]][p["FIRST_IDPR"]]
        d["nombre"] = p["NOMBPROV"]
        d["anillos"] += anillos(f["geometry"])
    escribir(deptos, "static/provincias.txt")
    # Distritos de cada provincia, con los códigos que tenían cuando se hizo el archivo.
    provincias = nuevo()
    for f in json.load(open(distrital, encoding="utf-8"))["features"]:
        p = f["properties"]
        if not f["geometry"]:
            continue  # hay registros sin dibujo
        d = provincias[p["IDPROV"]][p["IDDIST"]]
        d["nombre"] = p["NOMBDIST"]
        d["anillos"] += anillos(f["geometry"])
    escribir(provincias, "static/distritos.txt")

if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
