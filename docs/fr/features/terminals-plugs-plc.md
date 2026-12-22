# Borniers, connecteurs, API et marquage

Les borniers avec bornes à étages et accessoires, les connecteurs, les cartes API avec l'échange vers les outils de programmation d'API, et les repères pour l'atelier.

Une nouvelle borne rejoint avec le numéro suivant le bornier de la dernière borne placée ou sélectionnée ; sans celle-ci, elle commence au numéro 1 un nouveau bornier avec le prochain repère libre (`-X2` quand `-X1` existe), nommé selon le format des repères d'appareil du projet.

Avec un **sens de recherche** (Gauche, Droite, Haut ou Bas), une nouvelle borne rejoint plutôt le bornier de la borne la plus proche dans ce sens depuis l'endroit où elle est placée, et un contact ou une autre fonction sans repère propre prend le repère de l'appareil le plus proche portant sa lettre ; s'il n'y en a aucun dans ce sens, elle commence un nouveau bornier ou un nouvel appareil, et tant qu'elle est attachée au curseur elle affiche le repère qu'elle prendra ou `-X?`. Le projet le définit avec le paramètre *Sens de recherche de la reprise du bornier et du repère* (`set_setting search_direction Left`, aussi au niveau de l'entreprise, du poste de travail ou de l'utilisateur), une page le remplace par la propriété du même nom (`set_properties` avec `page.search_direction` ; vide : comme le projet). Sans sens de recherche, les bornes et les contacts rejoignent comme avant le dernier bornier ou appareil placé.

## Éditeur de borniers

