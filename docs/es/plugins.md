# Plugins

OpenECraft se amplía mediante el crate `openecraft-api`. Un plugin añade

| Extensión | Qué es | Editor | Línea de comandos / MCP |
| --- | --- | --- | --- |
| Comando | función sobre el proyecto con parámetros tipados, devuelve JSON | panel *Comandos de plugin* (pestaña *Plugins*: cada comando por plugin con una búsqueda; favoritos, en el orden que les dan *Subir* / *Bajar* en el panel, comandos usados recientemente y un menú por plugin externo en la pestaña; un formulario para los parámetros, cuyos parámetros obligatorios `page`, `id` e `ids` rellenan la página mostrada y su selección; las propiedades de un símbolo muestran su id de elemento) y la búsqueda de comandos | un comando / una herramienta propios |
| Comprobación | añade incidencias a la comprobación del proyecto | panel *Mensajes* | `check` |
| Informe | tabla generada a partir del proyecto, o una que depende del proyecto (`reg.report_source(…)`), o un paso de código de definiciones de informe (`reg.report_step(…)`) | panel *Informes*, páginas de informe y bloques de informes | `report --kind <name>` |
| Exportador | archivo generado a partir del proyecto | *Archivo › Exportación* | `export --format <name>` |
| Importador | archivo de proyecto de otro programa, leído como proyecto nuevo | *Archivo › Importación › Importar proyecto de otro programa…* y *Archivo › Abrir* | `import_project` |
| Merger | archivo de otro sistema cuyos registros se importan en el proyecto abierto, mostrados primero como propuesta | *Archivo › Importación › Importar en el proyecto abierto* | `import_into` |
| Instrucción | tarea para un asistente de IA, escrita a partir del proyecto y sus parámetros | `/name` en el panel *Asistente de IA* | `list_prompts`, `get_prompt`; MCP `prompts/list`, `prompts/get` |
| Botón de la cinta de opciones | botón con un título en un grupo que inicia un comando del mismo plugin (`Registry::ribbon_button`) | pestaña *Plugins* | listado por `plugins` |

Un importador lee los bytes de un archivo y responde con un proyecto propio y, en
frases, con lo que el archivo contiene y el proyecto no (`Registry::importer`, con las
extensiones de archivo que lee); las interfaces lo eligen por la extensión del archivo.
Los parámetros de un importador (`Registry::importer_with`) son lo que el usuario puede
elegir: el editor los pide antes de la importación, la línea de comandos los toma como
`--options`. Un importador puede decir además lo que hay que saber de un archivo antes
de importarlo (`Registry::notes`): el editor muestra estas frases sobre los parámetros,
la línea de comandos con `import_project --inspect`. El plugin integrado
`project_imports` lee los proyectos de Elektroplanung (`.epr`) y las exportaciones de proyecto de EPLAN
(`.epj`); con `.epr` nombra también las hojas que no caben en su página.

Un merger (`Registry::merger`) lee un archivo de otro sistema en registros (`interchange::Incoming`: el sistema y, por registro, su ID externo, su clave y sus campos) y nunca escribe. El host asigna cada registro a un objeto del proyecto abierto, primero por la clave externa del sistema, luego por su clave (la designación de dispositivo), si no es nuevo; un registro que coincide de más de una manera se lista como ambiguo, nunca se adivina. `import_into` muestra la propuesta (añadido, cambiado con el valor antiguo y el nuevo, sin cambios, ambiguo) y con `dry_run` false la hace un solo paso de deshacer que también guarda las claves externas de los objetos nuevos. El plugin integrado `project_imports` tiene `device_list`, una lista de dispositivos en CSV (columnas `tag`, `id`, `description`, `part`). Un esquema de importación del proyecto (`set_import_scheme`, `list_import_schemes`, `remove_import_scheme`; *Esquema de importación* en la vista previa) lee un archivo cuyas columnas tienen otros nombres: la columna de la clave, del ID externo y de cada campo, cada una con una conversión, una expresión del lenguaje de formato sobre el `value` de la columna (`upper(trim(value))`, `"-" & value`, `regex_replace(value, "^=A1", "")`; un valor vacío queda vacío; los pasos de versiones anteriores como `trim|upper|prefix:-` se convierten en la expresión al leer el esquema; un campo cuya conversión no se puede leer o falla se lista con el estado `invalid` y su `error` y se omite, una columna de clave o de ID con una conversión así detiene la importación), y qué ocurre con un objeto con una clave del sistema que el archivo ya no nombra (`leave`; `mark`: listado; `delete`: propuesto para eliminar, eliminado solo si se elige); `import_into` lo toma como `scheme`. Un merger guarda cada columna de un registro tal como la nombra el archivo en `source`, que lee un esquema. Las mismas filas describen dos importaciones integradas que no son mergers: `import_integration` (ERP, PDM, PLM) responde con ellas en `rows` (un registro que no coincide con nada es ambiguo) y guarda los números de documento de las páginas que cambia como claves externas del conector, de modo que una página renombrada entretanto se encuentra por su número; `import_automationml` con `dry_run` responde con una propuesta cuyo `whole` es true (se aplica completa: estaciones, sistemas de bus, módulos) y guarda el ID de cada módulo como clave externa del sistema `automationml`, de modo que se vuelve a encontrar una tarjeta cuya designación de dispositivo cambió. Un proyecto tiene un ID propio (`ProjectInfo::id`, que recibe cada proyecto nuevo; un proyecto de una versión anterior no lo tiene): el GUID de un objeto en los archivos de intercambio se deriva de él y del ID del objeto (`objectid::guid`, `Project::guid`), por lo que se mantiene cuando el objeto se renombra, y la importación encuentra el objeto por él sin guardar una clave (`objectid::object_of_guid`), también si se ha borrado entretanto (listado como ambiguo). Una carpeta de proyecto tiene el ID de su proyecto (una carpeta de una versión anterior, cuyo proyecto tiene otro ID, deja al proyecto el suyo, de modo que los archivos de intercambio escritos antes conservan sus GUID); *Guardar como…* en otro archivo, *Copiar proyecto* y *Nuevo ID de proyecto* dan al proyecto un nuevo ID, de modo que los GUID de la copia no son los del original, mientras que un clon, una copia de seguridad o una copia de trabajo los conserva. El sistema de estos ID es `openecraft` (`interchange::OWN`): el exportador `device_list` escribe la lista de equipos con ellos por defecto (`system` nombra otro sistema cuyas claves recibe el archivo, también en un perfil de exportación), de modo que una lista editada en otro lugar vuelve por el merger `device_list` con el sistema `openecraft`; la exportación AutomationML da a cada módulo el GUID de su equipo.

Una instrucción (`Registry::prompt`) es una tarea frecuente para un asistente de IA: su
texto, para el modelo y en inglés, se escribe a partir del proyecto y de los parámetros
que da el usuario. El plugin integrado `assistant_prompts` tiene `review_project`,
`fix_errors`, `explain_page`, `draw_circuit` y `suggest_parts`.

Los nombres van en snake_case y son únicos entre todos los plugins; los comandos no deben
tomar el nombre de una herramienta integrada. Los cambios que un comando hace en el
proyecto son un solo paso de deshacer: cada interfaz ejecuta un comando como una
transacción del registro de operaciones del proyecto (con el nombre del comando y la
interfaz), un comando que falla no cambia nada, y los ajustes que lo siguen (aparatos que
siguen los marcos de estructura y las regiones, prensaestopas) forman parte del mismo paso. El proyecto
que devuelve un plugin externo se registra como la diferencia con el proyecto recibido.
Un cambio que no puede ser un paso de deshacer (no encaja con el proyecto tal como se
confirmó por última vez) se rechaza: el comando falla y el proyecto queda como estaba.
Los comandos de cualquier plugin pueden ejecutarse en lote (la herramienta `batch`, `Plugins::run_batch`):
un solo paso para todos, con el análisis, las páginas de informe que siguen y la escritura de una
carpeta de proyecto una vez al final; si uno falla, se revierte todo el lote y el error indica su paso, contado desde 0.
Con `dry_run` (`output::preview_batch`) los comandos se ejecutan en una copia con un historial propio: el
proyecto y su historial quedan como estaban, y la respuesta lista los cambios de cada objeto (`changes`)
y las operaciones tipadas del paso (`ops`, `output::ops_json`); por encima de `output::PREVIEW_LIMIT` da solo los recuentos.

Un plugin de Rust puede registrar un comando con `reg.command_ctx(name, help, params, body)`
en lugar de `reg.command(…)`: el cuerpo recibe un `Ctx` (`project`, `set`, `create`,
`delete`, `edit`) en lugar de un `&mut Project`, y lo que cambia se registra como
operaciones tipadas, de modo que deshacer y rehacer conservan los ids de lo que el comando
creó, borró y movió. `Command` tiene un nuevo campo público `ctx` (`None` en los comandos
que registra `reg.command`; los comandos de plugins externos tienen uno) y lo construye el registro; el código que construye un literal `Command { … }`
debe añadirlo.
El tipo de tabla `builtin::Spec` y `builtin::add_commands` de `openecraft-api` se han
eliminado: un comando integrado es una entrada `CtxSpec` (`add_ctx_commands`).
`openecraft-cli plugins` lista los plugins cargados, *Herramientas › Gestionar plugins* en
el editor los activa y desactiva (el editor lo recuerda).

En *Plugins › Gestionar plugins*, introduzca una carpeta de plugin que contenga
`plugin.json`, o una carpeta superior cuyas subcarpetas contengan plugins, y haga clic en
*Cargar plugins*. El editor los carga para la sesión actual y recuerda las carpetas
utilizables para los inicios posteriores. Un plugin vecino que falla no impide recordar los
plugins que se cargaron.
`OPENECRAFT_PLUGINS` sigue disponible para la configuración basada en el entorno.

## Plugins de Rust

Los plugins integrados están en `crates/openecraft-api/src/builtin.rs` y sus submódulos y
se compilan en todas las interfaces (también en la versión web): las comprobaciones,
informes y exportaciones de proyecto de `openecraft-core`, estadísticas del proyecto,
comprobaciones del diseño del armario, fabricación del armario, ciclo de vida de los
artículos, y un plugin por área de comandos de proyecto (páginas, hojas, dibujo, cajas de
dispositivo, dispositivos, conectores, PLC, potenciales, ingeniería de procesos, esquemas
unifilares, tablas, ingeniería, electrotecnia, diseño del armario, salas, edificios, iluminación, bastidores de 19 pulgadas, tendido, cableado
de campo, cableado, mazos, integración, idiomas, elementos de biblioteca, estructura, regiones, propiedades, configurador,
bloques de informes, gestión del proyecto). Un área lista sus comandos en una tabla
`CTX_COMMANDS` de `CtxSpec` (`builtin/<area>.rs`), cuerpos que pasan por un `Ctx`; la línea de comandos y el servidor MCP los
ofrecen como herramientas junto a las herramientas de sesión de `cli/`. Las herramientas que una interfaz con
un proyecto abierto ejecuta ella misma, porque necesitan su historial de deshacer, su archivo o el
equipo (`undo`, `redo`, `project_info`, `set_project_info`, `assign_part`,
`add_title_block_image`, `batch`, `run_code`), se definen una sola vez en `openecraft_api::output::HOSTED`, y lo que
cambian en el proyecto es compartido; el servidor MCP y el asistente de IA del editor las ejecutan en el proyecto
abierto, cada cambio un paso de deshacer allí, y sus `find_tools` y `describe_tool` nombran las
herramientas del servidor sin interfaz que deja fuera, con el motivo. Las propias
comprobaciones del proyecto son entradas del registro de `openecraft_core::checks` (un
`Check` por área, con un nombre en snake_case), y las clases del registro, los parámetros y
las tablas se definen en
`openecraft_core::{ext, params, table}`. Un plugin implementa `Plugin`:

```rust
use openecraft_api::{param, Info, Kind, Plugin, Registry, Table, Text};
use openecraft_core::issue::{Issue, Severity};
use openecraft_i18n::tr_const;

pub struct Spares;

impl Plugin for Spares {
    fn info(&self) -> Info {
        Info { id: "spares".into(), name: Text::Borrowed(tr_const!("Spare parts")), version: "1.0".into(), description: Text::Borrowed("") }
    }

    fn register(&self, reg: &mut Registry) -> Result<(), String> {
        reg.command("set_spares", tr_const!("Sets the spare quantity of a part"), vec![param("number", Kind::Str, tr_const!("Part number"))], |prj, args| {
            // change `prj`, return JSON
            Ok(serde_json::json!({ "part": args.req("number") }))
        })
        .check("spares_missing", tr_const!("Spare parts"), |prj, analysis| Ok(vec![Issue::plain(Severity::Info, "nothing missing", None)]))
        .report("spares", tr_const!("Spare parts"), |prj, analysis| Ok(Table::new([tr_const!("Part")])))
        .keywords(["IEC 60300-3-4", "Spares"])
        .exporter("spares_csv", tr_const!("Spare parts (CSV)"), "csv", |prj| Ok(String::new()));
        Ok(())
    }
}
```

`accepts` (tras un `exporter_with`) declara los caracteres que el destino del exportador
añadido en último lugar acepta en los nombres (`Charset`: `Charset::iec_identifier()` para
las variables de PLC, `with_max_len`). El exportador convierte sus nombres con
`charset::Names` y los devuelve con el archivo como `Exported { content, changed }`; el
editor muestra los nombres cambiados tras la exportación, `export` de la línea de comandos y
de MCP los lista en `changed`, y `list_exports` indica el `accepts` de cada exportador.

Un perfil de exportación del proyecto (`set_export_profile`, `list_export_profiles`,
`remove_export_profile`; en *Perfiles de exportación del proyecto* en Archivo › Exportar) es
una exportación con sus ajustes para un destino: el exportador, el idioma, los valores de
sus parámetros como texto y los caracteres que acepta el destino. `export` lo toma como
`profile` (los demás parámetros indicados tienen prioridad); un exportador con `accepts`
recibe entonces esos caracteres como parámetro `charset` (el JSON de `accepts`;
`interchange::charset_of`) y escribe sus nombres con ellos en lugar de los suyos. Los esquemas de
importación y los perfiles de exportación son elementos de biblioteca (`import_scheme`,
`export_profile`; `library/general/`): una sincronización de biblioteca los toma de la biblioteca
maestra de la empresa (`set_library_master`, `sync_library`), y en la línea de comandos `import_into` y
`export` también encuentran uno de la biblioteca maestra que le falta al proyecto (el propio del proyecto con el
mismo nombre tiene prioridad). Una carpeta de un diseño anterior los guarda en su índice hasta el
siguiente guardado.

Las exportaciones de dibujos PDF, SVG, HTML, DXF y DWG admiten un marcado de revisión propio:
`style` (un estilo de revisión del proyecto por su nombre; vacío: el integrado) y `since` (la
revisión desde la que se marcan los cambios; vacío: la última liberada), los parámetros
`openecraft_core::exporters::{REVISION_STYLE, REVISION_SINCE}`. Un exportador de un plugin de
Rust que dibuja páginas añade ambos a sus parámetros y dibuja mediante `exporters::marked`, que
le da una copia del proyecto con ese marcado (`revision::set_marking`, que rechaza un nombre que
el proyecto no tiene) y un análisis con los cambios de la copia (`Analysis::with_changes`); sin
ellos recibe el proyecto y el análisis tal como son. El proyecto y la pantalla nunca cambian.
Las adiciones son compatibles con versiones anteriores; `API_VERSION` no cambia.

`keywords` son términos de búsqueda adicionales del informe añadido en último lugar, sin
traducir: las normas que sigue y otros nombres. El panel *Informes*, `list_reports`
(`search`) y el sitio web encuentran un informe por cada palabra de la búsqueda en su
título tal como se muestra, en su nombre o en una palabra clave, sin distinguir mayúsculas,
espacios ni puntuación (`Report::matches`), de modo que `VDE 0100 600` encuentra el informe
de inspección y ensayo por `DIN VDE 0100-600`.

Los informes que dependen del proyecto vienen de `reg.report_source(|prj, _steps| …)`: una función que los da para el proyecto solicitado, listados tras los informes fijos por `Plugins::reports_of(&prj)` (y encontrados por `Plugins::report_of`) en el panel *Informes*, `list_reports`, `report --kind`, las páginas de informe, los bloques de informes y el sitio web. Un nombre que ya tiene un informe fijo se omite. El plugin integrado `project_reports` publica así las definiciones de informe del proyecto (`forms.report_defs`, hoja de ruta 3.20): `define_report` guarda una, `list_report_definitions` las lista y `delete_report` elimina una; una definición se ejecuta sobre el proyecto para el que se solicita, por lo que su tabla sigue cada cambio de la definición. Un plugin externo los ofrece con `"report_source": true` en su respuesta a `describe`: el host solicita entonces `list_reports`.

Una definición de informe puede terminar en un paso de código (`ReportDef::code`): `reg.report_step(name, title, |prj, an, table| …)` recibe la tabla de la definición y entrega la tabla mostrada, para lo que los formatos no pueden expresar (diagramas, cálculos). La fuente de informes de `project_reports` recibe los pasos de todos los plugins activados (`reg.report_source(|prj, steps| …)`), de modo que un paso de cualquier plugin sirve a las definiciones de todos los proyectos; una definición que nombra un paso que ningún plugin activado tiene, o cuyo paso falla, da una tabla que lo dice (`Table::failed`: sus bloques de informes conservan sus páginas), nunca la tabla sin el paso. Una fila con más valores que columnas se rechaza, una más corta se completa. `list_report_steps` lista los pasos. Un plugin externo los declara con `report_steps` en su respuesta a `describe` y responde a la solicitud `report_step`.

Un paso registrado con `reg.report_step` lee todo, de modo que la definición que lo nombra se calcula de nuevo en cada análisis. `reg.report_step_reads(name, title, &[Area::…], |rd, table| …)` declara lo que lee el paso: recibe la tabla y un `Reader` de esas áreas (`Layout`, `Parts`, `Pages`, `Rest`, `Netlist`, `Open`, `Connections`, `Index`, `Ends`, `Forms`, `Template`, `Info`, `Printing`, `Routing`, `Field`), y la tabla de la definición se conserva mientras las áreas de la definición, las del paso y la definición sigan igual. Cada registro de un paso es otro para las consultas, de modo que un plugin cargado de nuevo nunca sirve una tabla de su paso anterior. `list_report_steps` da las áreas de un paso así como `reads`. Un plugin externo las declara con `reads` de un paso en `report_steps` (`layout`, `parts`, `pages`, `rest`, como en los informes): la solicitud `report_step` lleva entonces el proyecto solo con esas áreas; sin `reads`, o con un nombre que el host no conoce, el paso lee todo.

