# Regletas de bornes, conectores, PLC y marcado

Regletas de bornes con bornes de varios niveles y accesorios, conectores, tarjetas de PLC con el intercambio con las herramientas de programación de PLC, y los marcadores para el taller.

Un borne nuevo se añade con el número siguiente a la regleta del último borne colocado o seleccionado; sin él comienza con el número 1 una regleta nueva con el siguiente identificador libre (`-X2` cuando existe `-X1`), nombrada según el formato de los identificadores de dispositivo del proyecto.

Con una **dirección de búsqueda** (Izquierda, Derecha, Arriba o Abajo), un borne nuevo se añade en cambio a la regleta del borne más cercano en esa dirección desde donde se coloca, y un contacto u otra función sin identificador propio toma el identificador del dispositivo más cercano con su letra; si no hay ninguno en esa dirección comienza una regleta o un dispositivo nuevo, y mientras cuelga del cursor muestra el identificador que tomará o `-X?`. El proyecto la fija con el ajuste *Dirección de búsqueda de la adopción de regleta y identificador* (`set_setting search_direction Left`, también en el nivel de la empresa, del puesto de trabajo o del usuario), una página la sustituye con la propiedad del mismo nombre (`set_properties` con `page.search_direction`; vacía: como el proyecto). Sin dirección de búsqueda, los bornes y los contactos se añaden como antes a la última regleta o dispositivo colocado.

## Editor de regletas de bornes

