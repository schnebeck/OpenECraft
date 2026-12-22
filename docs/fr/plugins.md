# Plugins

OpenECraft s'étend par la crate `openecraft-api`. Un plugin ajoute

| Extension | Ce que c'est | Éditeur | Ligne de commande / MCP |
| --- | --- | --- | --- |
| Commande | fonction sur le projet avec des paramètres typés, renvoie du JSON | volet *Commandes de plugin* (onglet *Plugins* : chaque commande par plugin avec une recherche ; les favoris, dans l'ordre que leur donnent *Monter* / *Descendre* dans le volet, les commandes utilisées récemment et un menu par plugin externe sur l'onglet ; un formulaire pour les paramètres, dont la page affichée et sa sélection remplissent les paramètres obligatoires `page`, `id` et `ids` ; les propriétés d'un symbole montrent son identifiant d'élément) et la recherche de commandes | une commande / un outil à part entière |
| Contrôle | ajoute des messages au contrôle du projet | volet *Messages* | `check` |
| Rapport | tableau généré à partir du projet, ou qui dépend du projet (`reg.report_source(…)`), ou une étape de code de définitions de rapport (`reg.report_step(…)`) | volet *Rapports*, pages de rapport et blocs de rapports | `report --kind <name>` |
| Exportateur | fichier généré à partir du projet | *Fichier › Export* | `export --format <name>` |
| Importateur | fichier de projet d'un autre programme, lu comme nouveau projet | *Fichier › Import › Importer le projet d'un autre programme…* et *Fichier › Ouvrir* | `import_project` |
| Merger | fichier d'un autre système dont les enregistrements sont importés dans le projet ouvert, montrés d'abord comme proposition | *Fichier › Import › Importer dans le projet ouvert* | `import_into` |
| Invite | tâche pour un assistant IA, rédigée à partir du projet et de ses paramètres | `/name` dans le volet *Assistant IA* | `list_prompts`, `get_prompt` ; MCP `prompts/list`, `prompts/get` |
| Bouton du ruban | bouton avec un titre dans un groupe, qui lance une commande du même plugin (`Registry::ribbon_button`) | onglet *Plugins* | listé par `plugins` |

