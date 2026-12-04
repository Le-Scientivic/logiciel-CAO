# Cahier des charges — Logiciel de CAO fonctionnelle

> Statut : v0.1 (document vivant, à préciser au fil du développement)
> Périmètre initial : mode **Modélisation 3D**. Les autres modes (programmation, etc.) sont hors périmètre pour l'instant mais doivent rester possibles grâce au socle commun.

## 1. Présentation

### 1.1 Vision

Le projet vise un logiciel de CAO **open source** fondé sur un paradigme de **conception fonctionnelle** : on ne commence pas par la géométrie, mais par la décomposition descendante de ce que le produit doit *faire* (analyse fonctionnelle), puis on descend progressivement vers la réalisation physique (schémas cinématiques, puis modèle 3D).

Deux principes différencient le logiciel :

1. **L'historique est un citoyen de première classe.** Le fichier de projet *est* l'historique : il enregistre toutes les actions de tous les utilisateurs, sous forme de texte lisible. La collaboration (fusion des modifications) et la compression de l'historique sont des opérations natives, pas des surcouches.
2. **Tout est un tableau blanc navigable.** Chaque élément (fonction, joint, objet...) peut contenir un niveau de détail inférieur dans lequel on « entre » en cliquant.

### 1.2 Objectifs

- Fournir un outil complet d'analyse fonctionnelle descendante (diagrammes A-0/A0), de conception cinématique et de modélisation 3D.
- Permettre le travail multi-utilisateurs asynchrone sur un même projet, sur le modèle « dépôt distant + push/pull » de git.
- Garantir la pérennité des fichiers : format texte, documentation publique, pas de dépendance à un format binaire opaque.
- Constituer un socle commun (historique, visualisation, intégration de données) sur lequel greffer d'autres modes plus tard.

### 1.3 Non-objectifs (v0)

- La modification directe d'objets 3D (booleans, calepinage, etc.) est explicitement **différée** : on commence par l'analyse fonctionnelle, les schémas cinématiques et la visualisation 3D.
- Le travail collaboratif *temps réel* (crayons partagés type Google Docs) n'est pas visé : la collaboration est asynchrone, type git.
- La simulation est citée comme intégration long terme, pas comme livrable initial.

## 2. Architecture fonctionnelle générale

### 2.1 Écran de départ