Orden de los bornes (subir / bajar, ordenar; `move_terminal` coloca un borne delante de otro, y un borne nuevo ocupa su lugar entre sus vecinos según su designación), renumeración 1 … n,
**puentes** (los bornes puenteados comparten su potencial), bornes de reserva (en el
diagrama de bornes y en la lista de materiales);
cada borne tiene su artículo: los bornes PE toman el artículo de la regleta con el dato
técnico `Terminal type: PE`, todos los demás su artículo de paso (lista de materiales,
longitud de la regleta en el armario, puntos de conexión por borne); **accesorios
automáticos** a partir de los datos técnicos de los artículos de borne
(`End bracket: …`, `End plate: …`, `Jumper: …` con artículos de puente `Poles: n`; un artículo de soporte final en la
lista de artículos de la regleta, grupo de productos `End bracket`, sustituye al de los
datos técnicos, esté donde esté en la lista): un
soporte final en ambos extremos, una tapa final después del último borne de cada
artículo, puentes enchufables de la longitud más corta que encaje (cortados si son más
largos, con los dientes partidos en los bornes intermedios) – en la lista de
materiales, el diagrama de bornes, el diseño del armario (2D / 3D) y la comprobación;
la ventana de regletas de bornes muestra la regleta sobre el carril con sus puentes y
tiene un interruptor para los accesorios automáticos.
**Bornes de varios niveles**: un borne en el nivel 2 o superior se asienta en el bloque
del borne anterior (un artículo por bloque, dato técnico `Levels: 2`); el diagrama de
bornes lista cada nivel, la disposición del carril y la lista de materiales cuentan
bloques, y la comprobación notifica más niveles de los que tiene el artículo. En la disposición del armario, un borne de un nivel superior se cablea a los puntos de conexión de su bloque, también con una designación propia. El nivel también puede fijarse en el propio símbolo del borne (`set_terminal` con `id`,
el id del símbolo que da `get_strip`; un número de borne como `3@2` en la tabla de
bornes, las propiedades, la ventana de regletas de bornes, `set_properties` o la
etiqueta de `place_symbol` / `update_symbol`; el campo *Nivel de borne* de las
propiedades; o el campo `level` del símbolo en el archivo del proyecto), de modo que
bornes con la misma designación en varios niveles, como en los esquemas donde cada nivel
de un bloque se llama `3`, siguen siendo bornes distintos: cada uno es un borne propio
en la lista de redes bajo su clave (`3@2` para el nivel 2), la regleta lo coloca en el
bloque de su designación (una designación, un bloque; un bloque dibujado solo en sus
niveles superiores lista solo esos) y las referencias (lista de conexiones, esquema de
conexión de bornes, diagrama de bornes, lista de redes de KiCad, búsqueda, tabla de
bornes) llaman a los superiores `-X1:3@2`. Solo `@1` a `@9` justo tras una designación es un nivel, y `@1` devuelve a 1 un nivel
propio del símbolo; una etiqueta como `1@0` se queda como está, y un número solo es la etiqueta, como siempre. La tabla de bornes, `set_properties` y las
propiedades muestran la clave, y lo que se escribe allí es la clave: un número solo
devuelve al nivel 1 un borne con nivel propio. La designación de un borne (su etiqueta,
*Designación*, la etiqueta de `update_symbol`, la columna de bornes de la ventana de
regletas de bornes) conserva un nivel propio, comprobada como una clave. En la ventana de regletas de bornes y en las propiedades un
número de borne con `@` se toma con Intro o al salir del campo (Escape lo descarta), y el
campo de nivel entrega su nivel al soltar o al salir del campo. Una designación toma sus niveles de la regleta o de sus símbolos; un cambio
que los mezclaría, o un cambio de nivel que daría una misma clave a dos símbolos, se
rechaza con el motivo, y solo los bornes en páginas de esquema tienen niveles. La
comprobación notifica una designación con niveles de ambos sitios, un bloque con dos
bornes en un nivel y un nivel en el archivo del proyecto que no es de 1 a 9 (cuenta como ningún nivel, igual
que 0; uno que no es un número entero hasta 255 se pierde al guardar). Un puente es una cadena de enlaces entre
bornes: une exactamente los bornes que enlaza, también en un mismo nivel de un bloque a
otro, y se queda en ellos cuando cambian de designación, nivel o lugar; borrar un borne en
medio de un puente une a sus vecinos. En la ventana de regletas de bornes y en el campo *Nivel de borne*, un borne cuya
designación tiene también otro borne del esquema recibe el nuevo nivel en su propio
símbolo, de modo que bornes colocados como `3`, `3`, `3` pasan a ser uno a uno los
niveles de un bloque (una colocación adicional de un borne es el mismo borne); una
designación con niveles en sus símbolos lo recibe en el símbolo de la fila, cualquier
otra por la regleta, como antes. Una designación que toma su nivel de la regleta lo
conserva allí: el nivel 1 lo quita primero. La renumeración
y la copia de un bloque mantienen sus niveles bajo un mismo número, y la lista de
revisiones nombra un nivel cambiado. Una regleta colocada entera en el plano de montaje
toma la longitud de sus bloques tras un cambio de nivel (`set_terminal`, `set_properties`, `place_symbol`,
`update_symbol`, la ventana de regletas de bornes, las propiedades, la tabla de
bornes) y tras `set_strip`
con `order` o `spares`, `renumber_strip`, una nueva designación, el número de bornes de reserva y el mover, ordenar y renumerar de la ventana de regletas de
bornes (los accesorios la dejan como está). En el plano de montaje los niveles superiores caen en los puntos de conexión de
su bloque (los artículos no tienen puntos por nivel), y un cable entre dos niveles de una
designación se trata como uno entre dos bornes de la regleta. **Tipos
de puente**: puentes enchufables (dato técnico `Jumper`), puentes de silleta
(`Saddle jumper`) y puentes de cable (cualquier nivel, sin artículo); los puentes
enchufables y los de silleta deben quedarse en un mismo nivel. **Sin cables
donde hay un puente**: los bornes en un puente (que no sea de cable), en una barra o en el
carril de montaje ya están unidos; una línea entre dos de ellos figura por eso en la lista
de conexiones como ese puente y no se cablea, corta ni marca, y una cadena de dispositivos
no recibe un segundo cable hacia ellos; un conductor de cable sigue siendo un conductor. Un cable entre dos bornas de una misma regleta (un puente de cable, o una línea sin puente) se cablea: figura con su longitud en la lista de control del cableado, como unión dentro de la regleta que no se tiende por los canales. Comandos:
`list_strips`, `add_strip`, `add_spare_terminal`, `get_strip`, `set_terminal`, `set_jumper_kind`, `set_strip`,
`move_terminal`, `renumber_strip`, `renumber_jumpers`.

