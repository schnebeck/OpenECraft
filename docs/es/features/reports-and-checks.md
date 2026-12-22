# Informes, formularios y la comprobación del proyecto

Informes como ventanas, CSV / Excel o páginas de informe vivas, cajetines y formularios de informe (también gráficos y formularios dibujados propios), y la comprobación del proyecto con su gestión de mensajes.

## Informes

Índice de contenido, lista de dispositivos, lista de materiales (con artículos y
precios), diagrama de bornes, lista de conexiones, lista de asignación PLC, resumen de
potenciales, resumen de cables, diagrama de cables – en una ventana,
como exportación CSV, o insertados como páginas de informe vivas.

El filtro del panel *Informes* encuentra un informe por su título, su nombre o las
normas que sigue, sin distinguir mayúsculas, espacios ni guiones: `VDE 0100 600`,
`0100-600` o `IEC 60364-6` encuentran los tres informes de inspección y ensayo,
`ISO 13849` las funciones de seguridad, `60909` el informe de cortocircuito
(`list_reports` con `search` en la línea de comandos).

La lista de dispositivos y la leyenda del armario muestran el fabricante, el número de
tipo y el número de pedido de los artículos de un dispositivo (columnas *Fabricante*,
*Número de tipo*, *Número de pedido*, mostradas cuando un artículo listado tiene un
valor). Un dispositivo con varios artículos tiene una fila por artículo: sus propios
valores en la primera fila, la identificación del dispositivo en cada fila, para que
filtros y orden mantengan los artículos con su dispositivo; un formulario de informe con
*Dejar en blanco los valores repetidos de la primera columna* muestra la identificación
solo una vez.

**Identificadores de estructura, totales de cables y canaletas**: el *Resumen de
identificadores de estructura* lista cada identificador de la gestión de identificadores
de estructura y cada código de los aspectos de página (`=POWER`, `+CAB1`, `&EFS` …) con
su descripción y el número de páginas y dispositivos que lo llevan, los niveles del árbol
de páginas primero: la leyenda al principio de la documentación. *Totales de cables por
tipo* suma las longitudes de cable por artículo (los cables sin artículo por tipo,
núcleos y sección) con una fila de total; los cables sin longitud añaden `+ ?`.
*Totales de canaletas y carriles (barras)* suma las longitudes de corte de las canaletas
y los carriles de montaje de todas las envolventes por artículo y da las barras que hay
que pedir: de la longitud en los datos del artículo `Stock length: 2000 mm`, si no de la
longitud de un artículo vendido por piezas, si no de la regla de montaje *Longitud de
stock*; las piezas se cortan de las barras de la más larga a la más corta, una pieza más
larga que una barra ocupa barras enteras. Con la regla de montaje *Sistemas de pletinas
en los totales de canaletas y carriles* (`panel_rules --busbars_in_totals true`) figuran
también los sistemas de pletinas. Los formularios de informe los filtran por
cualquier columna, p. ej. un aspecto (`report --kind structure_overview`, `cable_totals`,
`ducts_rails_totals` en la línea de comandos).

**Pletinas de cobre**: el informe *Pletinas de cobre* (`copper_bars`) lista las pletinas
de cobre dobladas y taladradas de la distribución (`add_copper_bar`) con su perfil, su
número, su longitud desarrollada, el número de pliegues, taladros y agujeros rasgados, y
sus problemas. En una página de informe es un dibujo para el taller, dos pletinas por
página: de cada pletina su desarrollo con el contorno, las líneas de pliegue, los
taladros y agujeros rasgados con sus tamaños, acotados desde el inicio de la pletina y
desde su borde inferior, la forma doblada con la longitud exterior de cada tramo, y los pliegues con su ángulo, su sentido
(hacia arriba o abajo, de canto hacia el borde superior o inferior), su radio y su
posición en el orden en que se hacen; un formulario de informe sin *graphic* muestra la
lista en su lugar. La página figura en las exportaciones PDF y DXF como toda página de
informe.

El cable vendido por metros necesita una longitud positiva para su cantidad de material.
Una longitud que falta se muestra como `?`; si otros cables de ese artículo tienen
longitudes, la fila muestra la cantidad conocida más `?`. Los precios y la suma del
informe indican también la parte desconocida. La comprobación de cables nombra cada
cable por metros que necesita una longitud. El cable contado por piezas conserva su
cantidad de una pieza cuando no se indica longitud.

Los artículos de cable pueden indicar `Outer diameter: 6.3 mm` en sus datos técnicos.
Seleccionar el artículo aplica esta dimensión al tendido; un artículo sin una dimensión
válida vuelve a la estimación a partir de sus conductores y su sección.
`apply_cable_part` expone la misma operación de catálogo a través del registro de
comandos compartido.
El selector de cables incluye los artículos locales del proyecto además del catálogo
configurado; los metadatos y las clasificaciones locales tienen prioridad para los
números de artículo repetidos. `list_cable_parts` expone las opciones del proyecto y las
integradas a los plugins y a CLI/MCP.

