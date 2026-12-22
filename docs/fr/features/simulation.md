# Simulation des circuits

Faire fonctionner les circuits d'un projet : actionner boutons et interrupteurs, voir réagir relais, voyants, moteurs, automate et vérins, lire tensions et courants.

## Ce qui est simulé

La simulation prend le circuit du schéma tel qu'il est dessiné : les connexions, les
fonctions des appareils et les données de leurs articles. Il n'y a rien à préparer.

- **Sources** : les potentiels avec une tension (`+24V`, `L1` à `L3`, `N`), les
  alimentations et les transformateurs alimentent leurs circuits. Les circuits
  continus, monophasés et triphasés sont calculés ; chaque potentiel a sa tension et
  chaque appareil son courant et sa puissance.
- **Appareils de commutation** : boutons-poussoirs, interrupteurs, arrêts d'urgence,
  capteurs et appareils de protection s'actionnent à la main ; relais et contacteurs
  s'enclenchent et retombent après leurs temps, et les contacts temporisés au travail
  et au repos suivent après le temps de l'article.
- **Récepteurs** : les voyants s'allument, les moteurs tournent et montrent s'ils
  tournent en marche avant ou arrière, les bobines de distributeurs commutent. Un
  moteur absorbe son courant de démarrage jusqu'à ce qu'il ait atteint sa vitesse.
  Les diodes et les LED ne conduisent que dans un sens.
- **Appareils de mesure et fonctions génériques** : le courant traverse un appareil de
  mesure ou une fonction générique par les paires de points de connexion que déclare
  sa définition de fonction (un compteur d'énergie direct : 1:2 3:4 5:6 N:N') ; les
  appareils qui le suivent sont ainsi alimentés aussi.