**Plano de bornes: cableado, barras, colores.** Junto a todos los dispositivos de su
potencial, el plano de bornes nombra los dispositivos cableados directamente a cada
lado con cable y conductor (*Cableado externo*, *Cableado interno*), el conductor (*Tipo
de conductor*: `L1`, `L2`, `L3`, `N`, `PE`) y el tipo de su puente (*Tipo de puente*, como código: `plug_in`, `saddle`, `wire`, `busbar`, `rail`). El gráfico lee estas columnas; la forma de tabla las omite, salvo que el formulario del informe las nombre; un borne cableado desde un
interruptor automático recibe el conductor de fase de su polo, y cada N de un interruptor
diferencial conserva su propio nombre de potencial (`N.FI1`). Los dispositivos nombrados
son enlaces a su página, en el azul de las referencias cruzadas. Por defecto solo se
nombran los dispositivos cableados directamente: en las propiedades de la página, *Solo
los dispositivos cableados directamente* desactivado nombra todos los dispositivos del
potencial, *Números de los puentes* desactivado oculta los números de los puentes, y con
la forma gráfica *Conductores en
los colores de IEC 60445* dibuja L1 marrón, L2 negro, L3 gris, N azul y PE
verde-amarillo; sin ello todo es negro como impreso y nada se pierde, porque el
conductor figura en cada borne. Los puentes descansan sobre los bornes, cada tipo
reconocible por su forma (barra y carril de montaje una barra gruesa, puente enchufable
una barra, puente de montura una doble barra, puente de cable discontinuo), con una
leyenda. **Barras**: el tipo de puente *Barra de puenteo* (`set_jumper_kind kind=busbar`)
es la barra sobre la que van los bornes N o PE de un cuadro – un solo piso, bornes PE
permitidos, sin artículo de puente; una barra N interrumpida es una barra por tramo.
Una barra toca cada borne sobre el que descansa: una que pasa un borne que no le pertenece
la señala la verificación de las regletas; la lista de materiales cuenta su longitud en
metros (dato técnico `Busbar` del artículo de borne: el artículo de la barra, los anchos
de los bornes su longitud). Los números de
puente no se guardan: las cadenas se numeran 1 … n por sí solas en el orden de la regleta,
así que *Renumerar puentes 1 … n* en la ventana de la regleta (`renumber_jumpers`) no
cambia nada.
**PE por el carril de montaje** (ventana de la regleta, `set_strip pe_rail=true`): los
bornes PE de la regleta tocan el carril de montaje y están unidos entre sí y con los de
las demás regletas así del mismo cuadro (el armario donde están colocadas, si no sus
identificadores sin el último aspecto de producto: `=HV+HWR-XPE`, `=HV+HWR-X1`: cuadro `=HV+HWR`);
el plano los nombra *carril de montaje*. La verificación *Conductores en los bornes* da
una indicación cuando más de un conductor termina en un borne de una borna cuyo artículo
no dice nada de sus bornes (hace falta un borne con más puntos de conexión, un puente o
una puntera doble). El símbolo *Borna con cuatro puntos de conexión* tiene dos bornes a
cada lado: un conductor en cada uno, el plano de bornas nombra los dos conductores de un
lado.

**Mismo número de hilo a ambos lados** (ventana de la regleta, `set_strip same_number=true`):
los bornes de la regleta son bornes de paso para los números de hilo. Al numerar las
conexiones, los hilos a ambos lados de un borne reciben un solo número, el del primero de
ellos; un número puesto a mano en un lado lo toman los demás. Con *Un número por hilo
(entre dos puntos de conexión)* un lado que continúa hacia otro hilo conserva sus propios
números. La verificación *Cables y números de hilo* avisa cuando los lados llevan números
distintos, p. ej. tras activar la opción y antes de volver a numerar las conexiones.

