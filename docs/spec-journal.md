# Spécification du journal d'actions — format `fmlog` v1

> Statut : v1 (phase 0). Toute évolution du format incrémente la version dans l'en-tête et est documentée ici.
> Renvois : principes et exigences dans `cahier-des-charges.md` §3 ; implémentation dans la crate `cao-journal`.

## 1. Rôle

Le journal d'actions **est** le fichier de projet : le modèle de conception se reconstruit en rejouant ses entrées, dans l'ordre, de haut en bas. Le fichier :

- est en **texte** (UTF-8, fins de ligne LF `\n`) ;
- est **append-only** : une action n'est jamais modifiée ni supprimée en place (la compaction réécrit un nouveau journal, cf. §7) ;
- ne met pas la taille au prix de la lisibilité.

Convention de nommage : un projet est un dossier contenant un fichier `projet.fmlog` (plus tard : dépôt git autour, cf. `choix-technologiques.md` §5).

## 2. Vue d'ensemble

```
fmlog v1
# commentaire ignoré
alice@2025-06-01T10:00:00Z creerObjet(racine)("conteneur"):(conteneur-1);
alice@2025-06-01T10:01:12Z creerObjet(conteneur-1)("bulleA0"):(bulle-1);
bob@2025-06-01T11:16:02Z#tx-a7f3 renommerObjet(bulle-1)("Vérin primaire"):();
```

- La **première ligne non vide et non commentée** est l'en-tête : `fmlog v1`.
- Chaque ligne suivante non vide et non commentée est **une entrée** : métadonnées + une action.
- Une entrée tient sur **une seule ligne**.

## 3. Grammaire

```
<fichier>       ::= <en-tête> <ligne>*
<en-tête>       ::= "fmlog" 1*<espace> "v" <version> <fin-ligne>
<version>       ::= <chiffre>+

<ligne>         ::= [<espace>* <commentaire> | <entrée>] <espace>* <fin-ligne>
<commentaire>   ::= "#" <texte quelconque>

<entrée>        ::= <métadonnées> 1*<espace> <action>
<métadonnées>   ::= <auteur> "@" <estampille> [ "#" <transaction> ]
<auteur>        ::= <mot>                       ; ex. alice
<estampille>    ::= RFC 3339 (UTC recommandé)   ; ex. 2025-06-01T10:00:00Z
<transaction>   ::= <mot>                       ; ex. tx-a7f3 (optionnelle)

<action>        ::= <nom-action> <argument>* ":" <sortie>* ";"
<nom-action>    ::= <lettre> <caractère-mot>*   ; ex. creerObjet
<argument>      ::= "(" <valeur> ")"
<sortie>        ::= "(" <valeur> ")"

<valeur>        ::= <référence> | <texte> | <nombre>
<référence>     ::= <mot>                       ; ex. bulle-1, 018f3a2e-...
<texte>         ::= '"' <caractère-texte>* '"'  ; guillemets échappés : \"
<nombre>        ::= ["-"] <chiffre>+ ["." <chiffre>+]
<caractère-mot> ::= lettre | chiffre | "_" | "." | "-"
```

Règles complémentaires :

- `<mot>` est non vide ; il ne peut pas contenir d'espace ni aucun caractère syntaxique (`@ # ( ) : ; "`).
- Une paire vide `()` est admise et dénote une **liste vide** (aucune valeur) ; `action():();` est la forme canonique d'une action sans entrée ni sortie.
- Les espaces sont autorisés **entre** les tokens d'une action (`creerObjet (a) (b) : (c) ;` est valide), jamais à l'intérieur d'une valeur.
- Tout ce qui suit le `;` final sur la ligne ne peut être que des espaces.

## 4. Valeurs

| Type | Exemple | Usage |
|---|---|---|
| **Référence** | `bulle-1`, `018f3a2e-7b0c-7cc2-9ec3-1c5b5a9d1234` | Désigne un objet du modèle. Identifiant unique, **jamais réutilisé**. |
| **Texte** | `"Vérin primaire"`, `"l'énergie"` | Valeur littérale : noms, champs, étiquettes. |
| **Nombre** | `150`, `-40`, `0.125` | Coordonnées, distances, valeurs numériques. |