Las tablas de los informes son consultas (`openecraft_core::report_queries`): se conservan mientras el proyecto y el idioma no cambien. Un informe añadido con `reg.report(…)` lee todo, por lo que su tabla se recalcula con cada análisis, como antes. Un informe puede declarar lo que lee: `reg.report(…).reads(&[Area::Pages, Area::Rest, Area::Netlist], stamp, |rd| …)` (o `Report::reads` y `Report::areas` de uno integrado) da una función de un `Reader`, cuyo `view(&[Area::Pages, Area::Rest])` entrega el proyecto con solo esas áreas (el resto está vacío) y cuyos `netlist()`, `open()`, `connections()`, `index()`, `ends()`, `routing()` (el tendido 3D) y `field()` (el plan de campo) entregan lo que el análisis derivó; su tabla se conserva entonces mientras esas áreas, el idioma y el `stamp` opcional (un número para lo que el informe lee además, como los modelos de dispositivos de la simulación) no cambien. La lectura de un área no declarada la nombra `Analysis::reports_undeclared`; las pruebas de los informes comprueban que no hay ninguna. Un informe cuyas funciones se crean de nuevo para cada proyecto (una fuente de informes) fija `Report::key`, un número para lo que calcula: las consultas lo reconocen entonces por ese número en lugar de por las direcciones de sus funciones, y su tabla se conserva de un análisis a otro. Una definición de informe sin paso de código declara así lo que lee: `Area::Pages`, `Area::Rest` y `Area::Info`, más las áreas del análisis que toma su raíz (`Area::Netlist` para redes y canales de PLC, `Area::Open` para mangueras y tubos, `Area::Index` para lazos PCT, `Area::Index` y `Area::Connections` para marcadores y puntos de conexión, `Area::Connections` para conexiones, bornes, pines de conector y núcleos de cable, `Area::Routing` para rutas y haces, `Area::Field` para cables de campo, `Area::Netlist` y `Area::Open` para regletas de bornes, ninguna para elementos de regleta; la conexión equipotencial solo lee el proyecto); su clave es la propia definición, de modo que editar otra definición o un cajetín conserva su tabla. Su `stamp` es el de los ajustes de este equipo (`settings::stamp`), que un formato puede mostrar. Una definición con un paso de código que declara lo que lee añade las áreas del paso, y su registro a la clave; con otro lo lee todo. Una tabla fallida (un plugin sin respuesta a tiempo, un error) no se conserva: el siguiente análisis pregunta de nuevo. Los informes integrados portados de `project_reports` se ejecutan a partir de definiciones de informe incluidas con el programa (`report_def::shipped`: la lista de asignación PLC, la lista de tubos / tuberías, el resumen de lazos PCT, los esquemas de conexión de bornes, pines, equipos y cables, las listas de tendido y de haces, la vista general de regletas y la disposición de bornes), declaran lo que leen como las definiciones de un proyecto y mantienen sus nombres: una definición de un proyecto con uno de ellos se rechaza, con otro nombre puede mostrar las mismas filas. Las comprobaciones son consultas de la misma manera: `reg.check(…)` lee todo y se ejecuta con cada análisis; `reg.check(…).check_reads(&[Area::Pages, Area::Rest, Area::Netlist], |rd| …)` (o `Check::reading` de una integrada) encuentra las incidencias mediante el mismo `Reader`, y `Check::declared` compara en su lugar una parte del proyecto; sus incidencias se conservan en las `CheckQueries` de la `QueryDb` de la sesión mientras lo que leen y el idioma no cambien. `Area::Ends` (los extremos de hilos del análisis), `Area::Forms`, `Area::Template`, `Area::Info` (la información del proyecto) y `Area::Printing` (las capas y las revisiones con las que se imprime una página) sirven a informes y comprobaciones por igual. La lectura de un área que una comprobación no declaró la nombra `CheckQueries::undeclared`. Una entrada del registro es la unidad de la consulta; ningún front end guarda su propia caché al lado. Un informe de un plugin externo declara lo que lee con `reads` en su entrada de `describe`: una lista de `layout`, `parts`, `pages` y `rest`. La solicitud `report` lleva entonces el proyecto con solo esas áreas, y la tabla se conserva mientras no cambien; sin `reads`, o con un nombre que el host no conoce, el informe lo lee todo. Un plugin externo no tiene `stamp`. Una comprobación de un plugin externo declara lo que lee de la misma manera, con `reads` en su entrada de `describe`: la solicitud `check` lleva entonces el proyecto con solo esas áreas, y sus incidencias se conservan mientras no cambien.

Los textos dados como `&'static str` son entradas del catálogo en inglés (`tr_const!`,
véase AGENTS.md) y se muestran traducidos. Las incidencias de una comprobación llevan o
bien un texto terminado (`Issue::plain`) o bien, como las comprobaciones integradas, una
entrada del catálogo con sus argumentos
(`openecraft_core::issue!(Severity::Warning, target, "Cable {} defined {} times", tag, n)`),
que `Issue::message()` representa en el idioma actual; la herramienta `check` informa de la
plantilla como `key` junto al mensaje.

Un **esquema de códigos de letras** dice cómo se escriben las letras de los
identificadores de dispositivo: el código de cada clase de objetos de
`openecraft_core::letter_codes::CLASSES` (`relay`, `contactor`, `fuse`, `motor`,
`cable`, …), otros códigos aceptados tras `|`:

```rust
use openecraft_api::LetterScheme;

reg.letter_scheme(LetterScheme {
    name: "company_x".into(),
    title: "Company X".into(),
    description: "Two letters, contactors as KM".into(),
    codes: [("contactor".to_string(), "KM|QA".to_string()), ("relay".to_string(), "KA".to_string()), ("winch".to_string(), "MW".to_string())].into(),
    classes: [("winch".to_string(), "Winch".to_string())].into(),
    one_letter: false,
});
```

Un proyecto que elige el esquema (*Gestión de identificadores de estructura ›
Códigos de letras*, `letter_schemes`) lo guarda con sus códigos, de modo que sigue
siendo legible sin el plugin: los dispositivos nuevos reciben el primer código de su
clase, la comprobación *Códigos de letras de los identificadores de dispositivo*
notifica los identificadores cuyas letras no encajan con ninguno de los códigos (cuenta
un nivel más grueso o más fino, `Q` y `QAA` encajan con `QA`), y la conversión los
renombra. Una clase sin código conserva las letras del símbolo (con `one_letter` solo
la primera). Los esquemas integrados (IEC 81346-2:2009 con una o dos letras, IEC
81346-2:2019, DIN 40719-2) son entradas del plugin `structure`; `letter_schemes`
con `codes` lista las clases.

Un esquema puede aportar clases propias (`classes`, clave → título) con sus códigos:
los dispositivos las reciben como las integradas, por la clase asignada a ellos
(propiedad `device.letter_class`), por un símbolo de usuario o por el grupo de
productos de su pieza; la comprobación notifica un dispositivo de una clase que el
proyecto no conoce.

Una **vista** es un navegador o una lista de objetos como definición: los objetos de un
tipo (`root`, por ahora dispositivos) que `filter` conserva, agrupados nivel por nivel, con
un texto por columna. Solo contiene datos; el host la evalúa:

```rust
use openecraft_core::forms::{LevelKey, ReportRoot, ViewDef, ViewLevel};

reg.view(ViewDef {
    name: "devices_by_location".into(),
    title: "Devices by location".into(),
    root: ReportRoot::Device,
    levels: vec![ViewLevel { by: LevelKey::Format("device.location".into()) }],
    ..Default::default()
});
```

Un nivel agrupa por la estructura (`LevelKey::Structure`, como JSON
`{"by": "structure"}`), por el tipo (`{"by": "type"}`) o por el valor de un formato
(`{"by": {"format": "…"}}`); sin niveles, la vista es una lista. `leaf` es el título de un
objeto como formato, `sorts` dan el orden, y cada una de las `inputs` es un texto que
conserva los objetos en los que uno de sus formatos (`of`) lo contiene. El plugin integrado
`project_views` aporta `devices_by_structure` y `devices_by_type`, para las páginas
`pages` y `pages_by_structure` (niveles `section`, `page_tree` y `panel_layout`), y `connections` y `cables`. La raíz
`wire_unit` lista las unidades de numeración de las conexiones, a partir del análisis; una unidad es
el objeto `wire:<id>` de su primer hilo y sus formatos leen `wire.number`, `wire.points` y
`wire.name`. Las vistas `messages` (raíz `issue`: los mensajes de la comprobación por la categoría de su
comprobación, cada uno el objeto `issue:<key>` de su hallazgo; nombres `issue.severity`, `issue.check`,
`issue.message`, `issue.code`, `issue.page`, `issue.object`, `issue.category`, `issue.accepted`) y `comments`
(raíz `comment`: los comentarios de la revisión, `comment:<id>`; nombres `comment.number`, `comment.status`,
`comment.page`, `comment.author`, `comment.date`, `comment.text`, `comment.done`) son lo que muestran el panel
Mensajes y la lista del panel Comentarios. Un proyecto guarda vistas
propias (`forms.view_defs`), que `define_view` guarda y `delete_view` elimina.
`Plugins::views_of(&prj)` lista las vistas de los plugins y después las del proyecto
(`Plugins::view_of` encuentra una por su nombre); un nombre ya listado se omite.
`list_views` las lista y `run_view` muestra un grupo de una vista: los grupos que contiene,
cada uno con su `path` y su número de objetos, y los objetos directamente en él (desde
`offset`, como máximo `limit`). Un `path` indicado como `group` muestra ese grupo. Un plugin
externo las declara con `views` en su respuesta a `describe`.

Un **modelo de dispositivo** dice a la simulación qué es un símbolo colocado en el
circuito: las rutas entre sus puntos de conexión (contactos, cargas, fuentes) y qué mueve
su dispositivo. Es una función del símbolo colocado a su `Shape`, `None` para un símbolo
que no conoce:

```rust
use openecraft_api::DeviceModel;
use openecraft_core::parts::FnKind;
use openecraft_core::simulation::{Drive, Path, Shape};

reg.device_model(DeviceModel::new("beacons", "Beacons of company X", |_, symbol, _| {
    let lamp = Shape::new(FnKind::Signal, vec![Path::Load { a: 0, b: 1 }], Drive::None);
    (symbol.sym == "x_beacon").then(|| Shape { power: Some(12.0), voltage: Some(24.0), ..lamp })
}));
```

La simulación pregunta primero al modelo registrado en último lugar, de modo que un
plugin puede sustituir lo que un modelo integrado hace de un símbolo (plugin
`simulation`: `contacts`, `switches`, `protective_devices`, `loads`, `sources`,
`passing_devices`). `power` (W) y `voltage` (V) valen donde el proyecto no tiene datos
del dispositivo. El comando `simulate`, la comprobación *Escenarios de simulación*, los
informes de la simulación y la herramienta `simulation_step` construyen el circuito con
los modelos de todos los plugins activados.

## Plugins externos

Un plugin externo es un programa en cualquier lenguaje en una carpeta propia:

```
my_plugin/
  plugin.json
  main.py
```

```json
{
  "id": "my_plugin",
  "name": "My plugin",
  "version": "1.0",
  "description": "What it does",
  "api": 1,
  "run": ["python3", "main.py"]
}
```

`plugin.json` también puede decir `"graphics": false`: ninguna entrada del plugin lee los dibujos de las páginas, salvo que ella diga lo contrario (`graphics` de `describe`, más abajo).

Las carpetas que contienen carpetas de plugins se indican en la variable de entorno
`OPENECRAFT_PLUGINS` (separadas como `PATH`) para el editor y la línea de comandos, o con
`openecraft-cli --plugins <folder>`. Los plugins externos necesitan procesos y no están
disponibles en el navegador.

### Protocolo

