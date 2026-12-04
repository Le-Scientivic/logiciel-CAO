# Feuille de route de développement

> Statut : v0.1. Les phases sont des jalons de contenu, pas des dates ; chaque phase se termine par des critères d'acceptation vérifiables. Toute révision du plan doit être reportée ici.

## Principes de planification

1. **Le socle avant la couleur** : le journal d'actions et son moteur (rejeu, fusion, compaction) sont le cœur du projet ; ils sont bâtis et testés en premier, sans UI.
2. **Un visualiseur à la fois** : A0, puis schéma cinématique, puis 3D — dans l'ordre de la démarche de conception fonctionnelle elle-même.
3. **Chaque phase livree doit être utilisable** : à la fin de la phase 3, on peut déjà mener une analyse A0 complète et l'historiser.
4. **Le merge précède la sync** : on sait fusionner deux journaux localement avant de brancher le transport git.

## Vue d'ensemble

| Phase | Contenu | État |
|---|---|---|
| 0 | Socle : workspace, modèle, format du journal | **Terminée** |
| 1 | Moteur historique : rejeu, transactions, fusion, compaction | **Terminée** |
| 2 | Coquille applicative : page d'accueil des modes, tableau blanc | **Terminée** (interface à valider à la main) |
| 3 | Éditeur diagramme A0 (avec variantes) | **Terminée** (interface à valider à la main) |
| 4 | Mode Électronique : éditeur de schéma électronique (composants, rotation, fiches PDF) | **Terminée** (interface à valider à la main) |
| 5 | Synchronisation type git (push/pull + fusion assistée) | À venir |
| 6 | Visualiseur 3D : schéma cinématique 3D, joints réalisés en 3D | À venir (mode Modélisation 3D) |
| 7 | Import externe + intégration de résultats de simulation | À venir |
| 8 | Manipulation directe d'objets 3D (cahier des charges à compléter) | À venir |
| + | Mode mécanique : éditeur de schéma cinématique (cœur déjà prêt : `creerJoint`, `relierJoints`, `fixerDistance`, `creerTrait`, `creerPoint`, `definirRealisation`) | À reprendre |
| + | Autres modes (programmation, ...) | Non planifié |

---

## Phase 0 — Socle

Objectif : poser le socle technique et figer le format du journal.