**Resumen de los cuadros de distribución** (informe *Resumen de los cuadros de
distribución*, `board_overview`): cuadro por cuadro – el armario en el que está
colocado un dispositivo, si no la ubicación de su identificador (`+UV1`) – cada
dispositivo de protección alimentado por la red, cada diferencial y protector contra
sobretensiones, los interruptores principales e interruptores en la red del cuadro,
como árbol: cada dispositivo bajo el que lo alimenta en el mismo cuadro (los
automáticos bajo su interruptor diferencial), en el orden del esquema, para ver qué
corta la apertura de un diferencial; en la página, dibujado con líneas de rama en rama,
las referencias justo después de las líneas. Un dispositivo que no está en ningún armario pertenece al cuadro
de los dispositivos de la misma función y ubicación que sí lo están. Cada fila indica la clase (interruptor
automático, fusible, guardamotor, interruptor diferencial combinado para un automático
con función diferencial en su artículo o con la definición de función de un interruptor
diferencial combinado, también en un símbolo propio, detector de arco eléctrico (AFDD) por los datos técnicos
`Arc fault detection: yes` de su artículo (p. ej. `GEN.AFDD-MCB-1PN-B16`, un interruptor
automático con detección de arco; `no` prevalece sobre la descripción) o, para
artículos sin ellos, `AFDD` / `arc fault` en la descripción o los datos técnicos, interruptor diferencial, protector contra
sobretensiones, interruptor principal, interruptor), el tipo (`B 16 A`,
`40 A RCD 30 mA`, el *Tipo de protección contra sobretensiones*), las fases, el
diferencial que lo protege, el texto de función (*Reserva* cuando no hay nada
conectado detrás; sin texto, lo que alimenta: `Toma de corriente: -XD1 – -XD5`), las
salas de su circuito, los cables que salen del cuadro con su tipo y dónde está
dibujado (un clic en el panel *Informes* lleva allí). En las propiedades del
dispositivo (pestaña *Dispositivo*), *Resumen de los cuadros de distribución* añade
con *Mostrar* cualquier otro dispositivo que se maniobra en un cuadro (p. ej. un
temporizador de escalera) y quita uno con *Ocultar*; con *Automático* decide el
artículo: sus datos técnicos `Distribution board overview: Show` o `Hide`, si no sus
funciones (aparatos de protección, diferenciales y protectores contra sobretensiones,
interruptores en la acometida de un cuadro).

**Páginas de informe** (*Propiedades de la página* de una página de informe,
`set_report_page`): los grupos mostrados – cuadros, regletas, cables … de la primera
columna, marcados uno a uno o con un patrón (`+UV1`, `-X*`) –, las columnas mostradas
(una casilla por columna), los aspectos de los identificadores (*Identificadores mostrados como*:
identificador completo, ubicación y dispositivo …), el árbol de un informe que lo tiene
(*Como árbol*) y la forma gráfica o la tabla; estos ajustes son propios de la página, también en las
páginas de un bloque de informes. *Forma* va primero: con el gráfico solo se ofrecen las
columnas que puede omitir (en el plano de bornes, el potencial, el texto de
función y la ubicación), y las ocultas faltan también en el gráfico. Los textos demasiado largos para su columna se parten
(hasta tres líneas). *Continuar en las
páginas siguientes* (`continue_report_page`) añade tras la página páginas para las
filas que no caben y las quita cuando hay menos filas (la página se convierte en un
bloque de informes que sigue el proyecto); *Cada grupo en sus propias páginas* da a
cada cuadro o regleta sus propias páginas, que se activa y desactiva en las propiedades
de cualquiera de sus páginas (`set_report_page per_group= follow=`). Un bloque así se
actualiza tras cada cambio, los demás bloques de informes con *Sigue el proyecto*
también. Sus páginas se quedan donde se han movido (p. ej. la página de un cuadro en la
sección de su planta); las páginas nuevas siguen a la página anterior.

**Bloques de informes por nivel de estructura**: la función (`=`) y la ubicación (`+`)
que un bloque de informes da a sus páginas lo sitúan en la estructura.
`list_report_tree` lista los bloques como árbol por estos niveles (primero los niveles
de función, `=A1` encima de `=A1.P2`, luego las ubicaciones, en el orden de la gestión
de estructura) con sus páginas; las páginas fijas de otro proyecto se marcan `frozen`,
las de un bloque que este proyecto no tiene se sitúan en el nivel de su propia
estructura. `update_report_level` genera de nuevo las páginas de los bloques de un
nivel y de los niveles inferiores (`--function A1`: `=A1` y `=A1.P2`, no `=A10`;
`--location` lo acota, ninguno de los dos: todo el proyecto); los demás bloques
conservan sus páginas y las páginas fijas se quedan como están. `delete_report_level`
elimina los bloques de un nivel con las páginas que generaron (`remove_report_block`
quita un bloque y conserva sus páginas); una página bloqueada o protegida lo impide.
Cada uno es un paso de deshacer. El panel *Bloques de informes* muestra el mismo árbol,
un bloque con el número de sus páginas y de las congeladas, y cada nivel tiene botones
para generar de nuevo sus bloques y para eliminarlos.

## Formularios

