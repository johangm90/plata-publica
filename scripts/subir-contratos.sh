#!/bin/sh
# Sube la copia local de los contratos del OECE y de los informes de control de
# la Contraloría para que la actualización diaria en GitHub las use: ninguno de
# los dos portales responde a los servidores de GitHub. Ejecutar después de
# `plata bajar` (o de `plata control`), desde una conexión en el Perú.
set -e
cd "$(dirname "$0")/.."
gh release view datos-oece >/dev/null 2>&1 || gh release create datos-oece --title "Datos del OECE" --notes "Copia de los archivos mensuales de Contrataciones Abiertas del OECE (https://contratacionesabiertas.oece.gob.pe/descargas), usada por la actualización diaria."
gh release upload datos-oece data/raw/nacional/contratos/*.zip data/raw/nacional/contratos/fecha.txt --clobber
# Informes de control: van junto a los resúmenes anuales, que la actualización diaria ya descarga.
if ls data/raw/nacional/control-*.txt >/dev/null 2>&1; then
  gh release upload datos-resumen data/raw/nacional/control-*.txt --clobber
fi
