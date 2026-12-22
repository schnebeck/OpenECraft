# Éditeur de schémas

Pages, appareils et leur structure, renvois en direct, outils d'édition, navigateurs et enregistrement du projet. L'[interface utilisateur](../user-interface.md) liste les commandes et les touches.

![L'éditeur de schémas avec un circuit de puissance étoile-triangle, le potentiel L1 sélectionné mis en évidence, sa couleur de fil et sa section automatiques](../../images/schematic.png)

## Projets avec pages

Pages de schéma multifilaires (A3, 10 colonnes / 6 lignes, cartouche),
page de garde et pages de rapport générées. Navigateur de pages avec réorganisation.
Un cadre dessiné librement peut définir ses propres zones de chemin (colonnes et lignes de
largeur quelconque) ; ses textes, les renvois et les numéros de chemin les suivent.
Dans l'onglet du cadre, **Zones de chemin** › **Définir un par un** change les colonnes
et lignes régulières en zones dont les bords et tailles se modifient et s'affichent
sur l'aperçu ; **Régulier** revient à la grille.
La vérification *Zones de chemin des cadres* (`plot_frame_areas`) avertit des zones qui
se chevauchent, sont hors de la bordure ou n'ont pas de largeur ni de hauteur.

La page de garde intégrée (titre, description et un cadre avec société, auteur, date,
révision et nombre de pages) se modifie comme toute page : *Modifier la mise en page de la
page de garde* dans l'onglet *Modèles de page* du volet *Formulaires et cadres*, affiché tant qu'une page de garde est
ouverte (commande `edit_cover_layout`), place ses textes et son cadre sur la page comme
éléments à déplacer, modifier ou supprimer et désactive la mise en page intégrée pour cette
page (propriété de page *Mise en page de la page de garde*) ; les textes gardent des textes
spéciaux comme `{company}` comme valeurs et suivent donc toujours le projet. Le bouton de
copie d'une ligne de l'onglet *Modèles de page* fait de tout modèle de page, intégré aussi, un modèle
du projet (commande `copy_page_template`) ; une copie de la page de garde reçoit les mêmes
éléments, ainsi la page de garde propre à une société est mise en page une fois et insérée
de là.

## Conception orientée appareil

Les repères d'appareil (`-K1`, `-S3`, …) sont attribués automatiquement.
La fonction principale (bobine) et les fonctions auxiliaires (contacts) forment un seul
appareil. Sélectionnez une bobine et placez des contacts : ils lui sont affectés et
numérotés (13/14, 21/22, …).

## Boîtes d'appareil et points de connexion d'appareil

Alimentations, appareils de mesure et modules de commande sans symbole de bibliothèque :
*Insertion › Boîte d'appareil* dessine une boîte en pointillé de taille quelconque comme
nouvel appareil (`-A1`, avec son texte de fonction et ses articles comme tout autre
appareil ; sélectionnée, elle est redimensionnée aux poignées de ses coins et de ses
bords, les points d'un bord déplacé la suivent), *Insertion › Point de connexion d'appareil* place ses connexions un clic après
l'autre. Un point placé sur le contour d'une boîte appartient à l'appareil de la boîte,
part du bord sur lequel il se trouve et est numéroté à la suite (1, 2, 3 … ; `13` est
suivi de `14`) ; sa désignation (`L`, `N`, `PE`, `+24V`, …) se modifie dans ses
propriétés. Chaque point est une connexion à part entière, distincte des bornes : deux
points d'une boîte ne sont jamais reliés par la boîte, ils apparaissent comme `-A1:L`,
`-A1:N` dans les rapports des liaisons et de raccordement des appareils, et la
vérification signale une désignation utilisée deux fois sur un appareil. Les propriétés
d'un point nomment sa boîte d'appareil (une autre boîte l'affecte à cet appareil) ; un
point éloigné de sa boîte montre son repère d'appareil, sur sa boîte c'est la boîte qui
le montre. Sa désignation peut être glissée à n'importe quel endroit et alignée à gauche,
au centre ou à droite. Les propriétés d'une boîte fixent sa largeur et sa hauteur : les
points sur un bord qui se déplace l'accompagnent, leurs fils suivent. Le déplacement, la
rotation, la copie, le couper, la suppression et l'enregistrement comme macro prennent
une boîte avec ses points ; les copies deviennent un nouvel appareil avec leurs propres
points. Commandes : `add_device_box`, `update_device_box`,
`add_device_connections` (plusieurs à une distance donnée, désignations données ou
numérotées à la suite), `update_device_connection`, `list_device_boxes`.

Une boîte peut aussi prolonger un appareil placé ailleurs : donnez-lui le repère de
l'appareil et choisissez son *Rôle* dans les propriétés (`role` de `add_device_box` et
`update_device_box`). Une *Extension* ajoute des points de connexion à l'appareil, pour
un appareil trop grand pour une seule boîte ou un symbole de bibliothèque auquel il
manque des connexions. Ses points sont de nouvelles connexions, et une désignation que
l'appareil possède déjà est signalée comme utilisée deux fois. Une *Vue de connexions*
montre certains points de connexion que l'appareil possède déjà, par exemple seulement
l'alimentation d'une carte API sur la page de puissance ; cochez-les dans les propriétés
(`show_device_pins`) ou placez des points avec leurs désignations. Un point sur une vue
est le point de connexion qu'il montre : les fils qui y sont tracés appartiennent au
potentiel de ce point sur chaque page, les rapports listent la connexion une seule fois,
à partir du point propre de l'appareil, et la vérification signale une vue d'un point que
l'appareil n'a pas. Aucun des deux rôles n'est une seconde fonction principale. La boîte
montre un renvoi vers l'appareil, et la fonction principale de l'appareil vers ses
boîtes ; copiées sans l'appareil, ces boîtes lui restent attachées. Une boîte avec un
rôle mais sans appareil placé est signalée.

## Identifiants de structure (IEC 81346)

Les pages portent une fonction (`=A1`) et un emplacement
(`+CAB1`). Les appareils placés sur une page reçoivent sa structure (`=A1+CAB1-K1`) ; sur
la page, les repères et les renvois ne montrent que ce qui diffère de la structure de la
page (style EPLAN), les repères sont numérotés par structure, copier / coller déplace les
appareils dans la structure cible, modifier la structure d'une page peut entraîner ses
appareils. Le navigateur d'appareils regroupe par structure ; le cartouche montre le nom
complet de la page (`=A1+CAB1/3`).

Les **cadres de structure** (*Insertion › Cadre de structure*) donnent à une zone d'une
page sa propre fonction, son propre emplacement (ou lieu d'installation, produit) :
dessinez un rectangle (redimensionné aux poignées de ses coins et de ses bords quand il
est sélectionné) et réglez dans les propriétés les aspects qu'il remplace ; les
aspects vides sont hérités de la page ou d'un cadre englobant, les cadres imbriqués se
résolvent au plus intérieur. Un appareil appartient au cadre dans lequel se trouve le
point d'insertion de sa fonction principale : il reçoit la structure du cadre
(`=SYS+FIELD-S1` sur une page `=SYS+CAB1`), son repère sur la page omet ce que le cadre
montre, et son repère complet est celui qu'utilisent le navigateur, la numérotation, les
renvois et les rapports. Un aspect d'un repère égal à la structure autour du symbole est
hérité, tout autre est propre à l'appareil : déplacer la fonction principale dans un
cadre ou hors de celui-ci, ou déplacer, redimensionner, modifier ou supprimer le cadre,
renomme l'appareil (toutes ses fonctions) dans ses aspects hérités dans la même étape
d'annulation et conserve les siens ; un repère qui existe déjà est refusé et signalé au
lieu de fusionner deux appareils. Les propriétés du symbole montrent d'où vient chaque
aspect. Les cadres sont copiés, collés et enregistrés dans des macros avec leurs
appareils ; la vérification *Identifiants de structure* signale les cadres qui se
chevauchent sans que l'un soit à l'intérieur de l'autre, et les appareils à l'intérieur
d'un cadre dont le repère a une autre valeur pour un aspect que le cadre fixe.
Commandes `add_structure_box`, `update_structure_box`, `list_structure_boxes`.

Les **régions** font de même avec un contour de forme quelconque : un polygone d'au
moins trois sommets qui ne se croise pas lui-même. Un appareil dont la fonction
principale s'y trouve prend les aspects que donne la région, comme dans un cadre de
structure ; régions et cadres s'imbriquent selon leur géométrie, le plus intérieur
l'emporte (de deux de même taille la région ; de deux régions celle ajoutée en premier,
de deux cadres celui ajouté en dernier), et déplacer un appareil dans une région ou hors
d'elle le renomme dans la même étape d'annulation. Une région donne aussi des valeurs de
propriétés : une propriété utilisateur d'appareils, de fonctions, de bornes ou de points
de raccordement d'automate qui autorise une valeur par objet, définie avec
`inherit_from_region` prend, pour un objet sans valeur propre, la valeur de la région la
plus intérieure autour de lui qui en a une (les propriétés affichent *D'une région qui
le contient*) ; ces valeurs ne sont pas enregistrées sur les objets mais découlent de
l'endroit où ils se trouvent. Les régions sont copiées, collées et enregistrées dans des
macros et des modèles de page avec leurs appareils. Une région a un type, le `kind`
donné à `add_region` (`structure_box` par défaut) ; pour l'instant le type ne fait que
grouper les régions pour la vérification des chevauchements, et chaque type donne des
identifiants de structure comme un cadre de structure. La vérification *Identifiants de
structure* signale les contours qui ne forment pas de région (moins de trois ou plus de
1000 sommets, un sommet qui n'est pas un nombre ou se trouve à plus de 1000000 mm de
l'origine, aucune surface, côtés qui se croisent, se touchent ou se superposent) ; les
régions qui se chevauchent sans que l'une soit à l'intérieur de l'autre lorsqu'elles
sont d'un même type, donnent un même aspect ou une valeur d'une même propriété ; les
régions qui chevauchent ainsi un cadre de structure lorsque tous deux fixent un même
aspect ; les appareils sur le bord commun de deux régions qui leur donnent des valeurs
différentes ; et les appareils à l'intérieur d'une région dont le repère a une autre
valeur pour un aspect que la région donne. *Insertion › Région* en dessine une : cliquez ses coins, achevez le contour par un
double-clic, Entrée ou un clic droit, puis définissez son nom, son type, ses
identifiants et ses valeurs dans les *Propriétés* ; une région se sélectionne sur son
contour et ses coins se déplacent par leurs poignées. Les régions sont dessinées à
l'écran avec un contour en trait mixte, leur nom et leurs identifiants, et sont
omises des impressions et des exports. Un projet avec des
régions est écrit au format de fichier 10. Commandes `add_region`, `update_region`,
`delete_region`, `list_regions`, `get_regions_at`.

**Aspects et niveaux.** Outre la fonction et l'emplacement, les pages et les cadres de
structure peuvent porter une affectation fonctionnelle (`==`), un lieu d'installation
(`++`), un autre aspect (`#`) et un produit de niveau supérieur (`-`), dans l'ordre
d'un repère `==PRD=A1++HALL1+CAB1#S1-U1-K1` ; la *Gestion des identificateurs de
structure* choisit ceux que les pages utilisent. Un identifiant peut avoir des niveaux
séparés par un point (`=A1.P2`) : la gestion des identificateurs les montre en arbre,
et le navigateur d'appareils regroupe les appareils par niveaux. Renommer un niveau
renomme aussi les niveaux en dessous. *Monter* et *Descendre* changent la place d'un
identifiant parmi ceux de son niveau (commande `move_structure`, qui ordonne aussi les
codes d'un aspect de page) : l'ordre est enregistré avec le projet, suivi aussitôt par le navigateur
d'appareils et par les pages (et avec elles l'arbre des pages) à *Trier les pages par désignation*, rien n'est renuméroté, et un
identifiant ajouté plus tard à un niveau réordonné va à sa fin. Les projets qui utilisent ces aspects ou des
codes lettres sont écrits au format de fichier 3. Des modèles
commencent la structure d'une machine, d'une installation de procédé, d'une ligne de
fabrication, d'un réseau d'alimentation électrique ou d'un bâtiment avec des
identifiants d'exemple.

**Codes lettres.** *Gestion des identificateurs de structure › Codes lettres* choisit
comment s'écrivent les lettres des repères d'appareil : IEC 81346-2:2009 avec une
lettre (`-K1` relais, `-Q1` contacteur) ou deux lettres (`-KF1`, `-QA1`), IEC
81346-2:2019 (`-SJ1` bouton-poussoir) ou l'ancienne DIN 40719-2 (`-H1` témoin
d'avertissement). Les nouveaux appareils reçoivent le code de leur classe (relais,
contacteur, fusible, moteur …) : celle choisie dans la propriété *Classe des codes
lettres* de l'appareil, sinon celle du symbole de sa fonction principale (un relais avec
des contacts principaux est un contacteur ; un symbole utilisateur a la classe choisie
dans l'éditeur de symboles), sinon celle du groupe de produits de son article. La
vérification *Codes lettres des repères d'appareil* signale les repères qui ne
conviennent pas et les classes que le projet ne connaît pas, et *Renommer les
appareils* les renomme avec toutes leurs fonctions (un repère déjà pris reçoit le
numéro suivant). Sans choix, les appareils reçoivent les lettres de leurs symboles et
rien n'est vérifié. Les plugins ajoutent leurs propres schémas, aussi avec leurs
propres classes.

*Codes des classes* sous le choix liste chaque classe avec les lettres de ses symboles et
son code, et les codes peuvent y être modifiés : le schéma devient alors celui du projet
(*Codes lettres du projet*), en partant des codes du schéma choisi auparavant ; une
classe sans code donne à ses appareils les lettres de leurs symboles. Un modèle de projet
transmet les codes à chaque projet créé à partir de lui, ainsi une entreprise garde ses
lettres (`-QA1` contacteur, `-KF1` relais, `-TB1` alimentation) dans son modèle. Les
appareils déjà placés, et ceux copiés avec des pages ou des macros d'autres projets,
gardent leur repère jusqu'à ce qu'ils soient renommés. Ligne de commande :
`letter_schemes`, `list_letter_classes`, `list_letter_codes`, `set_letter_code`,
`renumber_devices --letter_codes`.

**Types.** L'aspect type de l'IEC 81346-1:2022 (`%`) est le type attribué dans la
propriété *Désignation de type (%)* d'un appareil, sinon la référence de type de son
article : le navigateur d'appareils regroupe les appareils d'après lui, et la liste des
appareils le montre dès qu'un appareil a son propre type. Commande
`list_type_designations`.

**Autres désignations.** Un objet peut avoir plusieurs désignations de référence, une
dans chaque structure à laquelle il appartient. Un appareil garde son repère et reçoit
les autres dans sa propriété *Autres désignations de référence*, une par ligne
(`=B2-K5`, ou `=B2` là où il garde son nom) : le navigateur d'appareils le montre aussi
dans ces structures et le trouve par elles, la liste des appareils les montre, renommer
un identificateur les renomme, et la vérification signale les identificateurs non
définis qu'elles contiennent, les désignations mal formées et celles qui sont le repère
d'un autre appareil.

**Type de document (`&`, IEC 61355).** Les pages peuvent aussi porter un type de
document, la quatrième partie de la désignation de page (`=F1+MC&EFS/3`) : il s'active
avec *Type de document &* dans la gestion des identificateurs de structure, où l'on
définit aussi ses codes, saisis ou repris d'un modèle (*Types de document IEC 61355-1
(DCC, exemples)*) ; leur ordre est l'ordre des pages. Toute classification convient, DCC
de l'IEC 61355-1, ICC de l'IEC/ISO 81355-1 ou une liste du client : les codes sont des
données du projet. Les propriétés de la page fixent le type de document d'une page. Les
appareils n'en héritent pas : il nomme la page dans les renvois, les signets PDF, les
sélections de pages (`&EFS` sélectionne toutes ses pages) et les cartouches
(`{page.document}`, `{page.document.description}`, `{page.designation}`).
L'*Arborescence des pages* de la gestion des identificateurs de structure choisit les
niveaux des pages groupées par structure (par ex. `=` → `+` → `&`) pour le navigateur, la
page web du serveur de projets, les signets PDF et la table des matières (une colonne
par niveau) ; les numéros de page peuvent compter par désignation, de sorte que `&EFS/1`
et `&EMA/1` existent tous deux, et *Trier les pages par désignation* range les pages
selon elle. Commandes : `define_structure` (aspect `document`),
`set_page --document`, `set_page_tree`, `sort_pages`.

## Renvois en direct

Les contacts montrent où se trouve leur bobine (`/3.4`), les bobines montrent une
image de contacts avec tous les contacts et leurs emplacements, les points d'interruption
renvoient à leurs homologues sur d'autres pages. *Liaisons › Renvois…* règle le format
(préfixe, séparateur, ligne, séparateur de ligne : `/3.4`, `3-4`, `/3.4.B`, `/3.4B`), quand la structure de la page
cible est montrée (quand elle diffère, toujours, jamais), comment la page cible est nommée
(son nom complet, ou seulement son numéro dans la section quand elle est dans la section
de la page du renvoi : `/19.4` au lieu de `/1.4.19.4` sur la page `1.4.14`), ce à quoi les points d'interruption renvoient (tous les autres
points, en étoile à partir du premier point, par paires dans l'ordre du schéma, ou en
chaîne de page en page ; la vérification signale un point sans partenaire) et si les
bobines dessinent une image de contacts. Commande : `set_cross_references`. Les listes
d'emplacements (rapports, vue d'ensemble API, borniers) nomment toujours la page complète.
Il en va de même d'un renvoi dont le nom court est aussi le nom complet d'une autre page
(une page `19` hors section à côté de `1.4.19`). *Par défaut pour les nouveaux projets*
sous le réglage de la page est un réglage utilisateur : le nom de page des projets créés
avec *Nouveau projet* (un modèle de projet apporte le sien).

