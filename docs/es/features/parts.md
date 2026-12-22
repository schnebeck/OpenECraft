# Gestión de artículos

La base de datos de artículos compartida por todos los proyectos (estilo EPLAN): datos
comerciales, técnicos y de montaje, plantillas de función, puntos de conexión, gráficos
2D / 3D y la importación de datos de fabricantes. Los artículos se comparten entre
instalaciones a través del [servidor de artículos](../parts-server.md).

## Base de datos de artículos

Una **base de datos de artículos** global compartida por todos los proyectos (árbol de
grupo principal de productos / grupo / subgrupo, filtro), con datos generales,
comerciales (precio, unidad de precio, embalaje, unidad de cantidad), técnicos y de
montaje (dimensiones, peso), accesorios y una **plantilla de función** por artículo
(p. ej. bobina A1/A2, contactos principales, 13/14 NA). La base de datos se guarda en una
**carpeta de artículos**: un archivo por artículo, con su imagen y su modelo 3D al lado
(la carpeta `parts/default/` de los datos de la aplicación en el escritorio, una carpeta
del sistema de archivos privado en el navegador). *Ajustes › Base de datos de artículos*
lista las carpetas de artículos: una está activa, otra (un checkout de git, un recurso
compartido) se puede añadir y activar. *Restablecer la base de datos de artículos…*
empieza una carpeta nueva y vacía y conserva la anterior. El primer arranque de una
versión con carpetas de artículos traslada allí la base que guardaba una versión anterior.
Una carpeta de artículos se abre desde su índice de búsqueda (`.cache/parts-index.json`,
reconstruido a partir de los archivos de artículos si falta): un archivo de artículo se
lee cuando el artículo se muestra, se edita o se usa, así que una base grande se abre
rápido.

- **Accesorios** que solo funcionan con otros artículos (contactos auxiliares y de
  señalización, bloques de contactos, pestaña *Accesorios*): un artículo lista sus
  accesorios, y un accesorio puede nombrar los artículos a los que se adapta
  (*Compatible con estos artículos*) – cualquiera de los dos lados forma la pareja, de
  modo que un accesorio sirve para muchos artículos y los datos de un fabricante pueden
  añadir uno sin cambiar sus artículos principales (el contacto de señalización Hager
  CZ001 nombra el interruptor diferencial CCA216D, el CDA440D nombra el CZ001). Un
  accesorio se marca como tal y dice dónde se monta: en el frente (apilado en
  profundidad), en el lado izquierdo o derecho (junto al artículo en el carril), bajo el
  artículo como la base sobre la que se apoya (el módulo de componentes univers N bajo
  el interruptor-seccionador con fusibles NH1 Hager LT153: el dispositivo toma la huella
  del módulo y el artículo queda centrado delante de él), integrado en el artículo (la
  bobina de mínima tensión y el interruptor auxiliar en las ranuras del interruptor
  automático h3+ HNT161GR: sin espacio propio, sus bornes están en el interruptor, y sus
  bobinas dibujadas junto al interruptor son funciones del accesorio, no una segunda
  función principal) o en ningún sitio.
  Varios de un mismo artículo base quedan uno junto a otro a lo largo del lado más largo
  del artículo (los transformadores de corriente Hager LVZW150 encajados detrás de los
  tres polos de una regleta seccionadora con fusibles NH LVSG), y artículos base
  distintos, unos sobre otros. En un proyecto, la pestaña *Artículos* del dispositivo
  ofrece los accesorios que se adaptan a sus artículos (*Añadir accesorio*) y muestra el
  artículo sobre el que se asienta cada uno; sus funciones se suman a los contactos del
  dispositivo; la comprobación `accessories` notifica un accesorio en un dispositivo sin
  un artículo al que se adapte; el diseño del armario y la vista 3D lo dibujan en su
  lugar con sus propios bornes, y el dispositivo se hace más ancho o más profundo. Un
  accesorio sin el que el artículo no funciona se marca como *Requerido*: elegir el
  artículo para un dispositivo lo añade, salvo que el ajuste
  `project.skip_required_accessories` esté activado, y la comprobación
  `required_accessories` informa de un dispositivo al que le falta. Línea
  de comandos / MCP: `list_accessories`, `add_accessory`, `add_accessories`; servidor de artículos:
  `GET /parts/{number}/accessories`; columnas CSV `Accessory`, `Accessory mounting`,
  `Fits`, `Required accessories` (números de artículo separados por `,`, por ` | ` cuando
  uno contiene una coma); referencias BMEcat de los tipos `accessories` y
  `base_product`; XML de EPLAN y EDZ `P_ARTICLE_ISACCESSORY` y `<accessoryposition>`
  (`necessary`: obligatorio; una lista de accesorios da sus artículos, obligatorios cuando
  se inserta completa).