- [x] Workspace Cargo multi-crates (voir `choix-technologiques.md` §2) : `cao-model`, `cao-journal` (vides mais compilables).
- [x] **Rédiger `docs/spec-journal.md`** : catalogue v1 des actions (créer un objet, renommer, déplacer, relier, définir une variante, supprimer...), grammaire formelle complète du format, règles d'échappement, en-tête.
- [x] `cao-model` : types des objets (bulle A0, joint, flèche, variante, conteneur), références (IDs UUID v7), hiérarchie (un objet en contient d'autres).
- [x] `cao-journal` : lexer/parser du format + sérialiseur, round-trip testé (écrire → relire → structure identique).
- [x] CI GitHub Actions (build, tests, fmt, clippy).
- [x] Décision : licence du projet — **privé sans licence** pour l'instant, publication et licence différées (bloque toute publication, pas le développement).

**Critères d'acceptation** (atteints)
- [x] `cargo test` vert, `clippy -D warnings` et `fmt --check` propres (vérifié localement ; la CI s'activera au premier push sur GitHub).
- [x] Un fichier journal d'exemple (écrit à la main) se parse et se resérialise à l'identique : `crates/cao-journal/tests/exemple.fmlog`, testé par aller-retour.

## Phase 1 — Moteur d'historique

Objectif : le journal est vivant : on le rejoue, on le fusionne, on le compacte. Toujours sans UI.

- [x] Rejeu déterministe : journal → modèle en mémoire (NF-6 ; NF-7 : test dédié `#[ignore]` exécuté en release — 100 000 actions rejouées en moins d'une seconde).
- [x] Transactions : l'API cœur accepte des intentions d'action et produit des entrées de journal groupées (`cao-history::Transaction`, validation contre l'état de travail).
- [x] Fusion : entrelacement de deux journaux par préfixe commun ; blocs (une transaction = un bloc) déplaçables et retirable avec revalidation par rejeu ; détection et description des conflits (champ, position, distance, suppression, double création).
- [x] Compaction : réécriture du journal (suppression des actions annulées et objets supprimés), marque de convergence avec empreinte FNV-1a 64 ; garde-fou de fusion (avertissement marque d'un seul côté, refus si aucun préfixe commun).
- [x] Tests : scénarios Alice/Bob/Carol documentés comme fixtures de test (`crates/cao-history/tests/fixtures/`) : fusion sans conflit, avec conflit, double suppression, suppression contre modification, après compaction.
- [x] Journal de référence : `exemple.fmlog` versionné et rejoué par les tests.

**Critères d'acceptation** (atteints)
- [x] Fusionner deux journaux divergents puis rejouer donne le modèle attendu (fixtures, y compris cas de conflit résolus par retrait/déplacement de bloc).
- [x] La compaction d'un journal avec objets créés puis supprimés produit un journal sans trace de ces objets, et préserve la vue vivante du modèle (test d'équivalence).

## Phase 2 — Coquille applicative

Objectif : l'application desktop existe et présente le squelette de tous les modes.

- [x] Fenêtre egui (`app/cao-desktop`), branchée sur le cœur (aucune règle métier dans l'UI).
- [x] **Page d'accueil : sélection du mode** ; seul « Modélisation 3D » est actif, les autres sont des entrées grises « à venir » (l'ajout d'un mode ne doit pas toucher au socle, NF-4).
- [x] Ouverture / création d'un projet (dialogues natifs via portail XDG) : le journal est créé et affiché (panneau de consultation en lecture seule : « l'historique est visible »).
- [x] **Composant tableau blanc** : canevas avec pan/zoom, sélection, création/déplacement d'éléments rectangulaires — réutilisable par tous les éditeurs.
- [x] Enregistrement (Ctrl+S) : toute manipulation produit des actions dans le journal via le cœur.
- [x] Bonus : bouton **« Compacter le journal »** branché sur le cœur (cdc §3.4), inspecteur (renommer, supprimer).

**Critères d'acceptation**
- [x] Créer un projet, ajouter des éléments, quitter, rouvrir : le journal rejoué restitue le tableau blanc — testé au niveau `Projet` (`app/cao-desktop/tests/projet.rs`) ; l'interface elle-même est à valider à la main (`cargo run -p cao-desktop`), aucun affichage n'étant disponible en environnement de test.

## Phase 3 — Éditeur de diagramme A0

Objectif : l'analyse fonctionnelle descendante complète.

- [x] Objet-bulle complet : contraintes (alimentation énergie, configuration, réglage, exploitation), action, élément réalisateur (champ + bouton `+`, seul type possible à ce stade : « objet de CAO » abstrait, vivant dans la bulle et présenté comme bouton cliquable — décision v0.3).
- [x] Entrées/sorties : plusieurs flèches, typage des flèches (couleur par type), liaison de flèches de même type entre bulles (outil « Connecter »).
- [x] Interactions — **décision v0.2** (remplace Maj+clic) : clic = sélectionner (édition via l'inspecteur) ; double-clic = entrer dans l'objet ; double-clic sur le fond = créer ; clic maintenu = déplacement ; navigation retour vers le parent (fil d'Ariane).
- [x] **Variantes transverses** (socle, réutilisé ensuite partout) : flèches gauche/droite, titre, compteur « Diagramme 1/8 » ; action `desactiverVariante` pour revenir à la vue principale.
- [x] Suppression d'objets (le journal conserve l'historique — la suppression est une action, en cascade).

**Critères d'acceptation** (atteints)
- [x] Dérouler l'exemple canonique : décomposer un système en 3 niveaux d'A0 avec plusieurs bulles reliées, une variante alternative — testé au niveau `Editeur` (`app/cao-desktop/tests/editeur_a0.rs`) ; l'interface elle-même est à valider à la main (`cargo run -p cao-desktop`).
- [x] Fermer/rouvrir : tout est restitué depuis le journal (cycle couvert par `app/cao-desktop/tests/projet.rs`).

## Phase 4 — Mode Électronique : éditeur de schéma électronique

Objectif : la conception électronique, imbriquée dans l'A0. Le mode Électronique est actif sur la page d'accueil ; il commence par la même analyse A0. L'éditeur cinématique (initialement prévu ici) est reporté au mode mécanique — le cœur des actions est déjà prêt et testé.

- [x] Depuis le bouton `+` de l'élément réalisateur : création d'un **schéma électronique** (cdc §4.6). Nature portée par le champ `nature` = `schemaElectronique` (spec-journal §6.1).
- [x] **Barre de sélection de composant** (barre d'outils du schéma) : liste des types du projet, pose par bouton ou double-clic sur le fond.
- [x] **Création de composant** si absent du catalogue (panneau « Composants ») : nom, nombre d'entrées, nombre de sorties, fiche technique PDF facultative (fichier référencé, pas dupliqué).
- [x] **Broches** : entrées et sorties particulières par type (`E1…En` / `S1…Sm`), pastilles et libellés sur le schéma.
- [x] **Rotation** par quarts de tour (bouton inspecteur ou touche R) : le texte reste horizontal, seules les broches tournent.
- [x] **Fiche technique** visualisée sur le côté (inspecteur) quand le composant est sélectionné ; ouverture via la visionneuse système (le rendu intégré attend une bibliothèque PDF — question ouverte, cdc §4.6).
- Conception : types et instances sont des conteneurs typés par champs (`nature`, `typeComposant`, `rotation`, `fiche`, `broche.*`) — zéro action nouvelle dans le journal (décision v0.5).

**Critères d'acceptation** (atteints)
- [x] Créer un composant absent du catalogue, le poser, le tourner (broches, texte horizontal), lier et consulter sa fiche — testé au niveau `Editeur` (`app/cao-desktop/tests/editeur_electronique.rs`).
- [x] Fermer/rouvrir : catalogue, composants, rotation et fiches restitués depuis le journal.

## Mode mécanique — Éditeur de schéma cinématique (reporté)

Objectif : la conception cinématique 2D/3D, imbriquée dans l'A0. Une première itération a été réalisée puis retirée (décision utilisateur : priorité au mode Électronique) ; le cœur des actions (`creerJoint`, `relierJoints`, `fixerDistance`, `creerTrait`, `creerPoint`, `definirRealisation`, catalogue des 8 joints — spec-journal §6.4) est en place, rejoué et fusionné : l'éditeur UI est le seul travail restant.

- [ ] Depuis le bouton `+` de l'élément réalisateur : création d'un schéma cinématique.
- [ ] Création et liaison de joints ; **notion de distance** (échelle métrique du schéma).
- [ ] Imbrication : clic sur un joint = entrer dedans ; joint vide → choix « sous-schéma cinématique » ou « représentation 3D » (la représentation 3D est un objet réservé, rempli en phase 6).
- [ ] Traits = pièces à interfacer ; points entre les traits pour réaliser la liaison.
- [ ] Variantes de schémas (flèches, titre, compteur « Schéma 1/8 »).

**Critères d'acceptation**
- Cas d'école : un appui plan réalisé comme 3 appuis ponctuels dans un sous-schéma, avec une variante alternative.
- Navigation complète A0 → schéma → joint → sous-schéma → retour, sans perte.

## Phase 5 — Synchronisation type git

Objectif : deux machines, un projet, des modifications fusionnées.

- [ ] `cao-sync` (git2-rs) : init du dépôt projet, commit automatique des actions, ajout d'un dépôt distant.
- [ ] Push / pull depuis l'UI ; le pull déclenche la fusion sémantique du cœur.
- [ ] UI de résolution de fusion : liste des conflits, choix, placement des blocs de modification.
- [ ] Bouton de **compaction** dans l'UI (avec avertissement si des collaborateurs n'ont pas poussé).
- [ ] Documentation utilisateur : le cycle push/pull/merge/compact.

**Critères d'acceptation**
- Deux clones divergents, chacun modifie, l'un pousse, l'autre tire et fusionne : le résultat contient les deux contributions.
- Scénario de conflit résolu manuellement, revalidé par rejeu.

## Phase 6 — Visualisation 3D

Objectif : voir en 3D ce qui a été conçu fonctionnellement.

- [ ] Intégration wgpu dans la fenêtre egui (caméra orbitale, grilles, axes).
- [ ] **Diagramme cinématique en 3D** : visualisation des joints (symboles 3D normalisés) et des liaisons, aux distances du schéma.
- [ ] Représentation 3D d'un joint (choix fait en phase 4) : géométrie paramétrique simple (prismes, cylindres, révolutions) — pas de noyau B-Rep à ce stade.
- [ ] **Modèle 3D** : visualiseur d'assemblage des représentations créées.

**Critères d'acceptation**
- Un schéma cinématique complet se visualise en 3D, joints normalisés compris.

## Phase 7 — Import et intégration

Objectif : brancher le monde extérieur.

- [ ] `cao-import` : premier format d'import (à choisir : maillage STL/obj, image, tableau CSV).
- [ ] Intégration « interne » : pilotage d'un programme externe (ex. solveur) par l'application, récupération des résultats, affichage dans un visualiseur.
- [ ] Les imports sont historisés comme actions du journal (les fichiers externes sont référencés, pas dupliqués — décision de conception à figer dans `spec-journal.md`).

**Critères d'acceptation** : à préciser avec le choix des formats ; déclenché par un besoin réel d'utilisateur.

## Phase 8 — Manipulation d'objets 3D

Objectif : l'édition géométrique directe. **Hors périmètre actuel** — complément de cahier des charges à rédiger avant de démarrer (choix du noyau géométrique : OpenCascade bindings vs Fornjot, voir `choix-technologiques.md` §6.2).

## Autres modes (programmation, ...)

Non planifiés. Prérequis vérifiés à chaque phase : le socle (historique, tableau blanc, variantes, page des modes) ne fait aucune supposition propre au mode Modélisation 3D.

---

## Suivi

- Chaque phase se voit attribuer une branche ou un jalon git ; les critères d'acceptation sont cochés dans ce fichier au fur et à mesure.
- Les documents de référence à maintenir :
  - `docs/cahier-des-charges.md` — le quoi ;
  - `docs/choix-technologiques.md` — le avec quoi ;
  - `docs/spec-journal.md` — le format exact ;
  - `docs/roadmap.md` (ce document) — le quand et les critères.
