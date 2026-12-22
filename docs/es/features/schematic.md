# Editor de esquemas

Páginas, dispositivos y su estructura, referencias cruzadas en vivo, herramientas de edición, navegadores y almacenamiento del proyecto. La [interfaz de usuario](../user-interface.md) lista los comandos y las teclas.

![El editor de esquemas con un circuito de potencia estrella-triángulo, el potencial L1 seleccionado resaltado y su color de hilo y sección automáticos](../../images/schematic.png)

## Proyectos con páginas

Páginas de esquema multifilar (A3, 10 columnas / 6 filas, cajetín),
portada y páginas de informe generadas. Navegador de páginas con reordenación.
Un marco dibujado libremente puede definir sus propias áreas de ruta (columnas y filas de
cualquier ancho); sus textos, las referencias cruzadas y los números de ruta las siguen.
En la pestaña del marco, **Áreas de ruta** › **Definir uno por uno** convierte las
columnas y filas uniformes en áreas cuyos bordes y tamaños se pueden cambiar y se
muestran sobre la vista previa; **Uniforme** vuelve a la cuadrícula.
La comprobación *Áreas de ruta de los marcos* (`plot_frame_areas`) avisa de áreas que
se solapan, están fuera del borde o no tienen ancho ni alto.

La portada integrada (título, descripción y un recuadro con empresa, autor, fecha, revisión y
número de páginas) se edita como cualquier página: *Editar el diseño de la portada* en la
pestaña *Plantillas de página* del panel *Formularios y marcos*, que se muestra mientras hay una portada abierta
(comando `edit_cover_layout`), coloca sus textos y su recuadro en la página como elementos
para mover, cambiar o eliminar y desactiva el diseño integrado para esa página (propiedad de
página *Diseño de la portada*); los textos conservan textos especiales como `{company}` como
valores, así que siguen al proyecto. El botón de copia de una fila de la pestaña *Plantillas de página*
hace de cualquier plantilla de página, también una integrada, una plantilla del proyecto
(comando `copy_page_template`); una copia de la portada recibe los mismos elementos, así la
portada propia de una empresa se diseña una vez y se inserta desde allí.

## Ingeniería orientada a dispositivos

Los identificadores de dispositivo (`-K1`, `-S3`, …) se asignan automáticamente.
La función principal (bobina) y las funciones auxiliares (contactos) forman un solo
dispositivo. Seleccione una bobina y coloque contactos: se le asignan y se numeran
(13/14, 21/22, …).

## Cajas de dispositivo y puntos de conexión del dispositivo

Fuentes de alimentación, instrumentos de medida y módulos de mando sin símbolo de
biblioteca: *Insertar › Caja de dispositivo* dibuja una caja discontinua de cualquier
tamaño como dispositivo nuevo (`-A1`, con su texto de función y sus artículos como
cualquier otro dispositivo; seleccionada, se redimensiona con los tiradores de sus
esquinas y bordes, los puntos de un borde movido la acompañan), *Insertar › Punto de
conexión del dispositivo* coloca sus
conexiones un clic tras otro. Un punto colocado sobre el contorno de una caja pertenece
al dispositivo de la caja, sale del borde en el que está y sigue la numeración
(1, 2, 3 …; a `13` le sigue `14`); su designación (`L`, `N`, `PE`, `+24V`, …) se edita
en sus propiedades. Cada punto es una conexión propia, distinta de los bornes: la caja
nunca conecta dos de sus puntos, aparecen como `-A1:L`, `-A1:N` en los informes de
conexiones y de conexión de equipos, y la comprobación notifica una designación usada
dos veces en un dispositivo. Las propiedades de un punto nombran su caja de dispositivo
(otra caja lo asigna a ese dispositivo); un punto alejado de su caja muestra su
identificador de dispositivo, sobre su caja lo muestra la caja. Su designación se puede
arrastrar a cualquier lugar y alinear a la izquierda, centrada o a la derecha. Las
propiedades de una caja fijan su anchura y su altura: los puntos de un borde que se
mueve van con él y sus hilos los siguen. Mover, girar, copiar, cortar, eliminar y
guardar como macro toman una caja con sus puntos; las copias se convierten en un
dispositivo nuevo con sus propios puntos. Comandos: `add_device_box`,
`update_device_box`, `add_device_connections` (varios a una distancia, con designaciones
dadas o numeradas en serie), `update_device_connection`, `list_device_boxes`.

Una caja también puede continuar un dispositivo colocado en otro lugar: dele el
identificador del dispositivo y elija su *Rol* en las propiedades (`role` de
`add_device_box` y `update_device_box`). Una *Extensión* añade puntos de conexión al
dispositivo, para un dispositivo demasiado grande para una caja o un símbolo de
biblioteca al que le faltan algunas conexiones. Sus puntos son conexiones nuevas, y una
designación que el dispositivo ya tiene se notifica como usada dos veces. Una *Vista de
conexiones* muestra algunos puntos de conexión que el dispositivo ya tiene, por ejemplo
solo la alimentación de una tarjeta de PLC en la página de potencia; márquelos en las
propiedades (`show_device_pins`) o coloque puntos con sus designaciones. Un punto de una
vista es el punto de conexión que muestra: los hilos dibujados allí pertenecen al
potencial de ese punto en todas las páginas, los informes listan la conexión una sola
vez, desde el punto propio del dispositivo, y la comprobación notifica una vista de un
punto que el dispositivo no tiene. Ninguno de los dos roles es una segunda función
principal. La caja muestra una referencia cruzada al dispositivo, y la función principal
del dispositivo a sus cajas; copiadas sin el dispositivo, estas cajas siguen en él. Una
caja con un rol pero sin dispositivo colocado se notifica.

## Identificadores de estructura (IEC 81346)

Las páginas llevan una función (`=A1`) y un lugar
(`+CAB1`). Los dispositivos colocados en una página reciben su estructura
(`=A1+CAB1-K1`); en la página, los identificadores y las referencias cruzadas muestran
solo lo que difiere de la estructura de la página (estilo EPLAN), los identificadores se
numeran por estructura, copiar / pegar mueve los dispositivos a la estructura de
destino, y cambiar la estructura de una página puede llevarse consigo sus dispositivos.
El navegador de dispositivos agrupa por estructura; el cajetín muestra el nombre
completo de la página (`=A1+CAB1/3`).

Los **recuadros de estructura** (*Insertar › Recuadro de estructura*) dan a una zona de
una página su propia función y su propio lugar (o lugar de instalación, producto):
dibuje un rectángulo (se redimensiona con los tiradores de sus esquinas y bordes cuando
está seleccionado) y fije en las propiedades los aspectos que sustituye; los aspectos
vacíos se heredan de la página o de un recuadro que lo contiene, los recuadros anidados
se resuelven hacia el más interior. Un dispositivo pertenece al recuadro en el que está
el punto de inserción de su función principal: recibe la estructura del recuadro
(`=SYS+FIELD-S1` en una página `=SYS+CAB1`), su identificador en la página omite lo que
el recuadro muestra, y su identificador completo es el que usan el navegador, la
numeración, las referencias cruzadas y los informes. Un aspecto de un identificador
igual a la estructura que rodea al símbolo es heredado, cualquier otro es propio del
dispositivo: mover la función principal dentro o fuera de un recuadro, o mover,
redimensionar, cambiar o eliminar el recuadro, renombra el dispositivo (todas sus
funciones) en sus aspectos heredados en el mismo paso de deshacer y conserva los
propios; un identificador que ya existe se rechaza y se notifica en lugar de fusionar
dos dispositivos. Las propiedades del símbolo muestran de dónde viene cada aspecto. Los
recuadros se copian, se pegan y se guardan en macros con sus dispositivos; la
comprobación *Identificadores de estructura* notifica los recuadros que se solapan sin
que uno esté dentro del otro, y los dispositivos dentro de un recuadro cuyo
identificador tiene otro valor para un aspecto que el recuadro fija.
Comandos `add_structure_box`, `update_structure_box`, `list_structure_boxes`.