- **Enlaces** a las páginas y archivos del fabricante (pestaña *Enlaces*): la hoja de
  datos y una lista de enlaces, cada uno con su tipo (página del producto, hoja de
  datos, manual, certificado, dibujo, modelo 3D, datos EPLAN (EDZ), descripción del
  dispositivo (GSD, ESI), página de descargas) y un nombre opcional. Los archivos
  permanecen en el sitio del fabricante, así que siempre están actualizados; los
  detalles del artículo, el portal de datos y la página web del servidor de artículos
  los abren en el navegador. Un catálogo del servidor de artículos tiene sus propios
  enlaces (las páginas de descarga del fabricante). Los catálogos incluidos dan a sus
  artículos la página del producto del fabricante. Columna CSV `Links` (`Tipo dirección
  [nombre]`, ` | ` entre ellos); los documentos BMEcat con dirección web y los documentos
  externos de EPLAN (`P_ARTICLE_EXTERNAL_DOCUMENT_1` …) se leen y escriben como enlaces.
- **Conjuntos**: un artículo puede constar de artículos componentes con cantidades
  (pestaña *Accesorios*, columna CSV `Components`: `NUM:2|NUM2`); la lista de materiales
  los lista bajo el conjunto (los conjuntos anidados se resuelven a cualquier profundidad,
  con el precio como incluido). Toma los artículos de los equipos de la relación de
  artículos, una fila por referencia de artículo con su equipo por su ID y, debajo, los
  componentes de un conjunto; la comprobación `assembly_cycle` informa de un artículo que se
  contiene a sí mismo a través de sus conjuntos. Los archivos XML de EPLAN y EDZ dan los
  componentes a partir de `<assemblyposition>` y `<moduleposition>` (`count`); la
  exportación XML de EPLAN los escribe como `<assemblyposition>`.
- **Variantes**: un artículo puede ser una variante de otro (*Variante de* en la pestaña
  *Portal de datos*, `variant_of` en los datos del artículo, con la *ID de variante*
  `variant`). El archivo del artículo base contiene todas sus variantes, cada una con su ID,
  su número de artículo y solo los campos que difieren; entre ellos, un campo que una
  variante tiene vacío o a cero donde su artículo base tiene un valor. En el árbol, en la
  búsqueda y en el servidor de artículos, cada variante es un artículo completo con su propio
  número. Cuando cambia el artículo base, lo siguen los campos que eran iguales en la
  variante. Una variante cuyo artículo base está en otra carpeta de artículos, o eliminado,
  tiene un archivo de artículo completo propio. Un artículo que nombra un artículo base sin
  ID de variante (archivos antiguos, un archivo CSV sin la columna `Variant`) toma de su
  artículo base los campos que deja vacíos; en la base de datos de artículos se convierte en
  una variante completa al abrirse, y su próximo cambio lo lleva al archivo del artículo
  base. La comprobación `variant_cycle` informa de un artículo así que es una variante de sí
  mismo. Columnas CSV `Variant of` y `Variant`. En los archivos XML de EPLAN y EDZ, cada
  variante de un artículo
  (`<variant>`) pasa a ser un artículo completo propio, no una variante de artículo: la
  variante 1 (o la primera, si ninguna es 1) conserva el número de artículo, otra sin número
  propio se numera `<número de artículo>-V<P_ARTICLE_VARIANT>` (`-V2`, `-V3`, …) y una con
  su propio `P_ARTICLE_PARTNR` lo conserva.
  La exportación XML de EPLAN escribe cada artículo como un `<part>` propio, una variante de
  artículo completa, con sus posiciones de accesorios, de modo que los artículos importados
  se vuelven a leer tal como eran.
