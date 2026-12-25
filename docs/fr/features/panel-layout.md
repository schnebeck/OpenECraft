# Implantation d'armoire, salles et routage 3D

### Cartes importées sur des rails DIN horizontaux

OpenECraft aligne le clip de l'appareil sur l'axe du rail. Pour les boîtiers d'E/S EL de Beckhoff de 12 × 100 × 68 mm à 8 ou 16 bornes, et le coupleur EK1100 assorti, le centre du rail se trouve à 63,8 mm du haut. Par exemple, un rail centré à Y = 100 mm place le haut à Y = 36,2 mm. La cote de 35,4 mm est l'ouverture du boîtier pour le rail nominal de 35 mm. L'importateur conserve un décalage de centre et une hauteur d'encliquetage de l'article non nuls. Il n'applique le décalage de centre tiré du dessin qu'aux boîtiers correspondants, lorsque le décalage de centre du catalogue est nul. [Borne à 8 broches](https://download.beckhoff.com/download/technical_drawings/Fieldbus_Components/EtherCAT_Terminal/pdf/ethercat-_busterminal_12mm_8_pin.pdf) · [Borne à 16 broches](https://download.beckhoff.com/download/technical_drawings/Fieldbus_Components/EtherCAT_Terminal/pdf/ethercat-_busterminal_12mm_16_pin.pdf) · [Boîtier EK1100](https://download.beckhoff.com/download/technical_drawings/Fieldbus_Components/EtherCAT_Coupler/pdf/ethercat-coupler_44mm_2xrj45_8pin.pdf)

Une carte placée ou déplacée à moins de 4 mm d'un bord voisin libre s'aligne bord à bord sur celui-ci, sur la même plaque de montage. L'aperçu de placement montre le résultat. Le dessin de l'armoire utilise d'abord la vue de face affectée, puis une représentation de montage importée. À défaut, une vue d'ensemble du fabricant fournit une illustration ajustée à l'intérieur de l'encombrement physique.

Des armoires avec leurs appareils en taille réelle en 2D et en 3D (dans l'esprit d'EPLAN
Pro Panel), câblage virtuel par les goulottes, données de perçage et CN, climatisation
des armoires, armoires juxtaposées, salles du bâtiment avec leurs équipements posés au
sol et leurs chemins de tuyauterie, baies 19 pouces et routage 3D des câbles, tubes et
tuyaux. Les projets d'exemple `conveyor`, `cabinet_lineup`, `electrical_room` et
`pump_room` les illustrent.

![Les armoires juxtaposées de l'exemple cabinet_lineup en 3D, porte ouverte, avec rails, goulottes, appareils et fils routés](../../images/panel-3d.png)

## Armoires et appareils

- Armoires (à partir d'un article tel que `GEN.ENC-600X800` ou de taille libre) avec
  plaque de montage.
- *Nouvelle enveloppe* (le bouton du navigateur *Enveloppes et salles* ou son menu
  contextuel, sur une pièce *Nouvelle enveloppe dans cette pièce…*) cherche les
  enveloppes de la base de données des articles, du projet et des catalogues livrés
  avec OpenECraft : par texte, système d'enveloppe, fabricant, *Montage* (mur ou sol),
  largeur, hauteur et profondeur de … à, et les colonnes et rangées des armoires de
  comptage et de distribution (*Colonnes / rangées*, données d'article `Fields: 3`,
  `Rows: 7`), triées par numéro d'article ou par taille. Un double-clic sur une
  enveloppe la crée ; la recherche reste pour la suivante. Une enveloppe glissée depuis
  la gestion des articles (ou le portail de données) dans le navigateur est créée
  aussitôt, dans la pièce sur laquelle elle a été déposée (aussi sur une armoire qui se
  trouve dans une pièce).
- **Accessoires glissés dans l'enveloppe :** un accessoire glissé depuis la gestion des
  articles sur la vue 2D ou 3D d'une enveloppe montre les emplacements où il convient,
  mis en évidence : un panneau de distribution d'une armoire de comptage (comme le
  Striebel & John FV17, données d'article `Fields: 1`, `Rows: 7`) les colonnes libres de
  la grille de l'armoire, un autre accessoire de l'article de l'enveloppe les faces sur
  lesquelles il peut être monté, un accessoire de l'article d'un appareil (un contact
  auxiliaire, un contact de signalisation) les appareils placés auxquels il convient.
  Déposé sur un emplacement, il y va ; sur un appareil, il devient un accessoire de
  l'appareil. La commande `fitting_places` liste les emplacements pour la ligne de
  commande et les agents d'IA. Un champ de répartition apporte ses rails de montage, un
  par rangée (données d'article `Device rows`, sinon un par rangée de ses
  `Module spaces`, espacées de `Row spacing` ; tout autre champ avec `Device rows: n`) : les appareils y sont placés et suivent le champ.
- Un champ de la grille est dessiné tel qu'il est construit : un cadre de deux profilés
  latéraux, qui porte les rails d'un champ de distribution, sur des équerres vissées sur
  les supports de l'armoire derrière lui, et devant lui son capot plastique avec une
  fente pour chaque rangée d'appareils. *Capot plastique* dans ses propriétés
  (commande `set_panel_item` avec `cover`) retire le capot, pour voir le cadre, les
  rails et le câblage derrière. *Retirer tous les capots plastiques* et *Poser tous les
  capots plastiques* dans le menu contextuel de l'implantation le font pour chaque champ
  de l'enveloppe, dans le menu contextuel du navigateur pour chaque enveloppe, de même
  que *Espace de montage › Afficher › Capots plastiques retirés* (commande `set_covers`).
- Un cadre qui relie deux armoires (comme le cadre isolant CZ3 de Striebel & John,
  données d'article `Opening: 202 x 85`) ne va que dans les ouvertures des parois
  latérales prévues pour lui (données d'article de l'armoire
  `Side openings: 202 x 85 at 86 / 20; …` : hauteur × profondeur à la distance du bas /
  de l'arrière) : glissé dans l'enveloppe, les ouvertures libres sont mises en évidence ;
  placé sur une paroi latérale, il va dans l'ouverture libre la plus proche. Il est
  dessiné avec sa bride à l'extérieur de la paroi et son collet à travers l'ouverture,
  un connecteur de jeux de barres (CZC4, CZC14) avec ses barres qui le traversent.
  *Juxtaposer une enveloppe ici* dans le menu contextuel du cadre juxtapose une
  enveloppe de ce côté : une nouvelle comme celle-ci, ou l'une des autres
  (commande `attach_enclosure`).
- Rails de montage et goulottes dessinés à la longueur ; sélectionnez-en un et faites
  glisser l'une de ses extrémités pour le redimensionner, ou déplacez-le (les appareils
  suivent leur rail). Les appareils sont placés à partir d'une liste « appareils à
  placer » avec leurs dimensions réelles issues des données d'articles (contacteur +
  bloc auxiliaire s'additionnent en profondeur, les borniers sont aussi longs que
  leurs bornes et leurs réserves) et accrochés sur les rails ; rotation, suppression.
- Couper, copier et coller dans la vue de face : cliquez du bouton droit sur un élément
  pour *Couper*, *Copier*, *Coller*, *Propriétés* et *Retirer* (les appareils
  retournent dans les appareils à placer), ou `Ctrl+X` / `Ctrl+C` / `Ctrl+V`. Les
  rails, goulottes, jeux de barres, découpes et accessoires sont copiés avec les
  éléments montés dessus, les appareils sont laissés de côté (un appareil n'est placé
  qu'une fois) ; les éléments coupés quittent l'implantation, les appareils coupés
  retournent dans les appareils à placer. Les éléments collés suivent le pointeur
  jusqu'à ce qu'un clic les place, sur n'importe quelle face de n'importe quelle
  armoire ; `Esc` ou un clic droit annule. La commande `copy_panel_items` fait de même
  depuis la ligne de commande et pour les agents d'IA.
- Vue de face 2D et vue 3D : faites glisser pour tourner autour, bouton droit / milieu
  ou Maj+glisser pour déplacer la vue, la molette zoome sur le pointeur, toujours plus
  près de la face pleine qui s'y trouve mais sans la traverser (dans le vide elle avance
  jusque dans une salle), un double-clic tourne la vue vers ce qui a été cliqué et s'en
  rapproche, `W` `A` `S` `D` / les touches fléchées et `Q` `E` déplacent dans la vue
  (Maj : plus vite), la barre de la vue propose les vues standard et *Ajuster*
  (`Home`) ; cliquez pour sélectionner. Les murs, plafonds et
  portes vus de l'extérieur sont transparents (*Opacité des murs* dans les paramètres,
  sous Apparence) ; *Masquer les murs de devant* omet les murs entre l'oeil et
  l'intérieur, *Masquer le plafond* les plafonds des salles. Les fils sont dessinés
  dans leur couleur (les fils bicolores tels que vert-jaune avec une bande) et, comme
  les câbles et les tubes, aussi épais que leur diamètre extérieur. Un câble se
  termine un peu avant l'appareil auquel il est raccordé et ses conducteurs s'en
  séparent en courbes douces, chacun vers son point de connexion, du côté par lequel
  ses fils le quittent. À son point de connexion, un fil ou un conducteur se termine
  par sa terminaison : un embout (manchon métallique et collerette dans la couleur
  DIN 46228-4) ou un embout double, une cosse à oeil (son anneau autour du point de
  connexion), une cosse à fourche, à broche, une languette mâle ou un clip femelle
  (avec son manchon isolé rouge, bleu ou jaune ; des cosses tubulaires non isolées à
  partir de 10 mm²), ou le conducteur en cuivre nu sur sa longueur de dénudage. Chaque
  extrémité de fil peut recevoir sa propre terminaison dans les propriétés du fil
  (*Extrémités du fil*), tous les conducteurs d'un câble à l'un de ses appareils dans
  les propriétés du câble (*Extrémités du câble*), et en ligne de commande toutes les
  extrémités à un point de connexion ou à un appareil (`set_termination`) ; les
  extrémités qui n'en ont pas reçoivent un embout lorsque *Extrémités de fil avec
  embouts* est activé, le conducteur nu sinon. Un embout double est partagé par les
  deux fils qui se terminent à un même point de connexion : il n'est proposé que là,
  choisi pour les deux à la fois, dimensionné pour la plus grande section et dessiné
  une seule fois, au premier des deux ; avec *Embouts doubles là où deux fils
  partagent un point de connexion* (ou `set_ferrules`), chaque paire de ce type sans
  terminaison propre en reçoit un. Le contrôle *Embouts doubles* avertit d'un embout
  double avec un seul fil, à un point comptant plus de deux fils ou pour deux
  sections. Les embouts suivent le code couleur DIN 46228-4 (aussi les couleurs de
  UL 486F), NF C 63-023 (français) ou la série de couleurs spéciale (*Code couleur des
  embouts*, ou `set_ferrules --color_code din|french|special`). Un fil reçoit le plus
  petit embout qui l'accepte, en tailles métriques, AWG et kcmil : 14 AWG et 2,08 mm²
  celui de 2,5 mm², 18 AWG celui de 0,75 mm². Le contrôle *Tailles d'embouts* nomme
  les extrémités de fil auxquelles aucun embout ne convient (au-delà de 50 mm², des
  embouts doubles au-delà de 16 mm²) ; terminée volontairement nue (*Conducteur dénudé*),
  une telle extrémité n'est plus signalée ; elles manquent dans la nomenclature.
  Sa longueur est la plus grande longueur normalisée qui entre dans le logement du point
  de connexion, aussi profond que l'article l'indique (8 mm s'il ne l'indique pas) ; un
  embout plus long en dépasse dans la vue 3D. *Longueur de l'embout*, dans le menu
  contextuel d'un embout de la vue 3D et aux extrémités de fil des propriétés, choisit une
  autre longueur, *Raccourcir l'embout* le coupe à la profondeur du logement
  (`set_ferrule_length`). Un embout
  ou une cosse sertie ne se courbe pas : le fil ou le conducteur
  sort tout droit de son point de connexion sur toute sa longueur (avec sa collerette
  ou son manchon isolé) et ne se courbe que derrière. Le routage 3D prévoit cette
  sortie droite lorsque l'espace devant le point de connexion est libre ; lorsqu'il ne
  l'est pas (un fil voisin, une goulotte toute proche), le fil se courbe plus serré
  juste derrière l'embout ou la cosse.
  La liste de fils pour la production, l'assistant de
  câblage, les exports pour machines et la nomenclature reprennent les mêmes
  terminaisons ; à travers les presse-étoupes, les traversées de mur et les passages
  de câbles entre armoires, les câbles et les fils sont dessinés d'un seul tenant,
  courbés à cet endroit, plusieurs côte à côte à travers une même bride d'entrée de
  câbles ou une même traversée de mur. Les presse-étoupes sont dessinés avec les
  modèles de leurs articles : à l'extérieur le corps hexagonal, le col et le chapeau
  sur la surface extérieure de leur paroi, à l'intérieur le contre-écrou et
  l'extrémité du filetage sur sa surface intérieure, en laiton nickelé ou en
  polyamide ; les parcours évitent le contre-écrou. Dans une armoire sans goulottes sur sa plaque de
  montage, les fils sont posés par le routage 3D (voir ci-dessous), de point de
  connexion à point de connexion.
- **Jeux de barres** en cuivre (barres dessinées, mètres et supports dans la
  nomenclature) et **découpes** rectangulaires ou rondes dans la plaque de montage (une découpe sélectionnée se redimensionne à ses poignées, une
  ronde à ses coins et reste ronde). Un
  appareil placé sur un jeu de barres est monté sur ses barres ; les appareils d'un
  même jeu de barres sont reliés par les barres, non par des fils. Les jeux de barres
  d'armoires juxtaposées qui se rejoignent à leur côté commun (le même article à la
  même hauteur, leurs extrémités distantes de 100 mm au plus) forment un seul jeu,
  relié à travers le côté. Les barres sont disposées à l'entraxe `Centre distance` de
  l'article (régulièrement espacées à défaut) le long du jeu, aussi courte que soit
  l'une de ses sections. Un appareil conçu pour des jeux de barres d'un entraxe
  donné (montage `Busbar 60 mm`) repose sur des barres à cet entraxe et les atteint
  toutes, sinon la vérification *Systèmes de jeux de barres* avertit. La vue 3D dessine chaque barre séparément, sur des supports
  isolants qui les dépassent à peine, aux positions de perçage de la plaque mais à
  côté des appareils insérés dans les barres (les transformateurs que les barres
  traversent), jamais à travers eux
  (`busbars::holder_places`). Un bornier pour jeu de barres placé en travers des barres (`busbars::place_on_bars`)
  met chaque borne debout sur sa propre barre, un bornier par câble d'alimentation ;
  dans le routage 3D, chacune de ces bornes est un solide à part entière (un fil vers
  l'une contourne les autres), et les bornes distantes de moins de 30 mm le long des
  barres sont abordées par l'avant.
  Chaque barre
  est un conducteur : le contrôle `busbars` signale comme court-circuit un jeu dont
  les appareils relient plus de conducteurs qu'il n'a de barres (donnée d'article
  `Bars`), par exemple une borne PEN sur les barres des phases ou les départs situés
  derrière un interrupteur de couplage sur le jeu de barres en amont de celui-ci. Il
  prend le côté alimentation des interrupteurs et des fusibles (le côté départ lorsque
  c'est celui que partagent les autres appareils : une réglette d'arrivée), chaque
  borne comme un conducteur, et suit les conducteurs à travers les primaires des
  transformateurs de courant.
- Les **barres de cuivre** pliées et percées (`add_copper_bar`, voir le rapport *Barres
  de cuivre*) sont placées dans leur armoire avec `place_copper_bar` : le milieu du
  début de la barre sur une face (`x`, `y` et `z`, la distance à la face ; par défaut la
  barre est posée dessus) ou à un point de connexion d'un appareil (`to=-Q1:2`, sur la
  face de l'appareil), la direction de son premier segment (`along`, par défaut `x`) et
  de sa largeur (`across`, par défaut celle pour laquelle un pliage vers le haut tourne
  la barre vers l'intérieur de l'armoire : vers le haut pour une barre le long de x sur
  la plaque de montage) et, pour un nombre de plusieurs barres égales, le décalage de
  l'une à la suivante (`pitch` ; par défaut côte à côte en travers de la barre, à la
  distance des règles de classe entre jeux de barres, sinon à une largeur ; au plus 16
  barres sont placées). Ce à quoi ses extrémités sont raccordées, le repère d'un
  appareil ou le nom d'une autre barre, est indiqué avec `start_joint` et `end_joint`
  (`to` raccorde le début à son appareil). Le plan d'implantation dessine les barres
  placées sur sa face, la vue 3D et les exports 3D (glTF, STEP, IFC, …) les montrent
  pliées comme elles sont fabriquées, et les contrôles les prennent comme éléments de la
  classe de collision *Système de barres* : collisions avec les éléments, les autres
  barres et entre les barres égales d'un nombre, avec les parois, le dégagement de
  porte, la plaque de montage et les tôles des plans de montage, distances des règles de
  classes, distances de ventilation et espace de service des appareils. Une extrémité
  raccordée n'est pas contrôlée par rapport à ce à quoi elle est raccordée sur la
  longueur de sa jonction (jusqu'au bord éloigné de ses trous d'extrémité et des trous
  de son segment à moins de trois largeurs de l'extrémité, au moins la largeur de la
  barre), ni la barre par rapport aux dégagements et aux distances de classes de ce à
  quoi elle est raccordée.
- Pages d'implantation (vue de modèle 2D à l'échelle avec cotes) pour l'impression /
  SVG ; les goulottes, rails de montage et jeux de barres portent une étiquette avec
  leur section et leur longueur de coupe (*60 × 100 mm, L = 940 mm*) sur le plus long
  tronçon qu'aucun appareil ne recouvre, réduite pour tenir, la longueur seule
  (*L = 430 mm*) lorsque l'étiquette entière ne tient pas. Un élément entièrement
  recouvert la reçoit à côté de sa fin (sinon de son début), dans son alignement,
  jusqu'à l'élément suivant ou au bord de la plaque ; elle est omise lorsque même là
  elle serait illisible. Les rails, goulottes et jeux de barres
  figurent dans la nomenclature par longueur totale (ou par barres de stock), avec les
  pièces à couper par armoire et par longueur sous chaque article (sans référence
  d'article propre, de sorte que les exports ERP comptent le matériel une seule
  fois) ; les armoires à la pièce. La légende de l'armoire liste chaque rail, goulotte
  et jeu de barres après les appareils avec sa référence d'article, sa section
  (largeur × hauteur) et sa longueur de coupe.
