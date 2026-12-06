#!/bin/sh
# Sube la copia local de los contratos del OECE para que la actualización
# diaria en GitHub la use. Ejecutar después de `plata bajar`, desde una
# conexión que el portal del OECE acepte.
set -e
cd "$(dirname "$0")/.."
gh release view datos-oece >/dev/null 2>&1 || gh release create datos-oece --title "Datos del OECE" --notes "Copia de los archivos mensuales de Contrataciones Abiertas del OECE (https://contratacionesabiertas.oece.gob.pe/descargas), usada por la actualización diaria."
gh release upload datos-oece data/raw/nacional/contratos/*.zip data/raw/nacional/contratos/fecha.txt --clobber
