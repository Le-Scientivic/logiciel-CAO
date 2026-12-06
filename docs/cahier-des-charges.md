# Cahier des charges — Logiciel de conception fonctionnelle

> Statut : v1.0 (réécriture MOC — « maquette opérationnelle de concept »).
> Pivot de périmètre : plus de modes séparés. **Un seul projet** regroupe tous les domaines (programmation, électronique, mécanique...). L'application egui précédente (page des modes, éditeur électronique) est archivée sur la branche `archive/appli-modes-pre-moc`.

## 1. Présentation

### 1.1 Vision

Le projet vise un logiciel **open source** fondé sur un paradigme de **conception fonctionnelle** : on ne commence pas par la géométrie ou le code, mais par la décomposition descendante de ce que le système doit *faire* (analyse fonctionnelle A0), puis chaque bulle descend progressivement vers sa réalisation — qui peut être **du code**, un montage électronique, un mécanisme...

Deux principes différencient le logiciel :

1. **L'historique est un citoyen de première classe.** Le fichier de projet *est* l'historique : il enregistre toutes les actions de tous les utilisateurs, sous forme de texte lisible. La collaboration (fusion des modifications) et la compression de l'historique sont des opérations natives.
2. **Tout est un tableau blanc navigable.** Chaque bulle peut contenir un niveau de détail inférieur dans lequel on « entre » en double-cliquant.

### 1.2 Objectifs (MOC)

- Un **éditeur de diagrammes A0** complet : bulles, paramètres, points de connexion typés, câbles routables.
- Une **bibliothèque de bulles** au niveau de l'application, réutilisable entre projets, avec système de dépendances.
- Un bouton **Run** : exécution des **codes bash** enregistrés dans les bulles, dans un conteneur Docker, avec récupération et affichage des sorties.
- Pérennité des fichiers : format texte documenté, rejeu déterministe.

### 1.3 Non-objectifs (MOC)

- Pas d'éditeur de schéma cinématique ni de schéma électronique dédié : **trop tôt**. Les bulles A0 restent l'unique brique visuelle ; les domaines spécialisés reviendront par la suite, sur ce socle.
- Pas de visualiseur 3D ni de manipulation directe d'objets 3D (perspectives, pas des livrables MOC).
- Pas de collaboration temps réel : la collaboration reste asynchrone, type git (fusion sémantique du journal — déjà implémentée dans le cœur).
- Pas de mode séparé : l'application ouvre directement sur le choix du projet.

## 2. Architecture fonctionnelle générale

### 2.1 Écran de départ

Au lancement : **sélection ou création du projet** (pas de page de modes). Le projet contient tout : analyse A0, code, et à terme tout autre domaine.

### 2.2 Socle

| Brique | Rôle | État |
|---|---|---|
| **Historique collaboratif** | Journal d'actions intégré au fichier, fusion, compaction (§3) | Implémenté et testé (`cao-journal`, `cao-history`) |
| **Tableau blanc** | Canevas pan/zoom, bulles, navigation par niveaux | À reconstruire sur la base de l'existant archivé |
| **Points de connexion + câbles** | Interconnexions typées entre bulles (§4.2, §4.3) | À construire |
| **Bibliothèque applicative** | Volet de bulles réutilisables, fonctions, dépendances (§4.5) | Implémenté et testé (`cao-biblio`) |
| **Exécution** | Run des codes bash en conteneur Docker, sorties (§4.6) | Implémenté et testé (`cao-run`, image embarquée) |
| **Import de données externes** | Intégration de fichiers venant d'autres outils | Différé (hors MOC) |

Séparation stricte **cœur / UI** maintenue : le cœur (modèle, journal, fusion, compaction — Rust, sans dépendance UI) reste testable sans affichage.

## 3. Système d'historique collaboratif — INCHANGÉ

> Le cœur existant est conservé tel quel : format `fmlog`, rejeu déterministe, transactions, fusion sémantique par blocs, compaction avec marque de convergence. Voir `spec-journal.md` pour le détail. Le §3 des versions précédentes reste de référence ; cette section en est le résumé.