- Une page d'implantation peut montrer une seule face (`set_page --mounting_face door`,
  `all` pour toutes les faces) : seulement la partie de la face qu'occupent ses
  appareils, avec 40 mm autour, tracée en tirets à la plus grande échelle qui tient, et
  sous chaque appareil son porte-étiquette avec le texte de la propriété *Texte de
  l'étiquette* (`device.legend`, lignes séparées par `|`), pour imprimer une porte
  avec ses voyants et commutateurs et des étiquettes lisibles.
- Pages de vue du modèle (*Nouvelle page de vue du modèle*) : l'armoire, ou avec
  *Juxtaposition entière* les armoires juxtaposées avec elle, dessinée en 3D en polygones
  à ombrage plat, pour que le PDF, le SVG et le DXF montrent l'armoire construite. Une
  page porte plusieurs vues côte à côte à une même échelle (celle de la page ou la plus
  grande qui tient) : avant, arrière, côté gauche ou droit, dessus ou isométrique,
  chacune avec les portes fermées ou omises (*Portes fermées*), la largeur et la hauteur
  hors tout cotées (*Cotes hors tout*) et, si on le souhaite, placée en un point de la
  page (*Placé*). La première vue peut être coupée, éclatée et porter des cotes
  manuelles. Commandes : `add_page --kind model_view`, `set_page --view --lineup --scale`,
  `set_model_view --view --dir --doors --overall_dimensions --at --remove`.
- Saut entre un appareil du schéma et son emplacement dans l'implantation d'armoire.

## Contrôles de collision et de limites

Chevauchements, hors de la plaque, trop profond pour l'armoire compte tenu d'un
dégagement de porte, monté sur une découpe, à l'intérieur du dégagement dont un
appareil a besoin au-dessus et au-dessous d'après ses données d'article
(`Clearance: 25 mm`) ; lorsqu'un appareil a un modèle 3D, ce sont les **modèles** dont
on vérifie la pénétration, et pas seulement leurs boîtes englobantes. Les barres de
cuivre placées sont aussi contrôlées par rapport aux éléments et entre elles, une
extrémité raccordée pas par rapport à ce à quoi elle est raccordée.

## Porte de l'armoire

Les appareils de commande et de signalisation (boutons-poussoirs, voyants …) sont
placés sur la porte (vue de face *Porte*) ; chacun reçoit ses **découpes de porte**
(Ø22,5 par défaut ou d'après les données d'article `Door cutout: Ø30.5` / `92 x 68`,
sinon ses découpes), placées là où l'article les a et tournées avec l'appareil,
vérifiées par rapport au bord libre de la porte (cadre, charnières) et à la face avant
de l'appareil (une découpe qui la dépasse est signalée) et, en 3D, par rapport aux
équipements de la plaque de montage ; leurs fils sont routés par la charnière ; la
page d'implantation montre côte à côte la plaque et chaque face portant des éléments
(porte, parois latérales, paroi arrière, toit, fond).

Un appareil sur la plaque de montage dont l'article a une découpe frontale (données
d'article `Front cutout`, le premier autre plan de perçage fait de découpes seulement
d'un article EPLAN) la reçoit dans la porte devant lui, là où l'article l'a et tournée
avec l'appareil : la face avant d'un disjoncteur, d'un compteur ou d'un
disjoncteur-moteur qui passe à travers la porte. Elle figure dans les plans de perçage,
les plans d'usinage et les données CN de la porte comme les découpes des appareils de
porte. La découpe de porte d'un article (`Door cutout`) est sa découpe lorsqu'il est
monté dans la porte, pas devant lui sur la plaque.

Un appareil dont l'article a d'autres plans de perçage (ceux d'un article EPLAN pour le
raccordement arrière ou tourné de 90°) est monté avec l'un d'eux sous *Plan de perçage*
dans ses propriétés (`pattern` de `set_panel_item` ; l'élément liste les `patterns` de
son article) : ses perçages et découpes remplacent ceux de l'article dans la face, avec
la taille de perçage de l'article là où le plan n'en a pas ; un appareil dans la porte
garde sa découpe de porte lorsque le plan n'a pas de découpes. Un plan que son article
n'a pas (ou plus) est percé avec celui de l'article, et les contrôles de fabrication le
signalent.

La porte est articulée à gauche ou à droite (*Charnières de la porte* dans les
propriétés de l'armoire, `door_hinge` de `add_enclosure` / `set_enclosure`, donnée
d'article `Door hinge: right` de l'article d'armoire d'un fabricant) : la vue de la
porte montre les charnières et la poignée de leurs côtés, la vue 3D ouvre la porte
autour de ce bord, et les fils de porte longent la porte jusqu'à ce bord, passent par
la boucle de charnière et entrent dans le bord de la plaque de ce côté.

Une porte double a deux vantaux, chacun articulé sur son bord extérieur (*Porte* ›
*Porte double* et la largeur du *Vantail gauche* dans les propriétés de l'armoire,
`door_leaves` de `add_enclosure` / `set_enclosure`, donnée d'article
`Door leaves: 275 + 525` avec les largeurs des vantaux depuis la gauche, comme en ont les
armoires ComfortLine A de Striebel & John de trois à cinq largeurs de champ et
l'armoire univers `HAG.FR25S2` de Hager). La porte
reste une face pour ses appareils : chacun est sur le vantail sous son milieu, s'ouvre
avec lui dans la vue 3D et a ses fils routés par sa charnière ; la vue de la porte
dessine chaque vantail avec ses charnières et le joint entre eux, et un appareil qui
passe par-dessus le joint est signalé. Un rail ou une goulotte qui passe par-dessus le
joint s'ouvre dans la vue 3D coupé au joint, chaque morceau avec son vantail, comme il
faudrait le monter.

## Zones interdites

Un article d'armoire peut garder libres des zones de ses faces (*Zones interdites*
dans les données de montage de l'article, importées avec les paquets d'armoires du
configurateur Rittal) : les zones de *placement* ne reçoivent ni appareils, ni rails,
ni goulottes, ni jeux de barres, les zones de *découpe* ni découpes ni trous, p. ex.
les charnières, la serrure et le renfort de la porte, ou les points de fixation de la
plaque de montage. Les faces les montrent hachurées (zones de placement en hachures
montantes, zones de découpe en hachures descendantes), dans l'éditeur et sur les pages
d'implantation, et la vue 3D sous forme de zones translucides (placement en bleu,
découpe en orange) qui accompagnent leur paroi ou la porte. Le contrôle signale un
élément situé dans une zone de placement (*À l'extérieur*) et les découpes et trous
situés dans une zone de découpe (*Fabrication*) ; toucher le bord d'une zone est
permis. L'éditeur d'article les liste sous *Données de montage › Zones interdites*
(type, face, position et taille), où elles sont ajoutées, modifiées et supprimées.

## Modèles d'armoires des fabricants

Une armoire dont l'article est celui d'un fabricant (et non l'un de ceux du catalogue
intégré) avec un modèle 3D à la taille de l'armoire, tel que
l'apportent les paquets d'armoires du configurateur Rittal, montre ce modèle dans la
vue 3D et les exports 3D à la place du corps, des parois, de la porte et des plaques
génériques. Un modèle plus grand que l'armoire parce que des pièces dépassent de son
corps (pattes de fixation, charnières, poignées, serrures) est utilisé aussi : déplacé,
jamais mis à l'échelle, pour que son corps, reconnu à ses parois extérieures, coïncide
avec l'armoire ; un modèle d'une autre taille n'est pas utilisé : la vérification
*Modèles d'armoires des fabricants* avertit, et `add_enclosure` / `set_enclosure` le
disent (`model_not_used`). La porte et ce qui y est monté (lames de charnières, serrures, joints),
tels que la macro du fabricant les marque, sont translucides et s'ouvrent avec la
porte ; un modèle sans cette marque ouvre sa face avant de 20 mm. Les autres triangles
accompagnent la paroi dans le plan de laquelle ils se trouvent (masqués avec elle
lorsque les murs de devant sont masqués) ou restent à l'intérieur (plaque de montage,
plaque passe-câbles, brides). Les socles, kits de juxtaposition et montants 19 pouces
restent génériques. La porte s'ouvre du côté de ses charnières (la Rittal AX est
articulée à droite, voir [Porte de l'armoire](#porte-de-larmoire)).

## Plan de perçage et données CN

Les rails, goulottes et supports de jeux de barres reçoivent des trous taraudés sur
leur longueur, les appareils vissés sur la plaque reçoivent les trous de leurs données
d'article (`Mounting holes: M5: 9,12; 69,72`) ou deux trous par défaut ; **export CN**
par armoire et par face en DXF ou DWG (contour, un calque par diamètre de trou,
découpes, celles qui sont tournées ou arrondies par leur contour) ou CSV (avec la
rotation et le rayon d'angle de chaque découpe).

Un rail de montage est toujours vissé ou riveté (*Fixation* dans ses propriétés : trou
taraudé, trou de passage avec écrou, écrou à sertir, rivet aveugle ou goujon soudé ;
`set_panel_item fastening=rivet`) : ses points de fixation se trouvent dans les trous
oblongs d'un rail perforé, la vue 3D y montre les têtes des vis ou des rivets et la
nomenclature les vis, écrous ou rivets aveugles. Le rapport *Plan de perçage* liste
chaque trou et chaque découpe de chaque face avec sa lettre, ses cotes depuis le coin
inférieur gauche de la face (comme les données CN), sa taille, son filetage et son
opération ; un trou d'un diamètre lisse (`Mounting holes: Ø6: …`) là où la plaque
reçoit des trous taraudés est un *Trou de passage*. Une page *Plan de perçage* d'une armoire (*Nouvelle page de plan de
perçage*, `add_page kind=drilling enclosure=+CAB1`) dessine ses faces avec leurs trous
et découpes à une même échelle, cotées depuis ce coin, avec à côté les types de trous et
de découpes et leur nombre.

Une porte double (voir [Porte de l'armoire](#porte-de-larmoire)) est percée vantail par
vantail : le rapport, la page et les *Données CN* prennent chaque vantail comme une tôle
à part, cotée depuis son coin inférieur gauche, et la transmission aux machines crée un
programme pour chaque vantail (`CAB1_door_left.nc` ; `face=door_left` ou `door_right`
de `machining_plan` et `cnc_program`). Une découpe droite qui passe par-dessus le joint
est faite sur les deux vantaux, chacun aussi loin qu'elle s'étend sur lui ; une découpe
ronde ou tournée reste sur le vantail sous son milieu et est faite à la main. La
configuration pour le fabricant de l'armoire (`export_enclosure_configuration`) liste
les vantaux (`door_leaves`) et, pour tout ce qui est sur la porte, son vantail et sa
place sur lui (`leaf`, `leaf_x`) ; l'import les relit.

## Câblage virtuel et taux de remplissage des goulottes

Chaque liaison du schéma entre appareils placés est routée depuis son point de
connexion (appareils tournés, blocs auxiliaires, borne par borne) vers la goulotte à
laquelle la borne fait face, puis à travers le réseau de goulottes (plus court
chemin) → liste de fils avec longueurs, fils affichés en 2D / 3D.

**Taux de remplissage des goulottes** : sections des fils routés (avec isolant), des
câbles et des tubes rapportées à la section intérieure de la goulotte (entre ses
parois, son fond et son couvercle) sur son tronçon le plus rempli, sur la plaque de
montage comme sur les murs, le plafond et le sol d'une salle ;
goulottes colorées en vert / orange / rouge dans la
vue de face, taux de remplissage dans les propriétés de la goulotte, limite dans les
propriétés de l'armoire (70 % par défaut) ; rapport *Taux de remplissage des
goulottes*, le contrôle avertit au-dessus de la limite et donne un avis au-dessus de
80 % de celle-ci ; lorsqu'une goulotte est trop pleine, le câblage est routé de
nouveau, les fils les plus épais d'abord, et les fils font un détour (jusqu'à 10 ×
plus long) autour des tronçons qu'ils rempliraient au-delà de la limite ; les câbles
et tubes routés en 3D font de même autour des tronçons que les fils et les câbles
précédents remplissent déjà ; l'appareil sélectionné montre ses points de connexion.

## Climatisation

IEC/TR 60890, dans les propriétés de l'armoire : puissance dissipée des appareils
placés d'après les données de montage ou techniques de leurs articles (`Power loss: 7.5 W`), ou la
*Puissance dissipée* saisie dans les propriétés de l'appareil (p. ex. une alimentation à
mi-charge), chaque borne d'un bornier une fois, dans l'armoire où elle est placée, plus une
dissipation supplémentaire, surface effective selon le type d'installation (seule,
dans une rangée, isolée, murale, toit couvert), matériau (coefficient de transmission
thermique), températures ambiante et intérieure admissible
→ température intérieure, débit d'air du ventilateur à filtre (corrigé selon
l'altitude du site), échangeur de chaleur air/air (W/K, lorsque le degré de protection
doit être conservé) ou puissance du climatiseur, puissance de chauffage qui maintient
aussi l'intérieur au-dessus du point de rosée de l'air ambiant (humidité relative) ;
rapport *Climatisation des armoires*, le contrôle avertit lorsqu'un refroidissement
est nécessaire. Le panneau *Estimation du refroidissement (CEI 60890)* dimensionne
ventilateurs et climatiseurs avec un bilan thermique linéaire ; ce n'est pas la
vérification de l'échauffement selon la CEI 61439-1, 10.10.
Celle-ci est le panneau *Vérification de l'échauffement (IEC 61439-1)* à côté, avec
les cloisons horizontales et les ouvertures d'entrée et de sortie d'air de l'armoire
(IEC/TR 60890) et le résultat : la puissance dissipée à 80 % des courants assignés face
à la puissance dissipée admissible de l'article d'enveloppe, ou l'échauffement de l'air
à mi-hauteur et en haut avec les appareils trop chauds.

La carte thermique de la plaque de montage stratifie la température moyenne et ajoute
un panache au-dessus de chaque appareil ayant des données de puissance dissipée ; les
goulottes horizontales retiennent les panaches (l'air chaud s'accumule dessous), les
ventilateurs et les climatiseurs les atténuent.

![Carte thermique d'une plaque de montage à côté du calcul de climatisation de l'armoire](../../images/heat-map.png)

## Poids

