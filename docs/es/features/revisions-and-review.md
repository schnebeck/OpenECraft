# Revisiones, comentarios y gestión de cambios

Revisiones con páginas bloqueadas y cambios marcados, el flujo de aprobación, puntos de control con comparación y fusión, comentarios y marcado en rojo, y solicitudes de cambio.

## Revisiones

Una revisión guarda una instantánea de todas las páginas y puede liberarlas (bloquearlas);
las páginas bloqueadas son de solo lectura. Los cambios desde la última revisión liberada
(símbolos, hilos, textos, gráficos, cotas, imágenes, definiciones de conexión y de cable,
piezas en T, regiones, páginas y sus propiedades añadidos / modificados / eliminados) se enumeran, se marcan en
las páginas con un triángulo de revisión y se recogen en el *Resumen de revisiones*; los
elementos modificados indican las propiedades modificadas con el valor antiguo y el nuevo
(`Device tag: -K1 › -K2; Position`).

El comando `revision_changes` (línea de comandos, MCP, la pestaña Plugins) enumera los
cambios desde cualquier revisión o punto de control, elegido por su nombre, no solo desde la
última revisión liberada: los elementos modificados de cada página y, para una revisión que
guarda todo el proyecto (liberada por esta versión o una posterior) y para un punto de control,
los dispositivos, regletas, conectores, cables, artículos y ajustes modificados, comparados con
ese proyecto.

El panel *Revisiones* elige cómo se marcan los cambios: *Estilo de revisión* elige uno de los
estilos de revisión del proyecto (*Estilo integrado*: solo el triángulo de revisión) y *Marcas
desde* la revisión desde la que se marcan los cambios, de la lista de revisiones (por defecto
*Última revisión liberada*). Las páginas en pantalla, el resumen de revisiones y cada
exportación siguen la elección; el comando `set_revision_marking` ajusta ambos en la línea de
comandos y en MCP. Una exportación puede marcar los cambios de otro modo sin cambiar el proyecto:
las exportaciones PDF, SVG, HTML, DXF y DWG toman un *Estilo de revisión* y unas *Marcas desde*
propios (parámetros `style` y `since`; por defecto *Como en el proyecto*).

Las *Marcas de revisión* del mismo panel fijan el aspecto del triángulo con el índice de
revisión: *Mostrar* lo oculta en todas partes (también donde el estilo de revisión pone uno),
*Color propio* le da un color propio en lugar del de las marcas del estilo y *Tamaño* su altura
(3,8 mm si no se cambia, 1,5 a 20 mm); las páginas, el resumen y las exportaciones lo siguen, y
`set_revision_marking` toma lo mismo como `marker`, `marker_color` y `marker_size`. Cada fila de
la lista de revisiones tiene *Editar fecha, autor y descripción*, que los corrige también en una
revisión liberada (su índice y las páginas que guarda se mantienen), y *Eliminar revisión*, que
quita tanto un borrador como una revisión liberada tras preguntar: las páginas que guardaba una
liberada se pierden, la revisión del proyecto vuelve a la última liberada que queda y los cambios
se marcan desde ella. Los comandos son `edit_revision` y `delete_revision`.

Un cambio que modificaría páginas liberadas (renombrar un dispositivo o un cable, un
identificador de la estructura, una celda de una tabla, un símbolo en una página, los códigos
de letras) no se rechaza sin más: el editor indica qué páginas están liberadas y ofrece iniciar
la revisión siguiente. Sí conserva el aspecto de las páginas liberadas (una página bloqueada
sin revisión recibe antes su instantánea), inicia la revisión siguiente como borrador,
desbloquea solo las páginas indicadas y hace el cambio, todo en un único paso de deshacer;
libere la revisión de nuevo al terminar. Las páginas que retiene un subproyecto están bloqueadas
por otra razón y nunca se desbloquean así. En la línea de comandos y en MCP, cada comando que
cambia el proyecto admite el parámetro `start_revision` para ese sí; sin él, el rechazo nombra
las páginas y el parámetro.

## Flujo de liberación