- **Datos de montaje tipificados** por artículo (pestaña *Montaje*): distancias (arriba,
  abajo, izquierda, derecha, frente, CEM, espacio de servicio), taladros de montaje con
  rosca, recortes de puerta, frontales y de cara (varios por artículo, cada uno redondo o
  rectangular con su centro desde el medio de la vista frontal, un giro y un radio de
  esquina: tabla y vista previa en la pestaña, forma de texto
  `197 x 141 @ 0/-6.5 R3 15°; Ø16 @ 80/60`), potencia disipada, cuánto sobresale un
  accesorio, fijación, caras, clase de colisión y tipo de borne. Gobiernan las
  comprobaciones del armario, el taladrado, los recortes y el cálculo de climatización;
  el CSV tiene una columna por valor (`Power loss`, `Mounting holes`, …). Los artículos
  más antiguos con estos valores como líneas `Key: value` en los datos técnicos siguen
  funcionando; las importaciones y el catálogo integrado pasan tales líneas a los campos
  tipificados, y el editor de artículos lo ofrece para los artículos existentes.
- **Puntos de conexión** por artículo (designación, posición en la vista frontal, la
  dirección por la que sale el hilo); los artículos que no tienen propios los reciben de
  las plantillas de función según la convención IEC (designaciones impares arriba, pares
  abajo, los dispositivos de puerta por detrás, los módulos de PLC abajo, los
  descargadores de sobretensiones con la tierra y el contacto de señalización remota
  abajo). Los dispositivos de los catálogos incluidos que no se cablean así (Victron,
  Pylontech, Beckhoff, fuentes de alimentación Phoenix Contact) y los dispositivos de
  19 pulgadas (entrada de alimentación por detrás) tienen los suyos; los modelos
  generados dibujan sus bornes en los puntos de conexión. Se editan en el editor de
  artículos (pestaña *Puntos de conexión*: tabla, clic en la vista frontal para colocar
  uno); el diseño del armario cablea hasta ellos; columna CSV `Connection points`:
  `A1:22.5/0/55/up|A2:…`.

## Gráficos y modelos 3D

Vista frontal 2D (SVG) y modelo 3D por artículo:

- **STL**, **OBJ**;
- **STEP**: sólidos y modelos de superficies de archivos AP203 / AP214 / AP242,
  incluidas las aristas elípticas y las polilíneas, con los colores de sus superficies,
  colocados según su estructura de ensamblaje (también cuando los cuerpos de una pieza
  dependen de otra representación, como en los modelos CAD de CADENAS, p. ej. los de
  Rittal), teselados y convertidos a mm;
- **IGES 5.3**: sólidos y superficies recortadas;
- **Parasolid** (`.x_t` / `.x_b`): cuerpos de archivos de transmisión V13 y posteriores,
  planos, cilindros, conos, esferas, toros y superficies B teselados con exactitud,
  redondeos y otras caras procedurales rellenados desde su contorno;
- **IFC**: cuerpos teselados, facetados y extruidos de todos los productos, colocados y
  convertidos a mm;
- **JT**: las mallas de tiras de triángulos de los archivos JT 8;
- **SolidCraft** (`.sc`): los cuerpos del modelo que SolidCraft guarda con un diseño,
  colocados por sus componentes; planos y la forma NURBS de las caras curvas teselados
  exactamente, cuerpos de malla tal cual. Un diseño guardado sin la caché del modelo solo
  se lee si contiene únicamente cuerpos de malla.

El modelo de la placa de montaje de una envolvente, un archivo aparte como el archivo
`CAD_MPL_…` de los modelos CAD de Rittal, se lee con *Importar su modelo…* en *Placa de
montaje*: su ancho y su alto pasan a ser los datos de artículo `Mounting size: 699 x 1896`,
y una envolvente del artículo recibe una placa de ese tamaño, centrada salvo que el
artículo indique su `Mounting origin`.