Dans les propriétés de l'armoire, *Poids total* : le poids des pièces propres de
l'armoire (corps, parois latérales, paroi arrière et socle de son système ; aucune pour
un montage ouvert) et de ce qui y est monté, en kg tel que les articles stockent leur
poids. Un appareil compte une fois avec les articles que lui donne la nomenclature, quel
que soit le nombre d'éléments qui le montrent : un bornier chacune de ses bornes, ses
flasques d'extrémité, butées d'arrêt et ponts ; les accessoires et les plaques de montage comptent leur
article ; les rails, goulottes et jeux de barres leur longueur coupée (au mètre pour un
article vendu au mètre, sinon en pièces de la longueur de l'article). Les articles sans
poids et les éléments sans article comptent pour 0 kg et sont listés sous la valeur,
de même qu'une armoire sans article. Le
poids est recalculé quand un article d'un appareil de l'armoire change. La commande
`enclosure_weight` donne la même valeur. La visserie, les entretoises des rails, les
supports de jeux de barres ainsi que les fils et câbles à l'intérieur ne sont pas comptés, et un appareil placé dans plusieurs
armoires compte entièrement dans chacune.

## Armoires juxtaposées

Des armoires juxtaposées côte à côte avec des passages de câbles entre elles (découpes
dans les parois latérales en regard, ou côtés ouverts l'un vers l'autre) ; la vue 3D
montre tout l'ensemble, les fils passent d'une armoire à la suivante. La vue *salle*
montre toutes les armoires côte à côte à leurs emplacements, chaque ensemble à sa
position et avec sa rotation, fixées à la main ou reprises de l'implantation de
l'installation.

## Caractéristiques assignées de l'ensemble

Les caractéristiques assignées d'un ensemble (CEI 61439) sont des propriétés de son
armoire, de l'armoire de gauche d'une juxtaposition pour toute la juxtaposition
(panneau *Caractéristiques assignées de l'ensemble (IEC 61439)*) : courant assigné InA,
facteur de diversité assigné, courant assigné de courte durée admissible Icw avec sa
durée, courant de crête assigné admissible Ipk, courant de court-circuit conditionnel
assigné Icc avec le plus grand dispositif de protection pour lequel il est valable,
indice de protection (code IP) ; la forme de séparation est celle de ses sections. La vérification
*Caractéristiques assignées de l'ensemble (IEC 61439)* les contrôle face à
l'alimentation, aux circuits d'arrivée et de départ et aux courants de court-circuit
aux bornes d'arrivée (*Dimensionnement électrique, calculs et vérification*) ; le
rapport du même nom les liste pour chaque ensemble comme une plaque signalétique, avec
la tension assignée et la fréquence de l'alimentation, les appareils d'arrivée, les
départs avec le facteur de diversité et les courants de court-circuit aux bornes
d'arrivée. Le modèle de projet *Tableau de distribution (IEC 61439)* commence avec un
tel ensemble : l'armoire +DB1 avec ses caractéristiques assignées, l'alimentation, un
fusible d'arrivée et trois départs.

## Salles

*Espace de montage › Nouvelle salle* (plugin `rooms`) : une salle du bâtiment avec son
plan, sa hauteur et son emplacement dans l'installation. Le plan est un rectangle ou
un contour de murs à angle droit (salles en L, en U ou en T) : *Plan* le montre de
dessus, *Dessiner les murs* le dessine en cliquant les coins (sur une grille de 50 mm,
fermé en cliquant le premier coin ou par Entrée), les murs se déplacent en les faisant
glisser (un coin déplace les deux murs qui s'y rejoignent) ou reçoivent une longueur dans les propriétés de la salle
(commandes `set_room_outline`, `set_room_wall`).

- **Les murs intérieurs** (*Espace de montage › Dessiner › Murs intérieurs*, commandes
  `add_inner_wall`, `set_inner_wall`) sont dessinés dans le plan en cliquant leurs
  extrémités (une chaîne, à angle droit ; une extrémité proche d'un mur s'y accroche),
  se déplacent en les faisant glisser transversalement, sélectionnés à leurs extrémités pour changer leur longueur, reçoivent longueur et
  épaisseur dans les propriétés de la salle et se suppriment avec Suppr ; leurs deux côtés (`inner1a`, `inner1b`) sont des faces comme
  les murs.
- **Les portes et fenêtres** (*Espace de montage › Dessiner › Porte / Fenêtre*,
  commandes `add_wall_opening`, `set_wall_opening`) sont des ouvertures dans un mur,
  placées en cliquant le mur dans le plan ou dans la vue du mur : une porte repose sur
  le sol, une fenêtre a sa hauteur d'allège ; taille, position, allège et mode
  d'ouverture se trouvent dans leurs propriétés. *Ouverture* (`opens`) choisit les
  charnières au bord gauche ou droit (vu de l'intérieur de la salle) avec un battant
  s'ouvrant vers l'intérieur ou l'extérieur de la salle, ou un vantail coulissant vers
  la gauche ou la droite le long du mur. Le plan dessine le vantail avec son débattement
  (depuis la surface extérieure du mur lorsqu'il s'ouvre vers l'extérieur) ou le
  vantail coulissant avec sa course, la vue du mur le symbole d'ouverture (sa pointe
  aux charnières, en tirets lorsque le vantail s'ouvre en s'éloignant de
  l'observateur) ou une flèche. Le contrôle garde libres d'armoires le débattement
  d'une porte s'ouvrant vers l'intérieur et la course d'une porte coulissante devant
  le mur.
- **Les armoires** (leurs ensembles juxtaposés) y sont posées à un emplacement du
  plan, où on les fait glisser dans le plan (R tourne l'armoire sélectionnée autour de
  son centre), et se déplacent avec la salle. Une armoire hors de la salle, à cheval
  sur un mur, dans un mur intérieur ou dans le débattement d'une porte est dessinée
  dans la couleur d'avertissement, et le pointeur placé dessus en donne la raison.
- Chaque mur (vu de l'intérieur de la salle) et le plafond portent des rails de
  montage, des goulottes et des appareils : un appareil sur un mur repose sur un rail,
  sauf si son article est marqué *Montage mural* (éditeur d'article › Données de
  montage, un badge `MUR` dans les arborescences d'articles, filtre *Seulement les
  articles pour montage mural direct*), auquel cas il va directement sur le mur
  (*Insertion › Article à montage mural*, également sans repère d'appareil).
- **Prises, interrupteurs et chauffage** (*Insertion › Prises, interrupteurs,
  chauffage*) : prises de courant, prises réseau et d'antenne, interrupteurs,
  boutons-poussoirs, variateurs, thermostats d'ambiance, collecteurs de circuits de
  chauffage et boîtiers de régulation pièce par pièce (RTL / TH), dessinés avec leurs
  modèles dans la vue 3D. Le menu comporte un onglet pour les prises, les
  interrupteurs et le chauffage, une recherche, des filtres par fabricant et par type,
  la liste et l'article choisi avec son modèle 3D (faites glisser pour le tourner), sa
  taille et sa hauteur de pose (*Placer sur le mur* ou un double-clic le place).
  Il liste
  les articles génériques du catalogue (`GEN.SOCKET-F-UP`, `GEN.SW-2WAY-UP`, …,
  collecteurs `GEN.HCM-2` … `GEN.HCM-12`, le nombre de circuits étant choisi dans le
  menu, `GEN.RTL-BOX`, les prises suisses selon SN 441011 `GEN.SOCKET-T13-UP` …
  `GEN.SOCKET-T25-5P-UP`) et ceux de la base d'articles et des catalogues fournis `gira`
  (System 55), `mdt` (boutons-poussoirs KNX, bouton-poussoir en verre, régulateur de
  température ambiante) et `cosmo` (collecteurs Standard et Balance, boîtiers de
  régulation) ; un article d'un catalogue fourni entre dans le projet lorsqu'il est
  choisi. Un article ayant une *Hauteur de pose* dans ses données techniques va sur le
  mur à cette hauteur (son milieu au-dessus du sol : prises de courant et prises
  réseau 300 mm, interrupteurs 1050 mm, thermostats 1500 mm, boîtiers de régulation
  250 mm) à l'endroit où le mur est cliqué. Les collecteurs ont un piquage pour le
  départ et le retour et une paire par circuit, vers le bas, pour le routage des
  tuyaux.
- Le **sol** (face `floor`) porte les articles marqués *Montage au sol* (pompes,
  réservoirs, compresseurs ; un badge `SOL`, filtre *Seulement les articles posés au
  sol*) : *Insertion › Article posé au sol*, appareils à placer dans la vue du sol,
  commande `mount_on_wall` avec `face` `floor`. Ils sont dessinés dans le plan, s'y
  déplacent en les faisant glisser et se suppriment avec Suppr.
- **Les traversées de mur** (*Espace de montage › Dessiner › Traversée de mur*,
  commande `add_wall_opening` avec `kind` `penetration` ; 300 x 200 mm, 300 mm sous le
  plafond sauf indication contraire) vont dans les murs extérieurs et mènent à la
  salle située derrière le mur (jusqu'à 1 m de distance, y compris à travers des
  salles tournées l'une par rapport à l'autre) : les câbles, tubes et tuyaux sont
  routés de salle en salle à travers elles. Le plan les dessine, ainsi que le chemin à
  travers le mur, en tirets ; `list_rooms` indique où mène chacune.
- **Les entrées de bâtiment** (*Espace de montage › Dessiner › Entrée de bâtiment*,
  commande `add_wall_opening` avec `kind` `entry` ; 200 x 200 mm, 600 mm au-dessus du
  sol sauf indication contraire) sont les pénétrations de branchement des murs
  extérieurs : le câble d'alimentation, la conduite d'eau principale et les autres
  lignes venant de l'extérieur du bâtiment entrent par elles. Un câble ou un tuyau
  allant d'un appareil de la salle à un appareil situé hors du bâtiment (son lieu
  n'est aucune des salles ni des armoires de l'implantation, par exemple l'armoire de
  distribution de câbles du distributeur) est routé vers l'entrée de bâtiment la plus
  proche.
- **Les chemins de tuyauterie** (*Espace de montage › Dessiner › Chemin de
  tuyauterie*, commande `add_pipe_run`) sont dessinés sur un mur, le plafond ou le sol
  en cliquant leurs coins (à angle droit), à 100 mm devant un mur, 300 mm sous le
  plafond ou 200 mm au-dessus du sol sauf indication contraire : les flexibles, tubes
  et tuyaux du schéma sont routés le long d'eux comme les fils le long des goulottes.
  Le plan les montre en tirets.
- **L'extérieur du bâtiment :** chaque mur d'une salle a aussi sa face extérieure
  (faces `outside1`, `outside2`, …, vues de l'extérieur, *Face extérieure du mur n*
  dans le menu des murs) et le plafond son dessus (face `rooftop`) : les luminaires de
  façade, capteurs et caméras vont sur la face extérieure d'un mur extérieur comme sur
  un mur à l'intérieur (sur un rail ou, s'ils sont marqués *Montage mural*,
  directement), une station météo ou d'autres articles marqués *Montage au sol* sont
  posés sur le toit. Leurs câbles et tuyaux traversent le mur (ou le plafond) juste
  derrière eux pour entrer dans la salle. Le contrôle signale de tels éléments
  lorsqu'une autre salle se trouve juste derrière le mur ou au-dessus du plafond (à
  moins de 1 m).

Le contrôle signale les appareils sur un mur qui ne sont ni l'un ni l'autre, les rails
ou appareils au-dessus d'une porte ou d'une fenêtre, les chemins de tuyauterie en
travers d'une porte ou d'une fenêtre, les éléments au plafond en dehors du plan, les
murs intérieurs qui sortent de la salle, les armoires et articles posés au sol dans le
débattement d'une porte ou dans un mur intérieur, les articles posés au sol à
l'emplacement d'une armoire ou non prévus pour être posés au sol, ainsi que les
armoires et articles posés au sol hors de la salle (ou à cheval sur un mur), les
armoires plus hautes que son plafond, les traversées de mur qui ne mènent à aucune
salle. Les salles n'ont ni calcul de climatisation ni données CN.

**Plusieurs salles** se trouvent à leurs emplacements dans l'installation (*Coin
arrière gauche de la salle* dans ses propriétés, commandes `add_room` / `set_room`
avec `x`, `z` et `angle`). Le plan d'une salle montre en estompé les salles qui
l'entourent avec leurs noms et leurs armoires (celles qui sont à côté, non celles des
niveaux au-dessus et au-dessous) ; un double-clic ouvre l'une d'elles. *Espace de
montage › Afficher › Toutes les armoires* montre chaque salle et chaque armoire à sa
place en 3D, avec les parcours entre elles.

Le navigateur (*Enveloppes et salles*) a le **terrain** à sa racine, au-dessus des
bâtiments avec leurs niveaux et leurs salles et des salles hors des bâtiments. Un clic
sur une salle conserve la vue 3D lorsqu'elle est affichée et montre sinon le plan de
la salle. Un clic sur le terrain montre le plan de masse de tous les bâtiments dans
l'Espace de montage (la molette zoome, le glissement le déplace, un clic sur une salle
ouvre son plan ; dans le mode d'édition *Terrain › Déplacer les bâtiments*, un
bâtiment est glissé à sa place et R le tourne de 90° autour de son milieu, avec ses
salles, armoires, escaliers et toits et les salles qui s'y trouvent sans être sur l'un
de ses niveaux) ou, dans la vue 3D, toute
l'installation avec ses bâtiments, dalles, escaliers et toits ; un clic sur un bâtiment
montre le plan de masse avec ce bâtiment mis en évidence. Un niveau cliqué alors que
la vue 3D est affichée montre toutes les salles de ce niveau côte à côte à leurs
emplacements, avec les armoires qui s'y trouvent, les dalles et les escaliers
atteignant le niveau (sans les toits) ; un second clic montre de nouveau toute
l'installation. Le menu contextuel du terrain ajoute un bâtiment, dessine la limite du
terrain ou place le point de référence, celui d'un bâtiment un niveau au-dessus ou un
sous-sol, celui d'un niveau une salle sur ce niveau.

Les lignes du navigateur se glissent pour changer leur ordre : une salle entre d'autres
salles (sur le niveau de la salle à côté de laquelle elle est déposée), une enveloppe
entre d'autres enveloppes – une enveloppe juxtaposée dans sa juxtaposition, qui est
juxtaposée à nouveau dans le nouvel ordre, ou avec toute sa juxtaposition avant ou
après une autre juxtaposition, dans la salle où celle-ci se trouve – et un bâtiment
entre les bâtiments (commande `move_enclosure`).

## Limite du terrain et point de référence

Le **terrain** (*Espace de montage › Terrain*, le menu contextuel du terrain, la
section *Terrain* du volet Bâtiments ; plugin `buildings`) est la parcelle sur
laquelle se trouve l'installation.

- **Limite du terrain** (*Terrain › Limite du terrain*, commande `set_plot`) :
  dessinée dans le plan de masse coin par coin (un clic sur le premier coin, un
  double-clic ou Entrée la ferme, Retour arrière reprend le dernier coin, Échap
  arrête) ; les coins s'accrochent aux coins des salles (à l'intérieur et à
  l'extérieur de leurs murs), des gaines et au point de référence. Ses coins se
  déplacent ensuite dans le plan de masse en les faisant glisser. La limite ne doit
  pas se croiser elle-même ; le plan de masse écrit son nom et sa surface, le volet
  ses coins, sa surface et sa longueur. **Tous les bâtiments doivent rester à
  l'intérieur** : le contrôle *Bâtiments, niveaux et gaines* signale comme erreurs les
  salles dont les murs extérieurs dépassent la limite, et avertit des toits qui la
  dépassent par leur débord et des armoires situées en dehors ; le plan de masse les
  dessine dans la couleur des erreurs et `plot` les liste.
- **Point de référence** (*Terrain › Point de référence*, commande
  `set_reference_point`) : un point géoréférencé de l'installation (sa position dans
  l'installation, ses coordonnées est et nord et son altitude au-dessus du niveau de
  la mer dans un système de coordonnées de référence tel que `EPSG:25832`, la
  direction du nord de la grille dans l'installation et, si elles sont connues, sa
  latitude et sa longitude). Chaque point de l'installation est mesuré à partir de
  lui : le plan de masse montre les coordonnées sous le pointeur (coordonnées est et
  nord, ou la distance à l'est et au nord du point), une flèche du nord, et
  `list_buildings` les coordonnées est et nord et l'altitude de l'origine de chaque
  bâtiment ; `locate` convertit entre l'installation et le système de coordonnées. Les
  exports IFC écrivent le nom du terrain ainsi que la latitude, la longitude et
  l'altitude dans leur site.
- **Mesurer** (*Terrain › Mesurer*, commande `measure`) : deux points cliqués dans le
  plan de masse donnent leur distance, la distance à l'est et au nord du second et sa
  direction par rapport au nord de la grille.

## Bâtiments, niveaux et gaines

*Espace de montage › Bâtiments* (plugin `buildings`) gère les bâtiments de
l'installation dans des onglets : *Terrain* (le terrain, les champs photovoltaïques au
sol, les liaisons entre bâtiments), *Bâtiment* (le bâtiment choisi avec ses niveaux,
gaines et escaliers), *Toits*, *Mise à la terre*, *Plan sur papier* et *Installation
électrique* (ces deux derniers pour un niveau).
Chaque onglet dessine un plan de masse de toutes les salles (un niveau mis en
évidence), des gaines, des escaliers atteignant le niveau affiché (marches et ligne de
foulée), des toits (égouts, faîtages et arêtes en tirets) avec leurs fenêtres de toit,
et des liaisons.

- Un **bâtiment** (commande `add_building`) a un emplacement dans l'installation (x, z
  et une rotation) et des **niveaux** superposés (`add_level`, `set_level` : nom,
  hauteur du sol au-dessus du niveau du terrain du bâtiment, hauteur de sol à sol ;
  une élévation négative est un sous-sol). Un nouveau bâtiment reçoit un niveau `L0`
  au niveau du terrain et se place à côté de ce qui se trouve dans l'installation ;
  les nouveaux niveaux vont au-dessus (`L1`, `L2`, …) ou au-dessous
  (`B1`, `B2`, …).
- **Les salles reposent sur des niveaux** (propriétés de la salle › *Bâtiment*,
  *Nouvelle pièce sur ce niveau* / *Placer une pièce ici* dans le volet, commandes
  `place_on_level`, `add_room` avec `building` et `level`) : l'emplacement de la salle
  est alors mesuré dans le plan du bâtiment, elle repose sur le sol du niveau et se
  déplace avec le bâtiment et son niveau. Une nouvelle salle sur un niveau est aussi
  haute que le niveau moins sa dalle de plafond (300 mm) et se place à côté des autres
  salles du niveau. Le navigateur regroupe les salles par bâtiment et par niveau : une
  salle glissée sur un niveau (ou sur l'une de ses salles) est placée sur ce niveau ;
  un niveau qui y est cliqué est sélectionné, et *Nouvelle salle* place alors la
  nouvelle salle dessus (un second clic le désélectionne) ; le menu contextuel d'un
  niveau et de ses salles propose *Nouvelle pièce sur ce niveau*, celui d'une salle
  dans un bâtiment *Retirer du bâtiment*. La suppression d'un niveau ou d'un bâtiment
  laisse ses salles là où elles se trouvent dans l'installation.
- **Les gaines** (`add_shaft`, `set_shaft`) traversent un bâtiment d'un niveau jusqu'à
  un autre, à un emplacement de son plan : les câbles, tubes et tuyaux sont routés à
  travers elles d'une salle vers les salles au-dessus et au-dessous dont la gaine
  traverse le plan, de sous le plafond de l'une jusqu'au-dessus du sol de la suivante.
  Le plan d'une salle montre les gaines qui traversent son niveau.
- **Les escaliers** (*Nouvel escalier* dans le volet, `add_stair`, `set_stair`) mènent
  du sol d'un niveau jusqu'au sol d'un autre : *droit*, *tournant une fois* sur un
  palier d'angle, *tournant deux fois* sur deux paliers d'angle, à *palier
  intermédiaire* (deux volées côte à côte) ou *hélicoïdal* autour d'un noyau, tournant
  à gauche ou à droite. Leur pied est le milieu du bord avant de la marche la plus
  basse dans le plan du bâtiment, avec la direction de la première volée, la largeur
  des volées et le giron d'une marche ; les marches découlent de la différence de
  hauteur (hauteurs de marche proches de 175 mm). Les plans des salles montrent les
  escaliers sur leur niveau (en tirets là où ils montent d'en dessous), la vue 3D
  leurs marches et paliers et la trémie dans la dalle au-dessus.
- **Les toits** (*Nouveau toit* dans le volet, `add_roof`, `set_roof`) : *plat*, *en
  appentis*, *à deux pans*, *à quatre pans* ou *en pavillon* au-dessus d'un rectangle
  du plan du bâtiment (un nouveau toit couvre les salles du bâtiment), avec la hauteur
  de son égout, sa pente, son débord et son épaisseur ; un toit à deux pans ou en
  appentis s'étend le long de x ou de z. La sous-face du toit commence à l'égout
  au-dessus des murs et monte selon la pente. Là où elle est plus basse que le plafond
  d'une salle située en dessous, y compris sur plusieurs niveaux à la fois (égout à
  hauteur de jambette au-dessus du plancher des combles, ou sous le plafond du niveau
  inférieur), elle devient le plafond de cette salle : la salle a des hauteurs
  différentes selon l'endroit. Ses murs s'arrêtent sous le rampant dans la vue 3D, la
  vue d'un mur dessine la ligne où il s'arrête, le plan ombre les parties sous le
  rampant avec leur hauteur la plus basse, et le volet et `list_buildings` donnent le
  plafond le plus bas et le plus haut de chacune de ces salles. Les **fenêtres de
  toit** (`add_roof_window`, `set_roof_window` ; 780 × 1180 mm sauf indication
  contraire) se trouvent dans un versant, à leur milieu dans le plan, avec leur
  largeur le long de l'égout et leur longueur dans le sens de la pente ; elles sont
  visibles de l'extérieur et depuis la salle située en dessous.
- **Les champs photovoltaïques** (*Champ photovoltaïque* sous un toit dans le volet,
  `add_pv_array`, `set_pv_array`) : des rangées de modules solaires sur n'importe
  quelle forme de toit. Sur un versant, ils reposent **parallèlement** à la couverture
  sur des rails fixés par des crochets de toit : deux rails sous chaque rangée de
  modules en portrait, sous chaque colonne en paysage, les crochets espacés au plus de
  la distance entre crochets (1200 mm sauf indication contraire). Sur un toit plat,
  ils sont **inclinés** vers un côté (15° sauf indication contraire, orientés dans la
  direction donnée) ou **est-ouest** par paires sur des supports lestés, les rangées
  assez éloignées pour ne pas se faire d'ombre avec un soleil d'hiver à 17° (ou à une
  distance donnée). Un champ repose sur le versant situé sous son milieu ; son article
  de module (les génériques `GEN.PV-430W` et `GEN.PV-400W-FB`, ou des modules des
  catalogues fournis `longi` et `jinko`) donne la taille des modules et sa puissance
  crête. Le matériel de montage provient de son **système de montage** : un rail ou un
  support de la base d'articles dont les accessoires sont ses crochets de toit,
  raccords de rails, pinces d'extrémité et intermédiaires (celle qui correspond à la
  hauteur du cadre du module), lests et déflecteurs de vent ; le système générique
  `GEN.PV-RAIL-40` / `GEN.PV-BASE-S15` / `GEN.PV-BASE-EW10` complète ce qui manque à
  un système. Les modules (sauf si un appareil, un générateur photovoltaïque, les
  compte) et le matériel de montage vont dans la nomenclature ;
  `list_buildings` donne les modules, la puissance crête et le matériel de chaque
  champ. Le plan de masse dessine les modules, la vue 3D les modules avec leurs cadres
  et leurs boîtes de jonction, les rails sur leurs crochets de toit, les supports et
  les déflecteurs de vent.
  *Afficher › Masquer les modules photovoltaïques* omet les modules pour montrer le
  montage, *Afficher › Modules photovoltaïques transparents* les montre transparents
  avec le câblage en dessous. Le montage
  a un **point de mise à la terre** avec une pince de mise à la terre
  (`GEN.PV-EARTH-CLAMP`, dans la nomenclature) sur chaque rail ou rangée de supports ;
  son **conducteur de mise à la terre** (`earthing` : l'appareil d'une barre de terre
  ou d'équipotentialité) les relie et va jusqu'à cette barre. La vue 3D dessine le
  **câblage** de chaque chaîne : les câbles de chaque module : son câble plus (rouge)
  et son câble moins (noir) sortant de sa boîte de jonction, le câble plus d'un module
  rejoignant le câble moins du suivant à un connecteur sous les modules, et le câble
  moins du premier module et le câble plus du dernier le long du toit, à travers
  celui-ci à côté du champ et, en dessous, jusqu'au **coffret de raccordement du
  générateur** du champ (`combiner`, un appareil tel que `GEN.GAK-2S`)
  et de là un câble principal CC (plus et moins) vers chaque onduleur (sans coffret de raccordement du générateur,
  directement jusqu'à l'onduleur), et le conducteur de mise à la terre (vert-jaune)
  jusqu'à sa barre, pour autant que les appareils soient placés dans l'implantation. Un clic sur un champ dans la vue 3D ouvre ses
  **propriétés** : où il se trouve, ses modules avec leurs données électriques, leur
  puissance crête et leur surface, son montage avec le matériel et la mise à la terre,
  ses chaînes avec leurs tensions, leurs courants et la longueur de leurs câbles, ses
  problèmes, et les réglages du volet Bâtiments. Une salle sous le toit affichée seule
  montre aussi les champs situés au-dessus d'elle et les fenêtres de toit de
  l'extérieur. Un **clic sur un toit** dans la vue 3D montre le toit
  dans les *Propriétés de l'implantation* : sa forme, son égout, sa pente, ses
  fenêtres de toit et ses champs photovoltaïques ; une fenêtre de toit ou un champ
  photovoltaïque ajouté là se place à l'endroit où le toit a été cliqué, et le nouveau
  champ est sélectionné avec ses propriétés.
- **Les champs photovoltaïques au sol** (*Champs photovoltaïques au sol* dans le
  volet : *Champ photovoltaïque* devant ce qui se trouve dans l'installation, *Placer
  sur le plan de masse* à l'endroit cliqué ; `add_pv_array`
  et `set_pv_array` sans `building` ni `roof`) : des champs montés au sol sur le
  terrain, leur milieu dans l'installation. Ils sont disposés en rangées de **tables**
  orientées dans la direction donnée (25° sauf indication contraire) : `stack` modules
  superposés sur une table (2), le bord inférieur à `clearance` au-dessus du sol
  (800 mm), deux rails sous chaque rangée de modules sur des poutres de table, chaque
  poutre sur un pieu battu avant et un pieu battu arrière espacés au plus de la
  distance entre pieux le long de la table (`span`, 2,5 m), les tables assez éloignées
  pour ne pas se faire d'ombre avec un soleil d'hiver à 17° (ou à la distance entre
  rangées donnée). Le système générique est le pieu `GEN.PV-POST-RAM` avec la poutre
  de table `GEN.PV-TABLE-BEAM`, les rails, raccords de rails, pinces de modules et la
  pince de mise à la terre (sur le premier pieu avant de chaque table) comme
  accessoires ; un système de montage de la base d'articles (sous-groupe *PV ground
  post*) apporte les siens. Les modules et le montage vont dans
  la nomenclature au nom du terrain ; le plan de masse et la vue 3D de tout le site
  les dessinent, un clic sur l'un d'eux dans l'un ou l'autre ouvre ses propriétés.
  Leurs chaînes sont celles des champs sur les toits ; leurs câbles (et le conducteur
  de mise à la terre) courent au dos des modules, descendent dans une tranchée de
  câbles de 0,7 m de profondeur et remontent jusqu'au coffret de raccordement du
  générateur, à l'onduleur ou à la barre. `plot` et `list_buildings` les listent avec
  le terrain ; les contrôles signalent les champs au sol qui se chevauchent, qui sont
  sur une salle ou une armoire, et hors de la limite du terrain.