Les entrées et sorties API renvoient à la fonction principale de leur carte, le boîtier
API ou la boîte noire portant le même repère (`/2.1`), et cette fonction principale les
liste, comme une fonction principale liste ses contacts ; les points sans un tel boîtier
ne renvoient à rien.

Une fonction principale liste ses contacts auxiliaires, et son image de contacts les
montre, dans l'ordre de la définition d'appareil : d'abord les contacts que définissent
les modèles de fonctions de ses articles, dans leur ordre, puis les autres par
désignation de point de connexion, les numériques d'abord (`13` avant `43`), puis les
autres (moins de caractères d'abord : `A1` avant `11a`), puis ceux sans ; les égaux
dans l'ordre du schéma. *N'afficher que le premier renvoi par type de représentation*
fait qu'un contact ne nomme que la première de plusieurs fonctions principales de son
appareil, et une fonction principale que sa première boîte d'appareil, au lieu de la
liste. Une fonction placée hors du cadre de plan n'est nommée que par sa page (`/3`) ;
les renvois qu'elle porte montrent toujours page et colonne des fonctions à
l'intérieur. *Renvois* dans *Placement des propriétés* d'une fonction et dans l'onglet
*Appareil* d'un appareil règle les renvois : *Automatique* comme dessiné jusqu'ici,
*Jamais* aucun, *Toujours* aussi ceux que montre déjà une fonction du même appareil
juste à côté ; une fonction sans valeur propre prend celle de son appareil (les
propriétés `function.xref_display` et `device.xref_display`, qui prennent aussi une
valeur de la définition de fonction ou du projet). *Jamais* omet aussi l'image de
contacts d'une fonction principale et le renvoi d'un point d'interruption.
Commandes : `set_cross_references --first_only`, `set_properties`.

Les bobines et les relais thermiques dessinent leur image de contacts sous le symbole, à
droite de ses points de connexion, de sorte qu'elle laisse libres les conducteurs de tous
les pôles. *Image de contacts des bobines et des relais thermiques* la désactive ; *Aussi
pour les autres appareils à contacts auxiliaires* en donne une aussi aux
disjoncteurs-moteurs, aux disjoncteurs et aux autres fonctions principales, qui liste
leurs contacts. *Sous le symbole* ou *En bas de la page* règle où elle se trouve ; un
symbole peut avoir son propre emplacement dans *Placement des propriétés*, et faire
glisser l'image de contacts d'un symbole sélectionné la place manuellement
(*Réinitialiser* la remet en place). *Contacts avec points de connexion* dessine une
ligne par contact avec ses points de connexion et son renvoi, et une ligne avec son propre
symbole pour une fonction auxiliaire qui n'est pas un contact (un déclencheur, une commande
motorisée), que la croix laisse au bloc du repère ; *Croix avec renvois*
dessine à la place la croix classique : un contact NO et un contact NF au-dessus d'une
ligne (les contacts principaux à leur gauche, s'il y en a) et, en dessous, les renvois des
contacts dans leurs colonnes, un contact inverseur dans les deux. Commandes :
`set_cross_references --contact_image_place --contact_image_form`, `place_contact_image`.

En chaîne, un point d'interruption sortant (sa flèche pointe à droite ou vers le bas) ne
renvoie qu'aux points entrants de la page suivante portant le même nom, un point entrant
(flèche à gauche ou vers le haut) qu'aux points sortants de la page précédente : un `+24V`
sur de nombreuses pages montre la page suivante et la précédente au lieu d'une longue
liste. Si le conducteur arrive en plusieurs points de la page suivante, le point sortant
les cite tous et chacun renvoie à lui. La première page renvoie à la suite, la dernière
en arrière ; des points sur une seule page renvoient les uns aux autres.

Le texte du renvoi est un modèle avec des espaces réservés, *Texte du renvoi* dans la
même boîte de dialogue : `{ref}` le renvoi comme ci-dessus (par défaut), `{page}` et
`{column}` de la contrepartie, `{label}` son nom, `{device}` le repère de l'appareil que
le conducteur atteint d'abord depuis la contrepartie (une borne, une broche de
connecteur ou un point de raccordement d'un appareil sur sa page), `{device.short}` ce
repère sans la structure égale à celle du point, `{pin}` son point de raccordement
(`A1`, la borne `3@2`, avec son point de raccordement `1:a`).
`{device.short}:{pin} {ref}` affiche `-XD1:1:a /3.2`. Un espace réservé sans valeur
emporte le texte jusqu'au suivant, de sorte qu'un point dont le conducteur n'atteint
aucun appareil n'affiche que `/3.2`. Un point d'interruption peut avoir son propre texte
dans sa propriété *Texte du renvoi*. Commande : `set_cross_references --interruption_text`.

Le nom et le renvoi d'un point d'interruption suivent la flèche : pour les points
horizontaux, le nom au-dessus et le renvoi au-dessous du conducteur, se terminant au
point de connexion, de sorte qu'ils restent à l'intérieur de la page à son bord ; pour
les points verticaux, à côté de la flèche (renvoi sous le nom). *Affichage*, dans les
propriétés, les place à la place au-dessus, au-dessous, à gauche ou à droite de la
flèche, pour tous les points sélectionnés à la fois (à droite d'une flèche vers la
droite : sur une ligne après sa pointe, pour des conducteurs distants de 4 mm) ; avec un
seul point sélectionné, chaque texte peut être glissé séparément sans déplacer le
symbole, et le bouton de réinitialisation revient au placement automatique. Les
positions sont enregistrées avec le projet et utilisées par les exports PDF, SVG et DXF ;
le renvoi reste un lien vers sa page.
Commande : `place_interruption_texts`.

Les textes peuvent être debout, comme sur les schémas où les points aux extrémités des
conducteurs verticaux sont libellés le long du conducteur. *Tourner le long d'un
conducteur vertical* dans les propriétés le fait pour un point vertical (la case est
désactivée pour les points horizontaux, dont les textes suivent déjà le conducteur) : le
nom et le renvoi sur une ligne à droite du conducteur, lus de bas en haut et partant du
point de connexion. Tourner met le côté sur automatique et supprime les textes placés
manuellement ; choisir ensuite un autre côté annule la rotation. Un texte placé
manuellement a son propre angle en degrés, dans le sens anti-horaire sur la page (90 : de
bas en haut), qui ne change pas quand le symbole est tourné ou symétrisé et que le
déplacement conserve. La commande accepte `along` (true ou false ; il exige le côté
`auto`, un autre côté donné avec lui est refusé, de même qu'un point horizontal) ainsi
que `label_angle` et `xref_angle` : sans décalages, 90 ou 270 sur un point vertical place
le texte le long du conducteur comme `along` (de bas en haut ou de haut en bas), tout
autre angle tourne le texte autour de son ancre actuelle, il faut alors donner aussi les
décalages (`label_x`, `label_y`, `xref_x`, `xref_y`). La réponse indique l'angle de chaque
texte et si les points sont tournés. Les anciens projets se chargent sans changement : un
texte sans angle est horizontal.

Dans l'éditeur, Ctrl + clic suit un renvoi (la touche qui ouvre les liens,
*Fichier › Paramètres › Touches et gestes*) : la page nommée s'ouvre et, pour un point
d'interruption, son correspondant est sélectionné et centré. Tant que la touche est
enfoncée, le pointeur est une main au-dessus d'un renvoi.

## Connectivité / potentiels

Les fils, les jonctions en T (avec points de connexion), les bornes,
les points de connexion de potentiel (L1, N, PE, +24V, …) et les points d'interruption
sont évalués en réseaux à travers les pages. Sélectionner un fil met en évidence tout son
potentiel.

## Édition

Sélectionner / sélectionner par fenêtre / déplacer avec des fils qui suivent et restent
orthogonaux, pivoter, refléter, copier / couper / coller (par le presse-papiers, les
appareils reçoivent de nouveaux repères ; sur une autre page aux coordonnées d'où ils ont
été copiés, sur leur propre page au pointeur), annuler / rétablir, textes, accrochage à la
grille, déplacement de la vue et zoom. Un fil attaché à quelque chose qui se déplace
garde sa direction : un coin ou une jonction à son extrémité éloignée y glisse le long du
fil (une jonction sur un rail de potentiel reste sur le rail), sinon le fil reçoit un
décrochement ou un tracé contournant ce qui gêne, et un fil qui ne peut pas être rendu
orthogonal sans toucher une autre connexion reste en diagonale. Les points de définition
de liaison et les lignes de définition de câble restent sur leurs fils à moins d'être
déplacés eux-mêmes ; une ligne qui ne peut pas rester exactement à travers ses fils reste
où elle est. Avec *Retracer les connexions des éléments déplacés*
(*Liaisons › Croisements de fils…*, désactivé par défaut), un tel fil est retracé avec
les coins qui le suivent, jusqu'au prochain point de connexion, à la prochaine jonction
ou dérivation, sur le chemin de moindre poids : sa longueur en pas de grille, 1,2 par
coude et 1,5 par fil croisé ; une liaison sans un tel chemin est rendue orthogonale comme
auparavant. *Lister un avertissement par ligne au lieu de reconnecter les appareils
déplacés* dans la même boîte de dialogue indique le niveau dont provient sa valeur ;
*Revenir au niveau supérieur* supprime la valeur du projet et *Utiliser comme ma valeur
par défaut* l'écrit dans le fichier de réglages de l'utilisateur, que prend chaque
projet sans valeur propre.

Un fil déplacé reste lui aussi connecté : son extrémité sur un point de connexion d'un
symbole qui reste reçoit un nouveau tronçon à partir de ce point (un décrochement à la
place là où le tronçon toucherait un autre point de connexion ou un autre fil), son
extrémité sur un fil traversant glisse le long de ce fil, et les autres fils au point y
restent ; un fil droit garde sa direction et arrive là où il a été glissé, un fil tenu
aux deux extrémités ne se déplace pas le long de lui-même. Les dérivations d'un rail
déplacé ne le suivent que perpendiculairement au rail, elles gardent donc leur place
quand le rail est déplacé le long de lui-même. *Édition › Conserver les connexions*
(activé par défaut) désactive cela ainsi que l'étirement des fils attachés, de sorte que
la sélection se déplace seule et quitte ses connexions ; maintenir Alt au début d'un
glissement inverse le réglage pour ce glissement. Pour déconnecter une extrémité,
sélectionnez le fil et faites glisser la poignée carrée à cette extrémité : seule cette
extrémité se déplace, elle se connecte à ce sur quoi elle est déposée et le fil reste
orthogonal. Commandes :
`move_items` (`keep_connections`), `move_wire_end`.

Aides à l'édition : *Édition › Accrochage aux objets* a six bascules (extrémité, milieu, intersection, centre, perpendiculaire, tangente) et montre un repère au point accroché ; perpendiculaire et tangente partent du dernier point ; tailles de grille de 1, 2, 4, 8 et 16 mm (Affichage), qu'une page de schéma, de vue d'ensemble ou graphique conserve comme la sienne avec *Conserver sur cette page* ou la ligne *Grille* des propriétés de la page (`set_page --grid`) ; sur une telle page, le menu *Taille de la grille* change la taille de la page, une modification qu'*Annuler* reprend et qu'une page validée refuse ;
les points de connexion et les extrémités de fil hors de cette grille (dessins importés,
boîtes d'appareil de taille quelconque) ajoutent des lignes de grille invisibles qui les
traversent, de sorte que le pointeur s'y accroche là où elles sont plus proches que la
grille, que des fils peuvent partir de tels points et que l'on peut se connecter à de
tels fils ; un symbole en cours de placement ou de déplacement s'accroche à partir de ses
propres points de connexion (et un fil déplacé à partir de ses extrémités), ils arrivent
donc sur de telles lignes et la connexion auto les relie ;
un champ de coordonnées dans la barre d'état (`x y` depuis le point de base ou `@dx dy` relatif au
dernier point, `@longueur<angle` en degrés, Entrée agit comme un clic de l'outil courant, dans le champ vide elle termine la forme) ; *Accueil › Aligner* (bords
ou centres), *Répartir* (régulièrement, horizontalement ou verticalement), *Déplacer la
sélection de…* et *Copie multiple…* (n copies à une distance fixe, nouveaux repères et
numéros de bornes) ;
les extrémités de fil attachées suivent. Commandes : `align_items`, `distribute_items`,
`copy_items`. *Accueil › Mettre au premier plan* et *Mettre à l'arrière-plan* dessinent
les symboles, textes, images et formes sélectionnés au-dessus ou en dessous des autres de
leur type (commandes `bring_to_front`, `send_to_back`).

**Coordonnées** (*Édition › Coordonnées*) : *Saisir des coordonnées…* (F8) ouvre une
petite fenêtre pendant qu'un outil de placement ou de dessin, ou *Définir le point de
base*, attend un point sur la page en cours : `x y` et `longueur<angle` partent du point
de base, `@dx dy` et `@longueur<angle` du dernier point et `!x y` de l'origine de la page
(toujours en mm, même quand la barre d'état compte en unités de grille ; degrés dans le
sens antihoraire). Un espace, une virgule ou un point-virgule sépare x et y, les décimales
prennent donc un point : `12.5 7.5`. Chaque point saisi agit comme un clic, et la fenêtre
reste ouverte tant que l'outil attend le suivant. Entrée dans le champ vide termine un
fil, une polyligne ou un polygone ; Échap annule d'abord la définition du point de base ou
le fil ou la forme en cours, comme sur la page, et ne ferme la fenêtre que lorsqu'il n'y a
plus rien à annuler. La fenêtre se ferme quand l'outil se termine, après un point de base
saisi avec l'outil de sélection et quand un autre document est en cours. *Définir le point
de base* (actif tant qu'il attend ; choisir un outil ou un autre document y met fin)
prend le prochain clic ou point saisi comme point de base du volet de page, marqué sur la
page par une croix dans un cercle (un `x y` saisi part du point de base affiché avant,
comme la barre d'état comptait ; `!x y` est un point de la page). Un volet de page a un
point de base : défini sur une autre page, il s'y déplace, et un second volet de page a le
sien. La barre d'état affiche alors la position du curseur sur cette page par rapport à
lui, marquée Δ, jusqu'à *Réinitialiser le point de base*. *Coordonnées en unités de
grille* compte les coordonnées de la barre d'état en pas de grille, marquées de × et de la
taille de la grille. *Incrément* est le pas des touches fléchées qui déplacent la
sélection ou le curseur clavier : la taille de la grille, sauf si un autre pas est choisi. Point de base,
incrément et unités de grille appartiennent à l'éditeur, comme le zoom, et ne sont pas
enregistrés dans le projet ; ouvrir ou créer un projet oublie le point de base. F8 et la
fenêtre agissent pour une page de la fenêtre principale et sont désactivés tant que la
page en cours est dans sa propre fenêtre ; là, utilisez le champ de coordonnées de la
barre d'état.

**Curseur clavier** (*Édition › Coordonnées › Curseur clavier*, F9) : un point de la page
que les touches déplacent, dessiné comme un carré à quatre branches, distinct du
réticule du pointeur. Les touches fléchées le déplacent de l'incrément. Tant que quelque
chose est sélectionné et que le curseur est masqué, elles déplacent la sélection comme
avant ; sinon la première touche fléchée affiche le curseur au pointeur (sinon au dernier
point ou au milieu de la page), sur les pas de l'incrément depuis le point de base. Maj
avec une touche fléchée saute au point d'insertion ou d'élément suivant dans cette
direction : points d'insertion et de connexion des symboles, jonctions, extrémités des
liaisons, textes et points des formes, d'abord le plus proche à moins de 45 degrés de la
direction (Alt avec une touche fléchée reste *Vue précédente* et *Vue suivante*). Entrée
clique au curseur avec l'outil en cours : elle sélectionne, place un symbole ou un texte
ou ajoute un point à une liaison ou une forme ; Entrée de nouveau sur le dernier point
placé termine la liaison, la polyligne ou le polygone. La barre d'état affiche la
position du curseur par rapport au point de base, et la vue suit le curseur quand il
quitte le volet de la page. Bouger ou appuyer la souris sur la page rend la page au
pointeur ; F9 affiche ou masque le curseur. Les touches restent à un champ de texte qui a
le clavier ; elles se changent dans *Fichier › Paramètres › Touches et gestes*.

## Textes

Textes libres avec rotation (0 … 359°, par exemple lisibles vers le haut le long d'un
bornier), alignement à gauche / centré / à droite, un ancrage vertical, retour à la ligne
à une largeur fixée, un facteur de largeur des lettres (0,8 : écriture étroite ; dessinée
ainsi à l'écran et dans les exports SVG, PDF et DXF / DWG), gras / italique / souligné,
une bordure et un arrière-plan opaque, et un hyperlien
(Ctrl + clic l'ouvre ; cliquable dans l'export PDF et SVG). Un double-clic sur un texte
libre le modifie sur la page : Entrée ou un clic à côté garde le texte (une étape
d'annulation), Maj + Entrée coupe la ligne, Échap le laisse tel qu'il était. Les **textes spéciaux**
montrent des propriétés du projet et de la page n'importe où sur une page : les
espaces réservés tels que `{page}`, `{project}` ou `{prop:Name}` (les mêmes que dans les
cartouches, Insertion › Texte spécial) sont remplis quand la page est dessinée. Un
**texte de fonction de chemin** (Insertion › Texte de fonction de chemin) est le texte de
fonction de toutes les fonctions de sa colonne qui n'en ont pas en propre ; la liste des
appareils, les plans de bornes, de connecteurs et de l'API l'utilisent. Les textes
tournent avec une sélection pivotée ; l'import DXF / DWG conserve la rotation et
l'alignement des textes. Ligne de commande /
MCP : `add_text`, `update_text`.

## Graphiques de schéma

Lignes, rectangles, cercles, ellipses, arcs, secteurs (*Insertion › Graphiques › Secteur* :
centre, point de départ et point d'arrivée, fermé par les deux rayons), polylignes,
polygones, splines (*Insertion › Graphiques › Spline* : une courbe lisse passant par les
points cliqués, une courbe de Catmull-Rom centripète, ouverte ou fermée par *Courbe fermée*
dans ses propriétés ; courbes de Bézier dans l'export PDF et SVG, polyligne le long de la
courbe dans l'export DXF et DWG) (épaisseur, couleur, pointillé, rempli), cotations (alignées / horizontales /
verticales, échelle, unité), images PNG / JPEG (aussi dans l'export PDF et SVG).
**Calques** (navigateur › Calques) : visible, verrouillé, imprimé, couleur, type de trait, épaisseur, hauteur de texte,
gras / italique, transparence et nom du style de tracé ; les nouveaux éléments vont sur le calque par
défaut de leur type ; export DXF / DWG par calque. *Monter* et *Descendre* changent l'ordre de la liste (commande
`move_layer` ; renommer et supprimer sont `rename_layer` et `remove_layer`) ; l'ordre ne sert qu'à
l'affichage et ne change pas ce qui est dessiné au-dessus. *Exporter…* et *Importer…* du volet Calques transmettent les calques avec
leurs paramètres à d'autres projets sous forme de schéma de paramètres (le schéma complet
les contient aussi).

**Extrémités en flèche :** les lignes, arcs, polylignes et splines ouvertes prennent une
pointe de flèche à leur début et à leur fin (*Flèche au début* et *Flèche à la fin* dans
leurs propriétés : pas de flèche, flèche ouverte, fermée ou pleine ; ligne de commande /
MCP : `set_shape_arrows`). La pointe grandit avec l'épaisseur du trait (2,5 mm de long, dix
fois l'épaisseur des traits plus larges), suit une courbe et se dessine de la même façon à
l'écran et dans l'export PDF, SVG et DXF / DWG ; le trait s'arrête à la base d'une pointe
fermée ou pleine.

**Types de trait :** outre les traits intégrés continu, pointillé, trait mixte, pointé et
trait double point, un projet a une **table des types de trait** (volet Calques, *Types de
trait* ; ligne de commande / MCP : `list_line_types`, `set_line_type`, `remove_line_type`).
Une entrée a un motif en mm (au-dessus de 0 un trait, en dessous de 0 un espace, 0 un
point, p. ex. `6 -1.2 0.4 -1.2`), une longueur de motif qui l'étire, un indice de couleur
(couleur AutoCAD 1 à 255) pour les traits sans couleur propre et une projection : à nouveau
à chaque coin ou en continu sur tout le contour (les courbes continuent toujours). Une
forme prend un type de trait et sa propre longueur de motif dans ses propriétés (*Type de
trait*, *Longueur du motif* ; `set_shape_line_type`), un calque dans le volet Calques
(`set_layer_line_type`). Les motifs sont dessinés en traits, de la même façon à l'écran et
dans l'export PDF, SVG et DXF / DWG. Les projets sans la table s'écrivent comme avant ; les
versions antérieures dessinent un tel trait en pointillé.

**Tableau des segments :** les propriétés d'une ligne, polyligne, d'un polygone, d'une
spline, d'un rectangle, cercle, d'une ellipse, d'un arc ou d'un secteur listent ses points
avec leurs coordonnées (à partir du point de base de la page s'il y en a un) et les tronçons
droits entre eux avec leur longueur et leur angle, tous saisissables : une longueur ou un
angle saisi déplace le point d'arrivée de son tronçon, le centre déplace toute la forme, un
coin d'un rectangle garde le coin opposé. Les points des polylignes, polygones et splines
s'insèrent au milieu d'un tronçon et s'y suppriment. Les arcs et les secteurs prennent un
*Angle de départ* et un *Angle d'arrivée* saisis ; les angles se comptent dans le sens
antihoraire à partir de 0 vers la droite. Ligne de commande / MCP : `get_shape_segments`,
`set_shape_point`, `set_shape_segment`, `set_arc_angles`, `insert_shape_point` et
`remove_shape_point`.

Un élément sélectionné montre des **poignées** qui changent sa taille ou sa forme quand on
les fait glisser, sur la grille : les coins et milieux des bords des rectangles, ellipses,
cadres de structure et boîtes d'appareil, les coins des images (le rapport d'aspect est
conservé), les extrémités et sommets des lignes, polylignes, polygones et cotations, les points par lesquels passe une spline,
quatre points d'un cercle pour son rayon et les deux extrémités d'un arc ou d'un secteur. Une **poignée
de rotation** ronde au-dessus d'une forme, d'une image ou d'un texte sélectionné le fait
pivoter autour de son milieu, par pas de 15° (1° avec Alt enfoncé), l'angle s'affichant
à côté du pointeur ; les rectangles, ellipses et images gardent l'angle (*Rotation* dans
leurs propriétés) et leurs poignées le suivent, les autres formes font pivoter leurs
points. Les propriétés
d'une forme montrent sa taille : la largeur et la hauteur des rectangles et des ellipses,
la longueur des lignes et le rayon des cercles, arcs et secteurs se saisissent, la taille et la longueur du
contour des autres sont affichées. L'**échelle** d'une page (propriétés de la page,
`set_page scale`, 1 : 50 vaut 50) est la longueur réelle par millimètre sur la page : les
tailles des formes y sont affichées et les nouvelles cotations y mesurent, pour des plans
d'implantation et des plans d'étage simples dessinés à l'échelle.

Ligne de commande / MCP : `add_shape` dessine une ligne, un rectangle, un cercle, une
ellipse, un arc, un secteur, une polyligne ou un polygone avec ses points, son type de
trait (continu ou pointillé), son épaisseur de ligne, sa couleur, son remplissage et son
calque, et renvoie son ID ; `update_shape` modifie ses points et son stylo. `spline`
fait d'une polyligne ou d'un polygone la courbe lisse passant par ses points. Une forme est
dessinée en trait mixte sur un calque de ce type de trait.

## Croisements de fils et connexions en T

Les fils qui se croisent sans connexion sont dessinés comme un simple croisement, ou le
fil vertical (ou horizontal) saute par-dessus l'autre avec un **arc**, un **pont** carré
ou un **écart** ; les sauts rapprochés sur un fil n'en forment qu'un. Les connexions en T
montrent un **point**, un **gros point** ou **pas de point** (un T simple) ; une
connexion de quatre fils ou plus garde toujours son point, afin de ne jamais ressembler à
un croisement. *Liaisons › Croisements de fils…* règle les deux avec un aperçu ; le
réglage est enregistré avec le projet et dans les schémas de paramètres et s'applique de
la même façon à la zone de dessin et à l'export PDF, SVG et DXF. Ligne de commande / MCP :
`wire_settings` (`jump` : none, arc, bridge, gap ; `jump_wire` : vertical, horizontal ;
`tee` : dot, large_dot, none ; `reroute` ; `source_by` : placement, tag_order). La même
boîte de dialogue fixe l'extrémité d'une liaison qui en est la source ([Source et
cible](connections.md#source-et-cible)).

Un fil qui se termine sur le point de raccordement d'un appareil appartient à ce point :
un fil qui passe sur ce point n'y est pas connecté (pas de connexion en T, pas de point),
sauf si un symbole de liaison les relie. Un fil tiré d'une borne dont le point de
raccordement se trouve sur un fil qui passe reste donc séparé de ce fil.

## Routage

La connexion auto trace des fils entre des points de connexion libres qui se font face
quand des symboles sont placés ou déplacés ; pendant qu'un symbole est placé ou déplacé à
la souris, de fines lignes pointillées montrent les fils qu'elle tracerait ; l'outil fil
peut contourner les symboles et les autres fils
(A) ; les tronçons de fil colinéaires peuvent être réunis. Aussi sous forme de commandes
`route` / `autoconnect`.

## Placement des propriétés

Faites glisser le bloc de repère d'un symbole sélectionné ; placez d'autres propriétés
de l'appareil (description, numéro d'article / de type, fabricant, désignation, points de
connexion, structure) à côté.

Les désignations des points de connexion sont placées à côté du trait de leur point de
connexion, déplacées le long de celui-ci, de l'autre côté ou à côté du fil là où les
graphiques du symbole, des fils, des symboles voisins ou les autres textes du symbole
gênent. Faites-en glisser une d'un symbole sélectionné pour la placer à la main, ou
choisissez gauche, droite, au-dessus ou en dessous pour chacune dans *Placement des
propriétés* ; *Réinitialiser* la ramène au placement automatique. Le placement tourne et
se reflète avec le symbole et ne déplace jamais le point de connexion. Commande :
`place_pin_label`. La désignation d'un symbole à un seul point de connexion (tel qu'un
point de connexion d'appareil) se glisse librement et garde son alignement.

Un symbole personnel peut indiquer le côté où chaque désignation est essayée d'abord :
sélectionnez un point de connexion dans l'éditeur de symboles et choisissez *Côté de la
désignation*. Donnez le même côté aux points de connexion supérieurs d'un disjoncteur
tétrapolaire, et 1, 3, 5 et 7 restent sur une ligne là où quelque chose en écarterait
sinon une. Le côté tourne et se reflète avec chaque symbole placé ; des textes ou des fils
gênants déplacent toujours une désignation, et un côté choisi sur un symbole placé passe
en premier. Commande : `set_pin_designation_side`.

Chaque point de connexion d'une fonction placée a un identifiant stable qu'il garde quand
le symbole est remplacé par un autre, quand son symbole de bibliothèque gagne ou perd des
points de connexion et quand le projet est enregistré puis rouvert (un symbole de
bibliothèque garde chaque point sur la broche de sa désignation) ; un point que le nouveau
symbole n'a pas est supprimé, un remplacement du symbole le signale, et son identifiant
n'est jamais redonné.
Un point porte aussi des attributs logiques : sa désignation, une description, son type
(électrique, fluide ou interne, d'après le symbole), le type de signal et de potentiel, le
sens (in, out, both, none), le raccordement, le nombre de connexions qu'il accepte, les
types de pont qu'il accepte, le report de potentiel et le type de raccord fluide. Les
formats les lisent comme propriétés de `connection_points` (par exemple `id` ou
`direction`). Commandes : `list_points`, `set_point_property`, `reset_point_property`.

Placé automatiquement, le bloc de repère se trouve à gauche d'un symbole vertical et
au-dessus d'un symbole horizontal. Là où il heurterait un symbole voisin, il passe de
l'autre côté, au-dessus ou au-dessous, selon ce qui est le premier dégagé de symboles et
de fils avec toutes ses lignes, renvois compris. Le repère d'une fonction située juste à
côté d'une fonction du même appareil dans la même rangée (comme des parafoudres dessinés
pôle par pôle) est montré une seule fois, à la première d'entre elles, comme le repère de
bornier d'une rangée de bornes et le repère de connecteur d'une rangée de broches et de
douilles ; de même pour les renvois que la première montre aussi (un contact principal à
côté d'un contact auxiliaire garde les siens). Un bloc de repère placé à la main reste
où il est.

Les entrées et sorties API écrivent leur repère de carte et leur adresse dans des champs
à elles ; leur bloc de repère contient leur texte de fonction et se place, se déplace et
se règle dans *Placement des propriétés* (*Affichage* dans les propriétés) comme celui
des autres symboles.

## Mode texte

*Édition › Mode texte* (Maj + T) affiche chaque texte des symboles et fils sélectionnés
dans un cadre en tirets : le bloc de
repère, les propriétés placées, les désignations des points de connexion, les textes des
points d'interruption, l'image de contacts, les textes que le symbole écrit lui-même d'après son appareil (numéro et repère de bornier d'une borne, désignation ; seul ce qui est modifié est conservé comme défini par l'utilisateur à ce symbole, le reste suit le symbole), les étiquettes placées des fils (numéro,
couleur, section, âme, câble) et les textes des âmes. Un champ sans valeur a aussi un cadre
et affiche son nom en gris au-dessus ; un clic dedans saisit sa valeur sur place, un double-clic le
fait pour tout champ qui a une valeur propre. Un clic donne une poignée à un champ : faites-le
glisser et la ligne de base de sa première ligne tombe sur la grille de la page (Alt : librement ; pour un texte incliné, la grille tourne avec lui, si bien que les textes de même angle s'alignent), tournez-le par sa poignée de rotation (comme la poignée d'un symbole : pas de 15°, 1° avec Alt), rendez son cadre plus étroit ou plus large par ses poignées
latérales, et le texte revient à la ligne au cadre. La barre en dessous règle la hauteur du
texte, gras et italique, l'alignement, l'angle, le calque et la largeur du cadre, pour
autant que le texte les ait, et *Réinitialiser* le remet à sa place automatique. Ctrl + clic sur un autre symbole ou fil montre aussi ses textes. Ctrl + clic
ou un cadre donne une poignée à plusieurs champs, qui sont alors déplacés et mis en forme
ensemble ; les flèches les déplacent pour que la ligne de base de la première ligne tombe
sur la ligne de grille suivante, Alt + flèche de 0,1 mm ; Ctrl + A donne une poignée à tous les textes affichés qui ont une valeur, et où que l'on saisisse le groupe, c'est le premier texte de l'objet sélectionné en premier qui tombe sur la grille ; *Appliquer à la sélection* dans la barre donne à chaque objet sélectionné du même symbole les emplacements et réglages de tous les textes de l'objet sélectionné en premier ; Tab et Maj + Tab passent la poignée au texte suivant et au précédent dans l'ordre
de lecture. Pendant le glissement, une ligne fine relie chaque texte à son symbole ou à son
fil : une étiquette placée d'un fil va au milieu du fil droit de sa connexion le plus proche
de l'endroit où elle est déposée, aussi sur un autre fil de la même connexion. Un clic sur
un autre symbole ou fil affiche ses textes à la place, un clic à côté de tous les objets
aucun. Le mode texte s'active et se désactive : il commence aussi sans sélection et reste
actif jusqu'à ce qu'Échap ou *Édition › Mode texte* le termine (un autre outil le termine
aussi). Les places sont enregistrées avec le projet,
chaque impression et chaque export les montre.

Plusieurs champs avec poignée ont un cadre commun. Ils sont déplacés ensemble, le texte saisi
tombant sur la grille ; la poignée de rotation de ce cadre les tourne en groupe autour de son
milieu, l'angle de la barre tourne chacun autour de sa propre place. Ils sont mis à la même largeur de cadre et réglés ensemble par la barre ; un clic sur
l'un d'eux garde les autres et y met les poignées. Le bloc de repère a sa propre hauteur de
texte (les autres lignes en proportion), gras et italique, alignement, angle et largeur de
cadre, et chaque export le dessine ainsi. *Abandonner* ramène les textes avec
poignée à leur état au début du mode texte (ou quand leur symbole ou fil l'a rejoint) ;
*Réinitialiser* les remet à leur place et à leurs réglages automatiques.

Le mode texte agit aussi dans la vue de face de l'implantation de l'armoire (*Édition ›
Mode texte*, Maj + T, ou *Mode texte* dans le menu contextuel de la sélection) : il encadre
les étiquettes des éléments sélectionnés, puis de l'élément cliqué (le repère d'un appareil, la section et la longueur
de coupe d'un rail, d'une goulotte ou d'une barre, la référence d'un accessoire), qui sont
glissées sur la grille de l'implantation, tournées, dimensionnées, dotées d'une largeur de
cadre, mises en forme, ramenées et réinitialisées de la même façon ; les pages de
l'implantation les dessinent ainsi.

Les autres vues dessinées ont le même mode texte, par un bouton *Mode texte* qui leur est
propre ou Maj + T sur le dessin : l'éditeur de symboles (les textes, champs et blocs
d'attributs du symbole : place, hauteur, alignement et angle), l'éditeur de cartouches (les
textes du cartouche, fixes et à champs : place, hauteur, gras, italique, alignement et
angle) et le plan d'installation du câblage de terrain (les noms des contours et des
tronçons et les repères des emplacements : place, hauteur, gras, italique et angle, la
hauteur en mètres de l'installation). Cadres, poignées, pas de rotation, barre, Ctrl + clic,
cadre autour de plusieurs, Tab, flèches et *Abandonner* agissent comme ci-dessus ; les
textes d'un symbole et d'un cartouche n'ont pas de place automatique, leur barre n'a donc
pas de *Réinitialiser*. Les lignes d'un bloc d'attributs tourné continuent de se suivre en
travers de son texte.

Dans le plan d'une pièce, *Édition › Mode texte* (Maj + T) encadre les numéros et longueurs
des murs et des cloisons, les noms des armoires qui s'y trouvent et les repères des éléments
posés au sol : place, hauteur, gras, italique et angle, avec *Abandonner* et
*Réinitialiser*. Un texte dont la hauteur est fixée la garde en mm de la pièce ; les autres
restent aussi hauts à l'écran à tout zoom.

## Rechercher

**Rechercher** (*Accueil › Rechercher…*, `Ctrl+F`) : cherche dans tout le projet (noms et
descriptions de pages, repères d'appareil, textes de fonction, textes libres, numéros de
fils, bornes et broches, câbles, numéros d'article, descriptions) avec les options de
casse et de mots entiers, saute aux résultats et remplace du texte dans les textes
libres, les textes de fonction et les descriptions (les pages validées restent telles
quelles). Commandes : `find`, `replace_text`.

## Navigateurs

Pages (au choix regroupées par structure avec les descriptions de la
gestion des identificateurs de structure), appareils (sélectionner sur la page, placer
d'autres fonctions, renommer), liaisons (filtrer, montrer, sélectionner, ajouter une
définition de liaison), câbles (conducteurs dans leur ordre avec leurs fils, *Monter* / *Descendre*, définitions de câble,
tracer une définition de câble), calques et le contrôle.
L'onglet *Non placés* liste ce que les données du projet possèdent mais pas le schéma :
les canaux des cartes API ayant une description d'appareil qui n'ont pas de symbole
d'entrée / de sortie (avec leur adresse), les fonctions des articles affectés qu'aucun
symbole n'utilise (bobines, contacts avec leurs désignations), et les potentiels définis
dans le projet qu'aucun point de connexion de potentiel ne porte encore ; faites-en
glisser un dans la page (ou cliquez dessus, puis dans la page) pour le placer avec
repère, adresse et désignations. Commande :
`list_unplaced`.

La commande `list_placements` liste où un appareil apparaît : ses symboles sur les pages et
ses éléments dans l'implantation d'armoire, chacun avec son type de représentation
(`multi_line`, `single_line`, `overview`, `pid`, `fluid`, `graphics`, `panel_2d`), sa
position et si ses points de connexion sont évalués (`analysed`) ; un appareil placé nulle
part a une liste vide.

## Langues

Anglais, allemand, français, espagnol, portugais (Brésil), italien, néerlandais,
polonais, tchèque, russe, ukrainien, turc, suédois, danois, finnois, hongrois, roumain,
chinois (simplifié), japonais et coréen (*Affichage › Langue* ; l'éditeur et le
gestionnaire d'articles retiennent le choix et démarrent dans la langue du système / du
navigateur si elle est prise en charge).
Le chinois, le japonais et le coréen sont fournis avec des polices intégrées
(sous-ensembles de Noto Sans SC / JP / KR) ; les textes du projet dans ces écritures
utilisent aussi les polices CJK du système sur le bureau, à l'écran et dans les exports
PDF (incorporées en sous-ensemble).

## Textes du projet en plusieurs langues

Les textes de fonction, les descriptions de page, les textes
libres et les descriptions sont écrits dans une langue source ; le dictionnaire de
traduction du projet (*Données de projet › Langues du projet…*) les traduit ligne par
ligne dans un nombre quelconque de langues cibles, avec export / import CSV pour les
traducteurs et une vérification des textes non traduits. *Données de projet › Exporter en
PDF dans la langue* (ligne de commande : `export` avec `language`) sort la documentation
par langue – les textes du projet à partir du dictionnaire, les rapports et les
cartouches dans cette langue (anglais, allemand, français, espagnol ; les autres langues
reçoivent des titres de rapport en anglais).

## Modèles de projet

**Modèles de projet** (dans l'esprit des projets de base d'EPLAN) : *Fichier › Nouveau ›
Nouveau projet à partir d'un modèle* part d'un modèle intégré (projet IEC 60204-1 vide ;
machine avec page de garde, table des matières, pages de schéma structurées et pages de
rapport ; tableau de distribution avec vue d'ensemble unifilaire, rapports de
climatisation et de court-circuit) ou de n'importe quel fichier de projet ; *Enregistrer
comme modèle de projet…* écrit le projet courant sans révisions, points de contrôle, révision,
marques de câblage ni messages de vérification acceptés.
Ligne de commande : `new_project --template Machine` (ou un fichier) ; `new_project
--example <name>` part d'un [projet d'exemple](../../../README.md#example-projects).

Les **modèles paramétrés** demandent des valeurs quand un projet est démarré à partir
d'eux et en calculent d'autres par des formules : les modèles fournis *Démarreur moteur
direct*, *Démarreur moteur étoile-triangle* et *Démarreur moteur inverseur* demandent la
machine entraînée, la puissance assignée, la tension du réseau, cos phi, le rendement et
s'il faut ajouter les pages de rapport, et dimensionnent le démarreur à partir d'eux –
courant assigné (7,5 kW sous 400 V : 14,6 A), plage de réglage du disjoncteur moteur
(10 - 16 A), contacteurs (AC-3), section du circuit moteur et articles du catalogue
intégré. Les valeurs remplissent les espaces réservés `{NAME}` dans les textes du projet
(repères, textes de fonction, textes, données d'appareil, références d'article,
descriptions de page) ; une page avec une condition (`REPORTS=yes`, écrite comme dans le
configurateur) est omise quand elle n'est pas remplie. Une formule connaît les nombres,
les `"textes"`, les noms des paramètres et des formules qui la précèdent, `+ - * / ^`,
les comparaisons, `&` (joint des textes) et `sqrt`, `abs`, `round`, `ceil`, `floor`,
`min`, `max`, `if` et `step(x, limite, valeur, …, sinon)`, la valeur de la première
limite que `x` ne dépasse pas.

Le volet *Données de base › Paramètres du modèle* montre le projet ouvert en tant que
modèle : nom, description, paramètres (libellé, unité, valeur par défaut, choix),
formules avec leurs valeurs et la condition de chaque page. *Enregistrer comme modèle de
projet…* enregistre le projet dans le **dossier des modèles**
(`OpenECraft/data/templates` dans le dossier de données de l'utilisateur, ou le dossier
de `OPENECRAFT_TEMPLATES` ; dans le navigateur, le stockage de l'éditeur), où la ligne
de commande le trouve aussi, et *Exporter comme fichier…* écrit un fichier de modèle à
transmettre. Les modèles du dossier figurent à côté de ceux fournis dans *Nouveau projet
à partir d'un modèle* ; un modèle portant le nom d'un modèle fourni prend sa place :
on étend ainsi un modèle fourni en le modifiant (*Modifier le modèle* dans le menu de sa
vignette ouvre le modèle lui-même) et en l'enregistrant sous son nom. Ligne de commande :
`list_project_templates`, `template_values`, `new_project --template "Motor starter
direct on line" --values '{"POWER_KW": 7.5}'`, `new_project --edit`,
`save_project_template`, `delete_project_template` et les commandes `get_template`,
`set_template`, `set_template_parameter`, `set_template_formula`,
`remove_template_parameter` et `set_page --condition`.

**Créer, ouvrir et copier des projets :** un projet créé à partir d'un modèle demande
son nom, son créateur et sa date, préremplis avec le créateur du modèle (sinon le nom de
l'utilisateur) et la date du jour ; laissé vide, le nom est *Nouveau projet* (ou celui
que calcule un modèle à paramètres), le créateur celui du modèle et la date celle du
jour ; les modèles utilisés récemment viennent en premier. Un fichier ou un dossier de
projet déposé sur une fenêtre remplace le projet de cette fenêtre. Dans le navigateur,
seuls des fichiers peuvent être déposés (un dossier s'ouvre avec *Fichier › Ouvrir*), et
*Enregistrer* télécharge de nouveau un projet déposé au lieu de réécrire le fichier. Sous
Linux, le dépôt demande X11 ou XWayland tant que la bibliothèque des fenêtres ne le gère
pas sous Wayland : lancez le programme sans `WAYLAND_DISPLAY` (`env -u WAYLAND_DISPLAY
openecraft`), le Flatpak avec `flatpak run --nosocket=wayland --socket=x11 io.github.nilres.OpenECraft` ; *Fichier › Ouvrir* fonctionne partout. Les
projets récents de *Fichier › Ouvrir* (groupés selon ce jour) et de la page d'accueil montrent le jour où chacun
a été ouvert pour la dernière fois et comment il est enregistré (dossier de projet,
fichier de projet, projet fractionné, archive) ; l'étoile en épingle un en haut de la
liste. *Fichier › Copier le projet…* enregistre une copie sous un autre nom avec ce
qu'elle doit contenir : le projet entier, le projet entier sans rapports, les données
d'en-tête uniquement (propriétés, paramètres, formulaires, symboles et articles, une page
vide) ou les données d'en-tête et pages interactives (ni pages de rapport, ni plans de
perçage, ni vues du modèle). Une copie qui laisse de côté des pages d'un sous-projet n'est
plus un sous-projet. La copie d'un dossier de projet garde ses modèles (et celle du projet
entier son historique). La base de données de projets copie de même les projets
sélectionnés dans un dossier ; ligne de commande : `copy_project`. Un nom de projet peut
contenir n'importe quel caractère ; un fichier nommé d'après lui reçoit `_` à la place
des caractères que les systèmes de fichiers refusent et de `;` (`\ / : * ? " < > | ;`),
et la ligne de commande refuse un nom donné au fichier d'une copie qui en contient un,
avec la liste de ces caractères. Rien n'est écrasé.

## Enregistrement

Fichiers de projet JSON (`.oec`) ; le projet courant et la base de données d'articles
sont aussi enregistrés automatiquement (compressés) dans le dossier de données de
l'application sur le bureau et dans IndexedDB dans le navigateur, dont le stockage local
ne contient qu'environ 5 Mo (jusqu'à ce que la première écriture dans IndexedDB
réussisse, ils sont aussi conservés dans le stockage local).
