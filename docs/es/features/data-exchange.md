# Salida e intercambio de datos

Exportaciones PDF, DXF / DWG, SVG y 3D, importación DXF / DWG, la capa de integración empresarial (ERP, PDM, PLM, ECAD, MCAD, compras, máquinas de cableado), el intercambio con KiCad y FreeCAD, los proyectos de Elektroplanung y Autodesk Vault.

## Salida / intercambio de datos

**PDF** de todas las páginas o de una selección de páginas (`1-3, 5`;
también para el documento HTML de impresión; *Archivo › Imprimir* ofrece todas las páginas
o la actual en el diálogo de impresión del sistema, en el navegador en el suyo) con marcadores por página,
referencias cruzadas y filas de informes en las que se puede hacer clic (los enlaces a
páginas omitidas se descartan); los textos más allá de Latin-1, como el polaco, el checo,
el turco, el griego o el cirílico, se escriben con un subconjunto incrustado de la fuente
Ubuntu, de modo que se pueden buscar y copiar, **DXF** y **DWG**
(AutoCAD 2004 en milímetros, el mismo dibujo: capas por tipo, tipos de línea continua y
discontinua, el estilo de texto `OEC` en Arial) por página o todas las páginas una junto a otra, o como
hojas (opción de exportación *Sheets*, `sheets`): una presentación del espacio papel por
página, con el nombre de la página y su formato de papel, en un DXF o DWG de AutoCAD 2004;
cada símbolo es una referencia de bloque con su designación de dispositivo, su texto de
función y sus designaciones de conexión como atributos (opción de exportación *Explode*,
`explode`: líneas y textos sueltos en su lugar), SVG por página, páginas como imágenes **PNG** (`png` una página, `png_zip` un archivo por página con su nombre; de 100 a
10000 píxeles de ancho, en color, gris o blanco y negro), HTML imprimible, lista de hilos para producción (CSV con números de hilo,
extremos, color, sección, longitud tendida, longitud de pelado y terminación de
ambos extremos (puntera según DIN 46228-4, puntera doble, terminal de anillo, de
horquilla, de punta, faston macho o faston hembra) con sus artículos, una puntera doble
nombrada con el otro hilo y enumerada en el primero de ellos, conductores de cable; los
hilos del armario ordenados por sección, color y longitud para las máquinas de procesado
de hilos; las punteras y los terminales también en la lista de materiales; con una marca
de orden de bytes UTF-8, como los CSV de informes del editor, para que las hojas de
cálculo muestren `mm²` y las diéresis), CSV de informes, tablas de símbolos de PLC,
datos NC de las placas de montaje, el **diseño del armario en 3D** como **glTF 2.0**
(visores, web, PLM; metros, un nodo por envolvente y elemento, colores), **STEP AP214**
(MCAD; sólidos facetados con colores, milímetros, z hacia arriba), **IGES 5.3** (MCAD;
sólidos B-rep con caras planas, cáscaras abiertas para mallas no cerradas, colores y
nombres), **IFC4** (BIM; un cuadro de distribución por envolvente con sus componentes
como elementos triangulados), **JT** (visores PLM; mallas de tiras de triángulos por
elemento, estructura JT 8.1), **Parasolid XT** (MCAD como SolidWorks, NX, Solid Edge,
Onshape; texto de transmisión del esquema V13 en metros, cada pieza cerrada un cuerpo
sólido facetado cuyos triángulos coplanarios se fusionan en caras planas, las mallas
abiertas un cuerpo de superficie) y **SolidCraft** (`.sc`, los diseños del CAD
paramétrico SolidCraft; un componente por envolvente con un cuerpo de malla por
elemento, colores, milímetros, z hacia arriba) –
paredes, puerta, placa de montaje, carriles, canaletas, barras y dispositivos con los
modelos 3D de sus artículos.
**Importación DXF / DWG** (*Archivo › Importación › Importar DXF / DWG como página…*): dibujos antiguos como gráficos
en una nueva página de esquema – líneas, polilíneas, círculos, arcos, elipses, splines,
textos, MTEXT, referencias de bloque y cotas, en sus unidades, reducidos a escala hasta
el área de dibujo cuando son más grandes. Los círculos, los arcos y las elipses enteras
siguen siendo tales formas, una polilínea una polilínea (sus abultamientos arcos), las
splines y las partes de elipses se convierten en polilíneas a lo largo de la curva; las
capas del dibujo pasan a ser capas del proyecto con su estado (desactivada o congelada:
oculta, bloqueada, sin trazar) y su color, la capa 0 la capa predeterminada; los
elementos en la capa 0 de un bloque toman la capa de la referencia de bloque, y una capa
del proyecto con el mismo nombre en otras mayúsculas y minúsculas recibe sus elementos. Un dibujo exportado por OpenECraft devuelve sus elementos a
las capas del proyecto de las que vienen. Los archivos DWG de AutoCAD R12 … 2018 se leen
(y se escriben) con el crate [acadrust](https://crates.io/crates/acadrust), escrito en
Rust puro, también en el navegador. Los archivos EDZ del EPLAN Data Portal se leen como artículos (véase [gestión de artículos](parts.md)); sus macros de ventana 2D se convierten en símbolos y sus macros 3D en los modelos 3D
de los artículos.

**Dibujos de referencia** (*Insertar › Dibujo de referencia…*; la sección *Dibujos de
referencia* de las *Propiedades de la página* y, para un nivel, de la pestaña *Plano en
papel* del panel *Edificios*): el DXF o DWG de otro oficio – el plano del arquitecto, el
plano de ventilación – queda atenuado bajo una página o un nivel sin formar parte de
él. Está vinculado a su archivo (relativo a la carpeta del proyecto cuando el archivo
está dentro o al lado) y se guarda como copia incrustada, de modo que el proyecto se
abre en cualquier lugar. Su origen está en un punto de la página y sus milímetros se
dividen por la escala de la página: el primero en una página sin escala da a la página
una escala normalizada en la que cabe, los siguientes toman la colocación del primero,
de modo que todos comparten sus coordenadas. Bajo un nivel, el dibujo está en los
milímetros del edificio desde su origen y se dibuja en los planos de instalación del
nivel y en su plano de situación. El nombre, el origen, la escala, el ángulo y lo
atenuado que se dibuja se cambian en la sección, y cada una de sus capas se muestra u
oculta, se imprime o no. Cuando el archivo cambió, la sección lo dice: *Recargar* lo
vuelve a leer (*Insertar › Recargar los dibujos de referencia* todos), la colocación y
las capas cambiadas se mantienen; *Recargar desde…* lee una nueva revisión de otro
archivo y vincula ese. La exportación DXF / DWG de una página con la opción `reference`
escribe la página en las coordenadas de ese dibujo de referencia, sin marco, para que
el otro oficio la incorpore como referencia externa; `with_reference` añade los propios
dibujos de referencia en capas propias. La línea de comandos y el servidor MCP tienen
`add_reference_drawing`, `reload_reference_drawings`, `list_reference_drawings`,
`set_reference_drawing` y `delete_reference_drawing`.

## Integración empresarial

**Integración empresarial** (*Herramientas › Integración empresarial…*): una capa de
integración con conectores para **ERP** (maestro de artículos y lista de materiales,
CSV), **PDM** (metadatos de proyecto y de páginas, JSON), **PLM** (lista de materiales
de ingeniería, JSON), **ECAD** (componentes y lista de redes para el diseño de circuitos
impresos, JSON), **MCAD** (colocación de dispositivos, CSV), **compras** (lista de
pedido por proveedor, teniendo en cuenta existencias y unidades de embalaje, CSV) y
**máquinas de cableado** (lista de trabajos con longitud de corte, pelado y punteras,
CSV). Todos los conectores funcionan en ambos sentidos y comparten un vocabulario de
campos neutro: las exportaciones usan los códigos de campo como columnas / claves, las
importaciones reconocen los códigos, los nombres de columna habituales en inglés y en
alemán (`Material`, `Bestand`, `refdes` …) y la asignación de columnas de un *Perfil*
(p. ej. `MATNR` → `erp_number` para SAP). Las importaciones se muestran como una lista de
cambios que se revisan y se adoptan: números ERP, precios, existencias y plazos de
entrega, ID de artículo PLM, revisiones y estados del ciclo de vida (la comprobación
señala los artículos obsoletos en uso), números y estados de documento PDM, asignaciones
de artículos procedentes del sistema ECAD, posiciones de dispositivos procedentes del
sistema MCAD, confirmaciones de pedido y la respuesta del procesado de hilos como marcas
de cableado. Cada exportación guarda los valores exportados, de modo que los valores
modificados en ambos lados desde entonces se notifican como conflictos y los valores que
el otro sistema dejó sin cambios nunca sobrescriben las ediciones locales. Un archivo de
intercambio neutro (`openecraft.exchange/1`, JSON) lo contiene todo para los sistemas sin
conector; el registro de intercambio se conserva en el proyecto. Los dispositivos, sus
posiciones en el diseño del armario y las páginas llevan el GUID del objeto
(`guid`), de modo que una importación encuentra por él un dispositivo o una página
renombrados desde la exportación.

## KiCad y FreeCAD

OpenECraft intercambia datos con las herramientas libres de diseño de placas, [KiCad](https://www.kicad.org),
y de diseño mecánico, [FreeCAD](https://www.freecad.org), en sus propios formatos de archivo.

| Qué | Sentido | Cómo |
| --- | --- | --- |
| Una placa como dispositivo | KiCad → OpenECraft | *Archivo › Importación › Importar placa de KiCad como dispositivo…* lee la lista de redes de la placa (`.net`) |
| Un circuito para una placa | OpenECraft → KiCad | *Archivo › Exportación*, *Lista de redes de KiCad*; en el editor de placas de KiCad *Archivo › Importar › Lista de redes* |
| Símbolos | ambos | *Archivo › Exportación*, *Biblioteca de símbolos de KiCad*; *Importar biblioteca de símbolos…* lee `.kicad_sym` |
| Números de artículo y descripciones | KiCad → OpenECraft | conector *KiCad* de la integración empresarial: una lista de redes o una lista de materiales (CSV) |
| El diseño de armario en 3D | OpenECraft → FreeCAD | *Archivo › Exportación*, *Diseño de armario en 3D para FreeCAD*: una macro que construye el diseño |
| Posiciones de los dispositivos | FreeCAD → OpenECraft | conector *FreeCAD* de la integración empresarial: el documento guardado en FreeCAD (`.FCStd`) |
| Modelos 3D de artículos y placas | KiCad, FreeCAD → OpenECraft | archivos STEP como modelo 3D de un artículo |
| Dibujos | ambos | DXF |

**Una placa diseñada en KiCad como dispositivo.** Escriba la lista de redes en el
editor de esquemas de KiCad (*Archivo › Exportar › Lista de redes…*, formato KiCad, o
`kicad-cli sch export netlist`). *Importar placa de KiCad como dispositivo…* añade una
página de esquema con una caja de dispositivo para la placa y un punto de conexión
del dispositivo por cada pin de sus conectores (`J1.1`, `J1.2` …), con la red de la
placa escrita en cada pin (`+24V`, `IN1`). La placa se cablea entonces como cualquier
otro dispositivo y aparece en las listas de conexiones, los planos de cables y la
lista de materiales. Los conectores son los componentes con las referencias J, P, X,
CN, CON, TB o XS y los de las bibliotecas *Connector* y *TerminalBlock* de KiCad, sin
los puntos de prueba (TP) ni los puentes (JP); una
placa con muchos pines continúa en más cajas y páginas. La placa recibe un artículo
(`PCB.<nombre>`) con el título, la empresa y la revisión del cajetín y la lista de sus
componentes. La herramienta `import_kicad` de la línea de comandos y del servidor MCP
toma además el archivo de placa (`.kicad_pcb`), cuyo contorno en la capa `Edge.Cuts`
da el tamaño del artículo, el identificador del equipo y los componentes cuyos pines
son las conexiones. El modelo 3D de la placa es el archivo STEP que escribe KiCad
(*Archivo › Exportar › STEP*, `kicad-cli pcb export step`), asignado al artículo como
cualquier modelo.

**El circuito como lista de redes de KiCad.** Cada dispositivo con conexiones
eléctricas es un componente (referencia: el identificador del equipo, valor: el
número de tipo de su artículo, campos *Part number*, *Manufacturer* y
*Order number*), cada potencial una red de puntos de conexión. Las huellas se asignan
en KiCad; sus pads se llaman como los puntos de conexión (`A1`, `13`). Los
componentes conservan su identidad de una exportación a otra, de modo que el editor
de placas actualiza un diseño en lugar de empezar de nuevo. Una lista de redes o una
lista de materiales (CSV con la columna *Reference*) que vuelve de KiCad asigna
números de artículo y descripciones mediante el conector *KiCad*, como lista de
cambios para revisar.

**Símbolos.** La exportación escribe los símbolos colocados en el proyecto y sus
símbolos de usuario (con el parámetro `all` toda la biblioteca) como biblioteca de
símbolos de KiCad: 4 mm aquí son 2,54 mm (100 mil) allí, de modo que los puntos de
conexión quedan en la rejilla de KiCad. Un archivo `.kicad_sym` se lee como símbolos
de usuario en una biblioteca con el nombre del archivo, 1,27 mm (50 mil) allí
como 4 mm aquí: un símbolo por unidad
(`LM358 A`, `LM358 B`), los nombres de los pines dentro, los símbolos derivados con
el dibujo de su padre, los símbolos de alimentación como potenciales. Leer de nuevo
una biblioteca reemplaza sus símbolos.

**El diseño de armario en FreeCAD.** La exportación es una macro: ejecutada en
FreeCAD (*Macro › Macros…*), construye un documento con un contenedor de pieza por
armario y un objeto por componente, carril, canaleta y dispositivo, con los
identificadores de equipo como nombres, en forma de sólidos (los objetos con
muchísimos triángulos siguen siendo mallas; dos ajustes al principio de la macro lo
deciden). Cada dispositivo lleva su identificador, número de artículo, armario, cara
de montaje y lugar como propiedades del grupo *OpenECraft*. Mueva los dispositivos en
FreeCAD, guarde el documento y lea el archivo `.FCStd` con el conector *FreeCAD*: las
posiciones vuelven como lista de cambios, con la detección de conflictos de todo
conector. Los modelos diseñados en FreeCAD se asignan a los artículos como archivos
STEP.

```bash
openecraft-cli -p plant.oec import_kicad --path relay-io.net --board relay-io.kicad_pcb
openecraft-cli -p plant.oec import_kicad --path Device.kicad_sym
openecraft-cli -p plant.oec export --format kicad_netlist --path plant.net
openecraft-cli -p plant.oec export --format kicad_symbols --path plant.kicad_sym
openecraft-cli -p plant.oec integration_export --connector freecad --path plant.FCMacro
openecraft-cli -p plant.oec integration_import --connector freecad --path plant.FCStd --apply
```

## Proyectos de Elektroplanung

Los proyectos del programa gratuito *Elektroplanung* (`.epr`) se abren como un proyecto
propio: *Archivo › Importación › Importar proyecto de otro programa…*, *Archivo › Abrir* o
`import_project` en la línea de comandos. No hace falta nada del programa antiguo: el
archivo contiene sus símbolos, y cada uno de los que se usan se convierte en un símbolo
del proyecto con su dibujo y sus puntos de conexión (biblioteca *Elektroplanung*), en la
variante y con las opciones del símbolo colocado.

| En el archivo | En el proyecto |
| --- | --- |
| Instalación | función (`=`) de sus páginas; una sola instalación sin designación no la necesita |
| Hoja de esquema | página de esquema (A4, tantas columnas como caminos de corriente tiene la instalación) con su lugar (`+`) |
| Portada, índice, referencias cruzadas, plano de bornes, resumen de fusibles, lista de artículos | portada y páginas de informe, rellenadas por OpenECraft: las referencias cruzadas como lista de dispositivos, el resumen de fusibles como informe *Resumen de los cuadros de distribución* |
| Cajetín | cajetín de las páginas con las mismas líneas, textos y marcadores; creado, modificado, autor, número de plano, propietario y cliente son propiedades del proyecto y de sus páginas |
| Símbolo colocado | símbolo del proyecto con identificador, texto de función, valor (*Características técnicas*) y artículo |
| Contacto con el identificador de una bobina o de otro dispositivo | función auxiliar de ese dispositivo, listada en su espejo de contactos |
| Cable, barra | cables; una barra nombra su potencial |
| Borne | borne de su regleta; los bornes con el mismo número pasan a ser los niveles de un borne |
| Referencia a otra hoja | punto de interrupción donde un cable o una barra termina en ella, con el mismo nombre que la referencia de la otra hoja que apunta de vuelta; si no una nota |
| Línea, rectángulo, círculo, curva, texto, tabla, imagen | gráficos, textos e imágenes de la página |

Los cables se unen donde el archivo nombra una conexión, no donde se tocan por casualidad:
las páginas quedan en *Exigir uniones explícitas*. El archivo no dice qué referencia de
la otra hoja continúa un cable: dos referencias se unen cuando sus textos nombran el
camino de corriente de la otra (`2.1` y `1.8`), si no en su orden desde arriba. Una hoja
cuyo dibujo es mayor que el área de dibujo de su página se reduce si la importación lo
pide (*Reducir las hojas … para que quepan* en el diálogo de la importación, `fit=true`
en la línea de comandos). El diálogo dice cuántas hojas no caben y nombra cada una con
lo que su dibujo sobrepasa el área de dibujo, en porcentaje del área;
`import_project --inspect` dice lo mismo en la línea de comandos sin importar. Los
textos del cajetín quedan en el centro de sus campos, tan grandes como el campo lo
permite. Tras la importación, un mensaje indica lo que el archivo
contiene y el proyecto no, por ejemplo las referencias unidas por su orden o que no
encontraron otro extremo. El formato de archivo se describe en `docs/epr-format.md` del
repositorio.

**Planos como salas** (*Construir los planos … en el espacio de montaje* en el diálogo
de la importación, `rooms=true` en la línea de comandos): una hoja sin cables cuyo dibujo
encierra salas con nombre y aparatos dentro pasa a ser un nivel de un edificio en el
espacio de montaje, un edificio por instalación con las hojas como niveles de abajo
arriba. Las líneas y los rectángulos son las paredes, un texto dentro da nombre a la
sala, una curva junto a una pared es el giro de una puerta, y dos extremos de pared
enfrentados son una abertura. Los símbolos de la hoja quedan en sus salas como artículos
de la instalación de salas, con sus identificadores: tomas, interruptores y termostatos
en la pared más cercana, luminarias de techo y detectores de humo en el techo; un símbolo
sin artículo de su tipo figura allí como caja de conexión de aparato. La página de la
hoja pasa a ser la página de plano de instalación de su nivel. Se dibuja a partir de las
salas, de modo que una pared, puerta o aparato movido en el espacio de montaje también se
mueve en la página, y lo que se arrastra en la página se mueve en el espacio de montaje. La escala es la que dice un texto de la
hoja (`M 1:50`), si no 1 : 50, o `plan_scale`. Las paredes oblicuas reciben esquinas en
ángulo recto, y lo que la hoja dibuja junto a sus salas (leyendas, notas) no se importa.
Una puerta o pared dibujada hasta a un milímetro de su pared se coloca sobre ella. El
diálogo de la importación dice cuántas hojas son planos y cuántas salas, puertas y
aparatos contiene cada una.

## Proyectos de una exportación de EPLAN

Una exportación de proyecto de EPLAN (`.epj`, el formato PXF, raíz de tipo `Project`) se abre
como proyecto propio con los mismos comandos de arriba (*Archivo › Importar › Importar proyecto
de otro programa…*, en el editor también *Archivo › Abrir*, y `import_project` en la línea de comandos). El archivo no se carga como árbol: las páginas y las
definiciones de símbolos que necesitan se leen de su texto, por lo que son posibles
exportaciones de cientos de megabytes. Este primer paso trae las páginas del dibujo; en un solo
sentido. Los artículos que usa el proyecto también se importan, con sus datos y sus plantillas
de función, y cada dispositivo recibe los artículos que nombran sus funciones. Una función de la
categoría borne se convierte en un borne de su regleta y recibe la designación que la
exportación le da allí; la regleta conserva así sus bornes en el orden de sus designaciones.
Las líneas de definición de cable se convierten en cables, mientras que los potenciales llegarán
en un paso posterior.

| En la exportación | En el proyecto |
| --- | --- |
| Página de esquema (multifilar) | página de esquema en el orden de la exportación, con su número (`3`, subpágina `3.a`) y descripción; un número que otra página ya tiene recibe `_2`, `_3` … |
| Formulario y escala de dibujo de una página | la hoja de la página: el tamaño de su formulario por su escala, como marco de trazado integrado o propio; una página sin formulario recibe la hoja estándar más pequeña desde A3 que contiene su contenido |
| Colocación de función | un símbolo propio, dibujado con el símbolo que define la exportación, con la designación de su aparato (`-K11`) como identificador, precedida de los textos `=` y `+` del cuadro de estructura donde está su lugar (`=A+B-K11`); la misma designación en dos páginas es un solo aparato, su primera función la función principal y las demás funciones auxiliares; una función sin designación numerada no tiene identificador |
| Líneas, polígonos, círculos y textos dibujados en la página | líneas, polígonos, círculos y textos de la página |
| Línea de definición de cable (una función `SPECIAL/4` con una línea a través de hilos) | una definición de cable: los hilos que cruza pasan a ser los conductores de su cable, que su designación nombra (`-W1`) y que toma los textos `=` y `+` del cuadro de estructura donde está su línea; una línea sin longitud sigue siendo una marca de conexión; un cable dibujado en una página posterior conserva los conductores del primero y toma uno por cada hilo que le falte; un punto de definición de conexión donde la línea cruza un hilo da al conductor su número o color; el cable toma el artículo y la sección de la línea y los conductores libres del artículo |
| ID de objeto de una página, de una función colocada o de una línea de definición de cable (`A1`) | una clave externa del sistema `eplan` |
| Páginas de resumen, resumen de cables, disposición y vista del modelo | omitidas: la exportación no contiene dibujo de las páginas de resumen, se generan a partir del proyecto; la disposición llegará en un paso posterior |

Los hilos de una página son las conexiones automáticas entre puntos de conexión que coinciden;
los hilos y los números de hilo de la exportación no se leen. La importación indica lo que
omitió: las páginas de cada clase y las que no pudo leer (una página defectuosa no detiene la
importación), las colocaciones cuyo símbolo no puede dibujar, marcas de conexión, marcadores de
posición y transferencias, y los registros que no entendió. Los potenciales aún no se importan.

Los números delante del número de página de un identificador de página (`1 2:5`) no son textos de
estructura, y la exportación no los vincula con los textos; por eso la estructura de las páginas no
se importa: las páginas conservan sus números y los aparatos sus identificadores simples. Solo un
aparato o un cable en un cuadro de estructura de la página toma los textos `=` y `+` del cuadro. Un
identificador bajo dos números de estructura distintos no se puede distinguir: el primero lo
conserva, los siguientes quedan sin identificador, y la importación los cuenta. Un cable entre ellos no se importa. No se dibujan hilos
a través de un punto de interrupción de conexión automática de la exportación.

## Autodesk Vault

OpenECraft se conecta a Autodesk Vault Professional 2025.2 o posterior a través de la
Vault Data API (REST, `/AutodeskDM/Services/api/vault/v2`), de modo que los proyectos,
los documentos y los modelos 3D se intercambian directamente con el sistema PDM en lugar
de mediante archivos.

- En el editor: *Herramientas › Autodesk Vault…* – introduzca la dirección del servidor,
  el almacén (knowledge vault), el nombre de usuario y la contraseña (o el token de
  acceso de una sesión de Vault o de una cuenta de Autodesk) e *Iniciar sesión*. Examine
  las carpetas y busque en las propiedades de los archivos por debajo de la carpeta
  mostrada.
- **Importación**: un archivo seleccionado se abre como proyecto (`.oec`, `.oecz`), se importa en
  la base de datos de artículos (CSV, JSON, BMEcat, EPLAN XML, EDZ, paquetes de envolventes como ZIP), se asigna como modelo 2D / 3D de un
  artículo (SVG, STEP, IGES, Parasolid, JT, SolidCraft, IFC, STL, OBJ – p. ej. modelos del diseño mecánico guardados
  en el almacén), se inserta como página (DXF, DWG) o como página de documento (PDF, archivos de Office,
  imágenes), se lee con un conector de la capa de integración empresarial o se guarda
  como archivo local. El nombre del archivo sugiere el uso.
- **Exportación**: el archivo de proyecto, todas las exportaciones de *Archivo › Exportación* (PDF, DXF / DWG, el
  diseño del armario en 3D como STEP, IGES, Parasolid, JT, SolidCraft, glTF o IFC, informes, tablas de PLC, exportaciones de
  plugins) y las exportaciones de los conectores van a la carpeta mostrada. Un archivo
  con el mismo nombre recibe allí una nueva versión (se extrae, se carga por partes y se
  protege con el comentario; la extracción se deshace cuando algo falla); en caso
  contrario, el archivo se añade.
  Un proyecto abierto desde el almacén se vuelve a proteger con *Archivo › Guardar (Proteger … en Vault)*.
- **Elementos**: *Actualizar los vínculos de artículos desde elementos de Vault* busca el
  elemento de Vault de cada artículo del proyecto (por número de elemento o por su
  propiedad *Part Number*) y muestra los números de elemento, las revisiones y los
  estados del ciclo de vida como cambios del conector PLM para su revisión, con la misma
  detección de conflictos que las importaciones de archivos.
- Línea de comandos / MCP: `vault_connect`, `vault_browse`, `vault_items`, `vault_download`,
  `vault_open`, `vault_upload`, `vault_sync_items`. Una sesión MCP inicia sesión una vez
  con `vault_connect`; la línea de comandos inicia una sesión por llamada y toma el
  servidor, el token y el id del almacén de `OPENECRAFT_VAULT_URL`,
  `OPENECRAFT_VAULT_TOKEN` y `OPENECRAFT_VAULT_ID` (`vault_connect` muestra el token y el
  id del almacén de un inicio de sesión).

```bash
openecraft-cli vault_connect --url https://vault.example.com --user anna --password …
export OPENECRAFT_VAULT_URL=https://vault.example.com OPENECRAFT_VAULT_TOKEN=V:… OPENECRAFT_VAULT_ID=101
openecraft-cli vault_browse --query "Plant 1"
openecraft-cli -p plant.oec vault_upload --folder 42 --format step --comment "Panel layout"
```

- Las contraseñas no se guardan y el token solo se mantiene en memoria. La versión para
  navegador necesita un servidor de Vault (o un proxy inverso delante de él) que permita
  peticiones de origen cruzado desde la dirección del editor.