- **Les chaînes photovoltaïques** (*Chaîne* sous un champ photovoltaïque dans le
  volet, `add_pv_string`, `set_pv_string`, `pv_strings`) : les modules d'un champ en
  série sous forme de chaînes, plusieurs chaînes de même type en parallèle, chacune
  sur un tracker MPP d'un onduleur ou d'un régulateur de charge (un appareil dont
  l'article a des données d'entrée photovoltaïque : `Max. PV input voltage`, `MPPT
  voltage range`, `MPP trackers`, `Max. input current per MPPT`, `Max. short-circuit
  current per MPPT` ; les onduleurs génériques `GEN.INV-PV-10KW` et `GEN.INV-PV-40KW`,
  les Victron Inverter RS Smart Solar et SmartSolar MPPT les ont). Des valeurs de la
  fiche technique du module (`Open-circuit voltage`, `Short-circuit current`,
  `Voltage` / `Current at maximum power`, les coefficients de température de Voc, Isc
  et Pmax) et des températures de cellule de l'étude (-10 / 25 / 70 °C sauf indication
  contraire) découlent la **tension la plus élevée** (circuit ouvert à la température
  la plus basse), la tension **moyenne** et la **tension la plus basse** (à la
  puissance maximale, à la température moyenne et à la plus élevée, avec le
  coefficient de la puissance), le courant à la puissance maximale, le courant de
  court-circuit à la température la plus élevée et la puissance. Le rapport *Chaînes
  photovoltaïques* liste chaque chaîne avec ces valeurs, la puissance totale et les
  températures. Le contrôle signale les chaînes dont la tension la plus élevée dépasse
  la plus grande tension d'entrée de leur onduleur ou la tension système de leurs
  modules, les chaînes en dessous ou au-dessus de la plage MPP de leur tracker, les
  trackers que l'onduleur n'a pas, les trackers dont les chaînes dépassent ensemble
  leur courant de court-circuit ou d'entrée ou diffèrent en tension, et les champs
  ayant plus de modules dans des chaînes qu'ils n'en comptent ou des modules dans
  aucune chaîne.
- **Les prises de terre** (*Mise à la terre et protection contre la foudre* dans le
  volet, `add_earth_electrode`, `set_earth_electrode`) : une **prise de terre à fond
  de fouille** dans le radier du niveau le plus bas, une boucle fermée à 100 mm à
  l'intérieur des murs extérieurs, divisée par des feuillards transversaux en mailles
  de 20 × 20 m au plus (`GEN.ER-STRIP-FE30`, ses écarteurs tous les 2 m et ses
  raccords en croix), une **prise de terre en boucle** dans le sol à un mètre à
  l'extérieur des murs et à un demi-mètre de profondeur (`GEN.ER-STRIP-V4A30`), et des
  **piquets de terre** à un emplacement du plan, enfoncés à partir d'un demi-mètre de
  profondeur (éléments `GEN.ER-ROD-1500`, pointe et collier). Chaque prise de terre a
  un **matériau** (acier galvanisé à chaud, acier inoxydable V4A, cuivre, acier
  cuivré) et un **diamètre** (d'un piquet, ou d'un fil rond à la place d'un
  feuillard) ; son article est celui de la base d'articles ou du catalogue ayant ce
  matériau et ce diamètre (d'après les données techniques `Material` et `Diameter`),
  sauf si un article est choisi. Les murs extérieurs sont le rectangle que couvrent les toits,
  sinon celui des salles. Une prise de terre reliée à une barre principale de terre
  (un appareil) monte jusqu'à elle avec une patte de raccordement. Tout cela va dans
  la nomenclature.
- **La protection contre la foudre** (`set_lightning_protection`, `add_air_rod`,
  `set_air_rod`) : de classe I à IV, un **dispositif de capture** formé de conducteurs
  sur les faîtages et les arêtes des toits en pente, ainsi qu'en périphérie et en
  maillage (5, 10, 15 ou 20 m selon la classe) sur les toits plats et en appentis, et
  des **pointes de capture** qui y sont reliées ; des **conducteurs de descente**
  autour des murs extérieurs, espacés au plus de 10, 10, 15 ou 20 m (au moins deux, ou
  autant qu'indiqué), chacun de sous l'égout jusqu'à son **joint de contrôle** à un
  mètre au-dessus du sol, puis dans le sol jusqu'à la prise de terre en boucle (sinon
  la prise de terre à fond de fouille ou les piquets de terre), le conducteur de
  toiture de l'égout, par-dessus le toit, jusqu'au dispositif de capture. Le
  **matériau** et le **diamètre** des conducteurs et de chaque pointe déterminent
  leurs articles, la **quincaillerie de montage** est constituée des supports de
  conducteur sur le toit et sur les murs (supports de toiture, de faîtage ou de toit
  plat, supports muraux avec ou sans entretoise) à une distance qui leur est propre,
  une pointe se tient dans un support de pointe ou sur un socle en béton ; la hauteur
  des joints de contrôle se règle aussi. Le fil rond, ses supports, les pointes avec
  leurs supports ou socles, les joints de contrôle, les entrées de terre et les
  colliers vont dans la nomenclature. Un clic sur une prise de terre, un conducteur ou
  une pointe dans la vue 3D ou le plan de masse ouvre ses **propriétés** avec tous ces
  réglages. Les champs photovoltaïques sur les toits doivent se trouver sous sa
  protection selon l'**angle de protection** de la classe (70 - 79° jusqu'à 2 m
  au-dessus de la surface, jusqu'à 23° au rayon de la sphère fictive). La vue 3D et le
  plan de masse dessinent les prises de terre et le système. *Terrain › Mise à la
  terre et protection contre la foudre* les ajoute à un bâtiment : prises de terre à
  fond de fouille et en boucle, piquets de terre et pointes de capture cliqués dans le
  plan de masse, protection contre la foudre avec sa classe.
- **Les liaisons entre bâtiments** (`add_site_link`, `set_site_link`) : une tranchée
  de câbles, un fourreau ou un pont de câbles allant d'une entrée de bâtiment d'une
  salle à une entrée de bâtiment d'une salle d'un autre bâtiment, par des coins dans
  l'installation. Les parcours les empruntent comme une traversée de mur ; leur
  longueur est donnée ou découle du chemin (jusqu'à 800 mm sous le sol pour une
  tranchée ou un fourreau, à la hauteur de l'entrée la plus haute pour un pont).

Le contrôle *Bâtiments, niveaux et gaines* signale les salles sur des niveaux
disparus, les salles plus hautes que leur niveau ou qui se chevauchent sur un niveau,
les niveaux qui se chevauchent, les gaines ne reliant pas deux salles, les armoires et
articles posés au sol qui se trouvent dans une gaine, les liaisons dont les entrées de
bâtiment ont disparu, les escaliers sans niveaux valides, avec une hauteur de marche
hors de 140 - 200 mm ou enfreignant la règle du pas (deux fois la hauteur de marche
plus le giron 590 - 650 mm), les fenêtres de toit hors de leur versant ou à cheval sur
un faîtage ou une arête, les salles dans lesquelles le toit descend jusqu'au sol, les
armoires plus hautes que le plafond rampant à leur emplacement et les éléments sur les
murs ou le plafond au-dessus du rampant, les champs photovoltaïques hors de leur toit
ou à cheval sur un faîtage, une arête ou son bord, inclinés sur un toit en pente,
au-dessus d'une fenêtre de toit ou les uns sur les autres, les champs photovoltaïques
au sol qui se chevauchent, qui sont sur une salle ou hors de la limite du terrain, et
les champs photovoltaïques dont l'appareil manque ou compte un autre nombre de modules
ou dont la barre de terre manque, les prises de terre dont la barre manque, les
piquets de terre à l'intérieur des murs, une protection contre la foudre sans prise de
terre ou avec moins de conducteurs de descente que sa classe n'en exige, les pointes
de capture hors des toits et les champs photovoltaïques hors de la protection du
dispositif de capture. L'exemple 15 (`plant_buildings`) montre un bâtiment principal
avec deux niveaux et une gaine, un local de pompage relié par une tranchée de câbles
dans laquelle est routé un câble moteur, des luminaires de façade et une station météo
sur le toit ; l'exemple 16 (`office_building`) ajoute un immeuble de bureaux avec des
combles sous un toit à deux pans, un escalier tournant sur un palier d'angle, des
fenêtres de toit, un champ photovoltaïque de dix modules LONGi sur rails et crochets
de toit dans le versant arrière avec son onduleur et la barre d'équipotentialité de
son montage sur le mur pignon des combles, une prise de terre à fond de fouille sur la
barre principale de terre, une prise de terre en boucle et un système de protection
contre la foudre de classe III avec une pointe de capture, des prises et interrupteurs
Gira et MDT et un collecteur de circuits de chauffage COSMO.

**En 3D**, *Espace de montage › Afficher › Bâtiment entier* montre le bâtiment de la
salle affichée avec tous ses niveaux et salles, leurs dalles, les escaliers et les
toits ; *Toutes les armoires* montre ainsi chaque bâtiment de l'installation. Les
toits et les murs pignons sont vus de l'extérieur comme les murs (translucides, ou
omis avec *Masquer les murs de devant*) ; *Masquer le plafond* omet les plafonds et
les toits pour regarder dans le bâtiment. L'installation en 3D dessine la limite du
terrain sur le sol et le point de référence sous forme de poteau.

![Plan de l'exemple electrical_room : salle en L, mur intérieur, porte, fenêtre et les deux armoires](../../images/room.png)

## Plans sur papier

Les plans d'installation électrique sont dessinés sur le dessin du bâtiment fourni par
l'architecte. Un **plan sur papier** se place sous un niveau (volet *Bâtiments*, onglet
*Plan sur papier*, choisir le niveau du plan de masse, *Plan…* ; ligne de commande
`import_floor_plan`) : une image (PNG, JPEG,
TIFF, GIF, WebP, BMP) ou une page d'un fichier PDF, un scan (y compris ceux des
scanners de bureau, qui découpent une page en une image de fond et des masques de
télécopie en noir et blanc) ou un dessin (ses lignes et ses surfaces remplies ; les
textes ne sont pas dessinés). Pour un fichier PDF de plusieurs pages, la page se
choisit dans le volet. Le plan de masse le montre sous les salles du niveau, et le
plan de chaque salle du niveau le montre sous la salle à sa place
(*Afficher › Plan sur papier* dans le ruban de l'espace de montage, activé par
défaut ; le sol de la salle est alors dessiné transparent) ; l'image est conservée dans le projet sous forme de PNG en niveaux de gris (la crate `openecraft-scan` lit les
fichiers, `openecraft_core::panel::floorplan` contient le reste).

- **Échelle et emplacement** (*Échelle*, *Résolution*, *Coin supérieur gauche*,
  *Rotation*, *Affiché* ; commande `set_floor_plan`) : l'échelle du dessin (1:100 pour
  un nouveau) et la résolution du scan (tirée de la page PDF, 150 dpi pour une image)
  donnent la taille d'un pixel dans le bâtiment. *Mesurer* (commande
  `calibrate_floor_plan`) fixe l'échelle à partir de deux points cliqués dans le plan
  de masse et de leur distance, une cote du dessin. Le coin supérieur gauche de
  l'image se trouve à un point du plan du bâtiment, l'image étant tournée autour de
  lui comme une salle.
- **Zone** (*Choisir*, `area` de `set_floor_plan`) : la partie de l'image dans
  laquelle les salles sont recherchées, sans cartouche, coupes ni autres dessins de la
  feuille ; affichée en tirets.
- **Détecter les pièces** (commande `detect_floor_plan`) trouve les murs, portes,
  fenêtres et salles dans le plan et les montre dans le plan de masse : les salles
  entourées, les portes dans la couleur des avertissements, les fenêtres en bleu, le
  débattement d'une porte sous forme d'un point à sa charnière. Rien ne change encore.
- **Créer les pièces** (commande `trace_floor_plan`) crée sur le niveau une salle pour
  chaque salle trouvée (`+ROOM1`, …) : son contour suit les faces intérieures de ses
  murs, elle est aussi haute que le niveau moins sa dalle, à sa place dans le
  bâtiment ; une porte va dans la salle vers laquelle elle s'ouvre (son débattement
  étant dessiné) ou dans la plus petite des deux salles, articulée du côté dessiné ;
  une fenêtre dans la salle située derrière elle. Les salles dont le contour n'est pas
  un contour de murs à angle droit sont signalées et laissées de côté. Le plan reste
  sous le niveau pour y comparer les salles et dessiner dessus ; *Retirer* l'enlève,
  les salles restent.

**Comment les salles sont trouvées** (`openecraft_core::wallscan`, pur traitement
d'image, sans modèle) : des murs dessinés pleins, ombrés ou hachurés (comme on dessine
les murs coupés), à angle droit par rapport aux bords de la feuille.

1. *Encre* : un pixel nettement plus sombre (10 niveaux) que le papier qui l'entoure
   (le niveau le plus clair dans l'épaisseur du mur le plus épais, mesuré sur la
   feuille réduite ; les scans pâlissent et jaunissent de façon inégale), après un
   filtre médian 3 × 3 qui supprime les taches.
2. *Murs* : l'encre soumise à une ouverture morphologique de la taille du mur le plus
   mince (90 mm) : le texte, les lignes de cote, les débattements de portes et les
   lignes des fenêtres disparaissent, les murs pleins restent. De ce qui reste, seules
   les grandes parties éloignées des bords de la feuille sont des murs.
3. *Tronçons droits* : des segments en travers d'un mur (une colonne d'un mur le long
   de x) aussi minces qu'un mur, qui gardent leur position sur au moins deux fois leur
   épaisseur ; les segments qui débordent d'un tronçon (un mur qui le rejoint, une
   tache de crayon sur son côté) le prolongent.