- Les références produites par l'application sont des **UUID v7** (sérialisées en forme canonique 36 caractères, triables par temps). Les fichiers écrits à la main (fixtures, tutorials) peuvent utiliser des identifiants lisibles.
- **Référence réservée** : `racine` désigne le conteneur racine virtuel ; c'est le seul « parent » accepté par `creerObjet` pour créer un objet de premier niveau.
- Échappement dans les textes : `\"` (guillemet), `\\` (antislash), `\n`, `\t`, `\r`. Tout autre antislash est une erreur de syntaxe.

## 5. Métadonnées

Chaque entrée porte obligatoirement :

- **auteur** : identifiant local de l'utilisateur (ex. `alice`) ;
- **estampille** : date-heure RFC 3339 (UTC recommandé). Le parseur v1 valide le jeu de caractères ; la conformité RFC 3339 est requise par convention et testée ;
- **transaction** (optionnelle) : regroupe les actions issues d'une même manipulation utilisateur. La transaction est l'unité de déplacement lors des fusions (CDC §3.3) et le garde-fou de cohérence : les actions d'une transaction se déplacent ensemble.

## 6. Catalogue des actions — v1

> La sémantique de rejeu (phase 1) fait autorité ; ce catalogue fixe les signatures. Toute nouvelle action est ajoutée ici avec un numéro de version de format si le rejeu d'anciens journaux l'exige.

### 6.1 Objets (général)

| Action | Signature | Sémantique |
|---|---|---|
| `creerObjet` | `creerObjet(refContenant)("typeObjet"):(refObjet)` | Crée un objet de type donné dans le conteneur `refContenant` (ou `racine`) |
| `renommerObjet` | `renommerObjet(refObjet)("nouveauNom"):()` | Change le nom affichable de l'objet |
| `deplacerObjet` | `deplacerObjet(refObjet)(x)(y):()` | Déplace l'objet dans son tableau blanc (coordonnées locales) |
| `supprimerObjet` | `supprimerObjet(refObjet):()` | Supprime l'objet et sa descendance **du modèle** ; l'action reste dans le journal |
| `definirChamp` | `definirChamp(refObjet)("champ")("valeur"):()` | Affecte un champ nommé (contraintes A0, action, titre, etc.) |

Types d'objets v1 (`"typeObjet"`) : `conteneur` (tableau blanc / projet), `bulleA0`, `fleche`, `variante`, `joint`, `trait`, `point`, `representation3d`. Types v2 (MOC, §7) : `pointConnexion` (créé par `creerPointConnexion`), `environnement` (créé par `creerObjet`, unique par projet, invisible — porte les points de connexion de la vue initiale).

Champs v1 pour `definirChamp` : `action` (fonction réalisée), `contrainteEnergie`, `contrainteConfiguration`, `contrainteReglage`, `contrainteExploitation`, `elementRealisateur`, `titre`, `nature`, `typeComposant`, `rotation`, `fiche`, et les broches `broche.E*` / `broche.S*` (`entree` / `sortie`).

Champ `nature` (décision v0.5) : la nature d'un conteneur, qui détermine l'éditeur avec lequel on l'édite — vide/absent = diagramme A0 (défaut) ; `schemaElectronique` = schéma de composants ; `typeComposant` = type du catalogue de composants (masqué des plateaux). Convention d'application historisée comme les autres champs, donc fusionnable et compactable sans règle dédiée. Champs associés au mode Électronique : `typeComposant` (référence du type, sur une instance), `rotation` (degrés : 0/90/180/270, sur une instance), `fiche` (chemin du PDF lié, sur un type ; le fichier est référencé, pas dupliqué).

### 6.2 Diagramme A0

| Action | Signature | Sémantique |
|---|---|---|
| `creerFleche` | `creerFleche(refSource)(refCible)("type"):(refFleche)` | Crée un flux typé (entrée/sortie) entre deux bulles |
| `relierFleches` | `relierFleches(refFlecheA)(refFlecheB):()` | Marque deux flèches de même type comme reliées |

### 6.3 Variantes (transverse)

| Action | Signature | Sémantique |
|---|---|---|
| `creerVariante` | `creerVariante(refObjet):(refVariante)` | Ajoute une solution alternative à un élément |
| `activerVariante` | `activerVariante(refObjet)(refVariante):()` | Mémorise la variante affichée (navigation flèches, compteur) |
| `desactiverVariante` | `desactiverVariante(refObjet):()` | Retour à la vue principale de l'élément (sort de la variante active) |

### 6.4 Schéma cinématique