Las **regiones** hacen lo mismo con un contorno de cualquier forma: un polígono de al
menos tres esquinas que no se cruza a sí mismo. Un dispositivo cuya función principal
está dentro toma los aspectos que da la región, como en un recuadro de estructura;
regiones y recuadros se anidan según su geometría, gana el más interior (de dos del
mismo tamaño la región; de dos regiones la añadida primero, de dos recuadros el añadido
después), y mover un dispositivo dentro o fuera de una región lo renombra en el mismo
paso de deshacer. Una región también da valores de propiedades: una propiedad de usuario
de dispositivos, funciones, bornes o puntos de conexión de PLC que permite un valor por
objeto, definida con `inherit_from_region` toma, para un objeto sin valor propio, el
valor de la región más interior a su alrededor que tenga uno (las propiedades muestran
*De una región que lo contiene*); estos valores no se guardan en los objetos, sino que
se deducen de dónde están. Las regiones se copian, se pegan y se guardan en macros y
plantillas de página con sus dispositivos. Una región tiene un tipo, el `kind` dado a
`add_region` (`structure_box` por defecto); por ahora el tipo solo agrupa las regiones
para la comprobación de solapes, y cada tipo da identificadores de estructura como un
recuadro de estructura. La comprobación *Identificadores de estructura* notifica los
contornos que no son una región (menos de tres o más de 1000 esquinas, una esquina que
no es un número o está a más de 1000000 mm del origen, sin superficie, lados que se
cruzan, se tocan o se superponen); las regiones que se solapan sin que una esté dentro
de la otra cuando son de un mismo tipo, dan un mismo aspecto o un valor de una misma
propiedad; las regiones que solapan así un recuadro de estructura cuando ambos fijan un
mismo aspecto; los dispositivos en el borde común de dos regiones que les dan valores
distintos; y los dispositivos dentro de una región cuyo identificador tiene otro valor
para un aspecto que la región da. *Insertar › Región* dibuja una: haz clic en sus esquinas, completa el contorno con doble
clic, Enter o clic derecho y luego define su nombre, tipo, identificadores y valores en
las *Propiedades*; una región se selecciona por su contorno y sus esquinas se arrastran
por sus tiradores. Las regiones se dibujan en pantalla con un contorno de trazo y punto,
su nombre y sus identificadores, y se omiten en las impresiones y exportaciones. Un proyecto con regiones se escribe
en el formato de archivo 10. Comandos `add_region`, `update_region`, `delete_region`,
`list_regions`, `get_regions_at`.

**Aspectos y niveles.** Además de la función y el lugar, las páginas y los recuadros de
estructura pueden llevar una asignación funcional (`==`), un lugar de instalación
(`++`), otro aspecto (`#`) y un producto de nivel superior (`-`), en el orden de un
identificador `==PRD=A1++HALL1+CAB1#S1-U1-K1`; la *Gestión de identificadores de
estructura* elige cuáles usan las páginas. Un identificador puede tener niveles
separados por un punto (`=A1.P2`): la gestión de identificadores los muestra como un
árbol, y el navegador de dispositivos agrupa los dispositivos por niveles. Renombrar un nivel
renombra también los niveles que tiene debajo. *Subir* y *Bajar* cambian el lugar de un
identificador entre los de su nivel (comando `move_structure`, que también ordena los
códigos de un aspecto de página): el orden se guarda con el proyecto, el navegador de dispositivos lo
sigue enseguida y las páginas (y con ellas el árbol de páginas) al *Ordenar páginas por designación*, no se renumera
nada, y un identificador añadido más tarde a un nivel reordenado va a su final. Los proyectos que usan estos aspectos o
códigos de letras se escriben en el formato de archivo 3. Las plantillas empiezan la estructura de una máquina, una planta de proceso,
una línea de fabricación, un sistema de suministro eléctrico o un edificio con
identificadores de ejemplo.

**Códigos de letras.** *Gestión de identificadores de estructura › Códigos de letras*
elige cómo se escriben las letras de los identificadores de dispositivo: IEC
81346-2:2009 con una letra (`-K1` relé, `-Q1` contactor) o dos letras (`-KF1`, `-QA1`),
IEC 81346-2:2019 (`-SJ1` pulsador) o la antigua DIN 40719-2 (`-H1` luz de aviso). Los
dispositivos nuevos reciben el código de su clase (relé, contactor, fusible, motor …):
la elegida en la propiedad *Clase del código de letras* del dispositivo, si no, la del
símbolo de su función principal (un relé con contactos principales es un contactor; un
símbolo de usuario tiene la clase elegida en el editor de símbolos), si no, la del
grupo de productos de su pieza. La comprobación *Códigos de letras de los
identificadores de dispositivo* notifica los identificadores que no encajan y las
clases que el proyecto no conoce, y *Renombrar dispositivos* los renombra con todas sus
funciones (un identificador ya ocupado recibe el número siguiente). Sin elección, los
dispositivos reciben las letras de sus símbolos y no se comprueba nada. Los plugins
añaden esquemas propios, también con clases propias.

*Códigos de las clases* bajo la elección lista cada clase con las letras de sus símbolos
y su código, y allí se pueden cambiar los códigos: el esquema pasa entonces a ser el
propio del proyecto (*Códigos de letras del proyecto*), partiendo de los códigos del
esquema elegido antes; una clase sin código da a sus dispositivos las letras de sus
símbolos. Una plantilla de proyecto transmite los códigos a cada proyecto creado a partir
de ella, así una empresa conserva sus letras (`-QA1` contactor, `-KF1` relé, `-TB1`
fuente de alimentación) en su plantilla. Los dispositivos ya colocados, y los copiados
con páginas o macros de otros proyectos, conservan su identificador hasta que se
renombran. Línea de comandos: `letter_schemes`, `list_letter_classes`,
`list_letter_codes`, `set_letter_code`, `renumber_devices --letter_codes`.

**Tipos.** El aspecto tipo de la IEC 81346-1:2022 (`%`) es el tipo asignado en la
propiedad *Designación de tipo (%)* de un dispositivo, si no, el número de tipo de su
pieza: el navegador de dispositivos agrupa los dispositivos por él, y la lista de
dispositivos lo muestra en cuanto un dispositivo tiene un tipo propio. Comando
`list_type_designations`.

**Otras designaciones.** Un objeto puede tener varias designaciones de referencia, una
en cada estructura a la que pertenece. Un dispositivo conserva su identificador y
recibe las demás en su propiedad *Otras designaciones de referencia*, una por línea
(`=B2-K5`, o `=B2` donde conserva su nombre): el navegador de dispositivos lo muestra
también en esas estructuras y lo encuentra por ellas, la lista de dispositivos las
muestra, renombrar un identificador las renombra, y la comprobación notifica los
identificadores no definidos en ellas, las designaciones mal formadas y las que son el
identificador de otro dispositivo.