Los cajetines son listas de líneas, rectángulos, textos con marcadores de posición
(`{project}`, `{page}`, `{sheet}`, `{page.previous}` / `{page.next}`, `{rev.date}`,
tablas de revisiones con `{rev.1.name}`, `{rev.2.name}` …, propiedades de usuario
`{prop:Name}` …) e imágenes, editados en el editor de cajetines y compartidos como
archivos; uno por proyecto con una sustitución por página (integrados: Standard,
Compact, None). Los textos pueden estar en negrita, en cursiva y girados (p. ej. 90°
para textos que van hacia arriba) y tener un factor de anchura (0,8: la letra estrecha de
los cajetines de CAD); una anchura máxima reduce los valores más largos, medidos con las
anchuras de las letras tal como las dibujan las exportaciones PDF y SVG. Un cajetín
puede leerse de un dibujo DXF o DWG (`title_block_from_dxf` con el contenido de un
archivo DXF, `title_block_from_file` en la línea de comandos): las líneas (con sus
grosores), polilíneas y textos (alineación, altura, factor de anchura) de un bloque o del
dibujo dentro de un rectángulo, las líneas que lo sobrepasan cortadas en sus bordes, los
atributos como los marcadores de posición dados para sus etiquetas
(`DRAWINGTITLE1={page.description}`), los bloques anidados descompuestos y las capas que
no se trazan omitidas. Un rectángulo más bajo que el área del cajetín se coloca abajo a
la derecha de ella; uno más alto necesita su altura como altura del cajetín del marco
(`set_frame title_height=…`). Un elemento de
imagen conserva su propia imagen
(PNG, JPEG, p. ej. el logotipo de la empresa, que viaja con el archivo de cajetines) o
muestra el logotipo del proyecto de *Propiedades del proyecto › Logotipo* (p. ej. el del
cliente, distinto en cada proyecto), ajustado a su rectángulo con su relación de
aspecto; la portada muestra el logotipo del proyecto sobre el nombre del proyecto o en
un lugar propio (*Propiedades del proyecto › Logotipo en la portada*,
`set_cover_logo`). Los formularios de informe dibujados admiten los mismos elementos.
En ambos editores un elemento seleccionado muestra tiradores: los rectángulos y las
imágenes se redimensionan por sus esquinas y los puntos medios de sus bordes, los códigos
QR por sus esquinas (siguen siendo cuadrados), las líneas por sus extremos; un tirador
redondo gira líneas y textos en pasos de 15° (1° manteniendo Alt), y las propiedades
admiten el ancho y el alto de rectángulos e imágenes y la longitud de las líneas.
Cada elemento se puede limitar a páginas de algunos tipos (p. ej. un campo solo en las
páginas de informe) o a un marcador de posición relleno (p. ej. la segunda fila de una
tabla de revisiones solo con `{rev.2.name}`); las líneas, los rectángulos y los textos
reciben su propio color, las líneas y los rectángulos trazos discontinuos. Los **códigos
QR** codifican un texto con marcadores de posición (p. ej. un enlace al proyecto en la
gestión documental con `{project}` y `{page}`). El cajetín de una página es el suyo
propio, si no el de su tipo de página (*Cajetín por tipo de página*), el de su marco
(p. ej. uno más estrecho para A4 vertical) o el predeterminado del proyecto.
`{rev.status}`, `{rev.approved_by}` y `{rev.approved_date}` muestran el estado del flujo
de trabajo de revisiones y quién aprobó la última revisión.
**Marcos de impresión**: fijan el papel, la distancia del marco al borde del papel
(izquierda y derecha, arriba y abajo por separado si hace falta), las columnas y filas de
las referencias cruzadas y sus bandas, también repetidas a la derecha del área de dibujo
y debajo de ella (*Rótulos de filas también a la derecha*, *Rótulos de columnas también
abajo*; `set_frame` con `margin_y`, `right_strip`, `bottom_strip`). Un marco tomado de una
norma del proyecto (*Normas* abajo) se lista con su norma y no se puede editar: cópielo para
cambiarlo.
*Numeración de columnas* (`set_frame` con `column_numbering`) empieza las columnas de nuevo
en cada página (*Empezar de nuevo en cada página*), las continúa por las páginas del proyecto (*En todo el
proyecto*) o por las páginas de la misma estructura (p. ej. *Por la estructura: Función*:
las páginas de `=A1` siguen contando juntas, `=A2` vuelve a empezar en 1). Las páginas sin
franjas, como la portada, no añaden columnas, y las referencias cruzadas nombran las
columnas que muestran las franjas. Textos especiales del marco: `{frame}`, `{frame.paper}`,
`{frame.size}`, `{frame.columns}`, `{frame.rows}`, `{frame.column.first}` y
`{frame.column.last}` en los cajetines; los textos de un dibujo de marco rellenan todos los
marcadores de los cajetines y admiten además `{frame.column}` y `{frame.row}`, la columna y
la fila en el texto.
**Sello**: un texto grande que cruza cada página y sigue el flujo de trabajo de
revisiones, p. ej. BORRADOR mientras se prepara una revisión, PARA APROBACIÓN en
revisión, nada (o SEGÚN CONSTRUCCIÓN) cuando está liberada (*Formularios › Cajetines ›
Sello*, `set_stamp`).
**Biblioteca de la empresa**: los cajetines, los esquemas de informe, las definiciones de informe y los marcos
propios del proyecto se publican en el servidor de artículos y se cargan en otros
proyectos (*Cajetines › Biblioteca de la empresa*, `parts_company_forms` (`publish`);
publicar requiere el derecho a editar catálogos); los marcos que tiene una norma del
proyecto se dejan fuera de la carga y se nombran. Los formularios de informe eligen las
columnas, su orden (comando `move_report_column` para los informes integrados), el
encabezado y las filas por página de informe, la alineación de
cada columna, las columnas sumadas en una fila de totales bajo la última fila (con la
unidad de sus valores) y el sombreado de una de cada dos filas.
**Definiciones de informe** (hoja de ruta 3.20, primer paso): un informe hecho de formatos – los objetos de un tipo (páginas, aparatos, funciones, cables, artículos o las redes, canales PLC, mangueras, filas de tubos, lazos PCT, marcadores, conexiones, bornes, pines de conector, puntos de conexión, núcleos de cable, rutas, haces, cables de campo, conductores y puntos equipotenciales, regletas de bornes o elementos de regleta del análisis) que conserva un filtro, ordenados por formatos, con una columna por formato; una columna marcada como opcional se omite cuando está vacía en todas las filas. Los formatos de grupo reúnen en una fila todos los objetos que dan los mismos valores; una columna muestra entonces el valor del primero de ellos o un agregado (`count`, `sum`, `min`, `max`, `avg` o `list` de los valores distintos), y puede seguir una fila de total. Un conjunto de cada objeto (`each`, como `connection_points`, `device_functions` o `device_parts`, un artículo por referencia de artículo del dispositivo, con un filtro si hace falta) da en su lugar una fila por elemento (ninguna para un objeto cuyo conjunto está vacío); los nombres se leen primero en el elemento y luego en el objeto (en un artículo, `quantity` es la cantidad de la referencia tal como se introdujo: la lista de materiales cuenta también los bornes de un regletero y los componentes de un conjunto, y omite artículos), y el filtro de la definición en el objeto. Una fila lleva a su página, función, dispositivo (su función principal) o cable (su línea de definición), la de un elemento a su función; una columna marcada con `tags` contiene identificadores de dispositivo, una marcada con `device_links` lista identificadores que llevan a sus dispositivos en las páginas de informe. `define_report` guarda una definición en el proyecto (una del mismo nombre se sustituye), `list_report_definitions` las lista y `delete_report` elimina una que no use ningún bloque de informes ni ninguna página; cada definición guardada es un informe con su nombre en el panel *Informes*, `list_reports`, `report --kind`, las páginas de informe y los bloques de informes. Una definición puede nombrar un paso de código de un plugin (`code`, listado por `list_report_steps`) que convierte su tabla en la tabla mostrada, para lo que los formatos no pueden expresar; sin ese plugin, o cuando el paso falla, el informe lo dice y sus bloques de informes conservan sus páginas; nunca muestra la tabla sin el paso. Una definición de una versión más reciente (un tipo de objeto o un agregado desconocido) se conserva tal cual y también lo dice. El panel *Diseñador de informes* (*Datos de proyecto › Informes*) edita las mismas definiciones: objetos, filtro, filas por elemento, grupos, ordenaciones, columnas y paso de código, con una vista previa de las primeras 50 filas; *Guardar* almacena la definición como `define_report`, en un paso de deshacer. La vista previa se calcula aparte de la ventana en cuanto se deja de escribir, con el paso de código. El borrador de una ventana de proyecto se conserva hasta cerrar el proyecto; un cambio de la definición guardada por deshacer o por otro usuario se muestra, o se avisa si el borrador tiene cambios. Una definición que usan bloques de informes o páginas conserva su nombre. `run_report_definition` ejecuta una definición dada en JSON sin guardarla (y sin su paso de código); el índice se genera a partir de una definición con las mismas filas que el informe integrado. Una red (`"root": "net"`) tiene las propiedades `name`, `named` (un nombre de potencial), `type`, `kind`, `voltage`, `color`, `cross_section` (de su potencial; `type` como se muestra, `kind` como se guarda: `L`, `N`, `Pe`, `DcPlus`, `DcMinus`, `Signal` u `Other`), `connection_points` y `pages`, además de las del proyecto (`project.name`), y lleva a su símbolo de potencial; con el filtro `named` da las filas del resumen de potenciales. Un canal PLC (`"root": "plc_channel"`, leído como `address` o `plc.address`) tiene las propiedades `card`, `address`, `type` (DI, DO, AI, AO o IO), `function_text`, `connected`, `location`, `symbolic`, `data_type`, `channel`, `terminal`, `station`, `controller`, `rack`, `slot`, `byte` y `bit` (la estación de la tarjeta y el controlador cuyo espacio de direcciones usa; `byte` y `bit` son los números de la dirección), además de las del proyecto, y lleva a su símbolo; da las filas de la lista de asignación PLC. Una manguera (`"root": "hose"`) tiene las propiedades `number`, `from`, `to`, `medium`, `medium_code`, `size`, `color`, `length` (una longitud en metros, la definida o, si no, la de la distribución del armario, vacía si no se conoce ninguna), `page`, `routed` (la longitud es la de la distribución), `cut_length`, `type`, `kind`, `part`, `fitting_from`, `fitting_to`, `pressure`, `bends` y `length_text` (la longitud como la muestra la lista: `1.20`, `–` sin longitud) y lleva al símbolo de su primer extremo; da las filas de la lista de mangueras, cuyo total es la `sum` de `length`. Una fila de la lista de tubos / tuberías (`"root": "tubing"`) tiene las propiedades `type`, `kind`, `size`, `medium`, `medium_code`, `part`, `pieces`, `length`, `length_text` (la longitud como la muestra la lista: `1.20`, `–` sin longitud), `bends` y `fittings`. En ambas, `medium_code` (`compressed_air`) y `kind` (`hose`, `tube` o `pipe`) son el medio y el tipo en todos los idiomas; `if(length, format(value_of(length), "0.00"), "–")` muestra una longitud como las listas. Un lazo PCT (`"root": "pct_loop"`, leído como `name` o `loop.name`) tiene las propiedades `name`, `description`, `functions`, `variable`, `range`, `devices`, `status`, `status_code` (`planned`, `in_engineering` o `engineered`, en todos los idiomas), `variable_code` (la letra de función, `T`), `defined` (planificado, no solo encontrado en el P&ID) y `missing` (sus aparatos que aún no están en el esquema) y lleva a su primer instrumento; `functions`, `devices` y `missing` son listas (`"-K1" in devices`); da las filas de la lista de lazos PCT. Un marcador (`"root": "marker"`, leído como `text` o `marker.text`) tiene las propiedades `material`, `category`, `category_code` (`device`, `terminal`, `wire` o `cable`, en todos los idiomas), `text`, `count` (un número) y `enclosure`, además de `group`, aquello a lo que pertenece; da las filas del informe de marcado, y la `sum` de `count` agrupada por `material` da las piezas de material de marcado. Una conexión (`"root": "connection"`, leída como `from` o `connection.from`) tiene las propiedades `key` (sus dos puntos de conexión, como la da `list_connections`; los conductores o cables paralelos entre los mismos puntos dan filas con la misma `key`, cada una con sus propios valores), `number`, `potential`, `from` y `to` (los puntos de conexión), `from_device`, `to_device`, `page` y `to_page` (donde están dibujados sus extremos de origen y de destino), `color`, `cross_section`, `cable`, `core`, `wire_type`, `harness` y `route_traced` (sus hilos están dibujados de extremo a extremo; si no, en una red de tres o más puntos, el par puede venir solo del orden de las páginas), además de las propiedades del proyecto, y lleva al símbolo de su extremo de origen; da las filas de la lista de conexiones. Un borne (`"root": "terminal"`, leído como `strip` o `terminal.strip`) da una fila por conexión en su lado externo e interno, o una fila sin destino cuando no hay nada conectado; tiene las propiedades `strip`, `terminal`, `side`, `side_code` (`external` o `internal`, en todos los idiomas), `target`, `number`, `cable`, `core`, `color`, `cross_section` y `page` (del destino), y lleva a su símbolo; da las filas del esquema de conexión de bornes. Un pin de conector (`"root": "plug_pin"`) tiene `plug` y `pin` en lugar de `strip` y `terminal` y el `side_code` `socket` o `pin`, y un punto de conexión de un aparato (`"root": "connection_point"`) tiene `device`, `point` y `function` (el nombre de su símbolo), `symbol` (la clave de este, en todos los idiomas) y ningún `side`; dan las filas de los esquemas de conexión de pines y de equipos. Un núcleo (`"root": "cable_core"`, leído como `core` o `cable_core.core`) tiene las propiedades `cable`, `type`, `length` (del cable, una longitud en metros, vacía si no se indica), `length_text` (como la muestra el informe), `source`, `core`, `target`, `number`, `potential`, `cross_section` y `reserve` (verdadero en un núcleo sin nada conectado, cuyo `potential` es `Reserve` en el idioma del informe), y lleva al símbolo de su origen; da las filas del esquema de conexión de cables. Una ruta (`"root": "route"`, un cable, conductor o tubo tendido en 3D) tiene las propiedades `kind`, `designation`, `from`, `to`, `class`, `enclosures`, `length`, `cut_length` y `free_air` (longitudes en mm, vacías si no está tendida), `length_text`, `cut_length_text` y `free_air_text` (como las muestra la lista, `–` si no está tendida), `bundles` (en cuántos haces va), `routed` y `status`; da las filas de la lista de tendido. Un haz (`"root": "bundle"`) tiene `name` (`B1`), `items`, `diameter` y `length` (en mm) con `diameter_text` y `length_text`, `classes` y `contents` (listas), `branches` y `cable_ties`; da las filas de la lista de haces. Un cable de campo (`"root": "field_cable"`) tiene `cable`, `from`, `to`, `class`, `route` (sus tramos), `network`, `length` y `cut_length` (en metros, vacías si no está tendido) con `network_text`, `length_text` y `cut_length_text`, `routed` y `status`; da las filas del tendido de cables de campo. La conexión equipotencial (`"root": "bonding"`) tiene una fila por conductor equipotencial y luego una por punto equipotencial (`point`); tiene las propiedades `from`, `to`, `kind`, `cross_section`, `length` (en metros) y `length_text`, `part`, `point`, `bonded` (el punto llega al borne principal de tierra) y `state` (eso en el idioma del informe); `if(point, state, part)` da la última columna de la conexión equipotencial. Estas filas no llevan a ninguna parte. Una regleta de bornes (`"root": "terminal_strip"`, leído como `strip` o `terminal_strip.strip`) tiene las propiedades `strip`, `description`, `enclosure`, `terminals`, `spares`, `connected` y `jumpers` (números), `length` (en el carril, en mm) y `length_text` (como la muestra la vista general), `parts` y `pages`, y lleva a su primer borne; da las filas de la vista general de regletas. Un elemento de regleta (`"root": "strip_element"`) es un borne, un borne de reserva, un soporte final o una tapa final en el carril; tiene las propiedades `strip`, `number` (su posición en la regleta), `element` (como se muestra), `kind` (`terminal`, `spare`, `end_bracket` o `end_plate`, en todos los idiomas), `designation`, `jumper` (el puente en su primer nivel), `part`, `width`, `start` y `end` (en mm, a lo largo de la regleta) con `width_text` y `place` (como los muestra la disposición de bornes), y un borne lleva a su símbolo; da las filas de la disposición de bornes.
**Definiciones de vistas** (hoja de ruta 2.41, primer paso): un navegador, un árbol o una lista de objetos como
definición – los dispositivos (seguirán otros tipos de objetos) que un filtro conserva, agrupados nivel por nivel:
por la estructura (`structure`), con un dispositivo también bajo sus otras designaciones, por el tipo (`type`) o por
el valor de un formato como `{"format": "device.location"}`. Sin niveles, la vista es una lista. `leaf` da el título
de un objeto, `sorts` el orden y `columns` otros textos, todos como formatos; cada una de las `inputs` es un texto
que conserva los objetos que lo contienen. Hay seis vistas integradas, `devices_by_structure`, `devices_by_type`,
`connections` (las unidades de numeración de las conexiones, raíz `wire_unit`, a partir del análisis), `cables`,
`messages` (los mensajes de la comprobación, raíz `issue`) y `comments` (los comentarios de la revisión, raíz
`comment`), y
los plugins pueden aportar más. `define_view` guarda una vista en el proyecto (la del mismo nombre se sustituye, el
nombre de una vista integrada se rechaza) y `delete_view` elimina una; la carpeta del proyecto guarda cada una en su
propio archivo. `list_views` lista todas las vistas y `run_view` muestra un grupo de una vista, también de una
indicada como JSON sin guardarla: los grupos que contiene con su número de objetos y los objetos directamente en él.
El `path` de un grupo, indicado como `group`, muestra ese grupo; `inputs` y `work_area` limitan la vista. El panel
Páginas dibuja las vistas integradas `pages` y `pages_by_structure`, que agrupan las páginas por `section`,
`page_tree` y `panel_layout`; los paneles Conexiones y Cables dibujan las vistas `connections` y `cables`, el panel Mensajes y
la lista del panel Comentarios las vistas `messages` y `comments`.
**Formularios gráficos**: un formulario de informe del diagrama de bornes, de cables o
de conectores o de la asignación PLC puede cambiar a su forma gráfica – la regleta
dibujada con una caja por borne (los niveles marcados), soportes finales y tapas
finales, puentes y los destinos externos e internos con potencial, texto de función y
lugar vinculado; o cada cable como una banda con sus conductores de extremo a extremo
(potencial, número de hilo, conductores de reserva discontinuos); el esquema de
conectores como una carcasa con una mitad hembra y una mitad macho por pin; la
asignación PLC como un módulo por tarjeta con las entradas que llegan por la izquierda y
las salidas que salen por la derecha.
**Formularios dibujados**: cualquier informe (también los de los plugins) se puede
dibujar con un formulario propio – gráficos dibujados una vez por página y un dibujo de
fila repetido para cada fila, hacia abajo para las listas o hacia un lado (p. ej. un
borne junto al otro); sus textos toman las columnas como marcadores de posición
(`{Device tag}`, `{Part number}` …), `{report}` y los marcadores de posición del
cajetín. El editor de formularios (*Formularios de informe › Formulario dibujado
propio*) parte de la tabla del informe y muestra la página con sus filas reales mientras
se añaden y se arrastran líneas, rectángulos y textos.