| Action | Signature | Sémantique |
|---|---|---|
| `creerJoint` | `creerJoint(refConteneur)("typeJoint"):(refJoint)` | Crée un joint normalisé dans un schéma |
| `relierJoints` | `relierJoints(refJointA)(refJointB):()` | Relie deux joints |
| `creerTrait` | `creerTrait(refConteneur)(x1)(y1)(z1)(x2)(y2)(z2):(refTrait)` | Crée un trait (pièce à interfacer) |
| `creerPoint` | `creerPoint(refTraitA)(refTraitB)(x)(y)(z):(refPoint)` | Crée le point de liaison entre deux traits |
| `fixerDistance` | `fixerDistance(refObjetA)(refObjetB)(distance):()` | Fixe une distance (en millimètres) entre deux éléments |
| `definirRealisation` | `definirRealisation(refJoint)("typeRealisation"):(refRealisation)` | Associe à un joint soit un sous-schéma cinématique (`"sousSchema"`), soit une représentation 3D (`"representation3d"`) |

Catalogue des joints v1 (`"typeJoint"`) : `pivot`, `glissiere`, `ponctuelle`, `appuiPlan`, `rotule`, `encastrement`, `pivotGlissant`, `helicoidale`.

### 6.5 Règles de rejeu (v1)

- `creerObjet` ne crée que les types `conteneur` et `bulleA0` ; les autres types passent par leurs actions dédiées (`creerJoint`, `creerFleche`, `creerTrait`, `creerPoint`, `creerVariante`, `definirRealisation`).
- Une référence produite en sortie doit être neuve : jamais utilisée avant, y compris pour un objet supprimé.
- `supprimerObjet` supprime **en cascade** tous les descendants de l'objet visé.
- `relierFleches` exige deux flèches vivantes distinctes de même type, pas déjà reliées ; `relierJoints` de même pour deux joints vivants distincts.
- `fixerDistance` exige une distance positive ou nulle ; la paire est non ordonnée (la dernière écriture gagne).
- Les noms de champs de `definirChamp` sont libres (extensibilité) ; les champs internes du moteur réservent le préfixe `~` (ex. `~realisation`, `~varianteActive`).

## 7. Catalogue v2 — MOC

Actions nécessaires au MOC (points de connexion, câbles routables, code bash). Elles suivent les mêmes règles (arité, références neuves, cascade). Les points de connexion et les champs MOC sont **implémentés** (M2) ; les câbles routables sont prévus (M3).

### 7.1 Points de connexion — implémentée

| Action | Signature | Sémantique |
|---|---|---|
| `creerPointConnexion` | `creerPointConnexion(refProprietaire)("sens")("type"):(refPoint)` | Crée un point d'entrée (`"entree"`) ou de sortie (`"sortie"`) ; le propriétaire est une **bulle A0** (le plateau regardé) ou l'**environnement** ; `"type"` est libre et non vide (`tension`, `integer`, `energieMeca`...) |

- Le point vit dans son propriétaire (parent). Il est affiché **sur le tableau blanc, comme une bulle** : position propre via `deplacerObjet`, déplaçable, indépendant de la vue. Depuis le niveau supérieur, l'application le résume en **pastille sur le bord de sa bulle** (entrées à gauche, sorties à droite). Le sens est immuable ; l'application garantit l'ordre gauche/droite (une sortie jamais à gauche d'une entrée du même plateau, et réciproquement) en **bornant** les positions au déplacement comme à la création.
- Le type du point vit dans son champ `typePoint` (posé par `creerPointConnexion`, redéfini par `definirChamp(refPoint)("typePoint")("nouveauType")`) ; suppression par `supprimerObjet` (le point n'a pas de contenu, pas de cascade au-delà de lui-même).
- **Nom du point** (cdc §4.2) : le nom unique dans la bulle, désigné par les programmes du Run (`cao-entree`, `cao-ecrire-sortie`), vit dans l'attribut standard `renommerObjet` du point — aucune action dédiée, le format du journal est inchangé. L'**unicité** est garantie par l'application (pas par le noyau) ; un nom vide retombe sur le type, suffixé si besoin.
- **Environnement** : objet de type `environnement` (créé par `creerObjet`, invisible, jamais affiché comme élément), unique par projet (un seul vivant). Dans la vue initiale, l'application y range les points placés : ce sont les interactions du système avec le monde extérieur.

### 7.2 Câbles routables — implémentée

| Action | Signature | Sémantique |
|---|---|---|
| `creerCable` | `creerCable(refProprietaire)(refSortie)(refEntree):(refCable)` | Relie un point de sortie à un point d'entrée **de même type** (`typePoint`), non déjà reliés ; le câble vit dans le propriétaire du plateau (bulle regardée ou environnement) |
| `ajouterNoeud` | `ajouterNoeud(refCable)(x)(y):(refNoeud)` | Ajoute un nœud intermédiaire au câble, dans l'ordre du tracé (position posée par l'action) |
| `deplacerNoeud` | `deplacerNoeud(refNoeud)(x)(y):()` | Déplace un nœud intermédiaire |
| `definirTypeSegment` | `definirTypeSegment(refCable)(index)("droit"\|"courbe"):()` | Bascule le type du segment n°`index` (entre les points `index` et `index+1` du chemin, `0..=noeuds`) |