**Tipo de documento (`&`, IEC 61355).** Las páginas también pueden llevar un tipo de
documento, la cuarta parte de la designación de página (`=F1+MC&EFS/3`): se activa con
*Tipo de documento &* en la gestión de identificadores de estructura, donde también se
definen sus códigos, escritos o tomados de una plantilla (*Tipos de documento IEC
61355-1 (DCC, ejemplos)*); su orden es el orden de las páginas. Sirve cualquier
clasificación, DCC de IEC 61355-1, ICC de IEC/ISO 81355-1 o una lista del cliente: los
códigos son datos del proyecto. Las propiedades de la página fijan el tipo de documento
de una página. Los dispositivos no lo heredan: nombra la página en las referencias
cruzadas, los marcadores PDF, las selecciones de páginas (`&EFS` selecciona todas sus
páginas) y los cajetines (`{page.document}`, `{page.document.description}`,
`{page.designation}`). El *Árbol de páginas* de la gestión de identificadores de
estructura elige los niveles de las páginas agrupadas por estructura (p. ej. `=` → `+` →
`&`) para el navegador, la página web del servidor de proyectos, los marcadores PDF y el
índice (una columna por nivel); los números de página pueden contar por designación, de
modo que existan `&EFS/1` y `&EMA/1`, y *Ordenar páginas por designación* ordena las
páginas según ella. Comandos: `define_structure` (aspecto `document`), `set_page --document`,
`set_page_tree`, `sort_pages`.

## Referencias cruzadas en vivo

Los contactos muestran dónde está su bobina (`/3.4`), las bobinas muestran una
imagen de contactos con todos los contactos y sus posiciones, y los puntos de
interrupción remiten a sus homólogos en otras páginas. *Conexiones › Referencias
cruzadas…* fija el formato (prefijo, separador, fila, separador de fila: `/3.4`, `3-4`, `/3.4.B`, `/3.4B`), cuándo
se muestra la estructura de la página de destino (cuando difiere, siempre, nunca), cómo
se nombra la página de destino (su nombre completo, o solo su número dentro de la sección
cuando está en la sección de la página de la referencia: `/19.4` en lugar de `/1.4.19.4`
en la página `1.4.14`), a qué remiten los
puntos de interrupción (todos los demás puntos, estrella desde el primer punto, pares en
el orden del esquema o una cadena de página en página; la comprobación notifica un punto
sin pareja) y si las bobinas dibujan una imagen de contactos. Comando:
`set_cross_references`. Las listas de posiciones (informes, la vista general del PLC,
regletas de bornes) nombran siempre la página completa, igual que una referencia cuyo
nombre corto es también el nombre completo de otra página (una página `19` sin sección
junto a `1.4.19`). *Predeterminado para proyectos nuevos* bajo el ajuste de la página es
un ajuste de usuario: el nombre de página de los proyectos creados con *Nuevo proyecto*
(una plantilla de proyecto trae el suyo).

Las entradas y salidas del PLC remiten a la función principal de su tarjeta, la caja PLC
o caja negra con el mismo identificador (`/2.1`), y esa función principal las enumera,
como una función principal enumera sus contactos; los puntos sin una caja así no
remiten a nada.

Una función principal enumera sus contactos auxiliares, y su imagen de contactos los
muestra, en el orden de la definición del dispositivo: primero los contactos que definen
las plantillas de funciones de sus artículos, en su orden, luego los demás por
designación del punto de conexión, los numéricos primero (`13` antes de `43`), luego
los otros (menos caracteres primero: `A1` antes de `11a`), luego los que no tienen; los
iguales en el orden del esquema. *Mostrar solo la primera referencia cruzada de cada
tipo de representación* hace que un contacto nombre solo la primera de varias
funciones principales de su dispositivo, y una función principal solo su primera caja
de dispositivo, en lugar de la lista. Una función colocada fuera del marco de plano se
nombra solo por su página (`/3`); las referencias en ella siguen mostrando página y
columna de las funciones de dentro. *Referencias cruzadas* en *Colocación de
propiedades* de una función y en la pestaña *Dispositivo* de un dispositivo ajusta las
referencias: *Automático* como se dibujaba, *Nunca* ninguna, *Siempre* también las que
ya muestra una función del mismo dispositivo justo al lado; una función sin valor
propio toma el de su dispositivo (las propiedades `function.xref_display` y
`device.xref_display`, que también toman un valor de la definición de función o del
proyecto). *Nunca* omite también la imagen de contactos de una función principal y la
referencia cruzada de un punto de interrupción. Comandos: `set_cross_references --first_only`,
`set_properties`.

Las bobinas y los relés térmicos dibujan su imagen de contactos debajo del símbolo, a la
derecha de sus puntos de conexión, de modo que deja libres los conductores de todos los
polos. *Imagen de contactos de bobinas y relés térmicos* la desactiva; *También para
otros dispositivos con contactos auxiliares* da una también a los guardamotores, los
interruptores automáticos y las demás funciones principales, con sus contactos. *Debajo
del símbolo* o *En la parte inferior de la página* fija dónde va; un símbolo puede tener
su propia posición en *Colocación de propiedades*, y arrastrar la imagen de contactos de
un símbolo seleccionado la coloca a mano (*Restablecer* la devuelve). *Contactos con
puntos de conexión* dibuja una fila por contacto con sus puntos de conexión y su
referencia cruzada, y una fila con su propio símbolo para una función auxiliar que no es un
contacto (un disparador, un mando motorizado), que la cruz deja al bloque del identificador; *Cruz con referencias cruzadas* dibuja en su lugar la cruz clásica: un
contacto NA y un contacto NC sobre una línea (los contactos principales a su izquierda, si
los hay) y debajo las referencias cruzadas de los contactos en sus columnas, un contacto
conmutado en ambas. Comandos:
`set_cross_references --contact_image_place --contact_image_form`, `place_contact_image`.

En una cadena, un punto de interrupción saliente (su flecha apunta a la derecha o hacia
abajo) remite solo a los puntos entrantes de la página siguiente con el mismo nombre, y
un punto entrante (flecha a la izquierda o hacia arriba) solo a los puntos salientes de
la página anterior: un `+24V` que recorre muchas páginas muestra la página siguiente y la
anterior en lugar de una larga lista. Si el conductor entra por varios puntos de la
página siguiente, el punto saliente los nombra todos y cada uno remite a él. La primera
página remite hacia delante, la última hacia atrás; los puntos de una sola página
remiten entre sí.

El texto de la referencia cruzada es un patrón con marcadores, *Texto de la referencia
cruzada* en el mismo diálogo: `{ref}` la referencia como arriba (por defecto), `{page}`
y `{column}` de la contraparte, `{label}` su nombre, `{device}` la designación del
dispositivo al que el conductor llega primero desde la contraparte (un borne, un pin de
conector o un punto de conexión de un dispositivo en su página), `{device.short}` esa
designación sin la estructura igual a la del punto, `{pin}` su punto de conexión (`A1`,
el borne `3@2`, con su punto de conexión `1:a`). `{device.short}:{pin} {ref}` muestra
`-XD1:1:a /3.2`. Un marcador sin valor se lleva el texto hasta el siguiente, de modo que
un punto cuyo conductor no llega a ningún dispositivo solo muestra `/3.2`. Un punto de
interrupción puede tener un texto propio en su propiedad *Texto de la referencia
cruzada*. Comando: `set_cross_references --interruption_text`.

El nombre y la referencia cruzada de un punto de interrupción siguen a la flecha: en los
puntos horizontales, el nombre encima y la referencia cruzada debajo del conductor,
terminando en el punto de conexión, de modo que queden dentro de la página en su borde;
en los puntos verticales, junto a la flecha (la referencia cruzada bajo el nombre).
*Presentación*, en las propiedades, los pone en cambio encima, debajo, a la izquierda o
a la derecha de la flecha, para todos los puntos seleccionados a la vez (a la derecha de
una flecha hacia la derecha: en una línea tras su punta, para conductores separados
4 mm); con un solo punto seleccionado, cada texto se puede arrastrar por separado sin
mover el símbolo, y el botón de restablecer vuelve a la colocación automática. Las
posiciones se guardan con el proyecto y las usan las exportaciones PDF, SVG y DXF; la
referencia cruzada sigue siendo un enlace a su página.
Comando: `place_interruption_texts`.