![La forma gráfica del diagrama de bornes con soportes finales, tapas finales y los destinos de cada borne](../../images/terminal-diagram.png)

## Comprobación del proyecto

Funciones auxiliares sin función principal, funciones principales duplicadas,
puntos de conexión abiertos, puntos de interrupción sin pareja, cortocircuitos entre
potenciales, números de borne / direcciones de PLC duplicados, dispositivos sin
artículo, más hilos en un punto de conexión de los que admite su borna o hilos demasiado
finos o demasiado gruesos para ella (comprobación *Cables en los puntos de conexión*,
según los datos de puntos de conexión de los artículos, p. ej. de archivos EDZ).
**Gestión de mensajes** (en el espíritu de los esquemas de comprobación de EPLAN): cada
mensaje tiene un código por tipo (`wires.3f9a1c`, el mismo en todos los idiomas) y una
huella por aparición. Haga clic derecho en un mensaje del panel Mensajes para aceptarlo
como revisado (oculto y sin contar hasta que cambie), para cambiar el nivel de su tipo
(error, advertencia, nota, desactivado) o para desactivar su comprobación; los ajustes
(⚙) listan las comprobaciones, los niveles cambiados y los mensajes aceptados (con nota,
usuario, fecha y si aún se notifican). *Aceptar con un motivo* en el mismo menú anota por
qué; la información emergente de un mensaje aceptado dice quién lo aceptó, cuándo y por qué.
Un mensaje aceptado sigue aceptado mientras su comprobación lo encuentre sobre los mismos
objetos, también tras un cambio de nombre; con *Volver a mostrar los mensajes aceptados cuando
cambia su texto* en los ajustes vuelve a estar abierto en cuanto dice otra cosa (un equipo o pin
renombrado, un valor cambiado), y su información emergente dice lo que decía. La pestaña filtra
por nivel, página y texto y
exporta los mensajes como CSV.
Los ajustes se guardan con el proyecto; las comprobaciones desactivadas y los niveles
cambiados se intercambian como archivo de **esquema de comprobación** (JSON) entre
proyectos. Un esquema de comprobación es un elemento de biblioteca del proyecto: por
comprobación, si se ejecuta, el nivel de sus mensajes y su categoría, por tipo de mensaje su
nivel; el proyecto usa uno de ellos, y los ajustes cambian ese. Las comprobaciones
desactivadas y los niveles de un proyecto de una versión anterior se convierten en su esquema
`project`, y un archivo de esquema se importa en un esquema. El proyecto nombra el esquema que
usa por su ID, de modo que un cambio de nombre no cambia nada más; un esquema copiado de una
biblioteca maestra conserva su ID y el nivel del que vino (`company` o una norma), y una
sincronización de biblioteca lo asocia por ese ID. Por tipo de mensaje o comprobación, un esquema fija también el tipo de
comprobación: `offline` (en una comprobación, por defecto), `online`, `module`, `none` (el nivel
desactivado) o `prevent`: una edición que produce un mensaje nuevo de un tipo fijado en impedir se
rechaza, con la página, el dispositivo y la posición (código de error `conflict`); los mensajes ya
presentes no bloquean ninguna otra edición. Un esquema puede conservar solo las comprobaciones de algunos oficios
(`electrical`, `fluid`, `process`, `installation`, `mechanical`): las de los demás no se ejecutan con él, las sin
oficio siempre. Comandos:
`list_checks`, `check_settings`, `set_check`, `set_message_level`, `set_message_type`, `accept_message`,
`reopen_changed_messages`, `list_check_schemes`, `define_check_scheme`, `use_check_scheme`, `set_check_scheme_trades`, `delete_check_scheme`;
herramientas `export_check_scheme`, `import_check_scheme`; `check` muestra los códigos y
las huellas.