- Le fichier de projet contient l'**historique intégral** des actions, en **texte lisible** (`auteur@estampille[#transaction] action(entrées):(sorties);`).
- Le modèle est reconstruit par **rejeu** du journal (déterminisme testé).
- **Fusion** : entrelacement par préfixe commun, blocs déplaçables et retirable avec revalidation par rejeu, conflits décrits et résolus manuellement.
- **Compaction** : manuelle, supprime actions annulées et objets supprimés, produit une marque de convergence.
- **Synchronisation** : transport git, fusion sémantique faite par l'application (à brancher en phase dédiée).
- **Annuler / rétablir (Ctrl+Z / Ctrl+Y)** : la dernière transaction (unité regroupée du journal) quitte le journal pour une **pile d'annulation** en mémoire — le « fichier temporaire » de l'utilisateur ; Ctrl+Y la remet à la fin du journal, dans l'ordre d'origine. Le modèle est **rejoué** sans ces entrées (aucune action inverse à écrire). Refusé si le rejeu échoue (ex. annuler la création de la racine) : le journal est restitué. Une nouvelle manipulation ou une compaction **vide la pile** ; le fichier projet n'est touché qu'à l'enregistrement (Ctrl+S).

Les nouvelles fonctionnalités MOC (points de connexion, câbles, paramètres libres, code bash) s'expriment **comme des actions et des champs du journal** : elles héritent gratuitement de la fusion et de la compaction.

## 4. Fonctionnel MOC

### 4.1 Bulles A0 (base inchangée, enrichie)

L'utilisateur travaille sur un **tableau blanc** (pan/zoom). Les éléments sont des **bulles rectangulaires** :

```
┌────────────────────────────────────┐
│ C1: alimentation en énergie        │  ← contraintes (au-dessus)
│ C2: configuration                  │
│ C3: réglage                        │
│ C4: exploitation                   │
├────────────────────────────────────┤
│         ACTION RÉALISÉE             │  ← au centre : ce que fait l'objet
├────────────────────────────────────┤
│ code bash début / code bash fin    │  ← édités dans l'inspecteur
└────────────────────────────────────┘
```

- **Paramètres de base** (toutes les bulles) : action, contrainte d'alimentation en énergie, de configuration, de réglage, d'exploitation.
- **Paramètres libres** : l'utilisateur peut **ajouter** des paramètres (nom/valeur) à une bulle.
- **Code bash début** et **code bash fin** : deux blocs de texte bash par bulle, exécutés par le Run (§4.6).
- **Bouton « Ajouter une bulle »** : pose une bulle de base (paramètres A0). Les bulles de bibliothèque (§4.5) s'ajoutent par le volet.
- **Toutes les bulles dérivent** de la bulle A0 de base (directement, ou via des bulles de bibliothèque dérivées elles-mêmes de la base).

Interactions (inchangées, validées) : clic = sélectionner (édition dans l'inspecteur) ; double-clic = entrer (nouveau tableau blanc enfant) ; double-clic sur le fond = créer ; clic + glisser = déplacer ; fil d'Ariane pour remonter ; variantes (‹ › compteur) conservées.

### 4.2 Points de connexion (ports)

Les bulles ne se connectent plus par un outil « connecter » global : la connexion passe par des **points de connexion** affichés **sur le tableau blanc, comme les bulles** : chaque point a une **position propre**, se déplace à la souris et ne suit pas la vue (les futures liaisons restent stables quand on pan/zoome).

- Un point a un **sens** : entrée ou sortie.
- Un point a un **nom** **unique dans sa bulle** et un **type** libre défini par l'utilisateur : `tension`, `integer`, `energieMeca`, ... (texte arbitraire). Le **nom** désigne le point pour les programmes du Run (`cao-entree`, `cao-ecrire-sortie`) ; le **type** reste la clé des câbles. Deux entrées peuvent partager le même type avec des noms distincts ; un nom laissé vide retombe sur le type, suffixé si besoin (`tension 2`, `tension 3`, ...). L'étiquette affichée est « nom : type » (ou l'un des deux s'ils coïncident).
- **Ordre gauche/droite garanti** : sur un plateau, une sortie ne peut pas être déplacée à gauche d'une entrée, ni une entrée à droite d'une sortie (le déplacement est **borné**, marge minimale) — les entrées restent à gauche, les sorties à droite.
- **Vue externe** : les points d'une bulle s'affichent aussi **sur ses bords** (petites pastilles, entrées à gauche, sorties à droite) quand on regarde la bulle depuis le niveau supérieur — le **type** s'étiquette à l'**extérieur** de la bulle, le **nom** à l'**intérieur** (une seule étiquette s'ils coïncident).
- **Deux chemins de création/suppression** : (1) l'**outil** de la barre d'outils — « ← Point d'entrée » / « Point de sortie → » + type + nom (facultatif), chaque clic sur le tableau place un point du plateau regardé ; dans la **vue initiale**, il appartient à un objet **environnement**, invisible, qui porte les interactions du système avec le monde extérieur ; (2) l'**inspecteur de la bulle** — section « Points de connexion » : liste (nom et type éditables, suppression), formulaire sens + type + nom. Le point créé ainsi appartient à la bulle, avec une position par défaut (entrées à gauche, sorties à droite du plateau intérieur). Le **renommage** (nom unique dans la bulle) passe par le même champ.
- Affichage : les **entrées à gauche** de la bulle, les **sorties à droite**.
- **Dans le tableau enfant** : les points du plateau regardé vivent avec ce plateau ; à l'intérieur d'une bulle, on retrouve les points créés dans cette vue, aux positions choisies. Les câbles (§4.3) relieront les sous-bulles à ces points comme à n'importe quel autre point.
- **Sens effectif inversé** pour les points **rapportés** : vu depuis l'intérieur d'une bulle, l'entrée de la bulle est une **source** (c'est la sortie de ce qui la relie) et sa sortie un **puits**. Le tracé d'un câble peut donc partir de l'entrée de la bulle regardée vers l'entrée d'une sous-bulle, et aboutir d'une sortie de sous-bulle à la sortie de la bulle. Les pastilles des sous-bulles gardent leur sens ; à la vue initiale, les points de l'**environnement** gardent aussi le leur (convention A0 : une sortie de l'environnement alimente le système, une entrée de l'environnement reçoit ses produits).

