# Símbolos y bibliotecas

Las bibliotecas de símbolos integradas (IEC, NFPA / JIC, GB, GOST, JIS, CH, técnica de fluidos, P&ID, unifilar) y el editor de símbolos para símbolos propios.

## Biblioteca de símbolos IEC 60617

**Biblioteca de símbolos IEC 60617** (~330 símbolos): bobinas de relé (CA, de
enclavamiento, polarizadas, temporizadores, interruptores horarios, contadores, relés de
sobretensión / subtensión), contactos NA/NC/conmutados (adelantados / retardados, de
paso, con retardo a la conexión / a la desconexión), pulsadores e interruptores de
tirador, de llave, de pedal y selectores con retorno por muelle o con enclavamiento y
diagramas de posiciones, paradas de emergencia con rearme por giro / tirón / llave,
interruptores de leva / de rodillo / de presión / de caudal / de nivel / bimetálicos,
sensores inductivos, capacitivos, magnéticos y fotoeléctricos, fusibles (NH),
interruptores con fusibles y seccionadores con fusibles, seccionadores e
interruptores-seccionadores, interruptores automáticos, diferenciales, guardamotores,
relés de sobrecarga, motores y ventiladores CA / CC / EC, lámparas de señalización,
luminarias (L, N, PE), balizas, sirenas, aparatos de medida indicadores, registradores e
integradores, transformadores de corriente, transformadores monofásicos y trifásicos
(grupos de conexión) y autotransformadores, rectificadores y convertidores, bornes,
entradas/salidas de PLC, potenciales, puntos de interrupción, y electrónica:
resistencias, condensadores (también polarizados), diodos, diodos Zener y fotodiodos,
LED, transistores NPN / PNP, MOSFET de canal N, tiristor, triac, termistor NTC,
fotorresistencia, optoacoplador y puente rectificador.

## Símbolos de plano de instalación

**Símbolos de plano de instalación** (IEC 60617-11): interruptores unipolares,
conmutadores, interruptores de cruce, dobles y de persiana, regulador de luz, pulsador,
punto de luz, aplique, luminaria empotrada, foco, luminarias fluorescente y de
emergencia, tomas con tierra (simple, doble, triple, con interruptor, protegida contra
salpicaduras, CEE trifásica), caja de derivación, caja de conexión de aparato, tomas de
datos y de antena, elemento calefactor, termostato de ambiente, motor, ventilador,
interfono de puerta, timbre, detector de humo, detector de movimiento, contacto de
ventana o puerta y cuadro de distribución, cada uno con un punto de conexión para el
cable arriba. Las páginas de plano de instalación dibujan un dispositivo con el símbolo de
plano de su artículo (*Símbolo de plano* en los datos de montaje del artículo, comando
`set_plan_symbol`, lista `plan_symbols`) o con el de su tipo.

## Editor de símbolos y bibliotecas

Además de los símbolos IEC hay símbolos NFPA / JIC
(40: bobinas, bobinas de temporizador, contactos, contactos de cierre y de apertura
temporizados, contactos de sobrecarga, contactos principales, pulsadores, parada de
emergencia, selector, interruptores de pedal, de final de carrera, de flotador, de presión,
de temperatura, de caudal y de proximidad como NA y NC, interruptores automáticos,
seccionadores, fusibles, pilotos, bocinas, solenoides, transformadores de mando, motores,
resistencias en zigzag y condensadores con la placa curva), símbolos de técnica de fluidos
(ISO 1219: bombas, compresor, motor hidráulico, cilindros de simple y de doble efecto,
válvulas 3/2, 4/2 y 5/2, válvulas antirretorno, limitadoras, de bola y reguladoras de
caudal, regulador de presión, unidad de mantenimiento, filtro, acumulador, refrigerador,
manómetro, depósito, silenciador), símbolos unifilares / de vista general (referencias
cruzadas al dispositivo, no forman parte de la lista de redes) y cajas negras / cajas de
PLC. Los juegos nacionales para China (GB), Rusia y la CEI (GOST) y Japón (JIS) llevan
las letras de dispositivo de GB/T 7159 (`KM`, `KA`,
`QF`, `SB`, `HL` …), GOST 2.710 (`KM`, `KK`, `QF`, `SB`, `HL` …) y JIS C 0401
(`MC`, `MCCB`, `PBS`, `PL`, `THR` …), de modo que los dispositivos colocados se numeran
`-KM1`, `-MCCB1`; se dibujan como los símbolos IEC, que GB/T 4728 y JIS C 0617 adoptan
(las proporciones ESKD de los dibujos GOST no se reproducen). El juego suizo (CH) dibuja
el borne, los bornes PE y N y la borna con cuatro puntos de conexión con un contorno
cuadrado en lugar del círculo; conservan la letra `X` y funcionan como los bornes IEC en
las regletas de bornes, la numeración y los informes. Los símbolos propios se
dibujan en el editor de símbolos (líneas, rectángulos, círculos, textos, campos de
identificador / etiqueta, puntos de conexión en la rejilla de 4 mm, función como función
principal, contacto, borne, punto de PLC), o se copian de un símbolo integrado; se
guardan en el proyecto y se intercambian como archivos de biblioteca.

