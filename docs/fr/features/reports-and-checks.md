# Rapports, formulaires et contrôle du projet

Les rapports en fenêtres, en CSV / Excel ou en pages de rapport dynamiques, les cartouches et les formulaires de rapport (aussi graphiques et dessinés soi-même), et le contrôle du projet avec sa gestion des messages.

## Rapports

Table des matières, liste des appareils, nomenclature (avec articles et prix),
plan de bornes, liste des liaisons, liste d'affectation API, vue d'ensemble des
potentiels, vue d'ensemble des câbles, schéma de câbles – dans une fenêtre,
en export CSV, ou insérés comme pages de rapport dynamiques.

Le filtre du panneau *Rapports* trouve un rapport par son titre, son nom ou les
normes qu'il suit, sans tenir compte de la casse, des espaces et des tirets :
`VDE 0100 600`, `0100-600` ou `IEC 60364-6` trouvent les trois rapports de vérification,
`ISO 13849` les fonctions de sécurité, `60909` le rapport de court-circuit
(`list_reports` avec `search` sur la ligne de commande).

La liste des appareils et la légende de l'armoire montrent le fabricant, le numéro de
type et la référence de commande des articles d'un appareil (colonnes *Fabricant*,
*Numéro de type*, *Référence de commande*, affichées quand un article listé a une
valeur). Un appareil à plusieurs articles a une ligne par article : ses propres valeurs
dans la première ligne, le repère de l'appareil dans chaque ligne, afin que filtres et
tri gardent les articles avec leur appareil ; un formulaire de rapport avec
*Laisser vides les valeurs répétées de la première colonne* ne montre le repère qu'une fois.

**Identifiants de structure, totaux des câbles et des goulottes** : la *Vue d'ensemble
des identifiants de structure* liste chaque identifiant de la gestion des identificateurs
de structure et chaque code des aspects de page (`=POWER`, `+CAB1`, `&EFS` …) avec sa
description et le nombre de pages et d'appareils qui le portent, les niveaux de
l'arborescence des pages d'abord : la légende en tête de la documentation. *Totaux des
câbles par type* additionne les longueurs de câble par article (les câbles sans article
par type, âmes et section) avec une ligne de total ; les câbles sans longueur ajoutent
`+ ?`. *Totaux des goulottes et rails (barres)* additionne les longueurs de coupe des
goulottes et des rails de montage de toutes les enveloppes par article et donne les
barres à commander : de la longueur dans les données de l'article
`Stock length: 2000 mm`, sinon de la longueur d'un article vendu à la pièce, sinon de la
règle d'implantation *Longueur de stock* ; les morceaux sont coupés dans les barres les
plus longs d'abord, un morceau plus long qu'une barre prend des barres entières. Avec la
règle d'implantation *Systèmes de barres dans les totaux des goulottes et rails*
(`panel_rules --busbars_in_totals true`), les systèmes de barres y figurent aussi. Les
formulaires de rapport les filtrent selon n'importe quelle colonne, p. ex. un aspect
(`report --kind structure_overview`, `cable_totals`, `ducts_rails_totals` sur la ligne
de commande).

**Barres de cuivre** : le rapport *Barres de cuivre* (`copper_bars`) liste les barres de
cuivre pliées et percées de l'implantation (`add_copper_bar`) avec leur profil, leur
nombre, leur longueur développée, le nombre de pliages, de trous et de trous oblongs, et
leurs problèmes. Sur une page de rapport, c'est un dessin pour l'atelier, deux barres par
page : pour chaque barre son développé avec le contour, les lignes de pliage, les trous
et trous oblongs avec leurs tailles, cotés depuis le début de la barre et depuis son bord
inférieur, la forme pliée avec la longueur extérieure de chaque segment, et les pliages avec leur angle, leur sens (vers le haut ou le
bas, sur chant vers le bord supérieur ou inférieur), leur rayon et leur position dans
l'ordre où ils sont faits ; un formulaire de rapport sans *graphic* montre la liste à la
place. La page figure dans les exports PDF et DXF comme toute page de rapport.

Un câble vendu au mètre a besoin d'une longueur positive pour sa quantité de matériel.
Une longueur manquante est montrée par `?` ; si d'autres câbles de cet article ont des
longueurs, la ligne montre la quantité connue plus `?`. Les prix et la somme du rapport
indiquent aussi la part inconnue. La vérification des câbles nomme chaque câble au mètre
qui a besoin d'une longueur.
Un câble compté à la pièce garde sa quantité d'une pièce quand aucune longueur n'est
fournie.

Les articles de câble peuvent fournir `Outer diameter: 6.3 mm` dans leurs données
techniques. Sélectionner l'article applique cette dimension au cheminement ; un article
sans dimension valide revient à l'estimation d'après ses conducteurs et sa section.
`apply_cable_part` expose la même opération de catalogue par le registre de commandes
partagé.
Le sélecteur de câbles inclut les articles locaux du projet ainsi que le catalogue
configuré ; les métadonnées et les classifications locales priment pour les numéros
d'article répétés.
`list_cable_parts` expose les choix du projet et les choix intégrés aux plugins et à la
CLI/MCP.