### 4.3 Câbles routables (traits à nœuds)

La connexion se dessine avec un **outil de tracé** :

1. Cliquer un point de connexion **sortie**, puis un point **entrée** (du même type — sinon refusé).
2. Le câble peut passer par des **nœuds intermédiaires** en nombre libre, posés pendant le tracé : on fait passer le trait là où on veut.
3. Entre deux nœuds consécutifs, le segment est soit **droit**, soit **courbé**.
4. Un **outil « type de segment »** permet, en sélectionnant un segment, de basculer droit ↔ courbé.
5. **Courbé** = spline dont les extrémités sont **tangentes au segment adjacent** au nœud partagé (continuité de tangente de part et d'autre du nœud).
6. Un nœud qui est un **point de connexion** est traité comme un segment **horizontal** (la tangence part à l'horizontale).

### 4.4 Variantes (transverse, conservées)

Deux flèches de navigation ‹ ›, un titre, un compteur « 1/8 » — par niveau de décomposition. Socle existant conservé.

### 4.5 Bibliothèque de bulles (niveau application)

Une **bibliothèque** de bulles, accessible par un **volet** latéral, **au niveau de l'application** (pas du projet) : un même type de bulle est réutilisable dans différents projets.

- **Enregistrement** : une bulle peut être enregistrée dans la bibliothèque. On enregistre : les paramètres de base, les nouveaux paramètres, le code bash début et de fin, et **les bulles contenues** (toute la sous-structure). Les **points d'entrée** de la bulle sont les **paramètres** de la fonction, ses points de **sortie** ses **retours**. Les **câbles du plateau de la bulle** (entre ses points et ceux de ses sous-bulles, avec leurs nœuds et segments courbés) suivent : ils sont **adressés** (index du point, index de la sous-bulle, dans l'ordre du journal) pour être recréés à l'insertion. Un fichier JSON par fonction, dans `~/.cao/bibliotheque/` (dossier configurable) ; la **version** s'incrémente à chaque ré-enregistrement du même nom.
- **Représentation en fonctions** : une bulle de bibliothèque devient une **fonction** du fichier projet :
  - le fichier bibliothèque contient : le nom de la fonction, ses paramètres, ce qu'elle retourne, puis **l'assemblage des fonctions nécessaires** pour créer la bulle ;
  - si cette fonction apparaît dans le fichier du projet, l'application va chercher dans la bibliothèque pour effectuer ces fonctions.
- **Dépendances** : le projet **importe** les composants de bibliothèque qu'il utilise. Si une bulle de bibliothèque utilise elle-même d'autres bulles de bibliothèque, les **dépendances transitives** sont importées aussi (fermeture transitive, modèle « package.json / npm » éprouvé par Node-RED). Concrètement :
  - une sous-bulle insérée depuis la bibliothèque porte les marqueurs internes **`~fonction`** (nom) et **`~version`** ; lors d'un nouvel enregistrement, elle est sauvée comme **appel** (surcharges locales seulement — sa structure vit dans la bibliothèque) ;
  - le **manifeste `bibliotheque.json`**, à côté du journal du projet, note les imports (union par fonction, version maximale) ;
  - les **cycles** de dépendances sont refusés.
- **Insertion** : depuis le volet, insérer une bulle de bibliothèque instancie sa structure (sous-bulles, ports, codes, paramètres) dans le projet — **par les actions habituelles du journal** (spec-journal §7 : la bibliothèque n'entre jamais dans le journal). La bulle racine porte le nom de la fonction.

### 4.6 Exécution des programmes (Run)

- Un bouton **Run** exécute les codes enregistrés dans les bulles **de la bulle visionnée** (les enfants du plateau courant), dans l'ordre.
- **Flux d'exécution** :
  1. l'application écrit les programmes (code début et code fin de chaque bulle enfant, dans l'ordre du plateau) dans un **fichier texte** — chaque bulle est marquée par une borne `#CAO bulle <ref> <nom>` ;
  2. elle écrit aussi les **données des bulles** (`bulles.txt` : `PROJET`, `BULLE <ref>`, `NOM`, `POINT <sens> <nom> <type>`, `CHAMP <nom>=<valeur>` — l'ordre des `BULLE` est l'ordre du programme) et les **câbles du plateau** (`liaisons.txt` : `LIAISON <ref source> <nom source> <ref cible> <nom cible>`, les noms étant ceux des points) ;
  3. elle crée un **conteneur Docker** et y monte le dossier de run ;
  4. un **runner** (script bash de l'image) **lit le programme ligne par ligne en re-ouvrant le fichier** (curseur d'octets) et l'exécute ; une borne change la bulle courante (`CAO_BULLE_COURANTE`) ;
  5. avant lancement, l'application expose en **variables d'environnement Docker** les chemins utiles — le runner et les programmes s'en servent ;
  6. les **sorties** sont écrites dans **`sorties.out`** : une ligne `numero|ref|texte` par sortie (l'info affichée sous la bulle) — via l'utilitaire `cao-ecrire-sortie` ; les **valeurs des points de sortie** dans **`valeurs.out`** (`ref|nom|valeur`) ; les **lignes en échec** (code non nul) dans `erreurs.out` (`ref|code|ligne`) ;
  7. l'application relit ces fichiers et **affiche la sortie sous la bulle** concernée, les erreurs en rouge.
- **Programmes utilitaires de l'image** (le chaînage passe par les **câbles** : un point y est désigné par son **nom**, unique dans sa bulle — passé **entre guillemets** pour admettre les espaces) :
  - `cao-ecrire-sortie "info"` : l'info **s'affiche sous la bulle** lors du Run ;
  - `cao-ecrire-sortie "valeur" "<nom de sortie>"` : l'info s'affiche **et** la valeur est **transmise par le point de sortie nommé** (qui doit exister sur la bulle) ;
  - `cao-entree "<nom d'entrée>"` : **renvoie la valeur reçue sur le point d'entrée nommé** — la valeur écrite par la bulle reliée par le câble, via son point de sortie du même nom ;
  - `cao-bulle [moi|precedente|prochaine]` : **renvoie la référence** de la bulle courante (défaut), de la précédente ou de la suivante, dans l'ordre du programme ;
  - `cao-parametres [ref]` : **renvoie tous les paramètres** (champs de base + libres) d'une bulle, une ligne `nom=valeur` par paramètre (défaut : la bulle courante) ;
  - `cao-parametres "<nom>" [ref]` : **renvoie la valeur** du paramètre nommé (nom entre guillemets — il peut contenir des espaces) — combiné : `cao-parametres "tension" $(cao-bulle precedente)`.
- **Scripts auto-modifiants** : certaines lignes peuvent modifier le fichier programme lui-même. Bash bufferise ses lectures de façon non fiable (comportement dépendant de la version — recherches Unix.SE/SO) ; le runner contourne cela en relisant le fichier à chaque ligne (curseur d'octets), sans dépendre du buffer de bash.
- **Variables d'environnement** : un bouton, à côté de l'éditeur de code, les affiche — les utilitaires en **menus dépliants**, une entrée par forme d'appel avec sa description ; **cliquer une entrée la copie dans le presse-papiers** (à coller dans l'éditeur de code). Pour `cao-ecrire-sortie` et `cao-entree`, une entrée **par point existant de la bulle sélectionnée**, avec son nom (ex. `cao-ecrire-sortie "valeur" "pression de travail"` si la bulle a une sortie nommée ainsi) ; pour `cao-parametres`, une entrée **par paramètre libre** (ex. `cao-parametres "valeur constante"`). MOC : `CAO_PROGRAMME` (fichier programme), `CAO_SORTIES` (`sorties.out`), `CAO_VALEURS` (`valeurs.out`), `CAO_LIAISONS` (`liaisons.txt`), `CAO_ERREURS` (`erreurs.out`), `CAO_BULLES` (`bulles.txt`), `CAO_PROJET` (nom du projet), `CAO_BULLE_COURANTE` (bulle en cours d'exécution, mise à jour par le runner).
- **Image Docker** : embarquée dans l'application (crate `cao-run`), matérialisée dans `~/.cao/runner/` et reconstruite à chaque Run (cache Docker) — image `cao-runner`, base `debian:bookworm-slim`, **aucune dépendance externe** (les utilitaires lisent `bulles.txt` en awk, pas de jq). Le dossier de run vit dans `<projet>/.cao-run/`.
- Références étudiées : Jupyter (sorties numérotées liées à la cellule — même modèle que `sorties.out`), Node-RED (exécution de fonctions dans un runtime), moteurs de workflow (fichiers d'artefacts/outputs). Détail dans `choix-technologiques.md` §7.

## 5. Import et intégration de données

Différé (hors MOC) : import externe de fichiers, intégration de résultats de simulation. Le socle (journal, champs) prévoit déjà les points d'extension.

## 6. Exigences non fonctionnelles

| # | Exigence |
|---|---|
| NF-1 | Vocation **open source** ; le projet reste **privé, sans licence** pendant le développement — licence à choisir avant publication |
| NF-2 | Cible desktop prioritaire : **Linux** (Wayland/X11) ; architecture prête pour un backend serveur |
| NF-3 | **Séparation stricte cœur / UI** : le cœur est testable sans UI ni affichage |
| NF-4 | **Un seul projet, pas de modes** : les domaines cohabitent dans le projet ; l'ajout d'un domaine ne doit pas modifier le socle |
| NF-5 | Format de fichier **documenté** et versionné (en-tête `fmlog`) |
| NF-6 | Rejeu déterministe (testé automatiquement) |
| NF-7 | 100 000 actions rejouées en moins d'une seconde |
| NF-8 | Interface traduisible (v0 : français) |
| NF-9 | **Docker requis côté poste** pour le Run (prévenir proprement s'il est absent) |

## 7. Glossaire

- **A0 / A-0** : analyse fonctionnelle descendante (SADT/APTE) : bulles-fonctions, points de connexion entrées/sorties, décomposition en sous-diagrammes.
- **Bulle** : élément du diagramme A0 ; peut contenir des sous-bulles, des paramètres, du code bash.
- **Point de connexion (port)** : entrée ou sortie typée d'une bulle.
- **Câble** : liaison dessinée entre deux points de connexion, passant par des nœuds intermédiaires ; segments droits ou courbes (spline tangente).
- **Nœud** : point intermédiaire d'un câble (ou extrémité = point de connexion).
- **Bibliothèque** : ensemble de bulles enregistrées au niveau application, représentées en fonctions avec dépendances.
- **Journal** : fichier texte d'actions, historique du projet (`fmlog`).
- **Action** : `action(entrées):(sorties);` — transaction : groupe d'actions d'une même manipulation.
- **Compaction** : réécriture manuelle du journal (actions annulées, objets supprimés).
- **Variante** : solution alternative navigable d'un même élément.
- **MOC** : maquette opérationnelle de concept — itération actuelle.

## 8. Questions ouvertes

1. **Licence** : privé sans licence tant que non publié (GPL-3.0 vs MIT/Apache-2.0 avant publication).
2. **Nom du projet** : « logiciel-CAO » est un nom de dépôt.
3. Actions v2 du journal : points de connexion, câbles, nœuds, segments (à figer dans `spec-journal.md` §7 avant implémentation).
4. **Format du fichier bibliothèque** : JSON ? YAML ? (recherche §choix-technologiques).
5. **Image Docker de base** : quelle image pour le MOC (bash minimal) ; où vit le runner (entrypoint de l'image vs volume).
6. Récupération des **sorties temps réel** (flux) vs lecture en fin d'exécution.