4. *Ouvertures* : depuis l'extrémité libre d'un tronçon (non là où un autre tronçon le
   rejoint), un rayon dans son prolongement, sur les lignes de son milieu, jusqu'au
   mur suivant : aussi long qu'une porte ou une fenêtre (0,5 … 5 m) sur la plupart des
   lignes. S'il aboutit à un mur transversal (une porte à côté d'un coin), il mesure
   au plus 1,5 m ; il n'est plus large que jusqu'au tronçon suivant du même mur (une
   fenêtre entre deux tronçons). Une ouverture dont les deux côtés sont de toute façon
   reliés (une tache dans une salle) n'en est pas une.
5. *Pièces* : les surfaces libres délimitées par les murs avec les ouvertures fermées
   (celles qui atteignent le bord de la feuille sont à l'extérieur), d'au moins 1 m²
   (*Plus petite pièce*, paramètre de commande `min_room`, conservé avec le plan : un WC ou un placard est plus petit). Leur contour : découpé le long
   des lignes où la bordure court sur au moins 150 mm, les cellules de ces découpes
   situées en majeure partie dans la salle composent le plan (murs à angle droit,
   aucun décrochement plus court que 75 mm).
6. *Portes et fenêtres* : une ouverture entre deux salles est une porte ; une
   ouverture vers l'extérieur est une fenêtre lorsque des lignes la traversent le long
   du mur (vitrage, cadre, appui), sinon une porte. Un quart de cercle d'encre partant
   d'une extrémité d'une porte vers une salle est son débattement.

Sur les plans scannés d'une maison de 1972 (1:50, 150 dpi, crayon), il trouve les
salles du rez-de-chaussée avec leurs portes et fenêtres en une demi-seconde ; les murs
dessinés par deux traits sans remplissage, les murs obliques ou courbes et les feuilles
scannées de travers ne sont pas encore trouvés. Les salles trouvées sont un point de
départ à vérifier et à corriger : des salles reliées par une ouverture sans porte
dessinée forment une seule salle, et les escaliers ou cheminées sont des murs.

## Installation : prises, interrupteurs, luminaires et leurs circuits

Le plan d'installation d'un niveau se dessine dans le volet *Bâtiments* (onglet
*Installation électrique*, choisir le niveau du plan de masse) sur son plan ; plugin
`installation`, `openecraft_core::installation`. Tout ce qui le compose se trouve dans
le schéma : les appareils, leurs liaisons et leurs câbles ; les circuits sont lus à
partir de là, et les longueurs de leurs câbles sont celles du routage 3D.

- **Insertion des appareils** (*Insérer* avec un appareil de protection et un article
  choisis ; commande `place_installation`) : un clic dans une salle du plan de masse y
  place une prise de courant, un interrupteur, un luminaire ou un élément chauffant
  pour l'appareil de protection (un disjoncteur, un disjoncteur différentiel ou un
  fusible du réseau jusqu'à 32 A dans le schéma ; la liste marque ceux qui sont en
  réserve, commande `list_breakers`) : un plafonnier (`GEN.LAMP-CEILING-LED`,
  `GEN.LAMP-DOWNLIGHT-LED`, articles avec *Ceiling mounting: yes*) au plafond à
  l'endroit cliqué, tout le reste sur le mur le plus proche du clic (à moins de 0,8 m)
  à sa hauteur de pose (prises 300 mm, interrupteurs 1050 mm, appliques 2000 mm). Il
  devient un appareil du schéma dans sa salle (`+ROOM1-XD1` prises de courant, `-SF1`
  interrupteurs, `-EA1` luminaires, `-EB1` éléments chauffants) avec l'article,
  dessiné sur la **page d'installation** de l'appareil de protection : une page de
  schéma après la page de l'appareil de protection, créée avec son premier appareil,
  dont le point de connexion de départ reçoit le point d'interruption `L-F5` vers elle
  (pour un appareil tripolaire, `L1-F5` … `L3-F5` à ses trois points de connexion de
  départ). La page dessine les conducteurs de phase à partir de ces points
  d'interruption et les conducteurs de neutre et de protection à partir des potentiels
  `N-F5` et `PE-F5` sous forme de lignes le long de son bord supérieur, chaque
  appareil dans une colonne en dessous.
  Chaque appareil reçoit un câble `-W<n>` depuis l'appareil qui le précède (le premier
  depuis l'appareil de protection, un luminaire depuis le premier interrupteur de sa
  salle ou le dernier luminaire derrière lui), ou depuis l'appareil ou la boîte de
  dérivation choisi (*Câble depuis* ; paramètre `from`) : un circuit s'y ramifie. Ses
  fils sont les conducteurs (BN, BU, GNYE ; en triphasé BN, BK, GY, BU, GNYE) d'un
  `NYM-J 3x1.5` (`5x`), ou plus gros lorsque l'appareil de protection ou un appareil
  du circuit l'exige (courant admissible dans les conditions d'installation). Le câble
  conserve sa source et sa cible (`cable.source`, `cable.target`) : les liaisons du
  circuit, les tronçons de la liste et les extrémités des parcours 3D les suivent, les
  colonnes de la page suivent l'arborescence des câbles. Dans un réseau dont les fils
  appartiennent à plusieurs câbles, chaque liaison prend le câble des fils à ses
  propres points de connexion.
- **Circuits triphasés** : un appareil de protection tripolaire alimente des prises
  CEE (`GEN.SOCKET-CEE-16-5P`, `-32-5P`), des boîtes de raccordement pour cuisinière
  (`GEN.CONN-BOX-COOKER-UP`) et des éléments chauffants triphasés
  (`GEN.HEATER-SAUNA-9000`) ; un appareil avec L2 ou L3 est refusé sur un circuit
  monophasé.
- **Boîtes de dérivation et boîtes de raccordement d'appareils** (`GEN.JBOX-UP`,
  `GEN.JBOX-5-UP`, `GEN.CONN-BOX-UP` ; onglet *Boîtes*) : une boîte de dérivation est
  un appareil du circuit d'où partent les câbles d'autres appareils ; une boîte de
  raccordement d'appareil alimente un équipement fixe. Une boîte de dérivation n'est
  pas une charge dans le dimensionnement des câbles : un câble qui s'y termine porte
  la plus grande charge des câbles qui en partent (d'après leur source et leur cible,
  que `place_installation` enregistre ; un câble dessiné à la main n'en transmet
  aucune), calculée en monophasé pour une charge monophasée derrière une alimentation
  à cinq conducteurs.
- **Circuits va-et-vient** : un va-et-vient (`GEN.SW-2WAY-UP`) placé `from` un autre
  est dessiné debout dans la colonne suivante, les deux navettes de leur câble allant
  de l'un à l'autre ; pour davantage de points de commande, des permutateurs
  (`GEN.SW-INTER-UP`) s'intercalent entre eux, chacun `from` l'interrupteur précédent,
  dessiné sur sa page (refusé lorsque cette page est pleine). Un luminaire sans `from`
  est raccordé au dernier interrupteur, qui reprend aussi les luminaires placés sur
  les interrupteurs précédents ; les autres appareils alimentés par eux restent. Un
  va-et-vient placé après une paire fermée (deux va-et-vient) commence un circuit
  propre, même avec `from` l'un de la paire. Les câbles entre les
  interrupteurs ont quatre conducteurs : les deux navettes, et le neutre et le
  conducteur de protection prolongés jusqu'aux luminaires. Un va-et-vient fonctionnant
  seul a sa navette libre dans *Points de connexion non utilisés*
  (`function.unused_pins`) : un point de connexion qui y est nommé n'est pas signalé
  comme ouvert. Les navettes d'un permutateur sans dernier interrupteur restent
  ouvertes. Un interrupteur de volets roulants (`GEN.SW-BLIND-UP`) a deux sorties
  réelles et n'est pas un va-et-vient.
- **Sans circuit** : les prises réseau et d'antenne (`GEN.DATA-RJ45-2X-UP`,
  `GEN.TV-SAT-UP`) et les détecteurs de fumée (`GEN.SMOKE-ALARM`, au plafond) sont
  seulement placés dans les salles (`place_installation` sans `breaker` ; avec `tag`
  comme cet appareil), affichés dans le plan de masse et listés avec les éléments des
  salles.
- **À l'extérieur du bâtiment** : un point hors de la salle place l'article sur la
  face extérieure de son mur le plus proche à sa hauteur de pose (une prise
  extérieure, un luminaire de façade) ; les appareils
  du jardin vont dans
  une zone extérieure, une salle placée hors du bâtiment (`place_on_level` sans
  bâtiment).
- **Ce que `place_installation` accepte en outre** : le repère d'appareil (`tag`), la
  hauteur de pose (`height`, mm), le repère, le type, l'article, le nombre de
  conducteurs, la section et une longueur connue du câble (`cable`, `cable_type`,
  `cable_part`, `cores`, `cross_section`, `length`) ; une longueur connue est
  conservée (*Longueur connue*, `cable.fixed_length`) et prise à la place du parcours
  3D. `place_cabinet_device` place les appareils de protection dans le tableau de
  distribution, dont les circuits ont besoin pour leurs longueurs.
- **Dans la vue 3D et les vues de murs** (*Insertion › Prises, interrupteurs,
  chauffage*) : le menu choisit l'appareil de protection en haut (ou *Aucun : pas dans
  le schéma*) ; l'article choisi est placé par un clic sur un mur ou le plafond de la
  salle dans la vue 3D (sur un mur à sa hauteur de pose ; Échap arrête), ou sur le mur
  dans une vue de mur, et va dans le schéma comme avec *Insérer*. La liste du menu est
  aussi haute que ses articles, au moins autant que l'article affiché à côté, au plus
  un peu plus de la moitié de la fenêtre.
- **Le plan de masse** dessine les appareils avec les symboles des plans
  d'installation (IEC 60617-11) dans la couleur de leur circuit, ainsi que les
  liaisons des circuits ; en 3D, ce sont les modèles des articles (des modèles générés
  pour les articles génériques et les articles sans modèle propre : prises et
  interrupteurs dans leurs cadres, plafonniers ronds avec leur diffuseur bombé, spots
  encastrés avec collerette et diffuseur, luminaires rectangulaires muraux, à panneau
  et réglettes, blocs de secours avec leur pictogramme, convecteurs avec grille et
  thermostat, sèche-serviettes avec leurs barreaux, panneaux chauffants infrarouges).
  Le menu 3D *Insertion › Prises, interrupteurs, chauffage* a aussi un onglet
  *Luminaires*.
- **Les pages de plan d'installation** (*Nouvelle page de plan d'installation* dans
  l'onglet *Installation électrique* du volet *Bâtiments*, un type de page dans les
  *Propriétés de la page* ; commande `add_page kind=installation_plan building=…
  level=…` ; dans la vue des pages *Départ › Nouvelle page › Nouvelle page de plan
  d'installation* avec les niveaux des bâtiments qui ont des salles, et *Tous les
  niveaux de …* pour une page par niveau qui n'en a pas encore, commande
  `add_installation_plan_pages`) impriment l'installation d'un niveau : les murs de ses salles avec des
  ouvertures pour les portes et les fenêtres, les vantaux et le débattement des portes,
  les noms des salles, les armoires et tableaux placés dans les salles (leur emprise
  comme symbole de tableau de distribution, avec leur nom), les appareils avec leurs
  symboles tournés vers leur mur et leurs
  repères, les liaisons des circuits et une légende des circuits dans leurs couleurs ;
  un symbole et une ligne de la légende renvoient à la page d'installation du circuit
  dans l'export PDF. La page porte les bandes de colonnes et de lignes du cadre. Son
  échelle (1 : 50, 1 : 100 …) est conservée, ou *Ajuster à la page* choisit la plus
  grande qui tient (notée *ajustée* dans la légende) ; les *Pièces* cochées
  (`set_page rooms=+SDB,+CUI`) centrent ou ajustent la page sur elles, et ce qui ne tient
  pas dans la zone de dessin est coupé à son bord. Repères, couleurs des circuits, liaisons et noms des
  salles se désactivent dans les propriétés de la page (`set_page` avec `tags`,
  `circuit_colors`, `connections`, `room_names`), et les repères se réduisent à certains
  de leurs aspects (*Repères affichés* : repère complet, emplacement et appareil,
  fonction et appareil, appareil seul ou personnalisé ; `tag_parts` : le seul aspect
  produit affiche `-X1.6` de `=SD1+F1-X1.6`).
  La légende peut être masquée ou placée à droite, à gauche, en haut ou en bas
  (`legend`, `legend_at`) ; une pièce affiche son repère d'emplacement et la
  description de ce repère tirée de la gestion des structures, p. ex. *Cuisine*
  (*Description* dans les propriétés de la pièce, `define_structure`), chacun pouvant
  être masqué (`room_names`, `room_descriptions`), et les tailles de police des
  repères, des pièces et de la légende (en pt, `tag_size`, `room_size`,
  `legend_size`) ainsi que les tailles des symboles d'appareils et d'armoires (en %,
  `symbol_scale`, `cabinet_scale`) se règlent par page.
  Avec l'outil de sélection, la page sert aussi à modifier les salles : un appareil se
  fait glisser le long des murs de sa salle (sur le plus proche) ou sur son plafond,
  une porte ou une fenêtre le long de son mur et un mur d'une salle perpendiculairement
  à lui-même, par pas de 10 mm. Ce qui se trouve sous le pointeur est marqué, ce qui a
  été cliqué reste marqué, une porte sur tout ce qui en est dessiné.
  Une porte se saisit par son ouverture, son vantail ou
  la ligne de son débattement, même là où un appareil se trouve dans le débattement.
  Les salles qui partagent un mur y ont chacune leur propre mur : les murs d'une même
  ligne qui se touchent forment un mur du bâtiment et se déplacent ensemble.
  La modification est faite dans l'espace de montage, si
  bien que le plan et la vue 3D suivent, et elle s'annule comme toute autre ; une page
  validée ou verrouillée n'est pas modifiée.

![Page de plan d'installation d'un appartement : salles avec portes et fenêtres, appareils avec leurs symboles de plan tournés vers leur mur, repères réduits à l'aspect produit](../../images/installation-plan.png)

- **Les éléments chauffants** s'insèrent de la même façon : convecteurs
  (`GEN.HEATER-PANEL-1000`, `GEN.HEATER-PANEL-2000`, 400 mm) et sèche-serviettes
  (`GEN.HEATER-TOWEL-500`, 900 mm) sur le mur, panneaux chauffants infrarouges
  (`GEN.HEATER-IR-600`) au plafond ; articles des sous-groupes *Room heater*, *Towel
  radiator*, *Infrared heating panel* ou ayant une fonction d'élément chauffant pour
  murs ou plafonds (les chauffages d'armoire n'en sont pas) (*Insertion › Prises,
  interrupteurs, chauffage*, onglet *Chauffage*).
- **Circuits du schéma** (lecture seule ; commande `list_circuits`, rapport *Circuits
  d'installation*) : chaque appareil de protection du réseau jusqu'à 32 A avec les
  prises de courant, interrupteurs, luminaires et éléments chauffants situés derrière
  lui : sur les réseaux derrière l'appareil de protection, à travers les
  interrupteurs, contacts, bornes et contacts principaux des contacteurs, mais pas à
  travers d'autres appareils de protection ou des charges. Un appareil compte d'après
  son article (un article pour murs ou plafonds) ou, sans articles, d'après son
  symbole (prises de courant, éléments chauffants, lampes, luminaires, symboles
  d'installation ; contacts d'un appareil dont la lettre repère commence par `S`) ;
  les appareils placés dans une armoire sont laissés de côté. La liste montre pour
  chacun les appareils placés, ses câbles, la longueur et les chutes de tension ; un
  clic sur un circuit choisit son appareil de protection.
- **Placement des appareils du schéma** (*Tout placer* ou un clic sur un appareil du
  circuit choisi ; commande `place_circuit_device`) : les appareils dessinés à la main
  dans le schéma sont placés par un clic dans une salle comme un article (avec leur
  propre article, l'article choisi s'il est de leur type, ou l'article générique de
  leur type, qui devient leur article) ; un clic sur une prise de courant, un
  interrupteur, un luminaire ou un élément chauffant placé auparavant sans repère
  d'appareil fait de celui-ci l'appareil. Un appareil placé de nouveau se déplace ;
  l'appareil suivant non encore placé suit.
- **Longueur de câble** : chaque liaison des conducteurs de phase d'un circuit entre
  deux appareils, un câble (une fois) ou un fil isolé, a la longueur de son parcours
  3D (routage dans les salles, à travers les murs et entre les niveaux,
  `crate::routing3d`). Tant qu'elle n'est pas routée, elle est estimée (affichée avec
  `~`) : du haut du tableau à l'appareil dans la zone d'installation horizontale à
  300 mm sous le plafond (DIN 18015-3), le long de x et de z de l'installation, en
  montant et en descendant dans les zones verticales des appareils, en montant ou en
  descendant entre les niveaux, 0,3 m pour chaque boîte. *Écrire les longueurs de
  câble* (`write_circuit_cables`) écrit les longueurs (arrondies au demi-mètre
  supérieur) dans la liste des câbles.
- **Chute de tension depuis l'alimentation** (*Depuis l'alimentation* ;
  `total_drop_percent` de `list_circuits`) : par liaison
  ΔU = k · I · L · (ρ / A · cos φ + X' · sin φ) (k = 2 en monophasé, √3 en triphasé,
  ρ du cuivre à sa température de service des paramètres électriques,
  X' = 0,08 mΩ/m, cos φ 0,95), additionnée le long des liaisons de l'appareil de
  protection jusqu'à l'appareil le plus éloigné. Les câbles du circuit portent le
  courant d'emploi de son appareil de protection (bilan de puissance) ou son courant
  assigné ; les câbles d'alimentation allant de l'alimentation au tableau de
  distribution (ceux que suit le calcul de court-circuit, avec leurs longueurs dans la
  liste des câbles) le courant d'emploi de l'appareil de protection amont ou son
  courant assigné. La somme est vérifiée par rapport à la limite des jeux de règles
  (*Chute de tension*) ; l'infobulle indique la part de l'alimentation.
- **Contrôle** *Circuits d'installation* : circuits dont l'appareil de protection ne
  se trouve dans aucun tableau de distribution de l'implantation, câbles plus fins que
  ne l'exige leur appareil de protection (courant admissible dans les conditions
  d'installation), chutes de tension supérieures à la limite, appareils d'un circuit
  placés dans aucune salle (information) ; prises de courant, interrupteurs,
  luminaires et éléments chauffants des salles qui ne sont pas dans le schéma
  (information).

## Coffrets de branchement

Le système d'armoire *Coffret de branchement* (`house_connection`, commande
`add_enclosure` avec `system` `house_connection`) est le coffret du distributeur à
l'entrée de bâtiment : polyester renforcé de fibres de verre (RAL 7035, IP54) avec un
couvercle articulé et plombable et une plaque de montage, en deux tailles standard
(`GEN.HAK-255X415X144` pour NH00, `GEN.HAK-410X720X185` pour NH2). Son couvercle
s'ouvre dans la vue 3D comme la porte de n'importe quelle armoire. À l'intérieur vont
le socle de fusibles NH (`GEN.NH2-BASE-3P-400A`, alimenté par le bas : le câble
d'alimentation monte tout droit jusqu'à son côté amont à travers un presse-étoupe dans
le fond, le câble principal sort tout droit par le haut) et le bloc de bornes PEN
(`GEN.TB-PEN-240-V`). L'exemple `building_services` en accroche un au mur au-dessus de
l'entrée de câbles, avec la barre principale de terre (`GEN.MET-BAR-10`) et la patte
de la prise de terre à fond de fouille (`GEN.FE-LUG-V4A-10`, symbole *Prise de terre*)
à côté.

## Armoires de distribution à modules fonctionnels

L'article d'armoire d'un fabricant livré avec son socle l'indique dans ses données
(`Plinth: 200`) : une nouvelle armoire de cet article repose sur le socle, qui est
dessiné et exporté mais n'est pas un article à part dans la nomenclature (l'armoire
Hager univers `HAG.FR25S2`, 1850 mm + 200 mm de socle, cinq champs, classe de
protection II).
Sa plaque de montage est placée par `Mounting origin: 25/12.5/20` (le coin supérieur
gauche de l'avant de la plaque depuis la gauche, le haut et l'arrière de l'armoire,
mm ; la plaque garde la même distance à droite et en bas), comme le donnent les
paquets d'armoires du configurateur Rittal ([articles](parts.md)). Une plaque qui n'est pas centrée
donne aussi sa taille (`Mounting size: 500 x 575` ; `mounting_size` de
`add_enclosure` / `set_enclosure`). L'article d'armoire d'un fabricant
qui nomme son système (`Enclosure system: compact`) reçoit les parois et les données
de ce système mais reste l'article de l'armoire ; seules les armoires du catalogue
intégré suivent leur taille avec le corps du système.
Les systèmes de distribution construisent l'armoire à partir de modules fonctionnels :
un module sur lequel repose l'appareil est un accessoire monté *sous l'article*
(`HAG.UE31E1B` sous l'interrupteur-sectionneur à fusibles NH1 `HAG.LT153`,
`HAG.UE31SS400` sous les transformateurs de courant), de sorte que l'appareil prend
l'encombrement et la profondeur du module et que l'article se trouve devant lui.
L'exemple `pv_transformer_metering` construit une telle armoire champ par champ
d'après une armoire réelle : zone du point de raccordement et parafoudre, comptage de
la consommation avec sectionnement NH1 sur le jeu de barres, module de transformateurs
au-dessus, circuits de tension et interrupteur-sectionneur (la puissance circule vers
le haut à travers le champ : les conducteurs vont d'un appareil tout droit dans le
suivant), la protection de découplage (NA), le comptage de la production sous
l'interrupteur de couplage et les jeux de barres des départs ; des anneaux de levage
dans le toit, les câbles des consommateurs à travers le fond, l'alimentation par le
bas ; les deux armoires de comptage du gestionnaire du réseau de distribution avec
leurs blocs de bornes d'essai à côté. Les brides d'entrée de câbles
(sous-groupe d'articles `Cable entry`, une membrane recevant plusieurs gros câbles,
comme l'univers FZ402) sont des accès pour le routage 3D comme les presse-étoupes.
L'exemple `industrial_main_distribution` juxtapose deux armoires univers, ouvertes
l'une vers l'autre, pour former la distribution principale d'un site industriel : les
câbles d'alimentation en aluminium sur des bornes pour jeu de barres et à travers une
bride d'entrée dans le fond, les transformateurs du comptage dans le jeu de barres
d'alimentation, un jeu de barres de 185 mm traversant les deux armoires avec des
réglettes verticales d'interrupteurs-sectionneurs à fusibles NH, les transformateurs
de courant encliquetés derrière ceux qui sont mesurés, les interrupteurs de couplage
de la protection de découplage (NA) alimentés depuis des bornes pour jeu de barres.
Aucune des deux n'a de goulottes : chaque conducteur y est posé par le routage 3D, de
sorte que les forts courants passent par les barres et que seul ce qui peut être
courbé avec son rayon est un fil.

## Armoires de comptage : l'assistant et les règles des gestionnaires de réseau

*Fichier › Nouveau › Assistant d'armoire de comptage…* (aussi sur la page d'accueil)
planifie une armoire de comptage et sa distribution à partir de quelques réponses et
crée le projet. Il demande, étape par étape :

