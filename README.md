# Plata Pública (nombre provisional)

El presupuesto público del Perú, explicado para leerlo en el celular: cuánto
tiene cada región, cuánto ha gastado, quién lo gasta y cómo van las obras.

Un programa en Rust baja los datos abiertos del MEF, los resume y genera un
sitio estático. No hay servidor ni base de datos: `dist/` se sube a cualquier
hosting de archivos.

## Uso

```sh
cargo build --release
./target/release/plata bajar     # ~1.2 GB a data/raw/nacional; tarda unos 7 min
./target/release/plata generar   # crea dist/ con las 25 regiones en ~30 s (por lengua)
python3 -m http.server 8000 --directory dist   # para verlo en local
```

`cargo test` corre las pruebas de formato de montos, nombres y fechas.

## Lenguas

El sitio está escrito en español, pero todos sus textos se pueden traducir. En el
código cada texto visible va envuelto en `t("…")`, o en `tf!("… {nombre} …", nombre = valor)`
cuando lleva datos; el mismo texto en español es la clave de su traducción. Las
constantes que se traducen al mostrarse usan `tx("…")`.

Para traducir a una lengua (hoy: `qu` quechua sureño y `ay` aimara):

```sh
./target/release/plata textos qu   # pone al día textos/qu.txt
```

`textos/qu.txt` trae cada texto en español (`es:`) seguido de su traducción
(`tr:`, vacía hasta que alguien la escribe). Lo que va entre llaves es un dato y
se deja igual; las marcas como `<b>` también. Volver a correr el comando
conserva lo traducido, añade los textos nuevos y quita los que ya no existen.

`plata generar` publica una lengua cuando tiene traducido al menos el 95 % de
sus textos: la genera en su carpeta (`dist/qu/`, con las mismas rutas que el
español), con su propio `sitemap.xml`, enlaces `hreflang` entre lenguas y un
selector de lengua al pie de cada página. Mientras ninguna llegue al 95 %, el
sitio sale solo en español, igual que antes. Las traducciones tienen que
escribirlas o revisarlas hablantes de la lengua: no se publica una traducción
automática sin revisar.

Lo que no se traduce: los nombres que vienen en los datos oficiales (obras,
entidades, empresas, títulos de informes de la Contraloría, modalidades de
contratación).

## De dónde salen los datos

