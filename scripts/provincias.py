#!/usr/bin/env python3
"""Genera static/provincias.txt: el contorno de las provincias de cada departamento.

Fuente: peru_provincial_simple.geojson del repositorio
https://github.com/juaneladio/peru-geojson (Mozilla Public License 2.0).

Uso: python3 scripts/provincias.py ruta/al/peru_provincial_simple.geojson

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

def main(ruta):
    deptos = defaultdict(lambda: defaultdict(lambda: {"nombre": "", "anillos": []}))
    for f in json.load(open(ruta, encoding="utf-8"))["features"]:
        p = f["properties"]
        cod = p["FIRST_IDPR"]
        d = deptos[cod[:2]][cod]
        d["nombre"] = p["NOMBPROV"]
        d["anillos"] += anillos(f["geometry"])
    salida = []
    for dep in sorted(deptos):
        provs = deptos[dep]
        pts = [pt for v in provs.values() for a in v["anillos"] for pt in a]
        lat_media = math.radians(sum(p[1] for p in pts) / len(pts))
        k = math.cos(lat_media)  # un grado de longitud mide menos lejos del ecuador
        x0, x1 = min(p[0] for p in pts) * k, max(p[0] for p in pts) * k
        y0, y1 = min(p[1] for p in pts), max(p[1] for p in pts)
        esc = min(ANCHO / (x1 - x0), ALTO_MAX / (y1 - y0))
        proy = lambda p: ((p[0] * k - x0) * esc, (y1 - p[1]) * esc)
        salida.append(f"#{dep} {round((x1 - x0) * esc)} {round((y1 - y0) * esc)}")
        for cod in sorted(provs):
            trazo, mayor = "", (0, (0, 0))
            for a in provs[cod]["anillos"]:
                xy, ultimo = [], None
                for p in map(proy, a):
                    q = (round(p[0], 1), round(p[1], 1))
                    if q != ultimo:
                        xy.append(q); ultimo = q
                if len(xy) < 3:
                    continue
                mayor = max(mayor, area_y_centro(xy))
                trazo += "M" + "L".join(f"{x:g},{y:g}" for x, y in xy) + "Z"
            cx, cy = mayor[1]
            salida.append(f"{cod}|{provs[cod]['nombre']}|{cx:.1f}|{cy:.1f}|{mayor[0]:.0f}|{trazo}")
    open("static/provincias.txt", "w", encoding="utf-8").write("\n".join(salida) + "\n")
    print(len(salida), "líneas")

if __name__ == "__main__":
    main(sys.argv[1])