**En el editor web** la comprobación se ejecuta en un worker junto a la página, que así sigue
respondiendo mientras tanto; *Cancelar* junto a *Comprobando el proyecto* en la barra de estado
la detiene al instante. Los resultados mostrados son entonces los de un estado anterior: los
contadores de la barra de estado y el título del panel Mensajes llevan un "?", el panel no los
exporta y *Comprobar de nuevo* comprueba el proyecto en su estado actual. Tras añadir o eliminar
páginas, aparatos o hilos, los mensajes que señalan un lugar se ocultan hasta la siguiente
comprobación. En todas las plataformas, mientras se ejecuta una comprobación o después de
cancelarla, los ajustes de comprobación no indican si un mensaje aceptado se sigue notificando.

**Comprobaciones con alcance**: *Comprobar parte del proyecto* en el panel *Mensajes* vuelve a
comprobar todo el proyecto y, mientras los mensajes son de un estado anterior (la comprobación
se canceló o aún se ejecuta), también esta página, la selección o solo los mensajes aceptados:
los mensajes de esa parte son los del proyecto tal como está ahora, los demás quedan como
estaban hasta la próxima comprobación de todo el proyecto. La herramienta `check` toma el mismo
alcance: `pages`, `structure` (las páginas de un nodo de estructura como `=A1+L1` o `==PRD`),
`device` (los símbolos de un dispositivo o las definiciones de cable de un cable) o `ids`
(objetos), `entire_project` (todo el proyecto sea cual sea el alcance), `completed_only` (solo
los mensajes aceptados: los que se siguen encontrando quedan, los del alcance que ya no se
encuentran se listan en `resolved`) y `scheme` (un esquema de comprobación del proyecto por su nombre o ID, un archivo de esquema de
comprobación o su JSON, solo para esta ejecución: dos esquemas de un proyecto dan sus propios
mensajes para el mismo proyecto), además de `fail_on` (`error` o `warning`: la herramienta falla cuando hay un mensaje abierto de esa gravedad o de una mayor, con el resultado como JSON en la última línea, para scripts y CI). Una comprobación local con una entrada para algunas páginas
(`readability`) solo se calcula para las páginas del alcance; cualquier otra comprobación se
ejecuta entera y guarda sus mensajes en las páginas u objetos del alcance, así que un mensaje
sin página solo forma parte de una comprobación de todo el proyecto.