Los artículos con dimensiones pero sin modelo reciben uno generado según lo que son:
dispositivos de carril DIN con sus bornes, palanca o pantalla, bornes en sus colores (PE
verde, N azul), módulos de PLC, interruptores-seccionadores con fusibles, electrónica de
montaje mural con pantalla, prensaestopas (cuerpo hexagonal, cuello y cúpula, en latón
niquelado o poliamida según su material y color), dispositivos de 19 pulgadas y baterías
de rack, módulos fotovoltaicos, bombas, motores, depósitos, bombas de calor,
compresores, secadores frigoríficos, válvulas con palanca o actuador, accesorios de
tubería, colectores y unidades de tratamiento de aire. Los dispositivos de los catálogos
incluidos se dibujan según sus fotos de producto: los inversores Victron con sus
cantoneras negras y su banda naranja, el Cerbo GX y el SmartShunt, el distribuidor Lynx,
las baterías de rack Pylontech con asas y bornes, los interruptores-seccionadores con
fusibles, contadores y aparatos modulares Hager, los descargadores DEHN con sus módulos
enchufables, los terminales EtherCAT de Beckhoff, las fuentes de alimentación Phoenix
Contact, los guardamotores y contactores Siemens. Los modelos generados están pintados
(un color por triángulo, `colors` de la malla), igual que los modelos STEP con colores
de superficie; los demás importados toman el color que la vista 3D da al dispositivo. Los artículos de pie se apoyan en vertical sobre el suelo de
una sala.

## Artículos en el proyecto

- **Artículos del proyecto**: los artículos se copian al proyecto cuando se asignan;
  sincronizar proyecto ← base de datos, transferir proyecto → base de datos, quitar los
  artículos del proyecto no usados.
- Diálogo de **Selección de artículo** con *selección de dispositivo* (solo artículos
  que proporcionan la función principal del dispositivo); varios artículos por
  dispositivo con cantidad (contactor + bloque auxiliar).
- **Reemplazar un artículo:** *Selección de artículo…* en el menú contextual de un
  dispositivo reemplaza su artículo principal, *Reemplazar artículo…* junto a un artículo
  en la pestaña Artículos de las propiedades ese artículo; una lista en el diálogo cambia
  entre reemplazar y añadir. El nuevo artículo conserva el lugar, la cantidad y las
  funciones vinculadas al anterior; las designaciones de los puntos de conexión se
  mantienen («Aplicar designaciones» toma las del nuevo artículo). En la línea de
  comandos / MCP: `replace_part`.
- Las plantillas de función gobiernan los **contactos de reserva** en la imagen de
  contactos, «Aplicar designaciones» (números de los puntos de conexión tomados del
  artículo) y la comprobación del proyecto (más funciones colocadas de las que
  proporcionan los artículos, artículos que faltan en el proyecto).
- **Selección de dispositivo en la línea de comandos / MCP:** `select_part` hace de un
  artículo el artículo principal de un dispositivo y asigna sus plantillas de función a
  las funciones colocadas: una función conserva la plantilla de sus designaciones de
  puntos de conexión, las demás toman la siguiente plantilla de su tipo y sus
  designaciones. Lista las plantillas que quedan libres (funciones de reserva por
  colocar) y las funciones que ninguna plantilla proporciona. Los accesorios de un
  artículo y los artículos de un conjunto llegan con él al proyecto. Las funciones cuyas
  designaciones propias reemplaza aparecen con las designaciones que tenían. Una función
  conserva la plantilla con la que se emparejó; `open_templates`, `unpaired_functions` y
  `place_open_template` listan las plantillas libres y las funciones sin ninguna y colocan una
  función a partir de una plantilla libre.
- **Números de artículo que solo difieren en mayúsculas y minúsculas** (`SIE.3RT2015` y
  `Sie.3rt2015`): la comprobación `part_number_case` avisa de ellos.

## Importación y exportación

- **CSV** (separado por `;`, nombres de encabezado) y **JSON**, importación y
  exportación.
- Catálogos **BMEcat** (1.2 / 2005, tal como los publican fabricantes y mayoristas,
  p. ej. del EPLAN Data Portal o de los fondos de datos ETIM / eCl@ss): identificación,
  descripción, precio, hoja de datos, la clase ETIM / eCl@ss y cada característica como
  dato técnico; las dimensiones, el peso, la corriente / tensión asignada y la potencia
  disipada van a sus campos (por el nombre de la característica, o por los códigos ETIM
  de anchura, altura y profundidad).