Los textos pueden quedar de pie, como en los esquemas donde los puntos en los extremos de
conductores verticales se rotulan a lo largo del conductor. *Girar a lo largo de un
conductor vertical* en las propiedades lo hace para un punto vertical (la casilla está
desactivada en los puntos horizontales, cuyos textos ya siguen el conductor): el nombre y
la referencia cruzada en una línea a la derecha del conductor, leídos de abajo arriba y
partiendo del punto de conexión. Girar pone el lado en automático y descarta los textos
colocados a mano; elegir después otro lado deshace el giro. Un texto colocado a mano
tiene su propio ángulo en grados, en sentido antihorario en la página (90: de abajo
arriba), que no cambia al girar o reflejar el símbolo y que el arrastre conserva. El
comando admite `along` (true o false; exige el lado `auto`, otro lado dado con él se
rechaza, igual que un punto horizontal) y `label_angle` y `xref_angle`: sin
desplazamientos, 90 o 270 en un punto vertical coloca el texto a lo largo del conductor
como `along` (de abajo arriba o de arriba abajo), cualquier otro ángulo gira el texto
alrededor de su ancla actual, y entonces se indican también los desplazamientos
(`label_x`, `label_y`, `xref_x`, `xref_y`). La respuesta muestra el ángulo de cada texto
y si los puntos están girados. Los proyectos anteriores se cargan sin cambios: un texto
sin ángulo es horizontal.

En el editor, Ctrl + clic sigue una referencia cruzada (la tecla que abre los enlaces,
*Archivo › Ajustes › Teclas y gestos*): se abre la página indicada y, en un punto de
interrupción, su contraparte queda seleccionada y centrada. Mientras la tecla está
pulsada, el puntero es una mano sobre una referencia cruzada.

## Conectividad / potenciales

Los hilos, las piezas en T (con puntos de conexión), los bornes,
los puntos de conexión de potencial (L1, N, PE, +24V, …) y los puntos de interrupción se
evalúan en redes que abarcan varias páginas. Seleccionar un hilo resalta todo su
potencial.

## Edición

Seleccionar / seleccionar por ventana / mover con hilos que siguen y se mantienen
ortogonales, girar, reflejar, copiar / cortar / pegar (a través del portapapeles, los
dispositivos reciben identificadores nuevos; en otra página en las coordenadas de donde
se copiaron, en su propia página en el puntero), deshacer / rehacer, textos, ajuste a la
rejilla, desplazamiento y zoom. Un hilo unido a algo que se mueve conserva su dirección:
una esquina o una derivación en su extremo lejano se desliza allí a lo largo del hilo
(una derivación sobre una barra se queda en la barra); en otro caso el hilo recibe un
escalón o una ruta alrededor de lo que estorba, y un hilo que no se puede hacer
ortogonal sin tocar otra conexión queda en diagonal. Los puntos de definición de
conexión y las líneas de definición de cable se quedan sobre sus hilos salvo que se
muevan ellos mismos; una línea que no puede seguir cruzando exactamente sus hilos se
queda donde está. Con *Volver a trazar las conexiones de los elementos movidos*
(*Conexiones › Cruces de cables…*, desactivado de forma predeterminada) un hilo así se
traza de nuevo junto con las esquinas que le siguen, hasta el siguiente punto de
conexión, derivación o ramal, por el camino de menor peso: su longitud en pasos de
rejilla, 1,2 por codo y 1,5 por hilo cruzado; una conexión sin tal camino se hace
ortogonal como antes. *Listar una advertencia por línea en lugar de reconectar los
aparatos movidos* en el mismo cuadro de diálogo muestra el nivel del que procede su
valor; *Volver al nivel superior* elimina el valor del proyecto y *Usar como mi valor
predeterminado* lo escribe en el archivo de ajustes del usuario, que toma cada proyecto
sin valor propio.

Un hilo movido también sigue conectado: su extremo en un punto de conexión de un símbolo
que no se mueve recibe un tramo nuevo desde ese punto (un escalón en su lugar donde el
tramo tocaría otro punto de conexión u otro hilo), su extremo sobre un hilo pasante se
desliza a lo largo de ese hilo, y los demás hilos del punto se quedan allí; un hilo
recto conserva su dirección y cae donde se arrastró, y un hilo sujeto por ambos extremos
no se mueve a lo largo de sí mismo. Las bajadas de una barra movida la siguen solo en
sentido transversal a la barra, de modo que conservan su lugar cuando la barra se mueve
a lo largo de sí misma. *Edición › Mantener conexiones* (activado de forma
predeterminada) desactiva esto junto con el estiramiento de los hilos unidos, de modo
que la selección se mueve sola y deja sus conexiones; mantener pulsada Alt al empezar un
arrastre invierte el ajuste para ese arrastre. Para desconectar un extremo, seleccione
el hilo y arrastre el tirador cuadrado de ese extremo: solo se mueve ese extremo, se
conecta a aquello sobre lo que se suelta y el hilo sigue ortogonal. Comandos:
`move_items` (`keep_connections`), `move_wire_end`.

Ayudas de edición: *Edición › Referencia a objetos* tiene seis interruptores (extremo, punto medio, intersección, centro, perpendicular, tangente) y muestra una marca en el punto capturado; perpendicular y tangente parten del último punto; tamaños de rejilla de 1, 2, 4, 8 y 16 mm (Ver), que una página de esquema, de vista general o gráfica conserva como propio con *Mantener en esta página* o la fila *Cuadrícula* de las propiedades de la página (`set_page --grid`); en una página así, el menú *Tamaño de rejilla* cambia el tamaño de la página, un cambio que *Deshacer* revierte y que una página liberada rechaza;
los puntos de conexión y los extremos de hilo fuera de esa rejilla (dibujos importados,
cajas de dispositivo de cualquier tamaño) añaden líneas de rejilla invisibles que pasan
por ellos, de modo que el puntero se ajusta a ellos donde están más cerca que la
rejilla, los hilos pueden empezar en tales puntos y se pueden conectar cosas a tales
hilos; un símbolo que se coloca o se mueve se ajusta desde sus propios puntos de
conexión (y un hilo movido desde sus extremos), de modo que caen sobre tales líneas y la
autoconexión los une; un
campo de coordenadas en la barra de estado (`x y` desde el punto base o `@dx dy` relativo al
último punto, `@longitud<ángulo` en grados, Enter actúa como un clic de la herramienta actual, en el campo vacío termina la forma); *Inicio › Alinear*
(bordes o centros), *Distribuir* (uniformemente, en horizontal o en vertical), *Mover la
selección…* y *Copia múltiple…* (n copias a una distancia fija, identificadores y
números de borne nuevos); los extremos de hilo unidos siguen. Comandos: `align_items`,
`distribute_items`, `copy_items`. *Inicio › Traer al frente* y *Enviar al fondo* dibujan
los símbolos, textos, imágenes y formas seleccionados sobre o debajo de los demás de su
tipo (comandos `bring_to_front`, `send_to_back`).