Ordre des bornes (monter / descendre, trier ; `move_terminal` place une borne devant une autre, et une nouvelle borne prend sa place parmi ses voisines selon sa désignation), renumérotation 1 … n,
**ponts** (les bornes pontées partagent leur potentiel), bornes de réserve (dans le plan
de bornes et la nomenclature) ;
chaque borne a son article : les bornes PE prennent l'article du bornier dont les données
techniques contiennent `Terminal type: PE`, toutes les autres son article de passage
(nomenclature, longueur du bornier dans l'armoire, points de connexion par borne) ;
**accessoires automatiques** d'après les données techniques des articles de borne
(`End bracket: …`, `End plate: …`,
`Jumper: …` avec des articles de pont `Poles: n` ; un article de butée d'arrêt dans la
liste d'articles du bornier, groupe de produits `End bracket`, remplace celui des données
techniques, où qu'il figure dans la liste) : une butée d'arrêt aux deux
extrémités, un flasque d'extrémité après la dernière borne de chaque article, des ponts
enfichables de la plus courte longueur qui convient (coupés s'ils sont plus longs, dents
cassées aux bornes intermédiaires) – dans la nomenclature, le plan de bornes,
l'implantation d'armoire (2D / 3D) et la vérification ;
la fenêtre des borniers montre le bornier sur le rail avec ses ponts et possède un
commutateur pour les accessoires automatiques.
**Bornes à étages** : une borne à l'étage 2 ou supérieur se trouve sur le bloc de la
borne qui la précède (un article par bloc, données techniques `Levels: 2`) ; le plan de
bornes liste chaque étage, la disposition sur le rail et la nomenclature comptent les
blocs, et la vérification signale plus d'étages que l'article n'en a. Dans l'implantation, une borne d'un étage supérieur est câblée aux points de raccordement de son bloc, même avec une désignation propre. L'étage peut aussi être réglé sur le symbole de la borne lui-même (`set_terminal` avec
`id`, l'id du symbole donné par `get_strip` ; un numéro de borne comme `3@2` dans la
table des bornes, les propriétés, la fenêtre des borniers, `set_properties` ou le libellé
de `place_symbol` / `update_symbol` ; le champ *Étage de borne* des propriétés ; ou le
champ `level` du symbole dans le fichier du projet), de sorte que des bornes de même
désignation sur plusieurs étages, comme sur les schémas où chaque étage d'un bloc
s'appelle `3`, restent des bornes à part : chacune est une borne distincte dans la
netlist sous sa clé (`3@2` pour l'étage 2), le bornier la place sur le bloc de sa
désignation (une désignation, un bloc ; un bloc dessiné seulement à ses étages supérieurs
ne liste que ceux-ci), et les références (liste des connexions, plan de raccordement des
bornes, plan de bornes, netlist KiCad, recherche, table des bornes) nomment les étages
supérieurs `-X1:3@2`. Seuls `@1` à `@9` juste après une désignation sont un étage, `@1` ramenant un étage
propre du symbole à 1 ; un libellé comme `1@0` reste tel quel, et un numéro seul est le libellé, comme toujours. La table des bornes, `set_properties`
et les propriétés montrent la clé, et ce qu'on y écrit est la clé : un numéro seul ramène
une borne qui a un étage propre à l'étage 1. La désignation d'une borne (son libellé,
*Désignation*, le libellé de `update_symbol`, la colonne des bornes de la fenêtre des
borniers) garde un étage propre, vérifiée comme une clé. Dans la fenêtre des borniers et les propriétés, un numéro de
borne avec `@` est pris en compte avec Entrée ou en quittant le champ (Échap
l'abandonne), et le champ d'étage transmet son étage en relâchant ou en quittant le
champ. Une
désignation tient ses étages soit du bornier, soit de ses symboles ; une modification qui
les mélangerait, ou un changement d'étage qui donnerait une même clé à deux symboles, est
refusé avec la raison, et seules les bornes des pages de schéma ont des étages. La
vérification signale une désignation avec des étages des deux endroits, un bloc avec deux
bornes au même étage et un étage du fichier de projet qui n'est pas de 1 à 9 (il compte comme aucun étage, comme
0 ; un étage qui n'est pas un nombre entier jusqu'à 255 disparaît à l'enregistrement). Un pont est une chaîne de liaisons entre
bornes : il relie exactement les bornes qu'il lie, aussi sur un même étage d'un bloc à
l'autre, et reste sur elles quand elles changent de désignation, d'étage ou de place ;
supprimer une borne au milieu d'un pont relie ses voisines. Dans la fenêtre des borniers et le champ *Étage de borne*, une borne dont une autre
borne du schéma a aussi la désignation reçoit le nouvel étage sur son propre symbole, de
sorte que des bornes placées comme `3`, `3`, `3` deviennent une à une les étages d'un
bloc (un placement supplémentaire d'une borne est la même borne) ; une désignation avec
des étages sur ses symboles le reçoit sur le symbole de la ligne, toute autre par le
bornier, comme avant. Une désignation qui tient son étage du bornier le garde là :
l'étage 1 le reprend d'abord. La
renumérotation et la copie d'un bloc gardent ses étages sous un même numéro, et la liste
des révisions nomme un étage modifié. Un bornier placé en entier dans l'implantation
prend la longueur de ses blocs après un changement d'étage (`set_terminal`, `set_properties`, `place_symbol`,
`update_symbol`, la fenêtre des borniers, les propriétés, la table des bornes) et après `set_strip` avec
`order` ou `spares`, `renumber_strip`, une nouvelle désignation, le nombre de bornes de réserve et le déplacement, le tri et la renumérotation dans la fenêtre
des borniers (les accessoires la laissent telle quelle). Dans l'implantation, les étages supérieurs arrivent sur les points de
raccordement de leur bloc (les articles n'ont pas de points par étage), et un fil entre
deux étages d'une désignation est traité comme un fil entre deux bornes du bornier. **Types de pont** :
ponts enfichables (données techniques `Jumper`), ponts à cavalier (`Saddle jumper`) et
ponts filaires (n'importe quel étage, sans article) ; les ponts enfichables et à cavalier
doivent rester sur un seul étage. **Pas de fil là où il y a un pont** : les bornes sur un pont (autre que
filaire), sur une barre ou sur le rail de montage sont déjà reliées ; une ligne entre deux
d'entre elles figure donc dans la liste des connexions comme ce pont et n'est ni câblée,
ni coupée, ni repérée, et une chaîne d'appareils ne reçoit pas de second fil vers elles ;
un conducteur de câble reste un conducteur. Un fil entre deux bornes d'un même bornier (un pont filaire, ou une ligne sans pont) est câblé : il figure avec sa longueur dans la liste de contrôle du câblage, comme liaison interne au bornier qui ne passe pas par les goulottes. Commandes :
`list_strips`, `add_strip`, `add_spare_terminal`, `get_strip`, `set_terminal`, `set_jumper_kind`, `set_strip`,
`move_terminal`, `renumber_strip`, `renumber_jumpers`.

**Plan de bornes : câblage, barres, couleurs.** À côté de tous les appareils de son
potentiel, le plan de bornes nomme les appareils câblés directement à chaque côté avec
câble et conducteur (*Câblé externe*, *Câblé interne*), le conducteur (*Type de
conducteur* : `L1`, `L2`, `L3`, `N`, `PE`) et le type de son pont (*Type de pont*, sous forme de code : `plug_in`, `saddle`, `wire`, `busbar`, `rail`). Le graphique lit ces colonnes ; la forme de tableau les omet, sauf si le formulaire du rapport les nomme ; une borne câblée depuis un
disjoncteur reçoit le conducteur de phase de son pôle, et chaque N d'un interrupteur
différentiel garde son propre nom de potentiel (`N.FI1`). Les appareils nommés sont des
liens vers leur page, dans le bleu des renvois. Par défaut seuls les appareils câblés
directement sont nommés : dans les propriétés de la page, *Seulement les appareils câblés
directement* désactivé nomme tous les appareils du potentiel, *Numéros des ponts*
désactivé masque les numéros des ponts, et avec la forme graphique *Conducteurs aux
couleurs de la CEI 60445* dessine L1 marron, L2 noir, L3 gris, N bleu et PE vert-jaune ;
sans, tout est noir comme imprimé et rien ne se perd, car le conducteur est écrit à
chaque borne. Les ponts reposent sur les bornes, chaque type reconnaissable à sa forme
(barre et rail de montage une barre épaisse, pont enfichable une barre, pont à cavalier
une double barre, pont filaire en tirets), avec une légende. **Barres** : le type de pont
*Barre de pontage* (`set_jumper_kind kind=busbar`) est la barre sur laquelle sont
montées les bornes N ou PE d'un tableau – un seul étage, bornes PE permises, pas
d'article de pont ; une barre N interrompue est une barre par section. Une barre touche
chaque borne sur laquelle elle repose : une barre qui passe une borne qui n'en fait pas
partie est signalée par la vérification des borniers ; la nomenclature compte sa longueur
en mètres (donnée technique `Busbar` de l'article de borne : l'article de la barre, les
largeurs des bornes sa longueur). Les numéros de
pont ne sont pas enregistrés : les chaînes sont numérotées 1 … n d'elles-mêmes dans l'ordre
du bornier, donc *Renuméroter les ponts 1 … n* dans la fenêtre du bornier
(`renumber_jumpers`) ne change rien. **PE par le rail
de montage** (fenêtre du bornier, `set_strip pe_rail=true`) : les bornes PE du bornier
touchent le rail de montage et sont reliées entre elles et à celles des autres borniers
de ce type du même tableau (l'armoire où ils sont placés, sinon leurs repères sans le
dernier aspect produit : `=HV+HWR-XPE`, `=HV+HWR-X1` : tableau `=HV+HWR`) ; le plan
les nomme *rail de montage*. La vérification *Conducteurs aux points de serrage des
bornes* donne une indication lorsque plus d'un conducteur aboutit à un point de serrage
d'une borne dont l'article ne dit rien de ses points de serrage (il faut une borne avec
plus de points de raccordement, un pont ou un embout double). Le symbole *Borne à quatre
points de raccordement* a deux points de serrage de chaque côté : un conducteur à chacun,
le plan de bornes nomme les deux conducteurs d'un côté.

**Même numéro de fil des deux côtés** (fenêtre du bornier, `set_strip same_number=true`) :
les bornes du bornier sont des bornes de passage pour les numéros de fil. Lors de la
numérotation des liaisons, les fils des deux côtés d'une borne reçoivent un seul numéro,
celui du premier d'entre eux ; un numéro saisi à la main d'un côté est repris par les
autres. Avec *Un numéro par fil (entre deux points de raccordement)*, un côté prolongé
vers un autre fil garde ses propres numéros. La vérification *Câbles et numéros de fils*
avertit lorsque les côtés portent des numéros différents, p. ex. après l'activation de
l'option et avant une nouvelle numérotation des liaisons.

Les **désignations des points de connexion** d'une borne (p. ex. `a` / `b`, `a` … `d` sur la
borne à quatre points de connexion) se saisissent dans *Propriétés › Points de connexion*
et sont dessinées aux extrémités de ses conducteurs, placées comme celles des autres
symboles ; les rapports et les listes nomment un point de connexion désigné après le numéro
de borne (`-X1:3:a`), un point sans désignation comme avant (`-X1:3`) (#796).

## Connecteurs

**Connecteurs** (*Appareils › Connecteurs…*, groupe de symboles *Connecteurs*) : broche
et douille (paire accouplée, deux points de connexion), broche mâle et douille femelle
(un chacune) ; repère = connecteur (`-X10`), désignation = broche. Les broches mâles et
femelles de même désignation sont accouplées : le potentiel passe, les deux côtés sont
des liaisons distinctes (numéros de fils, câbles). Un connecteur peut être couplé à un contre-connecteur d'un autre repère (`couple_plugs`, `uncouple_plugs` ; `get_plug`
nomme le contre-connecteur) : leurs broches de même désignation sont accouplées de la même façon, et la vérification
signale un contre-connecteur qui n'est pas un connecteur, qui n'existe plus ou qui n'est pas couplé en retour. Les broches sont numérotées par
connecteur lors du placement ; la fenêtre des connecteurs et le rapport *plan des
connecteurs* listent les broches dans l'ordre du connecteur (`move_plug_pin`, `sort_plug_pins` ; une nouvelle broche prend sa place selon sa désignation) avec le côté douilles, le
côté broches et le potentiel ; les articles avec des fonctions `Plug pin` donnent le
nombre de broches (les broches inutilisées sont listées comme réserve). La vérification
signale les broches placées deux fois et plus de broches que les articles du connecteur
n'en ont ; l'export KBL nomme l'article de boîtier des connecteurs avec toutes les
alvéoles de l'article.

## Brochages des connecteurs et câbles plats

**Brochage** (fenêtre des connecteurs, export *Brochages des connecteurs (SVG)*
`pinouts`, commande `get_pinout`) : les faces d'accouplement du côté broches (mâle) et du
côté douilles (femelle, l'image miroir) avec chaque broche de l'article du connecteur à
sa place, remplie de la couleur du fil ou du conducteur de câble à la broche (réserves
vides), le détrompeur et un tableau des broches avec potentiel, cibles et conducteurs de
câble ; le survol d'une broche montre ses détails, un clic montre son symbole. La face
vient des données techniques de l'article de connecteur :
`Pin layout: circle 4` (broches sur un cercle, broche 1 à droite du détrompeur en haut,
comptées dans le sens antihoraire sur la face mâle comme dans l'IEC 61076-2-101),
`circle 7+1` (broches centrales en dernier), `circle 9+3` / `circle 11+5+1` (un anneau
intérieur, puis le centre), `row 8`,
`zigzag 10` (deux rangées, broches impaires au-dessus des broches paires : IDC),
`grid 2x5` (numérotées rangée par rangée), `cols 20x2` (numérotées colonne par colonne),
`dsub 9`, chacune au choix avec `+PE` ; pour toute autre face, les centres des broches en
mm : `points -3.5,2 3.5,2 0,-2` (face rectangulaire) ou
`round 0,9 -8,-3 8,-3` (face circulaire avec détrompeur). `Pitch`, `Coding` et `Gender`
(`male`, `female`, `hermaphroditic`) la complètent. Les broches numérotées d'un article
plus petit se trouvent à leur numéro (M8 à 3 broches : 1, 3, 4) ; les connecteurs sans
disposition sont montrés en une rangée.

Le catalogue contient, chacun en mâle et en femelle :

| Famille | Articles |
| --- | --- |
| Capteur / actionneur | M5, M8 (3 – 8 broches), M12 A, B (PROFIBUS), D, X (Ethernet 10 Gbit/s) et les codages de puissance S, K, T, L, 7/8" (3 – 6 broches) |
| Circulaire | M16 selon IEC 61076-2-106 (3 – 24 broches), M23 signal (12, 17, 19 broches), connecteurs de puissance M23 et M40 pour servomoteurs, connecteurs aviation GX12 / GX16 / GX20 |
| Vannes | DIN EN 175301-803 formes A, B et C, 2 + PE et 3 + PE |
| Rectangulaire | inserts pour connecteurs industriels lourds des séries A, D, E et Q avec PE, D-sub 9 – 37, DIN 41612 type C (32, 64, 96), connecteurs frontaux d'API (20, 40) |
| Carte | connecteurs femelles IDC et embases à boîtier 10 – 64, simple rangée 2,5 mm, double rangée 3,0 et 4,2 mm, borniers enfichables 3,5 / 5,08 / 7,62 mm |
| Données | RJ11, RJ12, RJ45, BNC |
| Engins mobiles | type DT étanche (2 – 12 broches) et système 1,5 mm (1 – 6 broches) |
| Puissance | CEE IEC 60309 16 / 32 / 63 A à 3, 4 et 5 pôles, connecteurs d'appareils IEC 60320 C5 – C20, Schuko, BS 1363, NEMA 5-15, L14-30, L21-30, connecteurs d'installation (3 – 5 pôles), connecteurs PV, connecteurs de batterie (hermaphrodites, 50 – 175 A), connecteurs banane de sécurité, connecteurs pour thermocouples |

**Câbles plats** (`Cable form: Flat` dans l'article de câble : câbles en nappe de 10 – 64
conducteurs au pas de 1,27 mm, câbles plats pour systèmes à festons) :
`connect_flat_cable` fait des fils d'un côté d'un connecteur des conducteurs du câble, la
broche n prenant le conducteur n. Les câbles en nappe (câbles plats avec un `Pitch`)
montrent des conducteurs gris avec le conducteur 1 en rouge sur les faces. La
vérification *Brochages des connecteurs et câbles plats* signale les broches que
l'article du connecteur n'a pas, les conducteurs d'un câble plat sur un connecteur IDC
(`Termination: IDC`) qui arrivent sur une autre broche et les câbles plats dont le nombre
de conducteurs diffère du nombre de broches du connecteur IDC.

## Navigateur de borniers et de connecteurs

**Navigateur de borniers et de connecteurs** (onglet de navigateur *Borniers /
connecteurs*) : les borniers avec leurs bornes dans l'ordre du rail (étages des blocs à
étages) et leurs réserves, les connecteurs avec leurs broches et leurs cibles et les
broches inutilisées des articles de connecteur ; un clic montre un élément placé, les
réserves et les broches inutilisées se glissent dans la page. Le bouton à côté de
*Borniers* (ou **Nouveau bornier…** dans Appareils › Bornes et dans la liste des
borniers de la fenêtre des borniers) crée un bornier sans bornes ; **Ajouter une borne
de réserve** dans le menu d'un bornier en ajoute une à sa fin, prête à être glissée
dans la page.

## Navigateur API

**Navigateur API** (onglet de navigateur *API*) : les cartes avec leurs canaux dans
l'ordre des adresses, ceux qui sont placés avec le texte de fonction et les appareils
raccordés (un clic montre le symbole), les canaux libres des cartes ayant une description
d'appareil à glisser dans la page.

## Vue d'ensemble API

Sélectionnez une fois la carte importée sous **Centre d'insertion › Appareils**, puis cliquez sur la feuille pour chaque canal successif. Pour une EL1008, les clics un à huit partagent un repère de carte. Le neuvième clic commence le canal 1 sur une autre carte. Échap termine le placement. Dépliez **Représentations** quand une variante de câblage particulière est requise.

Un EMA isolé avec des définitions de canaux reconnues a une entrée sous **Symboles** et utilise la même séquence de placement. Importez son XML d'article pour obtenir un article de catalogue, l'affectation à la nomenclature et les dimensions pour l'armoire.

Les macros analogiques Beckhoff avec un signal identifiable et ses bornes associées produisent un seul point API. Sur l'EL3174, l'entrée de tension `U1` utilise la borne 1 pour le signal et la borne 9 pour sa référence. Les deux bornes peuvent être câblées séparément. Les représentations en mode courant sont des alternatives pour les quatre mêmes canaux. Utilisez le Centre d'insertion pour sélectionner une représentation particulière. La vue d'ensemble API indique la borne du signal, et le réadressage de la carte laisse intactes les étiquettes des canaux analogiques. Les déclarations de variables TwinCAT conservent le type de données fourni. Les canaux sans type de données déclaré restent disponibles sur la feuille et dans la vue d'ensemble.

Pour les Beckhoff EL1008 et EL2008, importez le XML d'article avec l'EMA correspondant à côté. Placez un article sur le schéma pour utiliser son prochain canal disponible, ou choisissez un canal multifilaire particulier dans le Centre d'insertion. Les canaux de la même famille de macros partagent un repère de carte. Une fois les huit placés, le prochain dépôt par défaut commence une autre carte. Le navigateur API liste les canaux restants après le premier placement. La vue d'ensemble API modifie les adresses et les textes de fonction. Le réadressage utilise l'ordre des canaux importé même quand les points sont placés dans le désordre. Par exemple, le canal 2 utilise la borne physique 5 et le bit 1. Fixez un autre octet de départ pour une autre carte dans le même espace d'adresses. Le coupleur EK1100 conserve ses connexions d'alimentation et de bus.

Toutes les entrées / sorties par carte avec les appareils raccordés, adresses
et textes de fonction modifiables, octet de départ / châssis / emplacement de la carte,
réadressage (des points numériques ; les points analogiques gardent leurs adresses de
mot), **export / import de la table de symboles** (CSV : nom, type de données, adresse,
commentaire) pour les outils de programmation d'API, la table des variables de
**Siemens TIA Portal** (feuille Excel *PLC Tags*), l'import des tags de
**Rockwell Studio 5000** (alias des canaux de module), la table de symboles de
**Siemens STEP 7 classic** (SDF), une liste de variables globales pour
**Beckhoff TwinCAT 3** (TcGVL, `AT %I*` / `AT %Q*`), des variables pour
**Schneider Control Expert** (XSY, `EBOOL` avec adresses topologiques), des variables pour **Phoenix Contact PLCnext Engineer**
(PLCopen XML, `%IX` / `%QX`), des commentaires
d'appareil pour **Mitsubishi GX Works** (CSV, `X` / `Y` en octal) et des variables
globales IEC 61131-3 (CODESYS) ; les adresses
utilisées sur plusieurs cartes sont signalées. Chaque export écrit les noms de variables dans
les caractères et la longueur que son outil accepte (`ä` en `ae`, une espace en `_` ; au plus
24 caractères pour STEP 7, 32 pour Control Expert, 40 pour Studio 5000, 128 pour TIA Portal),
les garde uniques et liste après l'export chaque nom symbolique qu'il a modifié. La liste pour
TwinCAT 3 a été essayée avec TwinCAT 3.1.4024 : *Ajouter › Élément existant* la reprend telle
quelle, et comme elle est `qualified_only`, le programme nomme ses variables avec le nom de la
liste, `GVL_IO.Start`. La simulation peut tourner avec TwinCAT lui-même ([Un automate
externe](simulation.md#un-automate-externe)).

## Marquage

**Marquage** (*Liaisons › Marquage…* : texte des repères de fil, matériel par type avec
nombres de pièces et export ; *Fichier › Export › Exporter le marquage (CSV)…*, rapport
*Marquage*) : repères d'appareil (porte-étiquettes pour les appareils de porte ;
l'emplacement de l'armoire omis du repère), repères de borne dans l'ordre du rail avec le
repère du bornier, repères de fil (numéro de fil aux deux extrémités, ou marquage de
destination : chaque extrémité montre l'autre extrémité), repères de câble ; regroupés
par matériel de marquage dans l'ordre de pose, en CSV pour les logiciels de marquage
(UTF-8, `;`, en-tête `Material;Category;Text;Count;Enclosure;Group`) ; le matériel figure
dans la nomenclature. Les textes et les matériels sont des paramètres du projet
(`marking`).
Les **schémas de repérage** choisissent les repères, les colonnes et leur ordre, le
séparateur, l'en-tête et une ligne par étiquette imprimée, pour l'export CSV / texte et
Excel ; tables d'import intégrées pour Phoenix Contact CLIP PROJECT, Weidmüller M-Print
PRO, Brady, Murrplastik et Partex (points de départ – à copier et à adapter à la version
du programme), les schémas personnels sont enregistrés dans le projet (commandes
`marking_schemes`,
`set_marking_scheme`, `move_marking_column`, exporteurs `marking` / `marking_xlsx` avec
`scheme`).