- **Emplacement :** le pays, l'adresse du site et le gestionnaire de réseau. Le code
  postal ou la ville suggère le gestionnaire, sinon celui qui dessert la plupart des
  localités de la zone postale ; les règles applicables y sont affichées avec leurs
  documents. Un gestionnaire absent de la liste est saisi par son nom : le projet reçoit
  un profil propre pour lui avec les règles nationales.
- **Bâtiment :** maison individuelle ou bifamiliale, immeuble collectif ou bâtiment
  commercial, le nombre de logements, un compteur des services généraux, une pompe à
  chaleur, des points de charge et une installation PV, chacun sur le compteur du
  logement ou sur un compteur propre.
- **Fabricants :** un par rôle : le système d'armoire avec ses panneaux (générique,
  Hager univers Z, Striebel & John), les disjoncteurs de branchement sélectifs, les
  disjoncteurs et interrupteurs différentiels, le parafoudre. Un rôle qu'un fabricant ne
  peut pas remplir prend un article générique et le résumé l'indique.
- **Armoire :** rangées, fixation du compteur, le calibre des disjoncteurs de
  branchement sélectifs, un champ multimédia ; la face avant des armoires est dessinée
  telle qu'elle est planifiée.
- **Circuits et résumé :** les circuits monophasés d'un logement, les modules à garder
  libres, les compteurs avec leurs articles et les remarques.

L'assistant détermine d'abord ce dont l'installation a besoin sans fabricant : les
emplacements de compteur et la fixation des compteurs, un disjoncteur de branchement
sélectif avant chaque compteur, un interrupteur principal après lui là où les règles
l'exigent, un comptage sur transformateurs au-delà de la limite du comptage direct, les
circuits derrière des interrupteurs différentiels et les modules qu'ils occupent. Puis il
cherche les articles dans les catalogues des fabricants choisis. Les disjoncteurs des circuits
(pas encore le disjoncteur de branchement sélectif) sont
choisis selon le courant de court-circuit de l'alimentation : un du fabricant qui le
coupe, sinon le meilleur du fabricant, que la vérification signale. Le projet reçoit une
page de garde, le schéma unifilaire, l'alimentation principale avec les compteurs, une
page par interrupteur différentiel, les armoires avec leurs panneaux de comptage, de
distribution et multimédia (les disjoncteurs de branchement sélectifs sur le jeu de
barres de l'espace de raccordement avant le compteur, les interrupteurs principaux sur
le rail de l'espace de raccordement après lui, les appareils de la distribution sur les
rails), la nomenclature et la liste des appareils.

Les règles viennent de profils : un profil national (Allemagne : VDE-AR-N 4100 et la TAB
2026) et un par gestionnaire de réseau par-dessus, avec leurs documents, le jour de leur
dernière comparaison avec ceux-ci et l'indication s'ils ont été lus dans les documents
mêmes. Le pays, le gestionnaire de réseau et le site d'un projet se trouvent dans
*Propriétés du projet* (*Raccordement au réseau*). La vérification *Règles du
gestionnaire de réseau* compare les armoires de comptage avec eux : fixations des
compteurs, zone du point de raccordement (APZ), espace pour appareils supplémentaires
(RfZ), câblage des compteurs, disjoncteurs de branchement sélectifs, interrupteurs
principaux, parafoudre, comptage sur transformateurs, schéma de liaison à la terre et
modules libres. Ses messages nomment le profil ; un profil non comparé à ses documents
le signale. Les profils fournis sont un point de départ, pas un remplacement des
documents du gestionnaire de réseau. L'assistant le dit à sa première et à sa dernière
étape : vous êtes responsable de l'exactitude des règles, des gestionnaires proposés
pour un code postal et des données d'articles ; vérifiez-les dans les documents actuels
du gestionnaire de réseau et des fabricants.

Une entreprise ajoute ses propres profils sous forme de fichiers JSON
(`import_grid_profiles` ; un profil ou une liste, à la place d'un profil fourni de même
identifiant) et les partage sur le serveur d'articles comme bibliothèque
`grid_operators`. Un profil porte aussi des règles au-delà de ses champs fixes sous
forme de contrôles de jeu de règles (`checks`, écrits comme dans un jeu de règles client,
par exemple de portée `Enclosure`) ; le contrôle *Règles du gestionnaire de réseau*
exécute ceux du profil national, puis ceux du gestionnaire. Commandes : `grid_settings` (avec `operator_name` pour un gestionnaire
sans profil), `grid_operators` (aussi par code postal ou ville), `grid_requirements`,
`import_grid_profiles`, `export_grid_profiles`, `module_fill`, `parts_company_forms
--library grid_operators`, `plan_meter_cabinet`, `generate_meter_cabinet` ; la ligne de
commande démarre un projet avec `new_project --wizard`.

## Plans de montage

En plus de sa plaque de montage, de sa porte et de ses parois, une armoire reçoit des
**plans de montage** : des tôles à l'intérieur qui portent des appareils, des rails de
montage, des goulottes, des jeux de barres et des découpes sur leurs deux côtés (*Espace de
montage › Affichage › Plans de montage*, la section *Plans de montage* dans les
propriétés de l'enveloppe, les commandes `add_mounting_plane`, `set_mounting_plane`,
`remove_mounting_plane` et `list_mounting_planes`).

- Une **plaque sur entretoises** se trouve devant la face à laquelle elle est parallèle
  (la plaque de montage, un côté, la paroi arrière, le toit ou le fond), à la distance de
  ses entretoises. Elles se trouvent près de ses coins et le long de ses bords, à 500 mm
  au plus l'une de l'autre, et figurent dans la nomenclature : l'entretoise M6 du
  catalogue de la longueur de la distance (`GEN.STANDOFF-M6X50`, de 10 à 200 mm) tant
  qu'aucun autre article n'est défini. Leurs perçages M6 figurent dans le plan de perçage
  de la face située dessous et dans celui de la plaque.
- Une **séparation** est fixée aux parois qui l'entourent et divise l'armoire : une tôle
  parallèle à un côté entre deux compartiments, ou une tablette parallèle au fond.
- Une **barrière** en matériau isolant sépare comme une séparation, devant des jeux de
  barres ou entre des bornes ; la vue 3D la dessine couleur ambre.
- Un **cadre pivotant** est parallèle à la face avant et monté sur charnières à son bord
  gauche ou droit. Le contrôle signale un cadre qui ne peut pas pivoter parce que son
  bord libre, ou un appareil sur sa face arrière, heurterait le côté de l'armoire.
  *Espace de montage › Afficher › Cadres pivotants sortis* fait pivoter les cadres hors
  de l'armoire ouverte dans la vue 3D, avec ce qui y est monté et leurs fils jusqu'à la
  charnière.
- Les outils *Espace de montage › Dessiner › Plaque sur entretoises*, *Séparation*,
  *Barrière* et *Cadre pivotant* placent un plan à la souris : dans la vue 3D, un clic sur la plaque
  de montage, une paroi, le toit ou le fond de l'armoire place le plan devant cette face
  (son contour suit le pointeur) ; dans une vue de face, un clic le place parallèlement
  à la face affichée. Un clic sur la tôle d'un plan dans la vue 3D le sélectionne et
  affiche ses poignées : le carré en son milieu le déplace le long de la face à laquelle
  il est parallèle, la poignée devant lui règle sa distance et les poignées sur ses
  bords sa taille, par pas de la grille d'accrochage ; *Suppr* supprime le plan avec ce
  qui est monté dessus.
- Chaque côté d'un plan est une face à part entière avec sa vue de face, vue sur la tôle
  comme la plaque de montage (*vu de face*, *vu de l'arrière*, *vu de la gauche*, …) ; en
  ligne de commande, les côtés du premier plan sont `plane1a` et `plane1b`. Tout ce que
  reçoit la plaque de montage y fonctionne : les appareils s'accrochent sur les rails,
  les outils dessinent des rails, des goulottes, des jeux de barres et des découpes. Les
  éléments gardent leur place sur la tôle quand le plan est déplacé ou redimensionné et
  partent avec lui quand il est retiré. La vue de la face à laquelle un plan est
  parallèle montre son contour en pointillés, avec son nom ; la vue d'un côté montre
  les fils et les câbles qui passent de ce côté.
- La tôle est dessinée dans la vue 3D et exportée avec l'armoire, ses découpes comme
  ouvertures. C'est une tôle du plan de perçage et des données CN (`plane1`) : les
  perçages et les découpes de ses deux côtés, ceux de sa face arrière en miroir.
- Le contrôle signale un plan qui dépasse de l'armoire, des plans qui se traversent, un
  élément d'une autre face qui pénètre dans une tôle, un appareil trop profond pour
  l'espace devant son côté ou trop près du bord de la tôle, et un plan dans l'espace de
  service d'un appareil de la plaque de montage.
- **Les fils et les câbles** vers un appareil situé sur un plan sont routés en 3D de
  point de connexion à point de connexion : autour du bord de la tôle ou par une découpe
  dans celle-ci, jamais à travers la tôle ou une entretoise, et dans les goulottes du
  plan, de la plaque de montage et des parois. Leurs longueurs sont celles de ces
  chemins. Un fil ou un câble entre un cadre pivotant et l'armoire passe à côté de la
  charnière du cadre et y reçoit une boucle de 150 mm ; s'il n'y a pas de place à côté de
  la charnière, le routage le signale. Un fil de la porte vers un plan longe la porte
  et passe par sa charnière comme tout fil de porte, puis traverse l'espace de la plaque
  de montage jusqu'au plan. Les fils entre deux appareils de la plaque de montage sont
  posés comme avant.

Les plans sont parallèles à une face de l'armoire ; les salles et les ensembles de
montage ouverts n'en ont pas. Un projet avec des plans de montage est écrit dans le
format de fichier le plus récent, que les versions antérieures ne peuvent pas lire.
L'exemple *Armoire avec une plaque sur entretoises* montre un relais sur une
plaque devant la plaque de montage, avec les fils entre les deux niveaux.

## Séparation interne (IEC 61439-2)

Les séparations et les barrières d'une armoire divisent son intérieur en
**compartiments** : les espaces entre leurs tôles et les parois. Une tôle qui n'atteint
ni une paroi ni une autre tôle, ou une découpe dans celle-ci, laisse un passage qui relie
les espaces des deux côtés. Les vues de face dessinent les séparations et les barrières
vues par la tranche comme des bandes pleines. Un jeu de barres, un appareil ou une borne
est dans le compartiment du milieu de son volume ; un appareil sur un jeu de barres peut
traverser une séparation ou une barrière, son propre boîtier ferme l'ouverture.

La section *Plans de montage* dans les propriétés d'une armoire définit sa **forme de
séparation interne** (IEC 61439-2, 8.101) et affiche le nombre de ses compartiments ; en
ligne de commande, `set_enclosure` la prend comme `separation` (`1`, `2a`, `2b`, `3a`,
`3b`, `4a`, `4b`, vide : non déclarée) et `list_compartments` liste les compartiments
avec leur contenu. Chaque armoire d'une juxtaposition est une colonne avec sa propre
forme.

| Forme | Séparés |
| --- | --- |
| 1 | rien |
| 2a | jeux de barres des unités fonctionnelles |
| 2b | jeux de barres des unités fonctionnelles et des bornes |
| 3a | jeux de barres des unités fonctionnelles, les unités entre elles, les bornes des unités |
| 3b | comme 3a, et les bornes des jeux de barres |
| 4a | comme 3b, les bornes de chaque unité dans son compartiment et séparées de celles des autres unités |
| 4b | comme 3b, les bornes de chaque unité dans un compartiment propre |

Une **unité fonctionnelle** est déduite du schéma : les disjoncteurs, fusibles,
interrupteurs-sectionneurs, interrupteurs différentiels et contacts principaux reliés par
les conducteurs de leur circuit principal (pas par les barres), pour autant que l'un
d'eux soit monté sur un jeu de barres ou relié à ses conducteurs. Une borne appartient à
l'unité dont elle porte les conducteurs ; les bornes sont les appareils dont toutes les
fonctions sont des bornes. La vérification *Séparation interne* signale chaque jeu de
barres, appareil ou borne dans un compartiment que la forme n'admet pas, à l'élément sur
la page d'implantation de l'armoire.

L'exemple `industrial_main_distribution` déclare la forme 2b pour son armoire `+HV2` :
des barrières entourent le jeu de barres de distribution, les réglettes NH traversent
celle de devant, les compteurs et les bornes au-dessus et les interrupteurs
différentiels en dessous restent à l'extérieur.

## Baies 19 pouces

Le système d'armoire *Baie 19 pouces* (`rack19`, *Espace de montage › Nouvelle
enveloppe*, commande `add_rack` ou `add_enclosure` avec `system` `rack19`) est un
châssis avec une porte perforée et deux paires de montants 19 pouces (IEC 60297) à la
place d'une plaque de montage ; ses tailles standard vont d'une baie murale de 12 U à
47 U, et les montants sont un article de la nomenclature (`GEN.RK-RAIL-42U`). Ses
unités de hauteur (1 U = 44,45 mm) sont numérotées à partir du bas à côté des montants
dans la vue de face et sur la page d'implantation.

- **Les pièces 19 pouces** sont aussi larges qu'un panneau 19 pouces (482,6 mm) et
  hautes d'un nombre entier d'unités (donnée technique `Rack units: 2`) : le catalogue
  comporte un commutateur réseau, un panneau de brassage, une PDU, un serveur, un
  onduleur, des panneaux obturateurs, une étagère et un panneau passe-câbles.
  *Insertion › Pièce 19 pouces* en monte une dans les unités libres les plus hautes de
  la baie affichée (commande `mount_in_rack` avec `unit`, comptée à partir du bas) ;
  placés ou glissés, les appareils et les pièces s'accrochent sur des unités entières,
  centrés, leur face avant sur les montants avant, et sont tenus par les montants (pas
  de trous dans une plaque).
- Les unités occupées deux fois sont des collisions ; le contrôle signale les pièces
  19 pouces hors des unités et, à titre d'avis, les autres articles sur le plan de
  montage (ils ont besoin d'une étagère ou d'une plaque de montage). Le rapport *Plan
  d'occupation de baie 19 pouces* (et `list_racks`) liste les pièces de chaque baie à
  partir du haut avec leurs unités et leurs profondeurs, ainsi que les unités libres.