Las **designaciones de los puntos de conexión** de una borna (p. ej. `a` / `b`, `a` … `d` en
la borna con cuatro puntos de conexión) se introducen en *Propiedades › Puntos de conexión*
y se dibujan en los extremos de sus conductores, colocadas como las de otros símbolos; los
informes y las listas nombran un punto de conexión con designación tras el número de borna
(`-X1:3:a`), y uno sin ella como antes (`-X1:3`) (#796).

## Conectores

**Conectores** (*Dispositivos › Conectores…*, grupo de símbolos *Conectores*): macho y
hembra (pareja acoplada, dos puntos de conexión), pin macho y hembra (uno cada uno);
identificador = conector (`-X10`), designación = pin. Los pines macho y hembra de la
misma designación están acoplados: el potencial pasa a través, los dos lados son
conexiones distintas (números de hilo, cables). Un conector puede acoplarse a un conector complementario de otra identificación (`couple_plugs`, `uncouple_plugs`;
`get_plug` nombra el complementario): sus pines de la misma designación se acoplan igual, y la comprobación notifica un
complementario que no es un conector, ya no existe o no está acoplado de vuelta. Los pines se numeran por conector al
colocarlos; la ventana de conectores y el informe *esquema de conectores* listan los
pines en el orden del conector (`move_plug_pin`, `sort_plug_pins`; un pin nuevo ocupa su lugar según su designación) con el lado hembra, el lado macho y el potencial; los
artículos con funciones `Plug pin` dan el número de pines (los pines no usados se listan
como reserva). La comprobación notifica los pines colocados dos veces y más pines de los
que tienen los artículos del conector; la exportación KBL nombra el artículo de carcasa
de los conectores con todas las cavidades del artículo.

## Asignación de pines de conectores y cables planos

**Asignación de pines** (ventana de conectores, exportación *Asignación de pines de
conectores (SVG)* `pinouts`, comando `get_pinout`): las caras de acoplamiento del lado macho y del lado
hembra (la imagen especular) con cada pin del artículo del conector en su lugar,
rellenado con el color del hilo o del conductor de cable del pin (las reservas vacías),
la codificación y una tabla de pines con potencial, destinos y conductores de cable;
pasar el puntero sobre un pin muestra sus detalles, un clic muestra su símbolo. La cara
procede de los datos técnicos del artículo del conector:
`Pin layout: circle 4` (pines sobre un círculo, el pin 1 a la derecha de la codificación
arriba, contando en sentido antihorario en la cara macho como en IEC 61076-2-101),
`circle 7+1` (los pines centrales al final), `circle 9+3` / `circle 11+5+1` (un anillo
interior y después el centro), `row 8`, `zigzag 10` (dos filas, los pines impares sobre
los pares: IDC), `grid 2x5` (numerados fila a fila), `cols 20x2` (numerados columna a
columna), `dsub 9`, cada uno opcionalmente con `+PE`; para cualquier otra cara, los
centros de los pines en mm: `points -3.5,2 3.5,2 0,-2` (cara rectangular) o
`round 0,9 -8,-3 8,-3` (cara circular con codificación). `Pitch`, `Coding` y `Gender`
(`male`, `female`, `hermaphroditic`) la completan. Los pines numerados de un artículo
más pequeño están en su número (M8 de 3 pines: 1, 3, 4); los conectores sin disposición
se muestran en una fila.

El catálogo tiene, cada uno en macho y en hembra:

| Familia | Artículos |
| --- | --- |
| Sensor / actuador | M5, M8 (3 – 8 pines), M12 A, B (PROFIBUS), D, X (Ethernet de 10 Gbit/s) y las codificaciones de potencia S, K, T, L, 7/8" (3 – 6 pines) |
| Circulares | M16 según IEC 61076-2-106 (3 – 24 pines), M23 de señal (12, 17, 19 pines), conectores de potencia M23 y M40 para servomotores, conectores de aviación GX12 / GX16 / GX20 |
| Válvulas | DIN EN 175301-803 formas A, B y C, 2 + PE y 3 + PE |
| Rectangulares | insertos de conectores industriales pesados de las series A, D, E y Q con PE, D-sub 9 – 37, DIN 41612 tipo C (32, 64, 96), conectores frontales de PLC (20, 40) |
| Placa | conectores hembra IDC y bases con carcasa 10 – 64, una fila de 2,5 mm, dos filas de 3,0 y 4,2 mm, bloques de bornes enchufables de 3,5 / 5,08 / 7,62 mm |
| Datos | RJ11, RJ12, RJ45, BNC |
| Máquinas móviles | tipo DT estanco (2 – 12 pines) y sistema de 1,5 mm (1 – 6 pines) |
| Potencia | CEE IEC 60309 16 / 32 / 63 A con 3, 4 y 5 polos, conectores para aparatos IEC 60320 C5 – C20, Schuko, BS 1363, NEMA 5-15, L14-30, L21-30, conectores de instalación (3 – 5 polos), conectores fotovoltaicos, conectores de batería (hermafroditas, 50 – 175 A), conectores banana de seguridad, conectores de termopar |

**Cables planos** (`Cable form: Flat` en el artículo de cable: cables de cinta de
10 – 64 conductores con paso de 1,27 mm, cables planos para sistemas de festón):
`connect_flat_cable` convierte los hilos de un lado de un conector en conductores del
cable, tomando el pin n el conductor n. Los cables de cinta (cables planos con un
`Pitch`) muestran en las caras conductores grises con el conductor 1 en rojo. La
comprobación *Asignación de pines de conectores y cables planos* notifica los pines que
el artículo del conector no tiene, los conductores de un cable plano en un conector IDC
(`Termination: IDC`) que caen en otro pin y los cables planos con un número de
conductores distinto del número de pines del conector IDC.

## Navegador de regletas y conectores

**Navegador de regletas y conectores** (pestaña de navegador *Regletas / conectores*):
las regletas de bornes con sus bornes en el orden del carril (niveles de los bloques de
varios niveles) y las reservas, los conectores con sus pines y destinos y los pines no
usados de los artículos de conector; un clic muestra uno colocado, las reservas y los
pines no usados se arrastran a la página. El botón junto a *Regletas de bornes* (o
**Nueva regleta de bornes…** en Dispositivos › Bornes y en la lista de regletas de la
ventana de regletas) crea una regleta sin bornes; **Añadir un borne de reserva** en el
menú de una regleta añade uno al final, listo para arrastrarlo a la página.

## Navegador de PLC

**Navegador de PLC** (pestaña de navegador *PLC*): las tarjetas con sus canales en el
orden de las direcciones, los colocados con el texto de función y los dispositivos
conectados (un clic muestra el símbolo), y los canales libres de las tarjetas con
descripción de dispositivo para arrastrarlos a la página.

## Resumen PLC

Seleccione una vez la tarjeta importada en **Centro de inserción › Dispositivos** y después haga clic en la hoja para cada canal sucesivo. En una EL1008, los clics del uno al ocho comparten un identificador de tarjeta. El clic nueve inicia el canal 1 en otra tarjeta. Escape termina la colocación. Despliegue **Representaciones** cuando se requiera una variante de cableado concreta.

Un EMA suelto con definiciones de canal reconocidas tiene una entrada en **Símbolos** y usa la misma secuencia de colocación. Importe su XML de artículo para obtener un artículo de catálogo, la asignación a la lista de materiales y las dimensiones para el armario.

Las macros analógicas de Beckhoff con una señal identificable y sus bornes asociados producen un punto de PLC. En la EL3174, la entrada de tensión `U1` usa el borne 1 para la señal y el borne 9 para su referencia. Ambos bornes se pueden cablear por separado. Las representaciones en modo de corriente son alternativas para los mismos cuatro canales. Use el Centro de inserción para seleccionar una representación concreta. El resumen PLC indica el borne de señal, y redireccionar la tarjeta deja intactas las etiquetas de los canales analógicos. Las declaraciones de variables de TwinCAT conservan el tipo de datos suministrado. Los canales sin tipo de datos declarado siguen disponibles en la hoja y en el resumen.

Para las Beckhoff EL1008 y EL2008, importe el XML de artículo con el EMA correspondiente al lado. Coloque un artículo en el esquema para usar su siguiente canal disponible, o elija un canal multifilar concreto en el Centro de inserción. Los canales de la misma familia de macros comparten un identificador de tarjeta. Una vez colocados los ocho, la siguiente colocación predeterminada inicia otra tarjeta. El navegador de PLC lista los canales restantes después de la primera colocación. El resumen PLC edita las direcciones y los textos de función. El redireccionamiento usa el orden de canales importado aunque los puntos se coloquen desordenados. Por ejemplo, el canal 2 usa el borne físico 5 y el bit 1. Fije un byte inicial distinto para otra tarjeta en el mismo espacio de direcciones. El acoplador EK1100 conserva sus conexiones de alimentación y de bus.

Todas las entradas / salidas por tarjeta con los dispositivos conectados, direcciones
y textos de función editables, byte inicial / bastidor / ranura de la tarjeta,
redireccionamiento (de los puntos digitales; los analógicos conservan sus direcciones de
palabra), **exportación / importación de la tabla de símbolos** (CSV: nombre, tipo de
datos, dirección, comentario) para herramientas de programación de PLC, la tabla de
variables de **Siemens TIA Portal** (hoja de Excel *PLC Tags*), la importación de tags
de **Rockwell Studio 5000** (alias de los canales de los módulos), la tabla de símbolos
de **Siemens STEP 7 classic** (SDF), una lista de variables globales para **Beckhoff
TwinCAT 3** (TcGVL, `AT %I*` / `AT %Q*`), variables para **Schneider Control Expert**
(XSY, `EBOOL` con direcciones topológicas), variables para **Phoenix Contact PLCnext Engineer**
(PLCopen XML, `%IX` / `%QX`), comentarios de dispositivo para **Mitsubishi
GX Works** (CSV, `X` / `Y` en octal) y variables globales IEC 61131-3 (CODESYS); se
notifican las direcciones usadas en varias tarjetas. Cada exportación escribe los nombres de
las variables en los caracteres y la longitud que acepta su herramienta (`ä` como `ae`, un
espacio como `_`; como máximo 24 caracteres para STEP 7, 32 para Control Expert, 40 para
Studio 5000, 128 para TIA Portal), los mantiene únicos y lista tras la exportación cada nombre
simbólico que cambió. La lista para TwinCAT 3 se probó con TwinCAT 3.1.4024: *Agregar ›
Elemento existente* la toma sin cambios, y como es `qualified_only`, el programa nombra sus
variables con el nombre de la lista, `GVL_IO.Start`. La simulación puede funcionar con el
propio TwinCAT ([Un PLC externo](simulation.md#un-plc-externo)).

## Marcado

**Marcado** (*Conexiones › Marcado…*: texto del marcador de hilo, material por tipo con
número de piezas y exportación; *Archivo › Exportación › Exportar marcado (CSV)…*,
informe *Marcado*): marcadores de equipo (placas de leyenda para los equipos de puerta;
el lugar del armario se omite en el identificador), marcadores de borne en el orden del
carril con el marcador de la regleta, marcadores de hilo (el número de hilo en ambos
extremos, o marcado de destino: cada extremo muestra el otro extremo), marcadores de
cable; agrupados por material de marcado en el orden de aplicación, como CSV para
software de marcado (UTF-8, `;`, encabezado
`Material;Category;Text;Count;Enclosure;Group`); el material está en la lista de
materiales. Los textos y los materiales son ajustes del proyecto (`marking`).
Los **esquemas de marcado** eligen los marcadores, las columnas y su orden, el
separador, el encabezado y una fila por etiqueta impresa, para la exportación CSV /
texto y Excel; tablas de importación integradas para Phoenix Contact CLIP PROJECT,
Weidmüller M-Print PRO, Brady, Murrplastik y Partex (puntos de partida – cópielos y
ajústelos a la versión del programa), los esquemas propios se guardan en el proyecto
(comandos `marking_schemes`, `set_marking_scheme`, `move_marking_column`,
exportadores `marking` / `marking_xlsx` con `scheme`).