- Règles de rejeu : `creerCable` exige deux points de connexion vivants **de sens effectifs opposés** et de **même type**, la paire n'étant pas déjà reliée ; les nœuds (type `noeudCable`) appartiennent au câble (supprimés en cascade avec lui) ; l'index de segment est valide.
- **Sens effectif** (cdc §4.2) : les points de la **bulle porteuse** du câble sont inversés — depuis l'intérieur, l'entrée de la bulle est une source (la sortie de ce qui la relie), sa sortie un puits. Les points des sous-bulles du plateau et ceux de l'**environnement** (convention A0 : sa sortie alimente le système) gardent leur sens brut. Le départ du câble est la source effective, l'arrivée le puits effectif.
- Interprétation géométrique (affichage) : segment `droit` = ligne droite ; `courbe` = spline **tangente au segment adjacent** à chaque nœud partagé ; une extrémité étant un point de connexion, la tangence y est **horizontale**. Les positions des nœuds vivent dans la carte des positions (`deplacerObjet`/`deplacerNoeud`).

### 7.3 Champs MOC

Champs ajoutés au catalogue libre de `definirChamp` : `codeDebut` / `codeFin` (code bash d'une bulle), `typePoint` (type d'un point de connexion — implémenté), et les paramètres libres de bulles (noms libres, hors préfixe `~`).

**Échappement multi-lignes (figé, implémenté)** : les littéraux texte échappent `\\` (antislash), `\"` (guillemet), `\n` (saut de ligne), `\r` (retour chariot) et `\t` (tabulation) à l'écriture, et les interprètent au rejeu. Le code bash multi-lignes d'une bulle tient donc sur une seule ligne du journal et fait un round-trip exact ; testé dans cao-journal et cao-desktop (test `code_bash_multiligne_est_stocke_et_signale_sur_la_bulle`).

> Note : les entrées de la bibliothèque (fonctions, dépendances) ne sont pas des actions du journal : la bibliothèque vit au niveau de l'application (fichiers dédiés), et l'insertion d'une bulle de bibliothèque **génère** les actions habituelles dans le journal du projet.

## 8. Validité et historique

- **Ordre** : les entrées se rejouent de haut en bas. Une action ne peut consommer une référence qu'**après** l'action qui l'a produite (sauf `racine`).
- **Conflit** (fusion) : deux actions qui touchent le même objet avec des effets incompatibles (ex. deux `renommerObjet` différents sur le même objet après divergence).
- **Compaction** : réécriture manuelle du journal (suppression des actions annulées/écrasées et des objets supprimés). Le journal compacté ouvre par l'en-tête `fmlog v1` suivi d'une **marque de convergence** :

  ```
  fmlog v1
  # convergence 2025-07-01T18:00:00Z alice empreinte=0149f2a3c0de1b2e
  ```

  La marque porte l'estampille de compaction, son auteur, et l'empreinte du journal compacté : **FNV-1a 64 bits** (hexadécimal, 16 chiffres) du texte sérialisé du journal compacté, marque exclue. Elle identifie le point de convergence. Lors d'une fusion, l'application signale à l'utilisateur un historique antérieur à une compaction (CDC §3.4) : préfixe commun vide (refus explicite), ou marque présente d'un seul côté (avertissement).

## 9. Ce que le format garantit

| Garantie | Mécanisme |
|---|---|
| Rejeu déterministe (NF-6) | Une seule lecture possible : grammaire stricte, pas d'ambiguïté, ordre total par ligne |
| Fusion possible | Références globalement uniques (UUID v7), métadonnées par entrée, transactions déplaçables |
| Auditabilité | Texte lisible, une action par ligne, auteur + estampille partout |
| Pérennité | Version dans l'en-tête, grammaire parsable par des outils tiers sans notre code |