La lista de normas del proyecto decide cómo se dibujan los símbolos que se entregan
(comando `set_standards`, también solo para los símbolos con `--kind symbol`): con `ch`
delante, cada borne se dibuja cuadrado; con `nfpa`, las bobinas, contactos, pulsadores,
interruptores, interruptores automáticos, fusibles, pilotos, válvulas, resistencias y
condensadores toman sus dibujos NFPA. Los símbolos colocados se quedan como están y sus puntos de conexión no se mueven.
Un símbolo que la lista no dibuja se dibuja como lo dibuja IEC, y la comprobación
*Elementos de normas más abajo en la lista* lo nombra; `pin_library_item --kind symbol`
mantiene un símbolo en otra norma. GB, GOST y JIS dibujan como IEC; sus letras de
dispositivo son los esquemas de códigos de letras GB/T 7159, GOST 2.710 y JIS C 0401. El centro de
inserción ya no ofrece las claves antiguas de los juegos nacionales y de los símbolos NFPA
con gemelo IEC (`gb_coil_km`, `ch_term`, `nfpa_no`): las páginas que los colocan se
dibujan como antes, y `adopt_standard_keys` los reescribe a las claves IEC y pone su
norma delante, siempre que el proyecto use un solo juego y nada se dibuje de otro modo.

Las **convenciones de EE. UU.** están desactivadas en un proyecto nuevo, que es métrico.
*Archivo › Nuevo › Nuevo proyecto desde plantilla* tiene la opción *EE. UU.: pulgadas,
símbolos NFPA y peldaños de escalera* (comando `adopt_us_conventions`): las longitudes,
coordenadas y cotas nuevas se dan en pulgadas (propiedad del proyecto *Unidades de
medida*), los símbolos NFPA van antes de las demás normas y las páginas sin marco propio
toman el marco *Tabloid escalera (NFPA)* (11 x 17 in). Sus filas son peldaños numerados
según la página, bajando por la escalera izquierda y luego por la derecha: la página 20
tiene los peldaños 2001 a 2030 y 2031 a 2060, y las referencias cruzadas y los números
de dispositivos por posición indican el peldaño. En el editor de marcos, *Peldaños de
escalera* convierte cualquier marco en uno así, con el primer peldaño (0 o 1) y la
opción de que los números empiecen por la página.