- **Par l'arrière :** quand la paroi arrière de la baie est affichée (*Espace de
  montage › Affichage › Parois › Paroi arrière*), *Insertion › Pièce 19 pouces*
  monte la pièce sur les montants arrière (commande `mount_in_rack` avec `side`
  `rear`) : sa face avant sur l'arrière des montants arrière, son corps vers l'avant. La
  vue de la paroi arrière montre les montants arrière avec les unités. Les unités des
  deux côtés sont occupées séparément ; les pièces des deux côtés qui se rencontrent
  dans la profondeur de la baie sont des collisions, et le plan d'occupation liste
  l'arrière après l'avant. Les rails de montage et les goulottes pour l'arrière se
  placent sur la paroi arrière, sur les parois latérales ou sur un plan de montage.
- Les baies se juxtaposent en rangées et se placent dans des salles comme les autres
  armoires.

## Routage 3D

Les câbles, les tubes et (en option) les fils sont routés à travers les armoires
juxtaposées : dans les goulottes, le long de chemins de routage dessinés au-dessus de
la plaque de montage, ou librement autour des appareils ; ségrégation des classes
puissance, commande, signal et fluide, réservations de routage, rayons de courbure,
torons de câbles avec leurs dérivations, reprises de blindage (rail de colliers de
blindage, queue de cochon) et leurs contrôles ; les parcours peuvent être figés pour
la production et restent tels quels jusqu'à ce qu'ils deviennent invalides.
Un chemin de routage ou une réservation sélectionné dans sa liste montre des poignées dans la
vue de face de la plaque de montage : les coins d'un chemin, les coins et milieux des bords
d'une réservation.

Un chemin de routage relie les goulottes de la plaque de montage dans lesquelles il se
trouve ou dont il s'approche à moins de 5 mm (en hauteur aussi), et les autres chemins qu'il
rencontre. Goulottes et chemins forment alors un seul réseau : les fils et les tuyaux qui
passent dans les goulottes empruntent un chemin d'une goulotte à l'autre, là où son type et
ses classes les admettent, et les longueurs de fils et le remplissage des goulottes suivent
chaque modification. Ils quittent toujours leurs appareils vers une goulotte, pas vers un
chemin. Un chemin peut être *bloqué* : rien n'y est routé, pas même les câbles en 3D. Une
*longueur imposée* compte pour les fils et les tuyaux au lieu de la longueur dessinée ; les
câbles routés en 3D gardent la longueur dessinée. La commande `edit_routing_path` modifie un
chemin.

**Règles de routage pour un fil.** Une règle guide un fil par des goulottes et chemins de
routage choisis de la plaque de montage, ou les lui fait éviter. Les règles forment une
liste ordonnée dans le projet (feuille de route 2.27) :

```
1  wire -K1:2 -> -X1:1    through duct B
2  wire -K1:4 -> -X1:2    avoid duct A, through path "P1"
```

Le fil emprunte les goulottes et chemins de sa règle dans leur ordre, et le routage pose ce
qui est entre eux ; il y compte dans le remplissage des goulottes. L'ordre de la liste est la
priorité : les règles qui ne se contredisent pas s'appliquent toutes, et là où deux se
contredisent, la plus haute l'emporte. Les chemins bloqués et les classes qu'un chemin refuse
valent pour tout fil, quoi que dise une règle. Une règle nomme les goulottes et chemins par
leur ID et suit un appareil renommé. Une étape dont la goulotte est supprimée, ou par
laquelle ne passe aucun trajet du fil, est ignorée : les autres étapes restent valables et le
contrôle *Règles de routage* nomme l'étape et la raison. Un fil guidé par une règle reste dans
les goulottes quand les fils sont routés en 3D, et ses points de passage ne sont pas
utilisés. Les conducteurs d'un câble, les fils sur la porte seule et les fils d'une armoire
sans goulottes ne sont pas guidés. Les commandes `add_route_rule`, `edit_route_rule`,
`move_route_rule`, `remove_route_rule` et `list_route_rules` écrivent et listent les règles.

**Règles de routage générales.** Une règle peut aussi s'appliquer à un potentiel, à une classe
(puissance, commande ou signal), à tous les câbles ou à tous les fils, et vaut alors aussi
pour ce qui est ajouté plus tard :

```
1  wire -K1:2 -> -X1:1    through duct B
2  potential 24V          avoid duct A
3  class signal           avoid duct C
4  all cables             through path "cable entry"
```

Elles sont dans la même liste, et son ordre décide ici aussi : le fil de la règle 1 prendrait
la goulotte A si la règle 1 le disait, bien qu'il porte le 24 V. Une règle concerne ce qui
passe par la rangée d'armoires (ou la salle) où est sa goulotte ou son chemin, et rien
ailleurs. Un potentiel est celui que montre le câblage, et un câble en fait partie quand tous
ses conducteurs le portent. Les câbles suivent ces règles dans le routage 3D. Les fils et
câbles qui ont des points de passage, ou qui suivent un autre tracé, ne sont pas guidés par
les règles générales, et une route figée reste telle quelle jusqu'à ce qu'elle soit libérée ;
les tuyaux ne sont pas guidés du tout. Le contrôle nomme chaque étape ignorée une fois par
raison, avec les premiers fils et câbles pour lesquels elle l'est.

**Le réseau et les règles dans l'éditeur.** Espace de montage › Afficher › *Réseau de
routage* dessine les goulottes et chemins de routage de la plaque de montage comme un réseau,
dans la vue de face et dans la vue 3D : chaque tronçon dans la couleur de son remplissage, les
jonctions, et les chemins bloqués en rouge. Le trajet du fil sélectionné est marqué dans la vue
de face. Les propriétés d'un fil disent quelle règle a décidé de son trajet ; *Faire passer par*
et *Tenir à l'écart de* le mettent sur un autre : choisir une goulotte ou un chemin dans le menu
ou cliquer dessus sur la plaque de montage, et le fil reçoit une règle de routage en tête de
liste. Les propriétés de l'armoire listent les *Règles de routage* dans leur ordre, à déplacer,
supprimer et compléter d'autres étapes, avec ce qui n'a pas pu être suivi ; *Nouvelle règle* en
ajoute une générale.
**Passages de porte.** Un vantail peut avoir des passages : les endroits où les fils, les
câbles et les tuyaux doivent franchir sa charnière, plusieurs par vantail, par exemple les
câbles en bas et les fils au milieu. Un passage a sa hauteur à la charnière, sa largeur, la
longueur de sa boucle, son usage (fils, câbles, tuyaux ou tous) et les classes qu'il admet.
Les commandes `add_door_crossing`, `edit_door_crossing`, `remove_door_crossing` et
`list_door_crossings` les écrivent et les listent, et le contrôle *Passages de porte* signale
celui qui dépasse de son vantail, en chevauche un autre ou dont le vantail n'existe plus. Quand
les vantaux de la porte changent, un passage garde sa charnière. Pour l'instant, ils sont seulement enregistrés et contrôlés : les fils, les câbles et les tuyaux
franchissent encore la charnière comme sans eux (feuille de route 2.27).

Les fils d'une armoire ayant des goulottes sur sa plaque de montage passent par les
goulottes (le paramètre d'implantation *Router les fils en 3D* les route plutôt comme
des câbles). Dans une armoire sans goulottes, et dans une salle, il n'y a rien pour
les y poser : chaque fil est routé en 3D de point de connexion à point de connexion.
Il quitte chaque point de connexion tout droit dans la direction que donne le point,
sur la longueur de son rayon de courbure, et arrive à l'autre à l'opposé de la
direction que donne celui-ci, sans jamais le dépasser pour revenir
(à travers
la boîte de son propre appareil lorsque le point se trouve à l'intérieur, comme les
bornes d'un interrupteur sur son module, jamais à travers un autre appareil placé
juste devant le point), garde la moitié de son épaisseur libre de tout, ne se courbe
qu'avec son
rayon, et reste à l'écart de tout autre parcours et de lui-même (lorsque ses
extrémités sont trop proches pour son rayon de courbure, il fait une boucle qui ne
recoupe ni ne longe jamais son propre chemin, les coudes à ses coins et le piquage
dont il sort ; lorsqu'une telle boucle n'existe pas, il n'est pas routé) ; les
parcours ne se rejoignent que là où ils arrivent au même appareil (et là où des
parcours fins sont liés en faisceau, voir plus bas), et là ils sont côte
à côte : un parcours ne croise jamais un autre parcours qu'il rejoint (il ne le peut
que sur sa propre sortie d'un point de connexion, ou là où il arrive à l'appareil où
l'autre se termine, et il le contourne là aussi lorsque cela coûte peu). La sortie
droite de chaque point de connexion et de chaque entrée de câbles reste libre jusqu'à
ce que son propre parcours soit posé, afin qu'aucun autre parcours ne passe en travers
d'une borne, et seul un parcours sortant d'un point de connexion juste à côté la
partage. Parmi les fils d'une armoire de même épaisseur, le plus court est routé en
premier : entre deux appareils, les conducteurs intérieurs sont au plus près d'eux,
les extérieurs les contournent. Un fil qui ne trouve pas un tel chemin n'est pas
dessiné : il est signalé comme erreur (*… ne peut pas être routé : aucun chemin qui
garde la moitié de son épaisseur libre de tout et se courbe avec son rayon de … mm*).
Les causes habituelles sont un conducteur trop épais pour l'espace entre ses
extrémités (une section de jeu de barres dessinée comme un fil : montez plutôt les
appareils sur un jeu de barres), des points de connexion qui se tournent le dos, un
bornier juste sous un interrupteur, ou deux extrémités plus proches l'une de l'autre
que ne l'exigent les coudes entre elles (une entrée de câbles juste sous la boîte dans
laquelle elle mène, deux raccords l'un au-dessus de l'autre avec leurs orifices sur
les côtés). Le panneau des messages saute à un point de connexion du
fil ou du câble, et la vue 3D montre une note rouge avec la raison à chacune de ses
extrémités à la place du parcours.

Sans goulotte, les fils et câbles fins sont posés comme un faisceau. Une armoire sans
goulottes sur sa plaque de montage et sans chemins de routage, et une salle sans
chemins de câbles ni chemins de routage, n'ont rien où les poser : là, un fil ou un
câble pas plus épais qu'un quart de cellule de la grille de routage (6 mm dans une
armoire, 12 mm dans une salle) qui suit le même chemin qu'un autre posé avant lui le
rejoint et passe avec lui par les mêmes cellules, lié à lui par des colliers de
serrage. Un pas le long d'un tel faisceau coûte à peine plus qu'un pas dans une
goulotte, de sorte que les fils suivants suivent les premiers et bifurquent là où leurs
chemins se séparent ; un parcours entre dans un faisceau le long de celui-ci et le quitte
le long de celui-ci, jamais à travers lui. Un faisceau a la place de tous ses fils (il
garde la moitié de son épaisseur libre de tout, comme un parcours seul), ne devient pas
plus épais qu'une cellule et un tiers et ne contient pas de classes qui se tiennent à
distance (puissance et signaux) ; les conducteurs plus épais et les tuyaux ne sont liés
à rien et gardent leur propre chemin. Dans une armoire, un pas le long de la plaque de
montage (son fond) et le long de ses parois latérales coûte un cinquième d'un pas dans
l'air devant les appareils : les fils et câbles restent au fond et sur les côtés là où
leurs extrémités et leurs rayons de courbure le permettent. Les distances et les rayons
de courbure sont ceux de tout parcours. La vue 3D pose les fils d'un faisceau sur des
voies en carré, autant qu'il en passe en même temps (celui qui le quitte libère sa voie
pour le suivant) ; un fil garde sa place dans les coins du faisceau, se trouve du côté
où il le quitte et vient sur sa voie depuis son point de connexion par un tronçon
oblique derrière son embout. Les colliers de serrage sont dessinés autour du faisceau,
hors de ses courbes et à 150 mm au plus les uns des autres (300 mm dans une salle) ; la
liste des faisceaux donne leur nombre par faisceau (*Colliers de serrage*),
`list_routing` sous `cable_ties`. Les armoires et les salles avec goulottes sont
routées comme avant.

Le routage travaille sur une grille (25 mm dans une armoire, 50 mm dans une salle) ;
un point de connexion se trouve là où il se trouve. La vue 3D dessine un parcours tout
droit à la sortie de son point de connexion : son premier coin se trouve sur cette
ligne, le tronçon suivant s'incline ou revient sur la grille par un segment oblique,
les courts tronçons intermédiaires sont décalés en conséquence. Lorsque la sortie
droite d'un point est barrée et que le parcours part de la cellule voisine, il lui
faut là de la place pour un coude en S de son rayon vers cette ligne (ou pour
s'incliner vers elle), sinon il n'est pas routé. Les chemins qui courent ensemble sont
côte à côte sur des voies ; un chemin change de voie sur un segment oblique d'un
tronçon, jamais par un décrochement à un coin, et un décalage trop court pour les
coudes de ses deux coins est dessiné comme une courbe en S du rayon de courbure. Un
câble se termine sur le coude du coin précédant la séparation de ses conducteurs
lorsqu'il y est coupé ; les conducteurs se séparent à l'intérieur de la boîte de leurs
extrémités, et un conducteur allant à une borne située derrière d'autres de son
bornier (l'une au-dessus de l'autre sur les barres) les dépasse par l'avant de
l'appareil. Lorsque deux parcours se croisent encore juste à un appareil auquel ils
arrivent tous deux, la vue fait passer l'un par-dessus l'autre plus brusquement que
leur rayon de courbure ne le permet.

Un câble entre deux armoires qui ne se trouvent dans aucune salle commune est routé
dans chacune d'elles jusqu'à l'une de ses entrées de câbles (une note indique que le
chemin entre elles ne fait pas partie de l'implantation) ; chaque câble prend sa
propre entrée lorsqu'il y en a assez qui lui conviennent. Les câbles passant par une
même bride d'entrée de câbles traversent sa membrane (donnée d'article `Cutout`) côte
à côte, chacun à sa propre place, espacés de l'épaisseur du câble plus un
centimètre : la place libre la plus proche de la direction que prend le câble, le
milieu lorsqu'aucune n'est libre.