**Números de página y puntos de interrupción.** La comprobación *Números de página usados
más de una vez* (`page_numbers`) avisa de una página cuyo nombre completo, su designación y su
número, tiene una página anterior: las referencias cruzadas no pueden distinguir las páginas.
Páginas de designaciones distintas pueden compartir un número (`&EFS/1`, `&EMA/1`). La
comprobación *Sentidos de los puntos de interrupción*
(`interruption_directions`) avisa, cuando los puntos de interrupción van de página en página,
de un punto definido como entrante en la primera página de su nombre o como saliente en la
última, y de uno cuya página siguiente (o anterior) del nombre no tiene ningún punto que entre
(salga) allí; los puntos de la primera página cuentan como salientes y los de la última como
entrantes, sea cual sea su flecha. Los puntos de interrupción sin contraparte y los símbolos no definidos los
notifica la comprobación *Dispositivos y puntos de conexión*.

**Normas** (comprobación `standards`): un proyecto puede buscar sus marcos, macros 3D,
plantillas de página y su tabla de estilos de trazado en una lista ordenada de normas
delante de General (`set_standards`). La comprobación avisa cuando un marco que usan las
páginas viene de una norma más abajo en la lista que la
primera que tiene elementos de su tipo, para que no se tome por error un marco de una norma
inferior; un elemento fijado a una norma (`pin_library_item`), también a General, es
intencionado y no se notifica.