**Coordenadas** (*Edición › Coordenadas*): *Introducir coordenadas…* (F8) abre una
pequeña ventana mientras una herramienta de colocar o dibujar, o *Fijar punto base*,
espera un punto en la página en uso: `x y` y `longitud<ángulo` parten del punto base,
`@dx dy` y `@longitud<ángulo` del último punto y `!x y` del origen de la página (siempre
en mm, también cuando la barra de estado cuenta en unidades de rejilla; grados en sentido
antihorario). Un espacio, una coma o un punto y coma separa x e y, así que los decimales
llevan punto: `12.5 7.5`. Cada punto escrito actúa como un clic, y la ventana queda
abierta mientras la herramienta espera el siguiente. Intro en el campo vacío termina un
hilo, una polilínea o un polígono; Esc cancela primero la fijación del punto base o el
hilo o la forma en curso, como en la página, y solo cierra la ventana cuando no queda nada
que cancelar. La ventana se cierra cuando termina la herramienta, tras un punto base
escrito con la herramienta de selección y cuando se trabaja en otro documento. *Fijar
punto base* (activo mientras espera; elegir una herramienta u otro documento lo termina)
toma el siguiente clic o punto escrito como punto base del panel de página, marcado en la
página con una cruz en un círculo (un `x y` escrito parte del punto base mostrado antes,
como contaba la barra de estado; `!x y` es un punto de la página). Un panel de página
tiene un punto base: fijado en otra página, se mueve allí, y un segundo panel de página
tiene el suyo. La barra de estado muestra entonces la posición del cursor en esa página
respecto a él, marcada con Δ, hasta *Restablecer punto base*. *Coordenadas en unidades de
rejilla* cuenta las coordenadas de la barra de estado en pasos de la rejilla, marcadas con
× y el tamaño de la rejilla. *Incremento* es el paso de las teclas de flecha que mueven la
selección o el cursor de teclado: el tamaño de la rejilla, salvo que se elija otro paso. El punto base, el
incremento y las unidades de rejilla pertenecen al editor, como el zoom, y no se guardan
en el proyecto; abrir o crear un proyecto olvida el punto base. F8 y la ventana actúan
para una página de la ventana principal y están desactivados mientras la página en uso
está en una ventana propia; allí, use el campo de coordenadas de la barra de estado.

**Cursor de teclado** (*Edición › Coordenadas › Cursor de teclado*, F9): un punto de la
página que mueven las teclas, dibujado como un cuadrado con cuatro brazos, distinto de la
cruz del puntero. Las teclas de flecha lo mueven el incremento. Mientras haya algo
seleccionado y el cursor esté oculto, mueven la selección como antes; si no, la primera
tecla de flecha muestra el cursor en el puntero (si no, en el último punto o en el centro
de la página), sobre los pasos del incremento desde el punto base. Mayús con una tecla de
flecha salta al siguiente punto de inserción o de elemento en esa dirección: puntos de
inserción y de conexión de los símbolos, uniones, extremos de las conexiones, textos y
los puntos de las formas, primero el más cercano a menos de 45 grados de la dirección
(Alt con una tecla de flecha sigue siendo *Vista anterior* y *Vista siguiente*). Intro
hace clic en el cursor con la herramienta en uso: selecciona, coloca un símbolo o un
texto o añade un punto a una conexión o una forma; Intro de nuevo sobre el último punto
colocado termina la conexión, la polilínea o el polígono. La barra de estado muestra la
posición del cursor respecto al punto base, y la vista sigue al cursor cuando sale del
panel de la página. Mover o pulsar el ratón sobre la página devuelve la página al
puntero; F9 muestra u oculta el cursor. Las teclas se quedan con un campo de texto que
tiene el teclado; se cambian en *Archivo › Ajustes › Teclas y gestos*.

## Textos

Textos libres con giro (0 … 359°, p. ej. para leer hacia arriba a lo largo de una
regleta de bornes), alineación a la izquierda / centrada / a la derecha, un anclaje
vertical, ajuste de línea a una anchura fijada, un factor de anchura de las letras
(0,8: rotulación estrecha; se dibuja así en pantalla y en las exportaciones SVG, PDF y
DXF / DWG), negrita / cursiva / subrayado, un borde y un fondo opaco, y un hipervínculo
(Ctrl + clic lo abre; se puede pulsar en la exportación PDF y SVG). Un doble clic en un
texto libre lo edita en la página: Intro o un clic al lado conserva el texto (un paso de
deshacer), Mayús + Intro parte la línea, Esc lo deja como estaba. Los **textos
especiales** muestran propiedades del proyecto y de la página en cualquier lugar de una
página: los marcadores de posición como `{page}`, `{project}` o `{prop:Name}` (los
mismos que en los cajetines, Insertar › Texto especial) se rellenan cuando se dibuja la
página. Un **texto de función de camino** (Insertar › Texto de función de camino) es el
texto de función de todas las funciones de su columna que no tienen uno propio; lo usan
la lista de dispositivos y los diagramas de bornes, de conectores y de PLC. Los textos
giran con una selección girada; la importación DXF / DWG conserva el giro y la
alineación de los textos. Línea de comandos /
MCP: `add_text`, `update_text`.

## Gráficos del esquema

Líneas, rectángulos, círculos, elipses, arcos, sectores (*Insertar › Gráficos › Sector*:
centro, punto inicial y punto final, cerrado por los dos radios), polilíneas,
polígonos, splines (*Insertar › Gráficos › Spline*: una curva suave que pasa por los puntos
pulsados, una curva de Catmull-Rom centrípeta, abierta o cerrada con *Curva cerrada* en sus
propiedades; curvas de Bézier en la exportación PDF y SVG, una polilínea a lo largo de la
curva en la exportación DXF y DWG) (grosor, color, discontinuo, relleno), cotas (alineadas / horizontales /
verticales, escala, unidad), imágenes PNG / JPEG (también en la exportación PDF y SVG).
**Capas** (navegador › Capas): visible, bloqueada, impresa, color, tipo de línea, grosor, altura de texto,
negrita / cursiva, transparencia y nombre del estilo de trazado; los elementos nuevos van a la capa
predeterminada de su tipo; exportación DXF / DWG por capa. *Subir* y *Bajar* cambian el orden de la lista (comando
`move_layer`; renombrar y eliminar son `rename_layer` y `remove_layer`); el orden solo sirve para
mostrarlas y no cambia lo que se dibuja encima. *Exportar…* e *Importar…* del panel Capas llevan las capas con sus ajustes a
otros proyectos como esquema de ajustes (el esquema completo también las incluye).

**Extremos en flecha:** las líneas, arcos, polilíneas y splines abiertos llevan una punta
de flecha al inicio y al final (*Flecha al inicio* y *Flecha al final* en sus propiedades:
sin flecha, flecha abierta, cerrada o rellena; línea de comandos / MCP: `set_shape_arrows`).
La punta crece con el grosor de la línea (2,5 mm de largo, diez veces el grosor de las
líneas más anchas), sigue una curva y se dibuja igual en pantalla y en la exportación PDF,
SVG y DXF / DWG; la línea termina en la base de una punta cerrada o rellena.

**Tipos de línea:** además de las líneas incluidas continua, discontinua, de trazo y punto,
punteada y de trazo y dos puntos, un proyecto tiene una **tabla de tipos de línea** (panel
Capas, *Tipos de línea*; línea de comandos / MCP: `list_line_types`, `set_line_type`,
`remove_line_type`). Una entrada tiene un patrón en mm (por encima de 0 un trazo, por debajo
de 0 un hueco, 0 un punto, p. ej. `6 -1.2 0.4 -1.2`), una longitud de patrón que lo estira,
un índice de color (color de AutoCAD de 1 a 255) para las líneas sin color propio y una
proyección: de nuevo en cada esquina o seguido a lo largo de todo el contorno (las curvas
siempre siguen). Una forma toma un tipo de línea y su propia longitud de patrón en sus
propiedades (*Tipo de línea*, *Longitud del patrón*; `set_shape_line_type`), una capa en el
panel Capas (`set_layer_line_type`). Los patrones se dibujan como trazos, igual en pantalla y
en la exportación PDF, SVG y DXF / DWG. Los proyectos sin la tabla se escriben como antes;
las versiones anteriores dibujan una línea así discontinua.