- **XML de artículos de EPLAN**: la exportación de la gestión de artículos de EPLAN
  (`<part>` con atributos `P_ARTICLE_*` y variantes, textos en varios idiomas, grupos de
  productos por sus números de intercambio) se importa como los demás formatos, y los
  artículos se exportan como XML de artículos de EPLAN para el camino de vuelta (gestión
  de artículos, `parts_export --format eplan_xml`). Las plantillas de función se
  convierten en plantillas de función (las entradas y salidas de PLC, en funciones de
  PLC), las definiciones de puntos de conexión en puntos de conexión (los puntos de
  conexión en conectores como `X10.1`) con los hilos que admiten sus bornas (sección
  mínima y máxima en mm², convertida desde AWG donde solo se da esta, y el mayor número
  de hilos), los patrones de taladrado en taladros de montaje: taladros pasantes
  (`Ø3.3`) o roscados (`M4`), mientras que una posición rectangular o un taladro mayor
  que un tornillo es un recorte del artículo, con su lugar y su giro (el `197 x 141` de
  un panel HMI, 6,5 mm por encima del medio de su frente); los registros de taladrado se
  conservan con el artículo tal como son (su subtipo y su tercera dimensión aún no se
  interpretan). De los demás patrones de taladrado que enumera un artículo (cada uno con
  su propio desplazamiento), el primero solo de recortes es el **recorte frontal** del
  artículo, la abertura en la puerta delante de él en la placa de montaje (el frente de
  un interruptor automático); los demás (conexión trasera, girado 90°, otros recortes) se
  conservan en sus datos de montaje como sus otros patrones de taladrado, con los que se
  puede montar un dispositivo colocado.
  Los datos de carril de EPLAN (altura de encaje, desplazamiento del
  centro) o un texto que nombre el carril (*DIN rail*, *Hutschiene*, *TS 35*, *TS 15*,
  *35 x 15*, *G 32*) hacen del artículo uno para un carril de montaje de ese tamaño
  (*Carril de montaje 35 mm*).
- **EDZ** (archivos del EPLAN Data Portal, 7-Zip o ZIP como los publica ABB): el XML de artículos que contiene se
  lee como arriba, junto con las distancias, la potencia disipada y el enlace a la hoja
  de datos. Las macros de ventana 2D incrustadas se convierten en símbolos del proyecto.
  Una macro se reconoce por su contenido, sea cual sea su extensión (`.ema`, o `.ems`
  como EPLAN 2025 guarda las del Data Portal); un archivo de macro del artículo que no
  es una macro de ventana que esta versión lee se indica como tal.
  La imagen del producto se conserva con el artículo como un JPEG pequeño (192 px como
  máximo) y se muestra en los detalles del artículo con sus datos de montaje (montaje,
  taladros, recorte, distancias) y los hilos que admiten sus puntos de conexión.
  Una macro 3D del artículo (EPLAN Pro Panel, `…_3D.ema`, `P_ARTICLE_MACRO`) le da su
  modelo 3D cuando no tiene ninguno, también para el XML de artículos de un archivo EDZ
  desempaquetado o de una carpeta de proveedor; una macro cuyos cuerpos están en una
  forma que esta versión no lee, o una que no se encuentra, se notifica en los
  diagnósticos de EPLAN del artículo.
  Parts Manager y `parts_import` guardan también los archivos originales como adjuntos.
  Los registros de artículo del proyecto y del servidor llevan las definiciones
  convertidas y los diagnósticos.
  El XML de artículo de un archivo EDZ desempaquetado (`items/partxml/…part.xml`) se lee
  del mismo modo: con los archivos de puntos de conexión y de patrones de taladrado
  junto a él y las macros y las imágenes bajo `items/`.