**Legibilidad** (comprobación `readability`, *Legibilidad de las páginas*): las páginas
de esquema, de vista general y de gráficos se dibujan como se imprimen, una a una, y la
comprobación avisa donde un texto de un elemento se superpone a un texto de otro (dos
bloques de identificador) o está sobre una conexión, una línea o el gráfico de otro
símbolo. Los textos se miden con los anchos de la exportación PDF, de la línea base a la
altura de las mayúsculas. Los textos y las líneas de un mismo elemento nunca cuentan
unos contra otros: un símbolo dibuja las designaciones de sus puntos de conexión junto a
sus conexiones y sus textos dentro de él a propósito. El mensaje nombra el elemento (su
identificador o su texto) y aquello con lo que choca: un texto, un símbolo, un cable
por su número o una línea por su posición; un clic selecciona el elemento.

La comprobación también avisa donde un texto invade el cajetín o sale del área de dibujo: el
interior del borde y de las franjas de columnas y filas, por encima del cajetín, hasta el
borde en una página sin cajetín. En una página con el marco oculto es toda la
hoja; en un marco con dibujo propio, todo lo que está dentro de los márgenes. Los textos del
marco y del cajetín nunca se notifican. También se notifica un texto más pequeño que la
altura mínima, una vez por elemento con su texto más pequeño: bajo la altura más pequeña como
error, bajo la mínima como aviso. Los textos que forman parte del gráfico de un símbolo
(calificadores como `I>` o las letras de un instrumento de medida, IEC 60617) solo deben
respetar la altura más pequeña. Tres ajustes contienen los límites, para el proyecto o un
nivel superior ([niveles de ajustes](../command-line.md)): `project.min_text_height_floor`
(la altura más pequeña en mm, 1 sin valor), `project.min_text_height` (la mínima en mm, 1,8
sin valor: la altura nominal más pequeña de la ISO 3098; 0 desactiva cualquiera de ellas; una
altura más pequeña por encima de la mínima gana) y `project.text_clearance` (el espacio en mm
que deben guardar los textos de dos elementos, 0 sin valor: solo se notifican las
superposiciones). Están entre las propiedades del proyecto.

El tamaño de un texto es su altura nominal h de la ISO 3098: la altura de sus mayúsculas en mm
sobre el papel. El editor y las exportaciones SVG, PDF y DXF dibujan cada fuente de modo que
sus mayúsculas tengan esa altura (Helvetica y Arial a unas 1,39 veces el tamaño como tamaño
de fuente, Ubuntu de egui a unas 1,44 veces). Un
proyecto creado antes de que los tamaños de los textos fueran alturas de las mayúsculas
pregunta una vez al abrirlo qué pasa con sus tamaños: escalados para que los textos se
impriman tan altos como antes (cada tamaño por 0,8975, 1,25 × 0,718), escalados y redondeados
a 0,1 mm, o mantenidos (los textos se imprimen entonces un 11 % más grandes). La respuesta es
un paso del historial de deshacer; la línea de comandos nombra el comando
`upgrade_text_heights` (`mode` `scale`, `scale_round` o `keep`) en lugar de preguntar.