Para cada petición OpenECraft inicia el programa (`run`, en la carpeta del plugin), escribe
un objeto JSON en su stdin y lee un objeto JSON de su stdout, ambos en UTF-8
(Python se inicia con `PYTHONUTF8=1` y `PYTHONIOENCODING=utf-8`; donde `python3` no está
instalado, como en Windows, se inicia `python` en su lugar). Cada petición
tiene `"api": 2`, un `method` y `lang`, el código del idioma en el que el host escribe sus textos (`en`, `de`, `fr`, …), para los textos que un plugin escribe en el idioma del usuario. Una respuesta `{"error": "message"}` (o un código de salida
distinto de cero, con el mensaje en stderr) es un error. Una respuesta de error puede nombrar el tipo del error con un `code` opcional, uno de los códigos de la [línea de comandos](command-line.md#códigos-de-error-y-archivo-de-registro) (`{"error": "No pump P9", "code": "not_found"}`); el host lo pasa a la línea de comandos, al servidor MCP y al editor, y un código desconocido o ausente es `failed`. Un plugin en Rust lo nombra con `openecraft_api::coded(ErrorKind::NotFound, message)`, una interfaz lo lee con `openecraft_api::kind_of`; `API_VERSION` no cambia. `project` es el proyecto como en
un archivo `.oec`. Un programa que no ha respondido al cabo de 5 minutos se detiene y la
petición falla. Los plugins se ejecutan con los derechos del usuario: cargue solo carpetas
de plugins en las que confíe.

Las peticiones incluyen además `project_features`, una matriz que anuncia lo que admite el
modelo del anfitrión en ejecución (`PROJECT_FEATURES` en `openecraft-api`); cada
característica se describe con los datos a los que afecta, por ejemplo
`directional_pin_contacts`, `explicit_wire_junctions`,
`directed_junction_paths`, `fluid_port_roles`, `wire_hide_labels` y
`scoped_connections`; con `simulation_scenarios`, el proyecto guarda los escenarios de la
simulación (`simulation.scenarios`). Los importadores pueden exigir características antes de devolver un
proyecto modificado; usar una CLI actualizada aparte no da estas características a un
editor más antiguo.

| Petición | Respuesta |
| --- | --- |
| `{"method": "describe"}` | `{"commands": [{"name", "help", "params": [{"name", "kind", "required", "help"}], "effect", "needs_project", "graphics", "right"}], "checks": [{"name", "title", "explanation", "scope", "pages", "reads": ["…"], "graphics", "trade"}], "reports": [{"name", "title", "keywords": ["…"], "reads": ["…"], "graphics"}], "exporters": [{"name", "title", "extension", "params", "accepts", "graphics"}], "importers": [{"name", "title", "extensions": ["…"], "params", "notes"}], "mergers": [{"name", "title", "extensions": ["…"], "params"}], "letter_schemes": [{"name", "title", "description", "codes": {"<class>": "QA\|FC"}, "classes": {"<class>": "<title>"}, "one_letter"}], "views": [{"name", "title", "root": "device", "filter", "levels": [{"by"}], "leaf", "sorts": [{"format", "descending"}], "columns": [{"header", "format", "width"}], "inputs": [{"name", "label", "of": ["…"]}]}], "prompts": [{"name", "title", "help", "params", "graphics"}], "device_models": [{"name", "title", "symbols": ["…"], "kind", "drive", "latching", "paths": [{"type", "a", "b"}], "power", "voltage"}], "ribbon": [{"command", "title", "group"}], "panes": [{"name", "title", "help"}], "symbols": [<user symbol>], "events": ["changed", {"event": "changed", "areas": ["…"], "kinds": ["…"], "objects": ["…"], "interval"}], "report_source", "report_steps": [{"name", "title", "reads": ["…"]}], "translators": [{"name", "title", "help"}], "plc_gateways": [{"name", "title", "run": ["…"], "params"}]}` (`report_source`: el plugin responde a `list_reports`; `report_steps`: pasos de código de definiciones de informe, a los que responde `report_step`; un host que no los conoce los ignora) (todas las listas son opcionales, también `params` de los exportadores, `keywords` de los informes y `scope` de las comprobaciones: `"local"` cuando los hallazgos dependen solo de los objetos consultados y sus vecinos, `"global"` (por defecto) cuando dependen de todo el proyecto, como los nombres duplicados; un host que no conoce `scope` lo ignora; `explanation` de una comprobación dice qué significan sus mensajes y cómo corregirlos, mostrado con cada mensaje en el panel Mensajes y dado por las herramientas `check` y `list_checks`; `notes` de un importador es `true` cuando el plugin responde a `import_notes`; los esquemas de códigos de letras y las vistas son solo datos, no sigue ninguna petición; `graphics` de un comando, una comprobación, un informe, un exportador o un prompt es `false` para uno que no lee ningún dibujo, ver más abajo; una vista que el host no puede evaluar, por ejemplo con un formato incorrecto, hace que se rechace el plugin) |
| `{"method": "command", "name", "params": {…}, "project": {…}}` | `{"result": <any JSON>, "project": {…}}` – `project` solo si el comando lo modificó |
| `{"method": "check", "name", "project"}` | `{"issues": [{"severity": "error" \| "warning" \| "info", "message", "page": <page index>, "item": <item id>, "objects": [<id>, …], "discriminator", "fix": {"title", "command", "args"}}]}` – `page` / `item` / `objects` / `discriminator` / `fix` opcionales; `page` sola señala la página, una página que el proyecto no tiene no señala nada. `objects` nombra otros objetos del mensaje y `discriminator` distingue los mensajes sobre los mismos objetos: ambos forman su clave, por la que se reconoce un mensaje aceptado (sin `discriminator`, el texto los distingue). `fix` ofrece una corrección rápida: el comando `command` de los plugins con sus `args`, ofrecido como `title` en el panel Mensajes y dado por la herramienta `check`. Una comprobación que declara `"pages": true` en `describe` es local y una ejecución sobre algunas páginas la consulta en una petición con `"pages": [<page index>, …]`: responde con los mensajes de esas páginas (el host solo guarda esos) |
| `{"method": "report", "name", "project"}` | `{"headers": ["…"], "rows": [["…"]], "targets": [{"page": <page index>, "item": <item id>}]}` – `targets` opcional, uno por fila (`null`: ninguno): adónde lleva la fila, un enlace en la página de informe y en el PDF; `item` opcional, una página que el proyecto no tiene no lleva a ninguna parte |
| `{"method": "list_reports", "project"}` | `{"reports": [{"name", "title", "keywords": ["…"], "reads": ["…"]}]}` – solo se solicita a un plugin con `"report_source": true`: los informes que ofrece para este proyecto, cada uno ejecutado con `report` como uno fijo; un nombre que ya tiene un informe fijo, o uno que no está en snake_case, se omite, y un error no lista ninguno |
| `{"method": "report_step", "name", "headers": ["…"], "rows": [["…"]], "targets": [{"page", "item"}], "widths": [1.0], "sum_rows": 1, "not_summed": [<column>], "tag_columns": [<column>], "device_link_columns": [<column>], "project"}` | `{"headers": ["…"], "rows": [["…"]], "targets": [{"page", "item"}], "widths", "sum_rows", "not_summed", "tag_columns", "device_link_columns"}` – solo se solicita a un plugin con `report_steps`: la tabla de una definición de informe que nombra el paso, encabezados traducidos, `targets` uno por fila (`null`: ninguno); la respuesta es la tabla mostrada, leída como la respuesta a `report`; `widths` (anchos relativos de las columnas), `sum_rows` (cuántas de las últimas filas son totales y no datos), `not_summed` (columnas cuyo valor allí no es una suma), `tag_columns` (columnas de identificadores de dispositivo) y `device_link_columns` (columnas cuyos identificadores llevan a sus dispositivos) son opcionales: si faltan, siguen valiendo los de la petición cuando los encabezados son los mismos |
| `{"method": "pane", "name", "project"}` | como `report`: la tabla que muestra el panel |
| `{"method": "event", "event": "changed", "revision", "pages", "enclosures", "areas", "everything", "steps": [{"seq", "kind", "origin", "command"}], "objects": {"<change>": {"<object>": [<id>, …]}}}` | cualquier respuesta; un `error` se muestra, el cambio se queda |
| `{"method": "events", "event": "changed", "since", "events": [{"revision", "pages", "enclosures", "areas", "everything", "steps", "objects"}]}` | cualquier respuesta; un `error` llega con el evento siguiente, y los eventos se envían de nuevo con la petición siguiente |
| `{"method": "export", "name", "params": {…}, "project"}` | `{"content": "file content", "changed": [{"from", "to"}]}` (texto; `changed` opcional: los nombres que el plugin cambió porque el destino no los acepta, según declara `accepts` de `describe` (`{"extra": "_", "replacement": "_", "unicode", "max_len", "no_leading_digit", "collapse"}`); las interfaces los muestran; `params` contiene lo que pasó la interfaz: por convención `page`, el nombre de una página, y `file`, el nombre del archivo; `charset`, los caracteres de un perfil de exportación, a un exportador con `accepts`) |
| `{"method": "import", "name", "params": {…}, "data": "<base64>"}` | `{"project": {…}, "left_out": ["…"]}` – `data` es el contenido del archivo, codificado en base64; `left_out` (opcional) dice en frases lo que el archivo contiene y el proyecto no |
| `{"method": "import_notes", "name", "data": "<base64>"}` | `{"notes": ["…"]}` – solo se pide a un importador descrito con `"notes": true`: lo que hay que saber del archivo antes de importarlo, en frases; a una frase pueden seguirle líneas de detalles (tras `\n`), que el editor enumera debajo |
| `{"method": "merge", "name", "params": {…}, "data": "<base64>"}` | `{"system": "…", "records": [{"kind": "device", "foreign": "…", "key": "…", "fields": {"description": "…", "part": "…"}, "source": {"<column>": "…"}}], "left_out": ["…"]}` – solo se pide a un merger listado en `mergers`; `source` (opcional): las columnas del registro tal como las nombra el archivo, leídas por un esquema de importación; `left_out` (opcional) como en `import` |
| `{"method": "prompt", "name", "params": {…}, "project"}` | `{"text": "la solicitud para el modelo"}` – solo se pide para una instrucción de `describe` |
| `{"method": "translate", "name", "lines": ["…"], "source", "target"}` | `{"translations": ["…", null]}` – solo se pide para un traductor de `describe`: una traducción por línea, en el orden de `lines` (`null`: ninguna); la solicitud contiene las líneas y los códigos de idioma, nunca el proyecto |

Un botón de la cinta de opciones de `ribbon` es un dato: el `command` del plugin que inicia (uno
que el plugin describe; si no, el plugin no se carga), su `title` (por defecto: el nombre del
comando) y su `group` (por defecto: el nombre del plugin). El editor muestra los botones en la
pestaña Plugins de la cinta de opciones; `plugins` los lista. No sigue ninguna solicitud.

Un panel de `panes` es una tabla del proyecto abierto: su `name`, su `title` (por defecto: el
nombre) y su `help` (lo que muestra). El editor lo muestra en Ver › Paneles › Paneles de
plugin y lo vuelve a pedir tras cada cambio del proyecto (`pane`, respondido como `report`);
`plugin_pane` lo lee en la línea de comandos y en MCP. Un plugin integrado añade uno con
`reg.pane(name, title, help, |prj| …)`.

Un símbolo de `symbols` es un símbolo de usuario tal como lo guarda un archivo de proyecto
(`UserSymbol`: `key`, `name`, `library`, `letter`, `prims`, …); su clave empieza por `user:` y
ningún otro plugin la tiene. Un comando que lo nombra como `symbol` (`place_symbol`) pone la
definición en la biblioteca del proyecto en el mismo paso, y Añadir símbolos de plugins en la
pestaña Plugins los añade todos, de modo que el proyecto los dibuja sin el plugin. El
proyecto conserva su definición: ni una versión posterior del plugin ni un símbolo del plugin
con una clave que el proyecto tiene la sustituye; conviene usar claves propias
(`user:<plugin>_…`). `plugins` lista sus claves. Un plugin integrado añade uno con `reg.symbol(…)`.

Un evento de `events` avisa al plugin de que el proyecto ha cambiado: `changed` es el único por
ahora (otro nombre impide cargar el plugin). Llega después de confirmar el cambio, uno por paso,
lote o deshacer, desde el editor, la línea de comandos y MCP por igual, y un proyecto abierto no
es un cambio. Nombra lo que cambió, nunca los valores: los identificadores ocultos de las
`pages` y los `enclosures`, las demás `areas` (`pages`, `layout` o un campo del proyecto), o
`everything`. No lleva el proyecto, para que un evento cueste poco; el plugin lee el proyecto
con su siguiente comando. Un error que el plugin responde se muestra y el cambio se queda. El
editor no espera al plugin: lo que cambia mientras trabaja es un solo evento después. La línea
de comandos y MCP esperan. Un programa que no ha respondido a un evento tras 30 segundos se
detiene. Un
plugin integrado añade un manejador con `reg.on_change(name, |prj, event| …)`, que lee el
proyecto y no puede cambiarlo.

Una entrada de `events` también puede ser un objeto, `{"event": "changed", "areas": ["layout"]}`:
el plugin solo recibe entonces esas áreas, `pages` (los identificadores de las páginas y la
lista de páginas), `layout` (los identificadores de los armarios y la disposición) o el nombre
de un campo (`devices`, `parts`, `structures` …), y no recibe ningún evento de un cambio sin
ellas; un evento de `everything` llega a todos los plugins. `steps` lista los pasos del registro
que hicieron el cambio, el más antiguo primero: `kind` (`do`, `undo` o `redo`), `origin`
(`editor`, `cli`, `mcp`, `plugin` o `import`) y `command` (vacío para una edición en el
editor). Un plugin integrado se suscribe con `reg.on_change_of(name, Subscription::areas(&["layout"]), |prj, event| …)`.
Un host anterior no conoce la forma de objeto y rechaza todo el `describe`: un plugin que la usa
declara `"api": 2` en `plugin.json`, para que un host anterior a la API 2 indique que necesita un
OpenECraft más reciente. Un host anterior no envía `steps`; `API_VERSION` sigue igual.

`objects` contiene los identificadores de los objetos por tipo de cambio, `created`, `changed`,
`moved` (un símbolo colocado en otro lugar de su página, o un objeto movido a otra página) o
`deleted`, y por tipo de objeto: `page`, `symbol`, `wire`, `text`, `shape`, `dimension`, `image`,
`ref_drawing`, `conn_def`, `cable_def`, `junction`, `structure_box`, `macro_box`, `region` o
`device`. Un lote de 1.000 movimientos es un solo evento con 1.000 identificadores. Cuando los
pasos cambiaron objetos que no nombran (la fusión de un proyecto compartido, un nivel de la
estructura renombrado), el evento indica `everything`. `kinds` y `objects` de una entrada de
`events` suscriben a esos tipos de cambio y de objeto (cada uno vacío para todos): el plugin solo
recibe sus identificadores, y las `areas` que nombra al lado; un nombre mal escrito hace que se
rechace el plugin. Sin `kinds` ni `objects`, el evento conserva todos sus `objects`. Un plugin
integrado se suscribe con
`reg.on_change_of(name, Subscription::objects(&["moved"], &["symbol"]), |prj, event| …)`. Los objetos
de una página creada o eliminada se listan con ella.

Una entrada de `events` con `"interval": 2` (segundos, de 1 a 3.600) agrupa los eventos: el
plugin recibe como mucho una petición `events` en ese tiempo, con los eventos en orden. Diez
cambios rápidos son una petición con diez eventos. Cada paso tiene `seq`, su número en el
registro; `since` es el último paso que el plugin recibió antes. Una petición que falla se envía
de nuevo con los eventos siguientes y el mismo `since`, de modo que ninguno se pierde; su error
se muestra con el evento siguiente. Más de 200 eventos en espera (los pasos que guarda el
registro) se convierten en uno de `everything`. Cuando el plugin se descarga o el programa
termina, lo agrupado se envía enseguida. Un anfitrión anterior ignora `interval` y envía
peticiones `event`.

Clases de parámetros: `str`, `int`, `num`, `bool`, `ids` (lista de identificadores de
elemento), `points` (lista de `[x, y]` en mm), `object` (objeto JSON), `list` (arreglo JSON;
un anfitrión anterior no lo conoce). `required` es `true`
por defecto. Un parámetro también puede declarar `values` (el conjunto fijo
que puede tomar un texto), `minimum` y `maximum` (de un número) y un
`default`; el anfitrión los comprueba y los muestra en el JSON Schema de la
herramienta (`enum`, `minimum`, `maximum`, `default`).

Un modelo de dispositivo de `device_models` son datos: los `symbols` (claves) que
representa, el `kind` de la función como en las piezas (`Coil`, `Signal`, `No`, …), el
`drive` (`none`, `hand`, `sensor`, `overload`, `protection` o `coil`: sus cargas son la
bobina que mueve el dispositivo), `latching` para un dispositivo accionado a mano que se
queda donde se puso, y las `paths` entre puntos de conexión, cada uno dado por su índice
o su designación: `{"type": "pole", "a": "13", "b": "14", "closes": true}` (un contacto,
cerrado mientras el dispositivo está activado, con `"closes": false` mientras está
desactivado), `{"type": "link", "a", "b"}` (siempre conductor),
`{"type": "load", "a", "b"}`, `{"type": "source", "plus", "minus"}` y
`{"type": "diode", "anode", "cathode"}` (conductor solo del ánodo al cátodo). `power`
(W) y `voltage` (V) valen donde el proyecto no tiene datos del dispositivo. Un símbolo cuyos
puntos de conexión el modelo no encuentra se deja a los demás modelos; no sigue ninguna
petición.

Un comando que responde con un error deja el proyecto sin cambios, también en el editor y
en el servidor MCP.

Los identificadores de estructura están en forma de texto en `project.structures` (`entries` por aspecto, como en un archivo de plantilla de estructura), sin los ids ocultos de sus niveles. El host traslada los ids al proyecto con el que responde un comando, por aspecto e identificador; un proyecto devuelto con filas `segments` también funciona. Una entrada puede tener una `sort_key`, el lugar manual del identificador entre los de su nivel (`move_structure`): opcional, caracteres en base 62 (`0-9A-Za-z`) que no terminan en `0`, comparados en simple orden de bytes (`"10"` va antes que `"2"`); los identificadores con clave van antes que los que no la tienen, que siguen por texto, y un nivel con una clave que rompe estas reglas recibe claves nuevas en su siguiente movimiento. Un plugin que omite las claves conserva el orden que tenía el host. `API_VERSION` no cambia.

El número de una conexión está en sus puntos de definición de conexión, `conn_defs[].number` (y `fixed`), la fuente. Para los plugins escritos antes, el host también lo pone en cada hilo de la conexión en el proyecto que envía, `wires[].number` (y `number_fixed: true` donde está fijado a mano): un espejo, no guardado con el proyecto. Un número de hilo que un comando devuelve tal como lo recibió no cambia nada; uno cambiado pasa a ser el número de su conexión, sea cual sea el hilo que lo lleva (de varios hilos cambiados de una conexión, el último); uno vacío no quita ningún número. `API_VERSION` no cambia.

El orden de los bornes de una regleta y de los pines de un conector está en sus símbolos, `pages[].symbols[].sort_key` (hoja de ruta 2.21): una clave como las de `structures`; un símbolo sin clave se ordena por su designación entre los que tienen una. `strips[].order` y `plugs[].order` ya no existen; un proyecto con el que responde un plugin escrito para la API 1 los ve convertidos en claves. `API_VERSION` es 2 a partir de este cambio. El nivel de un borne de un bloque de varios niveles es `pages[].symbols[].level` (2 a 9; si falta: 1), y `block` el id oculto del borne sobre cuyo bloque está (si falta: ninguno); `strips[].levels` tampoco existe ya y se convierte del mismo modo en niveles y bloques.

Los puentes de una regleta son enlaces entre sus bornes, `strips[].links` (hoja de ruta 2.21): cada uno tiene los extremos `a` y `b` (`symbol`, el id del símbolo del borne, y `point`, el id de su punto de conexión, omitido para el borne entero) y `kind` (`PlugIn`, `Saddle`, `Wire` o `Busbar`, omitido para `PlugIn`). Los bornes unidos por enlaces son un puente; el número que muestra `get_strip` se cuenta 1 … n en el orden de la regleta y no se guarda. `strips[].jumpers` y `strips[].jumper_kinds` (puentes por número) se leen de proyectos anteriores y de la respuesta de un plugin y se convierten en enlaces. `API_VERSION` sigue siendo 2.

Una revisión guarda el proyecto completo de su liberación en `revisions[].project` (sin revisiones ni comentarios), y un estado del proyecto guardado a mano es una revisión con el `state` `checkpoint`, que no bloquea páginas ni toma un índice de revisión (#1178). `baselines` ya no existe: un proyecto con el que un plugin responde con `baselines` los ve convertidos en revisiones. `API_VERSION` sigue siendo 2.

Los esquemas de numeración del índice de revisión son `revision_marking.index_schemes` (hoja de ruta F19.4), elementos de biblioteca del tipo `revision_index_scheme`: cada uno tiene un `name` y `elements`, un separador (`{"kind": "separator", "text": "Rev. "}`) o el único contador (`{"kind": "counter", "characters": "AKS", "width": 2, "filler": "0"}`, numérico sin `characters`). `revision_marking.index_scheme` es el ID de biblioteca del esquema que usa el proyecto; vacío, el índice cuenta como antes (A, B, ... Z, AA). `API_VERSION` sigue siendo 2.

Los valores de las propiedades están en SI (#1211): los números integrados con unidad (`device.rated_power` en kW, longitudes en mm, tiempos en ms, temperaturas en °C …) son magnitudes, guardadas en `property_rows` en la unidad SI de su grupo y ya no en los `values` de su objeto. `get_properties` da `value` en SI (`"5500"` para 5,5 kW) y `unit`, esa unidad SI (`"W"`; `null` para una propiedad que no es una magnitud); `display` queda en la unidad de la propiedad (`"5.5 kW"`). `set_properties`, `set_project_defaults` y los `values` de una región toman un número en SI o un número con unidad (`"5.5 kW"`). Todo otro valor integrado guardado es también una fila de `property_rows` (#1211, paso a2) y ya no una entrada de `values`: los números y los valores sí / no con su tipo, los demás valores y un texto que no se lee como su tipo (`"007"`) como texto. Solo los valores que el modelo lee sin el proyecto quedan en `values` (`page.explicit_wire_junctions`, `page.use_drawn_wire_targets`, `page.cable_per_connection`, `function.cable`, `function.connection_scope`, `function.unused_pins`, `function.plc_*`). `API_VERSION` sigue siendo 2.

Cada página de `project` tiene un tipo `kind`: `"Schematic"`, `"Cover"`, `"Overview"`,
`"Graphic"` o `"Document"`, y para una página que muestra algo del proyecto, lo que
muestra: `{"Report": "terminal_diagram"}` (un informe por su nombre en `list_reports`,
también el de un plugin), `{"Mounting": 12}` y `{"Drilling": 12}` (el identificador de
la envolvente). Un proyecto que OpenECraft no puede leer se rechaza con el lugar del
error (`pages[2].kind.Report: invalid type: unit variant, expected newtype variant`).

Una página de informe de un informe de plugin se calcula cada vez que se dibuja: en el
editor y en cada exportación (PDF, SVG, DXF, DWG, el PDF de un archivo) de un host que
ha cargado el plugin. Donde el plugin no está cargado, la página muestra su tabla
congelada (`report.frozen` de la página) si tiene una, si no una nota de que el informe
no está disponible. Una tabla congelada guarda en `links` adónde llevan sus filas: por
fila `[<page id>, <item id>]` (elemento 0: la página) o `null`.

Un comando que construye una serie de páginas rellena la página de inicio de un proyecto
nuevo (su única página, una página de esquema sin contenido;
`openecraft_core::ops::blank_page` en Rust) y mantiene su nombre, en lugar de añadir una
página al lado. Las páginas que añade toman nombres que el proyecto aún no tiene: la
comprobación avisa de un nombre de página usado dos veces.

`effect` de un comando dice lo que hace: `read` (solo lee: el proyecto queda como está),
`add` (solo añade al proyecto) o `change` (puede cambiar, sustituir o quitar lo que hay;
el valor por defecto). El servidor MCP lo pasa como anotaciones de la herramienta
(`readOnlyHint`, `destructiveHint`), según las cuales un cliente decide si pregunta a su
usuario antes de una llamada; un plugin en Rust lo dice con `.effect(Effect::Read)`
después de `reg.command(…)`; `.scope(Scope::Local)` después de `reg.check(…)` dice que una
comprobación solo lee lo que tiene cerca, y `Check::declared(name, title, read, run)`
crea una comprobación que solo se ejecuta de nuevo cuando cambia su parte del proyecto
(lo que devuelve `read`); `.check_reads(areas, run)` tras `reg.check(…)` crea una que solo se
ejecuta de nuevo cuando cambian esas áreas. El título de una herramienta es su nombre en palabras
(`set_spares`: *Set spares*).

`needs_project` de un comando es `false` para uno que no lee ningún proyecto, solo datos propios
(la biblioteca suministrada, como `library_items`): el editor (sin proyecto abierto), la línea de comandos y
el servidor MCP lo ejecutan antes de que haya un proyecto abierto, sobre un proyecto vacío que luego
se descarta; el valor por defecto es `true`. Solo un comando con el efecto `read` puede decirlo: un
plugin que lo declara para otro comando se rechaza al cargarlo, para que ningún cambio se pierda sin
aviso. Un plugin en Rust lo dice con `.without_project()` después de `reg.command(…)` y `.effect(Effect::Read)`.

`right` de un comando nombra el derecho por función que necesita además del derecho a cambiar lo que cambia (hoja de
ruta 4.11): `edit_library`, `edit_parts`, `generate`, `release` o `export`; un plugin en Rust lo dice con
`.right("edit_library")` después de `reg.command(…)`. Cada comando se ejecuta con los derechos del usuario sobre el
proyecto abierto (`Plugins::set_rights`, un proyecto compartido: dados por el servidor de proyectos): un derecho que
falta, o un paso que cambia una página sin `edit_pages` o datos del proyecto sin `edit_project`, se rechaza con el
tipo de error `refused` y el proyecto queda como estaba, en el editor, en la línea de comandos y en MCP por igual.
Leer no necesita ningún derecho por función, salvo `export`. Los registros de revisión y los resultados de inspección
necesitan `review` o un derecho de edición, y empezar, liberar o
eliminar una revisión (también con `start_revision`) necesita `release`.

`graphics` de un comando, una comprobación, un informe, una exportación o un prompt de `describe` es `false` para uno
que no lee ningún dibujo (`document`, `shapes`, `dimensions`, `images` y `ref_drawings` de una página): sus
peticiones reciben entonces `project` en la forma de ingeniería, cada página sin estos cinco campos, también las
páginas de `revisions` y de su `project` y las aparcadas por `model_options`, de modo que una carpeta de proyecto, que lee
el dibujo de una página solo cuando hace falta, no lee ninguno para él. `"graphics": false` en `plugin.json` es el
valor por defecto de cada entrada del plugin, también de sus paneles, pasos de informe y fuente de informes,
que no tienen `graphics` propio; sin ninguno de los dos, una entrada recibe el proyecto entero, como
antes. Una página del proyecto con el que responde un comando conserva el dibujo de la página enviada con su `id`
(aparcada o no); una página respondida con un `id` nuevo es una página nueva y no conserva ninguno, mientras que la
página del `id` anterior se borra con su dibujo. Una revisión respondida representa a la enviada con su
`name` (en su orden donde los nombres se repiten), si no, cuando se renombró, a la siguiente enviada que ningún nombre
tomó; sus páginas y las de su `project` conservan solo los dibujos de las páginas de esa. Las páginas de una revisión que el
comando añade conservan los del proyecto. Con `"graphics": false` el comando responde sus páginas sin dibujos, y un
dibujo respondido para una página enviada sin dibujo es un error, pues sustituiría un dibujo que el plugin nunca vio:
cada página se envía sin dibujo, así que un comando así no puede añadir una forma, una cota ni una imagen a una página
existente, ni siquiera a una sin nada dibujado, solo a una página que añade; un comando que dibuja en páginas
existentes dice `"graphics": true` u omite el campo. Si no, una página conserva el dibujo enviado donde su dibujo es
ese, comparado por el hash de su archivo gráfico, y un dibujo respondido para una página sustituye al enviado. Un
comando que cambia un campo de una página de una carpeta de proyecto escribe un archivo de página. `API_VERSION` sigue
igual.

Cada comando integrado con el efecto `change` toma el parámetro `start_revision` (`openecraft_api::START_REVISION`, en la
descripción del comando): cuando el cambio editaría páginas liberadas, el host inicia la revisión siguiente justo para
esas páginas y ejecuta el comando otra vez, en el mismo paso de deshacer; sin él el comando falla con un error que nombra
las páginas y el parámetro. Un comando rechaza páginas liberadas con `openecraft_core::model::released::Refusal`
(`refuse()` es el texto del error); un plugin en Rust o externo solo tiene el parámetro si lo declara él mismo.

Las ejecuciones de comprobación con alcance (una página, la selección, un nodo de estructura, un dispositivo,
solo los mensajes aceptados; herramienta `check`) ejecutan una comprobación local con una entrada para algunas páginas
solo en las páginas del alcance, en una llamada: `Check::on_pages(run)` o `.check_pages(|prj, analysis, pages| …)` después de
`reg.check(…)` dan esa entrada, `Plugins::check_run(prj, analysis, &CheckRun { … }, previous)` comprueba un alcance.
Cualquier otra comprobación se ejecuta entera, y solo se guardan sus mensajes en las páginas u objetos del
alcance: un mensaje está en el alcance por su página o por cualquiera de sus objetos (su elemento y `objects`);
un mensaje sin página ni objetos no pertenece a ningún alcance salvo al proyecto entero.

Una comprobación nombra su oficio con `Check::of_trade("fluid")` o `.check_trade("fluid")` después de `reg.check(…)`,
un plugin externo con `"trade"` en `describe` (`electrical`, `fluid`, `process`, `installation`, `mechanical`; vacío,
por defecto: todos los oficios). Un esquema de comprobación que solo conserva algunos oficios
(`set_check_scheme_trades`) no ejecuta las comprobaciones de los demás; una comprobación sin oficio se ejecuta con
cualquier esquema. `list_checks` nombra el oficio de cada comprobación.

`describe` se pide una vez cuando se carga el plugin; las comprobaciones se ejecutan tras
cada cambio del proyecto en el editor, por lo que deben responder con rapidez. Los ajustes
de comprobación del proyecto se aplican también a las incidencias de los plugins: una
comprobación se puede desactivar por su nombre, y sus mensajes sin plantilla comparten el
nombre de la comprobación como código (los cambios de nivel se aplican entonces a todos
ellos) y se pueden aceptar uno a uno.

Los artículos pueden fijar `symbol` a la clave de una definición de símbolo del proyecto.
La lógica compartida de colocación de artículos usa esa definición en el editor, la CLI y
MCP. Una clave vacía mantiene la selección existente basada en plantillas. `source_data` en
los artículos y en las definiciones de símbolo puede conservar identificadores del
importador y propiedades del proveedor como JSON.
`Project.import_sources` asigna identificadores de origen estables a conjuntos de datos
JSON, incluidos los registros que no tienen una superficie de edición nativa. Estos campos
son opcionales para los archivos más antiguos.

Los clips de macro nativos portables pueden llevar `symbol_defs`, una matriz de
definiciones de símbolo del proyecto. Insertar un clip instala las definiciones que faltan
y renombra las claves entrantes en conflicto, conservando las ediciones locales y
actualizando las instancias entrantes. El mapa opcional `devices` y la matriz `parts`
llevan las asignaciones de dispositivos y los registros de catálogo.
La inserción renombra las asignaciones de dispositivos junto con sus instancias e instala
los artículos que faltan sin sobrescribir los registros de catálogo locales. `Part.symbol`
sigue a las definiciones renombradas.
Las vistas previas de macro resuelven las definiciones incluidas antes de consultar el
proyecto de destino.
El
comando `insert_macro` acepta una macro nativa como cadena JSON más `page`, `x`
e `y`. Una macro con `autoconnect` (una macro de ventana de EPLAN, que no contiene
cables) traza las conexiones automáticas entre sus propios objetos, que pertenecen a su
caja de macro; el resultado las cuenta en `wires`. El editor, la CLI y MCP exponen el mismo comando. Los objetos de parámetros grandes
de la CLI se pueden suministrar como `--json @parameters.json` para evitar los límites de
argumentos del intérprete de comandos.
Una macro puede llevar `properties`, las definiciones de propiedades de usuario que usan
sus valores (opcional; las macros antiguas no tienen). Al insertar una macro, el ajuste
de proyecto `accept_properties_from_macros` (`ask`, `always`, `never`) decide si las
definiciones que faltan en el proyecto se fusionan en su base de propiedades (por ID y
luego por clave, como `import_property_library`). `insert_macro` trata `ask` como
`always`; solo el editor pregunta. Una definición cuyo ID ya tiene otra definición del
proyecto recibe un ID nuevo. `set_accept_properties_from_macros` (`value`: `ask`,
`always` o `never`; sin `value` informa del ajuste) cambia el ajuste.
Los pines de los símbolos de usuario pueden fijar `internal: true` para los nodos de
fijación de puentes. Siguen participando en los puentes locales pero no aparecen como
extremos físicos de dispositivo. Un hilo que pasa por un pin interno se conecta a él; los
demás pines necesitan allí un extremo de hilo.
`list_nets` expone la pertenencia nativa por identificador de símbolo e índice de pin
basado en cero; su matriz `pins` contiene los extremos físicos de dispositivo. La matriz
adicional `connection_points` incluye los puntos de fijación de nodos de conexión y de
puentes internos que pertenecen a una red cableada o física, sin añadir extremos de
dispositivo ni redes vacías. Los importadores pueden verificar los caminos que terminan en
estos puntos mediante el mismo comando en el editor, la CLI y MCP.
`bridge_terminals` es verdadero por defecto y se puede desactivar para tramos de hilo
individuales.
`list_connections` devuelve los destinos físicos de hilo de pin a pin como objetos `from` y
`to` que contienen un identificador de símbolo y un índice de pin basado en cero, junto con
el potencial, el número de conductor, el color, la sección, el cable y el núcleo. Los
puentes internos de dispositivo conservan la continuidad eléctrica sin crear hilos externos
de fabricación.
Los símbolos de nodo de conexión de usuario pueden fijar `directed_junction: true`: sus
`bridges` describen entonces también los caminos físicos de destino entre puertos
separados. `set_symbol_junction_paths`
acepta una clave de símbolo y `paths: {"links": [[0, 1], [0, 2]], "directed": true}`;
el editor de símbolos expone los mismos caminos. La propiedad de página
`page.use_drawn_wire_targets` conserva las derivaciones explícitas en los puntos de
conexión de los dispositivos y sigue los hilos a través de los puentes internos de los
dispositivos. En esas páginas y en las páginas con nodos de conexión explícitos, los pines
de un símbolo en la misma posición cuentan como una sola fijación.
Los símbolos de usuario pueden suministrar `pin_directions`, un mapa de índices de pin
basados en cero a máscaras de dirección locales (arriba 1, derecha 2, abajo 4,
izquierda 8). Las entradas omitidas permiten todos los lados; cero desactiva los contactos laterales
automáticos. Las direcciones siguen el giro y la simetría de la instancia. Los extremos de
hilo guardados siempre conectan. `set_pin_connection_directions`
acepta `symbol`, `pin` y `directions` (`"up,right"`, `"all"` o `"none"`); el
editor de símbolos expone las mismas direcciones. Los hilos automáticos nuevos usan estas
direcciones.
Los símbolos de usuario también pueden suministrar `pin_label_sides`, un mapa de índices de
pin basados en cero al lado (`left`, `right`, `above`, `below`, en la orientación propia
del símbolo) que la colocación automática prueba primero para la designación de ese punto
de conexión; si está ocupado, siguen los demás lados. `set_pin_designation_side` acepta
`symbol`, `pin` y `side` (uno de ellos o `auto`); el editor de símbolos expone los mismos
lados.
La propiedad de página `page.explicit_wire_junctions` hace que los cruces de un extremo con
el interior de un hilo no conduzcan salvo que un nodo de conexión los una, y los puertos de
dispositivo conectan solo con extremos de hilo dibujados. Las fijaciones internas de
carril y los puertos de nodo de conexión conservan los contactos laterales. Los puntos de
conexión dibujados y las comprobaciones de extremos abiertos usan las mismas reglas.
`device_box_roles` añade `SymbolInst.box_role` a las cajas de dispositivo: `extension` añade puntos de conexión al
dispositivo del identificador de la caja, `view` muestra puntos de conexión que ya tiene y los conecta entre
páginas por dispositivo y designación; el valor por defecto `device` se omite en el archivo.
Una instancia de interrupción puede almacenar `function.connection_scope` en sus `values`.
Los puntos se conectan y se referencian de forma cruzada solo con otros del mismo ámbito y
la misma etiqueta; un ámbito vacío mantiene el comportamiento existente en todo el
proyecto. La etiqueta sigue siendo el nombre mostrado. Esta propiedad se puede editar
mediante la base de datos de propiedades en el editor y los comandos de propiedades
compartidos de CLI/MCP.
Los símbolos de usuario pueden suministrar `fluid_ports`, un mapa de índices de pin basados
en cero a
`supply`, `pressure`, `working`, `exhaust`, `return`, `pilot`, `suction`, `leakage`,
`measuring` o `passage`. Una entrada omitida mantiene la inferencia basada en la
designación.
Estos roles sobreviven a las copias de biblioteca, a las macros portables y a la
serialización del proyecto;
`list_symbols` los expone y `set_fluid_port_role` edita o borra una entrada
(`role: "automatic"`) mediante el panel Plugins del editor, la CLI y MCP. El editor de
símbolos ofrece también el rol en el punto de conexión de fluido seleccionado.
`FieldKind::TagName` muestra el nombre del dispositivo sin la estructura heredada mientras
sigue vinculado al identificador de la instancia. Los marcos pueden fijar `visible: false`
cuando el dibujo importado incluye su propio borde y cajetín; la geometría del papel sigue
disponible. `ZeroBasedNumbers` se admite para las etiquetas de columna de los planos de
origen.
Las imágenes de dibujo PNG, incluidas las imágenes con paleta y la transparencia, se
exportan a PDF con una máscara suave de imagen.
`Func::Graphic` mantiene los dibujos decorativos fuera de la identificación de dispositivos
y de la evaluación de la lista de redes, conservando primitivas de símbolo editables.

Las definiciones de símbolo del proyecto pueden contener una primitiva de dibujo `Image`.
Lleva un `name` de archivo, `data` codificados en base64 y cuatro `corners` en
coordenadas locales del símbolo, ordenadas arriba a la izquierda, arriba a la derecha,
abajo a la derecha, abajo a la izquierda.
El editor y la salida SVG/PDF aplican a estas esquinas el giro y la simetría del símbolo.
Las representaciones existentes de primitivas de dibujo se admiten junto con las imágenes.

Los símbolos de usuario pueden especificar un `domain` de `Electrical`, `Fluid` o `Process`.
Los archivos de símbolos más antiguos toman `Electrical` por defecto. Los puntos de conexión
de fluido y de proceso participan en las redes de fluido, y conectarlos a un pin eléctrico
se notifica como una red mixta.

Las primitivas `Field` aceptan un `angle` opcional en grados con la misma convención que el
texto de los símbolos. Omitirlo mantiene el comportamiento histórico de etiqueta
horizontal. Su `kind` puede ser también `{"Pin": 0}` (índice de pin basado en cero), que
sigue la designación de conexión de la instancia colocada. La designación mostrada de un
borne usa `Label`.

La función `Auxiliary` representa una función de dispositivo adicional con pines eléctricos
y una referencia cruzada a su función principal, sin inventar un tipo de contacto.
`Junction` no tiene identificador de dispositivo y conecta solo los caminos listados en sus
puentes. Sus puntos de conexión son nodos locales de tendido y se excluyen de los extremos
de dispositivo de la lista de redes.

Los hilos pueden fijar `hide_labels: true` cuando sus números de hilo y sus etiquetas de
cable/núcleo ya están dibujados como anotaciones separadas. Las propiedades eléctricas y
los informes siguen disponibles. El panel de propiedades del hilo y el comando
`update_wire` pueden restaurar las etiquetas automáticas; los hilos nuevos muestran las
etiquetas por defecto.

Hay un ejemplo completo en [`examples/plugins/page_notes`](../../examples/plugins/page_notes).

### Coordenadas de los dibujos CAD

Las herramientas `import_dxf` e `import_dwg` de CLI/MCP devuelven `source_bounds` (los
puntos `min` y `max` en milímetros del dibujo decodificado, Y hacia arriba) y `page_origin`
(la posición en la página del límite superior izquierdo del origen), junto con `scale`.
Para un punto de página importado `p`, sus coordenadas de origen son `source_bounds.min.x +
(p.x - page_origin.x) / scale` y `source_bounds.max.y -
(p.y - page_origin.y) / scale`. Esto incluye la conversión de unidades del dibujo y permite
a los importadores externos aplicar una ventana gráfica definida en el origen. La
colocación existente en la página y los valores por defecto de los parámetros no cambian.

### Macros de ventana de EPLAN

El plugin de dibujo acepta XML de macros de ventana PXF con `import_ema` (parámetro `xml`). Su resultado lista las definiciones de símbolo nativas, los tipos de función, los identificadores de variante, las macros de varios dispositivos y las referencias sin resolver. Una reimportación conserva las definiciones editadas localmente. El comando `place_part` acepta una clave de símbolo `variant` opcional: una variante importada del artículo, o cualquier símbolo del proyecto (dibujado o importado de KiCad) cuyos puntos de conexión son los de una función del artículo. La herramienta de archivos `import_eplan_symbols` de CLI y MCP lee un EMA, un EDZ, un XML de artículo acompañante o una carpeta de proveedor con un número de artículo seleccionado; sin número de artículo importa todas las macros de ventana bajo la carpeta, con un informe por archivo. La biblioteca de símbolos no contiene modelos 3D: una macro de ventana 3D sola da su modelo al artículo del proyecto indicado con `part`; si no, solo se informa de su tamaño. Una macro de ventana 2D no usa `part`.

`import_eplan_symbol_definitions` (plugin de dibujo) lee las definiciones de símbolos `user:eplan-lib:LIBRARY:NUMBER:VARIANT` de una exportación de proyecto de EPLAN (parámetro `xml`, el texto PXF). `symbols` las indica (`IEC_symbol/20/0`, `IEC_symbol/20` para todas las variantes); sin ello, el comando lee los maestros que las macros de los artículos del proyecto no pudieron asignar y que aún no tienen definición, y con `refresh` también las definiciones del proyecto. Su resultado lista las `keys` leídas, el número `added`, las claves sustituidas `replaced` y los símbolos no encontrados `not_found`. `import_eplan_symbols` le pasa un archivo de exportación de proyecto.

`product_designation_fields` anuncia la clase `{"Product":N}` de `Prim::Field`. Muestra los N últimos niveles de la designación de producto del identificador de la instancia actual, excluidos los aspectos de función y de ubicación; cero se comporta como uno. El campo se actualiza tras un renombrado y sobrevive a la serialización de la biblioteca de símbolos y del proyecto. El editor de símbolos expone el número de niveles; los plugins usan la misma primitiva serializada mediante las definiciones de símbolo. Los anfitriones sin esta característica no pueden cargar estas variantes de campo.

`function_text_fields` anuncia la clase `"FunctionText"` de `Prim::Field` y el `default_function_text` opcional de los símbolos de usuario. La colocación compartida inicializa el texto de función nativo de la instancia a partir del valor por defecto de la biblioteca. Los campos representan el valor actual de la instancia, incluido el texto de varias líneas transformado; el bloque automático de identificador omite un texto de función duplicado cuando existe un campo explícito. `list_symbols` devuelve el valor por defecto de la biblioteca.

`function_part_selection` anuncia las referencias a artículos asignados específicas de cada función. La propiedad `function.part_index` selecciona una posición basada en uno entre los artículos del dispositivo y registra su número de artículo en `SymbolInst.values["function.part_number"]`. Quitar artículos anteriores no cambia esta referencia. Un artículo seleccionado que se quita da una selección vacía, la posición cero y una incidencia del proyecto; fijar una posición existente la repara, mientras que borrar la posición restablece la selección automática del primer artículo. Las propiedades `part.*` de una función leen solo su artículo seleccionado; las propiedades de dispositivo conservan su comportamiento agregado. `function.manufacturer` admite un valor explícito editable que tiene prioridad, con el artículo seleccionado como alternativa, y `function.selection_text` conserva el texto de selección introducido con independencia de los números de tipo del catálogo. El comando registrado `list_function_parts` devuelve el artículo seleccionado de cada función y los valores de atributo editables para una inspección por lotes.

`property_blocks` anuncia `Prim::PropertyBlock` con filas ordenadas `Property(key)`, `Field(FieldKind)` y `Text(value)`, los vectores locales `pos` y `step`, el `size` de la fuente, el `anchor` horizontal, el `angle` del texto, `align` (`Start`, `Middle`, `End`) y un `color` RGB opcional. El representador compartido del lienzo y de las exportaciones resuelve las propiedades sobre la función original con su identificador completo, omite los valores vacíos y distribuye todas las líneas antes de aplicar las transformaciones del símbolo. Los `default_values` de los símbolos de usuario inicializan las propiedades editables de la instancia durante la colocación compartida; `list_symbols` expone los valores por defecto y los bloques. El editor de símbolos admite la creación y la edición de bloques y de propiedades por defecto.

La característica de proyecto `wire_type` conserva la construcción del conductor en `Wire.wire_type`.
`update_wire` acepta `wire_type`; `list_connections` lo devuelve para cada conexión
física. La tabla de conexiones editable añade Tipo de conductor después de sus nueve
columnas originales; los informes de conexiones incluyen el mismo valor. Vacío significa
sin especificar.

Las clases de conexión (`Project.connection_classes`: `name`, `color`, `cross_section`,
`wire_type`, `description`) dan a los cables valores comunes sin unir sus redes. Un cable
se refiere a una clase por su nombre (`Wire.class`), un punto de definición de conexión
da a su conexión la clase que lleva (`ConnDef.class`); ambos están vacíos y no aparecen en
el archivo mientras no se use ninguna clase. El color y la sección de un cable vienen del
valor por defecto del proyecto, luego del potencial, luego de la clase (la suya, si no la
de un cable unido a él) y luego de lo definido en el cable, en un cable unido a él o en
su punto de definición, ganando el más cercano; renombrar o eliminar una clase cuyos
cables están en páginas publicadas se rechaza sin `start_revision`; `get_page`
(`resulting_color`, `resulting_cross_section`), la lista de cables y las etiquetas de color y
sección de los cables los leen igual, y `list_connections` toma el `wire_type` de la clase donde el cable
no tiene ninguno. Los conductores de un cable mantienen los valores de su cable.
`list_connection_classes` lista las clases con su número de cables, `set_connection_class`
crea o cambia una (`new_name` la renombra junto con sus cables), `remove_connection_class`
elimina una: sus cables y puntos de definición pierden la clase y vuelven a tomar sus
valores del potencial o del valor por defecto (`wires_released`). `update_wire` y
`add_connection_definition` aceptan `class` (vacío: ninguna; un nombre desconocido se
rechaza).

La característica `physical_wire_routes` anuncia el seguimiento de conductores con
conocimiento de los contactos.
`list_connections` incluye `route_traced` y `wires` (identificador nativo de página e
identificador de hilo).
Cada conexión tiene además una `key`, sus dos puntos de conexión ordenados, escrita
`<id de símbolo>:<pin>-<id de símbolo>:<pin>` (índice del pin desde 0): intercambiar los
extremos, renombrar o mover la conserva, reconectar un extremo la cambia. Los puntos de una red
de tres o más puntos sin recorridos dibujados (`route_traced` es falso) se encadenan en su
orden en las páginas y en los armarios: otro aparato en la red, otro orden de las páginas u
otro lugar puede dar otros pares y, por tanto, otras claves. Los conductores de cable paralelos
entre los mismos dos puntos son conexiones con la misma clave. El objeto `connection:<key>`
nombra el par de puntos; solo tiene propiedades en una definición de informe con
`"root": "connection"` (`from`, `connection.from`, …).
Un punto de definición de conexión (`ConnDef`) está ligado a su línea: `line` es el
identificador de su hilo y `t` la fracción de la longitud dibujada del hilo desde su extremo `a`
(de 0 a 1); `pos` se mantiene al lado para las versiones que no conocen este vínculo, y un
punto sin línea se liga por su posición al abrir el proyecto. Mover, estirar, curvar o volver a
trazar el hilo, cortarlo con un símbolo insertado y unirlo con un hilo alineado mantienen
el punto en su tramo de la línea; un punto sin línea lo informa la comprobación
`orphan_definition_point`. `targets` se conserva en el archivo,
todavía nada lo usa; `fixed` marca un número puesto a mano.
`place_definition_point` coloca un punto por `line` y `t` (se rechaza fuera de 0 a 1 o
para un hilo que no está en la página); toma los valores de `add_connection_definition`.
Con `line` 0 coloca un punto sin línea que planifica de antemano la conexión entre `from` y
`to`, dos puntos de conexión escritos `<id del símbolo>:<pin>` (se rechaza uno desconocido o
dos veces el mismo): `list_connections` lista esa conexión con los valores del punto y sin
`wires` mientras ninguna conexión dibujada tenga su clave, y un punto cuyo punto de conexión
ya no existe lo informa `orphan_definition_point`. Planificar de nuevo la misma conexión cambia
su punto; un punto planificado cuya conexión está dibujada lo informa
`conflicting_definition_points`. La numeración automática no da su número a
otra conexión.
Los conductores de un cable llevan conexiones por su clave (hoja de ruta 2.29): `assign_core`
(`cable`, `core`, `connection` como la `key` de `list_connections`; sin ella, el conductor
queda libre) rechaza una conexión que lleva otro conductor, `set_core_spare` marca un
conductor de reserva, `add_shield` (`extent` `all`, `group` con los `cores` que cubre, o
`external`) y `remove_shield` editan las pantallas, y `list_cable_cores` lista conductores y
pantallas con sus ID. Un cable pegado no lleva ninguna conexión. La comprobación `cable_cores`
informa de un conductor cuya conexión no está dibujada, una conexión que llevan dos
conductores, y datos o una pantalla de grupo en un conductor que el cable no tiene. Los hilos
conservan `cable` y `core` hasta que se lean los conductores en su lugar.
El número de una conexión está en sus puntos de definición (los puntos colocados primero:
en una conexión entre dos puntos de conexión el más cercano a su origen a lo largo de los
hilos, si no el ID más bajo); la comprobación `conflicting_definition_points` informa de
una conexión cuyos puntos colocados dan valores distintos (sustituye a la comprobación
`connection_definitions`). En sus hilos no hay número: colocar o cambiar un punto pone sus otros
valores en los hilos (`wires_changed` los cuenta) pero no su número. `update_wire number=`
y la numeración de hilos escriben el número en los puntos de la conexión; una conexión sin
punto recibe un punto colocado para su número (`hidden: true`, dibujado solo como número de
hilo). Los números de hilo de un archivo más antiguo pasan a esos puntos al abrirlo.
`get_page`, `trace_wire_routes` y `update_wire` responden con el número de los puntos.
Cuando `route_traced` es falso, la lista de hilos es el ámbito de propiedades existente de
toda la red, no un camino demostrado de punto a punto. Las páginas con nodos de conexión
explícitos mantienen separados los vértices locales de cada hilo hasta que un extremo, un
nodo de conexión o un contacto direccional de pin válidos los unen. Estas reglas se aplican
también cuando un cruce pertenece a una misma red por otro camino.

`trace_wire_routes` acepta `routes: {"pairs": [{"from": {"symbol": 12, "pin": 0},
"to": {"symbol": 34, "pin": 0}}]}` y devuelve un resultado ordenado para cada par.
Sigue los extremos dibujados locales exactos, incluidos los puntos de interrupción
virtuales, sin saltar entre nombres iguales de potencial o de interrupción. Cada resultado
tiene `route_traced` y `wires` con los identificadores nativos de página/segmento y sus
propiedades de conductor.
Esto verifica una derivación concreta aunque la lista de cableado físico elija otro camino
válido a través de una red con nombre. Un extremo no válido o desconectado no tiene camino
seguido.

### Canales completos de los módulos de PLC

La característica de proyecto `multi_channel_plc` anuncia `UserSymbol.plc_channels`, expuesto también por `list_symbols`. Cada definición de canal contiene una `key` estable, un `index` direccional basado en cero, una dirección `input` opcional, `analog`, `data_type`, `designation`, los `pins` físicos basados en cero y un `signal_pin` opcional. Los metadatos existentes `plc_channel` de un solo canal siguen admitiéndose. Un punto de conexión PLC suelto sin canales (`plc_in`, `plc_out`, `plc_ai`, `plc_ao` y sus copias) indica su dirección y su señal en `UserSymbol.plc_point`: `digital_input`, `digital_output`, `analog_input` o `analog_output`, expuesto también por `list_symbols`.

Los valores de instancia de los canales usan las claves de propiedad basadas en uno `function.plc_address[1]`, `function.plc_symbol[1]`, `function.plc_comment[1]` y `function.plc_data_type[1]`. Las definiciones de biblioteca deben dejar vacíos las direcciones configuradas y los nombres de señal. Los bloques de propiedades pueden referirse a estas claves para mostrar la configuración actual. `get_plc_points` devuelve una fila por canal con sus índices de pin físicos; `set_plc_channel` edita un canal mediante un identificador de símbolo y un índice de canal basado en cero. Las claves de fila de la tabla de PLC usan `symbol_id:channel_index` para los módulos completos y conservan los identificadores numéricos de símbolo para los puntos individuales heredados. Los canales en blanco y sin dirección se excluyen de las exportaciones de variables de PLC.

### Representaciones vinculadas de canales de PLC

La característica `linked_plc_channels` añade `SymbolInst.plc_bindings`, un mapa de índices de canal basados en cero a `{group, primary}`. Un grupo no vacío identifica el mismo canal lógico en las representaciones con el mismo identificador completo de dispositivo. Fije `primary` en la representación eléctrica cuyos pines físicos y cuya ubicación deben usarse para la navegación de E/S. Los identificadores completos de dispositivo distintos mantienen independientes los dispositivos copiados.

El resumen PLC, los recuentos de hardware, las tablas y las exportaciones de variables usan canales lógicos. Las ediciones de canal, las ediciones de propiedades de canal indexadas, el redireccionamiento de tarjetas y la importación de tablas de símbolos actualizan todas las vistas vinculadas; una vista liberada rechaza toda la edición del canal. Los valores introducidos existentes siguen almacenados en cada vista. Los campos mostrados vacíos pueden recurrir a otra vista vinculada. `get_plc_points` devuelve por defecto filas de E/S lógicas; `representations:true` devuelve todas las representaciones del esquema con sus propios valores almacenados, índices de pin físicos y metadatos de vinculación para verificar una importación sin pérdidas.

La característica `plc_channel_indices` añade el `ChannelBinding.index` opcional, el número de canal de hardware relativo a la tarjeta. Almacene el número de hardware del resumen del módulo en cada vista vinculada, incluso cuando una vista eléctrica contiene un solo canal local. `get_plc_points.hardware_index` expone este número por separado del índice `channel` local del símbolo que usa `set_plc_channel`. El redireccionamiento y la designación lógica del canal usan el número de hardware. Las vinculaciones más antiguas sin un número explícito recurren a la definición de módulo vinculada más completa, lo que mantiene utilizables los proyectos continuados tras reordenar las hojas.

Los artículos que representan módulos de PLC completos usan una `FunctionTemplate` por canal, con `PlcInput`, `PlcOutput`, `PlcAnalogInput` o `PlcAnalogOutput` y las designaciones de los pines físicos de ese canal. Deje vacías las descripciones de señal reutilizables. El uso de funciones nativo y los cálculos de reserva cuentan una vez los canales de esquema vinculados y excluyen los gráficos de armario. `list_device_descriptions` incluye las capacidades de función analógicas; `list_unplaced` reconoce los canales de módulo ocupados por la identidad de hardware, con independencia del texto de dirección configurado.

`set_plc_card` conserva las direcciones de canal introducidas para los cambios que solo afectan a los metadatos. Suministrar `start_byte`, `output_byte`, `readdress:true` o un `slot` de Rockwell reconstruye las direcciones a partir de la configuración. Una descripción de cabecera importada con puertos vacíos y sin bus configurado mantiene una lista de puertos vacía; no adquiere una interfaz PROFINET inferida.

Los bastidores son filas de su estación (`racks` de una estación en `get_plc_hardware`: número, ranuras, artículo). `set_rack` crea o modifica uno, `remove_rack` lo elimina y deja sus tarjetas en la estación sin bastidor. Una tarjeta se refiere a su bastidor por un ID oculto; `set_plc_card` toma el número de bastidor de la estación de la tarjeta y crea el bastidor cuando la estación no tiene ninguno con ese número. `plc_hardware` informa de una tarjeta en un bastidor que su estación no tiene y de una ranura más allá de las ranuras de su bastidor.

Las áreas de direcciones (`areas` de un módulo en `get_plc_hardware`, como `I0:16`: entradas o salidas, byte inicial, tamaño en bits) se derivan de los bytes iniciales y de la descripción de una tarjeta. `set_plc_card` toma `areas` para guardarlas, lo que también fija los bytes iniciales; un nuevo byte inicial desplaza consigo las áreas guardadas, y un texto vacío vuelve a las derivadas. `plc_hardware` informa de dos tarjetas de un mismo espacio de direcciones cuyas áreas comparten un bit. `terminal_strips_and_plc` informa de una dirección simbólica usada por más de un punto de un espacio de direcciones, sin distinguir mayúsculas y minúsculas.

La conversión del esquema de estación incluye los canales digitales de los módulos completos y sus representaciones vinculadas. Conserva cada desplazamiento de dirección configurado y cada nombre de señal. El texto de dirección personalizado que no es una dirección digital admitida no cambia.

La característica `explicit_panel_mounts` admite `EnclosureKind::Assembly`, un lienzo de montaje abierto sin geometría implícita de carcasa ni de placa, e `ItemKind::MountingPlate`, un elemento explícito con posición, tamaño y grosor definidos. Los elementos de placa explícitos suprimen además la placa por defecto de un armario. Las coordenadas siguen en el sistema de referencia común de la envolvente. `PanelItem.mounted_on` hace referencia a otro elemento de la misma envolvente; `mounting_explicit:true` distingue un elemento explícitamente libre de la colocación en carril inferida heredada. `rail_mount_override:true` conserva la referencia de la instancia durante la carga nativa y la actualización de artículos. `rail_vertical:true` mide la referencia transversal al carril a lo largo de x en lugar de y.

Use `add_enclosure` / `set_enclosure` con `assembly:true`, `place_mounting_plate` y `set_panel_item` con `mounted_on`, las dimensiones, `rail_offset`, `clip_on`, `rail_vertical` y `rail_mount_override`. Los desplazamientos y los cambios de profundidad del elemento padre arrastran a los descendientes una vez, incluidos los soportes anidados. Los elementos separados explícitamente mantienen su posición. Las listas de elementos exponen los campos de montaje. Las copias portables y las copias en patrón reasignan las referencias de montaje internas; eliminar un soporte separa a los hijos que quedan. Tanto los carriles horizontales como los verticales admiten el ajuste y la disposición. Los datos de proyecto originales sin estos campos opcionales conservan el comportamiento heredado.

La característica `individual_panel_terminals` añade `PanelItem.terminal`: una designación no vacía liga una huella y su propio artículo a un borne de una regleta. Vacío conserva la disposición de la regleta completa. Los puntos físicos, las mallas, el cableado virtual y los extremos de cable 3D resuelven cada borne por separado; las colocaciones repetidas ambiguas no seleccionan un elemento arbitrario. Los artículos seleccionados específicos de cada función dirigen también la disposición de las regletas de bornes. `place_panel_device` crea un dispositivo o un borne con dimensiones explícitas; `set_panel_item` puede editar su designación de borne. `get_panel_points` expone los puntos físicos generados o exactos mediante la API compartida.

La característica `explicit_panel_geometry` conserva `PanelItem.single_part`: la huella representa solo su propio artículo de catálogo incluso sin designación de borne. Las dimensiones de catálogo que faltan pueden generar puntos de conexión no exactos usando la huella de la instancia, sin reescribir el catálogo. Varias vistas físicas se resuelven por el artículo seleccionado solo cuando es único. `Enclosure.no_implicit_plate` suprime la placa por defecto, mientras que `mounting_origin: [x,y,z]` da una referencia explícita de la cara de montaje en coordenadas de la envolvente. Los montajes abiertos toman por defecto la referencia cero y toda la extensión del lienzo; sus espacios de tendido no tienen paredes de armario. Los comandos de añadir y fijar envolventes exponen `implicit_plate`, `mounting_origin` (objeto con x/y/z; vacío lo restablece), `mounting_size` (objeto con width/height para una placa que no está centrada; vacío lo restablece) y `door_hinge` (`left` o `right`, el borde en el que está abisagrada la puerta vista desde el frente), y los comandos de colocación y edición de dispositivos exponen `single_part`. Las placas explícitas aportan su propio artículo a la lista de materiales.

La característica `mounting_planes` conserva `Enclosure.planes`, los planos de montaje de un armario (`id`, `name`, `kind` `plate`, `partition` o `swing_frame`, la cara `base` a la que son paralelos, `x`, `y`, `w`, `h`, `distance`, `thickness`, `part`, `standoff` (vacío: el separador del catálogo con la longitud de `distance`), `hinge`), y el valor de cara `{"Plane":[id, side]}` de los elementos del lado 0 o 1 de un plano así; sus coordenadas se miden sobre la chapa tal como se ve ese lado. Use `add_mounting_plane`, `set_mounting_plane`, `remove_mounting_plane` y `list_mounting_planes`, y las claves de cara `plane1a`, `plane1b`, … allí donde un comando admite una `face`; `mount_in_rack` admite `side` `rear` para los perfiles traseros de un rack de 19 pulgadas. Un host sin esta característica no puede leer un proyecto que use planos de montaje.

La característica `internal_separation` añade el tipo de plano `barrier` (una cubierta de material aislante que divide el armario como una `partition`) y `Enclosure.separation`, la forma de separación interna de un armario según IEC 61439-2 (`Form1`, `Form2a`, `Form2b`, `Form3a`, `Form3b`, `Form4a`, `Form4b`; ausente: no declarada). Use `set_enclosure` con `separation` (`2b`, vacío para borrarla) y `list_compartments`; la comprobación `separation` informa de lo que la forma no admite. Un host sin la característica no puede leer un proyecto con barreras.


La característica `cached_impossible_routes` añade `layout.routing.reuse_failed_searches` (falso por defecto), expuesto también por el comando `routing_rules`. Un proyecto puede conservar explícitamente los resultados imposibles de la búsqueda anticipada tras los cambios de llenado de las canaletas en lugar de repetir búsquedas exhaustivas. Los proyectos ordinarios mantienen el comportamiento de reintento existente. Los caminos correctos en caché siguen requiriendo las comprobaciones de capacidad y de distancia.

La característica `literal_part_quantities` añade `PartRef.total`. Un valor verdadero hace
de `count` la cantidad literal para todo el dispositivo o la regleta (incluido un cero
explícito), en lugar de multiplicar los artículos de borne por las posiciones de la
regleta. El valor falso por defecto conserva el recuento heredado, incluido el valor
heredado de cero como uno. Las referencias automáticas primarias y las literales
adicionales pueden usar el mismo número de artículo; sus cantidades se suman, de modo que
los bornes recién dibujados siguen aumentando el material primario sin multiplicar las
reservas. Los dispositivos literales solo de material aparecen también en `list_devices` y
en la lista de materiales.
Los comandos compartidos `add_device_part` y `set_device_part_quantity` exponen tanto la
cantidad como el modo; el segundo usa un índice de asignación basado en 1. El editor de
artículos del dispositivo expone también el indicador de cantidad total. Las referencias
literales de cero no aportan capacidad de función, piezas, peso, pérdidas de calor ni
cantidad de material.

Cada `PartRef` es una fila de su dispositivo con un `id` propio (hoja de ruta 2.22), un
`role` (`main`, `further` o `accessory`; como mucho un `main` por dispositivo) y, en un
accesorio, `accessory_of`, el ID de la fila a la que acompaña. Una fila escrita sin ID
recibe uno cuando el proyecto sincroniza sus ID, con su rol tomado de los datos del
artículo. `list_devices` da `id` y `role` de cada fila. `replace_device_part` da otro
artículo a una fila y conserva su ID; `remove_device_part` elimina una fila con sus
accesorios. Un proyecto con referencias de artículo se escribe en el formato de archivo más
reciente. Los `required_accessories` de un artículo (un subconjunto de sus `accessories`)
vienen con él: `select_part` añade los que le faltan a su fila principal como filas de
accesorio de ella, salvo que el ajuste `project.skip_required_accessories` esté activado, y
los lista en `accessories`; `add_accessories` añade los que aún le faltan a un dispositivo;
la comprobación `required_accessories` informa de un artículo sin alguno de ellos.
`replace_part` y `replace_device_part` añaden del mismo modo los del nuevo artículo.

Una función conserva la plantilla de funciones con la que se emparejó: `template` de su
símbolo, el número de la plantilla entre las plantillas de los artículos del dispositivo (desde
1; 0 o ausente es ninguna). El emparejamiento la toma antes que las designaciones de puntos de
conexión, y `select_part` la fija en las funciones que empareja. `open_templates` lista las
plantillas que ninguna función completa, cada una con su número `template`;
`unpaired_functions` lista las funciones que ninguna plantilla proporciona;
`place_open_template` coloca una función a partir de una plantilla libre (sin `template`, la
primera) en `page`, `x` e `y`, con las designaciones de la plantilla, y fija su `template`. Un
proyecto con una función así se escribe en el formato de archivo más reciente.

`Enclosure.device_tag` liga un cuerpo físico a su asignación de dispositivo primaria, como
el `tag` de un elemento estructural del armario. Su artículo automático primario lo cuenta
el diseño físico, y los artículos literales adicionales se cuentan por separado. Cambiar el
artículo físico mediante `set_enclosure`, `set_panel_item` o la sustitución de perfiles
actualiza su asignación primaria y las vinculaciones de artículos de función conservando
las reservas literales. Los comandos de añadir y fijar envolventes exponen `device_tag`;
las ediciones de elementos exponen `part`.

La característica `material_ownership` añade `owner_device` y `bom_excluded` a los
elementos del armario y a las envolventes, expuestos por los comandos de consulta y de
edición del armario. La propiedad registra el dispositivo que da cuenta de un artículo y
nunca cambia `mounted_on`. Una exclusión de colocación suprime solo su entrada de material
físico; las propiedades de dispositivo editables
`device.material_owner` y `device.exclude_from_bom` conservan los dispositivos solo de
material y pueden suprimir todo el material asignado a un dispositivo. Las referencias de
propiedad siguen el renombrado de los dispositivos. Las macros de armario reutilizables
borran los identificadores de propietarios externos y conservan la exclusión de colocación
explícita. Las consultas del armario exponen `mounting_height` sobre el soporte explícito
(null si se desconoce); los separadores generados de los carriles sobre un soporte
explícito usan esa altura y requieren
`layout.hardware`, en lugar de tratar el grosor del soporte como un separador.

Las vinculaciones de dispositivos del armario participan también en `list_devices` y en la
lista de materiales cuando no hay ninguna función de esquema dibujada, con independencia de
cualquier artículo adicional.
Un borne colocado individualmente que aún no está representado en el esquema aporta su
artículo primario una vez por designación de borne. Las vistas físicas repetidas y dibujar
de nuevo el mismo borne no añaden otra pieza. La colocación existente de la regleta
completa mantiene su expansión de bornes del esquema.

La característica `portable_macro_materials` garantiza que la inserción de macros portables
conserva los valores de las propiedades de dispositivo y las referencias automáticas
y literales distintas al mismo artículo, incluido el cero. Al ampliar un dispositivo
existente, se completan los modos de referencia y las propiedades que faltan, mientras que
las cantidades y los valores de propiedad locales no cambian. Los artículos que el
dispositivo no usa se
añaden solo cuando aún no tiene ninguno o cuando una función del clip los selecciona, salvo que se haya aceptado explícitamente como se indica más abajo. Los propietarios de material dentro de un clip
siguen la estructura de la página de destino y el renombrado por colisión; los propietarios
externos se borran.
Los identificadores de dispositivo entrantes se reservan antes de asignar sustitutos,
incluidos los identificadores existentes solo de material. Las vistas auxiliares
conductoras siguen el identificador de su principal.
Los marcadores de posición de las propiedades de dispositivo se resuelven junto con los
identificadores y los números de artículo de la macro.

La característica `explicit_macro_part_additions` añade el `Clip.device_part_additions` opcional, un mapa de identificadores de dispositivo a matrices de números de artículo. Solicita explícitamente añadir las referencias de accesorios **literales** que faltan y que ya están presentes en los `devices[tag].parts` correspondientes del clip. No puede añadir un artículo no asignado ni una referencia automática, sustituir un artículo existente ni sobrescribir una cantidad local. Sin este mapa, el pegado y la inserción de macros mantienen las reglas para dispositivos existentes indicadas arriba. Los identificadores y los números admiten los parámetros de macro, la estructura de destino y el renombrado por colisión. Es una intención de inserción, no una instrucción de cambiar los valores por defecto ordinarios de copiar y pegar del proyecto.

La característica `per_wire_junctions` añade el `Wire.explicit_junctions` opcional: omitido
hereda `page.explicit_wire_junctions`, verdadero requiere contactos de nodo de conexión
dibujados, y falso permite los contactos en T implícitos. Las uniones implícitas de un hilo
con el interior de otro requieren que ambos conductores las permitan; los nodos de conexión
explícitos y los extremos guardados siguen conectando. Las fijaciones del lado del pin usan
la política del conductor individual. Un hilo explícito
activa también los destinos físicos dibujados en su red eléctrica.
Los comandos compartidos add_wire, connect, route y update_wire aceptan
`junction_policy: inherit|explicit|implicit`. update_wire devuelve esa política;
las consultas de página y los clips portables conservan el campo nativo opcional. El editor
ofrece las mismas opciones en las propiedades del hilo. Insertar una macro explícita nunca
cambia el ajuste de la página ni los demás hilos. La caché de exploración sigue las
ediciones de política, y la limpieza de hilos y la fusión de tramos colineales conservan
las políticas y propiedades distintas.

`apply_cable_part` (`cable`, `part`) aplica un artículo del proyecto o del catálogo
integrado a un cable existente. Usa la misma operación que el editor, incluidos el tipo,
los nombres de núcleo suministrados y la sección, y `Outer diameter` de los datos técnicos
en milímetros. Los diámetros que faltan o no son válidos restablecen a cero el valor
forzado, de modo que el tendido usa su estimación. Devuelve los campos de cable
configurados y `diameter_mm` (cero significa estimado), y rechaza los nombres de cable o de
artículo desconocidos sin cambiar el estado.

`list_cable_parts` no tiene parámetros y devuelve los artículos de cable disponibles
de los artículos del proyecto y del catálogo integrado, ordenados por número y sin
duplicados. Las definiciones del proyecto tienen prioridad, incluido un cambio local del
grupo de productos. Las filas incluyen el número, el tipo, la descripción, el fabricante,
los núcleos suministrados y la sección, y un `diameter_mm` declarado positivo o null. El
editor usa la misma prioridad con su base de datos de artículos configurada.

La característica `portable_cables` lleva los inventarios de cables y sus artículos locales
referenciados en `Clip.cables`. Copiar y pegar y la inserción de macros asignan
identificadores de cable nuevos e identificadores sin colisiones en la estructura de
destino, reasignando de forma coherente los símbolos marcadores, los hilos, las
definiciones de conexión y las líneas de definición de cable. Las asignaciones de núcleos
se conservan solo para los cables que pertenecen al clip. Los clips heredados sin
definiciones de cable siguen borrando las referencias de hilo/núcleo. Los campos de texto
de cable admiten también los marcadores de posición nativos de macro. Este comportamiento
lo comparten todas las interfaces.

Una referencia explícita de artículo de función puede resolver el artículo de cable
correspondiente cuando el mismo identificador tiene además un registro ordinario de
material de dispositivo. El artículo seleccionado debe coincidir con una asignación real;
las referencias desconocidas siguen sin ser válidas.
El material de cable permanece en el inventario de cables en lugar de duplicarse en
la lista de materiales ordinaria de dispositivos.

Los resultados de conexión física pueden contener el mismo par de extremos más de una vez
cuando núcleos de cable separados tienen caminos dibujados simples distintos. Cada conexión
conserva sus propios identificadores de hilo y sus propiedades de cable/núcleo para los
informes y el tendido. Un ramal suelto no se trata como una conexión completa adicional.
Los comandos de conexión existentes y el registro de informes exponen este comportamiento
en todas las interfaces.

El comando compartido `apply_cable_part` actualiza las referencias explícitas de funciones
colocadas que pertenecían solo al artículo de cable anterior. Las referencias a un artículo
ordinario de dispositivo bajo el mismo identificador, y las referencias explícitas no
válidas o no relacionadas, se conservan. El editor de cables usa la misma operación de
referencia de núcleos para la selección de catálogo y para las ediciones directas del
número de artículo. La longitud y las asignaciones de conductores se conservan al aplicar
los datos de cable del catálogo.

La característica de anfitrión `macro_definition_parameters` extiende los marcadores de
posición nativos de macro a las letras de las definiciones de símbolo portables, a las
etiquetas, textos de función y propiedades por defecto, a las etiquetas de pin, a las
primitivas de texto y a las filas literales de los bloques de atributos. Las claves de
símbolo, las claves de propiedad, las imágenes codificadas y los metadatos de origen sin
procesar conservan su identidad. La resolución opera sobre una copia del clip antes de la
instalación y la comparten el escritorio, la CLI y MCP.
Los importadores que convierten parámetros de plantilla de origen deben exigir esta
característica para que los anfitriones más antiguos no dejen gráficos estáticos
incoherentes con las instancias resueltas.

`insert_macro` acepta `values` opcionales, un objeto que asigna nombres de marcador de
posición a cadenas. Resuelve juntos los campos de instancia y los de las definiciones
portables antes de pegar; los marcadores de posición desconocidos quedan literales. Los
valores no válidos que no son cadenas fallan antes de cualquier edición.
Omitir el parámetro conserva el texto de plantilla sin resolver existente. Esta opción está
disponible mediante el registro compartido en todas las interfaces.

`macro` también puede ser una biblioteca de macros (la exportación JSON del editor):
`name` elige la macro, que puede omitirse cuando la biblioteca solo contiene una, y
`variant` una de sus variantes (por defecto la primera). Una macro de ventana se pega en
`x` / `y` y se registra como caja de macro (`macro_box` de la respuesta), como al
colocarla en el editor; una macro de página se inserta como página nueva tras `page`
(`page` de la respuesta). `make_macro` devuelve la macro de elementos de una página
(`ids`) o de la página entera con las definiciones de símbolos, dispositivos, cables y
artículos que usa, sin cambiar el proyecto.

La característica de anfitrión `parallel_cable_cores` confirma que los consumidores de
conexiones físicas conservan los caminos distintos de núcleos paralelos dibujados. Los
importadores deben comprobar el anfitrión en ejecución además de cualquier CLI de
verificación aparte antes de aceptar circuitos que contienen núcleos de cable asignados; un
verificador más reciente no puede actualizar el motor de informes de un editor más antiguo.

La característica `page_property_blocks` resuelve las propiedades de proyecto y de página
en los bloques de atributos de símbolo usando su contexto de dibujo colocado. Los demás
campos conservan la selección de función, incluido el artículo seleccionado. La propiedad
de solo lectura `page.local_name` devuelve el número de página sin su prefijo de sección;
`page.section_pages` cuenta las páginas de la misma sección (las páginas de nivel superior
forman la sección cero). Ambas se actualizan tras las ediciones.

La característica `page_template_values` conserva el mapa `values` de una plantilla de
página al guardarla, intercambiarla e insertarla. Los mapas heredados vacíos siguen siendo
compatibles. El comando compartido list_page_templates devuelve estos valores por defecto,
y todas las interfaces los aplican mediante la misma operación de inserción. Los
importadores deben comprobar ambas características antes de suministrar marcos de origen
reutilizables con campos de contexto editables.

La característica `page_frame_fields` añade las propiedades calculadas
`page.section_last_number`, `page.previous_local_name` y `page.next_local_name`. El último
número usa la ordenación natural; las páginas adyacentes siguen el orden editable de su
sección, con valores vacíos en ambos extremos. Para las hojas 11 a 23, el número de páginas
es 13 mientras que el último número es 23. Las inserciones, las eliminaciones y la
renumeración actualizan estos campos. `page.function_designation` y
`page.location_designation` incluyen los signos de aspecto `=` y `+`, incluidos los signos
solos para un aspecto sin configurar.
Estas propiedades de solo lectura están disponibles mediante el registro compartido de
propiedades, los bloques de atributos de símbolo, los marcadores de posición de texto libre
y los formularios de cajetín.


La característica de anfitrión `function_cable_references` proporciona la propiedad
editable de Función `function.cable`, que contiene el identificador completo del cable para
un marcador colocado.
Renombrar el cable mediante la tabla de cables o el editor actualiza estas referencias,
los identificadores de marcador coincidentes, las asignaciones de hilos, los puntos de
conexión y las líneas de definición, incluidas las opciones de modelo inactivas. Los
símbolos de dispositivo ordinarios que comparten un identificador siguen separados.
Eliminar la entrada del inventario borra su asociación explícita de marcador y las
asignaciones de núcleos, quita las definiciones de camino y de accesorios que le pertenecen
y conserva los lugares ordinarios de extremo de dispositivo. El contenido portable de macro
o del portapapeles lleva el cable referenciado
y asigna la asociación al nuevo identificador del cable pegado. Use `set_properties` sobre
`function:<symbol id>` para editar la asociación; las operaciones de registro existentes se
aplican por igual al escritorio, la CLI y MCP.


Las celdas de identificador de cable (`table_set`, tabla `cables`, columna `Cable`) y el
gestor de cables usan la misma operación atómica `ops::rename_project_cable`. Recorta el
identificador introducido, valida su designación, rechaza los duplicados y los cambios en
planos liberados, y actualiza las referencias solo después de la validación. El gestor de
cables mantiene el texto del borrador fuera del proyecto hasta Intro o la pérdida del foco;
Escape cancela el borrador.

Una función con una referencia explícita `function.cable` resuelve su artículo primario
seleccionado y asignado mediante esa entrada del inventario de cables. Un artículo de cable
cambiado, borrado o ausente se refleja de inmediato, también en las ediciones directas de
las propiedades del cable y de la tabla. Las selecciones de artículo de función en caché no
ocultan esta asociación.
La selección ordinaria de artículo de función mantiene sus reglas existentes de referencia
explícita.


La característica `cable_property_blocks` resuelve las filas de la clase Cable en los
bloques de atributos de símbolo con respecto a la referencia explícita `function.cable` del
símbolo. Un destino explícito ausente queda sin resolver; los símbolos sin esa referencia
conservan el contexto heredado de cable con el mismo identificador. Este contexto se aplica
también a las propiedades de cable colocadas y lo comparten el lienzo y las exportaciones.
El editor de símbolos ofrece las propiedades de Cable.
Las propiedades colocadas de la clase Artículo resuelven el artículo de catálogo
seleccionado de la función, incluido el artículo de cable vinculado actual y las
asignaciones de dispositivo no primarias.

Los anfitriones que anuncian `placed_wire_labels` conservan `Wire.labels` incluso cuando
`hide_labels` suprime las etiquetas automáticas. Cada disposición contiene `kind` (`Core`,
`Cable`, `Number`, `Color` o `CrossSection`), la fracción de fijación `along` (0..1 de a a b),
`offset` en mm de dibujo, `size`, `anchor`, `angle` y un `color` RGB opcional.
El texto procede del hilo propietario actual; `Color` y `CrossSection` muestran el
valor resultante, `resulting_color` y `resulting_cross_section` de `get_page`: el del
hilo, si no el fijado en otro hilo de su tramo, si no para un conductor de cable el que
dan el cable y la designación del conductor, si no el del potencial, si no los valores
por defecto de los hilos (PE nunca toma el color por defecto, y un potencial definido
sin color no recurre a los valores por defecto). Los anfitriones que anuncian
`wire_cross_section_labels` conocen el tipo `CrossSection` y dibujan estos valores
resultantes; los anfitriones sin esta función no pueden cargar un proyecto con ese tipo.
Un tipo desconocido por lo demás se carga como `Unknown` y no dibuja nada. `update_wire` acepta
`labels: {"items": [...]}` para sustituir las disposiciones, o una matriz items vacía para
quitarlas. Las disposiciones no válidas rechazan todo el comando. Las etiquetas siguen a su
hilo durante la edición y se redistribuyen una vez cuando el tendido crea tramos nuevos.

Los marcadores de núcleo no fijados pueden conservar texto editable independiente en las
propiedades indexadas `function.cable_core[1]` a `[64]`. Los importadores deben usar las
etiquetas de hilo colocadas para los marcadores que hacen referencia a un hilo físico real,
de modo que las ediciones del núcleo del hilo cambien automáticamente el texto mostrado.

`rename_symbol_device` acepta el `id` de un símbolo colocado y `new_tag`. Una referencia
explícita `function.cable` que coincide con su identificador mostrado selecciona el
inventario de cables; los dispositivos ordinarios con identificador compartido siguen
siendo independientes. Los destinos de cable ausentes, los identificadores de cable
duplicados y las referencias en planos liberados rechazan la operación. El renombrado de la
función seleccionada en el editor usa la misma operación. `rename_device` sigue al
inventario de cables cuando ninguna identidad de dispositivo ordinario comparte ese
identificador. Las referencias de propietario de material siguen las ediciones de cable
solo mientras el identificador antiguo no tiene identidad de dispositivo ordinario.
Renombrar un dispositivo o un cable puede conservar un prefijo importado sin cambios que
contiene espacios; el nuevo nombre final del dispositivo sigue las reglas normales de
validación de identificadores.

Un cambio de identificador tiene dos alcances (issue #1132). `update_symbol` con `tag`
cambia el dispositivo de esa función solamente: deja su dispositivo y se une al
dispositivo del nuevo identificador, que se crea si falta, con lo que tiene definido
(propiedades, puntos de conexión, colocaciones adicionales y, como función principal, los
artículos del dispositivo y su lugar en el montaje). Un dispositivo que queda sin
funciones se elimina en el mismo paso de deshacer; un dispositivo cuya única función pasa
a un identificador libre se renombra y conserva su ID. Unirse a un dispositivo existente
es un paso de deshacer, y las comprobaciones indican lo que no encaja (dos funciones
principales, funciones auxiliares sin función principal). `rename_device` y
`rename_symbol_device` renombran el dispositivo: cada función, artículo, lugar en el
montaje y extremo de cable lo sigue.

`delete_device` acepta el identificador `tag` de un dispositivo y lo elimina de todo el
proyecto: sus funciones en todas las páginas, sus posiciones en la disposición del armario
y sus datos de dispositivo. Las páginas que no se pueden editar conservan sus funciones
(`kept`). Eliminar por completo en el editor (Ctrl+Delete) usa la misma operación; un borne
seleccionado allí se elimina solo.

### Orientación explícita en el armario

Los anfitriones que anuncian `explicit_panel_rotations` conservan los valores numéricos
opcionales de `PanelItem.rotation` 0, 90, 180 y 270 (en sentido horario en el plano de la
cara).
Los múltiplos negativos de 90 se aceptan y se normalizan. Los valores ausentes conservan la
inferencia heredada a partir de las dimensiones; un cero explícito suprime esa inferencia.
Los `x`, `y`, `w`, `h` guardados siguen siendo la huella ya orientada. Los importadores no
deben girar esas dimensiones una segunda vez. Los gráficos, las mallas, las posiciones y
las direcciones de salida de los puntos de conexión, los accesorios de montaje y los
patrones de taladrado exactos siguen el ángulo.

`set_panel_item(rotation: ...)` cambia la orientación sin mover ni redimensionar la
huella. `infer_rotation: true` borra el ángulo explícito; suministrar ambos es un
error. Las consultas de elementos devuelven `rotation` y `effective_rotation`.
`arrange_panel_items(action: "rotate")` gira los elementos seleccionados 90 grados
alrededor de sus centros e intercambia la anchura y la altura, como la acción Girar del
editor.

Los parámetros booleanos opcionales ofrecen en el editor Usar el valor predeterminado del
plugin, Activado y Desactivado. El primero omite el argumento, de modo que los plugins
externos conservan sus valores por defecto documentados; un falso explícito sigue siendo
distinto de la omisión en todas las interfaces.

### Revisiones de las definiciones de símbolo

`merge_symbol_definitions` acepta `definitions: {"items": [<UserSymbol>, ...]}`.
El lote completo se deserializa y se valida antes de cualquier cambio. Devuelve
`keys`, una clave resuelta por entrada en el orden de origen, y `added`, el número de
definiciones nuevas. Las definiciones tipadas idénticas reutilizan su clave existente. Los
conflictos prueban `<original>_import_1`, `_import_2`, y así sucesivamente, reutilizando
una revisión existente igual.
Las definiciones existentes y las instancias de página no cambian. Dos entradas que
comparten una clave original pueden devolver claves de revisión distintas, por lo que los
importadores deben asignar las referencias dentro de cada clip entrante en lugar de
construir un único mapa global de claves originales.

El editor, la CLI, MCP y los plugins externos usan todos el mismo comando registrado.
El tipado nativo normaliza los campos por defecto y la precisión numérica antes de la
comparación; los importadores deben usar esta operación en lugar de comparar objetos JSON
guardados sin procesar.
Es la misma operación del núcleo que se usa al pegar definiciones de macros portables.

### Marcos definidos por el autor

Los anfitriones que anuncian `plot_frame_artwork` aceptan `forms.frames[].artwork`, una
matriz de primitivas de dibujo de símbolo en milímetros de papel. Un dibujo no vacío
sustituye el borde y el cajetín generados; `visible` controla el dibujo completo del marco.
Los bloques de propiedades resuelven las propiedades vivas de proyecto y de página para
cada página que lo usa.
El dibujo pertenece al marco reutilizable y no es contenido de circuito seleccionable. Las primitivas con un `color` (trazados, círculos, textos, bloques de propiedades: un logotipo en color) lo conservan; las demás se dibujan en el color del marco.
El comando compartido `set_frame` acepta el JSON opcional `artwork: {"items": [...]}`; una matriz items vacía
restaura el marco generado. `list_frames` incluye el dibujo. El lienzo, la vista previa del
marco y las exportaciones usan el mismo representador. Los archivos de proyecto más
antiguos mantienen los marcos generados.
Los textos del dibujo rellenan los marcadores de los cajetines y `{frame.column}` /
`{frame.row}` (la columna y la fila en el texto). Los anfitriones que anuncian
`plot_frame_numbering` aceptan `forms.frames[].column_numbering`:
`"page"` (omitido), `"project"` o `{"structure": "Function"}` (un aspecto: las columnas
siguen contando por las páginas con los mismos identificadores de ese aspecto y de los
aspectos superiores); `set_frame` y `list_frames` lo admiten y lo dan como `page`, `project`
o la clave de un aspecto (`function`, `location` …). El campo es opcional; `API_VERSION` no
cambia.

### Imágenes y estilos de texto de los cajetines

Los anfitriones que anuncian `title_block_images` aceptan elementos `Image` en los
cajetines (`forms.title_blocks[].items`) y en los formularios de informe dibujados
(`layout.header`, `layout.row`):
`{"type": "Image", "a": {…}, "b": {…}, "picture": {"file": {"name", "data"}, "px": [w, h]}}`
con un PNG o JPEG en base64 ajustado al rectángulo `a`..`b` manteniendo su relación de
aspecto.
Sin `picture` el elemento muestra `info.logo` (la misma forma que `picture`), el logotipo
del proyecto que también muestra la portada: encima del nombre del proyecto, o ajustado a
`info.cover_logo` (`x`, `y`, `width`, `height` en mm desde la esquina superior izquierda
del área de dibujo; comando `set_cover_logo`). Los elementos `Text` admiten `bold`,
`italic`, `angle` (grados, en sentido antihorario) y `width_factor` (0,1 … 10, omitido: 1)
opcionales. Los marcadores de posición
`{page.previous}`, `{page.next}` y
`{rev.N.name|date|author|description}` (la N-ésima última revisión liberada) se rellenan
como los demás. Los comandos compartidos `list_title_blocks`, `set_title_block` (elementos
como `items: {"items": [...]}`), `rename_title_block` (las páginas, plantillas de página, marcos y tipos de página
que eligieron el cajetín lo siguen), `delete_title_block` (reciben el
predeterminado), `set_default_title_block`,
`title_block_from_dxf` (leído del `content` de un dibujo DXF) y `set_page`
(`title_block`) los editan; la línea de comandos añade `add_title_block_image` y
`set_project_info` (`logo`) para los archivos de imagen y `title_block_from_file` para
un cajetín leído de un archivo DXF o DWG.

### Condiciones, estilos, códigos QR y sellos de los formularios

Los anfitriones que anuncian `form_customization` aceptan estos campos adicionales de
`forms` (todos opcionales, los archivos y plugins más antiguos los omiten):

- Cada elemento de un cajetín o de un formulario dibujado admite `show: {"filled": "…",
  "page_types": [...]}`: se dibuja solo cuando `filled` (con marcadores de posición) no
  está vacío y solo en las páginas de los tipos indicados (`schematic`, `cover`, `report`,
  `mounting`, `drilling`, `overview`, `graphic`, `document`). `Line`, `Rect` y `Text` admiten
  `color: [r, g, b]`, `Line` y `Rect` `dashed`. `{"type": "Qr", "a": {…}, "size": mm, "text": "…"}`
  dibuja un código QR (modo byte, nivel M) del texto rellenado.
- `forms.page_type_title_blocks` asigna tipos de página a nombres de cajetín y
  `forms.frames[].title_block` nombra el cajetín de un marco. Una página usa su propio
  cajetín; si no, el de su tipo, el de su marco, el predeterminado del proyecto, Standard.
  `forms.frames[].title_height` es la altura que el marco reserva para su cajetín, en mm
  para un marco de 400 mm de ancho (ausente o 0: 32 mm), p. ej. 16 para un cajetín de
  una sola fila.
  `forms.frames[].margin_y` es la distancia del marco a los bordes superior e inferior
  del papel (ausente: `margin`, que es entonces la distancia en todos los lados);
  `right_strip` y `bottom_strip` repiten los rótulos de filas a la derecha del área de
  dibujo y los rótulos de columnas debajo de ella (ausentes: false). `set_frame` no guarda
  `margin_y` con null o el valor de `margin`, y `list_frames` da null para un marco sin él.
- `forms.stamp` (`draft`, `review`, `approved`, `released`, `size`, `angle`, `color`)
  es un texto dibujado sobre cada página según el estado del flujo de revisión; los
  marcadores de posición `{rev.status}`, `{rev.approved_by}`, `{rev.approved_date}` y
  `{rev.N.approved_by|approved_date}` dan el estado y quién aprobó una revisión.
- Los formularios de informe admiten `totals` (columnas sumadas debajo de la última fila),
  `hide_sums` (omite las sumas que el informe calcula por sí mismo, los precios de la
  lista de materiales por moneda; si no, un formulario las incluye en su fila de total en
  lugar de las filas de suma propias del informe), `shade_rows` y `align` (`{column: "Left" | "Center" | "Right"}`); las páginas de informe
  congeladas los mantienen en `totals`, `shade_rows` y `align` de su tabla.

Comandos: `set_stamp`, `set_default_title_block` (`page_type`), `set_frame`
(`title_block`, `title_height`, `margin_y`, `right_strip`, `bottom_strip`); `set_title_block` admite los nuevos campos de elemento. La biblioteca de
formularios (el archivo y la biblioteca `forms` del servidor de artículos, `GET` /
`PUT /api/v1/libraries/forms`) lleva también `frames`; la línea de comandos la carga y la
publica con `parts_company_forms` (con `publish`).

### Campos vivos de referencia de función

Los anfitriones que anuncian `function_cross_references` resuelven la propiedad de solo
lectura `function.cross_references` a partir del índice nativo actual de dispositivos e
interrupciones y de los ajustes de referencia. Las filas de los bloques de propiedades
conservan la colocación y la distribución definidas mientras su texto sigue las páginas y
secciones renombradas y los destinos de dispositivo cambiados.
Sus enlaces a la página de destino por línea sobreviven a la exportación a PDF; el texto
del lienzo y del SVG usa el mismo resolutor. Un campo explícito sustituye
el texto de referencia automático; los símbolos ordinarios conservan las anotaciones
automáticas.
Las vistas previas de biblioteca y las fantasma sin contexto de proyecto dejan vacía la
fila de referencia.

El comando compartido `list_cross_references` devuelve de cada función su `id`, `page`,
`tag`, el `text` de varias líneas y las `references` (`text`, página de destino `page`, null para
los destinos ausentes, e `id`, el símbolo al que lleva, null para un dispositivo de fluidos
vinculado). Una función dibujada varias veces lista sus colocaciones adicionales después de las
otras funciones, por tipo de representación (una de cada uno con `first_only`); una colocación remite a su función. Los filtros opcionales `id` y `page` usan identificadores nativos
de símbolo y nombres de página.
La propiedad está disponible también mediante `get_properties` y los selectores de
propiedades; `set_properties` rechaza los intentos de congelar su valor calculado.

### Rutas de propiedades y consultas

Una ruta de propiedad nombra una propiedad de un objeto: `device.rated_power` (nombre completo), `rated_power` (nombre corto dentro del tipo del objeto), `device.supplementary[2]` (índice) o `device.part.manufacturer` (saltos `.part.` y `.device.` al artículo o aparato relacionado). Una relación ausente no tiene valor; un nombre que ninguna propiedad tiene es un error.

`query_property` devuelve los objetos de un `kind` (predeterminado: el primer nombre del `path`) cuya propiedad tiene un valor o cumple `compare`: un operador (`=`, `!=`, `<`, `<=`, `>`, `>=`, `~` para contiene) y un valor leído en el tipo de la propiedad. Una magnitud admite una unidad de su grupo (`> 5 kW`; sin unidad, la unidad base SI) y se compara en SI; una unidad de otro grupo es un error.

```json
{"path": "device.drive_power", "compare": "> 5 kW", "kind": "device"}
```

Cada resultado tiene `object` (como lo lee `get_properties`), `title` y `value`. `define_property` admite también `id` (cambiar esa propiedad), `kinds` (clases de objeto separadas por comas), `unit_group` (p. ej. `power`), `bounds` (`min..max`) y `pattern`, y el tipo `quantity`; `list_property_definitions` muestra `id`, `kinds` y `unit_group`; `rename_property` da una nueva clave a una propiedad de usuario y conserva su `id`, valores y ubicaciones. Los ID de las propiedades se escriben `"client.counter"` (formato 2026.12.21): `list_property_definitions` muestra también `id_text`, el ID en esa forma (`"0.65536"`), y `rename_property` lo acepta como `property`; `id` sigue siendo el número entero del ID (una propiedad propia del cliente `c` que tenía el número `(c + 1) × 65536 + k` tiene ahora el de `"c.(65536 + k)"`, el mismo número para el cliente 0). Las adiciones son compatibles hacia atrás; `API_VERSION` no cambia. Ampliación posterior: `define_property` acepta `overrides` (los niveles en los que se puede fijar un valor, separados por comas: `project`, `function`, `object`; todos por defecto, `library` para ninguno), `set_properties` y `define_function` rechazan un valor en un nivel no permitido, `set_project_defaults` fija valores para todo el proyecto (el nivel entre la pieza y el valor por defecto de la definición; `get_properties` muestra `origin` `project` y `overridden`), y `reset_property` elimina el valor de un objeto para que se muestre de nuevo el heredado. Un valor en un nivel que la definición ya no permite se queda en el proyecto pero deja de aplicarse, hasta que el nivel vuelva a estar permitido; `get_properties` muestra los niveles permitidos `levels` y el valor heredado `inherited` (el que se mostraría sin el valor propio del objeto) de cada propiedad, y con `unapplied` el valor propio del objeto guardado en un nivel que la definición ya no permite (`reset_property` lo elimina). Propiedades de bloque: `define_property` acepta `format` (el texto de un formato que calcula el valor, en el lenguaje de formatos; una nueva definición sin `format` conserva el formato, un texto vacío lo elimina), `list_property_definitions` lo muestra, `get_properties` muestra `error` donde un formato falla (el valor es entonces `#ERR`), y el comando `eval_format` (`object`, `text`) devuelve el valor como `text`, su `type`, los `steps` dados, las propiedades leídas `reads` y los `errors`. El comando `check_format` (`text`, `class` de la propiedad, `device` por defecto) comprueba el texto de un formato sin evaluarlo: `ok`, los `errors` (un error de sintaxis con su posición, un nombre que ninguna propiedad tiene), las propiedades leídas `reads` y su `cost`, los pasos estimados (el camino más largo por el formato compilado; una ruta que pasa por un conjunto cuenta con el tamaño que el conjunto puede tener en el proyecto); `expensive` dice que el coste supera el `limit` de 2000 pasos, lo que la comprobación `expensive_formats` señala para los formatos de las definiciones de propiedades. Cada formato se ejecuta compilado y su programa se guarda según el texto enlazado. Un valor puesto en un nivel de sustitución que la definición permite prevalece sobre el formato; sin uno (`overrides` `library`), `set_properties` lo rechaza. Los formatos que se leen entre sí comparten un presupuesto de 10000 pasos y se anidan como máximo 16 niveles; un ciclo da un error a cada propiedad que lo forma. Expresiones regulares y tablas de sustitución: los formatos tienen `regex_match`, `regex_find`, `regex_find_all`, `regex_replace`, `regex_split` y `regex_captures` (también patrones con referencias inversas y aserciones de contexto; un patrón que retrocede más allá de los pasos restantes da el error de un formato que supera su presupuesto) y `replace(value, table)`. Los comandos `define_replacement_table` (`name`, `entries` como objeto de valores y los textos que los sustituyen, `level` `project` o `global`, `fallback`) y `remove_replacement_table` (`name`, `level`) gestionan las tablas: las globales se exportan e importan con la biblioteca de propiedades, las del proyecto no. Una tabla que nombra un formato no se puede eliminar mientras sea la última de su nombre, y `check_format` señala un formato que nombre una tabla que ningún nivel tiene. Las adiciones son retrocompatibles. Ampliaciones de los formatos: las funciones de dirección `address_byte`, `address_bit`, `address_add(a, bits[, startbit, bitsize])`, `address_byte_add`, `address_word_add` y `address_next_even_byte` trabajan con direcciones de PLC escritas `byte.bit` (`2.3`, también tras un operando como `I0.6` o `%IX1.7`, que el resultado conserva; un número solo si es entero; el resultado es una dirección como texto), `error(text)` termina un formato con un valor de error (`#ERR`, el texto como error de la propiedad: su información sobre herramientas en el panel de propiedades y `error` en `get_properties`; `on_error` lo captura), y el comando `freeze_property` (`object`, `keys`) escribe el valor que calcula el formato de una propiedad como valor propio del objeto, en un solo paso de deshacer, donde la definición permite un valor propio en un objeto y ningún valor del objeto o del proyecto prevalece sobre el formato (`reset_property` vuelve a aplicar el formato). Las ampliaciones son retrocompatibles. `define_function` admite `through`, los pares de puntos de conexión que atraviesa la corriente (`1:2 3:4 5:6 N:N'`, separados por espacios, comas o puntos y comas; se rechaza un par que no sean dos designaciones unidas por un solo `:`), y las definiciones de función que lista `list_function_definitions` y que devuelve `define_function` lo muestran; un valor vacío no declara ninguno. Se rechaza un par que nombra un punto de conexión que no tienen las designaciones de la definición o, sin ellas, su símbolo (un punto de conexión sin designación no se puede nombrar: la definición necesita entonces designaciones propias), y también un par de un solo punto, un punto en dos pares y los pares de una definición cuya plantilla de función no es un instrumento de medida ni una función genérica (los pares que ya tiene se mantienen, sin uso, hasta que su plantilla vuelva a dejar pasar la corriente). Sin `through` una definición conserva los pares de su base, también los que ya no encajan; una llamada que fija `symbol` o `pins` los descarta (no declara ninguno) y rechaza los pares dados en `through` que no encajan; los pares que son los integrados del símbolo de la base siguen a un nuevo símbolo con pares integrados propios o a nuevos puntos de conexión. `through_inherited` es `true` para una definición de medidor o genérica sin pares propios (una integrada distinta de los contadores de energía `fn.energy_meter` y `fn.energy_meter_ct`, que tienen pares propios, una copia de ella, o una guardada antes de que declarara pares; sigue heredando cuando cambian su símbolo o sus puntos de conexión): toma los de la definición integrada del símbolo en el que está colocada, que nombran los puntos de conexión por las etiquetas de ese símbolo, sean cuales sean las designaciones de la definición, y `through` muestra los de su propio símbolo. Los pares propios nombran las designaciones de la definición: cuando las designaciones se escriben en otro orden, hay que volver a escribir los pares. Los contadores por transformadores (`kwh3_ct`) tienen una definición integrada propia, `fn.energy_meter_ct`. Las adiciones son compatibles con versiones anteriores. Validación: `set_properties` y `set_project_defaults` rechazan un valor fuera de los `bounds` de su definición (una magnitud comparada en SI) y uno que no coincide entero con su `pattern`; `define_property` rechaza un `pattern` que no es una expresión regular y toma `protection` (`none`, `read_only`: solo las importaciones, los scripts y los plugins cambian los valores, el editor los muestra como no editables; `locked`: se rechaza todo cambio de un valor; una redefinición sin este parámetro conserva la protección), que `list_property_definitions` muestra. Las ampliaciones son retrocompatibles. Protección: el comando `set_protection` (`object`: `page:<name>`, `function:<id>` o `device:<tag>`; `off`; `source` `manual` o `automatic`) protege una página, una función o un equipo, o quita su protección; un comando o una edición que cambia o borra una página protegida (con lo que contiene) o una función protegida, cambia los artículos de un equipo protegido o borra una de sus funciones se rechaza con el motivo y no cambia nada; solo `set_protection` cambia las protecciones, y una `automatic` nunca quita una protección `manual`. La adición es compatible con versiones anteriores. `define_function` toma `residual_release` (un interruptor automático con disparador diferencial, un RCBO; se rechaza para una definición que no es un interruptor automático; sin indicarlo, según la definición integrada de su símbolo), y las definiciones de función que `list_function_definitions` lista y `define_function` devuelve lo muestran. La adición es compatible con versiones anteriores. La comprobación `values_at_disallowed_levels` enumera, por propiedad y nivel, los valores guardados en un nivel que la definición de una propiedad de usuario ya no permite (hoja de ruta 2.14); su corrección rápida, el comando `remove_disallowed_values`, los elimina en un solo paso de deshacer y devuelve `removed` y `values` (`key`, `level`, `count`). La adición es compatible con versiones anteriores.

Regiones (hoja de ruta 2.37): el plugin integrado `regions` tiene los comandos `add_region` (`page`, `points`, `name`, `kind`, los seis aspectos, `values`), `update_region`, `delete_region`, `list_regions` y `get_regions_at` (`x` e `y` o `symbol`). `define_property` admite `inherit_from_region`: un objeto sin valor propio toma el valor de la región más interior a su alrededor que tenga uno. Si se omite, una redefinición conserva el indicador; si se pide, se rechaza para clases distintas de dispositivo, función, borne y punto de conexión de PLC, para un formato y para una definición que no permite un valor por objeto, y una redefinición que lo conserva donde ya no puede aplicarse lo descarta. `list_property_definitions` muestra `inherit_from_region`, `get_properties` muestra `origin` `region` y `get_page` enumera las `regions` de la página. Un valor vacío en `values` siempre elimina el valor; se rechaza una matriz o un objeto como valor. `points` puede repetir la primera esquina al final (se omite); se rechaza una esquina a más de 1000000 mm del origen. `assign_model_option` omite las regiones (siguen a su página) y responde con `skipped_regions` y una `note`. Las adiciones son compatibles con versiones anteriores; `API_VERSION` no cambia.

Palabras que faltan (hoja de ruta 2.35): el plugin integrado `languages` tiene el comando `missing_words` (`language` opcional): para cada idioma de destino del proyecto (o el indicado) `language` y `words`, las líneas distintas de los textos del proyecto sin traducción, cada una con sus `places` (`kind`: `project`, `page`, `symbol`, `text`, `device`, `cable`, `plc_card`, `harness`, `potential`, `pct_loop` o `revision`; `page`; `object`, su id o su identificador; `field`). `define_property` admite `translate`: los valores de una propiedad de texto o de texto multilínea son textos en el idioma de origen, que el diccionario traduce en las salidas de otro idioma y que `missing_words` lista. Pedirlo para otro tipo se rechaza, una redefinición sin él conserva la marca y una definición que pasa a otro tipo la pierde. `list_property_definitions` muestra `translate`. La comprobación `translations` declara lo que lee. Las adiciones son compatibles con versiones anteriores; `API_VERSION` no cambia.

Diccionario del sistema (hoja de ruta 3.11): un diccionario que comparten todos los proyectos de un equipo, en el CSV de la exportación del diccionario (primera columna la línea de origen, una columna por código de idioma, punto y coma o tabulaciones), en el archivo que nombra `OPENECRAFT_DICTIONARY` o, si no, `dictionary.csv` en la carpeta de datos del editor; el editor y la línea de comandos lo leen al iniciar. `OPENECRAFT_DICTIONARY` debe nombrar una ruta absoluta; una escritura reemplaza el archivo entero con un cambio de nombre, de modo que un programa que lo lee a la vez ve el diccionario anterior o el nuevo. El código de idioma que encabeza la primera columna se queda con cada línea (`import_system_dictionary` cuenta líneas en `imported`): una línea que el diccionario tiene en otro idioma y no en el idioma de origen del proyecto no recibe traducción. No cambia ningún proyecto por sí mismo: `missing_words` da a cada línea la traducción que tiene en `system` (un código con región, `de-de`, sirve a `de` y al revés), y el comando `take_system_translations` de `languages` las copia al diccionario del proyecto en un solo paso de deshacer (`taken`). Las herramientas de línea de comandos `import_system_dictionary` (`path` o `csv`, `file` opcional) le añaden las traducciones de un CSV, ganando las nuevas, y `system_dictionary` (`file` opcional) muestra su `file`, sus `entries` y sus `languages`; el servidor MCP del editor deja ambas al servidor sin interfaz. Las adiciones son compatibles con versiones anteriores; `API_VERSION` no cambia.

Traducción automática (hoja de ruta 4.13): el comando `fill_translations` de `languages` (`language`, `translations`: un objeto de línea de origen y traducción) toma las traducciones de una máquina, un agente MCP que leyó `missing_words` o un servicio de traducción, en el diccionario del proyecto en un solo paso de deshacer (`filled`, `skipped`). Solo rellena las líneas sin traducción a ese idioma: una traducción hecha por una persona se queda. Las traducciones rellenadas quedan marcadas como automáticas hasta que una persona las establezca de nuevo (`set_translation`, una importación CSV, el diccionario del sistema o el panel Idiomas, que las muestra en el color de advertencia). `list_dictionary` da a cada línea los idiomas de sus traducciones automáticas en `machine` y toma `machine` (un código de idioma) para listar solo esas líneas. El archivo del proyecto guarda las marcas en `machine` de `data/languages.json`, omitido si no hay ninguna. Las adiciones son compatibles con versiones anteriores; `API_VERSION` no cambia.

Traductores (hoja de ruta 4.13): `reg.translator(name, title, help, |lines, source, target| …)` añade una traducción automática de los textos del proyecto que responde una traducción por línea (`None`: ninguna); un plugin externo la lista en `translators` de `describe` y responde a la solicitud `translate`. El comando `machine_translate` de `languages` (`language`, `translator` opcional: el primero si está vacío) le envía las líneas sin traducción a ese idioma y rellena sus respuestas como `fill_translations`, en un paso de deshacer (`filled`, `skipped`, `translator`). El panel Idiomas del editor tiene un botón *Traducción automática* para cada idioma de destino cuando un plugin ofrece un traductor, y lo ejecuta junto a la ventana. Un traductor recibe solo las líneas y los códigos de idioma y solo se ejecuta con tal comando o clic; un servicio al que llama guarda su dirección y su clave en los ajustes de su plugin, nunca en el proyecto. Las adiciones son retrocompatibles; `API_VERSION` no cambia.

Sugerencias al escribir (hoja de ruta 4.13): el comando `suggest_translations` de `languages` (`text`, `limit` opcional, 10 si no se da) lista las líneas de los diccionarios del proyecto y del sistema que contienen el texto, sin distinguir mayúsculas, y tienen una traducción a un idioma de destino: primero las que empiezan por él. Cada una tiene `text`, `translations` (código de idioma a traducción, la del proyecto antes que la del sistema) y `system` (verdadero para una línea que solo tiene el diccionario del sistema). El texto de función, la descripción de página y los textos libres del editor las ofrecen en una ventana emergente bajo el campo mientras se escribe; elegir una establece el texto y copia en el diccionario del proyecto las traducciones que no tiene, en un paso de deshacer. Solo se leen los diccionarios: nada sale del ordenador al escribir. Las adiciones son compatibles con versiones anteriores; `API_VERSION` no cambia.

Textos de propiedades colocados: el comando `remove_placed_property` (`id`, `key`) del plugin integrado `properties` elimina el texto de la clave, cada copia de ella, y responde con `removed` y `placed`; se rechazan una clave no colocada en el símbolo y una clave a la que está acoplado otro texto del símbolo. `get_page` enumera las `placed_properties` de cada símbolo: `key`, `dx`, `dy`, `size`, `hidden` y `dock_to`. `place_property` y `remove_placed_property` ignoran los espacios alrededor de `key`. Las adiciones son compatibles con versiones anteriores; `API_VERSION` no cambia.

Colocaciones adicionales: un símbolo que muestra una función dibujada en otro lugar (hoja de ruta 2.19) tiene en `get_page` `placement_of`, el identificador del símbolo de esa función; su `label` y su `function_text` son los de la función. `update_symbol` con `label` o `function_text` y los comandos de propiedades cambian la función, y se rechazan donde está dibujada en una página liberada.

Operaciones de colocaciones (hoja de ruta 2.19): el plugin integrado `drawing` tiene cinco comandos para los símbolos de un dispositivo. `id` es el identificador de un símbolo; `list_placements` indica además para cada símbolo `function`, el identificador del símbolo que lleva su función, y `main`, si esa función es la función principal del dispositivo o podría serlo. `place_function` (`id`, `page`, `symbol`, `x`, `y`, opcionales `rotation` y `mirror`) dibuja una vez más la función de `id`, una función o una de sus colocaciones. El símbolo nuevo es una colocación adicional y tiene que ser un símbolo unifilar o de vista general; en una página de vista general vale cualquier símbolo salvo uno P&ID. Una función dibujada solo en unifilar toma su símbolo multifilar en una página de esquema: entonces el símbolo nuevo es la función y el antiguo su colocación, y la respuesta lo indica en `function_moved` (`from`, `to`). El comando lo rechaza cuando otro símbolo tiene la función principal del dispositivo (una función auxiliar lo sigue siendo a su lado), cuando la única función principal pasaría a ser un contacto y con un símbolo P&ID. `move_placement` (`id`, `x`, `y`, opcional `page`) mueve un símbolo, también a otra página; conserva su identificador, su designación y sus enlaces, y los cables de la página que deja se quedan allí. Ambos rechazan una página gráfica, un tipo de representación que no está activo y una segunda colocación de un tipo distinto de `overview`; `move_placement` tampoco lleva la función misma a una página de vista general, salvo que su símbolo sea un símbolo de vista general, ni la única función principal de un dispositivo, dibujada en unifilar. `replace_symbol` (`id`, `symbol`) cambia el símbolo por uno con el mismo número de puntos de conexión y rechaza otro número, que `update_symbol` admite; con ambos, una colocación adicional lo sigue siendo. Un cambio de símbolo que cambia el tipo de representación se comprueba como un movimiento y se rechaza si deja el dispositivo sin función principal. Estos tres responden con el símbolo, su `page` y su tipo de representación (`type`), los dos primeros también con `wires_cut` cuando el símbolo se insertó en cables. `remove_placement` (`id`) quita un símbolo y responde con `removed`, `tag` y `function`, el símbolo que lleva ahora la función, o `null` cuando la función ha desaparecido con su único símbolo. Rechaza la única colocación de la función principal; una vista general o un elemento del diseño del armario no cuenta como otra. `set_main_function` (`id`) convierte la función en la función principal de su dispositivo: los demás símbolos de una función principal de este pasan a ser funciones auxiliares. Responde con `tag`, `main` y `auxiliary` (sus identificadores), y rechaza una función que no está en ninguna representación que pueda llevar la función principal y, junto a otras funciones, un símbolo que no dibuja una función principal, como un contacto. Un dispositivo al que solo le quedan funciones auxiliares (su función principal eliminada o con otra designación, una copia) recibe la primera como función principal. Los cinco rechazan un símbolo que no pertenece a ningún dispositivo, un carril, una canaleta u otro elemento del diseño del armario que no sea un dispositivo y un cambio en una página liberada. El tipo de representación resulta de la página y del símbolo. El ajuste del proyecto `project.active_representation_types` enumera los tipos activos, sus claves separadas por comas (`multi_line`, `single_line`, `overview`, `pid`, `fluid`, …; vacío: todos), y rechaza una clave desconocida; la comprobación `representation_types` avisa de los símbolos de dispositivos dibujados en otro tipo. Cuando una función pasa a otro símbolo, por `remove_placement`, `place_function` o el borrado de su símbolo, ese símbolo con su propio identificador es la función desde entonces: lea el identificador en la respuesta o de nuevo en `list_placements`. Las adiciones son compatibles con versiones anteriores; `API_VERSION` no cambia. `link_placement` (`id`, `function`) convierte el símbolo `id` en otra colocación de la función `function` de su dispositivo dibujada en otro lugar: un símbolo unifilar o de vista general, o un dibujo multifilar en una página de esquema con el mismo tipo de función y las mismas designaciones de puntos de conexión, que pasa a ser su referencia cruzada de pareja (tipo `pair_cross_reference`, como en EPLAN). Una referencia cruzada de pareja no tiene cables: `link_placement` rechaza un dibujo cableado y nombra sus puntos de conexión cableados. La función cableada y su referencia cruzada de pareja se refieren la una a la otra, y la función principal del dispositivo ya no enumera esa función. Con `function` 0 el símbolo vuelve a ser una función propia. Responde con `id`, `function` y el tipo de representación (`type`). La comprobación del proyecto informa de las designaciones de puntos de conexión de un dispositivo usadas por dos de sus funciones dibujadas del mismo modo y ofrece `link_placement` como corrección rápida.

Colocaciones en el diseño del armario (hoja de ruta 2.19): un elemento de un dispositivo entero es la colocación `panel_2d` de la función principal de su dispositivo. `list_placements` da también `function` y `main` para él; `function` es `null` para un borne o un artículo colocados por separado y para un dispositivo sin función principal. No se guarda nada para ello: después de `set_main_function` el elemento pertenece a la nueva función principal, y `rename_device` cambia el nombre del elemento junto con el dispositivo. `place_function` con `enclosure` (`face` opcional) en lugar de `page` y `symbol` coloca allí el dispositivo de la función principal `id` (`id` también puede ser el elemento de un dispositivo entero en el diseño del armario: representa su función), con el artículo y el tamaño de sus artículos, y responde con el elemento, su `enclosure`, `type` y `function`. Rechaza una función que no es la principal, un dispositivo que ya está en el diseño del armario (también con su grupo de dispositivos o su válvula), una sala, y `page`, `symbol`, `rotation` o `mirror` junto a `enclosure`. `remove_placement` quita el elemento `id` de un dispositivo del diseño del armario; lo que está montado encima se queda. Su `function` es la función que mostraba el elemento y que permanece en el esquema, o `null` donde `list_placements` da `null`. `move_placement`, `set_main_function` y `replace_symbol` rechazan un elemento del diseño del armario: `set_panel_item` lo mueve. Las adiciones son compatibles con versiones anteriores; `API_VERSION` no cambia.

Conectores complementarios (hoja de ruta 2.21): una fila de `project.plugs` puede tener `mate`, el id oculto del dispositivo de su conector complementario (su identificación es la clave de ese id en `device_ids`); los pines de un conector y de su complementario con la misma designación se acoplan cuando ambas filas se nombran mutuamente. El plugin integrado `plugs` tiene los comandos `couple_plugs` (`plug`, `counterpart`; un conector acoplado antes se desacopla de su complementario anterior, una identificación que no es un conector se rechaza) y `uncouple_plugs` (`plug`), cada uno un paso de deshacer para ambos conectores, y `get_plug` muestra `counterpart` (`id` y `plug`, `null` sin complementario). Las filas de los conectores cambiaron, así que `API_VERSION` es 2; un plugin escrito para 1 sigue funcionando, y un proyecto con el que responde conserva `mate` tal como lo recibió.

### Normas ordenadas

Los anfitriones que anuncian `library_standards` guardan `standards` en el proyecto: `order` (las normas delante de General, gana la primera que tiene una clave), `kinds` (listas de tipos sueltos), `pins` (por tipo y clave, la norma con la que se queda un elemento) y `libraries` (por norma, sus `plot_frame`, `macro`, `page_template` y `plot_style_table`). Un marco, una macro 3D, una plantilla de página o la tabla de estilos de trazado se busca por su clave en las normas de la lista hasta General, los elementos propios del proyecto. Un proyecto cuyas normas contienen elementos se escribe en el formato de archivo 9, uno sin ellos en el formato 8. Un plugin que responde con un proyecto conserva `standards` tal como lo recibió; los campos y tipos que el anfitrión no conoce también se conservan.

El plugin integrado `standards` tiene los comandos `list_standards`, `set_standards` (`order`, `kind`), `copy_library_item`, `remove_library_item`, `pin_library_item` (un `standard` vacío retira la fijación; se rechaza si no hay ninguna) y `resolve_library_item` (`kind`, `key`). `set_library_master` (`folder`; vacío la quita) establece la biblioteca maestra de General, una carpeta de la empresa que `sync_library` toma como `source` cuando no se nombra ninguna y con la que el editor compara al abrir el proyecto (`masters` de `list_standards`). `set_library_follow` (`mode`: `offer` o `apply`; `followed` de `list_standards`) define cómo sigue el proyecto esa biblioteca maestra: con `apply`, el editor toma sin preguntar los elementos más recientes en la biblioteca maestra, como un solo paso de deshacer, al abrir el proyecto y en *Sincronizar biblioteca…*, y solo ofrece el resto (nunca un elemento nuevo, uno cambiado en ambos lados, una copia más reciente del proyecto o un elemento fijado); se rechaza sin biblioteca maestra, y quitar la biblioteca maestra quita también el modo. `set_standards` y `remove_library_item` se rechazan, nombrando las páginas, cuando un marco que usan las páginas dejaría de encontrarse. Editar o borrar un elemento que oculta una norma lo rechazan `set_frame`, `delete_frame`, `save_page_template`, `delete_page_template`, `save_panel_macro` e `import_plot_styles`; `list_page_templates` da `standard` (la norma de la que viene una plantilla) y cuenta una plantilla como `builtin` solo mientras ninguna norma la tiene; `parts_company_forms` deja fuera los marcos que oculta una norma y los nombra en `shadowed`. La comprobación `standards` lista los marcos de las páginas tomados de una norma más abajo en la lista que la primera que tiene su tipo. Los nombres de normas se escriben en minúsculas y solo contienen letras, dígitos, `_`, `-` y `.`; los nombres de un archivo de proyecto se normalizan igual al leerlo (`general` es General: sus elementos en `libraries` se descartan). `copy_library_item` solo copia en una norma de la lista del tipo. Un proyecto compartido solo pasa al formato 9 en el servidor de proyectos mientras ninguna otra sesión lo tiene abierto (el guardado se rechaza hasta que cierren), porque las sesiones de versiones anteriores no notarían el cambio. Las adiciones son compatibles con versiones anteriores; `API_VERSION` no cambia.

### Números de elemento del proyecto

Los símbolos y definiciones de función del proyecto guardan un número de elemento propio (hoja de ruta 3.7), según el esquema de numeración de su tipo (`list_numbering_schemes`): `number` de un símbolo y de una definición de función en el archivo de proyecto, omitido cuando está vacío (un proyecto que contiene uno se escribe en el formato 2026.12.21). `set_item_number` (plugin `numbering`; `kind` `symbol` o `function_definition`, `key`, `number`, vacío lo retira) lo asigna en un paso de deshacer y rechaza un número que no se ajusta al esquema, que tiene otro elemento del tipo (para una definición de función también uno suministrado) o cuyo segmento de puntos de conexión (el quinto; `n` para cualquier cantidad) difiere de los puntos de conexión del elemento; `list_item_numbers` (`kind`, opcional) lista los elementos con su `number` (`null`: ninguno). `list_function_definitions` y `define_function` muestran `number` (una definición suministrada su número derivado); una copia bajo otra clave (`from`) no toma el número de su base. La comprobación `item_numbers` informa de esos números escritos a mano en los archivos. Las adiciones son compatibles con versiones anteriores; `API_VERSION` no cambia.

### Hashes de los elementos de biblioteca

`list_library_items` (plugin `library`, solo lectura) lista los elementos de biblioteca del
proyecto (artículos, símbolos, cajetines, marcos, macros, esquemas de informes y los demás
tipos que una carpeta de proyecto escribe como archivos de `library/`), cada uno con `kind`,
`key`, `id` y `hash`. `kind` lista solo los elementos de un tipo: `part`, `symbol`, `title_block`, `plot_frame`, `macro`, `report_scheme`, `property_scheme`, `function_definition`, `property`, `table`, `page_template`, `layer`, `report_form`, `rule_set`, `plot_style_table`, `dictionary`, `labeling_scheme`, `page_type`, `report_definition`, `check_scheme`, `view_definition`, `revision_style`, `revision_index_scheme`, `segment_definition`; otro
nombre es un error que los enumera.

`pin_library_revision` (`kind`, `key`; `unpin` lo quita) fija un elemento de biblioteca en la
revisión del proyecto: `sync_library` y el diálogo *Sincronizar biblioteca* lo listan con el caso
`pinned` y no lo sustituyen ni lo eliminan, aunque el origen sea más reciente, y un `take` de él
se rechaza. Las fijaciones se guardan en `standards.revision_pins` (por tipo, los ID de los
elementos, de modo que una fijación sigue a un cambio de nombre); `list_library_items` las da como
`revision_pins`. `unpin` también acepta un ID así como `key`: la fijación de un elemento que ya no
existe no la encuentra ninguna clave.

El hash es el hash BLAKE3, en 64 dígitos hexadecimales, del contenido del elemento en una
forma normal: el `item` de su archivo como JSON sin espacios, las claves de cada objeto
ordenadas por sus bytes UTF-8. En las cadenas solo se escapan `"` y `\` (`\"`, `\\`) y los
caracteres de control U+0000 a U+001F, como `\b`, `\f`, `\n`, `\r`, `\t` o si no `\u00xx`
con dígitos hexadecimales en minúscula; cualquier otro carácter queda en UTF-8. Un entero de
64 bits (un número escrito sin `.` ni exponente, de -2^63 a 2^64-1) se escribe exactamente con
sus dígitos, también por encima de 2^53. Un número de coma flotante entero dentro de 2^53 se
escribe como entero (`60.0` como `60`), salvo -0.0, que conserva su signo y se escribe
`-0.0`. Cualquier otro número de coma flotante se escribe en la forma más corta que se vuelve
a leer como el mismo valor, como la escribe serde_json 1.0.154 (con zmij): con punto decimal
cuando su primer dígito está entre 10^-5 y 10^15 (`0.00001`, `123.456`), si no con un
exponente con su signo y sin ceros a la izquierda (`1e-7`, `1e+21`, `1.5e+300`).

El ID, la clave y el nombre del sobre no se incluyen en el hash. Donde el elemento contiene su
nombre (`key` de un símbolo, `number` de un artículo, `name` de un cajetín), un cambio de
nombre cambia ese campo y con ello el hash; el formulario de un tipo de informe
(`report_form`) no contiene el informe al que sirve, así que al renombrarlo conserva el hash.
El ID indica que dos elementos son el mismo. El hash es el del elemento en su archivo, y un
guardado que no cambia nada lo conserva.

Una entrada no se lista cuando su clave está vacía, cuando otra entrada de su tipo tiene la
misma clave o cuando su clave da el nombre de archivo de otra entrada; cada una de esas
entradas figura bajo `skipped` con `kind`, `key` y `reason` (`empty_key`, `repeated_key`,
`same_file`), así que una clave repetida da una entrada por cada entrada que la comparte. Una
clave repetida o un nombre de archivo compartido guarda todo el tipo en su archivo de datos en
lugar de un archivo por elemento, igual que una clave vacía en los tipos guardados en un
archivo de datos; los artículos y los símbolos escriben una entrada con clave vacía en un
archivo propio. Las demás entradas de un tipo guardado en su archivo de datos se listan
igualmente, con el hash que tendría su propio archivo. La ampliación es compatible con
versiones anteriores; `API_VERSION` no cambia.

```json
{"items": [{"kind": "symbol", "key": "user:x", "id": "0193a4c2-…", "hash": "9f2c…"}], "skipped": [{"kind": "title_block", "key": "A3", "reason": "repeated_key"}, {"kind": "title_block", "key": "A3", "reason": "repeated_key"}]}
```

### Tipos de página

Cada página tiene un tipo de página, un elemento de biblioteca (tipo `page_type`) que decide cómo se comporta la página: `list_page_types` lista los tipos integrados (uno por clase de página: `schematic`, `cover`, `report`, `mounting`, `drilling`, `overview`, `graphic`, `document`, `installation_plan`, `model_view`) y los del proyecto con `key`, `name`, `base`, `flags` (`analysed`, `autoconnect`, `report`, `graphic`, `planning`, `topology`), `origin` y `document_kind`. `define_page_type` (`key`, `name`, `base`, `flags`, `remove`) añade o cambia un tipo del proyecto basado en uno integrado (un tipo nuevo empieza con los indicadores de su base; un tipo con la clave de uno integrado ocupa su lugar; se rechaza un cambio que las páginas del tipo no podrían tomar); `set_page_type` (`page`, `type`) da a una página un tipo basado en el tipo integrado de su clase y rechaza un tipo gráfico para una página con funciones. La lista de redes, el índice de dispositivos, las referencias cruzadas y la numeración solo toman las páginas de un tipo `analysed`; en las demás páginas de esquema y de vista general, solo los símbolos unifilares y de vista general pertenecen a sus dispositivos. Las ampliaciones son compatibles con versiones anteriores; `API_VERSION` no cambia.

### Origen y destino de las conexiones

Los anfitriones que anuncian `connection_source_target` dan a cada conexión de
`list_connections` su origen como `from` y su destino como `to`. Gana la primera regla que
decide: un intercambio de los extremos (`layout.connection_sources`, pares de `source` y
`target` como puntos de conexión del tipo `-K1:13`), una preselección en un punto de conexión
de una función colocada (`pin_ends` del símbolo, índice del punto a `Source` o `Target`; dos
extremos con la misma preselección no deciden nada), el origen que indica un dibujo
(uniones en T orientadas, destinos de hilos dibujados, los cables de una página con un cable
por conexión) y después la opción del proyecto `wire_settings.source_by`: `Placement` (por
defecto, el extremo colocado primero: página, luego de izquierda a derecha, de arriba abajo)
o `TagOrder` (el extremo cuya identificación con sus identificadores de estructura va
primero, después el punto de conexión; los extremos sin identificación conservan la
colocación). `wire_settings` acepta `source_by` (`placement` o `tag_order`).
`exchange_connection_ends` (plugin `wiring`, `from`, `to`) intercambia los extremos de una
conexión en un solo paso; las terminaciones y los demás datos de cada extremo se guardan por
punto de conexión, así que cambian de papel con él. `set_connection_point_end` (`id`, `pin`,
`end`: `source`, `target` o `none`) fija la preselección. Los archivos antiguos se cargan sin
cambios; las ampliaciones son compatibles con versiones anteriores y `API_VERSION` no cambia.

```json
{"source": "-K2:A1", "target": "-K1:A1"}
```

### Pasarelas de PLC

Un plugin puede conectar la simulación a un PLC fuera de ella: TwinCAT, PLCSIM Advanced, un PLC de software en otro
ordenador. Enumera **pasarelas de PLC** en `plc_gateways` de `describe`: `name`, `title`, `run` (el programa, iniciado
en la carpeta del plugin como su `run`) y `params` (su configuración, como un AMS Net ID). El host convierte cada una en
un backend de PLC junto al programa integrado (`list_plc_backends`; un plugin de Rust añade uno con
`reg.plc_backend(PlcBackend { … })` y `PlcKind::Link`) e inicia su programa una vez por ejecución de la simulación, con
la variable de entorno `OPENECRAFT_PLC_GATEWAY` igual al nombre de la pasarela. El programa y el host intercambian
entonces un objeto JSON por línea en su entrada y salida estándar; las líneas de la salida que no son un objeto JSON se
omiten, y el final de lo que escribe en stderr acompaña al error que detiene la ejecución.

```jsonc
// host -> gateway, once
{"hello": {"api": 1, "cycle": 0.01, "mode": "lockstep", "args": {"ams_net_id": "5.1.2.3.1.1"},
           "points": [{"name": "Start", "address": "%I0.0", "type": "BOOL", "input": true},
                      {"name": "Valve", "address": "%Q0.0", "type": "BOOL", "input": false}],
           "program": "Valve := Start;"}}
// gateway -> host, within 10 s
{"ready": {"modes": ["lockstep", "free"], "missing": []}}
// each cycle of the PLC, answered within 2 s
{"scan": {"time": 1.23, "inputs": {"Start": true}}}
{"outputs": {"Valve": true}}
// at the end; a program still running shortly after is stopped
{"stop": {}}
// instead of an answer: stops the run with the message
{"error": "ADS error 1861"}
```

- Valores: `BOOL` como `true` / `false`, `INT` como valor bruto (analógico de 0 a 27648), `REAL` como número
  (voltios). Los nombres son los de los puntos; la pasarela los cualifica como su PLC necesita (`GVL_IO.Start`, como la
  exportación `plc_twincat`). Una salida que la respuesta omite conserva su valor.
- `program` es el programa de PLC del proyecto en texto estructurado, para una pasarela que lo ejecuta (un PLC de
  software); una que conecta un PLC con programa propio lo deja de lado.
- `mode`: `lockstep` (el valor por defecto) es un ciclo del PLC por `scan`: la pasarela escribe las entradas, hace que
  el PLC ejecute un ciclo y lee las salidas (TwinCAT con TC1701 External Control, PLCSIM Advanced). `free`: el PLC
  funciona con su propio reloj, la pasarela escribe las entradas y lee las salidas, y la simulación sigue el reloj del
  ordenador a velocidad 1. `ready.modes` dice lo que la pasarela sabe hacer; el host rechaza una ejecución en un modo
  que no enumera.
- `ready.missing`: los nombres que el PLC no conoce; la ejecución empieza sin ellos y los enumera.
- El editor habla con la pasarela en un hilo junto a su ventana, de modo que un PLC que responde despacio o no responde
  nunca la bloquea; la línea de comandos lo espera. `simulate` admite `plc`, `plc_args`, `plc_mode` y `all_scenarios`;
  el servidor MCP solo inicia una pasarela si se inició con `--allow-plc <names>`. La comprobación del proyecto
  reproduce los escenarios con el programa integrado. Las pasarelas no están disponibles en el navegador. La adición es
  compatible con versiones anteriores; `API_VERSION` no cambia.