**Vue d'ensemble des tableaux de distribution** (rapport *Vue d'ensemble des tableaux
de distribution*, `board_overview`) : tableau par tableau – l'armoire où un appareil
est placé, sinon l'emplacement de son repère (`+UV1`) – chaque appareil de protection
alimenté par le réseau, chaque dispositif différentiel et parafoudre, les interrupteurs
principaux et interrupteurs sur le réseau du tableau, en arbre : chaque appareil sous
celui qui l'alimente dans le même tableau (les disjoncteurs sous leur interrupteur
différentiel), dans l'ordre du schéma, pour voir ce que coupe l'ouverture d'un
dispositif différentiel ; sur la page, dessiné avec des lignes de branche en branche,
les repères juste après les lignes. Un appareil placé dans aucune armoire appartient au tableau des appareils de
même fonction et de même emplacement qui y sont. Chaque ligne donne le type d'appareil (disjoncteur, fusible,
disjoncteur-moteur, disjoncteur différentiel pour un disjoncteur avec fonction
différentielle dans son article ou avec la définition de fonction d'un disjoncteur
différentiel, même sur un symbole personnel, détecteur d'arc électrique (DDA) par les données techniques
`Arc fault detection: yes` de son article (p. ex. `GEN.AFDD-MCB-1PN-B16`, un disjoncteur
avec détection d'arc ; `no` l'emporte sur la description) ou, pour les articles sans
elles, `AFDD` / `arc fault` dans la description ou les données techniques, interrupteur différentiel, parafoudre, interrupteur
principal, interrupteur), le type (`B 16 A`, `40 A RCD 30 mA`, le *Type de
parafoudre*), les phases, le dispositif différentiel qui le protège, le texte de
fonction (*Réserve* lorsque rien n'est raccordé en aval ; sans texte, ce qu'il
alimente : `Prise de courant: -XD1 – -XD5`), les salles de son circuit, les câbles qui
quittent le tableau avec leur type et l'endroit où il est dessiné (un clic dans le
volet *Rapports* y mène). Dans les propriétés de l'appareil (onglet *Appareil*), *Vue
d'ensemble des tableaux de distribution* ajoute avec *Afficher* tout autre appareil
manœuvré dans un tableau (p. ex. une minuterie d'escalier) et en retire un avec
*Masquer* ; avec *Automatique*, l'article décide : ses données techniques
`Distribution board overview: Show` ou `Hide`, sinon ses fonctions (appareils de
protection, différentiels et parafoudres, interrupteurs sur l'arrivée d'un tableau).

**Pages de rapport** (*Propriétés de la page* d'une page de rapport,
`set_report_page`) : les groupes affichés – tableaux, borniers, câbles … de la première
colonne, cochés un à un ou par un motif (`+UV1`, `-X*`) –, les colonnes affichées (une
case par colonne), les aspects des repères (*Repères affichés* : repère complet,
emplacement et appareil …), l'arbre d'un rapport qui en a un (*En arbre*) et la forme graphique ou le tableau ; ces réglages sont propres à la page, aussi sur les
pages d'un bloc de rapports. *Forme* vient en premier : avec le graphique, seules les
colonnes qu'il peut omettre sont proposées (dans le plan de bornes, le potentiel, le
texte de fonction et l'emplacement), et celles masquées manquent
aussi dans le graphique. Les textes trop longs pour leur colonne passent à la ligne
(jusqu'à trois lignes). *Continuer sur les pages suivantes*
(`continue_report_page`) ajoute après la page des pages pour les lignes qui ne tiennent
pas et les retire quand les lignes diminuent (la page devient un bloc de rapports qui
suit le projet) ; *Chaque groupe sur ses propres pages* donne à chaque tableau ou
bornier ses propres pages, à activer et désactiver dans les propriétés de n'importe
laquelle de ses pages (`set_report_page per_group= follow=`). Un tel bloc est mis à jour
après chaque modification, les autres blocs de rapports avec *Suit le projet* aussi. Ses
pages restent là où on les a déplacées (p. ex. la page d'un tableau dans la section de son étage) ; les nouvelles pages suivent la page qui les précède.

**Blocs de rapports par niveau de structure** : la fonction (`=`) et l'emplacement (`+`)
qu'un bloc de rapports donne à ses pages le placent dans la structure. `list_report_tree`
liste les blocs en arbre par ces niveaux (d'abord les niveaux de fonction, `=A1` au-dessus
de `=A1.P2`, puis les emplacements, dans l'ordre de la gestion de structure) avec leurs
pages ; les pages fixes issues d'un autre projet sont marquées `frozen`, celles d'un bloc
que ce projet n'a pas se placent au niveau de leur propre structure.
`update_report_level` génère à nouveau les pages des blocs d'un niveau et des niveaux
inférieurs (`--function A1` : `=A1` et `=A1.P2`, pas `=A10` ; `--location` le
restreint, aucun des deux : tout le projet) ; les autres blocs gardent leurs pages et
les pages fixes restent telles quelles. `delete_report_level` supprime les blocs d'un
niveau avec les pages qu'ils ont générées (`remove_report_block` retire un bloc et garde
ses pages) ; une page verrouillée ou protégée l'empêche. Chacune est une étape
d'annulation. Le volet *Blocs de rapports* montre le même arbre, un bloc avec le nombre
de ses pages et de ses pages figées, et chaque niveau a des boutons pour générer à
nouveau ses blocs et pour les supprimer.

## Formulaires

Les cartouches sont des listes de lignes, de rectangles, de textes avec des espaces
réservés (`{project}`, `{page}`, `{sheet}`, `{page.previous}` / `{page.next}`,
`{rev.date}`, tableaux de révisions avec `{rev.1.name}`, `{rev.2.name}` …, propriétés
utilisateur `{prop:Name}` …) et d'images, modifiées dans l'éditeur de cartouches et
partagées sous forme de fichiers ; un par projet avec un remplacement par page
(intégrés : Standard, Compact, None). Les textes peuvent être en gras, en italique et
pivotés (par exemple de 90° pour des textes allant vers le haut) et avoir un facteur de
largeur (0,8 : l'écriture étroite des cartouches de CAO) ; une largeur maximale réduit les
valeurs plus longues, mesurées avec les largeurs des lettres telles que les exports PDF et
SVG les dessinent. Un cartouche peut être lu dans un dessin DXF ou DWG
(`title_block_from_dxf` avec le contenu d'un fichier DXF, `title_block_from_file` en
ligne de commande) : les lignes (avec leurs épaisseurs), polylignes et textes
(alignement, hauteur, facteur de largeur) d'un bloc ou du dessin dans un rectangle, les
lignes qui le dépassent coupées à ses bords, les attributs comme les espaces réservés
donnés pour leurs étiquettes (`DRAWINGTITLE1={page.description}`), les blocs imbriqués
décomposés, les calques non tracés omis. Un rectangle moins haut que la zone du
cartouche se place en bas à droite de celle-ci ; un plus haut demande sa hauteur comme
hauteur du cartouche du cadre (`set_frame title_height=…`). Un élément image garde
sa propre image (PNG, JPEG, par exemple le logo de l'entreprise, qui voyage avec le
fichier de cartouche) ou montre le logo du projet de *Propriétés du projet › Logo* (par
exemple celui du client, différent dans chaque projet), ajusté dans son rectangle avec
son rapport d'aspect ; la page de garde montre le logo du projet au-dessus du nom du
projet ou à une place propre (*Propriétés du projet › Logo sur la page de garde*,
`set_cover_logo`). Les formulaires de rapport dessinés prennent les mêmes éléments.
Dans les deux éditeurs, un élément sélectionné montre des poignées : les rectangles et les
images se redimensionnent à leurs coins et aux milieux de leurs bords, les codes QR à leurs
coins (ils restent carrés), les lignes à leurs extrémités ; une poignée ronde fait pivoter
lignes et textes par pas de 15° (1° avec Alt enfoncé), et les propriétés prennent la
largeur et la hauteur des rectangles et des images et la longueur des lignes.
Chaque élément peut être limité aux pages de certains types (par exemple un champ
seulement sur les pages de rapport) ou à un espace réservé rempli (par exemple la
deuxième ligne d'un tableau de révisions seulement avec `{rev.2.name}`) ; les lignes, les
rectangles et les textes reçoivent leur propre couleur, les lignes et les rectangles des
pointillés. Les **codes QR** encodent un texte avec des espaces réservés (par exemple un
lien vers le projet dans la gestion documentaire avec `{project}` et `{page}`). Le
cartouche d'une page est le sien, sinon celui de son type de page (*Cartouche par type de
page*), de son cadre (par exemple un plus étroit pour l'A4 portrait), celui par défaut du
projet. `{rev.status}`,
`{rev.approved_by}` et `{rev.approved_date}` montrent l'état du circuit d'approbation des
révisions et qui a approuvé la dernière révision.
**Cadres de traçage** : ils fixent le papier, la distance du cadre au bord du papier (à
gauche et à droite, en haut et en bas séparément si besoin), les colonnes et les lignes
des renvois et leurs bandes, aussi répétées à droite de la zone de dessin et en dessous
(*Repères de lignes aussi à droite*, *Repères de colonnes aussi en bas* ; `set_frame` avec
`margin_y`, `right_strip`, `bottom_strip`). Un cadre pris dans une norme du projet
(*Normes* ci-dessous) est listé avec sa norme et ne peut pas être modifié : copiez-le pour
le modifier.
*Numérotation des colonnes* (`set_frame` avec `column_numbering`) recommence les colonnes
à chaque page (*Recommencer à chaque page*), les poursuit sur les pages du projet (*Sur tout le projet*) ou
sur les pages de la même structure (p. ex. *Sur la structure : Fonction* : les pages de
`=A1` se suivent, `=A2` recommence à 1). Les pages sans bandes, comme la page de garde,
n'ajoutent pas de colonnes, et les renvois nomment les colonnes que montrent les bandes.
Textes spéciaux du cadre : `{frame}`, `{frame.paper}`, `{frame.size}`, `{frame.columns}`,
`{frame.rows}`, `{frame.column.first}` et `{frame.column.last}` dans les cartouches ; les
textes d'un dessin de cadre remplissent tous les champs des cartouches et prennent aussi
`{frame.column}` et `{frame.row}`, la colonne et la ligne au niveau du texte.
**Tampon** : un grand texte en travers de chaque page qui suit le circuit d'approbation
des révisions, par exemple BROUILLON pendant qu'une révision est préparée, POUR
APPROBATION en relecture, rien (ou TEL QUE CONSTRUIT) une fois validée (*Formulaires ›
Cartouches › Tampon*, `set_stamp`).
**Bibliothèque de l'entreprise** : les cartouches, schémas de rapport, définitions de rapport et cadres propres
au projet sont publiés sur le serveur d'articles et chargés dans d'autres projets
(*Cartouches › Bibliothèque de l'entreprise*, `parts_company_forms` (`publish`) ; la
publication demande le droit de modifier les catalogues) ; les cadres qu'une norme du
projet a sont écartés du chargement et cités. Les formulaires de rapport
choisissent les colonnes, leur ordre (commande `move_report_column` pour les rapports
intégrés), le titre et les lignes par page de rapport,
l'alignement de chaque colonne, les colonnes totalisées dans une ligne de total sous la
dernière ligne (avec l'unité de leurs valeurs) et une ligne sur deux ombrée.
**Définitions de rapport** (feuille de route 3.20, première étape) : un rapport fait de formats – les objets d'un type (pages, appareils, fonctions, câbles, articles ou les réseaux, canaux API, flexibles, lignes de tubes, boucles CCP, repères, liaisons, bornes, broches de connecteur, points de connexion, âmes de câble, cheminements, faisceaux, câbles de terrain, conducteurs et points d'équipotentialité, borniers ou éléments de bornier de l'analyse) retenus par un filtre, triés par des formats, avec une colonne par format ; une colonne marquée facultative est omise lorsqu'elle est vide dans chaque ligne. Des formats de groupe réunissent en une ligne tous les objets qui donnent les mêmes valeurs ; une colonne montre alors la valeur du premier d'entre eux ou un agrégat (`count`, `sum`, `min`, `max`, `avg` ou `list` des valeurs différentes), et une ligne de total peut suivre. Un ensemble de chaque objet (`each`, comme `connection_points`, `device_functions` ou `device_parts`, un article par référence d'article de l'appareil, filtré au besoin) donne à la place une ligne par élément (aucune pour un objet dont l'ensemble est vide) ; les noms sont lus d'abord à l'élément, puis à l'objet (sur un article, `quantity` est la quantité de la référence telle que saisie : la nomenclature compte aussi les bornes d'un bornier et les composants d'un ensemble, et omet des articles), le filtre de la définition à l'objet. Une ligne mène à sa page, sa fonction, son appareil (sa fonction principale) ou son câble (sa ligne de définition), celle d'un élément à sa fonction ; une colonne marquée `tags` contient des repères d'appareil, une colonne marquée `device_links` liste des repères qui mènent à leurs appareils sur les pages de rapport. `define_report` enregistre une définition dans le projet (une du même nom est remplacée), `list_report_definitions` les liste et `delete_report` en supprime une qu'aucun bloc de rapport ni aucune page n'utilise ; chaque définition enregistrée est un rapport de son nom dans le volet *Rapports*, `list_reports`, `report --kind`, les pages de rapport et les blocs de rapports. Une définition peut nommer une étape de code d'un plugin (`code`, listée par `list_report_steps`) qui transforme sa table en la table affichée, pour ce que les formats ne peuvent pas exprimer ; sans ce plugin, ou lorsque l'étape échoue, le rapport le dit et ses blocs de rapports gardent leurs pages ; il ne montre jamais la table sans l'étape. Une définition d'une version plus récente (un type d'objet ou un agrégat inconnu) est conservée telle quelle et le dit aussi. Le volet *Concepteur de rapports* (*Données de projet › Rapports*) modifie les mêmes définitions : objets, filtre, lignes par élément, groupes, tris, colonnes et étape de code, avec un aperçu des 50 premières lignes ; *Enregistrer* range la définition comme `define_report`, en une étape d'annulation. L'aperçu est calculé à côté de la fenêtre dès que la saisie s'arrête, avec l'étape de code. Le brouillon d'une fenêtre de projet reste jusqu'à la fermeture du projet ; une modification de la définition enregistrée par une annulation ou un autre utilisateur est affichée, ou signalée si le brouillon a des modifications. Une définition utilisée par des blocs de rapports ou des pages garde son nom. `run_report_definition` exécute une définition donnée en JSON sans l'enregistrer (et sans son étape de code) ; la table des matières est produite par une définition avec les mêmes lignes que le rapport intégré. Un réseau (`"root": "net"`) a les propriétés `name`, `named` (un nom de potentiel), `type`, `kind`, `voltage`, `color`, `cross_section` (de son potentiel ; `type` comme affiché, `kind` comme enregistré : `L`, `N`, `Pe`, `DcPlus`, `DcMinus`, `Signal` ou `Other`), `connection_points` et `pages`, en plus de celles du projet (`project.name`), et mène à son symbole de potentiel ; avec le filtre `named`, il donne les lignes de la vue d'ensemble des potentiels. Un canal API (`"root": "plc_channel"`, lu comme `address` ou `plc.address`) a les propriétés `card`, `address`, `type` (DI, DO, AI, AO ou IO), `function_text`, `connected`, `location`, `symbolic`, `data_type`, `channel`, `terminal`, `station`, `controller`, `rack`, `slot`, `byte` et `bit` (la station de la carte et l'automate dont elle utilise l'espace d'adressage ; `byte` et `bit` sont les nombres de l'adresse), ainsi que celles du projet, et mène à son symbole ; il donne les lignes de la liste d'affectation API. Un flexible (`"root": "hose"`) a les propriétés `number`, `from`, `to`, `medium`, `medium_code`, `size`, `color`, `length` (une longueur en mètres, celle définie ou sinon celle de l'implantation de l'armoire, vide si aucune n'est connue), `page`, `routed` (la longueur est celle de l'implantation), `cut_length`, `type`, `kind`, `part`, `fitting_from`, `fitting_to`, `pressure`, `bends` et `length_text` (la longueur comme la liste l'affiche : `1.20`, `–` sans longueur) et mène au symbole de sa première extrémité ; il donne les lignes de la liste des flexibles, dont le total est la `sum` de `length`. Une ligne de la liste des tubes / tuyauteries (`"root": "tubing"`) a les propriétés `type`, `kind`, `size`, `medium`, `medium_code`, `part`, `pieces`, `length`, `length_text` (la longueur comme la liste l'affiche : `1.20`, `–` sans longueur), `bends` et `fittings`. Pour les deux, `medium_code` (`compressed_air`) et `kind` (`hose`, `tube` ou `pipe`) sont le fluide et le type dans toutes les langues ; `if(length, format(value_of(length), "0.00"), "–")` affiche une longueur comme les listes. Une boucle CCP (`"root": "pct_loop"`, lue comme `name` ou `loop.name`) a les propriétés `name`, `description`, `functions`, `variable`, `range`, `devices`, `status`, `status_code` (`planned`, `in_engineering` ou `engineered`, dans toutes les langues), `variable_code` (la lettre de fonction, `T`), `defined` (planifiée, pas seulement trouvée dans le P&ID) et `missing` (ses appareils qui ne sont pas encore dans le schéma) et mène à son premier instrument ; `functions`, `devices` et `missing` sont des listes (`"-K1" in devices`) ; elle donne les lignes de la liste des boucles CCP. Un repère (`"root": "marker"`, lu comme `text` ou `marker.text`) a les propriétés `material`, `category`, `category_code` (`device`, `terminal`, `wire` ou `cable`, dans toutes les langues), `text`, `count` (un nombre) et `enclosure`, ainsi que `group`, ce à quoi il appartient ; il donne les lignes du rapport de marquage, et la `sum` de `count` groupée par `material` donne les pièces de matériel de repérage. Une liaison (`"root": "connection"`, lue comme `from` ou `connection.from`) a les propriétés `key` (ses deux points de connexion, comme `list_connections` la donne ; des conducteurs ou câbles parallèles entre les mêmes points donnent des lignes avec la même `key`, chacune avec ses propres valeurs), `number`, `potential`, `from` et `to` (les points de connexion), `from_device`, `to_device`, `page` et `to_page` (où ses extrémités source et cible sont dessinées), `color`, `cross_section`, `cable`, `core`, `wire_type`, `harness` et `route_traced` (ses fils sont dessinés d'un bout à l'autre ; sinon, dans un réseau de trois points ou plus, la paire peut venir du seul ordre des pages), ainsi que celles du projet, et mène au symbole de son extrémité source ; elle donne les lignes de la liste des liaisons. Une borne (`"root": "terminal"`, lue comme `strip` ou `terminal.strip`) donne une ligne par liaison de son côté externe et de son côté interne, ou une ligne sans cible si rien n'est raccordé ; elle a les propriétés `strip`, `terminal`, `side`, `side_code` (`external` ou `internal`, dans toutes les langues), `target`, `number`, `cable`, `core`, `color`, `cross_section` et `page` (de la cible), et mène à son symbole ; elle donne les lignes du plan de raccordement des bornes. Une broche de connecteur (`"root": "plug_pin"`) a `plug` et `pin` à la place de `strip` et `terminal` et le `side_code` `socket` ou `pin`, et un point de connexion d'un appareil (`"root": "connection_point"`) a `device`, `point` et `function` (le nom de son symbole), `symbol` (la clé de celui-ci, dans toutes les langues) et pas de `side` ; ils donnent les lignes des plans de raccordement des broches et des appareils. Une âme (`"root": "cable_core"`, lue comme `core` ou `cable_core.core`) a les propriétés `cable`, `type`, `length` (du câble, une longueur en mètres, vide si elle n'est pas indiquée), `length_text` (telle que le rapport la montre), `source`, `core`, `target`, `number`, `potential`, `cross_section` et `reserve` (vrai pour une âme sans raccordement, dont le `potential` est `Reserve` dans la langue du rapport), et mène au symbole de sa source ; elle donne les lignes du plan de raccordement des câbles. Un cheminement (`"root": "route"`, un fil, un câble ou un tuyau cheminé en 3D) a les propriétés `kind`, `designation`, `from`, `to`, `class`, `enclosures`, `length`, `cut_length` et `free_air` (des longueurs en mm, vides s'il n'est pas cheminé), `length_text`, `cut_length_text` et `free_air_text` (telles que la liste les montre, `–` s'il n'est pas cheminé), `bundles` (le nombre de faisceaux qu'il suit), `routed` et `status` ; il donne les lignes de la liste de cheminement. Un faisceau (`"root": "bundle"`) a `name` (`B1`), `items`, `diameter` et `length` (en mm) avec `diameter_text` et `length_text`, `classes` et `contents` (des listes), `branches` et `cable_ties` ; il donne les lignes de la liste des faisceaux. Un câble de terrain (`"root": "field_cable"`) a `cable`, `from`, `to`, `class`, `route` (ses tronçons), `network`, `length` et `cut_length` (en mètres, vides s'il n'est pas cheminé) avec `network_text`, `length_text` et `cut_length_text`, `routed` et `status` ; il donne les lignes du cheminement des câbles de terrain. La liaison équipotentielle (`"root": "bonding"`) a une ligne par conducteur d'équipotentialité, puis une par point d'équipotentialité (`point`) ; elle a les propriétés `from`, `to`, `kind`, `cross_section`, `length` (en mètres) et `length_text`, `part`, `point`, `bonded` (le point atteint la borne principale de terre) et `state` (cela dans la langue du rapport) ; `if(point, state, part)` donne la dernière colonne de la liaison équipotentielle. Ces lignes ne mènent nulle part. Un bornier (`"root": "terminal_strip"`, lu comme `strip` ou `terminal_strip.strip`) a les propriétés `strip`, `description`, `enclosure`, `terminals`, `spares`, `connected` et `jumpers` (des nombres), `length` (sur le rail, en mm) et `length_text` (comme la vue d'ensemble l'affiche), `parts` et `pages`, et mène à sa première borne ; il donne les lignes de la vue d'ensemble des borniers. Un élément de bornier (`"root": "strip_element"`) est une borne, une borne de réserve, une butée d'arrêt ou un flasque d'extrémité sur le rail ; il a les propriétés `strip`, `number` (sa position sur le bornier), `element` (tel qu'il est affiché), `kind` (`terminal`, `spare`, `end_bracket` ou `end_plate`, dans toutes les langues), `designation`, `jumper` (le pont à son premier niveau), `part`, `width`, `start` et `end` (en mm, le long du bornier) avec `width_text` et `place` (comme l'alignement des bornes les affiche), et une borne mène à son symbole ; il donne les lignes de l'alignement des bornes.
**Définitions de vues** (feuille de route 2.41, première étape) : un navigateur, une arborescence ou une liste
d'objets sous forme de définition – les appareils (d'autres types d'objets suivront) qu'un filtre garde, groupés
niveau par niveau : selon la structure (`structure`), un appareil figurant aussi sous ses autres désignations, selon
le type (`type`) ou selon la valeur d'un format comme `{"format": "device.location"}`. Sans niveaux, la vue est une
liste. `leaf` donne le titre d'un objet, `sorts` l'ordre et `columns` d'autres textes, tous sous forme de formats ;
chacune des `inputs` est un texte qui garde les objets qui le contiennent. Six vues sont intégrées,
`devices_by_structure`, `devices_by_type`, `connections` (les unités de numérotation des liaisons, racine
`wire_unit`, issues de l'analyse), `cables`, `messages` (les messages de la vérification, racine `issue`) et
`comments` (les commentaires de la revue, racine `comment`), et les plugins peuvent en apporter d'autres. `define_view` enregistre
une vue dans le projet (celle du même nom est remplacée, le nom d'une vue intégrée est refusé) et `delete_view` en
supprime une ; le dossier du projet garde chacune dans son propre fichier. `list_views` liste toutes les vues, et
`run_view` affiche un groupe d'une vue, même d'une vue donnée en JSON sans l'enregistrer : les groupes qu'il contient
avec leur nombre d'objets et les objets directement dedans. Le `path` d'un groupe, donné comme `group`, affiche ce
groupe ; `inputs` et `work_area` restreignent la vue. Le volet Pages dessine
les vues intégrées `pages` et `pages_by_structure`, qui regroupent les pages par `section`, `page_tree` et
`panel_layout` ; les volets Liaisons et Câbles dessinent les vues `connections` et `cables`, le volet Messages et la
liste du volet Révision les vues `messages` et `comments`.
**Formulaires graphiques** : un formulaire de rapport du plan de bornes, de câbles ou de
connecteurs ou de l'affectation API peut passer à sa forme graphique – le bornier dessiné
avec une case par borne (étages marqués), les butées d'arrêt et les flasques d'extrémité,
les ponts et les cibles externes et internes avec potentiel, texte de fonction et
emplacement lié ; ou chaque câble comme une bande avec ses conducteurs d'un bout à
l'autre (potentiel, numéro de fil, conducteurs de réserve en pointillé) ; le plan des
connecteurs comme un boîtier avec une moitié douille et une moitié broche par broche ;
l'affectation API comme un module par carte avec les entrées arrivant par la gauche et
les sorties partant vers la droite.
**Formulaires dessinés** : tout rapport (aussi ceux des plugins) peut être dessiné avec
un formulaire personnel – des graphiques dessinés une fois par page et un dessin de ligne
répété pour chaque ligne, vers le bas pour les listes ou latéralement (par exemple une
borne à côté de l'autre) ; ses textes prennent les colonnes comme espaces réservés
(`{Device tag}`, `{Part number}` …), `{report}` et les espaces réservés du cartouche.
L'éditeur de formulaires (*Formulaires de rapport › Formulaire dessiné personnalisé*)
part du tableau du rapport et montre la page avec ses lignes réelles pendant que des
lignes, des rectangles et des textes sont ajoutés et glissés.

![La forme graphique du plan de bornes avec les butées d'arrêt, les flasques d'extrémité et les cibles de chaque borne](../../images/terminal-diagram.png)

## Contrôle du projet

Fonctions auxiliaires sans fonction principale, fonctions principales en double,
points de connexion ouverts, points d'interruption non appariés, courts-circuits entre
potentiels, numéros de borne / adresses API en double, appareils sans article, plus de
fils à un point de connexion que sa borne n'en accepte ou fils trop fins ou trop gros
pour lui (vérification *Fils aux points de connexion*, d'après les données de points de
connexion des articles, par exemple issues de fichiers EDZ).
**Gestion des messages** (dans l'esprit des schémas de vérification d'EPLAN) : chaque
message a un code par type (`wires.3f9a1c`, le même dans chaque langue) et une empreinte
par occurrence. Cliquez avec le bouton droit sur un message dans le panneau Messages pour
l'accepter comme vérifié (masqué et non compté jusqu'à ce qu'il change), pour changer le
niveau de son type (erreur, avertissement, remarque, désactivé) ou pour désactiver sa
vérification ; les réglages (⚙) listent les vérifications, les niveaux modifiés et les
messages acceptés (avec note, utilisateur, date et s'ils sont encore signalés).
*Accepter avec une raison* dans le même menu note pourquoi ; l'infobulle d'un message accepté
indique qui l'a accepté, quand et pourquoi. Un message accepté le reste tant que sa
vérification le trouve pour les mêmes objets, même après un renommage ; avec *Afficher de
nouveau les messages acceptés quand leur texte change* dans les réglages, il redevient ouvert
dès qu'il dit autre chose (un appareil ou une broche renommé, une valeur modifiée), et son
infobulle indique ce qu'il disait. L'onglet
filtre par niveau, page et texte et exporte les messages en CSV.
Les réglages sont enregistrés avec le projet ; les vérifications désactivées et les
niveaux modifiés s'échangent sous forme de fichier de **schéma de vérification** (JSON)
entre projets. Un schéma de vérification est un élément de bibliothèque du projet : pour chaque
vérification, si elle s'exécute, le niveau de ses messages et sa catégorie, pour chaque type de
message son niveau ; le projet en utilise un, et les réglages modifient celui-ci. Les
vérifications désactivées et les niveaux d'un projet d'une version antérieure deviennent son
schéma `project`, et un fichier de schéma s'importe dans un schéma. Le projet désigne le schéma
qu'il utilise par son ID, de sorte qu'un renommage ne change rien d'autre ; un schéma copié d'une
bibliothèque maître garde son ID et le niveau dont il vient (`company` ou une norme), et une
synchronisation de bibliothèque l'associe par cet ID. Par type de message ou vérification, un schéma fixe aussi le type de
vérification : `offline` (lors d'une vérification, par défaut), `online`, `module`, `none` (le niveau
désactivé) ou `prevent` : une modification qui produit un nouveau message d'un type réglé sur
empêcher est refusée, avec la page, l'appareil et la position (code d'erreur `conflict`) ; les
messages déjà présents ne bloquent aucune autre modification. Un schéma peut ne garder que les vérifications de
certains corps de métier (`electrical`, `fluid`, `process`, `installation`, `mechanical`) : celles des autres ne s'exécutent
pas sous lui, celles sans corps de métier toujours. Commandes :
`list_checks`, `check_settings`, `set_check`, `set_message_level`, `set_message_type`, `accept_message`,
`reopen_changed_messages`, `list_check_schemes`, `define_check_scheme`, `use_check_scheme`, `set_check_scheme_trades`, `delete_check_scheme` ;
outils `export_check_scheme`, `import_check_scheme` ; `check` montre les codes et les
empreintes.

**Dans l'éditeur web**, la vérification s'exécute dans un worker à côté de la page, qui reste ainsi
utilisable pendant ce temps ; *Annuler* à côté de *Vérification du projet* dans la barre d'état
l'arrête aussitôt. Les résultats affichés sont alors ceux d'un état antérieur : les compteurs de la
barre d'état et le titre du panneau Messages portent un "?", le panneau ne les exporte pas, et
*Vérifier à nouveau* vérifie le projet dans son état actuel. Après l'ajout ou la suppression de
pages, d'appareils ou de fils, les messages qui désignent un emplacement sont masqués jusqu'à la
prochaine vérification. Sur toutes les plateformes, tant qu'une vérification s'exécute ou après son
annulation, les réglages de vérification n'indiquent pas si un message accepté est encore signalé.

**Vérifications sur une portée** : *Vérifier une partie du projet* dans le panneau *Messages*
vérifie à nouveau tout le projet et, tant que les messages sont d'un état antérieur (la
vérification a été annulée ou tourne encore), aussi cette page, la sélection ou seulement les
messages acceptés : les messages de cette partie sont ceux du projet tel qu'il est maintenant,
les autres restent tels quels jusqu'à la prochaine vérification de tout le projet. L'outil
`check` prend la même portée : `pages`, `structure` (les pages d'un nœud de structure comme
`=A1+L1` ou `==PRD`), `device` (les symboles d'un appareil ou les définitions de câble d'un
câble) ou `ids` (des objets), `entire_project` (tout le projet quelle que soit la portée),
`completed_only` (seulement les messages acceptés : ceux encore trouvés restent, ceux de la
portée qui ne sont plus trouvés sont listés sous `resolved`) et `scheme` (un schéma de vérification
du projet par son nom ou son ID, un fichier de schéma de vérification ou son JSON, pour cette
exécution seulement : deux schémas d'un projet donnent leurs propres messages pour le même projet), ainsi que `fail_on` (`error` ou `warning` : l'outil échoue quand un message de cette gravité ou d'une gravité supérieure est ouvert, avec le résultat en JSON sur la dernière ligne, pour les scripts et la CI). Un contrôle local doté d'une entrée
pour certaines pages (`readability`) n'est calculé que pour les pages de la portée ; tout autre
contrôle s'exécute en entier et garde ses messages sur les pages ou objets de la portée, un
message sans page ne fait donc partie que d'une vérification de tout le projet.

**Numéros de page et points d'interruption.** La vérification *Numéros de page utilisés
plusieurs fois* (`page_numbers`) avertit d'une page dont une page précédente a le nom complet,
sa désignation et son numéro : les renvois ne peuvent pas distinguer les pages. Des pages de
désignations différentes peuvent partager un numéro (`&EFS/1`, `&EMA/1`). La vérification *Sens des points d'interruption* (`interruption_directions`) avertit,
quand les points d'interruption vont de page en page, d'un point défini comme entrant sur la
première page de son nom ou comme sortant sur la dernière, et d'un point dont la page
suivante (ou précédente) du nom n'a aucun point qui y entre (en sort) ; les points de la
première page comptent comme sortants et ceux de la dernière comme entrants, quelles que
soient leurs flèches. Les points
d'interruption sans correspondant et les symboles non définis sont signalés par la
vérification *Appareils et points de connexion*.

**Normes** (vérification `standards`) : un projet peut chercher ses cadres, macros 3D,
modèles de page et sa table de styles de tracé dans une liste ordonnée de normes placées
avant General (`set_standards`). La vérification avertit quand un cadre utilisé par les pages
vient d'une norme plus bas dans la liste que la première qui a
des éléments de son type, afin qu'un cadre d'une norme inférieure ne soit pas pris par
erreur ; un élément épinglé à une norme (`pin_library_item`), General compris, est voulu et
n'est pas signalé.

**Lisibilité** (vérification `readability`, *Lisibilité des pages*) : les pages de
schéma, de vue d'ensemble et de graphiques sont dessinées comme elles sont imprimées,
une à la fois, et la vérification avertit là où un texte d'un élément chevauche un texte
d'un autre (deux blocs de repère) ou se trouve sur une liaison, une ligne ou le graphisme
d'un autre symbole. Les textes sont mesurés avec les largeurs de l'export PDF, de la
ligne de base à la hauteur des majuscules. Les textes et les lignes d'un même élément ne
comptent jamais les uns contre les autres : un symbole dessine les désignations de ses
points de connexion à ses connexions et ses textes en lui-même à dessein. Le message
nomme l'élément (son repère ou son texte) et ce qu'il rencontre : un texte, un symbole,
un fil par son numéro ou une ligne par son emplacement ; un clic sélectionne l'élément.

La vérification avertit aussi là où un texte empiète sur le cartouche ou sort de la zone de
dessin : l'intérieur du cadre et des bandes de colonnes et de lignes, au-dessus du
cartouche, jusqu'au cadre sur une page sans cartouche. Sur une page dont le cadre
est masqué, c'est toute la feuille ; dans un cadre avec son propre dessin, tout ce qui est à
l'intérieur des marges. Les textes du cadre et du cartouche ne sont jamais signalés. Un
texte plus petit que la hauteur minimale est signalé aussi, une fois par élément avec son
plus petit texte : sous la hauteur la plus petite comme erreur, sous la hauteur minimale
comme avertissement. Les textes qui font partie du graphisme d'un symbole (qualificatifs
comme `I>` ou les lettres d'un appareil de mesure, CEI 60617) ne doivent respecter que la
hauteur la plus petite. Trois réglages contiennent les limites, pour le projet ou un niveau
supérieur ([niveaux de réglages](../command-line.md)) : `project.min_text_height_floor` (la
hauteur la plus petite en mm, 1 sans valeur), `project.min_text_height` (la hauteur minimale
en mm, 1,8 sans valeur : la plus petite hauteur nominale de l'ISO 3098 ; 0 désactive l'une ou
l'autre ; une hauteur la plus petite au-dessus du minimum l'emporte) et
`project.text_clearance` (l'espace en mm que les textes de deux éléments doivent garder, 0
sans valeur : seuls les chevauchements sont signalés). Ils font partie des propriétés du
projet.

La taille d'un texte est sa hauteur nominale h de l'ISO 3098 : la hauteur de ses majuscules
en mm sur le papier. L'éditeur et les exports SVG, PDF et DXF dessinent chaque police de sorte
que ses majuscules aient cette hauteur (Helvetica et Arial à environ 1,39 fois la taille
comme taille de police, Ubuntu d'egui à environ 1,44 fois). Un projet créé avant que les tailles des textes soient des hauteurs des majuscules
demande une fois à l'ouverture ce que deviennent ses tailles : mises à l'échelle pour que les
textes s'impriment aussi hauts qu'avant (chaque taille fois 0,8975, 1,25 × 0,718), mises à
l'échelle et arrondies à 0,1 mm, ou gardées (les textes s'impriment alors environ 11 % plus
grands). La réponse est une étape de l'historique d'annulation ; la ligne de commande nomme
la commande `upgrade_text_heights` (`mode` `scale`, `scale_round` ou `keep`) au lieu de
demander.