Au lancement, l'application affiche une **page d'accueil de sélection de mode**. Chaque mode (aujourd'hui : Modélisation 3D ; demain : programmation, etc.) est un module de même nature branché sur le socle.

### 2.2 Socle commun à tous les modes

Tout mode est bâti sur la même base :

| Brique | Rôle |
|---|---|
| **Système d'historique collaboratif** | Journal d'actions intégré au fichier, fusion multi-utilisateurs, compaction manuelle (voir §3) |
| **Modules de visualisation** | Visualiseurs spécialisés par mode (voir §4) |
| **Import de données externes** | Intégration de fichiers venant d'autres outils |
| **Intégration « interne »** | Utilisation des résultats d'un autre programme dirigé par l'application (ex. résultats de simulation), alimentant le projet |

L'architecture technique doit séparer strictement **le cœur** (modèle de données, historique, fusion, import — en Rust, sans aucune dépendance UI) et **l'interface** (voir `choix-technologiques.md`). Le cœur doit pouvoir tourner un jour sur un serveur avec une UI distante.

## 3. Système d'historique collaboratif

### 3.1 Principe

- Le fichier de projet **contient l'historique intégral** des modifications, par tous les utilisateurs.
- Le fichier est en **texte lisible**. L'espace disque n'est pas un critère ; la lisibilité et l'auditabilité priment.
- Le modèle de conception est reconstruit en **rejouant** le journal des actions (rejeu déterministe).

### 3.2 Format du journal d'actions

Chaque action élémentaire est une entrée de la forme :

```
action(entrée1)(entrée2)(entrée...):(sortie1)(sortie2)(sortie...);
```

Exemple :

```
creerObjet(refObjetLeContenant):(refObjetCréé);
```

Sémantique : une action consomme des **entrées** (références vers des objets existants, valeurs littérales) et produit des **sorties** (en général des références vers les objets créés ou modifiés). Les références d'objets sont des identifiants uniques, jamais réutilisés.

Proposition d'en-tête et de métadonnées (v0, à affiner) :

```
fmlog v1
# Format : [auteur] [estampille] action(entrées):(sorties);
alice@2025-06-01T10:00:00Z creerObjet(racine):(bulle-1);
alice@2025-06-01T10:02:11Z creerObjet(bulle-1):(objet-2);
bob@2025-06-01T11:15:47Z renommer(objet-2)("Vérin primaire"):();
```

Règles :

- Une entrée du journal par ligne, terminée par `;`.
- L'encodage est UTF-8. Les valeurs littérales sont entre guillemets doubles (`"..."`), avec échappement des guillemets.
- Les actions qui vont *par paquet* (une manipulation utilisateur peut générer plusieurs actions) peuvent être regroupées en une **transaction** avec identifiant, pour servir d'unité lors des fusions.

Le catalogue précis des actions (créer, renommer, déplacer, relier, définir une variante, etc.) sera spécifié dans `docs/spec-journal.md` (à écrire en phase 0 du projet, voir roadmap).

### 3.3 Fusion multi-utilisateurs (merge)

Scénario : Alice et Bob partent du même état, modifient chacun de leur côté, puis synchronisent.

- Le **merge est une opération de premier niveau**, exécutée par l'application après un pull.
- Fusionner = **entrelacer les deux journaux** en respectant les dépendances entre actions (une action qui consomme une référence produite par une autre doit venir après elle), pas simplement concaténer.
- Après fusion, l'utilisateur doit pouvoir **placer les blocs de modification à différents endroits** du journal (réordonnancement manuel), le système revalidant le rejeu à chaque déplacement.
- **Conflit** : deux actions incompatibles touchant le même objet (ex. deux renommages différents). L'application signale le conflit et propose de choisir/résoudre manuellement.
- Le but est un comportement « à la git » : merge fréquent, résolution locale assistée.

### 3.4 Compaction (« compression »)

- Déclenchée **manuellement** par l'utilisateur via un bouton, quand les collaborateurs ont arrêté de modifier (en pratique : quand tout le monde a poussé).
- La compaction **réécrit le journal** en supprimant :
  - les actions qui s'annulent ou s'écrasent (création puis suppression d'un objet, modifications écrasées) ;
  - les objets supprimés.
- La compaction produit un **point de convergence** (« racine ») : les fusions suivantes se font par rapport au journal compacté. Le projet doit refuser ou avertir si une fusion arrive avec un historique antérieur à la compaction.
- La compaction n'est **jamais automatique** : l'utilisateur décide.

### 3.5 Synchronisation type git

- Un projet est synchronisable avec un **dépôt distant** ; on y **envoie et récupère les modifications** (push/pull), sur le modèle de git.
- v1 : utiliser git comme transport (le dossier projet est un dépôt git ; le journal est versionné dedans) ; le merge sémantique des actions est fait par notre application, pas par git.
- Long terme : protocole natif optionnel, mais le modèle mental reste « dépôt distant + push/pull + merge ».

## 4. Mode « Modélisation 3D » (périmètre initial)

Démarche générale : **du haut scope vers le bas** (comme les diagrammes A0). Trois visualiseurs sont nécessaires :

1. **Diagramme A0** (analyse fonctionnelle descendante) ;
2. **Diagramme cinématique en 3D** ;
3. **Modèle 3D**.

### 4.1 Diagramme A0

L'utilisateur dispose d'un **tableau blanc** (canevas libre, pan/zoom). Il y crée des **objets**, représentés par des bulles rectangulaires.

Structure d'une bulle :

```
┌────────────────────────────────────┐
│ C1: alimentation en énergie        │  ← contraintes (au-dessus)
│ C2: configuration                  │
│ C3: réglage                        │
│ C4: exploitation                   │
├────────────────────────────────────┤
│         ACTION RÉALISÉE             │  ← au centre : ce que fait l'objet
├────────────────────────────────────┤
│ Élément réalisateur : [+ Ajouter]   │  ← en bas : ce qui réalise la fonction
│ Entrées ●●●           Sorties ●●●   │  ← flèches gauche / droite
└────────────────────────────────────┘
```

Champs de la bulle :

- **Contraintes** (écrites au-dessus de l'action) :
  - contrainte d'alimentation en énergie ;
  - contrainte de configuration ;
  - contrainte de réglage ;
  - contrainte d'exploitation.
- **Action** (à l'intérieur) : la fonction que l'objet réalise.
- **Élément qui réalise la fonction** (en bas) : peut être un autre objet — pas forcément du diagramme A0 : un objet de CAO, un objet représentant un humain, etc.
- **Entrées** (à gauche) et **sorties** (à droite) : plusieurs flèches possibles. Des flèches de **même type** peuvent être reliées entre bulles.

Interactions (règles d'ergonomie à respecter strictement) :

| Geste | Effet |
|---|---|
| Clic sur un élément | **Sélectionner** : l'élément s'affiche dans l'inspecteur, où ses champs se modifient |
| Clic sur le bouton « élément réalisateur » d'une bulle | **Entrer dans l'élément réalisateur** |
| Double-clic sur un élément | **Entrer dedans** : ouvre un nouveau tableau blanc au niveau inférieur |
| Double-clic sur le fond | **Créer** un élément à cet endroit |
| Clic + glisser un élément | **Déplacer** l'élément |
| Clic + glisser le fond / molette | Déplacer la vue (pan) / zoomer |

> Décision ergonomique (v0.2) : la sélection par simple clic et l'entrée par double-clic remplacent la proposition initiale « Maj+clic = édition, Maj+clic maintenu = déplacement », jugée moins naturelle à l'usage.

Navigation entre niveaux : entrer dans un objet affiche son contenu propre (autre tableau blanc) ; l'utilisateur doit pouvoir revenir au niveau supérieur.

### 4.2 Champ « élément qui réalise la fonction »

Dans ce champ, un bouton **`+`** permet de créer un nouvel élément, de plusieurs types possibles. Le premier type implémenté : le **schéma cinématique**.

> Décision (v0.3) : l'élément réalisateur **vit à l'intérieur de la bulle** mais n'en fait pas partie de la décomposition — il est masqué du tableau intérieur et présenté comme un **bouton en bas de la bulle** ; un clic sur ce bouton entre dans l'élément. À ce stade, le type proposé par `+` est l'« objet de CAO » abstrait.

### 4.3 Schéma cinématique

Un schéma cinématique se compose de **joints** (liaisons) que l'on relie entre eux.

- **Cliquer sur un joint** : on **entre dedans** (même principe que l'A0). Exemple : un appui plan peut être réalisé par 3 appuis ponctuels.
- Si on entre dans un joint dont le contenu est **vide**, l'application propose un choix :
  1. créer un **sous-schéma cinématique** ;
  2. créer une **représentation 3D de l'objet** qui réalise ce joint.
- Dans un schéma cinématique de niveau inférieur :
  - des **traits** représentent les pièces à interfacer ;
  - on crée des **points entre ces traits** pour réaliser la liaison ;
  - le schéma cinématique a une **notion de distance** (échelle métrique).

### 4.4 Variantes (fonctionnalité transverse)

Un même besoin (réaliser un joint, décomposer une fonction...) peut admettre **plusieurs solutions**. Chaque éditeur concerné (schéma cinématique, A0, et à terme les autres) offre :

- deux **flèches de navigation** (une à gauche, une à droite) pour parcourir et **créer des variantes** ;
- un champ **titre** par variante ;
- un **compteur** du type « Schéma 1/8 ».

Cette fonctionnalité doit être conçue une seule fois dans le socle et réutilisée par tous les visualiseurs.

### 4.5 Visualiseur 3D

- Le diagramme cinématique doit pouvoir être visualisé **en 3D**.
- Les joints peuvent être réalisés par une **représentation 3D** (créée depuis un joint vide, §4.3).
- La manipulation directe d'objets 3D (édition géométrique) est hors périmètre v0 : elle fera l'objet d'un complément de cahier des charges.

### 4.6 Mode « Électronique »

Le mode Électronique partage le début avec les autres modes : l'**analyse fonctionnelle A0** (§4.1, mêmes bulles et interactions). À la place du schéma cinématique, l'élément réalisateur d'une bulle peut être un **schéma électronique**.

- **Barre de sélection de composant** : les types de composants du projet sont proposés dans une liste (barre d'outils du schéma) ; si le composant n'existe pas, on le **crée** (panneau « Composants » : nom, nombre d'entrées, nombre de sorties, fiche technique facultative).
- **Composants à broches** : chaque type a des **entrées et sorties particulières** (broches `E1…En` à gauche, `S1…Sm` à droite avant rotation).
- **Rotation** : un composant posé peut être **tourné** par quarts de tour (bouton ou touche R) ; le **texte reste horizontal**, seules les **broches tournent** autour du composant.
- **Fiche technique** : à la création d'un type de composant, on peut **lier un PDF** (le fichier est référencé, pas dupliqué) ; quand un composant est sélectionné, la fiche est **visualisée sur le côté** (inspecteur).
- Question ouverte : le rendu du PDF **dans** l'application attend une bibliothèque de rendu PDF (ex. pdfium, bibliothèque native) ; v0 l'ouvre via la visionneuse système.

Conception (décision v0.5) : tout est historisé par les actions existantes — un **type** de composant est un conteneur (champ `nature` = `typeComposant`, masqué des plateaux) ; une **instance** est un conteneur typé (champs `typeComposant`, `rotation`) ; les broches sont des champs `broche.E*` / `broche.S*`. Voir `spec-journal.md` §6.1.

## 5. Import et intégration de données

- **Import externe** : capacité à intégrer des fichiers produits par d'autres outils (formats à préciser plus tard : maillages, images, tableaux...).
- **Intégration interne** : l'application peut **diriger un autre programme** (ex. un solveur de simulation) et **utiliser ses résultats** dans le projet (ex. afficher les résultats dans un visualiseur).

Détail différé à un complément de cahier des charges ; exiger dès maintenant que le socle prévoie les points d'extension correspondants.

## 6. Exigences non fonctionnelles

| # | Exigence |
|---|---|
| NF-1 | Vocation **open source** ; décision v0.1 : le projet reste **privé, sans licence**, pendant le développement — licence à choisir avant toute publication |
| NF-2 | Cible desktop prioritaire : **Linux** (Wayland/X11) ; l'architecture doit permettre ensuite un backend sur serveur avec UI distante |
| NF-3 | **Séparation stricte cœur / UI** : tout le cœur (modèle, historique, fusion, compaction, import) est testable sans UI et sans affichage |
| NF-4 | **Extensibilité des modes** : ajouter un mode ne doit pas modifier le socle |
| NF-5 | Format de fichier **documenté publiquement** et stable entre versions (numéro de version dans l'en-tête du journal) |
| NF-6 | Rejeu déterministe : un même journal produit toujours le même modèle (testé automatiquement) |
| NF-7 | Performances cibles v0 : un journal de 100 000 actions se rejoue en moins d'une seconde sur machine de bureau |
| NF-8 | Internationalisation : l'interface doit pouvoir être traduite (v0 : français, structure prête pour l'anglais) |

## 7. Glossaire

- **A0 / A-0** : diagramme d'analyse fonctionnelle descendante (méthode SADT/APTE) : bulles-fonctions, flèches-entrées/sorties, décomposition de bulle en sous-diagramme.
- **Journal** : le fichier texte d'actions constituant l'historique du projet.
- **Action** : opération élémentaire `action(entrées):(sorties);`.
- **Transaction** : groupe d'actions issues d'une même manipulation utilisateur.
- **Compaction** : réécriture manuelle du journal supprimant les actions annulées et objets supprimés.
- **Variante** : solution alternative attachée à un même élément, navigable par flèches avec compteur.
- **Joint / liaison** : élément d'un schéma cinématique (ex. appui plan, pivot, glissière...).
- **Tableau blanc** : canevas libre dans lequel l'utilisateur crée et manipule des éléments.

## 8. Questions ouvertes

1. **Licence open source** : décision prise — le projet reste privé sans licence tant qu'il n'est pas publié ; GPL-3.0 (protection) vs MIT/Apache-2.0 (adoption) restent à trancher avant la première version publique.
2. **Nom du projet** : « logiciel-CAO » est un nom de dépôt, pas un nom de produit.
3. Catalogue exact des **actions du journal** (à figer dans `docs/spec-journal.md` en phase 0).
4. **Bibliothèques de joints standards** (pivot, glissière, appui plan, ponctuelle, rotule, encastrement...) : catalogue à figer pour le schéma cinématique.
5. Formats d'**import externe** prioritaires.