- **Paquetes de armario** (archivos ZIP de configuradores de armarios como el
  configurador de Rittal): la lista de materiales (`bill-of-material.csv`) da los
  artículos; el primero es el armario configurado (prefijo de fabricante y nombre
  tomados de la macro de EPLAN, p. ej. `RIT.1360000`, tamaño de
  *WHD: 600x600x350 mm*, GTIN, identificador de configuración y sistema de armario
  compacto en sus datos técnicos) con las demás líneas como sus componentes. La vista
  previa de la macro de EPLAN Pro Panel se convierte en su imagen. Los cuerpos de la
  macro (carcasa, puerta, placa de montaje, placa de entrada de cables, bisagras y
  cierre) se convierten en su modelo 3D, puesto en vertical con el frente hacia +z; una
  macro sin cuerpos lo deja al modelo STEP, sin sus zonas restringidas de recorte y de
  colocación (Parts Manager y el editor; `parts_import` solo adjunta el archivo STEP).
  El frente de la placa de montaje (o, si no, la mayor superficie orientada al frente en
  la mitad trasera de la carcasa) da los datos de artículo
  `Mounting origin: 25/12.5/20` y `Mounting size: 550 x 575`, el lado de los bloques de
  bisagra junto a la puerta
  `Door hinge: right`, de modo
  que un armario del artículo recibe esa placa (véase
  [diseño del armario](panel-layout.md)).
  Las zonas restringidas de la macro se convierten en las *Zonas restringidas* del
  artículo (datos de montaje, `placing plate 0/0 550 x 20; cutout left 10/20 30 x 40`:
  tipo, cara, lugar y tamaño en las coordenadas de la cara), cada una en la cara en cuyo
  plano se encuentra; las del marco que rodea la puerta se omiten. El diseño del armario
  las dibuja y las comprueba (véase
  [diseño del armario](panel-layout.md#zonas-restringidas)). La macro, el proyecto de
  EPLAN (`.zw1`), el archivo STEP y los documentos PDF se guardan como adjuntos.
- **Un artículo ya conocido:** un archivo EDZ, un XML de artículos de EPLAN o un
  paquete de envolvente cuyo artículo ya está en la base de artículos, en el servidor
  de artículos o en un catálogo incluido en OpenECraft se combina con ese artículo en
  lugar de reemplazarlo (el editor, Parts Manager y `parts_import`). El artículo
  conocido es el del mismo número, si no el de la misma referencia de pedido del mismo
  fabricante (o el único artículo con esa referencia); conserva su número, y los
  archivos y referencias de la importación lo siguen. Los valores de la importación
  ganan; lo que le falta se mantiene, como los datos de artículo `Fields`, `Rows` y
  `Module spaces` de los armarios y campos de Striebel & John. El grupo y el subgrupo
  se mantienen, los datos técnicos se combinan línea por línea (el `Clave: valor` de la
  importación para la misma clave), los accesorios se unen. Los archivos CSV, JSON y
  BMEcat siguen reemplazando los artículos de sus números. Parts Manager y
  `parts_import` suben un archivo grande en varias solicitudes; un archivo que contiene
  más grande de lo que acepta el servidor de artículos (32 MB, como algunas macros 3D
  de ABB) no se guarda y se nombra, el artículo conserva el modelo leído de él.

### Colocar un símbolo de EPLAN

Abra **Importar artículos** y seleccione el EDZ o el XML de artículo del proveedor; un diálogo indica el resultado: para cada artículo, lo que ha recibido (plantillas de función, puntos de conexión, patrón de taladrado, imagen, vista frontal 2D, modelo 3D, las representaciones de su macro EPLAN) y lo que no se pudo leer, y **Mostrar en la gestión de artículos** abre el artículo allí. Si la importación falla, el diálogo indica el motivo; **Informar de un error…** abre entonces el informe de error, rellenado con lo que la importación sabe del archivo (también cuando la importación ha dejado algo fuera). En el escritorio, el XML de artículo puede cargar un EMA asociado del mismo directorio. En **Centro de inserción › Dispositivos**, busque el artículo, selecciónelo y después seleccione la variante antes de colocarlo. Cada fila tiene una vista previa y lista las propiedades o las referencias de biblioteca sin resolver. Un EMA suelto también se puede abrir con **Importar biblioteca de símbolos**. Las ventanas de varios dispositivos etiquetadas explícitamente se pueden colocar como macros nativas.

El decodificador lee macros de ventana PXF, bloques de dibujo incrustados, transformaciones afines, gráficos vectoriales básicos, texto, imágenes incrustadas (hasta 1 MB cada una) y campos de propiedades seleccionados. Sus asignaciones SPECIAL integradas cubren los contactos de PLC y de dispositivo 13, 17 y 20, las formas de contacto de conector y de bus 34, 35 y 37, la forma 22 de dos lados con una designación común y la forma de vista general 40; el punto de conexión de dispositivo de dos lados 393 recibe dos conexiones como la forma 22. Estas formas usan los dibujos de contactos de la vista general de símbolos IEC de EPLAN de 2007, págs. 1–2. Los puntos de conexión de dispositivo 391 y 392 de macros más recientes (Festo, EPLAN 2025), que esa vista general no incluye, son conexiones simples dibujadas como la forma 17. Un punto de conexión de PLC o de dispositivo de la biblioteca de símbolos IEC con una sola conexión (los puntos L+, M y SH de las macros ET 200SP de Siemens) es una conexión en su punto de inserción, y una función sin ningún punto de conexión (la función principal de una caja de PLC, SPECIAL 14) no tiene nada que conectar, ni tampoco una caja negra cuyos puntos de conexión quedan abiertos (`n`, los sensores de las válvulas de Festo), que solo dibuja su marco. Un contacto de conector de dos lados de esa biblioteca (los zócalos y clavijas de los servoaccionamientos de Festo, designados `2:1` por fuera y `2:1i` por dentro) recibe una conexión para su lado exterior en el punto de inserción; su lado interior, que la macro no cablea, no recibe ninguna. Una caja de PLC dibujada con sus puntos de canal se convierte en un módulo de PLC completo: cada punto con un tipo de datos y una dirección es un canal de la tarjeta, numerado por dirección y señal en el orden de su designación de canal, de modo que el módulo aparece en el navegador de PLC. Los puntos de conexión físicos XYZ siguen perteneciendo al modelo del armario.

Los símbolos de conexión de una macro de ventana se convierten en objetos nativos: los nodos en T (SPECIAL 64, 66, 67 y 72), los ángulos (70) y las derivaciones dobles (69) se convierten en uniones en T, esquinas y cruces, los puntos de interrupción (8) en el símbolo de punto de interrupción con su nombre, girado hacia el punto de conexión alineado con él, los puntos de definición de conexión sin gráfica (45) en puntos de definición de conexión, y los recuadros de estructura (2) en recuadros de estructura con su rectángulo y sus aspectos. Los brazos de un símbolo de conexión son las direcciones de los puntos de conexión de su definición `user:eplan-lib:SPECIAL:NUMBER:VARIANT` (de una exportación de proyecto), giradas con la colocación; su orden da la fuente y los dos destinos de una unión en T. Un ángulo sin esa definición se conecta como lo dibujan las macros de Festo (variantes A a D: derecha y abajo, derecha y arriba, arriba e izquierda, izquierda y abajo); cualquier otro símbolo de conexión sin ella sigue siendo una colocación sin resolver. Una macro con tales objetos es una macro de ventana, también con un solo dispositivo, y al insertarla se trazan las conexiones automáticas entre sus objetos, de modo que aparecen sus cables; pertenecen a su caja de macro, de modo que actualizar la caja los vuelve a trazar y guardarla en la biblioteca los conserva. Con *Autoconexión*, el editor también conecta los puntos de conexión aún libres con el resto de la página.

El importador lee las referencias locales de ranura de pin y las referencias entrecomilladas de transferencia de potencial de conector/designación. Las referencias recíprocas e inequívocas entre contactos estáticos asignados del mismo dispositivo crean puentes nativos. Las reglas unidireccionales, los destinos que faltan, las identidades de dispositivo inciertas y el comportamiento de dispositivo no compatible quedan como diagnósticos. El importador mantiene las interrupciones de autoconexión, los metadatos de cable/pantalla y los puntos de definición de conexión separados de los segmentos de hilo. El XML de origen no contiene necesariamente una lista de hilos tendidos de origen a destino. [Lógica de puntos de conexión de EPLAN](https://www.eplan.help/en-us/Infoportal/Content/Plattform/2022/Content/htm/xfctdefbrowsergui_d_anschlusslogik.htm)

Despliegue **Colocaciones sin resolver** en una variante de artículo para ver el maestro, el objeto de origen y las designaciones de conector y de borne. Para un archivo o una carpeta de proveedor entera, `cargo run -p openecraft-edz --example inspect -- PATH --references` emite líneas JSON con los pines nativos, las referencias pendientes, los controles de conexión y el estado de transferencia por representación. Las coordenadas de las colocaciones sin resolver son puntos de inserción. Una definición nativa verificada con la clave `user:eplan-lib:LIBRARY:NUMBER:VARIANT` proporciona anclajes de pin explícitos. Una colocación unifilar con una designación por polo en cada punto de la definición (`1;2;3;4;5;6` para tres polos en dos puntos) recibe un pin por polo en cada punto, en el orden de sus designaciones: `1` en el primer punto, `2` en el segundo, `3` de nuevo en el primero; las designaciones de un mismo punto se escriben como `1/3/5`. Un símbolo así es la representación unifilar de su dispositivo: una conexión unifilar entre dos de estos puntos representa un conductor por polo, de la primera designación de un punto a la primera del otro (`2`–`1`, `4`–`3`, `6`–`5`), y la comprobación **Unifilar / multifilar** señala un conductor que el esquema no conecta. El material gráfico PDF no registrado se puede conservar bajo `user:pdf-review:LIBRARY:NUMBER` para comparar y no participa en la asignación.

Las variantes parciales se pueden inspeccionar y colocar. Se notifican los símbolos maestros que faltan, las propiedades no compatibles, los estados de marcador de posición y otros objetos no tratados. Los ajustes de capa incrustados, los grosores de pluma explícitos y los colores predefinidos se trasladan. Las paletas personalizadas, los patrones de trazos exactos y los rellenos pueden diferir de EPLAN. La reconstrucción automática del cableado de un proyecto EPLAN completo y la conversión de modelos 3D quedan fuera del decodificador 2D. La reimportación actualiza los gráficos no editados con extremos compatibles. Las ediciones locales y las geometrías de pin existentes tienen prioridad sobre una revisión en conflicto.

Las definiciones `user:eplan-lib:LIBRARY:NUMBER:VARIANT` no tienen que dibujarse a mano: `import_eplan_symbols --path <export.epj>` las lee de una exportación de proyecto (PXF) de EPLAN (reconocida por su contenido, sea cual sea la extensión del archivo), que contiene las bibliotecas de símbolos de los datos maestros del proyecto: los puntos de conexión (con sus direcciones) y la gráfica de cada variante. También lee la exportación de una sola biblioteca de símbolos (`.esl`, *Datos maestros › Símbolos › Exportar* en EPLAN), nombrada por su raíz; una exportación de proyecto guardada sin sus datos maestros enumera las bibliotecas sin sus símbolos. `--symbols` indica los símbolos que se leerán (`IEC_symbol/20/0`, o `IEC_symbol/20` para todas las variantes); sin ello, la herramienta lee los maestros que las macros de sus artículos no pudieron asignar y de los que el proyecto no tiene definición, de modo que las definiciones dibujadas o corregidas a mano se conservan; `--refresh` vuelve a leer también las definiciones del proyecto. Una definición con la misma clave se sustituye, de modo que un símbolo de biblioteca modificado se actualiza, y el resultado lista las claves sustituidas. La misma importación es el comando `import_eplan_symbol_definitions` del plugin de dibujo, que toma el texto de la exportación (`xml`). Solo se analizan los símbolos pedidos, por lo que una exportación grande se lee en segundos. Las macros de ventana y los artículos importados antes conservan sus colocaciones sin resolver: impórtelos de nuevo para asignarlos con las nuevas definiciones.

En el escritorio, el editor toma estas definiciones por sí mismo de una carpeta con tales exportaciones de bibliotecas de símbolos: *Ajustes › General › Bibliotecas de símbolos de EPLAN › Elegir carpeta…* (o la misma fila en el diálogo *Importación de artículos*). Una importación de un archivo EDZ, un archivo de artículos o una macro de ventana añade entonces al proyecto, desde esa carpeta, las definiciones que faltan a sus macros. OpenECraft no incluye bibliotecas de símbolos de EPLAN; la carpeta contiene las exportaciones de su propio EPLAN, y `parts_import --master_data <carpeta>` hace lo mismo en la línea de comandos.