**Tabla de segmentos:** las propiedades de una línea, polilínea, polígono, spline,
rectángulo, círculo, elipse, arco o sector listan sus puntos con sus coordenadas (desde el
punto base de la página si hay uno) y los tramos rectos entre ellos con su longitud y su
ángulo, todos editables: una longitud o un ángulo escrito mueve el punto final de su tramo,
el centro mueve toda la forma, una esquina de un rectángulo conserva la esquina opuesta. Los
puntos de polilíneas, polígonos y splines se insertan en el centro de un tramo y se eliminan
allí. Los arcos y los sectores toman un *Ángulo inicial* y un *Ángulo final* escritos; los
ángulos cuentan en sentido antihorario desde 0 hacia la derecha. Línea de comandos / MCP:
`get_shape_segments`, `set_shape_point`, `set_shape_segment`, `set_arc_angles`,
`insert_shape_point` y `remove_shape_point`.

Un elemento seleccionado muestra **tiradores** que cambian su tamaño o su forma al
arrastrarlos, sobre la rejilla: las esquinas y los centros de los bordes de rectángulos,
elipses, recuadros de estructura y cajas de dispositivo, las esquinas de las imágenes (se
mantiene la relación de aspecto), los extremos y vértices de líneas, polilíneas, polígonos
y cotas, los puntos por los que pasa una spline, cuatro puntos de un círculo para su radio y ambos extremos de un arco o de un sector. Un
**tirador de giro** redondo sobre una forma, imagen o texto seleccionado lo gira
alrededor de su centro, en pasos de 15° (1° con Alt pulsada), con el ángulo junto al
puntero; los rectángulos, elipses e imágenes guardan el ángulo (*Rotación* en sus
propiedades) y sus tiradores lo siguen, las demás formas giran sus puntos. Las
propiedades de una forma muestran su tamaño: el ancho y el alto de rectángulos y elipses,
la longitud de las líneas y el radio de los círculos, arcos y sectores se escriben, el tamaño y la longitud
del contorno de las demás se muestran. La **escala** de una página (propiedades de la
página, `set_page scale`, 1 : 50 es 50) es la longitud real por milímetro en la página:
los tamaños de las formas se muestran en ella y las cotas nuevas miden en ella, para
planos de implantación y planos de planta sencillos dibujados a escala.

Línea de comandos / MCP: `add_shape` dibuja una línea, un rectángulo, un círculo, una
elipse, un arco, un sector, una polilínea o un polígono con sus puntos, tipo de línea
(continuo o discontinuo), grosor de línea, color, relleno y capa, y devuelve su ID;
`update_shape` cambia sus puntos y su pluma. `spline` convierte una polilínea o un polígono
en la curva suave que pasa por sus puntos. Una forma se dibuja en trazo y punto en una
capa de ese tipo de línea.

## Cruces de hilos y conexiones en T