**Editar símbolo** en el menú contextual de un símbolo colocado o, para el seleccionado,
en *Datos maestros › Símbolos* abre el editor de
símbolos en su definición; un cambio en él vale para cada colocación del símbolo en el
proyecto.
Un símbolo integrado se cambia en una copia: **Copiar el símbolo al proyecto y editarlo** en el menú contextual lo copia en los
símbolos del proyecto, dibuja los símbolos seleccionados con la copia y la abre en el editor de símbolos
(`copy_symbol_to_project`); conservan la definición de función del símbolo integrado, de modo que las comprobaciones, los informes y
la simulación los tratan como antes. Para todas las colocaciones a la vez, el editor de símbolos lista los símbolos integrados
que usan las páginas: **Copiar en el proyecto y editar las N colocaciones** las dibuja todas con una sola copia, en un solo paso
de deshacer (`copy_symbol_for_all`); las colocaciones en páginas liberadas y en páginas que tiene otro usuario se quedan como
están.
**Desde imagen…** hace un símbolo de una imagen (PNG, JPEG) o de un dibujo SVG, con el
nombre del archivo: una imagen se convierte en una imagen de 40 mm de ancho según su
relación de aspecto, un dibujo SVG en sus líneas, formas y textos; la esquina superior
izquierda es el punto de inserción, y los puntos de conexión se colocan después encima.
El comando `create_symbol_from_image` hace lo mismo con un tamaño propio y puntos de
conexión con nombre (`pins` como `VIN:0,8;GND:40,8`, en mm desde la esquina superior
izquierda, y hacia abajo, en la rejilla de 4 mm, cada uno con un nombre y un punto
propios); su respuesta indica lo que aún le falta al símbolo. Las formas rellenas de un
dibujo solo siguen rellenas si son negras o casi negras; las más claras se convierten en
contornos. Un archivo de imagen puede ocupar hasta 4 MiB.
Un elemento seleccionado muestra **tiradores** como las formas de una página: las
esquinas y los puntos medios de los bordes de los rectángulos, las esquinas de las
imágenes (se conserva la relación de aspecto), los extremos y vértices de líneas y
polilíneas, cuatro puntos de un círculo para su radio. Su **tirador de giro** redondo lo
gira en pasos de 15° (1° manteniendo Alt): los gráficos y las imágenes alrededor de su
centro, los textos, campos y bloques de atributos alrededor de su posición. El ancho y el
alto de rectángulos e imágenes y la longitud de las líneas se escriben en sus
propiedades.
Una **imagen del artículo** (herramienta *Imagen del artículo*, dos esquinas de su área)
reserva el sitio de la foto de producto de un artículo del equipo, como un campo el de un
texto: la imagen de su artículo principal, del artículo en una posición de su lista de
artículos o del artículo de la función. La imagen llena tanto del área como permite su
relación de aspecto, centrada y derecha, de modo que un solo símbolo muestra cualquier
artículo en una página de vista general, de red o de bus; un artículo sin imagen muestra
la imagen de sustitución elegida, o nada. Se dibuja en la página y en las exportaciones
PDF y SVG (una exportación DXF contiene su marco) y sigue al instante una nueva imagen
del artículo.
Un símbolo colocado de la biblioteca (uno propio o un símbolo de EPLAN importado) se
puede dibujar más grande o más pequeño: **Escala** en sus propiedades (o `update_symbol`
con `scale`, de 0,1 a 10) escala sus gráficos y sus puntos de conexión, mientras que sus
textos conservan su tamaño, para que los símbolos importados encajen en el dibujo; los
hilos de sus puntos de conexión siguen.
Un símbolo colocado se puede **sustituir** por otro símbolo de la biblioteca:
**Reemplazar símbolo…** en el menú contextual de los símbolos seleccionados, o el botón
junto al nombre en sus propiedades, abre un selector con una vista previa de cada símbolo
que encaja, primero los de la misma categoría y, salvo que se desactive, los que tienen
tantos puntos de conexión; una búsqueda con `*` y `?` lo acota, un doble clic o Intro
reemplaza, todos los símbolos seleccionados en un solo paso de deshacer
(`update_symbol` con `symbol`, `list_symbol_replacements` enumera los símbolos que
encajan). Su identificador del equipo, su designación (dirección de PLC, número de borne), su texto
de función, las designaciones de sus puntos de conexión, las propiedades colocadas y los
artículos se mantienen, y los hilos de sus puntos de conexión siguen a los del nuevo
símbolo en su orden. Un símbolo de la biblioteca toma la escala del anterior, salvo que
su clave indique otra (`user:x@0.5`). Los puntos de conexión que el nuevo símbolo no
tiene dejan sus hilos abiertos; una definición de función que no encaja con el nuevo
símbolo se elimina. Los potenciales, puntos de interrupción, nodos de conexión y
gráficos solo se intercambian con símbolos de su propio tipo, ya que su designación
nombra la red; las cajas de dispositivo y los símbolos cuyo propio símbolo de biblioteca
falta no se intercambian.
**Reemplazar los N símbolos de este tipo** en ese selector reemplaza todas las
colocaciones de ese tipo de símbolo en el proyecto (se ignora el factor de escala),
cada una conserva su escala, en un solo paso de deshacer (`replace_symbol_for_all`); las colocaciones en páginas
liberadas y en páginas bloqueadas por otros usuarios permanecen como estaban.
El valor de una fila de un bloque de atributos puede calcularse: una **propiedad de
bloque** del proyecto tiene un formato. **Formato…** (en la fila del bloque de atributos,
en la **Base de propiedades** o en la cinta) lo edita como texto o, en la pestaña
**Elementos**, como lista de sus partes y variables: cada fila tiene su campo, un selector
de propiedad para una propiedad y botones para moverla o eliminarla; **Añadir propiedad**
añade una propiedad como parte nueva, y **Añadir** ofrece textos, funciones,
condiciones, un **Texto separador** (en un join) y variables. Los errores y los pasos
estimados se muestran con cada cambio; un guardado es un solo paso de deshacer.