Entre les salles, un parcours emprunte les traversées de mur, gaines et liaisons
entre bâtiments qui les relient, en en traversant le moins possible : à travers la
première salle jusqu'à une traversée, à travers les salles intermédiaires, à travers
la dernière salle jusqu'à son extrémité (ses tronçons par salle et par armoire
figurent dans la liste de routage) ; sa longueur inclut les chemins à travers les
murs, gaines et liaisons. Sans une telle traversée, le parcours
reste non routé (*aucune traversée de mur ne mène d'une salle à l'autre*). Un parcours
allant d'un appareil d'une salle vers l'extérieur du bâtiment se termine à son entrée
de bâtiment la plus proche, y compris depuis un appareil situé dans une armoire posée
dans la salle (à travers le presse-étoupe de l'armoire et la salle) ; parmi plusieurs
traversées de mur reliant les deux mêmes salles, le parcours prend celle dont le
chemin est le plus court.

Dans une salle, les parcours passent par son espace libre : autour de ses murs, de ses
murs intérieurs, des armoires qui s'y trouvent et du débattement de ses portes, de
préférence par ses goulottes et ses chemins de tuyauterie. Passer horizontalement dans
l'espace ouvert d'une salle, à plus de 300 mm de ses murs, de son plafond et de ce qui
s'y trouve, coûte dix fois plus : les tuyaux et les câbles longent les murs et le
plafond et descendent tout droit vers un appareil posé dans la salle.
Les câbles et les tuyaux ne tournent qu'après la moitié de leur rayon de courbure en
ligne droite (lorsqu'un tel chemin existe) ; parmi les chemins de coût à peu près
égal, un parcours prend celui dont les coudes gardent leurs distances (un court
tronçon en premier ou en dernier). Un parcours entre une armoire et un appareil de sa
salle (ou deux armoires d'une même salle) se fait par tronçons : à travers l'armoire
jusqu'à un presse-étoupe sur son toit, ses côtés ou son arrière (d'abord un de sa
propre armoire, sinon de la rangée ; à défaut, par le milieu du toit, ce qui est
signalé), puis à travers la salle. Un presse-étoupe reçoit un seul câble : celui qui
est libre et dont la plage de serrage convient au câble, le plus proche de la
direction que prend celui-ci ; une bride d'entrée de câbles en reçoit autant qu'elle a
de places le long de sa membrane.
Un câble qui trouve tous les presse-étoupes de son armoire occupés n'est pas routé et
est signalé comme erreur (*… chaque presse-étoupe de … est occupé par un autre câble.
Ajoutez un presse-étoupe pour lui*).
Une boîte de dérivation d'un fabricant marquée comme armoire (donnée d'article
`Junction box enclosure: yes`, l'Abox de Spelsberg) est placée sur un mur comme une
armoire de la salle, son arrière sur le mur, son milieu à la hauteur de pose, avec à
l'intérieur une borne de raccordement WAGO 221-415 qui devient l'appareil du schéma
(les câbles de son circuit entrent dans la boîte). Dans la vue 3D, un clic sur
l'intérieur d'un mur ou sur le plafond d'une salle y place un article : à moins de
200 mm de sa hauteur de pose, à cette hauteur (sa zone d'installation), plus loin à la
hauteur cliquée ; l'article est montré en transparence là où il irait pendant que le
pointeur se déplace.
Avec *Ajouter des presse-étoupes pour les nouveaux câbles* (propriétés de l'armoire,
`set_auto_glands` ; activé par défaut), après chaque modification des câbles ou du
schéma, un câble qui quitte une armoire pour un appareil situé hors de celle-ci et de
sa rangée et ne trouve aucun presse-étoupe libre qu'il puisse emprunter en reçoit un :
en polyamide, le plus petit dont la plage de serrage accepte le câble, à la première
place libre à partir du milieu de la face. Un câble vers un appareil de la salle où se
trouve l'armoire le reçoit dans le toit (il ne peut sortir que par le toit, les côtés
et l'arrière, voir ci-dessous ; pour une armoire accrochée à un mur, dans le fond), un
câble vers le terrain dans le fond. Lorsque cette face est pleine, le presse-étoupe va
dans la face suivante par laquelle le câble peut sortir : le fond ou le toit, puis les
côtés gauche et droit et l'arrière
(pas un côté contre l'armoire suivante de la rangée, ni les côtés d'une armoire de
moins de 150 mm de profondeur, dont les fils ne trouveraient aucun chemin jusqu'à
eux ; pas l'arrière d'une armoire accrochée au mur ou adossée à un mur de sa salle, et
son fond, pour un câble vers la salle, seulement en direction d'un emplacement situé
sous le fond de l'armoire avec son socle, comme le routage le quitte : l'appareil dans
la salle ou dans une armoire qui s'y trouve, sinon la première traversée de mur sur le
chemin de sa salle ; un appareil sur le toit est au-dessus). Un
câble qui ne trouve de place libre sur aucune d'elles n'en reçoit pas et est signalé (par *Ajouter ceux qui manquent* dans la barre
d'état, comme `glands_missing` d'une commande et `missing` de `add_cable_glands`,
chacun avec l'armoire et la raison) : faites de la place ou ajoutez une bride d'entrée
de câbles. Un presse-étoupe supprimé à la main reste supprimé jusqu'à ce que les
câbles changent ; *Ajouter ceux qui manquent* (`add_cable_glands`) ajoute un
presse-étoupe pour chaque câble qui n'en a pas, même avec l'option désactivée. Une
armoire avec une bride d'entrée de câbles n'en reçoit aucun. Une
armoire accrochée à un mur (son fond au-dessus du sol) se quitte aussi par un
presse-étoupe dans son fond : sous chacun de ces presse-étoupes, un puits descendant
jusqu'au sol et ressortant vers l'avant de l'armoire reste libre pour les parcours.
Figé, un tel parcours conserve ses tronçons.

**Points de passage.** Un fil, un câble ou un tube est mené par un autre chemin par des
points de passage : clic droit sur son parcours au-dessus de la plaque de montage, sur un
mur d'une salle (la vue de face d'une salle montre les parcours vus depuis la face, ses
fils aussi) ou dans la vue 3D, puis *Ajouter un point de passage* ; le point se place sur
la surface au-dessus de laquelle passe le parcours à cet endroit (une face de
l'enveloppe, un plan de montage, une fente de la paroi d'une goulotte), numéroté le long
de celui-ci. Un clic droit garde le fil, le câble ou le tube sélectionné là où il passe :
dans une goulotte, où les fils se superposent, cliquez d'abord sur le fil (encore pour
le suivant), puis faites un clic droit. Un fil avec des points de passage est routé en
3D d'un point de connexion à l'autre comme un câble (un fil dans les goulottes les
quitte), sans eux il revient dans les goulottes. Le fil d'un appareil
de la porte est conduit sur la porte par les points de passage qui y sont, et dans
l'armoire par ceux de l'armoire : entre eux, il fait une boucle autour de la charnière, à la
hauteur du dernier point de la porte, assez longue pour la porte entièrement retournée.
Avec *Calculer la boucle à la charnière de la porte* dans les règles de routage
(`hinge_loop` de `routing_rules`, désactivé dans un nouveau projet), chaque fil vers la
porte y sort droit de sa borne et fait une telle boucle ; sans cela, la boucle d'un fil non
posé à la main compte pour 150 mm. Un câble vers un appareil de la porte passe de la même façon
sur la porte et autour de la charnière, par les goulottes qui s'y trouvent, et il peut être
dégainé sur la porte. Dans la vue 3D, les points sur la porte se placent, s'ajoutent et se
déplacent sur elle quand elle est ouverte. Les
points dans l'armoire ne sont pas possibles s'il continue dans une autre enveloppe (le
routage signale une erreur pour lui). Faites glisser un point de passage pour le
déplacer : dans la vue de face sur la face affichée (il garde sa distance à la face),
dans la vue 3D sur les surfaces sous le pointeur. Un point de passage libre dans
l'espace (donné par une commande sans face, ou d'un projet antérieur) se déplace
parallèlement à l'écran, et un parcours qui n'a que de tels points est recherché depuis
son début à travers chaque point de passage dans l'ordre jusqu'à sa fin : chaque point
est passé au milieu de sa cellule de routage, le parcours en ressort comme il y est
entré, garde la moitié de son épaisseur libre de tout et à l'écart des autres parcours,
ne se courbe qu'avec son rayon et ne revient pas sur lui-même. Là où ce n'est pas
possible (le point est dans un appareil ou hors de l'enveloppe, aucun chemin jusqu'à lui
ne reste libre en se courbant avec le rayon, les points ne laissent pas la place des
arcs des courbures entre eux, le chemin revient sur lui-même, ou le point n'est dans
aucune armoire ni salle que le parcours traverse), le routage signale une erreur qui
nomme le point de passage, le dessine en rouge et pose le parcours sans ses points de
passage jusqu'à ce qu'il soit déplacé ; la ligne d'état indique si le parcours passe par
ses points de passage ou pourquoi pas. Seul le parcours dont les points de passage ont
changé est recherché tout de suite, parmi les autres parcours là où ils sont (un arc
tourne autour de son point de passage pendant ce temps) ; tout le routage suit en
arrière-plan. Un point donné sur un angle du parcours recule le long de celui-ci du
rayon de courbure, et le chemin de retour depuis un point reste à l'écart du chemin
aller (dans une goulotte il peut le croiser). Un clic droit sur un point de passage le
supprime, ou tous (aussi dans les propriétés du parcours ou du fil). Un parcours avec
des points de passage n'est pas figé. Commandes `add_control_point`,
`move_control_point` et `remove_control_point` (points dans les coordonnées d'une
enveloppe ; un fil par `from|to`, ses points de connexion) ; `list_routing` les liste.

**Parcours posés à la main.** Ce qui n'a aucun point de passage et ne suit rien est posé
par le routage automatique ; ce qui est posé à la main passe avant, et les autres
parcours font de la place. Cela vaut pour les fils, les câbles, les flexibles
pneumatiques et les tuyaux hydrauliques, dans les armoires et dans les salles. *Espace de
montage › Cheminement › Router à la main* pose les points de passage l'un après l'autre,
dans la vue de face et dans la vue 3D : sélectionnez le fil, câble ou tube (ou cliquez
d'abord dessus), puis cliquez sur les surfaces où il passe.

- **Sur une surface :** un point de passage est sur une face de l'enveloppe, sur un plan
  de montage, sur le fond d'une goulotte ou dans une fente de sa paroi, et suit quand le
  plan ou la goulotte est déplacé. La fente par laquelle un parcours entre dans une goulotte
  près de son appareil suit quand l'appareil est déplacé le long de la goulotte. Au-dessus de
  la paroi d'une goulotte, il s'accroche à la
  fente la plus proche. La vue 3D dessine le parcours là où sont ses points de passage ; les
  parcours posés par le programme lui font place. En sortant par le côté d'une goulotte, il
  passe au-dessus du bord fermé de la paroi.
- **Entre deux points de passage**, le parcours va à angle droit avec deux courbures au
  plus, garde son rayon de courbure et reste à l'écart des appareils. Avec *Espace de
  montage › Cheminement › En biais* (ou *Tronçon en biais* dans le menu contextuel), un
  tronçon va droit sous un angle quelconque. Si un tronçon ne trouve pas un tel chemin,
  le routage automatique pose ce seul tronçon, il est dessiné en orange et signalé ; un
  point de passage qui est dans quelque chose ou trop près d'une extrémité du parcours
  est omis et signalé.
- **À la main et automatique dans un même parcours :** avec *Espace de montage ›
  Cheminement › Tronçon automatique* (aussi dans le menu contextuel), le routage
  automatique pose le tronçon entre deux points de passage, par les goulottes là où il y en
  a, et reprend la main sur chaque tronçon réglé ainsi. À la main avant et après, aussi
  souvent qu'il le faut, dans l'armoire et sur la porte. Une ligne en tirets marque ces
  tronçons tant que le parcours est sélectionné.
- **Rayons :** du point de passage sélectionné partent des rayons le long des axes de
  l'enveloppe. Près de l'un d'eux, le pointeur est capté et le point se déplace
  exactement le long de cet axe, dans la vue 3D aussi en s'éloignant de la surface.
- **Grille :** les points de passage s'accrochent à une grille commune à toutes les
  faces d'une enveloppe et aux deux vues ; on pose ainsi des parcours parallèles. Son pas
  vaut pour tous les parcours du projet : 2 mm, ou celui de *Règles de routage › Grille des
  points de passage* (0 : aucune). Dans
  la paroi d'une goulotte, ce sont les fentes qui comptent ; sur un rayon, le point reste
  aligné sur celui dont le rayon part.
- **Touches :** les flèches déplacent le point de passage sélectionné d'un pas de la grille
  dans le plan de sa face, avec Maj de cinq, dans la paroi d'une goulotte de fente en fente.
  Suppr le supprime. Pendant la pose, Retour arrière annule le dernier, Entrée ou Échap
  termine l'outil.
- **Retour au routage automatique :** *Espace de montage › Cheminement › Router
  automatiquement* supprime les points de passage et ce que suit le parcours.

**Suivre un autre parcours.** *Espace de montage › Cheminement › Suivre un parcours*
(aussi dans le menu contextuel) pose le fil, câble ou tube sélectionné à côté de celui
sur lequel on clique : il le rejoint, passe à côté de lui sur la voie libre la plus
proche et le quitte près de sa propre fin. Quand l'autre est posé autrement, il
l'accompagne. Un parcours peut en suivre un qui en suit lui-même un autre, mais pas en
cercle. Quand le parcours suivi est supprimé,
le premier de ceux qui le suivaient reprend ses points de passage et les autres suivent
celui-ci ; annuler rétablit tout. Un fil qui en suit un dans les goulottes prend les
mêmes goulottes. *Suivre … à partir d'ici* et *Suivre … jusqu'ici* dans le menu contextuel ne
font passer un parcours à côté de l'autre que sur une partie de son chemin. Ces deux
endroits sont des points de passage que l'on déplace comme les autres ; ils se trouvent là
où l'autre parcours en passe le plus près, même quand il est posé autrement. Les points de
passage placés avant et après sont les siens.

Un parcours peut en suivre plusieurs autres l'un après l'autre, ou le même plusieurs fois :
*Suivre un autre parcours à partir d'ici…* et *Suivre un autre parcours jusqu'ici…*
attendent un clic sur l'autre parcours, là où celui-ci le rejoint ou le quitte. Ce qui se
trouve entre deux de ces parties est posé automatiquement, ou à la main par des points de
passage placés là. Un point placé sur une partie à côté d'un autre parcours ne met fin au
suivi que sur cette partie : il garde son chemin sous forme de points de passage. *Ne pas
suivre … ici* confie cette partie au routage automatique, *Ne plus suivre* transforme tout
le chemin en points de passage. Un
fil ou un câble vers la porte peut en suivre un autre sur la porte, dans l'armoire ou les deux.

Commandes : `add_control_point` et `move_control_point` acceptent `face` (et `z`, de
combien le point en est écarté) ou `duct` et `side`, `add_control_point` aussi `before` et `slant` ;
`set_route_slant` change un tronçon, `set_route_automatic` en confie un au routage
automatique ou le reprend, `follow_route` pose un parcours à côté de son
`leader`, sur tout son chemin ou de `from` à `to` (ses propres points de passage avant et après restent), avec `also`
comme partie de plus à côté de ceux qu'il suit déjà, et, sans ces indications, l'en détache. `show_route` montre coin par coin comment passe un
parcours, avec les faces et les goulottes où ses points peuvent se trouver ; `lay_route`
le pose en une étape par une liste de `points`, avec des `followers` à côté, sur la grille
des points de passage sauf avec `exact`. Chacune de ces commandes répond avec la `route`
obtenue : longueur et chemin, `missed_points`, `automatic_stretches`, `in_front` (points sur
une face où se trouve un appareil : le parcours passe devant) et `problem`.
`list_routing` avec `by_hand` ne liste que les parcours posés à la main et ceux qui en
suivent un autre ; `ways` y ajoute le chemin de chacun. Un fil est désigné par ses
extrémités dans un ordre quelconque ou par son numéro.

Un fil ou un câble pour lequel le routage automatique ne trouve aucun chemin peut aussi
être posé à la main. Là où la place manque pour son rayon de courbure, ou s'il ne reste qu'un long détour, il est posé avec un
rayon plus petit, qu'un message indique (`laid_radius_mm` dans les réponses des commandes). Si un tronçon
fait malgré tout un détour, parce que les courbures à ses points de passage n'ont pas la place sur le chemin court,
un message nomme ce tronçon.

**Dégainer un câble.** Un câble trop épais pour les fentes d'une goulotte peut finir avant
l'appareil : *Dégainer à partir d'ici* dans le menu contextuel d'un câble arrête sa gaine là où
l'on a fait le clic droit, à l'extrémité du câble la plus proche de cet endroit. À partir de
là, ses conducteurs vont un par un à leurs bornes, dans leurs couleurs, aussi par les fentes.
Ils quittent la gaine dans le sens où arrive le câble et ne se courbent qu'après. Chacun peut être posé à la main et suivre un autre parcours comme un fil. La même entrée à un
autre endroit déplace la fin de la gaine, *Gaine jusqu'à l'appareil* l'annule. La longueur
dégainée est celle du plus long conducteur avec la réserve d'un fil, arrondie au pas de coupe
des fils supérieur (1 cm sauf autre réglage) ; elle fait partie de la longueur de coupe du
câble. Un message nomme les câbles plus épais qu'une fente qu'ils traversent, et les câbles
blindés sans rail de blindage près de la fin de leur gaine. Quand les conducteurs d'un câble
vont à plusieurs appareils à une extrémité, chacun va au sien dès que le câble y est dégainé ;
sinon le câble finit à l'appareil où vont la plupart de ses conducteurs, et un message nomme les
bornes des autres. Commande : `strip_cable` avec
`key`, `end` (1 ou 2) et `point` ; sans point, elle annule le dégainage.

**Couches dans les goulottes.** Les fils sont dans une goulotte à la hauteur où ils
traversent ses parois. Avec *Remplir les goulottes depuis le fond* dans les règles de
routage (`fill_from_floor` de `routing_rules`, désactivé dans un nouveau projet), ils
reposent sur son fond, rangée sur rangée ; là où un parcours traverse une paroi de la goulotte, il monte au-dessus du bord
fermé. *Couche dans la goulotte* dans le menu contextuel d'un fil, câble ou tube le met
*Tout en bas*, *Tout en haut* ou, avec *Sous un autre…*, sous celui sur lequel on clique
ensuite ; *Automatique* l'annule. Une goulotte où passe un tel parcours est toujours
remplie depuis son fond. Chaque couche commence une rangée à elle tant que la
goulotte est assez profonde pour toutes ; dans une goulotte plus remplie, seul l'ordre reste. La couche
vaut dans toutes les goulottes que prend le parcours et reste quand il est posé autrement.
Les parcours avec des points de passage se trouvent là où sont ceux-ci et n'ont pas de couche.
Commande : `stack_route` avec `place` (`bottom`, `top`, `under` ou `over` avec `other`, `automatic`).

**Encastré dans les salles.** Chaque câble, fil et tube est posé dans les salles *en
saillie* (comme ci-dessus), *encastré dans le mur* ou *encastré dans le sol* : comme
le disent les règles de routage (*Pose dans les salles*, commande `routing_rules` avec
`laying`) ou comme défini pour lui (propriétés du parcours › *Pose dans les salles*,
commande `set_laying` avec sa clé). Encastré, il traverse la salle dans des saignées
de ses murs, à la *Profondeur de saignée* (30 mm sauf indication contraire,
`slot_depth`) derrière leur surface moins la moitié de son épaisseur, le long des
lignes médianes des **zones d'installation** (règles de routage › *Zones
d'installation*, commande `installation_zones`) : des zones horizontales au-dessus du
sol et sous le plafond, coupées là où se trouvent les portes et les fenêtres et
reliées autour des coins de la salle, des zones verticales à côté des coins, des
portes et des fenêtres. Un appareil sur un mur est alimenté tout droit vers le haut ou
vers le bas depuis la zone horizontale la plus proche (ou latéralement depuis une zone
verticale dans laquelle il se trouve) ; une extrémité libre (un presse-étoupe sur le
dessus d'une armoire) va d'abord au mur le plus proche. Dans le sol, la ligne descend
tout droit le long du mur (ou, lorsqu'elle est basse au-dessus du sol, tout droit vers
le bas) puis, à la *Profondeur dans le sol* (60 mm, `floor_depth`) sous sa surface,
suit la zone dans le sol. Les zones
sont celles de la DIN 18015-3:2016 sauf modification (*Zones allemandes
(DIN 18015-3)* les réinitialise) :
ZW-o 150 - 450 mm sous le plafond, ZW-u 150 - 450 mm au-dessus du sol, ZW-m 1000 -
1300 mm au-dessus du sol pour les pièces avec plans de travail (désactivée), ZS-t /
ZS-f / ZS-e 100 - 300 mm à côté des portes, des fenêtres et des coins, ZD-r 200 -
500 mm des murs dans le plafond (affichée, non empruntée par le routage) et ZF, la
même dans le sol (la norme n'a pas de zones dans le sol). Un parcours que les zones ne
relient pas reste non routé (*aucun chemin par les zones d'installation*). *Afficher ›
Zones d'installation* montre les zones en transparence sur les murs en 3D et dans les
vues des murs, celle du sol dans le plan ; *Afficher › Ouvrir murs et sols* rend
transparents les murs et les dalles en 3D, comme *Ouvrir les goulottes*, pour montrer
les lignes encastrées qui s'y trouvent.
Les flexibles, tubes et tuyaux se terminent aux piquages des modèles générés de leurs
appareils (le piquage d'aspiration et celui de refoulement d'une pompe, les piquages
d'un réservoir, les deux extrémités d'une vanne ou d'un raccord, les sorties d'un
collecteur) : le parcours arrive à un point situé hors du piquage à deux fois
l'épaisseur du tuyau (au moins 30 mm) et continue tout droit dedans. Une vanne, un
compteur ou un clapet anti-retour dans un tuyau est considéré comme monté dans le sens
qui rapproche ses deux tuyaux de l'endroit d'où ils viennent.
L'exemple `pump_room` montre des pompes posées au sol, un chemin de tuyauterie et les
parcours.

Dans un schéma, le menu contextuel d'un appareil placé le montre dans l'implantation
d'armoire (la plaque de montage ou la porte de son armoire, le mur ou le plan de sa
salle) ou dans la vue 3D avec la caméra près de lui (*Afficher dans l'implantation
d'armoire*, *Afficher dans la vue 3D*).

Les parcours font partie de l'analyse du projet. À l'ouverture d'un projet, son
analyse est construite en arrière-plan : l'éditeur montre une fenêtre avec l'étape en
cours (listes de réseaux, liaisons, câblage d'armoire, routage 3D avec le parcours en
cours, remplissage des goulottes, contrôles) et montre le projet une fois qu'il est
prêt.

L'armoire routée est l'entrée des [assistants de câblage et de montage](workshop.md)
et des exports 3D (glTF, STEP, IGES, IFC, JT, Parasolid, SolidCraft ; voir
[sorties et échange de données](data-exchange.md)).