Portal de datos abiertos del MEF (https://datosabiertos.mef.gob.pe), que se
actualiza a diario:

- **Gasto**: «Presupuesto y Ejecución de Gasto», archivo diario del año
  (`AAAA-Gasto-Diario.zip`). Se lee desde el zip, sin descomprimir, y se agrupa
  por `DEPARTAMENTO_META` (dónde se gasta, no dónde está la entidad). El
  presupuesto (PIM) viene en las filas de mes 0 y el gasto (devengado) en los
  meses 1 a 12.
- **Obras**: «Detalle de inversiones» de Invierte.pe, agrupado por
  `DEPARTAMENTO`. Se muestran todas las activas con presupuesto o gasto este año
  (unas 45 mil): cada provincia tiene su página con todas sus obras
  (`<región>/provincias/<provincia>/obras/`), ubicadas por el `UBIGEO` y, si no
  lo traen, por el nombre de la provincia. La página de obras de la región
  muestra las 150 de mayor costo y busca entre todas con `obras/todas.txt`, que
  se baja solo al escribir (`static/obras.js`). Las de varios departamentos
  (`-MUL.DEP-`) están en `varias-regiones/`.
  «Plata pagada» es el devengado de años anteriores más el de este año,
  dividido entre el costo actualizado.

- **Población**: INEI, «Población total proyectada al 30 de junio de cada año,
  según departamento, provincia y distrito, 2018-2026». La columna 2026 está
  en `static/poblacion.txt` (ubigeo|habitantes) y se usa para las cifras por
  persona.

Cada bloque del sitio termina con un enlace a su fuente oficial, y cada obra
enlaza a su ficha en el MEF. Es una regla del proyecto: todo dato nuevo debe
llevar su enlace.

- **Contratos**: Contrataciones Abiertas del OECE
  (https://contratacionesabiertas.oece.gob.pe), un zip por mes de
  convocatoria en `data/raw/nacional/contratos/`. Se muestran los contratos en
  soles firmados en el año, agrupados por el departamento donde tiene su sede
  la entidad compradora. El «identificador de proyecto» del contrato es el
  código único de la obra, y con él se enlazan contratos y obras.

- **Consorcios**: «Proveedores y Consorcios» del portal CONOSCE del OECE, un
  Excel por año con los integrantes de cada consorcio adjudicado. El código
  del consorcio coincide con el identificador del proveedor en los contratos.

- **Autoridades**: JNE, «Autoridades vigentes a nivel nacional»
  (https://www.datosabiertos.gob.pe/dataset/autoridades-vigentes-nivel-nacional-jurado-nacional-de-elecciones).
  `plata bajar` busca cada noche el archivo más reciente en esa página. Como el
  JNE usa los códigos del RENIEC y el MEF los del INEI, las municipalidades se
  cruzan por nombre. Solo se muestra a quien el archivo da como vigente en la
  fecha de los datos: cuando el JNE publique a las autoridades del periodo
  siguiente, aparecen solas.
- **Obras paralizadas**: Contraloría, informe trimestral de obras paralizadas
  (https://www.gob.pe/institucion/contraloria/colecciones/18230-obras-paralizadas-documentos),
  anexo 1 en Excel. `plata bajar` busca cada noche el informe más reciente. Se
  cruza con las obras del MEF por el código único de inversión (CUI) y con cada
  distrito por nombre.
- **Proveedores inhabilitados**: OECE (CONOSCE), listado semanal de sancionados
  con inhabilitación por el Tribunal de Contrataciones
  (`reportes/sancionados/sancionados.csv`). Se cruza por RUC con los contratos
  del año, incluidos los integrantes de consorcios.
- **Penalidades a contratistas**: OECE (CONOSCE), `reportes/penalidades/penalidades.csv`.
  No trae región: cada penalidad se ubica por la sede de la entidad que la
  aplicó, buscando su nombre entre los compradores de los contratos.
- **Cambio de año y comparación con el año pasado**: no hay que tocar nada el
  1 de enero. `plata bajar` usa el año en curso en Lima si el MEF ya publicó su
  archivo de gasto, y si no, sigue con el anterior. `plata generar` guarda
  `resumen-AAAA.txt` (presupuesto y gasto por mes del país, cada región y cada
  municipalidad); la publicación automática lo conserva en la release
  `datos-resumen`. Hasta marzo se vuelve a bajar el archivo del año anterior
  para que su resumen quede con las cifras finales.
- **Mapas de provincias y distritos**: `static/provincias.txt` y
  `static/distritos.txt`, generados con `scripts/provincias.py` a partir de
  `peru_provincial_simple.geojson` y `peru_distrital_simple.geojson`
  (juaneladio/peru-geojson). Tocar una zona acerca el mapa y abre su página:
  país → región → provincia → municipalidad. Los contornos son anteriores a
  2014: Putumayo (Loreto) se rehízo uniendo distritos
  (`scripts/putumayo.geojson`), y los distritos creados después no tienen
  dibujo, aunque sí aparecen en la lista de su provincia.
- **Informes de control** de la Contraloría por municipalidad y gobierno regional
  (`src/control.rs`): salen del servicio que usa su buscador de informes. Se
  guarda `control-<año>.txt` y cada noche se piden solo los últimos días. El
  buscador también entrega nombres y DNI de funcionarios: no se guardan ni se
  publican, solo cuántos son. `plata control` actualiza solo esta fuente.
  El portal no responde a los servidores de GitHub: se actualiza a mano con
  `plata control` y `scripts/subir-contratos.sh`, igual que los contratos.
- **Buscador** en la portada: `buscar.txt` (regiones, provincias, municipalidades,
  las obras y empresas que aparecen en las listas) se descarga al tocar la caja;
  la lógica está en `static/buscar.js`.
- **Página por municipalidad**: junta su gasto (MEF), su alcalde (JNE), las obras
  que ejecuta (mismo código de ejecutora en gasto e inversiones) y los contratos
  que firmó (OECE). El OECE no usa los códigos del MEF, así que los contratos se
  cruzan por nombre con reglas estrictas; si el nombre es dudoso, no se muestran.
- **Resultados**: series por departamento del «Índice temático» del INEI
  (anemia, desnutrición crónica, agua, luz, internet y analfabetismo).
  `scripts/indicadores.py` las convierte en `static/indicadores.txt`; el INEI
  las actualiza una vez al año, así que el archivo se regenera a mano.
  La pobreza por departamento sale del cuadro III.1 del informe técnico anual
  «Perú: Evolución de la Pobreza Monetaria» (PDF, se lee con `pdftotext`); cada
  mayo hay que poner en el script la dirección del informe nuevo.

## Verificación contra la Consulta Amigable

El 6 de diciembre de 2026 se compararon el total nacional y las 25 regiones
(presupuesto y gasto) con la Consulta Amigable del MEF, vista «¿Dónde se
gasta?»: coinciden todas. Conviene repetir la comparación antes de cada
publicación importante.

## Lima

El departamento de Lima se muestra como una sola región, pero separa por dentro
Lima Metropolitana (provincia de Lima, ubigeo 1501) de Lima Provincias, y el
Gobierno Regional de Lima de la Municipalidad Metropolitana en sus funciones
regionales. Su puesto entre regiones, su color en el mapa y su monto por persona
se calculan sin los ministerios y entidades nacionales. La página avisa que allí se registra gran parte del gasto del
gobierno central.

## Publicación

El sitio se aloja en Cloudflare Pages (decisión del 6 de diciembre de 2026):

```sh
npx wrangler login                                        # una sola vez
npx wrangler pages deploy dist --project-name platapublica
```

### Actualización diaria

`.github/workflows/actualizar.yml` baja los datos, genera el sitio y lo publica
cada día a medianoche (hora de Lima). Necesita dos secretos en el repositorio:
`CLOUDFLARE_API_TOKEN` (permiso «Cloudflare Pages: Edit») y
`CLOUDFLARE_ACCOUNT_ID`.

El portal de contratos del OECE rechaza las descargas desde los servidores de
GitHub (verificado el 6 de diciembre de 2026), así que la actualización diaria
usa la última copia subida con `scripts/subir-contratos.sh`. Para refrescar los
contratos: `plata bajar` en una máquina propia y luego ese script. La página de
contratos muestra de qué día son sus datos.

## Piezas de terceros

- Íconos: [Lucide](https://lucide.dev) (licencia ISC), solo los que se usan,
  en `static/iconos.txt`. No se usan emojis.
- Tipografía de títulos: Bricolage Grotesque (licencia OFL), recortada a los
  caracteres del español en `static/letra.woff2`.
- Contorno de departamentos: `peru_departamental_simple.geojson` del
  repositorio juaneladio/peru-geojson, simplificado en `static/mapa.txt`.
  Licencia MPL-2.0: el archivo derivado se mantiene bajo esa misma licencia
  (ver `static/mapa.LICENCIA.txt`).

## Pendiente

- Quien traduzca y revise el quechua y el aimara. Comprobar que la letra de
  títulos (`static/letra.woff2`, recortada al español) tenga los caracteres de
  esas escrituras, como el apóstrofo de *ch'aki* o la diéresis del aimara.
- Cada lengua publicada suma unos 2,400 archivos; Cloudflare Pages admite
  20,000 por sitio en el plan gratuito.


- Los datos del MEF vienen en mayúsculas y a menudo sin tildes; los nombres se
  arreglan de forma aproximada (`src/texto.rs`).
- Ícono PNG para instalar la app en iPhone.

## Licencia

El código es MIT (ver `LICENSE`). Las piezas de terceros conservan su propia
licencia; los contornos de los mapas (`static/mapa.txt`, `static/provincias.txt` y `static/distritos.txt`) son MPL-2.0.