Con aprobadores definidos (*Datos de proyecto › Revisiones… › Flujo de
aprobación*: nombres de usuario y el número de aprobaciones necesarias) una revisión
nueva empieza como borrador, se envía a revisión, los aprobadores la aprueban o la
rechazan (queda registrado con usuario, fecha y nota) y se libera una vez aprobada. Las
páginas modificadas de cualquier modo después del envío bloquean la liberación hasta que
la revisión se envía de nuevo (las aprobaciones anteriores quedan sin efecto).

## Puntos de control y comparación / fusión

Una revisión liberada guarda el proyecto completo tal como estaba al liberarla (páginas,
dispositivos, artículos, cables, diseño del armario, ajustes). Un punto de control también lo
guarda sin liberar nada: figura con las revisiones, pero no bloquea páginas ni toma un índice de
revisión. *Datos de proyecto › Comparar y puntos de control…* crea y elimina puntos de control y
compara el proyecto con una revisión, con un punto de control o con otro archivo de proyecto:
páginas añadidas / eliminadas / modificadas (con los elementos modificados), dispositivos,
artículos, potenciales, cables, mazos, envolventes, regleteros, conectores, tarjetas de PLC y
secciones de ajustes. Las diferencias seleccionadas se adoptan. Un proyecto de una versión
anterior se convierte al abrirlo: la línea base que guardó una liberación pasa a ser el proyecto
de su revisión, una línea base guardada a mano un punto de control. En la línea de comandos y en
MCP, el comando `checkpoint` crea un punto de control y, con `discard`, lo elimina.

Los comandos `compare_projects` y `verify_incoming` (línea de comandos, MCP, la pestaña
Plugins; el parámetro `revision` nombra una revisión o un punto de control, `baseline` es su
nombre anterior) enumeran los cambios objeto por objeto, por el ID de cada objeto: añadidos,
eliminados, cambiados y movidos, con cada propiedad cambiada y su valor antiguo y nuevo; un
dispositivo renombrado está cambiado, no eliminado y añadido. `verify_incoming` verifica un
proyecto entrante frente a una referencia (una revisión, un punto de control u otro proyecto) sin cambiar
ninguno de los dos: sus cambios, la comprobación de datos, los hallazgos de las
comprobaciones que la referencia no tiene y las reglas de planificación incumplidas.

## Revisión: comentarios y marcado en rojo

Comentarios en una posición de la página con estado (abierto, en
curso, resuelto, rechazado), autor, fecha y respuestas; marcado redline (por modificar) y
greenline (modificado conforme a obra) como línea, rectángulo, nube de revisión o texto.
Se dibujan en una capa propia (se muestra en pantalla, no en las exportaciones), se
enumeran en la pestaña *Comentarios* del navegador y se pueden añadir a páginas liberadas
y a páginas que otro usuario tiene bloqueadas. En el servidor de proyectos se fusionan
registro por registro, sin bloqueos.
Los **comentarios PDF** que un revisor ha hecho en una exportación PDF (Acrobat u otro
visor: notas, cuadros de texto, resaltados, formas, respuestas) se importan en la capa de
comentarios (*Comentarios › Importar comentarios PDF…*, comando `import_pdf_comments`);
los rectángulos y las líneas se convierten además en marcado redline, y los comentarios
importados anteriormente se omiten.

El nombre de los comentarios, respuestas, marcas, aprobaciones y revisiones nuevas, que
también se compara con los aprobadores, es un nombre que el servidor de proyectos conoce
(el usuario del proyecto compartido abierto, también con la sesión caducada, el
llamante que nombra un servidor detrás de Cloudflare Access, el usuario con la sesión
iniciada, un nombre de usuario escrito para el servidor); sin él, el nombre de *Ajustes ›
General* (también el creador de un proyecto nuevo), si no, el nombre de la cuenta de este
equipo o el creador del proyecto. Un nombre fijado allí cambia el nombre con el que se
comprueban las aprobaciones.

## Solicitudes de cambio

Solicitudes procedentes de dentro o de fuera del proyecto (número, título,
descripción, solicitante, origen, prioridad, estado, páginas y dispositivos afectados,
revisión que la implementa) con comentarios vinculados (*Datos de proyecto › Solicitudes de cambio…*). Intercambio
con otros sistemas como CSV (`Number;Title;Description;Requester;Origin;Date;Priority;
Status;Pages;Devices;Revision`) o JSON; la importación actualiza las solicitudes con un número conocido.