- **Câbles** : un conducteur d'un câble avec une longueur et une section perd de la
  tension : ce qu'il alimente en reçoit moins que ce qui l'alimente
  ([câbles, moteurs et contacts](#câbles-moteurs-et-contacts)).
- **Automate** : les entrées et les sorties de l'automate font partie du circuit, et
  un programme en texte structuré s'exécute entre elles ([l'automate et son programme](#lautomate-et-son-programme)).
- **Mouvements** : les vérins du schéma fluidique et les mouvements du projet se
  déplacent et actionnent leurs interrupteurs de position ([mouvements](#mouvements-des-vérins-et-des-parties-de-linstallation)).
- **Fluidique** : l'air comprimé et l'huile vont des sources aux vérins par les
  distributeurs, et chaque flexible a sa pression et son débit
  ([pressions et débits](#pressions-et-débits)).

Les valeurs pour lesquelles le projet n'a pas de données, comme la puissance d'un
voyant sans article, sont supposées et listées dans le rapport *Simulation : valeurs
supposées*.

## L'espace de travail Simulation

*Outils › Simulation* ouvre l'espace de travail, **F5** lance et termine la
simulation. Tant qu'elle tourne, la page montre le circuit en couleurs :

| Couleur | Signification |
| --- | --- |
| Rouge | Sous tension : une source atteint le fil ; un flexible sous pression |
| Bleu | Conducteur de retour ; un flexible sans pression |
| Gris | Hors tension : aucune source n'atteint le fil |
| Orange | En service : un voyant allumé, un moteur qui tourne, une bobine activée |
| Vert | Actionné : un contact avec le chemin qu'il ferme, un distributeur qui a commuté, un vérin qui a quitté son départ |
| Magenta | Un appareil avec un défaut, ou sur le chemin d'un court-circuit |

- Un clic sur un bouton-poussoir l'enfonce un instant, **Maj+clic** le garde enfoncé.
  Un clic sur un interrupteur, un appareil de protection ou un capteur le bascule.
- *Pause* arrête le temps, *Pas à pas* laisse passer 10 ms et *Réinitialiser* repart
  du repos. *Vitesse de la simulation* ralentit le temps jusqu'à 1/100, pour regarder
  un relais s'enclencher.
- Le panneau *Commande de la simulation* liste les appareils avec leur état, leur
  tension et leur courant, les mouvements et les scénarios du projet.
- Les pages ne se modifient pas tant que la simulation tourne : la terminer avec F5,
  modifier le circuit et la relancer. Un projet modifié par une commande repart du
  repos.

## Tensions, courants et chronogramme

Le pointeur sur un fil ou un symbole y lit la tension, le courant et la puissance,
comme un appareil de mesure. Des perles courent le long des fils dans le sens du
courant.

Un conducteur d'un câble montre aussi la tension qu'il perd, en volts et en pour cent
de celle qui l'alimente, et un moteur sa vitesse en pour cent. Un flexible donne sa
pression et son débit, un distributeur ou un composant ce qui le traverse, et un
vérin la pression sur son piston et la vitesse du piston.

Le panneau *Chronogramme* trace les états des appareils, les entrées et les sorties
de l'automate et la course des mouvements en fonction du temps. **Alt+clic** sur un
fil ou un symbole ajoute sa tension ou son courant comme point de mesure, sur un
flexible sa pression ; un second Alt+clic le retire.

*Export* enregistre la page ou toutes les pages dans l'état simulé (SVG, PDF), le
chronogramme (SVG) et les valeurs enregistrées (CSV).

## Scénarios

Un scénario est une liste d'étapes qui actionnent des appareils, laissent passer le
temps et disent ce qui est attendu. Un projet garde ses scénarios ; ils s'écrivent et
se jouent dans le panneau *Commande de la simulation*, et le contrôle du projet joue
chacun d'eux et signale ce qu'il n'attendait pas. Un circuit modifié plus tard est
ainsi testé de nouveau à chaque contrôle.

```text
press -S3; wait 0.2; release -S3
wait 0.3
expect -K1 on; expect -M1 forward; expect -P1 works
expect -K1 current > 0.05
```

| Étape | Ce qu'elle fait |
| --- | --- |
| `press -S1`, `release -S1` | Enfonce et relâche un bouton-poussoir |
| `set -S1 on`, `set -S1 off` | Positionne un interrupteur, un appareil de protection ou un capteur |
| `wait 0.5`, `wait 200ms` | Laisse passer le temps |
| `expect -K1 on`, `off`, `works`, `idle` | L'état d'un appareil, ou si un récepteur fonctionne |
| `expect -M1 forward`, `reverse` | Le sens de rotation d'un moteur |
| `expect -P1 voltage > 20`, `current < 1`, `power > 2` | Une tension (V), un courant (A) ou une puissance (W) |
| `set Reset on`, `set Level 40`, `free Reset` | Règle une variable de l'automate à la main et la libère |
| `expect Fault on`, `expect Count = 3` | Une variable de l'automate |
| `fault -M1 short`, `open`, `earth`, `blocked`, `repair -M1` | Met un défaut dans un appareil et le retire |
| `set -MM1 100`, `expect -MM1 on`, `expect Part > 50` | Place un mouvement (pour cent de sa course) et attend où il se trouve |

Les étapes sont séparées par `;` ou des retours à la ligne ; une ligne qui commence
par `#` est un commentaire.

## L'automate et son programme

Les entrées de l'automate lisent les tensions du circuit, ses sorties l'alimentent.
Le panneau *Programme d'automate* contient un programme en **texte structuré**
(IEC 61131-3) et son temps de cycle ; le programme nomme les entrées et les sorties
par leur nom symbolique ou leur adresse.

```text
VAR
    Eject : TP;
    Stuck : TON;
END_VAR
Eject(IN := Part_present AND Motor_running, PT := T#300ms);
Valve := Eject.Q;
Stuck(IN := Part_present, PT := T#2s);
IF Stuck.Q THEN
    Fault := TRUE;
ELSIF Reset THEN
    Fault := FALSE;
END_IF;
```

- Le langage connaît les affectations, `IF`, `CASE`, `FOR`, `WHILE` et `REPEAT`, les
  temporisateurs `TON`, `TOF` et `TP`, les compteurs `CTU` et `CTD`, les fronts
  `R_TRIG` et `F_TRIG` et les bascules `SR` et `RS`.
- Tant que la simulation tourne, le panneau liste les entrées, les sorties et les
  variables avec leurs valeurs. Une valeur s'y règle à la main, et un clic sur une
  entrée ou une sortie de la page la règle aussi ; le clic suivant la libère.
- Sans programme, les sorties sont ce qui est réglé à la main.
- Le contrôle du projet signale un programme illisible, avec sa ligne.

## Un automate externe

Au lieu du programme du projet, la simulation peut tourner avec un automate hors
d'elle : TwinCAT 3 sur cet ordinateur ou un autre, PLCSIM Advanced, un automate
logiciel. Un plugin le relie par une **passerelle d'automate** ([Passerelles
d'automate](../plugins.md#passerelles-dautomate)) ; le plugin d'exemple
`examples/plugins/plc_gateway_twincat` relie TwinCAT 3 par ADS.

- *Commande de la simulation › API* choisit l'automate : *Programme intégré* ou une
  passerelle d'un plugin, avec ses réglages (comme l'AMS Net ID). Le choix reste avec
  l'ordinateur, pas avec le projet.
- *Au pas* fait un cycle de l'automate par cycle de la simulation, si bien qu'un
  scénario donne le même résultat qu'avec le programme intégré. *Sur sa propre horloge*
  laisse l'automate tourner seul : la simulation suit l'horloge de l'ordinateur en temps
  réel, et *Vitesse de la simulation* reste au temps réel.
- Avant qu'une passerelle ne lance son programme pour la première fois, l'éditeur
  demande, et il demande de nouveau quand le programme change.
- L'éditeur attend l'automate à côté de sa fenêtre, qui reste réactive pendant que
  l'automate se connecte, répond lentement ou ne répond pas. Une ligne sous l'automate
  dit ce qu'il fait : les cycles et le temps de chacun, depuis combien de temps il est
  attendu, les noms qu'il ne connaît pas, l'erreur qui l'a arrêté. Le panneau
  *Programme d'automate* indique que son programme n'est pas celui qui tourne.
- *Jouer* joue un scénario avec l'automate à côté de la fenêtre, avec sa progression et
  *Annuler*.
- En ligne de commande, `simulate` prend `plc`, `plc_args` et `all_scenarios` et joue
  chaque scénario du projet avec l'automate ; `list_plc_backends` liste les automates et
  leurs réglages. Le serveur MCP ne lance une passerelle qu'avec `mcp --allow-plc
  <names>`. La vérification du projet joue les scénarios avec le programme intégré, pour
  donner le même résultat sur chaque ordinateur.

## Appareils de protection et défauts

Un disjoncteur, un fusible ou un disjoncteur moteur avec un article déclenche comme
le dit sa caractéristique : il supporte une surcharge un certain temps et ouvre un
court-circuit aussitôt. Le courant de court-circuit du point d'alimentation
([calculs électriques](calculations.md#calculs-électriques-et-vérification))
limite ce que fournit le réseau.

Un défaut se met dans un appareil avec le bouton droit de la souris dans le panneau
*Commande de la simulation*, ou par l'étape d'un scénario : un **court-circuit**, une
**coupure** ou un **défaut à la terre** ; un moteur peut aussi être **bloqué**. La
page montre l'appareil en magenta, et l'éditeur indique quel appareil de protection a
déclenché à quel courant.

Un chemin sans résistance entre deux potentiels de tension différente, ou aux bornes
d'une alimentation ou d'un transformateur, est un court-circuit : un bouton-poussoir
entre deux phases, un contact qui relie +24V et 0V, un appareil avec un défaut.
L'éditeur le signale avec les potentiels qu'il relie et les appareils qui le forment,
et la page montre ces appareils en magenta tant qu'il dure. Un appareil de protection
sur le chemin déclenche ; sans lui le court-circuit dure jusqu'à ce que le chemin
s'ouvre.

## Câbles, moteurs et contacts

- **Chute de tension** : un conducteur d'un câble avec une longueur et une section a
  la résistance de son âme à sa température de service. Ce qu'il alimente reçoit
  moins de tension, et un relais derrière un câble trop long ne s'enclenche pas. Le
  rapport *Simulation : chute de tension des câbles* liste le courant et la perte de
  chaque conducteur. Les fils dans l'armoire n'ont pas de résistance.
- **Démarrage des moteurs** : un moteur absorbe son courant de démarrage et atteint
  sa vitesse dans son temps de démarrage, plus tard avec moins de tension. Les
  propriétés *Rapport du courant de démarrage* et *Temps de démarrage* du moteur les
  fixent, ou la ligne `Locked rotor current` des données techniques de son article
  (`6 x In` ou un courant) ; sans données, la simulation suppose 5 fois le courant
  assigné et 0,5 s. Un moteur bloqué garde son courant de démarrage jusqu'à ce que
  son appareil de protection déclenche.
- **Rebond des contacts** : avec *Les contacts rebondissent à la fermeture* dans le
  panneau *Commande de la simulation*, un contact qui se ferme s'ouvre et se referme
  encore deux fois avant de rester fermé. La propriété *Temps de rebond* de
  l'appareil fixe le temps en ms ; sans elle, relais et contacteurs rebondissent
  3 ms, boutons-poussoirs et interrupteurs 5 ms.

## Mouvements des vérins et des parties de l'installation

Un mouvement est ce que le circuit déplace. Il prend son temps et actionne des
interrupteurs de position sur une partie de sa course.

- Les **vérins** du [schéma fluidique](fluid-and-process.md#fluidique) se déplacent
  d'eux-mêmes : un vérin qu'une source atteint se déplace par les pressions sur son
  piston, aussi vite que ses distributeurs et ses flexibles le permettent
  ([pressions et débits](#pressions-et-débits)). Un vérin sans source sort en une
  seconde tant que la bobine de son distributeur est activée et revient par son
  ressort ou par la seconde bobine. Les interrupteurs de position liés au vérin sont
  actionnés aux extrémités de sa course.
- Les **mouvements du projet** décrivent le reste de l'installation : un chariot,
  une pièce sur un convoyeur, un niveau. *Commande de la simulation › Mouvements ›
  Nouveau mouvement* prend les appareils qui le font avancer et reculer (un moteur
  en marche arrière le fait reculer), le temps de la course et les interrupteurs de
  position avec la partie de la course sur laquelle ils sont actionnés, en pour
  cent : `-BG1 95-100, -BG2 0-5`.
- Le panneau montre où se trouve un mouvement, et son curseur l'y place à la main.
  Le chronogramme trace sa course, et le pointeur sur un vérin lit sa position.

## Pressions et débits

Les schémas fluidiques se calculent avec le circuit : chaque flexible est une ligne
avec une pression, et ce qui relie deux lignes laisse passer un débit qui croît avec
la pression qu'il perd.

- **Sources** : une alimentation en air comprimé, une pompe ou un compresseur
  alimente sa ligne avec la *Pression de service* de l'appareil, sinon avec la
  pression du projet (sans données, 6 bar pour l'air comprimé et 160 bar pour
  l'huile). Une pompe ou un compresseur débite tant que l'appareil qui lui est lié
  fonctionne. Les réservoirs et les silencieux sont à 0 bar, de même qu'un orifice
  d'échappement d'un distributeur auquel rien n'est raccordé.
- **Distributeurs** : les distributeurs 3/2, 4/2 et 5/2 suivent leurs bobines : un
  distributeur à une bobine revient par son ressort, un distributeur à deux bobines
  reste où la dernière l'a mis. Un clapet anti-retour laisse passer dans un sens, un
  réducteur de débit unidirectionnel étrangle un sens, et un régulateur de pression
  ou une unité de conditionnement avec une *Pression de service* la tient derrière
  lui.
- **Débit** : la propriété *Débit* d'un distributeur ou d'un composant est ce qui le
  traverse pour une perte de pression de 1 bar (l'air comprimé en litres normaux par
  minute) ; les flexibles comptent par leur longueur et leur *Diamètre nominal*.
- **Vérins** : *Diamètre du piston*, *Diamètre de la tige de piston* et *Course*
  donnent les forces et le volume à remplir (sans données 32 mm et 100 mm, 50 mm et
  200 mm avec de l'huile). Un vérin se déplace quand les pressions vainquent son
  frottement, et un vérin simple effet revient par son ressort. Un réducteur de
  débit dans sa ligne le ralentit.
- Le pointeur lit la pression et le débit d'un flexible et la vitesse d'un piston,
  le rapport *Simulation : pressions et débits* les liste au repos et après chaque
  scénario, et le rapport *Simulation : valeurs supposées* ce qui n'avait pas de
  données.
- Un mouvement du projet qui porte le nom d'un vérin prend la place de celui que la
  simulation déduit.

## Rapports, contrôles et ligne de commande

- Rapports : *Simulation : tensions et courants* (le circuit au repos et après chaque
  scénario), *Simulation : chute de tension des câbles*, *Simulation : pressions et
  débits*, *Simulation : scénarios* et *Simulation : valeurs supposées*.
- Contrôles : *Scénarios de simulation*, *Programme d'automate de la simulation* et
  *Mouvements de la simulation* font partie du [contrôle du projet](reports-and-checks.md#contrôle-du-projet).
- La [ligne de commande et le serveur MCP](../command-line.md) simulent sans
  fenêtre : `simulate` joue des étapes ou un scénario et répond avec l'état du
  circuit, `simulation_step` avance étape par étape. `set_simulation_scenario`,
  `set_plc_program`, `set_simulation_motion` et `set_simulation_options` écrivent ce
  que le projet garde.
- Les [plugins](../plugins.md#plugins-rust) ajoutent des modèles d'appareils qui
  disent à la simulation ce qu'est un symbole dans le circuit.

```bash
openecraft-cli -p conveyor.oec simulate --steps "press -S3; wait 0.5; expect -M1 forward"
openecraft-cli -p conveyor.oec simulate --scenario "Part ejected"
openecraft-cli -p conveyor.oec export --format simulation_timing --options "scenario=Part ejected" --path timing.svg
```

## Exemples et limites

L'exemple *4 · Convoyeur avec automate et armoire électrique* a des scénarios, un
programme d'automate et une pièce qui avance sur le convoyeur ; *5 · Presse
électropneumatique* déplace ses vérins par leurs distributeurs.

La simulation calcule les états entre les événements de commutation avec des modèles
simples : le courant de démarrage d'un moteur baisse par paliers, les contacts
rebondissent à intervalles réguliers, et un débit est proportionnel à la pression
qu'il perd, l'air comprimé étant pris pour incompressible. Elle laisse de côté la
réactance des câbles et la résistance des fils dans l'armoire, ainsi que les
limiteurs de pression, les accumulateurs et les symboles P&ID. Elle soutient la
conception et ne remplace pas l'essai de l'installation.