Los hilos que se cruzan sin conexión se dibujan como un cruce simple, o el hilo vertical
(u horizontal) salta sobre el otro con un **arco**, un **puente** cuadrado o una
**separación**; los saltos cercanos en un hilo se convierten en uno. Las conexiones en T
muestran un **punto**, un **punto grande** o **ningún punto** (una T simple); una
conexión de cuatro o más hilos conserva siempre su punto, para que nunca parezca un
cruce. *Conexiones › Cruces de cables…* fija ambos con una vista previa; el ajuste se
guarda con el proyecto y en los esquemas de ajustes y se aplica por igual al lienzo y a
la exportación PDF, SVG y DXF. Línea de comandos / MCP:
`wire_settings` (`jump`: none, arc, bridge, gap; `jump_wire`: vertical, horizontal;
`tee`: dot, large_dot, none; `reroute`; `source_by`: placement, tag_order). El mismo
diálogo fija qué extremo de una conexión es su origen ([Origen y
destino](connections.md#origen-y-destino)).

Un hilo que termina en el punto de conexión de un dispositivo pertenece a ese punto: un
hilo que pasa por encima del punto no está conectado allí (ninguna conexión en T, ningún
punto), salvo que un símbolo de conexión los una. Un hilo trazado desde un borne cuyo
punto de conexión está sobre un hilo que pasa queda, por tanto, separado de ese hilo.

## Trazado

La autoconexión dibuja hilos entre puntos de conexión libres enfrentados cuando se
colocan o se mueven símbolos; mientras un símbolo se coloca o se mueve con el ratón,
unas tenues líneas de puntos muestran los hilos que dibujaría; la herramienta de hilos
puede trazar rodeando símbolos y otros hilos
(A); los tramos de hilo colineales se pueden unir. También como comandos `route` /
`autoconnect`.

## Colocación de propiedades

Arrastre el bloque de identificador de un símbolo seleccionado; coloque junto a él otras
propiedades del dispositivo (descripción, número de artículo / de tipo, fabricante,
designación, puntos de conexión, estructura).

Las designaciones de los puntos de conexión se colocan junto al trazo de su punto de
conexión, desplazadas a lo largo de él, a su otro lado o fuera, junto al hilo, donde
estorban los gráficos del símbolo, los hilos, los símbolos cercanos o los demás textos
del símbolo. Arrastre una de un símbolo seleccionado para colocarla a mano, o elija
izquierda, derecha, arriba o abajo para cada una en *Colocación de propiedades*;
*Restablecer* la devuelve a la colocación automática. La colocación gira y se refleja
con el símbolo y nunca mueve el punto de conexión. Comando:
`place_pin_label`. La designación de un símbolo con un único punto de conexión (como un
punto de conexión del dispositivo) se arrastra libremente y conserva su alineación.

Un símbolo propio puede indicar el lado en que se prueba primero cada designación:
seleccione un punto de conexión en el editor de símbolos y elija *Lado de la designación*.
Dé el mismo lado a los puntos de conexión superiores de un interruptor tetrapolar, y 1, 3, 5
y 7 quedan en una fila donde, si no, algo apartaría a uno de ellos. El lado gira y se
refleja con cada símbolo colocado; los textos o hilos que estorban siguen desplazando una
designación, y un lado elegido en un símbolo colocado tiene prioridad. Comando:
`set_pin_designation_side`.

Cada punto de conexión de una función colocada tiene un identificador estable que conserva
cuando el símbolo se sustituye por otro, cuando su símbolo de biblioteca gana o pierde
puntos de conexión y cuando el proyecto se guarda y se vuelve a abrir (un símbolo de
biblioteca mantiene cada punto en el pin de su designación); un punto que el nuevo símbolo
no tiene se elimina, una sustitución del símbolo lo notifica, y su identificador no se
vuelve a asignar.
Un punto lleva además atributos lógicos: su designación, una descripción, su tipo
(eléctrico, fluido o interno, según el símbolo), el tipo de señal y de potencial, la
dirección (in, out, both, none), la terminación, cuántas conexiones admite, los tipos de
puente que acepta, la transferencia de potencial y el tipo de puerto fluido. Los formatos
los leen como propiedades de `connection_points` (por ejemplo `id` o `direction`).
Comandos: `list_points`, `set_point_property`, `reset_point_property`.

Colocado automáticamente, el bloque de identificador queda a la izquierda de un símbolo
vertical y encima de uno horizontal. Donde allí chocaría con un símbolo vecino, pasa al
otro lado, encima o debajo, lo primero que quede libre de símbolos y de hilos con todas
sus líneas, incluidas las referencias cruzadas. El identificador de
una función situada justo al lado de otra del mismo dispositivo en la misma fila (como
los descargadores de sobretensiones dibujados polo a polo) se muestra una vez, en la
primera de ellas, como el identificador de regleta de una fila de bornes y el
identificador de conector de una fila de clavijas y casquillos; lo mismo las
referencias cruzadas que la primera también muestra (un contacto principal junto a un
contacto auxiliar conserva las suyas). Un bloque de identificador colocado a mano se
queda donde está.

Las entradas y salidas del PLC escriben el identificador de su tarjeta y su dirección en
campos propios; su bloque de identificador contiene su texto de función y se coloca, se
arrastra y se ajusta en *Colocación de propiedades* (*Presentación* en las propiedades)
como el de los demás símbolos.

## Modo de texto

*Edición › Modo de texto* (Mayús + T) muestra cada texto de los símbolos y conexiones
seleccionados en un marco discontinuo: el bloque de identificación, las propiedades colocadas, las designaciones de
los puntos de conexión, los textos de los puntos de interrupción, la imagen de contactos, los textos que el propio símbolo escribe de su aparato (número e identificador de regleta de un borne, designación; solo lo que se cambia queda definido por el usuario en este símbolo, el resto sigue al símbolo),
las etiquetas colocadas de las conexiones (número, color, sección, núcleo, cable) y los
textos de los núcleos. Un campo sin valor también tiene marco y muestra su nombre en gris encima;
un clic en él escribe su valor en el sitio, un doble clic lo hace en cualquier campo con un
valor propio. Un clic da a un campo un asa: al arrastrarlo, la línea base de su primera línea cae en la rejilla de la página (Alt: libremente; con un texto inclinado la rejilla gira con él, de modo que los textos con el mismo ángulo quedan alineados),
gírelo con su asa de giro (como el asa de un símbolo: pasos de 15°, 1° con Alt pulsada), estreche o ensanche su
cuadro con las asas laterales, y el texto se ajusta al cuadro. La barra inferior fija la
altura del texto, negrita y cursiva, la alineación, el ángulo, la capa y el ancho del
cuadro, en la medida en que el texto los tenga, y *Restablecer* lo devuelve a su posición
automática. Ctrl + clic en otro símbolo o conexión muestra también sus textos. Ctrl + clic o un marco da un asa a varios campos, que se mueven y se formatean
juntos; las flechas los mueven para que la línea base de la primera línea caiga en la
siguiente línea de la rejilla, Alt + flecha en 0,1 mm; Ctrl + A da un asa a todos los textos mostrados que tienen un valor y, se agarre donde se agarre el grupo, el primer texto del objeto seleccionado primero es el que cae en la rejilla; *Aplicar a la selección* en la barra da a cada objeto seleccionado con el mismo símbolo los lugares y ajustes de todos los textos del objeto seleccionado primero; Tab y Mayús + Tab pasan el asa al texto siguiente y al anterior en orden de
lectura. Mientras se arrastran textos, una línea fina lleva de cada uno a su símbolo o
conexión: una etiqueta colocada de una conexión va al centro de la conexión recta de su
conexión más cercana al punto donde se suelta, también a otra conexión de la misma conexión.
Un clic en otro símbolo u otra conexión muestra sus textos en su lugar, un clic junto a
todos los objetos ninguno. El modo de texto se activa y se desactiva: empieza también sin
selección y sigue activo hasta que Esc o *Edición › Modo de texto* lo termina (otra
herramienta también lo termina). Las posiciones se guardan con
el proyecto, así que toda impresión y toda exportación las muestran.

Varios campos con asa tienen un marco común. Se mueven juntos y el texto agarrado cae en la
rejilla; el asa de giro de ese marco los gira como grupo alrededor de su centro, mientras que el
ángulo de la barra gira cada uno sobre su propio sitio;
reciben el mismo ancho de cuadro y el mismo ajuste de la barra juntos; un clic en uno de
ellos conserva los demás y le pone las asas. El bloque de identificación tiene su propia
altura de texto (las demás líneas en proporción), negrita y cursiva, alineación, ángulo y
ancho de cuadro, y cada exportación lo dibuja así. *Descartar* devuelve los textos con asa
a como estaban al empezar el modo de texto (o cuando su símbolo o conexión se unió a él);
*Restablecer* los lleva a su posición y ajustes automáticos.

El modo de texto funciona también en la vista frontal de la disposición del armario
(*Edición › Modo de texto*, Mayús + T, o *Modo de texto* en el menú contextual de la
selección): enmarca los rótulos de los elementos seleccionados, luego del elemento
pulsado (la identificación de un
aparato, la sección y la longitud de corte de un carril, canal o barra, el número de
artículo de un accesorio), que se arrastran en la rejilla de la disposición, se giran, se
dimensionan, reciben un ancho de cuadro, se formatean, se descartan y se restablecen del
mismo modo; las páginas de la disposición los dibujan así.

Las demás vistas dibujadas tienen el mismo modo de texto, con un botón *Modo de texto*
propio o Mayús + T sobre el dibujo: el editor de símbolos (los textos, campos y bloques de
atributos del símbolo: lugar, altura, alineación y ángulo), el editor de cajetines (los
textos del cajetín, fijos y con marcadores: lugar, altura, negrita, cursiva, alineación y
ángulo) y el plano de la instalación del cableado de campo (los nombres de los contornos y
tramos y las identificaciones de las posiciones: lugar, altura, negrita, cursiva y ángulo,
la altura en metros de la instalación). Marcos, asas, pasos de giro, la barra, Ctrl + clic,
el marco alrededor de varios, Tab, las flechas y *Descartar* actúan como arriba; los textos
de un símbolo y de un cajetín no tienen lugar automático, por eso su barra no tiene
*Restablecer*. Las filas de un bloque de atributos girado siguen sucediéndose a través de su
texto.

En la planta de un local, *Edición › Modo de texto* (Mayús + T) enmarca los números y
longitudes de las paredes y tabiques, los nombres de los armarios que hay en él y las
identificaciones de las piezas sobre su suelo: lugar, altura, negrita, cursiva y ángulo, con
*Descartar* y *Restablecer*. Un texto con altura fijada la conserva en mm del local; los
demás quedan igual de altos en pantalla con cualquier zoom.

## Buscar

**Buscar** (*Inicio › Buscar…*, `Ctrl+F`): busca en todo el proyecto (nombres y
descripciones de páginas, identificadores de dispositivo, textos de función, textos
libres, números de hilo, bornes y pines, cables, números de artículo, descripciones)
con opciones de mayúsculas y de palabra completa, salta a los resultados y reemplaza
texto en los textos libres, los textos de función y las descripciones (las páginas
liberadas se quedan como están). Comandos: `find`, `replace_text`.

## Navegadores

Páginas (opcionalmente agrupadas por estructura con las descripciones de la
gestión de identificadores de estructura), dispositivos (seleccionar en la página,
colocar más funciones, renombrar), conexiones (filtrar, mostrar, seleccionar, añadir una
definición de conexión), cables (conductores en su orden con sus hilos, *Subir* / *Bajar*, definiciones de cable,
dibujar una definición de cable), capas y la comprobación.
La pestaña *No colocados* lista lo que los datos del proyecto tienen y el esquema no:
los canales de las tarjetas de PLC con descripción de dispositivo que no tienen símbolo
de entrada / salida (con su dirección), las funciones de los artículos asignados que
ningún símbolo usa (bobinas, contactos con sus designaciones) y los potenciales
definidos en el proyecto que ningún punto de conexión de potencial lleva todavía;
arrastre uno a la página (o haga clic en él y después en la página) para colocarlo con
identificador, dirección y designaciones. Comando:
`list_unplaced`.

El comando `list_placements` enumera dónde aparece un dispositivo: sus símbolos en las
páginas y sus elementos en el diseño del armario, cada uno con su tipo de representación
(`multi_line`, `single_line`, `overview`, `pid`, `fluid`, `graphics`, `panel_2d`), su
posición y si se evalúan sus puntos de conexión (`analysed`); un dispositivo que no está
colocado en ninguna parte tiene una lista vacía.

## Idiomas

Inglés, alemán, francés, español, portugués (Brasil), italiano, neerlandés,
polaco, checo, ruso, ucraniano, turco, sueco, danés, finés, húngaro, rumano,
chino (simplificado), japonés y coreano (*Ver › Idioma*; el editor y el gestor de
artículos recuerdan la elección y se inician en el idioma del sistema / navegador si es
compatible). El chino, el japonés y el coreano vienen con fuentes incluidas (subconjuntos
de Noto Sans SC / JP / KR); los textos del proyecto en estas escrituras usan además las
fuentes CJK del sistema en el escritorio, en pantalla y en las exportaciones PDF
(incrustadas como subconjunto).

## Textos del proyecto en varios idiomas

Los textos de función, las descripciones de páginas, los textos
libres y las descripciones se escriben en un idioma de origen; el diccionario de
traducción del proyecto (*Datos de proyecto › Idiomas del proyecto…*) los traduce línea
a línea a cualquier número de idiomas de destino, con exportación / importación CSV para
traductores y una comprobación de textos sin traducir. *Datos de proyecto › Exportar
como PDF en idioma* (línea de comandos: `export` con `language`) emite la documentación
por idioma – los textos del proyecto a partir del diccionario, los informes y los
cajetines en ese idioma (inglés, alemán, francés, español; los demás idiomas reciben
los encabezados de informe en inglés).

## Plantillas de proyecto

**Plantillas de proyecto** (en el espíritu de los proyectos básicos de EPLAN):
*Archivo › Nuevo › Nuevo proyecto desde plantilla* parte de una plantilla integrada
(proyecto IEC 60204-1 vacío; máquina con portada, índice de contenido, páginas de
esquema estructuradas y páginas de informe; cuadro de distribución con vista general
unifilar e informes de climatización y de cortocircuito) o de cualquier archivo de
proyecto; *Guardar como plantilla de proyecto…* escribe el proyecto actual sin
revisiones, puntos de control, comentarios, marcas de cableado ni mensajes de comprobación
aceptados. Línea de comandos: `new_project --template Machine` (o un archivo);
`new_project --example <name>` parte de un
[proyecto de ejemplo](../../../README.md#example-projects).

Las **plantillas paramétricas** piden valores al iniciar un proyecto a partir de ellas y
calculan otros con fórmulas: las incluidas *Arrancador directo de motor*, *Arrancador
estrella-triángulo de motor* y *Arrancador inversor de motor* piden la máquina
accionada, la potencia asignada, la tensión de red, cos phi, el rendimiento y si se
añaden las páginas de informe, y dimensionan el arrancador a partir de ellos – corriente
asignada (7,5 kW a 400 V: 14,6 A), rango de ajuste del guardamotor (10 - 16 A),
contactores (AC-3), sección del circuito del motor y los artículos del catálogo
integrado. Los valores rellenan los marcadores `{NAME}` en los textos del proyecto
(identificadores, textos de función, textos, datos de equipo, números de artículo,
descripciones de página); una página con una condición (`REPORTS=yes`, escrita como en
el configurador) se omite cuando no se cumple. Una fórmula conoce números, `"textos"`,
los nombres de los parámetros y de las fórmulas anteriores, `+ - * / ^`, comparaciones,
`&` (une textos) y `sqrt`, `abs`, `round`, `ceil`, `floor`, `min`, `max`, `if` y
`step(x, límite, valor, …, si no)`, el valor del primer límite que `x` no supera.

El panel *Datos maestros › Parámetros de plantilla* muestra el proyecto abierto como
plantilla: nombre, descripción, parámetros (etiqueta, unidad, valor por defecto,
opciones), fórmulas con sus valores y la condición de cada página. *Guardar como
plantilla de proyecto…* guarda el proyecto en la **carpeta de plantillas**
(`OpenECraft/data/templates` en la carpeta de datos del usuario, o la carpeta de
`OPENECRAFT_TEMPLATES`; en el navegador, el almacenamiento del editor), donde también la
encuentra la línea de comandos, y *Exportar como archivo…* escribe un archivo de
plantilla para pasar. Las plantillas de la carpeta aparecen junto a las incluidas en
*Nuevo proyecto desde plantilla*; una con el nombre de una plantilla incluida ocupa su
lugar, así se amplía una plantilla incluida cambiándola (*Editar plantilla* en el menú
de su mosaico abre la propia plantilla) y guardándola con su nombre. Línea de comandos:
`list_project_templates`, `template_values`, `new_project --template "Motor starter
direct on line" --values '{"POWER_KW": 7.5}'`, `new_project --edit`,
`save_project_template`, `delete_project_template` y los comandos `get_template`,
`set_template`, `set_template_parameter`, `set_template_formula`,
`remove_template_parameter` y `set_page --condition`.

**Crear, abrir y copiar proyectos:** un proyecto creado a partir de una plantilla pide su
nombre, su creador y su fecha, rellenados con el creador de la plantilla (si no, el
nombre del usuario) y la fecha de hoy; en blanco, el nombre es *Nuevo proyecto* (o el que
calcula una plantilla con parámetros), el creador el de la plantilla y la fecha la de
hoy; las plantillas usadas últimamente van primero. Un archivo o una carpeta de proyecto
que se suelta sobre una ventana sustituye el proyecto de esa ventana. En el navegador
solo se pueden soltar archivos (una carpeta se abre con *Archivo › Abrir*), y *Guardar*
vuelve a descargar un proyecto soltado en lugar de escribir el archivo. En Linux, soltar
requiere X11 o XWayland hasta que la biblioteca de ventanas lo admita en Wayland: inicie
el programa sin `WAYLAND_DISPLAY` (`env -u WAYLAND_DISPLAY openecraft`), el Flatpak con
`flatpak run --nosocket=wayland --socket=x11 io.github.nilres.OpenECraft`; *Archivo › Abrir* funciona en todas partes. Los proyectos recientes de
*Archivo › Abrir* (agrupados por ese día) y de la página de bienvenida muestran el día en que cada uno se abrió por
última vez y cómo está guardado (carpeta de proyecto, archivo de proyecto, proyecto
dividido, archivo comprimido); la estrella fija uno al principio de la lista. *Archivo ›
Copiar proyecto…* guarda una copia con otro nombre con lo que debe contener: el proyecto
completo, el proyecto completo sin informes, solo los datos de cabecera (propiedades,
ajustes, formularios, símbolos y artículos, una página vacía) o los datos de cabecera y
páginas interactivas (sin páginas de informe, patrones de taladrado ni vistas del modelo).
Una copia que deja fuera páginas de un subproyecto ya no es un subproyecto. La copia de
una carpeta de proyecto conserva sus modelos (y la del proyecto completo, su historial).
La base de datos de proyectos copia del mismo modo los proyectos seleccionados en una
carpeta; línea de comandos: `copy_project`. Un nombre de proyecto puede contener
cualquier carácter; un archivo nombrado según él recibe `_` en lugar de los caracteres que
rechazan los sistemas de archivos y de `;` (`\ / : * ? " < > | ;`), y la línea de
comandos rechaza un nombre dado al archivo de una copia que contenga alguno, con la lista
de esos caracteres. No se sobrescribe nada.

## Almacenamiento

Archivos de proyecto JSON (`.oec`); el proyecto actual y la base de datos de
artículos se guardan además automáticamente (comprimidos) en la carpeta de datos de la
aplicación en el escritorio y en IndexedDB en el navegador, cuyo almacenamiento local
solo admite unos 5 MB (hasta que la primera escritura en IndexedDB tiene éxito se
conservan también en el almacenamiento local).