## Contribuir un símbolo

Los símbolos incluidos son archivos de biblioteca del código fuente, un archivo JSON por símbolo en la carpeta de su
norma: `crates/openecraft-model/library/<standard>/symbol/` (`iec`, `nfpa`, `ch` o `general`). En ejecución solo se leen;
un proyecto cambia una copia de ellos. Un nuevo símbolo incluido es uno de esos archivos, su número de artículo y las
traducciones de su nombre; no necesita ningún cambio en el código Rust:

1. Dibujar el símbolo en el editor de símbolos de un proyecto y comprobarlo allí (puntos de conexión en la rejilla,
   función, letra de identificación).
2. **Exportar como símbolo incluido…** bajo sus propiedades: elegir la norma, la clave (por defecto: la clave sin
   `user:`), la categoría del centro de inserción y, para un dispositivo, la plantilla de función (por defecto: la del
   símbolo integrado que copia), y luego **Exportar…**. El archivo es el que una carpeta de proyecto escribe para el
   símbolo con esa clave, sin su biblioteca ni su clave de orden.
3. Poner el archivo en la carpeta de su norma. El archivo de orden `symbol.order.json` de al lado puede quedar como
   está: un símbolo que no nombra va después de los nombrados.
4. `cargo run -p openecraft-model --example number_items` da al símbolo su número de artículo fijo, una línea añadida
   a `crates/openecraft-model/src/item_schemes/symbols.tsv`.
5. Añadir el nombre del símbolo con su traducción alemana, francesa y española a un archivo de catálogo
   (`crates/openecraft-i18n/src/catalog/common/required.tsv`) y ejecutar `cargo run -p openecraft-i18n --example tidy`.
6. Abrir una pull request con estos cambios; `cargo test` comprueba el archivo (canónico, nombrado por su clave, en la
   carpeta de su norma), su número y su nombre.

La línea de comandos hace lo mismo:

```
openecraft-cli -p plant export_symbol_file --key user:acme_lamp --folder crates/openecraft-model/library --standard iec --category loads --function_kind Signal
```

Una clave que un símbolo incluido tiene en otras normas da otro dibujo de él en la norma elegida, como lo son los
bornes suizos cuadrados de `ch`: conserva los puntos de conexión de la clave (las mismas designaciones en los mismos
lugares), su plantilla de función y su clase, para que un proyecto que cambia de norma conserve sus conexiones, y
conserva el número de artículo de la clave. Se rechazan una clave que la norma elegida ya dibuja, en `general` una
clave que dibuja otra norma (General contiene los símbolos que ninguna otra norma dibuja), una clave antigua de un
conjunto nacional o de NFPA, un símbolo con problemas que muestra el editor, la categoría *Símbolos de usuario* y un
símbolo de dispositivo sin plantilla de función.

Los archivos son la única fuente de los símbolos incluidos: un símbolo incluido se cambia en su archivo, y desde allí
se comprueba su nombre con el catálogo y las fuentes. Las claves antiguas de los conjuntos nacionales y de NFPA
(`gb_coil_km`, `ch_term`, `nfpa_no`) figuran en `symbol.aliases.json`, junto a la carpeta de la norma cuyo dibujo
nombran.
