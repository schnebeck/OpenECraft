# Révisions, revue et gestion des modifications

Révisions avec pages verrouillées et modifications marquées, le circuit d'approbation, les points de contrôle avec comparaison et fusion, les commentaires et annotations redline, et les demandes de modification.

## Révisions

Une révision enregistre un instantané de toutes les pages et peut les valider
(verrouiller) ; les pages verrouillées sont en lecture seule. Les modifications depuis
la dernière révision diffusée (symboles, fils, textes, graphiques, cotes, images,
définitions de liaisons et de câbles, pièces en T, régions, pages et leurs propriétés ajoutés / modifiés /
supprimés) sont listées, marquées sur les pages par un triangle de révision et
rapportées dans la *vue d'ensemble des révisions* ; les éléments modifiés nomment les
propriétés modifiées avec l'ancienne et la nouvelle valeur
(`Device tag: -K1 › -K2; Position`).

La commande `revision_changes` (ligne de commande, MCP, l'onglet Plugins) liste les
modifications depuis n'importe quelle révision ou n'importe quel point de contrôle, choisi par
son nom, et pas seulement depuis la dernière révision diffusée : les éléments modifiés de chaque
page et, pour une révision qui garde tout le projet (diffusée par cette version ou une version
ultérieure) et pour un point de contrôle, les appareils, borniers, connecteurs, câbles, articles
et paramètres modifiés, comparés à ce projet.

Le volet *Révisions* choisit comment les modifications sont marquées : *Style de révision*
choisit l'un des styles de révision du projet (*Style intégré* : le seul triangle de révision)
et *Marques depuis* la révision depuis laquelle les modifications sont marquées, dans la liste
des révisions (par défaut *Dernière révision diffusée*). Les pages à l'écran, la vue d'ensemble des
révisions et chaque export suivent ce choix ; la commande `set_revision_marking` règle les deux
en ligne de commande et dans MCP. Un export peut marquer les modifications autrement sans changer
le projet : les exports PDF, SVG, HTML, DXF et DWG prennent un *Style de révision* et des *Marques
depuis* qui leur sont propres (paramètres `style` et `since` ; par défaut *Comme dans le projet*).

Les *Repères de révision* du même volet règlent l'aspect du triangle avec l'indice de révision :
*Afficher* le masque partout (même là où le style de révision en place un), *Couleur propre* lui
donne sa propre couleur au lieu de celle des marques du style et *Taille* sa hauteur (3,8 mm sauf
modification, 1,5 à 20 mm) ; les pages, la vue d'ensemble et les exports suivent, et
`set_revision_marking` prend la même chose avec `marker`, `marker_color` et `marker_size`. Chaque
ligne de la liste des révisions a *Modifier la date, l'auteur et la description*, qui les corrige
aussi pour une révision libérée (son indice et les pages qu'elle conserve restent), et *Supprimer
la révision*, qui retire un brouillon comme une révision libérée après confirmation : les pages
qu'une révision libérée conservait sont perdues, la révision du projet revient à la dernière
libérée restante et les modifications sont marquées depuis celle-ci. Les commandes sont
`edit_revision` et `delete_revision`.

Une modification qui changerait des pages libérées (renommer un appareil ou un câble, un
identifiant de la structure, une cellule d'un tableau, un symbole sur une page, les codes
lettres) n'est pas simplement refusée : l'éditeur indique quelles pages sont libérées et
propose de démarrer la révision suivante. Oui garde l'état des pages libérées (une page
verrouillée sans révision reçoit d'abord son instantané), démarre la révision suivante comme
brouillon, déverrouille uniquement les pages nommées et effectue la modification, le tout en
une seule étape d'annulation ; libérez ensuite de nouveau la révision. Les pages qu'un
sous-projet détient sont verrouillées pour une autre raison et ne sont jamais déverrouillées
ainsi. En ligne de commande et dans MCP, chaque commande qui modifie le projet accepte le
paramètre `start_revision` pour ce oui ; sans lui, le refus nomme les pages et le paramètre.

## Processus de diffusion

Lorsque des approbateurs sont définis (*Données de projet › Révisions… › Circuit
d'approbation* : noms d'utilisateur et nombre d'approbations nécessaires), une nouvelle
révision commence comme brouillon, est soumise à la revue, approuvée ou rejetée par
les approbateurs (avec enregistrement de l'utilisateur, de la date et d'une note) et
diffusée une fois approuvée. Les pages modifiées de quelque manière que ce soit après
la soumission bloquent la diffusion jusqu'à ce que la révision soit soumise de nouveau
(les approbations antérieures deviennent caduques).

## Points de contrôle et comparaison / fusion

Une révision diffusée garde le projet entier tel qu'il était à sa diffusion (pages, appareils,
articles, câbles, implantation d'armoire, paramètres). Un point de contrôle le garde aussi sans
rien diffuser : il figure avec les révisions, mais ne verrouille aucune page et ne prend aucun
indice de révision. *Données de projet › Comparer et points de contrôle…* crée et supprime les
points de contrôle et compare le projet à une révision, à un point de contrôle ou à un autre
fichier de projet : pages ajoutées / supprimées / modifiées (avec les éléments modifiés),
appareils, articles, potentiels, câbles, faisceaux, armoires, borniers, connecteurs, cartes
API et sections de paramètres. Les différences sélectionnées sont reprises. Un projet d'une
version antérieure est converti à l'ouverture : la référence qu'une diffusion a enregistrée
devient le projet de sa révision, une référence enregistrée à la main un point de contrôle. En
ligne de commande et dans MCP, la commande `checkpoint` crée un point de contrôle et, avec
`discard`, le supprime.

Les commandes `compare_projects` et `verify_incoming` (ligne de commande, MCP, l'onglet
Plugins ; le paramètre `revision` désigne une révision ou un point de contrôle, `baseline` est
son ancien nom) listent les modifications objet par objet, par l'identifiant de chaque objet :
ajoutés, supprimés, modifiés et déplacés, avec chaque propriété modifiée et son ancienne et
sa nouvelle valeur ; un appareil renommé est modifié, non supprimé et ajouté.
`verify_incoming` vérifie un projet entrant par rapport à une référence (une révision, un
point de contrôle ou un autre projet) sans modifier ni l'un ni l'autre : ses modifications, le
contrôle des données, les constats des contrôles que la référence n'a pas et les règles de
planification enfreintes.

## Revue : commentaires et annotations redline

Des commentaires à une position de page avec état (ouvert, en
cours, résolu, rejeté), auteur, date et réponses ; des annotations redline (à
modifier) et greenline (modifié tel que construit) sous forme de ligne, rectangle,
nuage de révision ou texte. Ils sont dessinés sur un calque propre (affiché à l'écran,
absent des exports), listés dans l'onglet *Révision* du navigateur et peuvent être
ajoutés aux pages validées et aux pages qu'un autre utilisateur a verrouillées. Sur le
serveur de projets, ils sont fusionnés enregistrement par enregistrement, sans verrous.
Les **commentaires PDF** qu'un relecteur a faits dans un export PDF (Acrobat ou une
autre visionneuse : notes, zones de texte, surlignages, formes, réponses) sont importés
dans le calque de revue (*Révision › Importer des commentaires PDF…*, commande
`import_pdf_comments`) ; les rectangles et les lignes deviennent aussi des annotations
redline, les commentaires déjà importés sont ignorés.

Le nom des commentaires, réponses, annotations, approbations et nouvelles révisions, qui
est aussi le nom comparé aux approbateurs, est un nom que le serveur de projets connaît
(l'utilisateur du projet partagé ouvert, même si la connexion a expiré,
l'appelant qu'un serveur derrière Cloudflare Access nomme, l'utilisateur connecté, un
nom d'utilisateur saisi pour le serveur) ; sans lui, le nom de *Paramètres › Général*
(aussi le créateur d'un nouveau projet), sinon le nom du compte de cet ordinateur ou le
créateur du projet. Un nom défini là change le nom avec lequel les approbations sont
vérifiées.

## Demandes de modification

Des demandes venant de l'intérieur ou de l'extérieur du projet (numéro, titre,
description, demandeur, origine, priorité, état, pages et appareils concernés,
révision de mise en oeuvre) avec des commentaires liés (*Données de projet › Demandes
de modification…*). Échange avec d'autres systèmes en CSV
(`Number;Title;Description;Requester;Origin;Date;Priority;
Status;Pages;Devices;Revision`) ou JSON ; l'import met à jour les demandes dont le
numéro est connu.