Un importateur lit les octets d'un fichier et répond par un projet à part entière et, en
phrases, par ce que le fichier contient et que le projet ne contient pas
(`Registry::importer`, avec les extensions de fichier qu'il lit) ; les interfaces le
choisissent d'après l'extension du fichier. Les paramètres d'un importateur
(`Registry::importer_with`) sont ce que l'utilisateur peut choisir : l'éditeur les demande
avant l'import, la ligne de commande les prend comme `--options`. Un importateur peut
aussi dire ce qu'il faut savoir d'un fichier avant de l'importer (`Registry::notes`) :
l'éditeur affiche ces phrases au-dessus des paramètres, la ligne de commande avec
`import_project --inspect`. Le plugin intégré `project_imports` lit les projets
d'Elektroplanung (`.epr`) et les exports de projet d'EPLAN (`.epj`) ; pour `.epr`, il nomme
aussi les feuilles qui ne tiennent pas sur leur page.

Un merger (`Registry::merger`) lit un fichier d'un autre système en enregistrements (`interchange::Incoming` : le système et, par enregistrement, son ID étrangère, sa clé et ses champs) et n'écrit jamais. L'hôte associe chaque enregistrement à un objet du projet ouvert, d'abord par la clé étrangère du système, puis par sa clé (le repère d'appareil), sinon il est nouveau ; un enregistrement qui correspond de plus d'une façon est listé comme ambigu, jamais deviné. `import_into` montre la proposition (ajouté, modifié avec l'ancienne et la nouvelle valeur, inchangé, ambigu) et, avec `dry_run` false, en fait une seule étape d'annulation qui enregistre aussi les clés étrangères des nouveaux objets. Le plugin intégré `project_imports` a `device_list`, une liste d'appareils en CSV (colonnes `tag`, `id`, `description`, `part`). Un schéma d'importation du projet (`set_import_scheme`, `list_import_schemes`, `remove_import_scheme` ; *Schéma d'importation* dans l'aperçu) lit un fichier dont les colonnes portent d'autres noms : la colonne de la clé, de l'ID étrangère et de chaque champ, chacune avec une conversion, une expression du langage de format sur la `value` de la colonne (`upper(trim(value))`, `"-" & value`, `regex_replace(value, "^=A1", "")` ; une valeur vide reste vide ; les étapes des versions antérieures comme `trim|upper|prefix:-` sont converties en l'expression à la lecture du schéma ; un champ dont la conversion ne peut pas être lue ou échoue est listé avec le statut `invalid` et son `error` et laissé de côté, une colonne de clé ou d'ID avec une telle conversion arrête l'importation), et ce qu'il advient d'un objet ayant une clé du système que le fichier ne nomme plus (`leave` ; `mark` : listé ; `delete` : proposé à la suppression, supprimé seulement s'il est choisi) ; `import_into` le prend comme `scheme`. Un merger garde chaque colonne d'un enregistrement telle que le fichier la nomme dans `source`, que lit un schéma. Les mêmes lignes décrivent deux importations intégrées qui ne sont pas des mergers : `import_integration` (ERP, PDM, PLM) répond avec elles dans `rows` (un enregistrement qui ne correspond à rien est ambigu) et enregistre les numéros de document des pages qu'il modifie comme clés étrangères du connecteur, de sorte qu'une page renommée entre-temps est retrouvée par son numéro ; `import_automationml` avec `dry_run` répond avec une proposition dont `whole` vaut true (elle est appliquée en entier : stations, systèmes de bus, modules) et enregistre l'ID de chaque module comme clé étrangère du système `automationml`, de sorte qu'une carte dont le repère d'appareil a changé est retrouvée. Un projet a un ID propre (`ProjectInfo::id`, donné à chaque nouveau projet ; un projet d'une version antérieure n'en a pas) : le GUID d'un objet dans les fichiers d'échange est dérivé de celui-ci et de l'ID de l'objet (`objectid::guid`, `Project::guid`), il reste donc quand l'objet est renommé, et l'import retrouve l'objet par lui sans enregistrer de clé (`objectid::object_of_guid`), même s'il a été supprimé entre-temps (listé comme ambigu). Un dossier de projet a l'ID de son projet (un dossier d'une version antérieure, dont le projet a un autre ID, laisse au projet le sien, de sorte que les fichiers d'échange écrits auparavant gardent leurs GUID) ; *Enregistrer sous…* dans un autre fichier, *Copier le projet* et *Nouvel ID de projet* donnent au projet un nouvel ID, de sorte que les GUID de la copie ne sont pas ceux de l'original, tandis qu'un clone, une sauvegarde ou une copie de travail les garde. Le système de ces ID est `openecraft` (`interchange::OWN`) : l'exportateur `device_list` écrit la liste des appareils avec eux par défaut (`system` nomme un autre système dont le fichier reçoit les clés, aussi dans un profil d'export), de sorte qu'une liste modifiée ailleurs revient par le merger `device_list` avec le système `openecraft` ; l'export AutomationML donne à chaque module le GUID de son appareil.

Une invite (`Registry::prompt`) est une tâche fréquente pour un assistant IA : son texte,
destiné au modèle et en anglais, est rédigé à partir du projet et des paramètres donnés
par l'utilisateur. Le plugin intégré `assistant_prompts` propose `review_project`,
`fix_errors`, `explain_page`, `draw_circuit` et `suggest_parts`.

Les noms sont en snake_case et uniques parmi tous les plugins ; les commandes ne doivent pas
prendre le nom d'un outil intégré. Les modifications qu'une commande apporte au projet
forment une seule étape d'annulation : chaque interface exécute une commande comme une
transaction du journal des opérations du projet (avec le nom de la commande et l'interface),
une commande qui échoue ne change rien, et les ajustements qui la suivent (appareils qui
suivent les cadres de structure et les régions, presse-étoupes) font partie de la même étape. Le projet
renvoyé par un plugin externe est enregistré comme la différence avec le projet
reçu. Une modification qui ne peut pas devenir une étape d'annulation (elle ne correspond pas au projet tel que validé en dernier) est refusée : la commande échoue et le projet reste tel qu'il était.
Les commandes de tout plugin peuvent s'exécuter en lot (l'outil `batch`, `Plugins::run_batch`) : une
seule étape pour toutes, l'analyse, les pages de rapport qui suivent et l'écriture d'un dossier de
projet une fois à la fin ; si l'une échoue, tout le lot est annulé et l'erreur indique son étape, comptée à partir de 0.
Avec `dry_run` (`output::preview_batch`), les commandes s'exécutent sur une copie avec son propre
historique : le projet et son historique restent tels qu'ils étaient, et la réponse liste les modifications
de chaque objet (`changes`) et les opérations typées de l'étape (`ops`, `output::ops_json`) ; au-delà de
`output::PREVIEW_LIMIT`, elle ne donne que les nombres.

Un plugin Rust peut enregistrer une commande avec `reg.command_ctx(name, help, params, body)`
au lieu de `reg.command(…)` : le corps reçoit un `Ctx` (`project`, `set`, `create`,
`delete`, `edit`) au lieu d'un `&mut Project`, et ce qu'il change est enregistré comme
opérations typées, de sorte qu'annuler et rétablir gardent les ids de ce que la commande
a créé, supprimé et déplacé. `Command` a un nouveau champ public `ctx` (`None` pour les
commandes enregistrées par `reg.command` ; les commandes des plugins externes en ont
un) et est construit par le registre ; le code qui construit un littéral
`Command { … }` doit l'ajouter.
Le type de table `builtin::Spec` et `builtin::add_commands` de `openecraft-api` sont
supprimés : une commande intégrée est une entrée `CtxSpec` (`add_ctx_commands`).
`openecraft-cli plugins` liste les plugins chargés,
*Outils › Gérer les plugins* dans l'éditeur les active et les désactive (l'éditeur s'en
souvient).

Dans *Plugins › Gérer les plugins*, saisissez un dossier de plugin contenant `plugin.json`,
ou un dossier parent dont les sous-dossiers contiennent des plugins, et cliquez sur *Charger
les plugins*. L'éditeur les charge pour la session en cours et mémorise les dossiers
utilisables pour les lancements suivants. Un plugin voisin en échec n'empêche pas de
mémoriser les plugins qui se sont chargés. `OPENECRAFT_PLUGINS` reste disponible pour une
configuration par l'environnement.

## Plugins Rust

Les plugins intégrés se trouvent dans `crates/openecraft-api/src/builtin.rs` et ses
sous-modules et sont compilés dans chaque interface (aussi la version web) : les contrôles,
rapports et exports de projet de `openecraft-core`, les statistiques du projet, les contrôles
de l'implantation d'armoire, la fabrication d'armoires, le cycle de vie des articles, et un
plugin par domaine de commandes de projet (pages, feuilles, dessin, boîtes d'appareil,
appareils, connecteurs, automates, potentiels, génie des procédés, schémas unifilaires,
tableaux, ingénierie, électrotechnique, implantation d'armoire, salles, bâtiments, éclairage, baies
19 pouces, cheminement, câblage de terrain, câblage, faisceaux, intégration, langues,
éléments de bibliothèque, structure, régions, propriétés, configurateur, blocs de rapports, gestion de projets). Un domaine
liste ses commandes dans une table `CTX_COMMANDS` de `CtxSpec` (`builtin/<area>.rs`), des corps qui passent par un `Ctx` ; la ligne de
commande et le serveur MCP les proposent comme outils à côté des outils de session de
`cli/`. Les outils qu'une interface avec un projet ouvert exécute
elle-même, parce qu'ils ont besoin de son historique d'annulation, de son fichier ou de l'ordinateur
(`undo`, `redo`, `project_info`, `set_project_info`, `assign_part`, `add_title_block_image`, `batch`, `run_code`), sont
définis une seule fois dans `openecraft_api::output::HOSTED`, et ce qu'ils changent dans le projet
est partagé ; le serveur MCP et l'assistant IA de l'éditeur les exécutent sur le projet ouvert, chaque modification y
étant une étape d'annulation, et ses `find_tools` et `describe_tool` nomment les outils du serveur
sans interface qu'il laisse de côté, avec la raison. Les contrôles de projet eux-mêmes sont des entrées de registre de
`openecraft_core::checks` (un `Check` par domaine, avec un nom en snake_case), et les types
de registre, les paramètres et les tableaux sont définis dans
`openecraft_core::{ext, params, table}`. Un plugin implémente `Plugin` :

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

`accepts` (après un `exporter_with`) déclare les caractères que la cible de l'exportateur
ajouté en dernier accepte dans les noms (`Charset` : `Charset::iec_identifier()` pour les
variables d'automate, `with_max_len`). L'exportateur convertit ses noms avec
`charset::Names` et les renvoie avec le fichier sous la forme `Exported { content, changed }` ;
l'éditeur affiche les noms modifiés après l'export, `export` de la ligne de commande et de
MCP les liste sous `changed`, et `list_exports` indique l'`accepts` de chaque exportateur.

Un profil d'exportation du projet (`set_export_profile`, `list_export_profiles`,
`remove_export_profile` ; sous *Profils d'exportation du projet* dans Fichier › Exporter)
est une exportation avec ses réglages pour une cible : l'exportateur, la langue, les
valeurs de ses paramètres en texte et les caractères que la cible accepte. `export` le
prend comme `profile` (les autres paramètres donnés l'emportent) ; un exportateur avec
`accepts` reçoit alors ces caractères comme paramètre `charset` (le JSON de `accepts` ;
`interchange::charset_of`) et écrit ses noms avec eux au lieu des siens. Les schémas d'importation
et les profils d'exportation sont des éléments de bibliothèque (`import_scheme`,
`export_profile` ; `library/general/`) : une synchronisation de bibliothèque les reprend de la
bibliothèque maître de l'entreprise (`set_library_master`, `sync_library`), et en ligne de commande
`import_into` et `export` trouvent aussi celui de la bibliothèque maître qui manque au projet (celui du projet du
même nom l'emporte). Un dossier d'une disposition plus ancienne les garde dans son index jusqu'au
prochain enregistrement.

Les exports de dessins PDF, SVG, HTML, DXF et DWG prennent leur propre marquage de révision :
`style` (un style de révision du projet par son nom ; vide : le style intégré) et `since` (la
révision depuis laquelle les modifications sont marquées ; vide : la dernière diffusée), les
paramètres `openecraft_core::exporters::{REVISION_STYLE, REVISION_SINCE}`. Un exportateur d'un
plugin Rust qui dessine des pages ajoute les deux à ses paramètres et dessine par
`exporters::marked`, qui lui donne une copie du projet avec ce marquage (`revision::set_marking`,
qui refuse un nom que le projet n'a pas) et une analyse avec les modifications de la copie
(`Analysis::with_changes`) ; sans eux, il reçoit le projet et l'analyse tels quels. Le projet et
l'écran ne changent jamais. Les ajouts sont rétrocompatibles ; `API_VERSION` reste inchangée.

Les `keywords` sont des termes de recherche supplémentaires du rapport ajouté en dernier,
non traduits : les normes qu'il suit et d'autres noms. Le volet *Rapports*, `list_reports`
(`search`) et le site web trouvent un rapport par chaque mot de la recherche dans son titre
tel qu'il est affiché, dans son nom ou dans un mot-clé, sans tenir compte de la casse, des
espaces ni de la ponctuation (`Report::matches`) : ainsi `VDE 0100 600` trouve le rapport
de vérification par `DIN VDE 0100-600`.

Les rapports qui dépendent du projet viennent de `reg.report_source(|prj, _steps| …)` : une fonction qui les donne pour le projet demandé, listés après les rapports fixes par `Plugins::reports_of(&prj)` (et trouvés par `Plugins::report_of`) dans le volet *Rapports*, `list_reports`, `report --kind`, les pages de rapport, les blocs de rapports et le site web. Un nom qu'un rapport fixe porte déjà est omis. Le plugin intégré `project_reports` publie ainsi les définitions de rapport du projet (`forms.report_defs`, feuille de route 3.20) : `define_report` en enregistre une, `list_report_definitions` les liste et `delete_report` en supprime une ; une définition s'exécute sur le projet pour lequel elle est demandée, sa table suit donc chaque changement de la définition. Un plugin externe les offre avec `"report_source": true` dans sa réponse à `describe` : l'hôte demande alors `list_reports`.

Une définition de rapport peut se terminer par une étape de code (`ReportDef::code`) : `reg.report_step(name, title, |prj, an, table| …)` reçoit la table de la définition et donne la table affichée, pour ce que les formats ne peuvent pas exprimer (schémas, calculs). La source de rapports de `project_reports` reçoit les étapes de tous les plugins activés (`reg.report_source(|prj, steps| …)`), si bien que l'étape d'un plugin quelconque sert les définitions de chaque projet ; une définition qui nomme une étape qu'aucun plugin activé n'a, ou dont l'étape échoue, donne une table qui le dit (`Table::failed` : ses blocs de rapports gardent leurs pages), jamais la table sans l'étape. Une ligne avec plus de valeurs que de colonnes est refusée, une ligne plus courte est complétée. `list_report_steps` liste les étapes. Un plugin externe les déclare avec `report_steps` dans sa réponse à `describe` et répond à la requête `report_step`.

Une étape enregistrée avec `reg.report_step` lit tout, si bien que la définition qui la nomme est recalculée à chaque analyse. `reg.report_step_reads(name, title, &[Area::…], |rd, table| …)` déclare ce que l'étape lit : elle reçoit la table et un `Reader` de ces zones (`Layout`, `Parts`, `Pages`, `Rest`, `Netlist`, `Open`, `Connections`, `Index`, `Ends`, `Forms`, `Template`, `Info`, `Printing`, `Routing`, `Field`), et la table de la définition est conservée tant que les zones de la définition, celles de l'étape et la définition restent inchangées. Chaque enregistrement d'une étape est un autre pour les requêtes, si bien qu'un plugin rechargé ne sert jamais une table de son étape d'avant. `list_report_steps` donne les zones d'une telle étape dans `reads`. Un plugin externe les déclare avec `reads` d'une étape dans `report_steps` (`layout`, `parts`, `pages`, `rest`, comme pour les rapports) : la requête `report_step` porte alors le projet avec ces zones seulement ; sans `reads`, ou avec un nom que l'hôte ne connaît pas, l'étape lit tout.

Les tables des rapports sont des requêtes (`openecraft_core::report_queries`) : elles sont conservées tant que le projet et la langue restent inchangés. Un rapport ajouté avec `reg.report(…)` lit tout, sa table est donc recalculée à chaque analyse, comme avant. Un rapport peut déclarer ce qu'il lit : `reg.report(…).reads(&[Area::Pages, Area::Rest, Area::Netlist], stamp, |rd| …)` (ou `Report::reads` et `Report::areas` d'un rapport intégré) donne une fonction d'un `Reader`, dont `view(&[Area::Pages, Area::Rest])` livre le projet avec ces seules zones (le reste est vide) et dont `netlist()`, `open()`, `connections()`, `index()`, `ends()`, `routing()` (le cheminement 3D) et `field()` (le plan de terrain) livrent ce que l'analyse a dérivé ; sa table est alors conservée tant que ces zones, la langue et le `stamp` facultatif (un nombre pour ce que le rapport lit en plus, comme les modèles d'appareils de la simulation) ne changent pas. La lecture d'une zone non déclarée est signalée par `Analysis::reports_undeclared` ; les tests des rapports vérifient qu'il n'y en a aucune. Un rapport dont les fonctions sont refaites pour chaque projet (une source de rapports) fixe `Report::key`, un nombre pour ce qu'il calcule : les requêtes le reconnaissent alors à ce nombre au lieu des adresses de ses fonctions, et sa table est conservée d'une analyse à l'autre. Une définition de rapport sans étape de code déclare ainsi ce qu'elle lit : `Area::Pages`, `Area::Rest` et `Area::Info`, plus les zones de l'analyse que prend sa racine (`Area::Netlist` pour les réseaux et les voies d'automate, `Area::Open` pour les flexibles et les tubes, `Area::Index` pour les boucles CCP, `Area::Index` et `Area::Connections` pour les repères et les points de connexion, `Area::Connections` pour les liaisons, les bornes, les broches de connecteur et les âmes de câble, `Area::Routing` pour les cheminements et les faisceaux, `Area::Field` pour les câbles de terrain, `Area::Netlist` et `Area::Open` pour les borniers, aucune pour les éléments de bornier ; la liaison équipotentielle ne lit que le projet) ; sa clé est la définition elle-même, si bien que modifier une autre définition ou un cartouche conserve sa table. Son `stamp` est celui des paramètres de cet ordinateur (`settings::stamp`), qu'un format peut montrer. Une définition avec une étape de code qui déclare ce qu'elle lit y ajoute les zones de l'étape, et son enregistrement à la clé ; avec une autre, elle lit tout. Une table en échec (un plugin sans réponse à temps, une erreur) n'est pas conservée : l'analyse suivante redemande. Les rapports intégrés portés de `project_reports` s'exécutent à partir de définitions de rapport livrées avec le programme (`report_def::shipped` : la liste d'affectation API, la liste des tubes / tuyauteries, la vue d'ensemble des boucles CCP, les plans de raccordement des bornes, des broches, des appareils et des câbles, les listes de cheminement et de faisceaux, la vue d'ensemble des borniers et l'alignement des bornes), déclarent ce qu'ils lisent comme les définitions d'un projet et gardent leurs noms : une définition d'un projet portant l'un d'eux est refusée, sous un autre nom elle peut montrer les mêmes lignes. Les contrôles sont des requêtes de la même façon : `reg.check(…)` lit tout et s'exécute à chaque analyse ; `reg.check(…).check_reads(&[Area::Pages, Area::Rest, Area::Netlist], |rd| …)` (ou `Check::reading` d'un contrôle intégré) trouve les messages par le même `Reader`, et `Check::declared` compare à la place une partie du projet ; leurs messages sont conservés dans les `CheckQueries` de la `QueryDb` de la session tant que ce qu'ils lisent et la langue ne changent pas. `Area::Ends` (les extrémités de fils de l'analyse), `Area::Forms`, `Area::Template`, `Area::Info` (les informations du projet) et `Area::Printing` (les calques et les révisions avec lesquels une page est imprimée) servent aux rapports comme aux contrôles. La lecture d'une zone qu'un contrôle n'a pas déclarée est signalée par `CheckQueries::undeclared`. Une entrée du registre est l'unité de la requête ; aucune interface ne garde son propre cache à côté. Un rapport d'un plugin externe déclare ce qu'il lit avec `reads` dans son entrée de `describe` : une liste de `layout`, `parts`, `pages` et `rest`. La requête `report` porte alors le projet avec ces seules zones, et la table est conservée tant qu'elles ne changent pas ; sans `reads`, ou avec un nom que l'hôte ne connaît pas, le rapport lit tout. Un plugin externe n'a pas de `stamp`. Un contrôle d'un plugin externe déclare ce qu'il lit de la même façon, avec `reads` dans son entrée de `describe` : la requête `check` porte alors le projet avec ces seules zones, et ses messages sont conservés tant qu'elles ne changent pas.

Les textes donnés comme `&'static str` sont des entrées anglaises du catalogue (`tr_const!`,
voir AGENTS.md) et sont affichés traduits. Les messages d'un contrôle portent soit un texte
fini (`Issue::plain`) soit, comme les contrôles intégrés, une entrée du catalogue avec ses
arguments
(`openecraft_core::issue!(Severity::Warning, target, "Cable {} defined {} times", tag, n)`),
que `Issue::message()` rend dans la langue courante ; l'outil `check` donne le modèle
comme `key` à côté du message.

Un **schéma de codes lettres** dit comment s'écrivent les lettres des repères
d'appareil : le code de chaque classe d'objets de
`openecraft_core::letter_codes::CLASSES` (`relay`, `contactor`, `fuse`, `motor`,
`cable`, …), d'autres codes acceptés après `|` :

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

Un projet qui choisit le schéma (*Gestion des identificateurs de structure › Codes
lettres*, `letter_schemes`) l'enregistre avec ses codes, de sorte qu'il reste
lisible sans le plugin : les nouveaux appareils reçoivent le premier code de leur
classe, la vérification *Codes lettres des repères d'appareil* signale les repères dont
les lettres ne correspondent à aucun des codes (un niveau plus grossier ou plus fin
compte, `Q` et `QAA` conviennent à `QA`), et la conversion les renomme. Une classe sans
code garde les lettres du symbole (seulement la première avec `one_letter`). Les
schémas intégrés (IEC 81346-2:2009 à une ou deux lettres, IEC 81346-2:2019, DIN
40719-2) sont des entrées du plugin `structure` ; `letter_schemes` avec `codes`
liste les classes.

Un schéma peut apporter ses propres classes (`classes`, clé → titre) avec leurs codes :
les appareils les reçoivent comme les classes intégrées, par la classe qui leur est
attribuée (propriété `device.letter_class`), par un symbole utilisateur ou par le groupe
de produits de leur article ; la vérification signale un appareil d'une classe que le
projet ne connaît pas.

Une **vue** est un navigateur ou une liste d'objets sous forme de définition : les objets
d'un type (`root`, les appareils pour l'instant) que `filter` garde, groupés niveau par
niveau, avec un texte par colonne. Elle n'est faite que de données ; l'hôte l'évalue :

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

Un niveau groupe selon la structure (`LevelKey::Structure`, en JSON
`{"by": "structure"}`), selon le type (`{"by": "type"}`) ou selon la valeur d'un format
(`{"by": {"format": "…"}}`) ; sans niveaux, la vue est une liste. `leaf` est le titre d'un
objet sous forme de format, `sorts` donnent l'ordre, et chacune des `inputs` est un texte
qui garde les objets dont l'un de ses formats (`of`) le contient. Le plugin intégré
`project_views` apporte `devices_by_structure` et `devices_by_type`, pour les pages
`pages` et `pages_by_structure` (niveaux `section`, `page_tree` et `panel_layout`), ainsi que `connections` et `cables`. La
racine `wire_unit` liste les unités de numérotation des liaisons, issues de l'analyse ; une unité est
l'objet `wire:<id>` de son premier fil et ses formats lisent `wire.number`, `wire.points` et
`wire.name`. Les vues `messages` (racine `issue` : les messages de la vérification par la catégorie de
leur contrôle, chacun l'objet `issue:<key>` de son constat ; noms `issue.severity`, `issue.check`,
`issue.message`, `issue.code`, `issue.page`, `issue.object`, `issue.category`, `issue.accepted`) et `comments`
(racine `comment` : les commentaires de la revue, `comment:<id>` ; noms `comment.number`, `comment.status`,
`comment.page`, `comment.author`, `comment.date`, `comment.text`, `comment.done`) sont ce que montrent le volet
Messages et la liste du volet Révision. Un projet garde ses
propres vues (`forms.view_defs`), que `define_view` enregistre et que `delete_view`
supprime. `Plugins::views_of(&prj)` liste les vues des plugins, puis celles du projet
(`Plugins::view_of` en trouve une par son nom) ; un nom déjà listé est omis. `list_views`
les liste et `run_view` affiche un groupe d'une vue : les groupes qu'il contient, chacun
avec son `path` et son nombre d'objets, et les objets directement dedans (à partir de
`offset`, au plus `limit`). Un `path` donné comme `group` affiche ce groupe. Un plugin
externe les déclare avec `views` dans sa réponse à `describe`.

Un **modèle d'appareil** dit à la simulation ce qu'est un symbole placé dans le circuit :
les chemins entre ses points de connexion (contacts, charges, sources) et ce qui actionne
son appareil. C'est une fonction du symbole placé vers sa `Shape`, `None` pour un symbole
qu'il ne connaît pas :

```rust
use openecraft_api::DeviceModel;
use openecraft_core::parts::FnKind;
use openecraft_core::simulation::{Drive, Path, Shape};

reg.device_model(DeviceModel::new("beacons", "Beacons of company X", |_, symbol, _| {
    let lamp = Shape::new(FnKind::Signal, vec![Path::Load { a: 0, b: 1 }], Drive::None);
    (symbol.sym == "x_beacon").then(|| Shape { power: Some(12.0), voltage: Some(24.0), ..lamp })
}));
```

La simulation interroge d'abord le modèle enregistré en dernier, de sorte qu'un plugin
peut remplacer ce qu'un modèle intégré fait d'un symbole (plugin `simulation` :
`contacts`, `switches`, `protective_devices`, `loads`, `sources`, `passing_devices`).
`power` (W) et `voltage` (V) valent là où le projet n'a pas de données de l'appareil. La
commande `simulate`, la vérification *Scénarios de simulation*, les rapports de la
simulation et l'outil `simulation_step` construisent le circuit avec les modèles de tous
les plugins activés.

## Plugins externes

Un plugin externe est un programme dans n'importe quel langage, dans un dossier à lui :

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

`plugin.json` peut aussi indiquer `"graphics": false` : aucune entrée du plugin ne lit les dessins des pages, sauf si elle indique le contraire (`graphics` de `describe`, plus bas).

Les dossiers contenant des dossiers de plugins sont donnés dans la variable d'environnement
`OPENECRAFT_PLUGINS` (séparés comme `PATH`) pour l'éditeur et la ligne de commande, ou avec
`openecraft-cli --plugins <folder>`. Les plugins externes ont besoin de processus et ne sont
pas disponibles dans le navigateur.

### Protocole

Pour chaque requête, OpenECraft démarre le programme (`run`, dans le dossier du plugin),
écrit un objet JSON sur son stdin et lit un objet JSON sur son stdout, tous deux en UTF-8
(Python est démarré avec `PYTHONUTF8=1` et `PYTHONIOENCODING=utf-8` ; là où `python3` n'est
pas installé, comme sous Windows, `python` est démarré à la place). Chaque requête
a `"api": 2`, une `method` et `lang`, le code de la langue dans laquelle l'hôte écrit ses textes (`en`, `de`, `fr`, …), pour les textes qu'un plugin écrit dans la langue de l'utilisateur. Une réponse `{"error": "message"}` (ou un code de sortie non
nul, avec le message sur stderr) est une erreur. Une réponse d'erreur peut nommer le type de l'erreur par un `code` facultatif, l'un des codes de la [ligne de commande](command-line.md#codes-derreur-et-fichier-journal) (`{"error": "No pump P9", "code": "not_found"}`) ; l'hôte le transmet à la ligne de commande, au serveur MCP et à l'éditeur, et un code inconnu ou absent vaut `failed`. Un plugin Rust le nomme avec `openecraft_api::coded(ErrorKind::NotFound, message)`, une interface le lit avec `openecraft_api::kind_of` ; `API_VERSION` ne change pas. `project` est le projet tel qu'il est dans
un fichier `.oec`. Un programme qui n'a pas répondu après 5 minutes est arrêté et la requête
échoue. Les plugins s'exécutent avec les droits de l'utilisateur : ne chargez que des
dossiers de plugins auxquels vous faites confiance.

Les requêtes comprennent aussi `project_features`, un tableau annonçant ce que le modèle de
l'hôte en cours d'exécution prend en charge (`PROJECT_FEATURES` dans `openecraft-api`) ;
chaque entrée y est décrite avec les données qu'elle concerne, par exemple
`directional_pin_contacts`, `explicit_wire_junctions`,
`directed_junction_paths`, `fluid_port_roles`, `wire_hide_labels` et
`scoped_connections` ; avec `simulation_scenarios`, le projet conserve les scénarios de la
simulation (`simulation.scenarios`). Les importateurs peuvent exiger des fonctionnalités avant de renvoyer
un projet modifié ; utiliser une CLI séparée et plus récente ne donne pas ces
fonctionnalités à un éditeur plus ancien.

| Requête | Réponse |
| --- | --- |
| `{"method": "describe"}` | `{"commands": [{"name", "help", "params": [{"name", "kind", "required", "help"}], "effect", "needs_project", "graphics", "right"}], "checks": [{"name", "title", "explanation", "scope", "pages", "reads": ["…"], "graphics", "trade"}], "reports": [{"name", "title", "keywords": ["…"], "reads": ["…"], "graphics"}], "exporters": [{"name", "title", "extension", "params", "accepts", "graphics"}], "importers": [{"name", "title", "extensions": ["…"], "params", "notes"}], "mergers": [{"name", "title", "extensions": ["…"], "params"}], "letter_schemes": [{"name", "title", "description", "codes": {"<class>": "QA\|FC"}, "classes": {"<class>": "<title>"}, "one_letter"}], "views": [{"name", "title", "root": "device", "filter", "levels": [{"by"}], "leaf", "sorts": [{"format", "descending"}], "columns": [{"header", "format", "width"}], "inputs": [{"name", "label", "of": ["…"]}]}], "prompts": [{"name", "title", "help", "params", "graphics"}], "device_models": [{"name", "title", "symbols": ["…"], "kind", "drive", "latching", "paths": [{"type", "a", "b"}], "power", "voltage"}], "ribbon": [{"command", "title", "group"}], "panes": [{"name", "title", "help"}], "symbols": [<user symbol>], "events": ["changed", {"event": "changed", "areas": ["…"], "kinds": ["…"], "objects": ["…"], "interval"}], "report_source", "report_steps": [{"name", "title", "reads": ["…"]}], "translators": [{"name", "title", "help"}], "plc_gateways": [{"name", "title", "run": ["…"], "params"}]}` (`report_source` : le plugin répond à `list_reports` ; `report_steps` : étapes de code de définitions de rapport, auxquelles répond `report_step` ; un hôte qui ne les connaît pas les ignore) (toutes les listes sont facultatives, les `params` des exportateurs et les `keywords` des rapports et le `scope` des contrôles aussi : `"local"` lorsque les constats ne dépendent que des objets demandés et de leurs voisins, `"global"` (par défaut) lorsqu'ils dépendent de tout le projet, comme les noms en double ; un hôte qui ne connaît pas `scope` l'ignore ; `explanation` d'un contrôle dit ce que signifient ses messages et comment les corriger, affiché avec chaque message dans le volet Messages et donné par les outils `check` et `list_checks` ; `notes` d'un importateur vaut `true` lorsque le plugin répond à `import_notes` ; les schémas de codes lettres et les vues ne sont que des données, aucune requête ne suit; `graphics` d'une commande, d'une vérification, d'un rapport, d'un exportateur ou d'un prompt vaut `false` pour un élément qui ne lit aucun dessin, voir plus bas; une vue que l'hôte ne peut pas évaluer, par exemple avec un format incorrect, fait refuser le plugin) |
| `{"method": "command", "name", "params": {…}, "project": {…}}` | `{"result": <any JSON>, "project": {…}}` – `project` seulement si la commande l'a modifié |
| `{"method": "check", "name", "project"}` | `{"issues": [{"severity": "error" \| "warning" \| "info", "message", "page": <page index>, "item": <item id>, "objects": [<id>, …], "discriminator", "fix": {"title", "command", "args"}}]}` – `page` / `item` / `objects` / `discriminator` / `fix` facultatifs ; `page` seul désigne la page, une page que le projet n'a pas ne désigne rien. `objects` nomme d'autres objets du message et `discriminator` distingue les messages sur les mêmes objets : tous deux forment sa clé, par laquelle un message accepté est retrouvé (sans `discriminator`, le texte les distingue). `fix` propose une correction rapide : la commande `command` des plugins avec ses `args`, proposée sous le nom `title` dans le volet Messages et donnée par l'outil `check`. Un contrôle qui déclare `"pages": true` dans `describe` est local et est interrogé avec `"pages": [<page index>, …]` par une exécution sur certaines pages, en une requête : il répond avec les messages de ces pages (l'hôte ne garde que ceux-là) |
| `{"method": "report", "name", "project"}` | `{"headers": ["…"], "rows": [["…"]], "targets": [{"page": <page index>, "item": <item id>}]}` – `targets` facultatif, un par ligne (`null` : aucun) : où mène la ligne, un lien sur la page de rapport et dans le PDF ; `item` facultatif, une page que le projet n'a pas ne mène nulle part |
| `{"method": "list_reports", "project"}` | `{"reports": [{"name", "title", "keywords": ["…"], "reads": ["…"]}]}` – demandé seulement à un plugin avec `"report_source": true` : les rapports qu'il offre pour ce projet, chacun exécuté avec `report` comme un rapport fixe ; un nom qu'un rapport fixe porte déjà, ou qui n'est pas en snake_case, est omis, et une erreur n'en liste aucun |
| `{"method": "report_step", "name", "headers": ["…"], "rows": [["…"]], "targets": [{"page", "item"}], "widths": [1.0], "sum_rows": 1, "not_summed": [<column>], "tag_columns": [<column>], "device_link_columns": [<column>], "project"}` | `{"headers": ["…"], "rows": [["…"]], "targets": [{"page", "item"}], "widths", "sum_rows", "not_summed", "tag_columns", "device_link_columns"}` – demandé seulement à un plugin avec `report_steps` : la table d'une définition de rapport qui nomme l'étape, en-têtes traduits, `targets` un par ligne (`null` : aucun) ; la réponse est la table affichée, lue comme la réponse à `report` ; `widths` (largeurs relatives des colonnes), `sum_rows` (combien des dernières lignes sont des totaux et non des données), `not_summed` (colonnes dont la valeur n'y est pas une somme), `tag_columns` (colonnes de repères d'appareil) et `device_link_columns` (colonnes dont les repères mènent à leurs appareils) sont facultatifs : absents, ceux de la requête restent valables si les en-têtes sont les mêmes |
| `{"method": "pane", "name", "project"}` | comme `report` : le tableau que le panneau affiche |
| `{"method": "event", "event": "changed", "revision", "pages", "enclosures", "areas", "everything", "steps": [{"seq", "kind", "origin", "command"}], "objects": {"<change>": {"<object>": [<id>, …]}}}` | toute réponse ; une `error` est affichée, la modification reste |
| `{"method": "events", "event": "changed", "since", "events": [{"revision", "pages", "enclosures", "areas", "everything", "steps", "objects"}]}` | réponse quelconque ; une `error` vient avec l'événement suivant, et les événements sont renvoyés avec la requête suivante |
| `{"method": "export", "name", "params": {…}, "project"}` | `{"content": "file content", "changed": [{"from", "to"}]}` (texte ; `changed` facultatif : les noms que le plugin a modifiés parce que la cible ne les accepte pas, comme le déclare `accepts` de `describe` (`{"extra": "_", "replacement": "_", "unicode", "max_len", "no_leading_digit", "collapse"}`) ; les interfaces les affichent ; `params` contient ce que l'interface a transmis : par convention `page`, le nom d'une page, et `file`, le nom du fichier ; `charset`, les caractères d'un profil d'exportation, à un exportateur avec `accepts`) |
| `{"method": "import", "name", "params": {…}, "data": "<base64>"}` | `{"project": {…}, "left_out": ["…"]}` – `data` est le contenu du fichier, encodé en base64 ; `left_out` (facultatif) dit en phrases ce que le fichier contient et que le projet ne contient pas |
| `{"method": "import_notes", "name", "data": "<base64>"}` | `{"notes": ["…"]}` – demandé seulement à un importateur décrit avec `"notes": true` : ce qu'il faut savoir du fichier avant de l'importer, en phrases ; une phrase peut être suivie de lignes de détails (après `\n`), que l'éditeur liste en dessous |
| `{"method": "merge", "name", "params": {…}, "data": "<base64>"}` | `{"system": "…", "records": [{"kind": "device", "foreign": "…", "key": "…", "fields": {"description": "…", "part": "…"}, "source": {"<column>": "…"}}], "left_out": ["…"]}` – demandé seulement à un merger listé sous `mergers` ; `source` (facultatif) : les colonnes de l'enregistrement telles que le fichier les nomme, lues par un schéma d'importation ; `left_out` (facultatif) comme pour `import` |
| `{"method": "prompt", "name", "params": {…}, "project"}` | `{"text": "la requête pour le modèle"}` – demandé seulement pour une invite de `describe` |
| `{"method": "translate", "name", "lines": ["…"], "source", "target"}` | `{"translations": ["…", null]}` – demandé seulement pour un traducteur de `describe` : une traduction par ligne, dans l'ordre de `lines` (`null` : aucune) ; la requête contient les lignes et les codes de langue, jamais le projet |

Un bouton du ruban de `ribbon` est une donnée : la `command` du plugin qu'il lance (une
commande que le plugin décrit, sinon le plugin n'est pas chargé), son `title` (par défaut : le
nom de la commande) et son `group` (par défaut : le nom du plugin). L'éditeur montre les
boutons dans l'onglet Plugins du ruban ; `plugins` les liste. Aucune requête ne suit.

Un panneau de `panes` est un tableau du projet ouvert : son `name`, son `title` (par défaut :
le nom) et son `help` (ce qu'il montre). L'éditeur le montre dans Affichage › Panneaux ›
Panneaux de plugin et le redemande après chaque modification du projet (`pane`, répondu comme
`report`) ; `plugin_pane` le lit en ligne de commande et dans MCP. Un plugin intégré en ajoute
un avec `reg.pane(name, title, help, |prj| …)`.

Un symbole de `symbols` est un symbole utilisateur tel qu'un fichier de projet le stocke
(`UserSymbol` : `key`, `name`, `library`, `letter`, `prims`, …) ; sa clé commence par `user:`
et aucun autre plugin ne l'a. Une commande qui le nomme comme `symbol` (`place_symbol`) met la
définition dans la bibliothèque du projet dans la même étape, et Ajouter les symboles des
plugins dans l'onglet Plugins les ajoute tous, de sorte que le projet les dessine sans le
plugin. Le projet garde sa définition : ni une version ultérieure du plugin ni un symbole du
plugin sous une clé que le projet a ne la remplace ; choisissez donc des clés propres
(`user:<plugin>_…`). `plugins` liste leurs clés. Un plugin intégré en ajoute un avec `reg.symbol(…)`.

Un événement de `events` signale au plugin que le projet a changé : `changed` est le seul pour
l'instant (un autre nom empêche de charger le plugin). Il arrive une fois la modification
validée, un pour une étape, un lot ou une annulation, depuis l'éditeur, la ligne de commande et
MCP de la même façon, et un projet ouvert n'est pas une modification. Il nomme ce qui a changé,
jamais les valeurs : les identifiants cachés des `pages` et des `enclosures`, les autres `areas`
(`pages`, `layout` ou un champ du projet), ou `everything`. Il ne porte pas de projet, pour qu'un
événement coûte peu ; le plugin lit le projet avec sa commande suivante. Une erreur que le
plugin répond est affichée et la modification reste. L'éditeur n'attend pas le plugin : ce qui
change pendant qu'il travaille forme un seul événement ensuite. La ligne de commande et MCP
attendent. Un programme qui n'a pas répondu à un événement après 30 secondes est arrêté. Un plugin intégré ajoute un gestionnaire
avec `reg.on_change(name, |prj, event| …)`, qui lit le projet et ne peut pas le modifier.

Une entrée de `events` peut aussi être un objet, `{"event": "changed", "areas": ["layout"]}` :
le plugin n'est alors informé que de ces zones, `pages` (les identifiants des pages et la liste
des pages), `layout` (les identifiants des armoires et l'implantation) ou le nom d'un champ
(`devices`, `parts`, `structures` …), et ne reçoit aucun événement pour une modification sans
elles ; un événement `everything` arrive à chaque plugin. `steps` liste les étapes du journal
qui ont fait la modification, la plus ancienne d'abord : `kind` (`do`, `undo` ou `redo`),
`origin` (`editor`, `cli`, `mcp`, `plugin` ou `import`) et `command` (vide pour une
modification dans l'éditeur). Un plugin intégré s'abonne avec
`reg.on_change_of(name, Subscription::areas(&["layout"]), |prj, event| …)`. Un hôte plus ancien ne connaît pas la
forme objet et refuse tout le `describe` : un plugin qui l'utilise déclare `"api": 2` dans
`plugin.json`, afin qu'un hôte antérieur à l'API 2 indique qu'il faut un OpenECraft plus récent.
Un hôte plus ancien n'envoie pas de `steps` ; `API_VERSION` reste le même.

`objects` contient les identifiants des objets par type de modification, `created`, `changed`,
`moved` (un symbole placé ailleurs sur sa page, ou un objet déplacé vers une autre page) ou
`deleted`, et par type d'objet : `page`, `symbol`, `wire`, `text`, `shape`, `dimension`, `image`,
`ref_drawing`, `conn_def`, `cable_def`, `junction`, `structure_box`, `macro_box`, `region` ou
`device`. Un lot de 1 000 déplacements est un seul événement avec 1 000 identifiants. Lorsque
les étapes ont modifié des objets qu'elles ne nomment pas (la fusion d'un projet partagé, un
niveau de la structure renommé), l'événement indique `everything`. `kinds` et `objects` d'une
entrée de `events` abonnent à ces types de modification et d'objet (chacun vide pour tous) :
le plugin n'est informé que de leurs identifiants, et des `areas` qu'il nomme à côté ; un nom
mal écrit fait refuser le plugin. Sans `kinds` ni `objects`, l'événement garde tous ses
`objects`. Un plugin intégré s'abonne avec
`reg.on_change_of(name, Subscription::objects(&["moved"], &["symbol"]), |prj, event| …)`. Les objets
d'une page créée ou supprimée sont listés avec elle.

Une entrée de `events` avec `"interval": 2` (secondes, de 1 à 3 600) regroupe les événements : le
plugin reçoit au plus une requête `events` dans ce délai, avec les événements dans l'ordre. Dix
modifications rapides font une requête avec dix événements. Chaque étape a `seq`, son numéro dans
le journal ; `since` est la dernière étape que le plugin a reçue avant. Une requête qui échoue est
renvoyée avec les événements suivants et le même `since`, si bien qu'aucun n'est perdu ; son
erreur est affichée avec l'événement suivant. Plus de 200 événements en attente (les étapes que
le journal garde) deviennent un seul de `everything`. Quand le plugin est déchargé ou que le
programme se termine, ce qu'il a regroupé est envoyé aussitôt. Un hôte antérieur ignore
`interval` et envoie des requêtes `event`.

Types de paramètres : `str`, `int`, `num`, `bool`, `ids` (liste d'identifiants d'éléments),
`points` (liste de `[x, y]` en mm), `object` (objet JSON), `list` (tableau JSON ; un hôte
antérieur ne le connaît pas). `required` vaut `true` par défaut. Un paramètre
peut aussi déclarer `values` (l'ensemble fixe qu'un texte peut prendre),
`minimum` et `maximum` (d'un nombre) et un `default` ; l'hôte les vérifie et
les montre dans le JSON Schema de l'outil (`enum`, `minimum`, `maximum`,
`default`).

Un modèle d'appareil de `device_models` est fait de données : les `symbols` (clés) qu'il
représente, le `kind` de la fonction comme dans les articles (`Coil`, `Signal`, `No`, …),
le `drive` (`none`, `hand`, `sensor`, `overload`, `protection` ou `coil` : ses charges
sont la bobine qui actionne l'appareil), `latching` pour un appareil actionné à la main
qui reste où il a été mis, et les `paths` entre points de connexion, chacun donné par son
indice ou sa désignation : `{"type": "pole", "a": "13", "b": "14", "closes": true}` (un
contact, fermé tant que l'appareil est activé, avec `"closes": false` tant qu'il est
désactivé), `{"type": "link", "a", "b"}` (toujours conducteur),
`{"type": "load", "a", "b"}`, `{"type": "source", "plus", "minus"}` et
`{"type": "diode", "anode", "cathode"}` (conducteur de l'anode vers la cathode
seulement). `power` (W) et `voltage` (V) valent là où le projet n'a pas de données de
l'appareil. Un symbole dont le
modèle ne trouve pas les points de connexion est laissé aux autres modèles ; aucune
requête ne suit.

Une commande qui répond par une erreur laisse le projet inchangé, dans l'éditeur et le
serveur MCP aussi.

Les identifiants de structure sont sous forme de texte dans `project.structures` (`entries` par aspect, comme dans un fichier modèle de structure), sans les identifiants cachés de leurs niveaux. L'hôte reporte les identifiants sur le projet que renvoie une commande, par aspect et identifiant ; un projet renvoyé avec des lignes `segments` fonctionne aussi. Une entrée peut avoir une `sort_key`, la place manuelle de l'identifiant parmi ceux de son niveau (`move_structure`) : facultative, en caractères base 62 (`0-9A-Za-z`) ne finissant pas par `0`, comparée dans le simple ordre des octets (`"10"` vient avant `"2"`) ; les identifiants avec une clé viennent avant ceux sans clé, qui suivent par texte, et un niveau dont une clé enfreint ces règles reçoit de nouvelles clés à son prochain déplacement. Un plugin qui omet les clés garde l'ordre qu'avait l'hôte. `API_VERSION` reste inchangé.

Le numéro d'une connexion est sur ses points de définition de liaison, `conn_defs[].number` (et `fixed`), la source. Pour les plugins écrits avant, l'hôte le met aussi sur chaque fil de la connexion dans le projet qu'il envoie, `wires[].number` (et `number_fixed: true` là où il est fixé à la main) : un miroir, non enregistré avec le projet. Un numéro de fil qu'une commande renvoie tel qu'elle l'a reçu ne change rien ; un numéro modifié devient celui de sa connexion, quel que soit le fil qui le porte (de plusieurs fils modifiés d'une connexion, le dernier) ; un numéro vide n'en retire aucun. `API_VERSION` reste inchangé.

L'ordre des bornes d'un bornier et des broches d'un connecteur est sur leurs symboles, `pages[].symbols[].sort_key` (feuille de route 2.21) : une clé comme celles de `structures` ; un symbole sans clé se range par sa désignation parmi ceux qui en ont une. `strips[].order` et `plugs[].order` n'existent plus ; un projet par lequel répond un plugin écrit pour l'API 1 les voit changés en clés. `API_VERSION` vaut 2 à partir de ce changement. L'étage d'une borne d'un bloc à plusieurs étages est `pages[].symbols[].level` (2 à 9 ; absent : 1), et `block` l'identifiant caché de la borne sur le bloc de laquelle elle se trouve (absent : aucun) ; `strips[].levels` n'existe plus non plus et est changé de la même façon en étages et en blocs.

Les ponts d'un bornier sont des liaisons entre ses bornes, `strips[].links` (feuille de route 2.21) : chacune a les extrémités `a` et `b` (`symbol`, l'id du symbole de la borne, et `point`, l'id de son point de connexion, omis pour la borne entière) et `kind` (`PlugIn`, `Saddle`, `Wire` ou `Busbar`, omis pour `PlugIn`). Les bornes reliées par des liaisons forment un pont ; le numéro que montre `get_strip` est compté 1 … n dans l'ordre du bornier et n'est pas enregistré. `strips[].jumpers` et `strips[].jumper_kinds` (ponts par numéro) sont lus dans les projets plus anciens et dans la réponse d'un plugin et changés en liaisons. `API_VERSION` reste 2.

Une révision garde le projet entier de sa diffusion dans `revisions[].project` (sans révisions ni revue), et un état du projet gardé à la main est une révision dont le `state` est `checkpoint`, qui ne verrouille aucune page et ne prend aucun indice de révision (#1178). `baselines` n'existe plus : un projet par lequel un plugin répond avec `baselines` les voit convertis en révisions. `API_VERSION` reste 2.

Les schémas de numérotation de l'indice de révision sont `revision_marking.index_schemes` (feuille de route F19.4), des éléments de bibliothèque de la sorte `revision_index_scheme` : chacun a un `name` et des `elements`, un séparateur (`{"kind": "separator", "text": "Rev. "}`) ou l'unique compteur (`{"kind": "counter", "characters": "AKS", "width": 2, "filler": "0"}`, numérique sans `characters`). `revision_marking.index_scheme` est l'ID de bibliothèque du schéma qu'utilise le projet ; vide, l'indice compte comme avant (A, B, ... Z, AA). `API_VERSION` reste 2.

Les valeurs des propriétés sont en SI (#1211) : les nombres intégrés avec une unité (`device.rated_power` en kW, les longueurs en mm, les durées en ms, les températures en °C …) sont des grandeurs, gardées dans `property_rows` dans l'unité SI de leur groupe et non plus dans les `values` de leur objet. `get_properties` donne `value` en SI (`"5500"` pour 5,5 kW) et `unit`, cette unité SI (`"W"` ; `null` pour une propriété qui n'est pas une grandeur) ; `display` reste dans l'unité de la propriété (`"5.5 kW"`). `set_properties`, `set_project_defaults` et les `values` d'une région prennent un nombre en SI ou un nombre avec une unité (`"5.5 kW"`). Toute autre valeur intégrée enregistrée est aussi une ligne de `property_rows` (#1211, étape a2) et n'est plus une entrée de `values` : les nombres et les valeurs oui / non typés, les autres valeurs et un texte qui ne se lit pas comme son type (`"007"`) comme texte. Seules les valeurs que le modèle lit sans le projet restent dans `values` (`page.explicit_wire_junctions`, `page.use_drawn_wire_targets`, `page.cable_per_connection`, `function.cable`, `function.connection_scope`, `function.unused_pins`, `function.plc_*`). `API_VERSION` reste 2.

Chaque page de `project` a un type `kind` : `"Schematic"`, `"Cover"`, `"Overview"`,
`"Graphic"` ou `"Document"`, et pour une page qui montre quelque chose du projet, ce
qu'elle montre : `{"Report": "terminal_diagram"}` (un rapport par son nom dans
`list_reports`, aussi celui d'un plugin), `{"Mounting": 12}` et `{"Drilling": 12}`
(l'identifiant de l'enveloppe). Un projet qu'OpenECraft ne peut pas lire est refusé avec
l'endroit de l'erreur (`pages[2].kind.Report: invalid type: unit variant, expected newtype variant`).

Une page de rapport d'un rapport de plugin est calculée chaque fois qu'elle est dessinée :
dans l'éditeur et dans chaque export (PDF, SVG, DXF, DWG, le PDF d'une archive) d'un hôte
qui a chargé le plugin. Là où le plugin n'est pas chargé, la page montre sa table figée
(`report.frozen` de la page) si elle en a une, sinon une note indiquant que le rapport
n'est pas disponible. Une table figée garde dans `links` où mènent ses lignes : par ligne
`[<page id>, <item id>]` (élément 0 : la page) ou `null`.

Une commande qui construit une série de pages remplit la page de départ d'un nouveau
projet (sa seule page, une page de schéma sans contenu ;
`openecraft_core::ops::blank_page` en Rust) et garde son nom, au lieu d'ajouter une
page à côté. Les pages qu'elle ajoute prennent des noms que le projet n'a pas encore :
la vérification signale un nom de page utilisé deux fois.

`effect` d'une commande dit ce qu'elle fait : `read` (elle ne fait que lire : le projet
reste tel quel), `add` (elle ne fait qu'ajouter au projet) ou `change` (elle peut modifier,
remplacer ou supprimer ce qui existe ; la valeur par défaut). Le serveur MCP le transmet
comme annotations de l'outil (`readOnlyHint`, `destructiveHint`), d'après lesquelles un
client décide de demander ou non à son utilisateur avant un appel ; un plugin en Rust le
dit avec `.effect(Effect::Read)` après `reg.command(…)` ; `.scope(Scope::Local)` après
`reg.check(…)` dit qu'un contrôle ne lit que ce qui est près de lui, et
`Check::declared(name, title, read, run)` crée un contrôle qui ne se relance que si sa
partie du projet (ce que renvoie `read`) change ; `.check_reads(areas, run)` après `reg.check(…)`
en crée un qui ne se relance que si ces zones changent. Le titre d'un outil est son nom
en mots (`set_spares` : *Set spares*).

`needs_project` d'une commande vaut `false` pour une commande qui ne lit aucun projet, seulement
ses propres données (la bibliothèque livrée, comme `library_items`) : l'éditeur (sans projet ouvert),
la ligne de commande et le serveur MCP l'exécutent avant qu'un projet soit ouvert, sur un projet vide
ensuite abandonné ; la valeur par défaut est `true`. Seule une commande à l'effet `read` peut le
dire : un plugin qui le déclare pour une autre commande est refusé au chargement, afin qu'aucune
modification ne se perde sans un mot. Un plugin en Rust le dit avec `.without_project()` après `reg.command(…)` et `.effect(Effect::Read)`.

`right` d'une commande nomme le droit par fonction dont elle a besoin en plus du droit de modifier ce qu'elle modifie
(feuille de route 4.11) : `edit_library`, `edit_parts`, `generate`, `release` ou `export` ; un plugin en Rust le dit
avec `.right("edit_library")` après `reg.command(…)`. Chaque commande s'exécute avec les droits de l'utilisateur sur le
projet ouvert (`Plugins::set_rights`, un projet partagé : donnés par le serveur de projets) : un droit manquant, ou une
étape qui modifie une page sans `edit_pages` ou les données du projet sans `edit_project`, est refusé avec le type
d'erreur `refused` et le projet reste tel qu'il était, dans l'éditeur, en ligne de commande et dans MCP de la même
façon. Lire ne demande aucun droit par fonction, sauf `export`. Les annotations de revue et les résultats
d'inspection demandent `review` ou un droit de modification, et commencer, diffuser ou supprimer une révision
(aussi avec `start_revision`) demande `release`.

`graphics` d'une commande, d'une vérification, d'un rapport, d'un export ou d'un prompt de `describe` vaut `false`
pour un élément qui ne lit aucun dessin (`document`, `shapes`, `dimensions`, `images` et `ref_drawings` d'une page) :
ses requêtes reçoivent alors `project` sous la forme d'ingénierie, chaque page sans ces cinq champs, y compris les
pages de `revisions` et de leur `project` et celles mises de côté par `model_options`, si bien qu'un dossier de projet, qui
ne lit le dessin d'une page que lorsqu'il en a besoin, n'en lit aucun pour lui. `"graphics": false` dans
`plugin.json` est la valeur par défaut de chaque entrée du plugin, aussi de ses volets, étapes de rapport et source de
rapports, qui n'ont pas de `graphics` propre ; sans l'un ni l'autre, une entrée reçoit le projet
entier, comme avant. Une page du projet par lequel une commande répond garde le dessin de la page envoyée avec son
`id` (mise de côté ou non) ; une page renvoyée sous un nouvel `id` est une nouvelle page et n'en garde aucun, tandis
que la page de l'ancien `id` est supprimée avec son dessin. Une révision renvoyée tient lieu de celle
envoyée avec son `name` (dans leur ordre là où les noms se répètent), sinon, si elle a été renommée, de la suivante
envoyée qu'aucun nom n'a prise ; ses pages et celles de son `project` ne gardent que les dessins des pages de celle-ci. Les pages d'une révision
que la commande ajoute gardent ceux du projet. Avec `"graphics": false`, la commande renvoie ses
pages sans dessins, et un dessin renvoyé pour une page envoyée sans dessin est une erreur, car il remplacerait un
dessin que le plugin n'a jamais vu : chaque page est envoyée sans dessin, donc une telle commande ne peut ajouter ni
forme, ni cote, ni image à une page existante, même à une page sans rien de dessiné, seulement à une page qu'elle
ajoute ; une commande qui dessine sur des pages existantes indique `"graphics": true` ou omet le champ. Sinon une page
garde le dessin envoyé là où son dessin est celui-ci, comparé par le hash de son fichier graphique, et un dessin
renvoyé pour une page remplace celui envoyé. Une commande qui modifie un champ d'une page d'un dossier de projet écrit
un fichier de page. `API_VERSION` reste le même.

Chaque commande intégrée d'effet `change` prend le paramètre `start_revision` (`openecraft_api::START_REVISION`, dans la
description de la commande) : lorsque la modification changerait des pages libérées, l'hôte démarre la révision suivante
pour ces pages exactement et relance la commande, dans la même étape d'annulation ; sans lui la commande échoue avec une
erreur qui nomme les pages et le paramètre. Une commande refuse des pages libérées avec `openecraft_core::model::released::Refusal`
(`refuse()` donne le texte de l'erreur) ; un plugin en Rust ou externe n'a le paramètre que s'il le déclare lui-même.

Les exécutions de contrôle sur une portée (une page, la sélection, un nœud de structure, un appareil, seulement
les messages acceptés ; outil `check`) n'exécutent un contrôle local doté d'une entrée pour certaines pages que sur les
pages de la portée, en un appel : `Check::on_pages(run)` ou `.check_pages(|prj, analysis, pages| …)` après `reg.check(…)`
donnent cette entrée, `Plugins::check_run(prj, analysis, &CheckRun { … }, previous)` vérifie une portée.
Tout autre contrôle s'exécute en entier, et seuls ses messages sur les pages ou objets de la portée sont
gardés : un message est dans la portée par sa page ou par chacun de ses objets (son élément et `objects`) ;
un message sans page ni objets n'appartient à aucune portée sauf au projet entier.

Un contrôle nomme son corps de métier avec `Check::of_trade("fluid")` ou `.check_trade("fluid")` après `reg.check(…)`,
un plugin externe avec `"trade"` dans `describe` (`electrical`, `fluid`, `process`, `installation`, `mechanical` ; vide,
par défaut : tous les corps de métier). Un schéma de contrôle qui ne garde que certains corps de métier
(`set_check_scheme_trades`) n'exécute pas les contrôles des autres ; un contrôle sans corps de métier s'exécute sous
tout schéma. `list_checks` nomme le corps de métier de chaque contrôle.

`describe` est demandé une fois au chargement du plugin ; les contrôles s'exécutent après
chaque modification du projet dans l'éditeur, ils doivent donc répondre vite. Les paramètres
de contrôle du projet s'appliquent aussi aux messages des plugins : un contrôle peut être
désactivé par son nom, et ses messages en texte simple partagent le nom du contrôle comme
code (les changements de niveau s'appliquent alors à tous) et peuvent être acceptés un par
un.

Les articles peuvent régler `symbol` sur la clé d'une définition de symbole du projet. La
logique commune de placement des articles utilise cette définition dans l'éditeur, la CLI et
MCP. Une clé vide conserve la sélection existante fondée sur les modèles. `source_data` sur
les articles et les définitions de symboles peut conserver en JSON des identifiants
d'importateur et des propriétés du fabricant.
`Project.import_sources` associe des identifiants de source stables à des jeux de données
JSON, y compris des enregistrements qui n'ont pas de surface d'édition native. Ces champs
sont facultatifs pour les fichiers plus anciens.

Les clips de macro natifs portables peuvent porter `symbol_defs`, un tableau de définitions
de symboles du projet. L'insertion d'un clip installe les définitions manquantes et renomme
les clés entrantes en conflit, en préservant les modifications locales et en mettant à jour
les instances entrantes. La table facultative `devices` et le tableau `parts` portent les
affectations d'appareils et les enregistrements de catalogue.
L'insertion renomme les affectations d'appareils avec leurs instances et installe les
articles manquants sans écraser les enregistrements de catalogue locaux. `Part.symbol` suit
les définitions renommées.
Les aperçus de macros résolvent les définitions fournies avant de consulter le projet de
destination.
La
commande `insert_macro` accepte une macro native sous forme de chaîne JSON ainsi que `page`,
`x` et `y`. Une macro avec `autoconnect` (une macro de fenêtre EPLAN, qui ne contient
pas de fils) trace les liaisons automatiques entre ses propres objets, qui appartiennent à
sa boîte de macro ; le résultat les compte dans `wires`. L'éditeur, la CLI et MCP exposent la même commande. Les grands objets de
paramètres de la CLI peuvent être fournis comme `--json @parameters.json` pour éviter les
limites d'arguments du shell.
Une macro peut porter `properties`, les définitions de propriétés utilisateur que ses
valeurs utilisent (facultatif ; les anciennes macros n'en ont pas). À l'insertion d'une
macro, le réglage de projet `accept_properties_from_macros` (`ask`, `always`, `never`)
décide si les définitions manquantes au projet sont fusionnées dans sa base de
propriétés (par ID, puis clé, comme `import_property_library`). `insert_macro` traite
`ask` comme `always` ; seul l'éditeur pose la question. Une définition dont l'ID est déjà
celui d'une autre définition du projet reçoit un nouvel ID.
`set_accept_properties_from_macros` (`value` : `ask`, `always` ou `never` ; sans `value`
elle indique le réglage) modifie le réglage.
Les broches de symboles utilisateur peuvent régler `internal: true` pour des noeuds de
rattachement de cavaliers. Elles participent toujours aux ponts locaux mais n'apparaissent
pas comme extrémités physiques d'appareil. Un fil qui traverse une broche interne s'y
connecte ; les autres broches ont besoin d'une extrémité de fil à cet endroit.
`list_nets` expose l'appartenance native par identifiant de symbole et indice de broche à
partir de zéro ; son tableau `pins` contient les extrémités physiques d'appareil. Le tableau
supplémentaire `connection_points` comprend les points de rattachement de jonctions et de
ponts internes qui appartiennent à un réseau câblé ou physique, sans ajouter d'extrémités
d'appareil ni de réseaux vides. Les importateurs peuvent vérifier les chemins aboutissant à
ces points par la même commande dans l'éditeur, la CLI et MCP.
`bridge_terminals` vaut true par défaut et peut être désactivé pour des tronçons de fil
particuliers.
`list_connections` renvoie les cibles physiques de fil de broche à broche comme objets
`from` et `to` contenant un identifiant de symbole et un indice de broche à partir de zéro,
avec le potentiel, le numéro de conducteur, la couleur, la section, le câble et l'âme. Les
ponts internes d'appareil conservent la continuité électrique sans créer de fils externes à
fabriquer.
Les symboles de jonction utilisateur peuvent régler `directed_junction: true` : leurs
`bridges` décrivent alors aussi des chemins cibles physiques entre des ports espacés.
`set_symbol_junction_paths` accepte une clé de symbole et
`paths: {"links": [[0, 1], [0, 2]], "directed": true}` ;
l'éditeur de symboles expose les mêmes chemins. La propriété de page
`page.use_drawn_wire_targets` préserve les dérivations explicites aux points de raccordement
des appareils et suit les fils à travers les ponts internes des appareils. Sur de telles
pages et sur les pages à jonctions explicites, les broches d'un même symbole à la même
position comptent comme un seul rattachement.
Les symboles utilisateur peuvent fournir `pin_directions`, une table associant des indices
de broche à partir de zéro à des masques de direction locaux (haut 1, droite 2, bas 4,
gauche 8). Les entrées omises autorisent tous les côtés ; zéro désactive les contacts
latéraux automatiques. Les directions suivent la rotation et la mise en miroir de
l'instance. Les extrémités de fil enregistrées se connectent toujours.
`set_pin_connection_directions` accepte `symbol`, `pin` et `directions` (`"up,right"`,
`"all"` ou `"none"`) ; l'éditeur de symboles expose les mêmes directions. Les nouveaux fils
automatiques utilisent ces directions.
Les symboles utilisateur peuvent aussi fournir `pin_label_sides`, une table associant des
indices de broche à partir de zéro au côté (`left`, `right`, `above`, `below`, dans
l'orientation propre du symbole) que le placement automatique essaie en premier pour la
désignation de ce point de connexion ; les autres côtés suivent s'il est occupé.
`set_pin_designation_side` accepte `symbol`, `pin` et `side` (l'un d'eux ou `auto`) ;
l'éditeur de symboles expose les mêmes côtés.
La propriété de page `page.explicit_wire_junctions` rend non conducteurs les croisements
d'une extrémité avec l'intérieur d'un fil, sauf si une jonction les relie, et les ports
d'appareil ne se connectent qu'aux extrémités de fil dessinées. Les rattachements internes
de barre et les ports de jonction conservent les contacts latéraux. Les points de jonction
et les contrôles d'extrémités ouvertes utilisent les mêmes règles.
`device_box_roles` ajoute `SymbolInst.box_role` aux boîtes d'appareil : `extension` ajoute des points de raccordement à
l'appareil du repère de la boîte, `view` montre des points de raccordement qu'il a déjà et les relie d'une
page à l'autre par appareil et désignation ; la valeur par défaut `device` est omise du fichier.
Une instance d'interruption peut stocker `function.connection_scope` dans ses `values`.
Les points ne se relient et ne se renvoient qu'à d'autres de même portée et de même
libellé ; une portée vide conserve le comportement existant à l'échelle du projet. Le
libellé reste le nom affiché. Cette propriété est modifiable par la base de données des
propriétés dans l'éditeur et par les commandes de propriétés communes à la CLI et à MCP.
Les symboles utilisateur peuvent fournir `fluid_ports`, une table associant des indices de
broche à partir de zéro à
`supply`, `pressure`, `working`, `exhaust`, `return`, `pilot`, `suction`, `leakage`,
`measuring` ou `passage`. Une entrée omise conserve la déduction fondée sur la désignation.
Ces rôles survivent aux copies de bibliothèque, aux macros portables et à la sérialisation
du projet ; `list_symbols` les expose et `set_fluid_port_role` modifie ou efface une entrée
(`role: "automatic"`) par le volet Plugins de l'éditeur, la CLI et MCP. L'éditeur de
symboles propose aussi le rôle sur le point de raccordement fluidique sélectionné.
`FieldKind::TagName` affiche le nom de l'appareil sans la structure héritée tout en restant
lié au repère de l'instance. Les cadres peuvent régler `visible: false` lorsque le dessin
importé comprend sa propre bordure et son propre cartouche ; la géométrie du papier reste
disponible. `ZeroBasedNumbers` est pris en charge pour les étiquettes de colonnes des
dessins source.
Les images de dessin PNG, y compris les images à palette et la transparence, sont exportées
en PDF avec un masque de transparence d'image.
`Func::Graphic` garde le dessin décoratif hors de l'identification des appareils et de
l'évaluation de la liste des réseaux, tout en conservant des primitives de symbole
modifiables.

Les définitions de symboles du projet peuvent contenir une primitive de dessin `Image`. Elle
porte un `name` de fichier, des `data` encodées en base64 et quatre `corners` en coordonnées
locales du symbole, dans l'ordre haut gauche, haut droite, bas droite, bas gauche.
L'éditeur et la sortie SVG/PDF appliquent à ces coins la rotation et le miroir du symbole.
Les représentations existantes des primitives de dessin sont prises en charge à côté des
images.

Les symboles utilisateur peuvent indiquer un `domain` `Electrical`, `Fluid` ou `Process`.
Les fichiers de symboles plus anciens prennent `Electrical` par défaut. Les points de
raccordement fluidiques et de procédé participent aux réseaux fluidiques, et leur connexion
à une broche électrique est signalée comme un réseau mixte.

Les primitives `Field` acceptent un `angle` facultatif en degrés, selon la même convention
que le texte de symbole. L'omettre conserve le comportement historique d'étiquette
horizontale. Leur `kind` peut aussi être `{"Pin": 0}` (indice de broche à partir de zéro),
qui suit la désignation de raccordement de l'instance placée. La désignation affichée d'une
borne utilise `Label`.

La fonction `Auxiliary` représente une fonction d'appareil supplémentaire avec des broches
électriques et un renvoi vers sa fonction principale, sans inventer un type de contact.
`Junction` n'a pas de repère d'appareil et ne relie que les chemins listés dans ses ponts.
Ses points de raccordement sont des noeuds de routage locaux et sont exclus des extrémités
d'appareil dans la liste des réseaux.

Les fils peuvent régler `hide_labels: true` lorsque leurs numéros de fil et leurs étiquettes
de câble/d'âme sont déjà dessinés comme annotations séparées. Les propriétés électriques et
les rapports restent disponibles. Le panneau des propriétés du fil et la commande
`update_wire` peuvent rétablir les étiquettes automatiques ; les nouveaux fils affichent
les étiquettes par défaut.

Un exemple complet se trouve dans [`examples/plugins/page_notes`](../../examples/plugins/page_notes).

### Coordonnées des dessins CAO

Les outils CLI/MCP `import_dxf` et `import_dwg` renvoient `source_bounds` (points `min` et
`max` en millimètres du dessin décodé, Y vers le haut) et `page_origin` (la position sur la
page de la limite supérieure gauche de la source), à côté de `scale`. Pour un point de page
importé `p`, ses coordonnées source sont `source_bounds.min.x +
(p.x - page_origin.x) / scale` et `source_bounds.max.y -
(p.y - page_origin.y) / scale`. Cela comprend la conversion d'unités du dessin et permet aux
importateurs externes d'appliquer une fenêtre définie par l'auteur. Le placement existant
sur la page et les valeurs par défaut des paramètres restent inchangés.

### Macros de fenêtre EPLAN

Le plugin de dessin accepte le XML de macro de fenêtre PXF avec `import_ema` (paramètre `xml`). Son résultat liste les définitions de symboles natives, les types de fonction, les identifiants de variantes, les macros à plusieurs appareils et les références non résolues. Une réimportation préserve les définitions modifiées localement. La commande `place_part` accepte une clé de symbole `variant` facultative : une variante importée de l'article, ou tout symbole du projet (dessiné ou importé de KiCad) dont les points de connexion sont ceux d'une fonction de l'article. L'outil de fichiers `import_eplan_symbols` de la CLI et de MCP lit un EMA, un EDZ, un XML d'article d'accompagnement ou un dossier de fabricant avec un numéro d'article sélectionné ; sans numéro d'article, il importe toutes les macros de fenêtre sous le dossier, avec un rapport par fichier. La bibliothèque de symboles ne contient pas de modèles 3D : une macro de fenêtre 3D seule donne son modèle à l'article du projet nommé par `part`, sinon seule sa taille est signalée. Une macro de fenêtre 2D n'utilise pas `part`.

`import_eplan_symbol_definitions` (plugin de dessin) lit les définitions de symboles `user:eplan-lib:LIBRARY:NUMBER:VARIANT` d'un export de projet EPLAN (paramètre `xml`, le texte PXF). `symbols` les nomme (`IEC_symbol/20/0`, `IEC_symbol/20` pour toutes les variantes) ; sans cela, la commande lit les maîtres que les macros des articles du projet n'ont pas pu associer et qui n'ont pas encore de définition, et avec `refresh` aussi les définitions du projet. Son résultat liste les `keys` lues, le nombre `added`, les clés remplacées `replaced` et les symboles introuvables `not_found`. `import_eplan_symbols` lui transmet un fichier d'export de projet.

`product_designation_fields` annonce le type `{"Product":N}` de `Prim::Field`. Il affiche les N derniers niveaux de la désignation de produit du repère de l'instance courante, sans les aspects fonction et emplacement ; zéro se comporte comme un. Le champ se met à jour après un renommage et survit à la sérialisation de la bibliothèque de symboles et du projet. L'éditeur de symboles expose le nombre de niveaux ; les plugins utilisent la même primitive sérialisée par les définitions de symboles. Les hôtes sans cette fonctionnalité ne peuvent pas charger ces variantes de champ.

`function_text_fields` annonce le type `"FunctionText"` de `Prim::Field` et le `default_function_text` facultatif des symboles utilisateur. Le placement commun initialise le texte de fonction natif de l'instance à partir de la valeur par défaut de la bibliothèque. Les champs rendent la valeur courante de l'instance, y compris le texte multiligne transformé ; le bloc de repère automatique omet un texte de fonction en double lorsqu'un champ explicite existe. `list_symbols` renvoie la valeur par défaut de la bibliothèque.

`function_part_selection` annonce des références d'articles affectés propres à une fonction. La propriété `function.part_index` sélectionne une position à partir de un dans les articles de l'appareil et consigne son numéro d'article dans `SymbolInst.values["function.part_number"]`. La suppression d'articles antérieurs ne change pas cette référence. Un article sélectionné supprimé donne une sélection vide, la position zéro et un message de projet ; régler une position existante la répare, tandis qu'effacer la position rétablit la sélection automatique du premier article. Les propriétés `part.*` d'une fonction ne lisent que son article sélectionné ; les propriétés d'appareil conservent leur comportement agrégé. `function.manufacturer` prend en charge une valeur de remplacement explicite et modifiable, avec repli sur l'article sélectionné, et `function.selection_text` conserve le texte de sélection saisi indépendamment des références de type du catalogue. La commande enregistrée `list_function_parts` renvoie l'article sélectionné et les valeurs d'attributs modifiables de chaque fonction pour une inspection par lots.

`property_blocks` annonce `Prim::PropertyBlock` avec des lignes ordonnées `Property(key)`, `Field(FieldKind)` et `Text(value)`, des vecteurs locaux `pos` et `step`, une `size` de police, un `anchor` horizontal, un `angle` de texte, `align` (`Start`, `Middle`, `End`) et une `color` RVB facultative. Le moteur de rendu commun au canevas et aux exports résout les propriétés sur la fonction d'origine au repère complet, saute les valeurs vides et dispose chaque ligne avant d'appliquer les transformations du symbole. Les `default_values` des symboles utilisateur initialisent les propriétés d'instance modifiables lors du placement commun ; `list_symbols` expose les valeurs par défaut et les blocs. L'éditeur de symboles prend en charge la création et la modification des blocs et des propriétés par défaut.

La fonctionnalité de projet `wire_type` préserve la constitution du conducteur dans
`Wire.wire_type`. `update_wire` accepte `wire_type` ; `list_connections` le renvoie pour
chaque connexion physique. Le tableau modifiable des connexions ajoute Type de conducteur
après ses neuf colonnes d'origine ; les rapports de connexions comprennent la même valeur.
Vide signifie non précisé.

Les classes de liaison (`Project.connection_classes` : `name`, `color`, `cross_section`,
`wire_type`, `description`) donnent aux fils des valeurs communes sans relier leurs
réseaux. Un fil se rapporte à une classe par son nom (`Wire.class`), un point de
définition de liaison donne à sa liaison la classe qu'il porte (`ConnDef.class`) ; les deux
sont vides et absents du fichier tant qu'aucune classe n'est utilisée. La couleur et la
section d'un fil viennent de la valeur par défaut du projet, puis du potentiel, puis de la
classe (la sienne, sinon celle d'un fil relié à lui), puis de ce qui est défini sur le
fil, un fil relié à lui ou son point de définition, la plus proche l'emportant ; renommer
ou supprimer une classe dont des fils se trouvent sur des pages publiées est refusé sans
`start_revision` ; `get_page` (`resulting_color`, `resulting_cross_section`), la liste des
fils, les couleurs des fils sur les pages et les repères de couleur et de section des fils les lisent de la même façon, et `list_connections` prend le
`wire_type` de la classe là où le fil n'en a pas. Les conducteurs de câble gardent les
valeurs de leur câble. `list_connection_classes` liste les classes avec leur nombre de
fils, `set_connection_class` en crée ou en modifie une (`new_name` la renomme avec ses
fils), `remove_connection_class` en supprime une : ses fils et points de définition
perdent la classe et reprennent leurs valeurs du potentiel ou de la valeur par défaut
(`wires_released`). `update_wire` et `add_connection_definition` acceptent `class` (vide :
aucune ; un nom inconnu est refusé).

La fonctionnalité `physical_wire_routes` annonce un suivi des conducteurs qui tient compte
des contacts. `list_connections` comprend `route_traced` et `wires` (identifiant de page
natif et identifiant de fil). Chaque liaison a aussi une `key`, ses deux points de
connexion triés, écrite `<id de symbole>:<broche>-<id de symbole>:<broche>` (indice de
broche à partir de 0) : échanger les extrémités, renommer ou déplacer la conserve, reconnecter
une extrémité la change. Les points d'un réseau de trois points ou plus sans parcours dessinés
(`route_traced` vaut false) sont chaînés dans leur ordre sur les pages et dans les armoires :
un autre appareil dans le réseau, un autre ordre des pages ou un autre emplacement peut donner
d'autres paires, donc d'autres clés. Des conducteurs de câble parallèles entre les deux mêmes
points sont des liaisons de même clé. L'objet `connection:<key>` désigne la paire de points ;
il n'a de propriétés que dans une définition de rapport avec `"root": "connection"`
(`from`, `connection.from`, …).
Un point de définition de liaison (`ConnDef`) est lié à sa ligne : `line` est
l'identifiant de son fil et `t` la part de la longueur dessinée du fil depuis son extrémité `a` (de
0 à 1) ; `pos` reste à côté pour les versions qui ne connaissent pas ce lien, et un point
sans ligne est lié par sa position à l'ouverture du projet. Déplacer, étirer, courber ou recâbler
le fil, le couper par un symbole inséré et le joindre à un fil aligné gardent le point sur
son morceau de ligne ; un point sur aucune ligne est signalé par la vérification
`orphan_definition_point`. `targets` est conservé dans le
fichier, rien ne l'utilise encore ; `fixed` marque un numéro saisi à la main.
`place_definition_point` place un point par `line` et `t` (refusé hors de 0 à 1 ou pour un
fil qui n'est pas sur la page) ; il prend les valeurs de `add_connection_definition`. Avec
`line` 0, il place un point sur aucune ligne qui préplanifie la liaison entre `from` et
`to`, deux points de raccordement écrits `<id du symbole>:<broche>` (refusé pour un point
inconnu ou deux fois le même) : `list_connections` liste cette liaison avec les valeurs du
point et sans `wires` tant qu'aucune liaison dessinée n'a sa clé, et un point dont le point
de raccordement a disparu est signalé par `orphan_definition_point`. Planifier de nouveau la même liaison
modifie son point ; un point planifié dont la liaison est dessinée est signalé par
`conflicting_definition_points`. La numérotation automatique ne donne pas son numéro à
une autre liaison.
Les conducteurs d'un câble portent des liaisons par leur clé (feuille de route 2.29) :
`assign_core` (`cable`, `core`, `connection` comme la `key` de `list_connections` ; sans elle,
le conducteur est libéré) refuse une liaison qu'un autre conducteur porte, `set_core_spare`
marque un conducteur de réserve, `add_shield` (`extent` `all`, `group` avec les `cores` qu'il
couvre, ou `external`) et `remove_shield` modifient les blindages, et `list_cable_cores` liste
conducteurs et blindages avec leurs ID. Un câble collé ne porte aucune liaison. La vérification
`cable_cores` signale un conducteur dont la liaison n'est pas dessinée, une liaison portée par
deux conducteurs, et des données ou un blindage de groupe sur un conducteur que le câble n'a
pas. Les fils gardent `cable` et `core` jusqu'à ce que les conducteurs soient lus à leur place.
Le numéro d'une liaison est sur ses points de définition (les points placés d'abord : sur
une liaison entre deux points de raccordement celui qui est le plus près de sa source le
long des fils, sinon le plus petit ID) ; la vérification `conflicting_definition_points`
signale une liaison dont les points placés donnent des valeurs différentes (elle remplace
la vérification `connection_definitions`). Sur ses fils, il n'y a pas de numéro : placer ou modifier un point met ses autres valeurs
sur les fils (`wires_changed` les compte) mais pas son numéro. `update_wire number=` et la
numérotation des fils écrivent le numéro sur les points de la liaison ; une liaison sans
point reçoit un point placé pour son numéro (`hidden: true`, dessiné seulement comme numéro
de fil). Les numéros de fil d'un fichier plus ancien passent sur de tels points à
l'ouverture.
`get_page`, `trace_wire_routes` et `update_wire` répondent avec le numéro des points.
Lorsque `route_traced` vaut false, la liste des fils est la
portée de propriétés existante à l'échelle du réseau, non un chemin démontré de point à
point. Les pages à jonctions explicites gardent séparés les sommets propres à chaque fil
jusqu'à ce qu'une extrémité valide, une jonction ou un contact directionnel de broche les
réunisse. Ces règles s'appliquent aussi lorsqu'un croisement appartient à un même réseau par
un autre chemin.

`trace_wire_routes` accepte `routes: {"pairs": [{"from": {"symbol": 12, "pin": 0},
"to": {"symbol": 34, "pin": 0}}]}` et renvoie un résultat ordonné pour chaque paire.
Il suit les extrémités dessinées locales exactes, y compris les points d'interruption
virtuels, sans sauter entre des noms de potentiel ou d'interruption égaux. Chaque résultat
a `route_traced` et `wires` avec les identifiants natifs de page/de segment et leurs
propriétés de conducteur. Cela vérifie une dérivation particulière même lorsque la liste de
câblage physique choisit un autre chemin valide à travers un réseau nommé. Une extrémité
invalide ou non connectée n'a pas de chemin suivi.

### Voies complètes de modules d'automate

La fonctionnalité de projet `multi_channel_plc` annonce `UserSymbol.plc_channels`, exposé aussi par `list_symbols`. Chaque définition de voie contient une `key` stable, un `index` directionnel à partir de zéro, une direction `input` facultative, `analog`, `data_type`, `designation`, des `pins` physiques à partir de zéro et une `signal_pin` facultative. Les métadonnées `plc_channel` existantes à une seule voie restent prises en charge. Un point de connexion API seul sans voies (`plc_in`, `plc_out`, `plc_ai`, `plc_ao` et leurs copies) indique sa direction et son signal dans `UserSymbol.plc_point` : `digital_input`, `digital_output`, `analog_input` ou `analog_output`, exposé aussi par `list_symbols`.

Les valeurs d'instance des voies utilisent les clés de propriété à partir de un `function.plc_address[1]`, `function.plc_symbol[1]`, `function.plc_comment[1]` et `function.plc_data_type[1]`. Les définitions de bibliothèque devraient laisser vides les adresses configurées et les noms de signaux. Les blocs de propriétés peuvent référencer ces clés pour afficher la configuration courante. `get_plc_points` renvoie une ligne par voie avec ses indices de broches physiques ; `set_plc_channel` modifie une voie à l'aide d'un identifiant de symbole et d'un indice de voie à partir de zéro. Les clés de ligne des tableaux d'automate utilisent `symbol_id:channel_index` pour les modules complets et conservent les identifiants de symbole numériques pour les anciens points uniques. Les voies vides et sans direction sont exclues des exports de variables d'automate.

### Représentations liées de voies d'automate

La fonctionnalité `linked_plc_channels` ajoute `SymbolInst.plc_bindings`, une table associant des indices de voie à partir de zéro à `{group, primary}`. Un groupe non vide identifie la même voie logique entre les représentations de même repère d'appareil complet. Réglez `primary` sur la représentation électrique dont les broches physiques et l'emplacement doivent servir à la navigation des E/S. Des repères d'appareil complets différents gardent les appareils copiés indépendants.

La vue d'ensemble de l'automate, les décomptes de matériel, les tableaux et les exports de variables utilisent les voies logiques. Les modifications de voie, les modifications de propriétés de voie indexées, le réadressage de cartes et l'import de tables de symboles mettent à jour toutes les vues liées ; une vue diffusée rejette toute la modification de la voie. Les valeurs saisies existantes restent stockées sur chaque vue. Les champs affichés vides peuvent se replier sur une autre vue liée. `get_plc_points` renvoie par défaut les lignes d'E/S logiques ; `representations:true` renvoie toutes les représentations du schéma avec leurs propres valeurs stockées, leurs indices de broches physiques et les métadonnées de liaison, pour une vérification d'import sans perte.

La fonctionnalité `plc_channel_indices` ajoute `ChannelBinding.index` facultatif, le numéro de voie matériel relatif à la carte. Stockez le numéro matériel de la vue d'ensemble du module sur chaque vue liée, même lorsqu'une vue électrique ne contient qu'une seule voie locale. `get_plc_points.hardware_index` expose ce numéro séparément de l'indice `channel` local au symbole qu'utilise `set_plc_channel`. Le réadressage et la désignation de voie logique utilisent le numéro matériel. Les liaisons plus anciennes sans numéro explicite se replient sur la définition de module liée la plus complète, ce qui garde utilisables les projets poursuivis après un réordonnancement des feuilles.

Les articles représentant des modules d'automate complets utilisent un `FunctionTemplate` par voie, avec `PlcInput`, `PlcOutput`, `PlcAnalogInput` ou `PlcAnalogOutput` et les désignations de broches physiques de cette voie. Laissez vides les descriptions de signaux réutilisables. L'utilisation native des fonctions et les calculs de réserve comptent une seule fois les voies de schéma liées et excluent les graphiques d'armoire. `list_device_descriptions` comprend les capacités de fonctions analogiques ; `list_unplaced` reconnaît les voies de module occupées par leur identité matérielle, indépendamment du texte d'adresse configuré.

`set_plc_card` préserve les adresses de voie saisies pour les modifications qui ne touchent que les métadonnées. Fournir `start_byte`, `output_byte`, `readdress:true` ou un `slot` Rockwell reconstruit les adresses à partir de la configuration. Une description de tête importée avec des ports vides et sans bus configuré garde une liste de ports vide ; elle n'acquiert pas d'interface PROFINET déduite.

Les châssis sont des lignes de leur station (`racks` d'une station dans `get_plc_hardware` : numéro, emplacements, article). `set_rack` en crée ou en modifie un, `remove_rack` le supprime et laisse ses cartes sur la station sans châssis. Une carte désigne son châssis par un ID caché ; `set_plc_card` prend le numéro de châssis de la station de la carte et crée le châssis lorsque la station n'en a aucun de ce numéro. `plc_hardware` signale une carte sur un châssis que sa station n'a pas et un emplacement au-delà des emplacements de son châssis.

Les plages d'adresses (`areas` d'un module dans `get_plc_hardware`, sous la forme `I0:16` : entrées ou sorties, octet de début, taille en bits) sont dérivées des octets de début et de la description d'une carte. `set_plc_card` prend `areas` pour les enregistrer, ce qui fixe aussi les octets de début ; un nouvel octet de début déplace avec lui les plages enregistrées, et un texte vide revient aux plages dérivées. `plc_hardware` signale deux cartes d'un même espace d'adressage dont les plages partagent un bit. `terminal_strips_and_plc` signale une adresse symbolique utilisée par plus d'un point d'un espace d'adressage, sans tenir compte de la casse.

La conversion du schéma de station comprend les voies numériques des modules complets et leurs représentations liées. Elle conserve chaque décalage d'adresse configuré et chaque nom de signal. Un texte d'adresse personnalisé qui n'est pas une adresse numérique prise en charge reste inchangé.

La fonctionnalité `explicit_panel_mounts` prend en charge `EnclosureKind::Assembly`, un canevas de montage ouvert sans géométrie implicite de coque ou de plaque, et `ItemKind::MountingPlate`, un élément explicite avec une position, une taille et une épaisseur définies par l'auteur. Les éléments de plaque explicites suppriment aussi la plaque par défaut d'une armoire. Les coordonnées restent dans le repère commun de l'enveloppe. `PanelItem.mounted_on` référence un autre élément de la même enveloppe ; `mounting_explicit:true` distingue un élément explicitement libre de l'ancien placement sur rail déduit. `rail_mount_override:true` conserve la référence de l'instance à travers le chargement natif et l'actualisation des articles. `rail_vertical:true` mesure la référence transversale au rail le long de x au lieu de y.

Utilisez `add_enclosure` / `set_enclosure` avec `assembly:true`, `place_mounting_plate`, et `set_panel_item` avec `mounted_on`, les dimensions, `rail_offset`, `clip_on`, `rail_vertical` et `rail_mount_override`. Les déplacements et les changements de profondeur du parent emportent une seule fois les descendants, y compris les supports imbriqués. Les éléments explicitement détachés gardent leur position. Les listes d'éléments exposent les champs de montage. Les copies portables et en motif réaffectent les références de montage internes ; la suppression d'un support détache les enfants qui subsistent. Les rails horizontaux comme verticaux prennent en charge l'accrochage et la disposition. Les données de projet d'origine sans ces champs facultatifs conservent l'ancien comportement.

La fonctionnalité `individual_panel_terminals` ajoute `PanelItem.terminal` : une désignation non vide lie une empreinte et son propre article à une borne d'un bornier. Vide conserve l'implantation du bornier entier. Les points physiques, les maillages, le câblage virtuel et les extrémités de câble 3D résolvent chaque borne séparément ; des placements répétés ambigus ne sélectionnent pas un élément arbitraire. Les articles sélectionnés propres à une fonction pilotent aussi l'implantation des borniers. `place_panel_device` crée un appareil ou une borne aux dimensions explicites ; `set_panel_item` peut modifier sa désignation de borne. `get_panel_points` expose les points physiques générés ou exacts par l'API commune.

La fonctionnalité `explicit_panel_geometry` conserve `PanelItem.single_part` : l'empreinte ne représente que son propre article de catalogue, même sans désignation de borne. Des dimensions de catalogue manquantes peuvent générer des points de raccordement non exacts à l'aide de l'empreinte de l'instance, sans réécrire le catalogue. Plusieurs vues physiques ne se résolvent par l'article sélectionné que s'il est unique. `Enclosure.no_implicit_plate` supprime la plaque par défaut, tandis que `mounting_origin: [x,y,z]` donne une référence explicite de face de montage en coordonnées de l'enveloppe. Les ensembles ouverts prennent par défaut la référence zéro et toute l'étendue du canevas ; leurs espaces de cheminement n'ont pas de parois d'armoire. Les commandes d'ajout/de réglage d'enveloppe exposent `implicit_plate`, `mounting_origin` (objet avec x/y/z ; vide réinitialise) `mounting_size` (objet avec width/height pour une plaque qui n'est pas centrée ; vide réinitialise) et `door_hinge` (`left` ou `right`, le bord où la porte est articulée, vue de face), et les commandes de placement/de modification d'appareil exposent `single_part`. Les plaques explicites apportent leur propre article à la nomenclature.

La fonctionnalité `mounting_planes` conserve `Enclosure.planes`, les plans de montage d'une armoire (`id`, `name`, `kind` `plate`, `partition` ou `swing_frame`, la face `base` à laquelle ils sont parallèles, `x`, `y`, `w`, `h`, `distance`, `thickness`, `part`, `standoff` (vide : l'entretoise du catalogue de la longueur de `distance`), `hinge`), et la valeur de face `{"Plane":[id, side]}` des éléments situés sur le côté 0 ou 1 d'un tel plan ; leurs coordonnées sont mesurées sur la tôle telle que ce côté est vu. Utilisez `add_mounting_plane`, `set_mounting_plane`, `remove_mounting_plane` et `list_mounting_planes`, ainsi que les clés de face `plane1a`, `plane1b`, … partout où une commande prend une `face` ; `mount_in_rack` prend `side` `rear` pour les montants arrière d'une baie 19 pouces. Un hôte sans cette fonctionnalité ne peut pas lire un projet qui utilise des plans de montage.

La fonctionnalité `internal_separation` ajoute le type de plan `barrier` (une protection en matériau isolant qui divise l'armoire comme une `partition`) et `Enclosure.separation`, la forme de séparation interne d'une armoire selon l'IEC 61439-2 (`Form1`, `Form2a`, `Form2b`, `Form3a`, `Form3b`, `Form4a`, `Form4b` ; absente : non déclarée). Utilisez `set_enclosure` avec `separation` (`2b`, vide pour l'effacer) et `list_compartments` ; la vérification `separation` signale ce que la forme n'admet pas. Un hôte sans la fonctionnalité ne peut pas lire un projet avec des barrières.


La fonctionnalité `cached_impossible_routes` ajoute `layout.routing.reuse_failed_searches` (false par défaut), exposé aussi par la commande `routing_rules`. Un projet peut explicitement conserver les résultats de recherches anticipées impossibles après des changements de remplissage des goulottes, au lieu de répéter des recherches exhaustives. Les projets ordinaires gardent le comportement de nouvelle tentative existant. Les chemins réussis mis en cache exigent toujours les contrôles de capacité et de distance.

La fonctionnalité `literal_part_quantities` ajoute `PartRef.total`. Une valeur true fait de
`count` la quantité littérale pour tout l'appareil/le bornier (y compris un zéro explicite),
au lieu de multiplier les articles de borne par les positions du bornier. La valeur false
par défaut préserve l'ancien comptage, y compris l'ancienne valeur par défaut qui prend zéro
pour un. Les références automatiques primaires et les références littérales supplémentaires
peuvent utiliser le même numéro d'article ; leurs quantités s'additionnent, de sorte que les
bornes nouvellement dessinées augmentent toujours le matériel primaire sans multiplier les
réserves. Les appareils littéraux de matériel seul apparaissent aussi dans `list_devices`
et dans la nomenclature.
Les commandes communes `add_device_part` et `set_device_part_quantity` exposent à la fois
le nombre et le mode ; la seconde utilise un indice d'affectation à partir de 1. L'éditeur
des articles d'appareil expose aussi l'indicateur de quantité totale. Les références
littérales à zéro n'apportent ni capacité de fonction, ni pièces, ni poids, ni puissance
dissipée, ni quantité de matériel.

Chaque `PartRef` est une ligne de son appareil avec son propre `id` (feuille de route 2.22),
un `role` (`main`, `further` ou `accessory` ; au plus un `main` par appareil) et, pour un
accessoire, `accessory_of`, l'ID de la ligne qu'il accompagne. Une ligne écrite sans ID en
reçoit un quand le projet synchronise ses ID, avec son rôle tiré des données d'article.
`list_devices` donne `id` et `role` pour chaque ligne. `replace_device_part` donne un autre
article à une ligne et garde son ID ; `remove_device_part` supprime une ligne avec ses
accessoires. Un projet avec des références d'article est écrit dans le format de fichier le
plus récent. Les `required_accessories` d'un article (un sous-ensemble de ses `accessories`)
viennent avec lui : `select_part` ajoute ceux qui manquent à sa ligne principale comme ses
lignes d'accessoire, sauf si le réglage `project.skip_required_accessories` est activé, et
les liste dans `accessories` ; `add_accessories` ajoute ceux qui manquent encore à un
appareil ; la vérification `required_accessories` signale un article sans l'un d'eux.
`replace_part` et `replace_device_part` ajoutent de même ceux du nouvel article.

Une fonction garde le modèle de fonctions auquel elle a été associée : `template` de son
symbole, le numéro du modèle parmi les modèles des articles de l'appareil (à partir de 1 ; 0 ou
absent signifie aucun). L'association le prend avant les désignations de points de connexion,
et `select_part` le fixe sur les fonctions qu'il associe. `open_templates` liste les modèles
qu'aucune fonction ne complète, chacun avec son numéro `template` ; `unpaired_functions` liste
les fonctions qu'aucun modèle ne fournit ; `place_open_template` place une fonction à partir
d'un modèle libre (sans `template`, le premier) à `page`, `x` et `y`, avec les désignations du
modèle, et fixe son `template`. Un projet avec une telle fonction est écrit dans le format de
fichier le plus récent.

`Enclosure.device_tag` lie un corps physique à son affectation d'appareil primaire, comme
le `tag` sur un élément structurel d'armoire. Leur article automatique primaire est compté
par l'implantation physique, les articles littéraux supplémentaires étant comptés à part.
Changer l'article physique par `set_enclosure`, `set_panel_item` ou un remplacement de
profilé met à jour son affectation primaire et les liaisons d'articles de fonction tout en
conservant les réserves littérales. Les commandes d'ajout/de réglage d'enveloppe exposent
`device_tag` ; les modifications d'éléments exposent `part`.

La fonctionnalité `material_ownership` ajoute `owner_device` et `bom_excluded` aux éléments
d'armoire et aux enveloppes, exposés par les commandes d'interrogation et de modification
de l'armoire. La propriété consigne l'appareil qui rend compte d'un article et ne change
jamais `mounted_on`. Une exclusion de placement ne supprime que son entrée de matériel
physique ; les propriétés d'appareil modifiables
`device.material_owner` et `device.exclude_from_bom` conservent les appareils de matériel
seul et peuvent supprimer tout le matériel affecté à un appareil. Les références de
propriétaire suivent le renommage des appareils. Les macros d'armoire réutilisables effacent
les repères de propriétaires externes et conservent l'exclusion de placement explicite. Les
interrogations de l'armoire exposent `mounting_height` au-dessus du support explicite
(null si inconnu) ; les entretoises générées des rails sur un support explicite utilisent
cette hauteur et exigent
`layout.hardware`, au lieu de traiter l'épaisseur du support comme une entretoise.

Les liaisons d'appareils d'armoire participent aussi à `list_devices` et à la nomenclature
lorsqu'aucune fonction de schéma n'est dessinée, indépendamment de tout article
supplémentaire. Une borne placée individuellement et pas encore représentée dans le schéma
apporte son article primaire une fois par désignation de borne. Des vues physiques répétées
et le fait de dessiner ensuite la même borne n'ajoutent pas une autre pièce. Le placement
existant du bornier entier garde son développement des bornes du schéma.

La fonctionnalité `portable_macro_materials` garantit que l'insertion de macros portables
préserve les valeurs de propriétés d'appareil et les références automatiques et littérales
distinctes au même article, y compris zéro. Lors de l'extension d'un
appareil existant, les modes de référence et les propriétés manquants sont complétés tandis
que les quantités et les valeurs de propriétés locales restent inchangées. Les articles que
l'appareil n'utilise pas ne sont ajoutés que s'il n'en a encore aucun ou si une fonction du clip les sélectionne, sauf demande explicite décrite ci-dessous. Les propriétaires de matériel à l'intérieur d'un clip
suivent la structure de la page cible et le renommage en cas de collision ; les
propriétaires externes sont effacés. Les repères d'appareil entrants sont réservés avant
d'attribuer des remplacements, y compris les repères existants de matériel seul. Les vues
auxiliaires conductrices suivent leur repère maître.
Les espaces réservés des propriétés d'appareil se résolvent avec les repères de macro et
les numéros d'article.

La fonctionnalité `explicit_macro_part_additions` ajoute `Clip.device_part_additions` facultatif, une table associant des repères d'appareil à des tableaux de numéros d'article. Elle demande explicitement d'ajouter les références **littérales** d'accessoires manquantes déjà présentes dans les `devices[tag].parts` correspondants du clip. Elle ne peut pas ajouter un article non affecté ou une référence automatique, remplacer un article existant ni écraser une quantité locale. Sans cette table, le collage et l'insertion de macros gardent les règles ci-dessus pour les appareils existants. Les repères et les numéros prennent en charge les paramètres de macro, la structure cible et le renommage en cas de collision. C'est une intention d'insertion, non une instruction de modifier les valeurs par défaut ordinaires de copier/coller du projet.

La fonctionnalité `per_wire_junctions` ajoute `Wire.explicit_junctions` facultatif : omis,
il hérite de `page.explicit_wire_junctions`, true exige des contacts de jonction dessinés,
et false permet des contacts en T implicites. Les liaisons implicites d'un fil avec
l'intérieur d'un autre exigent que les deux conducteurs les permettent ; les jonctions
explicites et les extrémités enregistrées se connectent toujours. Les rattachements du côté
des broches utilisent la règle du conducteur concerné. Un fil explicite
active aussi les cibles physiques dessinées sur son réseau électrique.
Les commandes communes add_wire, connect, route et update_wire acceptent
`junction_policy: inherit|explicit|implicit`. update_wire renvoie cette règle ;
les interrogations de page et les clips portables conservent le champ natif facultatif.
L'éditeur propose les mêmes choix dans les propriétés du fil. L'insertion d'une macro
explicite ne change jamais le réglage de la page ni les autres fils. Le cache d'analyse suit
les modifications de règle, et le nettoyage des fils comme la fusion des fils colinéaires
préservent les règles et les propriétés différentes.

`apply_cable_part` (`cable`, `part`) applique un article du projet ou du catalogue intégré à
un câble existant. Il utilise la même opération que l'éditeur, y compris le type, les noms
d'âmes fournis et la section, et `Outer diameter` des caractéristiques techniques en
millimètres. Des diamètres manquants ou invalides remettent la valeur forcée à zéro, de
sorte que le cheminement utilise son estimation. Il renvoie les champs de câble configurés
et `diameter_mm` (zéro signifie estimé), et rejette les noms de câble ou d'article inconnus
sans changer l'état.

`list_cable_parts` ne prend aucun paramètre et renvoie les articles de câble disponibles
parmi les articles du projet et le catalogue intégré, triés par numéro et sans doublons.
Les définitions du projet ont la priorité, y compris une modification locale du groupe de
produits. Les lignes comprennent le numéro, le type, la description, le fabricant, les âmes
fournies et la section, et un `diameter_mm` déclaré positif ou null. L'éditeur applique la
même priorité avec sa base de données d'articles configurée.

La fonctionnalité `portable_cables` transporte les inventaires de câbles et les articles
locaux qu'ils référencent dans `Clip.cables`. Le copier/coller et l'insertion de macros
attribuent de nouveaux identifiants de câble et des repères sans collision dans la
structure de destination, en réaffectant de façon cohérente les symboles marqueurs, les
fils, les définitions de connexion et les lignes de définition de câble. Les affectations
d'âmes ne sont conservées que pour les câbles appartenant au clip. Les anciens clips sans
définitions de câble continuent d'effacer les références de fil/d'âme. Les champs de texte
de câble prennent aussi en charge les espaces réservés de macro natifs. Ce comportement est
commun à toutes les interfaces.

Une référence d'article de fonction explicite peut résoudre l'article de câble
correspondant lorsque le même repère a aussi un enregistrement ordinaire de matériel
d'appareil. L'article sélectionné doit correspondre à une affectation réelle ; les
références inconnues restent invalides. Le matériel de câble reste dans l'inventaire des
câbles au lieu d'être dupliqué dans la nomenclature ordinaire des appareils.

Les résultats de connexions physiques peuvent contenir plus d'une fois la même paire
d'extrémités lorsque des âmes de câble séparées ont des chemins dessinés simples et
distincts. Chaque connexion conserve ses propres identifiants de fil et ses propriétés de
câble/d'âme pour les rapports et le cheminement. Un tronçon en cul-de-sac n'est pas traité
comme une connexion complète supplémentaire. Les commandes de connexion existantes et le
registre des rapports exposent ce comportement dans chaque interface.

La commande commune `apply_cable_part` met à jour les références explicites de fonctions
placées qui n'appartenaient qu'à l'article de câble précédent. Les références à un article
d'appareil ordinaire sous le même repère, et les références explicites invalides ou sans
rapport, sont préservées. L'éditeur de câbles utilise la même opération de référence d'âme
pour la sélection dans le catalogue et les modifications directes du numéro d'article. La
longueur et les affectations de conducteurs sont conservées lors de l'application des
données de câble du catalogue.

La fonctionnalité d'hôte `macro_definition_parameters` étend les espaces réservés de macro
natifs aux lettres des définitions de symboles portables, aux libellés/textes de
fonction/propriétés par défaut, aux libellés de broches, aux primitives de texte et aux
lignes littérales des blocs d'attributs. Les clés de symbole, les clés de propriété, les
images encodées et les métadonnées source brutes conservent leur identité. La résolution
opère sur une copie du clip avant l'installation et est commune au bureau, à la CLI et à
MCP. Les importateurs qui convertissent des paramètres de modèles source devraient exiger
cette fonctionnalité, afin que des hôtes plus anciens ne laissent pas des graphiques
statiques incohérents avec les instances résolues.

`insert_macro` accepte des `values` facultatives, un objet associant des noms d'espaces
réservés à des chaînes. Il résout ensemble les champs d'instance et de définition portable
avant le collage ; les espaces réservés inconnus restent littéraux. Des valeurs invalides
qui ne sont pas des chaînes échouent avant toute modification. Omettre le paramètre
préserve le texte de modèle non résolu existant. Cette option est disponible par le
registre commun dans chaque interface.

`macro` peut aussi être une bibliothèque de macros (l'export JSON de l'éditeur) : `name`
choisit la macro, qui peut être omise quand la bibliothèque n'en contient qu'une, et
`variant` l'une de ses variantes (par défaut la première). Une macro de fenêtre est
collée en `x` / `y` et enregistrée comme boîte de macro (`macro_box` de la réponse),
comme lors de son placement dans l'éditeur ; une macro de page est insérée comme nouvelle
page après `page` (`page` de la réponse). `make_macro` renvoie la macro d'éléments d'une
page (`ids`) ou de la page entière avec les définitions de symboles, appareils, câbles et
articles qu'elle utilise, sans modifier le projet.

La fonctionnalité d'hôte `parallel_cable_cores` confirme que les consommateurs de
connexions physiques conservent des chemins d'âmes parallèles distincts tels qu'ils ont été
dessinés. Les importateurs doivent vérifier l'hôte en cours d'exécution ainsi que toute CLI
de vérification séparée avant d'accepter des circuits contenant des âmes de câble
affectées ; un vérificateur plus récent ne peut pas mettre à jour le moteur de rapports
d'un éditeur plus ancien.

La fonctionnalité `page_property_blocks` résout les propriétés de projet/de page dans les
blocs d'attributs de symbole à l'aide de leur contexte de dessin placé. Les autres champs
conservent la sélection de fonction, y compris l'article sélectionné. `page.local_name`, en
lecture seule, renvoie le numéro de page sans son préfixe de section ;
`page.section_pages` compte les pages de la même section (les pages de premier niveau
forment la section zéro). Les deux se mettent à jour après des modifications.

La fonctionnalité `page_template_values` conserve la table `values` d'un modèle de page
lors de son enregistrement, de son échange et de son insertion. Les anciennes tables vides
restent compatibles. La commande commune list_page_templates renvoie ces valeurs par
défaut, et chaque interface les applique par la même opération d'insertion. Les
importateurs devraient vérifier les deux fonctionnalités avant de fournir des cadres source
réutilisables avec des champs de contexte modifiables.

La fonctionnalité `page_frame_fields` ajoute les propriétés calculées
`page.section_last_number`, `page.previous_local_name` et `page.next_local_name`. Le
dernier numéro utilise l'ordre naturel ; les pages adjacentes suivent l'ordre modifiable de
leur section, avec des valeurs vides à chaque extrémité. Pour les feuilles 11 à 23, le
nombre de pages est 13 alors que le dernier numéro est 23. Les insertions, les suppressions
et la renumérotation mettent à jour ces champs. `page.function_designation` et
`page.location_designation` comprennent les signes d'aspect `=` et `+`, y compris les
signes seuls pour un aspect non configuré.
Ces propriétés en lecture seule sont disponibles par le registre de propriétés commun, les
blocs d'attributs de symbole, les espaces réservés de texte libre et les formulaires de
cartouche.


La fonctionnalité d'hôte `function_cable_references` fournit la propriété de fonction
modifiable `function.cable`, qui contient le repère de câble complet pour un marqueur placé.
Renommer le câble par le tableau des câbles ou l'éditeur met à jour ces références, les
repères de marqueurs correspondants, les affectations de fils, les points de raccordement
et les lignes de définition, y compris les options de modèle inactives. Les symboles
d'appareil ordinaires qui partagent un repère restent séparés. Supprimer l'entrée
d'inventaire efface son association explicite de marqueur et ses affectations d'âmes,
retire son chemin et ses définitions d'accessoires propres, et conserve les emplacements
d'extrémité des appareils ordinaires. Le contenu portable de macro/de presse-papiers transporte le câble référencé
et fait correspondre l'association au nouveau repère du câble collé. Utilisez
`set_properties` sur `function:<symbol id>` pour modifier l'association ; les opérations de
registre existantes s'appliquent de la même façon au bureau, à la CLI et à MCP.


Les cellules de repère de câble (`table_set`, tableau `cables`, colonne `Cable`) et le
gestionnaire de câbles utilisent la même opération atomique `ops::rename_project_cable`.
Elle supprime les espaces en trop du repère saisi, valide sa désignation, refuse les
doublons et les modifications de dessins diffusés, et ne met à jour les références qu'après
validation. Le gestionnaire de câbles garde le texte provisoire hors du projet jusqu'à
Enter ou la perte du focus ; Escape annule la saisie provisoire.

Une fonction avec une référence `function.cable` explicite résout son article primaire
sélectionné et affecté par cette entrée de l'inventaire des câbles. Un article de câble
modifié, effacé ou manquant se reflète immédiatement, y compris pour les modifications
directes des propriétés du câble et du tableau. Les sélections d'articles de fonction mises
en cache ne masquent pas cette association. La sélection ordinaire d'articles de fonction
garde ses règles existantes de référence explicite.


La fonctionnalité `cable_property_blocks` résout les lignes de la classe Câble dans les
blocs d'attributs de symbole par rapport à la référence `function.cable` explicite du
symbole. Une cible explicite manquante reste non résolue ; les symboles sans cette
référence conservent l'ancien contexte du câble de même repère. Ce contexte s'applique
aussi aux propriétés de câble placées et est commun au canevas et aux exports. L'éditeur de
symboles propose les propriétés de câble.
Les propriétés placées de la classe Article résolvent l'article de catalogue sélectionné de
la fonction, y compris l'article de câble lié courant et les affectations d'appareil non
primaires.

Les hôtes qui annoncent `placed_wire_labels` conservent `Wire.labels` même lorsque
`hide_labels` supprime les étiquettes automatiques. Chaque disposition contient `kind`
(`Core`, `Cable`, `Number`, `Color` ou `CrossSection`), la fraction de rattachement `along` (0..1 de a à b),
`offset` en mm du dessin, `size`, `anchor`, `angle` et une `color` RVB facultative.
Le texte vient du fil propriétaire courant ; `Color` et `CrossSection` affichent la
valeur résultante, `resulting_color` et `resulting_cross_section` de `get_page` : celle
du fil, sinon celle définie sur un autre fil de son tronçon, sinon pour un conducteur de
câble celle tirée du câble et de la désignation du conducteur, sinon celle du potentiel,
sinon les valeurs par défaut des fils (PE ne prend jamais la couleur par défaut, et un
potentiel défini sans couleur ne se replie pas sur les valeurs par défaut). Les hôtes qui
annoncent `wire_cross_section_labels` connaissent le type `CrossSection` et dessinent
ces valeurs résultantes ; les hôtes sans cette fonction ne peuvent pas charger un projet
avec ce type. Un type inconnu par ailleurs se charge comme `Unknown` sans rien dessiner. `update_wire` accepte
`labels: {"items": [...]}` pour remplacer les dispositions, ou un tableau items vide pour
les retirer. Des dispositions invalides rejettent toute la commande. Les étiquettes suivent
leur fil pendant l'édition et sont redistribuées une fois lorsque le routage crée de
nouveaux segments.

Les marqueurs d'âme non rattachés peuvent conserver un texte modifiable indépendant dans
les propriétés indexées `function.cable_core[1]` à `[64]`. Les importateurs devraient
utiliser les étiquettes de fil placées pour les marqueurs qui référencent un fil physique
réel, afin que les modifications de l'âme du fil changent automatiquement le texte affiché.

`rename_symbol_device` accepte un `id` de symbole placé et `new_tag`. Une référence
`function.cable` explicite correspondant à son repère affiché sélectionne l'inventaire des
câbles ; les appareils ordinaires de même repère restent indépendants. Les cibles de câble
manquantes, les repères de câble en double et les références de dessins diffusés rejettent
l'opération. Le renommage de la fonction sélectionnée dans l'éditeur utilise la même
opération. `rename_device` suit l'inventaire des câbles lorsqu'aucune identité d'appareil
ordinaire ne partage ce repère. Les références de propriétaire de matériel ne suivent les
modifications de câble que tant que l'ancien repère n'a pas d'identité d'appareil ordinaire.
Renommer un appareil ou un câble peut conserver un préfixe importé inchangé contenant des
espaces ; le nouveau nom final de l'appareil suit toujours les règles normales de
validation des repères.

Une modification de repère a deux portées (issue #1132). `update_symbol` avec `tag`
change l'appareil de cette fonction seulement : elle quitte son appareil et rejoint
l'appareil du nouveau repère, créé s'il manque, avec ce qui est défini sur elle
(propriétés, points de connexion, placements supplémentaires et, comme fonction
principale, les articles de l'appareil et son emplacement dans l'implantation). Un
appareil resté sans fonction est supprimé dans la même étape d'annulation ; un appareil
dont la seule fonction passe à un repère libre est renommé et garde son ID. Rejoindre un
appareil existant est une étape d'annulation, et les contrôles signalent ce qui ne
convient pas (deux fonctions principales, fonctions auxiliaires sans fonction
principale). `rename_device` et `rename_symbol_device` renomment l'appareil : chaque
fonction, article, emplacement dans l'implantation et extrémité de câble le suit.

`delete_device` accepte le repère `tag` d'un appareil et le supprime de tout le projet :
ses fonctions sur toutes les pages, ses emplacements dans l'implantation et ses données
d'appareil. Les pages qui ne peuvent pas être modifiées gardent leurs fonctions (`kept`).
Supprimer entièrement dans l'éditeur (Ctrl+Delete) utilise la même opération ; une borne
sélectionnée y est supprimée seule.

### Orientation explicite dans l'armoire

Les hôtes qui annoncent `explicit_panel_rotations` préservent les valeurs numériques
facultatives 0, 90, 180 et 270 de `PanelItem.rotation` (dans le sens horaire dans le plan de
la face). Les multiples négatifs de 90 sont acceptés et normalisés. Les valeurs manquantes
préservent l'ancienne déduction à partir des dimensions ; un zéro explicite supprime cette
déduction. Les `x`, `y`, `w`, `h` enregistrés restent l'empreinte déjà orientée. Les
importateurs ne doivent pas faire pivoter ces dimensions une seconde fois. Les graphiques,
les maillages, les positions et les directions de sortie des points de raccordement, les
accessoires de montage et les plans de perçage exacts suivent l'angle.

`set_panel_item(rotation: ...)` change l'orientation sans déplacer ni redimensionner
l'empreinte. `infer_rotation: true` efface l'angle explicite ; fournir les deux est une
erreur. Les interrogations d'éléments renvoient `rotation` et `effective_rotation`.
`arrange_panel_items(action: "rotate")` fait tourner les éléments sélectionnés de 90 degrés
autour de leur centre et échange largeur et hauteur, comme l'action Pivoter de l'éditeur.

Les paramètres booléens facultatifs proposent dans l'éditeur Utiliser la valeur par défaut
du plugin, Activé et Désactivé. Le premier omet l'argument, de sorte que les plugins
externes conservent leurs valeurs par défaut documentées ; un false explicite reste
distinct de l'omission dans chaque interface.

### Révisions des définitions de symboles

`merge_symbol_definitions` accepte `definitions: {"items": [<UserSymbol>, ...]}`.
Le lot complet est désérialisé et validé avant toute modification. Il renvoie
`keys`, une clé résolue par entrée dans l'ordre de la source, et `added`, le nombre de
nouvelles définitions. Les définitions typées identiques réutilisent leur clé existante. Les
conflits essaient `<original>_import_1`, `_import_2`, et ainsi de suite, en réutilisant une
révision existante égale. Les définitions existantes et les instances des pages restent
inchangées. Deux entrées partageant une clé d'origine peuvent renvoyer des clés de révision
différentes ; les importateurs devraient donc faire correspondre les références à
l'intérieur de chaque clip entrant plutôt que de construire une seule table globale des
clés d'origine.

L'éditeur, la CLI, MCP et les plugins externes utilisent tous la même commande enregistrée.
Le typage natif normalise les champs par défaut et la précision numérique avant la
comparaison ; les importateurs devraient utiliser cette opération au lieu de comparer des
objets JSON bruts enregistrés. C'est la même opération de base que celle utilisée pour
coller des définitions de macros portables.

### Cadres dessinés par l'auteur

Les hôtes qui annoncent `plot_frame_artwork` acceptent `forms.frames[].artwork`, un tableau
de primitives de dessin de symbole en millimètres du papier. Un dessin non vide remplace la
bordure et le cartouche générés ; `visible` commande le dessin complet du cadre.
Les blocs de propriétés résolvent les propriétés actuelles du projet et de la page pour
chaque page qui l'utilise.
Le dessin appartient au cadre réutilisable et n'est pas un contenu de circuit sélectionnable. Les primitives qui ont une `color` (chemins, cercles, textes, blocs de propriétés : un logo en couleur) la gardent ; les autres sont dessinées dans la couleur du cadre.
La commande commune `set_frame` accepte un `artwork: {"items": [...]}` JSON facultatif ; un tableau items vide
rétablit le cadre généré. `list_frames` comprend le dessin. Le canevas, l'aperçu du cadre
et les exports utilisent le même moteur de rendu. Les fichiers de projet plus anciens
gardent les cadres générés.
Les textes du dessin remplissent les champs des cartouches et `{frame.column}` /
`{frame.row}` (la colonne et la ligne au niveau du texte). Les hôtes qui annoncent
`plot_frame_numbering` acceptent `forms.frames[].column_numbering` : `"page"` (omis), `"project"` ou `{"structure": "Function"}` (un aspect : les colonnes
se suivent sur les pages qui ont les mêmes identifiants de cet aspect et des aspects
au-dessus) ; `set_frame` et `list_frames` le prennent et le donnent sous la forme `page`,
`project` ou la clé d'un aspect (`function`, `location` …). Le champ est facultatif ;
`API_VERSION` ne change pas.

### Images de cartouche et styles de texte

Les hôtes qui annoncent `title_block_images` acceptent des éléments `Image` dans les
cartouches (`forms.title_blocks[].items`) et dans les formulaires de rapport dessinés
(`layout.header`, `layout.row`) :
`{"type": "Image", "a": {…}, "b": {…}, "picture": {"file": {"name", "data"}, "px": [w, h]}}`
avec un PNG ou un JPEG en base64 ajusté dans le rectangle `a`..`b` en gardant ses
proportions. Sans `picture`, l'élément montre `info.logo` (même forme que `picture`), le
logo du projet que la page de garde montre aussi : au-dessus du nom du projet, ou ajusté
dans `info.cover_logo` (`x`, `y`, `width`, `height` en mm depuis le coin supérieur gauche
de la zone de dessin ; commande `set_cover_logo`). Les éléments `Text` prennent `bold`,
`italic`, `angle` (degrés, dans le sens antihoraire) et `width_factor` (0,1 … 10, omis : 1)
facultatifs. Les espaces réservés
`{page.previous}`, `{page.next}` et
`{rev.N.name|date|author|description}` (N-ième dernière révision diffusée) sont remplis
comme les autres. Les commandes communes `list_title_blocks`, `set_title_block` (éléments
sous la forme `items: {"items": [...]}`), `rename_title_block` (les pages, modèles de page, cadres et types de page qui ont
choisi le cartouche suivent), `delete_title_block` (ils reçoivent celui par
défaut), `set_default_title_block`,
`title_block_from_dxf` (lu dans le `content` d'un dessin DXF) et `set_page`
(`title_block`) les modifient ; la ligne de commande ajoute `add_title_block_image` et
`set_project_info` (`logo`) pour les fichiers d'image et `title_block_from_file` pour un
cartouche lu dans un fichier DXF ou DWG.

### Conditions, styles, codes QR et tampons des formulaires

Les hôtes qui annoncent `form_customization` acceptent ces champs supplémentaires de
`forms` (tous facultatifs, les fichiers et plugins plus anciens les omettent) :

- Chaque élément d'un cartouche ou d'un formulaire dessiné prend `show: {"filled": "…",
  "page_types": [...]}` : il n'est dessiné que lorsque `filled` (avec des espaces réservés)
  n'est pas vide et seulement sur les pages des types donnés (`schematic`, `cover`,
  `report`, `mounting`, `drilling`, `overview`, `graphic`, `document`). `Line`, `Rect` et `Text`
  prennent `color: [r, g, b]`, `Line` et `Rect` `dashed`.
  `{"type": "Qr", "a": {…}, "size": mm, "text": "…"}` dessine un code QR (mode octets,
  niveau M) du texte rempli.
- `forms.page_type_title_blocks` associe des types de page à des noms de cartouche et
  `forms.frames[].title_block` nomme le cartouche d'un cadre. Une page utilise son propre
  cartouche, sinon celui de son type, de son cadre, celui par défaut du projet, Standard.
  `forms.frames[].title_height` est la hauteur que le cadre réserve à son cartouche, en
  mm pour un cadre de 400 mm de large (absente ou 0 : 32 mm), p. ex. 16 pour un
  cartouche d'une seule ligne.
  `forms.frames[].margin_y` est la distance du cadre aux bords supérieur et inférieur du
  papier (absente : `margin`, alors la distance de tous les côtés) ; `right_strip` et
  `bottom_strip` répètent les repères de lignes à droite de la zone de dessin et les
  repères de colonnes en dessous (absents : false). `set_frame` n'enregistre pas de
  `margin_y` pour null ou la valeur de `margin`, et `list_frames` donne null pour un cadre
  qui n'en a pas.
- `forms.stamp` (`draft`, `review`, `approved`, `released`, `size`, `angle`, `color`)
  est un texte dessiné en travers de chaque page selon l'état du flux de révision ; les
  espaces réservés `{rev.status}`, `{rev.approved_by}`, `{rev.approved_date}` et
  `{rev.N.approved_by|approved_date}` donnent l'état et qui a approuvé une révision.
- Les formulaires de rapport prennent `totals` (colonnes additionnées sous la dernière
  ligne), `hide_sums` (omet les sommes que le rapport calcule lui-même, les prix de la
  nomenclature par devise ; sinon un formulaire les reprend dans sa ligne de total à la
  place des lignes de somme du rapport), `shade_rows` et `align` (`{column: "Left" | "Center" | "Right"}`) ; les pages de
  rapport figées les gardent dans `totals`, `shade_rows` et `align` de leur tableau.

Commandes : `set_stamp`, `set_default_title_block` (`page_type`), `set_frame`
(`title_block`, `title_height`, `margin_y`, `right_strip`, `bottom_strip`) ; `set_title_block` prend les nouveaux champs d'élément. La bibliothèque de
formulaires (fichier et bibliothèque `forms` du serveur d'articles, `GET` /
`PUT /api/v1/libraries/forms`) porte aussi `frames` ; la ligne de commande la charge et la
publie avec `parts_company_forms` (avec `publish`).

### Champs de renvois de fonction dynamiques

Les hôtes qui annoncent `function_cross_references` résolvent la propriété en lecture seule
`function.cross_references` à partir de l'index natif courant des appareils/interruptions
et des paramètres de renvois. Les lignes de blocs de propriétés conservent le placement et
la disposition définis par l'auteur tandis que leur texte suit les pages et sections
renommées et les cibles d'appareil modifiées.
Leurs liens par ligne vers la page cible survivent à l'export PDF ; le texte du canevas et
du SVG utilise le même résolveur. Un champ explicite remplace
le texte de renvoi automatique ; les symboles ordinaires conservent les annotations
automatiques.
Les aperçus de bibliothèque/fantômes sans contexte de projet laissent vide la ligne de
renvoi.

La commande commune `list_cross_references` renvoie pour chaque fonction `id`, `page`,
`tag`, le `text` multiligne et les `references` (`text`, page cible `page`, null pour les cibles
manquantes, et `id`, le symbole vers lequel il mène, null pour un appareil fluidique lié). Une
fonction dessinée plusieurs fois liste ses placements supplémentaires après les autres fonctions,
par type de représentation (un de chaque avec `first_only`) ; un placement renvoie à sa fonction. Les filtres facultatifs `id` et `page` utilisent les identifiants de symbole
natifs et les noms de page.
La propriété est aussi disponible par `get_properties` et les sélecteurs de propriétés ;
`set_properties` rejette les tentatives de figer sa valeur calculée.


### Chemins de propriétés et requêtes

Un chemin de propriété désigne une propriété d'un objet : `device.rated_power` (nom complet), `rated_power` (nom court dans le genre de l'objet), `device.supplementary[2]` (indice) ou `device.part.manufacturer` (sauts `.part.` et `.device.` vers l'article ou l'appareil associé). Une relation absente n'a pas de valeur ; un nom qu'aucune propriété ne porte est une erreur.

`query_property` renvoie les objets d'un `kind` (par défaut : le premier nom du `path`) dont la propriété a une valeur ou satisfait `compare` : un opérateur (`=`, `!=`, `<`, `<=`, `>`, `>=`, `~` pour contient) et une valeur lue dans le type de la propriété. Une grandeur accepte une unité de son groupe (`> 5 kW` ; sans unité, l'unité de base SI) et est comparée en SI ; une unité d'un autre groupe est une erreur.

```json
{"path": "device.drive_power", "compare": "> 5 kW", "kind": "device"}
```

Chaque résultat a `object` (comme `get_properties` le lit), `title` et `value`. `define_property` accepte aussi `id` (modifier cette propriété), `kinds` (classes d'objet séparées par des virgules), `unit_group` (p. ex. `power`), `bounds` (`min..max`) et `pattern`, ainsi que le type `quantity` ; `list_property_definitions` montre `id`, `kinds` et `unit_group` ; `rename_property` donne une nouvelle clé à une propriété utilisateur et conserve son `id`, ses valeurs et ses placements. Les ID des propriétés s'écrivent `"client.counter"` (format 2026.12.21) : `list_property_definitions` montre aussi `id_text`, l'ID sous cette forme (`"0.65536"`), et `rename_property` l'accepte comme `property` ; `id` reste le nombre entier de l'ID (une propriété personnalisée du client `c` qui avait le numéro `(c + 1) × 65536 + k` a désormais celui de `"c.(65536 + k)"`, le même nombre pour le client 0). Les ajouts sont rétrocompatibles ; `API_VERSION` ne change pas. Ajout ultérieur : `define_property` accepte `overrides` (les niveaux auxquels une valeur peut être définie, séparés par des virgules : `project`, `function`, `object` ; tous par défaut, `library` pour aucun), `set_properties` et `define_function` refusent une valeur à un niveau non autorisé, `set_project_defaults` définit des valeurs pour tout le projet (le niveau entre la pièce et la valeur par défaut de la définition ; `get_properties` indique `origin` `project` et `overridden`), et `reset_property` supprime la valeur d un objet pour que la valeur héritée s affiche de nouveau. Une valeur à un niveau que la définition n'autorise plus reste dans le projet mais ne s'applique plus, jusqu'à ce que le niveau soit de nouveau autorisé ; `get_properties` indique les niveaux autorisés `levels` et la valeur héritée `inherited` (celle affichée sans la valeur propre de l'objet) de chaque propriété, et avec `unapplied` la valeur propre de l'objet conservée à un niveau que la définition n'autorise plus (`reset_property` la supprime). Propriétés de bloc : `define_property` accepte `format` (le texte d'un format qui calcule la valeur, dans le langage de formats ; une nouvelle définition sans `format` garde le format, un texte vide le supprime), `list_property_definitions` l'indique, `get_properties` indique `error` là où un format échoue (la valeur est alors `#ERR`), et la commande `eval_format` (`object`, `text`) donne la valeur comme `text`, son `type`, les `steps` utilisés, les propriétés lues `reads` et les `errors`. La commande `check_format` (`text`, `class` de la propriété, `device` par défaut) vérifie le texte d'un format sans l'évaluer : `ok`, les `errors` (une erreur de syntaxe avec sa position, un nom qu'aucune propriété n'a), les propriétés lues `reads` et son `cost`, les étapes estimées (le chemin le plus long dans le format compilé, un chemin qui traverse un ensemble compte avec la taille que l'ensemble peut avoir dans le projet) ; `expensive` dit que le coût dépasse la `limit` de 2000 étapes, ce que la vérification `expensive_formats` signale pour les formats des définitions de propriétés. Chaque format s'exécute compilé et son programme est gardé selon le texte lié. Une valeur posée à un niveau de remplacement que la définition autorise l'emporte sur le format ; sans un tel niveau (`overrides` `library`), `set_properties` la refuse. Les formats qui se lisent entre eux partagent un budget de 10000 étapes et ne s'imbriquent pas au-delà de 16 niveaux ; un cycle donne une erreur à chaque propriété qui en fait partie. Expressions régulières et tables de remplacement : les formats ont `regex_match`, `regex_find`, `regex_find_all`, `regex_replace`, `regex_split` et `regex_captures` (y compris les motifs avec références arrière et assertions de contexte ; un motif qui revient en arrière au-delà des étapes restantes donne l'erreur d'un format qui dépasse son budget) et `replace(value, table)`. Les commandes `define_replacement_table` (`name`, `entries` comme objet de valeurs et des textes qui les remplacent, `level` `project` ou `global`, `fallback`) et `remove_replacement_table` (`name`, `level`) gèrent les tables : les tables globales sont exportées et importées avec la bibliothèque de propriétés, celles du projet ne le sont pas. Une table qu'un format nomme ne peut pas être supprimée tant qu'elle est la dernière de son nom, et `check_format` signale un format qui nomme une table qu'aucun niveau n'a. Les ajouts sont rétrocompatibles. Ajouts aux formats : les fonctions d'adresse `address_byte`, `address_bit`, `address_add(a, bits[, startbit, bitsize])`, `address_byte_add`, `address_word_add` et `address_next_even_byte` travaillent sur des adresses d'automate écrites `octet.bit` (`2.3`, aussi après un opérande comme `I0.6` ou `%IX1.7`, que le résultat conserve ; un nombre seulement s'il est entier ; le résultat est une adresse sous forme de texte), `error(text)` termine un format par une valeur d'erreur (`#ERR`, le texte comme erreur de la propriété : son info-bulle dans le panneau des propriétés et `error` dans `get_properties` ; `on_error` l'intercepte), et la commande `freeze_property` (`object`, `keys`) écrit la valeur que calcule le format d'une propriété comme valeur propre de l'objet, en une étape d'annulation, là où la définition autorise une valeur propre sur un objet et où aucune valeur de l'objet ou du projet ne l'emporte sur le format (`reset_property` rétablit le format). Les ajouts sont rétrocompatibles. `define_function` prend `through`, les paires de points de connexion que le courant traverse (`1:2 3:4 5:6 N:N'`, séparées par des espaces, des virgules ou des points-virgules ; une paire qui n'est pas faite de deux repères joints par un seul `:` est refusée), et les définitions de fonction que liste `list_function_definitions` et que renvoie `define_function` l'indiquent ; une valeur vide n'en déclare aucune. Une paire qui nomme un point de connexion que n'ont pas les repères de la définition, sinon son symbole, est refusée (un point de connexion sans repère ne peut pas être nommé : la définition a alors besoin de ses propres repères), de même qu'une paire d'un seul point, un point dans deux paires et les paires d'une définition dont le modèle de fonction n'est ni un appareil de mesure ni une fonction générique (les paires qu'elle a déjà restent, inutilisées, jusqu'à ce que son modèle laisse de nouveau passer le courant). Sans `through`, une définition garde les paires de sa base, aussi celles qui ne vont plus ; un appel qui fixe `symbol` ou `pins` abandonne celles-ci (n'en déclare aucune) et refuse les paires données dans `through` qui ne vont pas ; les paires qui sont celles de la définition intégrée du symbole de la base suivent un nouveau symbole qui a ses propres paires intégrées ou de nouveaux points de connexion. `through_inherited` vaut `true` pour une définition d'appareil de mesure ou générique sans paires propres (une définition intégrée autre que les compteurs d'énergie `fn.energy_meter` et `fn.energy_meter_ct`, qui ont leurs propres paires, une copie de celle-ci, ou une définition enregistrée avant qu'elle déclare des paires ; elle continue d'hériter quand son symbole ou ses points de connexion changent) : elle prend celles de la définition intégrée du symbole sur lequel elle est placée, qui nomment les points de connexion par les étiquettes de ce symbole, quels que soient les repères de la définition, et `through` montre celles de son propre symbole. Des paires propres nomment les repères de la définition : quand les repères sont écrits dans un autre ordre, il faut écrire les paires de nouveau. Les compteurs sur transformateurs (`kwh3_ct`) ont leur propre définition intégrée, `fn.energy_meter_ct`. Les ajouts sont rétrocompatibles. Validation : `set_properties` et `set_project_defaults` refusent une valeur hors des `bounds` de sa définition (une grandeur comparée en SI) et une valeur qui ne correspond pas entièrement à son `pattern` ; `define_property` refuse un `pattern` qui n'est pas une expression régulière et prend `protection` (`none`, `read_only` : seuls les imports, scripts et plugins modifient les valeurs, l'éditeur les montre non modifiables ; `locked` : toute modification d'une valeur est refusée ; une redéfinition sans ce paramètre garde la protection), que `list_property_definitions` montre. Les ajouts sont rétrocompatibles. Protection : la commande `set_protection` (`object` : `page:<name>`, `function:<id>` ou `device:<tag>` ; `off` ; `source` `manual` ou `automatic`) protège une page, une fonction ou un appareil, ou retire sa protection ; une commande ou une modification qui modifie ou supprime une page protégée (avec ce qu'elle contient) ou une fonction protégée, modifie les articles d'un appareil protégé ou supprime une de ses fonctions est refusée avec la raison et ne change rien ; seule `set_protection` modifie les protections, et une `automatic` ne retire jamais une protection `manual`. L'ajout est rétrocompatible. `define_function` prend `residual_release` (un disjoncteur avec déclencheur différentiel, un RCBO ; refusé pour une définition qui n'est pas un disjoncteur ; sans cela, comme le prévoit la définition intégrée de son symbole), et les définitions de fonction que `list_function_definitions` liste et que `define_function` renvoie l'affichent. L'ajout est rétrocompatible. La vérification `values_at_disallowed_levels` liste, par propriété et par niveau, les valeurs conservées à un niveau que la définition d'une propriété utilisateur n'autorise plus (feuille de route 2.14) ; sa correction rapide, la commande `remove_disallowed_values`, les supprime en une seule étape d'annulation et renvoie `removed` et `values` (`key`, `level`, `count`). L'ajout est rétrocompatible.

Régions (feuille de route 2.37) : le plugin intégré `regions` a les commandes `add_region` (`page`, `points`, `name`, `kind`, les six aspects, `values`), `update_region`, `delete_region`, `list_regions` et `get_regions_at` (`x` et `y` ou `symbol`). `define_property` prend `inherit_from_region` : un objet sans valeur propre prend la valeur de la région la plus intérieure autour de lui qui en a une. Omis, une redéfinition garde l'indicateur ; demandé, il est refusé pour les classes autres qu'appareil, fonction, borne et point de raccordement d'automate, pour un format et pour une définition qui n'autorise aucune valeur par objet, et une redéfinition qui le garde là où il ne peut plus s'appliquer l'abandonne. `list_property_definitions` affiche `inherit_from_region`, `get_properties` affiche `origin` `region`, et `get_page` liste les `regions` de la page. Une valeur vide dans `values` supprime toujours la valeur ; un tableau ou un objet comme valeur est refusé. `points` peut répéter le premier sommet à la fin (il est omis) ; un sommet à plus de 1000000 mm de l'origine est refusé. `assign_model_option` omet les régions (elles suivent leur page) et répond avec `skipped_regions` et une `note`. Les ajouts sont rétrocompatibles ; `API_VERSION` est inchangé.

Mots manquants (feuille de route 2.35) : le plugin intégré `languages` a la commande `missing_words` (`language` facultatif) : pour chaque langue cible du projet (ou celle donnée) `language` et `words`, les lignes distinctes des textes du projet sans traduction, chacune avec ses `places` (`kind` : `project`, `page`, `symbol`, `text`, `device`, `cable`, `plc_card`, `harness`, `potential`, `pct_loop` ou `revision` ; `page` ; `object`, son id ou son repère ; `field`). `define_property` prend `translate` : les valeurs d'une propriété texte ou texte multiligne sont des textes dans la langue source, que le dictionnaire traduit dans les sorties d'une autre langue et que `missing_words` liste. Le demander pour un autre type est refusé, une redéfinition sans lui garde l'indicateur, et une définition passée à un autre type le perd. `list_property_definitions` affiche `translate`. Le contrôle `translations` déclare ce qu'il lit. Les ajouts sont rétrocompatibles ; `API_VERSION` est inchangée.

Dictionnaire système (feuille de route 3.11) : un dictionnaire partagé par tous les projets d'un ordinateur, au format CSV de l'export du dictionnaire (première colonne la ligne source, une colonne par code de langue, points-virgules ou tabulations), dans le fichier que nomme `OPENECRAFT_DICTIONARY`, sinon `dictionary.csv` dans le dossier de données de l'éditeur ; l'éditeur et la ligne de commande le lisent au démarrage. `OPENECRAFT_DICTIONARY` doit nommer un chemin absolu ; une écriture remplace le fichier en entier par un renommage, de sorte qu'un programme qui le lit au même moment voit l'ancien ou le nouveau dictionnaire. Le code de langue en tête de la première colonne reste avec chaque ligne (`import_system_dictionary` compte des lignes dans `imported`) : une ligne que le dictionnaire a dans une autre langue et pas dans la langue source du projet ne reçoit aucune traduction. Il ne modifie aucun projet de lui-même : `missing_words` donne à chaque ligne la traduction qu'il en a dans `system` (un code avec région, `de-de`, sert `de` et inversement), et la commande `take_system_translations` de `languages` les copie dans le dictionnaire du projet en une seule étape d'annulation (`taken`). Les outils de ligne de commande `import_system_dictionary` (`path` ou `csv`, `file` facultatif) y ajoutent les traductions d'un CSV, les nouvelles l'emportant, et `system_dictionary` (`file` facultatif) affiche son `file`, ses `entries` et ses `languages` ; le serveur MCP de l'éditeur laisse les deux au serveur sans interface. Les ajouts sont rétrocompatibles ; `API_VERSION` est inchangée.

Traduction automatique (feuille de route 4.13) : la commande `fill_translations` de `languages` (`language`, `translations` : un objet de ligne source et traduction) reprend les traductions d'une machine, un agent MCP qui a lu `missing_words` ou un service de traduction, dans le dictionnaire du projet en une seule étape d'annulation (`filled`, `skipped`). Elle ne remplit que les lignes sans traduction dans cette langue : une traduction faite par une personne reste. Les traductions remplies sont marquées comme automatiques jusqu'à ce qu'une personne les définisse à nouveau (`set_translation`, un import CSV, le dictionnaire système ou le volet Langues, qui les montre dans la couleur d'avertissement). `list_dictionary` donne à chaque ligne les langues de ses traductions automatiques dans `machine` et prend `machine` (un code de langue) pour ne lister que ces lignes. Le fichier du projet garde les marques dans `machine` de `data/languages.json`, omis s'il n'y en a pas. Les ajouts sont rétrocompatibles ; `API_VERSION` est inchangée.

Traducteurs (feuille de route 4.13) : `reg.translator(name, title, help, |lines, source, target| …)` ajoute une traduction automatique des textes du projet qui répond une traduction par ligne (`None` : aucune) ; un plugin externe la liste sous `translators` de `describe` et répond à la requête `translate`. La commande `machine_translate` de `languages` (`language`, `translator` facultatif : le premier si vide) lui envoie les lignes sans traduction dans cette langue et reprend ses réponses comme `fill_translations`, en une étape d'annulation (`filled`, `skipped`, `translator`). Le volet Langues de l'éditeur a un bouton *Traduction automatique* pour chaque langue cible quand un plugin propose un traducteur, et l'exécute à côté de la fenêtre. Un traducteur ne reçoit que les lignes et les codes de langue et ne s'exécute que sur une telle commande ou un tel clic ; un service qu'il appelle garde son adresse et sa clé dans les paramètres de son plugin, jamais dans le projet. Les ajouts sont rétrocompatibles ; `API_VERSION` reste inchangé.

Suggestions à la saisie (feuille de route 4.13) : la commande `suggest_translations` de `languages` (`text`, `limit` facultatif, 10 par défaut) liste les lignes des dictionnaires du projet et du système qui contiennent le texte, sans tenir compte de la casse, et ont une traduction dans une langue cible : celles qui commencent par lui d'abord. Chacune a `text`, `translations` (code de langue vers traduction, celle du projet avant celle du système) et `system` (vrai pour une ligne que seul le dictionnaire système a). Le texte de fonction, la description de page et les textes libres de l'éditeur les proposent dans une fenêtre contextuelle sous le champ pendant la saisie ; en choisir une définit le texte et copie dans le dictionnaire du projet les traductions qu'il n'a pas, en une étape d'annulation. Seuls les dictionnaires sont lus : rien ne quitte l'ordinateur pendant la saisie. Les ajouts sont rétrocompatibles ; `API_VERSION` est inchangée.

Textes de propriétés placés : la commande `remove_placed_property` (`id`, `key`) du plugin intégré `properties` supprime le texte de la clé, chaque copie de celle-ci, et répond avec `removed` et `placed` ; une clé non placée sur le symbole et une clé à laquelle un autre texte du symbole est ancré sont refusées. `get_page` liste les `placed_properties` de chaque symbole : `key`, `dx`, `dy`, `size`, `hidden` et `dock_to`. `place_property` et `remove_placed_property` ignorent les espaces autour de `key`. Les ajouts sont rétrocompatibles ; `API_VERSION` est inchangé.

Placements supplémentaires : un symbole qui montre une fonction dessinée ailleurs (feuille de route 2.19) a dans `get_page` `placement_of`, l'identifiant du symbole de cette fonction ; ses `label` et `function_text` sont ceux de la fonction. `update_symbol` avec `label` ou `function_text` et les commandes de propriétés modifient la fonction, et sont refusées là où elle est dessinée sur une page validée.

Opérations sur les placements (feuille de route 2.19) : le plugin intégré `drawing` a cinq commandes pour les symboles d'un appareil. `id` est l'identifiant d'un symbole ; `list_placements` donne aussi pour chaque symbole `function`, l'identifiant du symbole qui porte sa fonction, et `main`, qui dit si cette fonction est la fonction principale de l'appareil ou pourrait l'être. `place_function` (`id`, `page`, `symbol`, `x`, `y`, en option `rotation` et `mirror`) dessine une fois de plus la fonction de `id`, une fonction ou l'un de ses placements. Le nouveau symbole est un placement supplémentaire et doit être un symbole unifilaire ou de vue d'ensemble ; sur une page de vue d'ensemble, tout symbole convient sauf un symbole P&ID. Une fonction dessinée seulement en unifilaire prend son symbole multifilaire sur une page de schéma : le nouveau symbole est alors la fonction et l'ancien son placement, et la réponse l'indique dans `function_moved` (`from`, `to`). La commande le refuse lorsqu'un autre symbole porte la fonction principale de l'appareil (une fonction auxiliaire le reste à côté), lorsque la seule fonction principale deviendrait un contact, et pour un symbole P&ID. `move_placement` (`id`, `x`, `y`, en option `page`) déplace un symbole, aussi vers une autre page ; il garde son identifiant, son repère et ses liens, et les fils de la page qu'il quitte y restent. Les deux refusent une page graphique, un type de représentation qui n'est pas actif et un deuxième placement d'un type autre que `overview` ; `move_placement` refuse aussi de mettre la fonction elle-même sur une page de vue d'ensemble, sauf si son symbole est un symbole de vue d'ensemble, ainsi que la seule fonction principale d'un appareil, dessinée en unifilaire. `replace_symbol` (`id`, `symbol`) échange le symbole contre un autre ayant le même nombre de points de connexion et refuse un autre nombre, que `update_symbol` accepte ; avec les deux, un placement supplémentaire le reste. Un échange qui change le type de représentation est contrôlé comme un déplacement et refusé s'il laisse l'appareil sans fonction principale. Ces trois commandes répondent avec le symbole, sa `page` et son type de représentation (`type`), les deux premières aussi avec `wires_cut` quand le symbole a été inséré dans des fils. `remove_placement` (`id`) retire un symbole et répond avec `removed`, `tag` et `function`, le symbole qui porte maintenant la fonction, ou `null` quand la fonction a disparu avec son seul symbole. Elle refuse le seul placement de la fonction principale ; une vue d'ensemble ou un élément de l'implantation d'armoire ne compte pas comme un autre. `set_main_function` (`id`) fait de la fonction la fonction principale de son appareil : les autres symboles d'une fonction principale de celui-ci deviennent des fonctions auxiliaires. Elle répond avec `tag`, `main` et `auxiliary` (leurs identifiants), et refuse une fonction qui n'est dans aucune représentation pouvant porter la fonction principale et, à côté d'autres fonctions, un symbole qui ne dessine pas de fonction principale, comme un contact. Un appareil auquel il ne reste que des fonctions auxiliaires (sa fonction principale supprimée ou dotée d'un autre repère, une copie) reçoit la première comme fonction principale. Les cinq refusent un symbole qui n'appartient à aucun appareil, un rail, une goulotte ou un autre élément de l'implantation d'armoire qui n'est pas un appareil et une modification sur une page validée. Le type de représentation découle de la page et du symbole. Le réglage de projet `project.active_representation_types` liste les types actifs, leurs clés séparées par des virgules (`multi_line`, `single_line`, `overview`, `pid`, `fluid`, … ; vide : tous), et refuse une clé inconnue ; le contrôle `representation_types` avertit des symboles d'appareils dessinés dans un autre type. Quand une fonction passe à un autre symbole, par `remove_placement`, `place_function` ou la suppression de son symbole, ce symbole avec son propre identifiant est désormais la fonction : lisez l'identifiant dans la réponse ou de nouveau dans `list_placements`. Les ajouts sont rétrocompatibles ; `API_VERSION` est inchangée. `link_placement` (`id`, `function`) fait du symbole `id` un placement supplémentaire de la fonction `function` de son appareil dessinée ailleurs : un symbole unifilaire ou de vue d'ensemble, ou un dessin multifilaire sur une page de schéma avec le même genre de fonction et les mêmes désignations de points de connexion, qui devient sa référence croisée de paire (type `pair_cross_reference`, comme dans EPLAN). Une référence croisée de paire n'a pas de fils : `link_placement` refuse un dessin câblé et nomme ses points de connexion câblés. La fonction câblée et sa référence croisée de paire renvoient l'une à l'autre, et la fonction principale de l'appareil ne liste plus cette fonction. Avec `function` 0, le symbole redevient une fonction à part entière. Il répond avec `id`, `function` et le type de représentation (`type`). La vérification du projet signale les désignations de points de connexion d'un appareil utilisées par deux de ses fonctions dessinées de la même manière et propose `link_placement` comme correction rapide.

Placements dans l'implantation d'armoire (feuille de route 2.19) : un élément d'un appareil entier est le placement `panel_2d` de la fonction principale de son appareil. `list_placements` donne aussi `function` et `main` pour lui ; `function` est `null` pour une borne ou un article placés seuls et pour un appareil sans fonction principale. Rien n'est enregistré pour cela : après `set_main_function`, l'élément appartient à la nouvelle fonction principale, et `rename_device` renomme l'élément avec l'appareil. `place_function` avec `enclosure` (`face` en option) au lieu de `page` et `symbol` y place l'appareil de la fonction principale `id` (`id` peut aussi être l'élément d'un appareil entier dans l'implantation d'armoire : il représente sa fonction), avec l'article et la taille tirés de ses articles, et répond avec l'élément, son `enclosure`, son `type` et sa `function`. Elle refuse une fonction qui n'est pas la principale, un appareil déjà présent dans l'implantation d'armoire (aussi avec son groupe d'appareils ou son distributeur), un local, ainsi que `page`, `symbol`, `rotation` ou `mirror` à côté de `enclosure`. `remove_placement` retire l'élément `id` d'un appareil de l'implantation d'armoire ; ce qui est monté dessus reste. Sa `function` est la fonction que l'élément montrait et qui reste dans le schéma, ou `null` là où `list_placements` donne `null`. `move_placement`, `set_main_function` et `replace_symbol` refusent un élément de l'implantation d'armoire : `set_panel_item` le déplace. Les ajouts sont rétrocompatibles ; `API_VERSION` ne change pas.

Contre-connecteurs (feuille de route 2.21) : une ligne de `project.plugs` peut avoir `mate`, l'id cachée de l'appareil de son contre-connecteur (son repère est la clé de cette id dans `device_ids`) ; les broches d'un connecteur et de son contre-connecteur de même désignation sont accouplées quand les deux lignes se nomment l'une l'autre. Le plugin intégré `plugs` a les commandes `couple_plugs` (`plug`, `counterpart` ; un connecteur couplé auparavant est découplé de son ancien contre-connecteur, un repère qui n'est pas un connecteur est refusé) et `uncouple_plugs` (`plug`), chacune une étape d'annulation pour les deux connecteurs, et `get_plug` montre `counterpart` (`id` et `plug`, `null` sans contre-connecteur). Les lignes des connecteurs ont changé, donc `API_VERSION` vaut 2 ; un plugin écrit pour 1 fonctionne toujours, et un projet par lequel il répond garde `mate` tel qu'il l'a reçu.

### Normes ordonnées

Les hôtes qui annoncent `library_standards` conservent `standards` dans le projet : `order` (les normes placées avant General, la première qui a une clé l'emporte), `kinds` (des listes propres à un type), `pins` (par type et clé, la norme à laquelle un élément reste attaché) et `libraries` (par norme, ses `plot_frame`, `macro`, `page_template` et `plot_style_table`). Un cadre, une macro 3D, un modèle de page ou la table de styles de tracé est cherché par sa clé dans les normes de la liste jusqu'à General, les éléments propres du projet. Un projet dont les normes contiennent des éléments est écrit au format de fichier 9, un projet sans au format 8. Un plugin qui répond avec un projet conserve `standards` tel qu'il l'a reçu ; les champs et types que l'hôte ne connaît pas sont conservés aussi.

Le plugin intégré `standards` a les commandes `list_standards`, `set_standards` (`order`, `kind`), `copy_library_item`, `remove_library_item`, `pin_library_item` (un `standard` vide retire l'épinglage ; refusé s'il n'y en a pas) et `resolve_library_item` (`kind`, `key`). `set_library_master` (`folder` ; vide la retire) définit la bibliothèque maître de General, un dossier de l'entreprise que `sync_library` prend comme `source` quand aucune n'est nommée et avec lequel l'éditeur compare à l'ouverture du projet (`masters` de `list_standards`). `set_library_follow` (`mode` : `offer` ou `apply` ; `followed` de `list_standards`) définit comment le projet suit cette bibliothèque maître : avec `apply`, l'éditeur reprend sans demander les éléments plus récents dans la bibliothèque maître, en une seule étape d'annulation, à l'ouverture du projet et lors de *Synchroniser la bibliothèque…*, et ne propose que le reste (jamais un élément nouveau, un élément modifié des deux côtés, une copie plus récente du projet ou un élément épinglé) ; refusée sans bibliothèque maître, et retirer la bibliothèque maître retire aussi le mode. `set_standards` et `remove_library_item` sont refusées, en nommant les pages, quand un cadre utilisé par les pages ne serait plus trouvé. La modification ou la suppression d'un élément masqué par une norme est refusée par `set_frame`, `delete_frame`, `save_page_template`, `delete_page_template`, `save_panel_macro` et `import_plot_styles` ; `list_page_templates` donne `standard` (la norme d'où vient un modèle) et ne compte un modèle comme `builtin` que tant qu'aucune norme ne l'a ; `parts_company_forms` laisse de côté les cadres masqués par une norme et les cite dans `shadowed`. Le contrôle `standards` liste les cadres des pages pris dans une norme plus bas dans la liste que la première qui a leur type. Les noms de normes sont mis en minuscules et ne contiennent que des lettres, des chiffres, `_`, `-` et `.` ; les noms d'un fichier de projet sont normalisés de même à la lecture (`general` est General : ses éléments dans `libraries` sont écartés). `copy_library_item` ne copie que dans une norme de la liste du type. Un projet partagé ne passe au format 9 sur le serveur de projets que tant qu'aucune autre session ne l'a ouvert (l'enregistrement est refusé jusqu'à ce qu'elles ferment), car les sessions de versions plus anciennes ne remarqueraient pas le changement. Les ajouts sont rétrocompatibles ; `API_VERSION` ne change pas.

### Numéros d'élément du projet

Les symboles et définitions de fonction du projet gardent un numéro d'élément propre (feuille de route 3.7), selon le schéma de numérotation de leur type (`list_numbering_schemes`) : `number` d'un symbole et d'une définition de fonction dans le fichier de projet, omis quand il est vide (un projet qui en contient un est écrit au format 2026.12.21). `set_item_number` (plugin `numbering` ; `kind` `symbol` ou `function_definition`, `key`, `number`, vide le retire) le donne en une étape d'annulation et refuse un numéro qui ne correspond pas au schéma, qu'un autre élément du type possède (pour une définition de fonction aussi un élément livré), ou dont le segment des points de connexion (le cinquième ; `n` pour un nombre quelconque) diffère des points de connexion de l'élément ; `list_item_numbers` (`kind`, facultatif) liste les éléments avec leur `number` (`null` : aucun). `list_function_definitions` et `define_function` affichent `number` (une définition livrée son numéro dérivé) ; une copie sous une autre clé (`from`) ne reprend pas le numéro de sa base. Le contrôle `item_numbers` signale de tels numéros écrits à la main dans les fichiers. Les ajouts sont rétrocompatibles ; `API_VERSION` ne change pas.

### Empreintes des éléments de bibliothèque

`list_library_items` (plugin `library`, en lecture seule) liste les éléments de bibliothèque
du projet (articles, symboles, cartouches, cadres, macros, schémas de rapports et les autres
types qu'un dossier de projet écrit comme fichiers de `library/`), chacun avec `kind`, `key`,
`id` et `hash`. `kind` ne liste que les éléments d'un type : `part`, `symbol`, `title_block`, `plot_frame`, `macro`, `report_scheme`, `property_scheme`, `function_definition`, `property`, `table`, `page_template`, `layer`, `report_form`, `rule_set`, `plot_style_table`, `dictionary`, `labeling_scheme`, `page_type`, `report_definition`, `check_scheme`, `view_definition`, `revision_style`, `revision_index_scheme`, `segment_definition` ; un autre
nom est une erreur qui les énumère.

`pin_library_revision` (`kind`, `key` ; `unpin` le retire) épingle un élément de bibliothèque à
la révision du projet : `sync_library` et la boîte de dialogue *Synchroniser la bibliothèque* le
listent avec le cas `pinned` et ne le remplacent ni ne le suppriment, même si la source est plus
récente, et un `take` de cet élément est refusé. Les épinglages sont gardés dans
`standards.revision_pins` (par type, les ID des éléments, de sorte qu'un épinglage suit un
renommage) ; `list_library_items` les donne comme `revision_pins`. `unpin` accepte aussi un tel ID
comme `key` : l'épinglage d'un élément qui n'existe plus n'est trouvé par aucune clé.

L'empreinte est le hachage BLAKE3, en 64 chiffres hexadécimaux, du contenu de l'élément sous
une forme normale : l'`item` de son fichier en JSON sans blancs, les clés de chaque objet
triées selon leurs octets UTF-8. Dans les chaînes, seuls `"` et `\` sont échappés (`\"`,
`\\`) ainsi que les caractères de contrôle U+0000 à U+001F, en `\b`, `\f`, `\n`, `\r`,
`\t` ou sinon `\u00xx` avec des chiffres hexadécimaux minuscules ; tout autre caractère reste
en UTF-8. Un entier de 64 bits (un nombre écrit sans `.` ni exposant, de -2^63 à 2^64-1) est
écrit exactement avec ses chiffres, aussi au-delà de 2^53. Un flottant entier de valeur
absolue inférieure à 2^53 est écrit comme un entier (`60.0` comme `60`), sauf -0.0, qui garde
son signe et s'écrit `-0.0`. Tout autre flottant est écrit sous la forme la plus courte qui se
relit comme la même valeur, comme l'écrit serde_json 1.0.154 (avec zmij) : avec un point
décimal quand son premier chiffre est entre 10^-5 et 10^15 (`0.00001`, `123.456`), sinon avec
un exposant qui a son signe et pas de zéros en tête (`1e-7`, `1e+21`, `1.5e+300`).

L'identifiant, la clé et le nom de l'enveloppe ne sont pas hachés. Là où l'élément contient
son nom (`key` d'un symbole, `number` d'un article, `name` d'un cartouche), un renommage
change ce champ et donc l'empreinte ; le formulaire d'un type de rapport (`report_form`) ne
contient pas le rapport auquel il sert, son renommage garde donc l'empreinte. L'identifiant
dit que deux éléments sont le même. L'empreinte est celle de l'élément dans son fichier, et
une sauvegarde qui ne change rien la garde.

Une entrée n'est pas listée quand sa clé est vide, quand une autre entrée de son type a la
même clé ou quand sa clé donne le nom de fichier d'une autre entrée ; chacune de ces entrées
figure sous `skipped` avec `kind`, `key` et `reason` (`empty_key`, `repeated_key`,
`same_file`), une clé répétée donne donc une entrée pour chaque entrée qui la partage. Une clé
répétée ou un nom de fichier partagé garde tout le type dans son fichier de données au lieu
d'un fichier par élément, de même qu'une clé vide pour les types gardés dans un fichier de
données ; les articles et les symboles écrivent une entrée à clé vide dans un fichier propre.
Les autres entrées d'un type gardé dans son fichier de données sont quand même listées, avec
l'empreinte qu'aurait leur propre fichier. L'ajout est rétrocompatible ; `API_VERSION` ne
change pas.

```json
{"items": [{"kind": "symbol", "key": "user:x", "id": "0193a4c2-…", "hash": "9f2c…"}], "skipped": [{"kind": "title_block", "key": "A3", "reason": "repeated_key"}, {"kind": "title_block", "key": "A3", "reason": "repeated_key"}]}
```

### Types de page

Chaque page a un type de page, un élément de bibliothèque (type `page_type`) qui décide du comportement de la page : `list_page_types` liste les types intégrés (un par genre de page : `schematic`, `cover`, `report`, `mounting`, `drilling`, `overview`, `graphic`, `document`, `installation_plan`, `model_view`) et ceux du projet avec `key`, `name`, `base`, `flags` (`analysed`, `autoconnect`, `report`, `graphic`, `planning`, `topology`), `origin` et `document_kind`. `define_page_type` (`key`, `name`, `base`, `flags`, `remove`) ajoute ou modifie un type du projet basé sur un type intégré (un nouveau type commence avec les indicateurs de sa base ; un type portant la clé d'un type intégré prend sa place ; une modification que les pages du type ne pourraient pas prendre est refusée) ; `set_page_type` (`page`, `type`) donne à une page un type basé sur le type intégré de son genre et refuse un type graphique pour une page avec des fonctions. La liste des réseaux, l'index des appareils, les références croisées et la numérotation ne prennent que les pages d'un type `analysed` ; sur les autres pages de schéma et de vue d'ensemble, seuls les symboles unifilaires et de vue d'ensemble appartiennent à leurs appareils. Les ajouts sont rétrocompatibles ; `API_VERSION` ne change pas.

### Source et cible des connexions

Les hôtes qui annoncent `connection_source_target` donnent à chaque connexion de
`list_connections` sa source comme `from` et sa cible comme `to`. La première règle qui
décide l'emporte : une permutation des extrémités (`layout.connection_sources`, des paires
`source` et `target` de points de connexion comme `-K1:13`), une présélection sur un point de
connexion d'une fonction placée (`pin_ends` du symbole, index du point vers `Source` ou
`Target` ; deux extrémités avec la même présélection ne décident rien), la source qu'indique
un dessin (jonctions en T orientées, cibles de fils dessinées, câbles d'une page avec un
câble par connexion), puis l'option du projet `wire_settings.source_by` : `Placement` (par
défaut, l'extrémité placée en premier : page, puis de gauche à droite, de haut en bas) ou
`TagOrder` (l'extrémité dont le repère avec ses identifiants de structure vient en premier,
puis le point de connexion ; les extrémités sans repère gardent le placement).
`wire_settings` accepte `source_by` (`placement` ou `tag_order`).
`exchange_connection_ends` (plugin `wiring`, `from`, `to`) permute les extrémités d'une
connexion en une étape ; les terminaisons et les autres données de chaque extrémité sont
enregistrées par point de connexion et changent donc de rôle avec lui.
`set_connection_point_end` (`id`, `pin`, `end` : `source`, `target` ou `none`) définit la
présélection. Les anciens fichiers se chargent sans changement ; les ajouts sont
rétrocompatibles et `API_VERSION` ne change pas.

```json
{"source": "-K2:A1", "target": "-K1:A1"}
```

### Passerelles d'automate

Un plugin peut relier la simulation à un automate hors d'elle : TwinCAT, PLCSIM Advanced, un automate logiciel sur un
autre ordinateur. Il liste des **passerelles d'automate** sous `plc_gateways` de `describe` : `name`, `title`, `run` (le
programme, lancé dans le dossier du plugin comme son `run`) et `params` (ses réglages, comme un AMS Net ID). L'hôte fait
de chacune un backend d'automate à côté du programme intégré (`list_plc_backends` ; un plugin Rust en ajoute un avec
`reg.plc_backend(PlcBackend { … })` et `PlcKind::Link`) et lance son programme une fois par exécution de la simulation,
avec la variable d'environnement `OPENECRAFT_PLC_GATEWAY` égale au nom de la passerelle. Le programme et l'hôte
échangent alors un objet JSON par ligne sur son entrée et sa sortie standard ; les lignes de la sortie qui ne sont pas
un objet JSON sont ignorées, et la fin de ce qu'il écrit sur stderr accompagne l'erreur qui arrête l'exécution.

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

- Valeurs : `BOOL` en `true` / `false`, `INT` en valeur brute (analogique de 0 à 27648), `REAL` en nombre (volts). Les
  noms sont ceux des points ; la passerelle les qualifie comme son automate le demande (`GVL_IO.Start`, comme l'export
  `plc_twincat`). Une sortie que la réponse omet garde sa valeur.
- `program` est le programme d'automate du projet en texte structuré, pour une passerelle qui l'exécute (un automate
  logiciel) ; une passerelle qui relie un automate ayant son propre programme le laisse de côté.
- `mode` : `lockstep` (par défaut) est un cycle de l'automate par `scan` : la passerelle écrit les entrées, fait
  tourner l'automate d'un cycle et lit les sorties (TwinCAT avec TC1701 External Control, PLCSIM Advanced). `free` :
  l'automate tourne sur sa propre horloge, la passerelle écrit les entrées et lit les sorties, et la simulation suit
  l'horloge de l'ordinateur à la vitesse 1. `ready.modes` indique ce que la passerelle sait faire ; l'hôte refuse une
  exécution dans un mode qu'elle ne liste pas.
- `ready.missing` : les noms que l'automate ne connaît pas ; l'exécution démarre sans eux et les liste.
- L'éditeur parle à la passerelle sur un thread à côté de sa fenêtre, si bien qu'un automate qui répond lentement ou
  pas du tout ne la bloque jamais ; la ligne de commande l'attend. `simulate` prend `plc`, `plc_args`, `plc_mode` et
  `all_scenarios` ; le serveur MCP ne lance une passerelle que s'il a été lancé avec `--allow-plc <names>`. La
  vérification du projet joue les scénarios avec le programme intégré. Les passerelles ne sont pas disponibles dans le
  navigateur. L'ajout est rétrocompatible ; `API_VERSION` ne change pas.
