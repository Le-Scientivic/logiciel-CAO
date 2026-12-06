# Feuille de route de développement

> Statut : v2.0 — pivot MOC (décision utilisateur) : un seul projet, pas de modes ; pas d'éditeur cinématique/électronique dédié pour l'instant ; ajout de la bibliothèque de bulles et de l'exécution bash en Docker. L'ancienne application est archivée sur la branche `archive/appli-modes-pre-moc` (pousser cette branche sur origin pour la sauvegarder : `git push -u origin archive/appli-modes-pre-moc`).

## Principes de planification

1. **Le socle avant la couleur** : le journal d'actions et son moteur sont le cœur ; ils sont bâtis, testés et conservés tel quels.
2. **Toute nouvelle brique = des actions du journal** : points de connexion, câbles, paramètres libres, code bash s'historisent par des actions et champs → fusion et compaction gratuites.
3. **Chaque phase livrée doit être utilisable** : à la fin de M3 on mène une analyse A0 complète connectée et historisée ; à la fin de M5 on exécute du code.
4. **Le merge précède la sync** : la fusion sémantique est prête ; le transport git viendra par dessus.

## Vue d'ensemble

| Phase | Contenu | État |
|---|---|---|
| S0 | Socle : workspace, modèle, format fmlog | **Terminée** |
| S1 | Moteur historique : rejeu, transactions, fusion, compaction | **Terminée** |
| M1 | Application unifiée : un projet, pas de modes ; bulles enrichies (paramètres libres, code bash début/fin) | **Terminée** (interface à valider à la main) |
| M2 | Points de connexion typés (gauche/droite) + héritage dans le tableau enfant | **Terminée** (interface à valider à la main) |
| M3 | Câbles routables : outil de tracé, nœuds, segments droit/courbé (spline tangente) | **Terminée** (interface à valider à la main) |
| M4 | Bibliothèque applicative : volet, fonctions, dépendances | **Terminée** (interface à valider à la main) |
| M5 | Exécution : Run, Docker, runner, variables d'environnement, sorties.out, affichage sous bulle | **Terminée** (interface à valider à la main) |
| S2 | Synchronisation type git (push/pull + fusion assistée) | À venir |
| + | Domaines spécialisés (schéma cinématique, électronique, 3D) sur le socle | Reprise ultérieure |

---

## Phase S0 — Socle (Terminée)

- [x] Workspace Cargo multi-crates : `cao-model`, `cao-journal`, `cao-history`.
- [x] `docs/spec-journal.md` : grammaire du format fmlog, échappement, en-tête, catalogue v1.
- [x] Lexer/parser + sérialiseur, round-trip testé.
- [x] CI GitHub Actions (build, tests, fmt, clippy).

## Phase S1 — Moteur d'historique (Terminée)

- [x] Rejeu déterministe (test `#[ignore]` : 100 000 actions < 1 s en release).
- [x] Transactions validées contre l'état de travail.
- [x] Fusion : préfixe commun, blocs déplaçables/retirables revalidés par rejeu, conflits décrits.
- [x] Compaction : marque de convergence (empreinte FNV-1a), garde-fous de fusion.
- [x] Fixtures Alice/Bob/Carol ; journal de référence `exemple.fmlog`.

---

## Phase M1 — Application unifiée et bulles enrichies

Objectif : l'application reconstruite sans modes ; les bulles portent tout ce qu'il faut pour la suite.

- [x] Reconstruire l'app egui depuis l'archivé (tableau blanc, pan/zoom, bulles, inspecteur, journal, compaction, variantes) **sans la page des modes** : ouverture directe sur le choix du projet.
- [x] Paramètres de base A0 (action, 4 contraintes) — déjà au point dans l'archivé.
- [x] **Paramètres libres** : bouton « + paramètre » dans l'inspecteur (nom/valeur), historisés (`definirChamp`).
- [x] **Code bash début / code bash fin** : deux éditeurs multilignes dans l'inspecteur, historisés (champs `codeDebut` / `codeFin`) ; échappement multi-lignes figé dans la spec (§7.3).
- [x] Bouton affichant les **noms des variables d'environnement** d'exécution (à côté des éditeurs de code).
- [x] Tests `app/cao-desktop/tests/editeur.rs` : décomposition 3 niveaux, paramètres libres (noms réservés refusés, suppression), code bash multi-lignes (échappement `\n` dans le journal), fermer/rouvrir, variantes.

**Critères d'acceptation** : créer un projet, bâtir une décomposition A0 sur 3 niveaux avec paramètres libres et codes bash, quitter, rouvrir : tout est restitué par rejeu. — **Terminée (interface à valider à la main : `cargo run -p cao-desktop`)**.

## Phase M2 — Points de connexion

Objectif : des ports typés sur les bulles, visibles et connectables, y compris dans le tableau enfant.

- [x] Actions journal : `creerPointConnexion(refBulle)("sens")("type"):(refPoint)` ; suppression par `supprimerObjet` ; renommage du type par `definirChamp` (spec §7.1 — implémentée dans cao-history, type dans le champ `typePoint`).
- [x] Inspecteur : point sélectionnable (sens, type éditable, suppression).
- [x] Affichage : les points sont des **éléments du tableau blanc** comme les bulles — position propre, déplaçables, insensibles au pan/zoom (révision utilisateur) ; boutons d'outil « ← Point d'entrée » / « Point de sortie → » + type.
- [x] **Ordre garanti** : une sortie ne passe jamais à gauche d'une entrée du même plateau (bornage au déplacement et à la création).
- [x] **Vue initiale** : un objet **environnement** invisible (unique par projet) porte les points placés à la racine — interactions avec l'environnement avant de plonger (révision utilisateur).
- [x] **Nom + type** (révision utilisateur) : chaque point porte un **nom unique dans sa bulle** (désigné par les programmes du Run, entre guillemets) et un type libre ; deux entrées peuvent partager un type. Nom vide = type, suffixé si besoin ; nom stocké via `renommerObjet` (spec §7.1), éditable dans l'inspecteur et à la création (outil et inspecteur).

**Critères d'acceptation** : une bulle parente avec 2 entrées et 1 sortie typées ; à l'intérieur, des sous-bulles connectées à ces points ; fermer/rouvrir : restitué. — **Terminée sauf câblage des sous-bulles aux points de bord (c'est l'objet de M3 : les câbles)** ; fermer/rouvrir testé.

## Phase M3 — Câbles routables

Objectif : remplacer l'ancien outil « connecter » par le tracé de traits routables.

- [x] Actions journal : `creerCable(refProprietaire)(refSortie)(refEntree):(refCable)`, `ajouterNoeud(refCable)(x)(y):(refNoeud)`, `deplacerNoeud`, `definirTypeSegment(refCable)(index)("droit"|"courbe")` (spec §7.2 implémentée : sens, même type, paire unique, index valide).
- [x] Outil **tracé** : clic sur un port sortie → clics posant des nœuds → clic sur un port entrée du même type (types différents refusés, Échap annule). Les ports cliquables : points du plateau **et pastilles des bulles** (vue externe).
- [x] Segments **droits** par défaut ; outil « type de segment » : clic sur un segment → bascule droit/courbé.
- [x] **Courbé** : spline à tangente continue au nœud adjacent ; nœud port = tangente **horizontale**.
- [x] Sélection/suppression des câbles (inspecteur dédié) ; suppression d'un point ou d'une bulle emporte les câbles raccordés. Déplacement des nœuds : action `deplacerNoeud` prête au cœur, édition directe différée.

**Critères d'acceptation** : deux bulles connectées par un câble à 3 nœuds, segments mixtes, rendu lisse ; l'ensemble historisé et restitué après fermeture/rouverture. — **Terminée** (tests : tracé avec nœud, refus types différents, départ sur pastille, bascule segment, cascade, rejeu).

## Phase M4 — Bibliothèque applicative

Objectif : des bulles réutilisables entre projets, en fonctions avec dépendances.

- [x] Volet **bibliothèque** (niveau application : dossier `~/.cao/bibliotheque/`).
- [x] **Enregistrer** une bulle : paramètres de base + nouveaux paramètres + code début/fin + points (entrées = paramètres, sorties = retours) + sous-bulles + **câbles du plateau** (adresses : index du point / de la sous-bulle ; nœuds et segments courbés recréés à l'insertion). Version incrémentée au ré-enregistrement.
- [x] Représentation **fonction** : nom, paramètres, retours, assemblage (séquence d'appels de fonctions bibliothèque + opérations de base) ; sous-bulles insérées sauvées comme appels (marqueurs `~fonction`/`~version`).
- [x] **Dépendances** : import dans le projet des composants utilisés ; fermeture transitive dans le manifeste `bibliotheque.json` ; cycles refusés.
- [x] **Insérer** depuis le volet : instancie la structure complète dans le projet par les actions du journal (la bibliothèque n'entre jamais dans le journal).

**Critères d'acceptation** : enregistrer une bulle à 2 niveaux qui en utilise une autre de la bibliothèque ; l'insérer dans un second projet ; le second projet importe les deux dépendances transitives. — **Terminée** (tests : roundtrip version, extraction + dépendances, instanciation/rejeu, cycle refusé, enregistrement/insertion/manifeste desktop, câbles extraits et réinstanciés).

### Corrections post-M4 (retours d'utilisation)

- [x] **Câbles dans la bibliothèque** : les câbles du plateau d'une bulle enregistrée suivent la fonction (ils étaient perdus à l'insertion).
- [x] **Sens effectif des points rapportés** (amende M2/M3) : depuis l'intérieur d'une bulle, son entrée est une source et sa sortie un puits — l'entrée de la bulle regardée alimente les entrées des sous-bulles (le cœur valide le sens effectif au rejeu ; l'environnement garde la convention A0).
- [x] **Projets récents** : la page d'accueil liste les dix derniers journaux ouverts ou créés (`~/.cao/projets_recents.json`), les projets disparus sont oubliés.
- [x] **Annuler / rétablir (Ctrl+Z / Ctrl+Y)** : la dernière transaction quitte le journal pour une pile d'annulation en mémoire (cdc §3) ; rétablir la remet à la fin. Rejeu sans ces entrées, refus si le rejeu échoue (racine), pile vidée par une nouvelle manipulation ou une compaction, état de l'éditeur réconcilié (sélection, navigation, tracé).

## Phase M5 — Exécution (Run) — Terminée

Objectif : les codes bash tournent dans Docker, sorties affichées sous les bulles.

- [x] **Assemblage** : écriture des programmes des bulles du plateau courant, dans l'ordre, dans un fichier texte (bornes `#CAO bulle <ref> <nom>` — même les bulles sans code, pour l'ordre `cao-bulle`).
- [x] **Image Docker** MOC : image **embarquée** dans `cao-run` (matérialisée dans `~/.cao/runner`, reconstruite à chaque Run — cache Docker), base `debian:bookworm-slim` sans dépendance externe, **runner** bash (lit le programme ligne par ligne en re-ouvrant le fichier, curseur d'octets — scripts auto-modifiants fiables).
- [x] **Variables d'environnement** : `CAO_PROGRAMME`, `CAO_SORTIES`, `CAO_ERREURS`, `CAO_BULLES`, `CAO_PROJET`, `CAO_BULLE_COURANTE` (mise à jour par le runner ; bouton d'affichage des noms : M1).
- [x] **`sorties.out`** : sorties numérotées `numero|ref|texte` (modèle éprouvé : Jupyter) ; `erreurs.out` : `ref|code|ligne`.
- [x] **Utilitaires de chaînage** dans l'image : `cao-ecrire-sortie "info"` (affichée sous la bulle), `cao-ecrire-sortie "valeur" <sortie>` (affichée + transmise par le point de sortie nommé), `cao-entree <nom>` (valeur reçue sur le point d'entrée nommé, via le câble), `cao-bulle [moi|precedente|prochaine]` (références), `cao-parametres [ref]` (paramètres d'une bulle, défaut : la courante — combiné : `cao-parametres $(cao-bulle precedente)`).
- [x] Relire `sorties.out`/`erreurs.out` et **afficher la sortie sous la bulle** émettrice dans l'app (erreurs en rouge).
- [x] Docker absent : message propre (NF-9). Erreurs d'exécution : signalées sous la bulle.

**Critères d'acceptation** : trois bulles chaînées — la première écrit une sortie, la deuxième la récupère et en écrit une nouvelle, la troisième l'affiche ; dont une bulle dont une ligne modifie le fichier programme ; Run → codes exécutés dans l'ordre, sorties affichées sous les bulles correspondantes. — **Terminée** (tests : intégration Docker réelle — chaînage **par câble** via `cao-entree`, script auto-modifiant, `cao-bulle precedente` + `cao-parametres` ; test desktop Run → sorties sous les bulles ; saut propre si Docker absent).

---

## Phase S2 — Synchronisation type git (après le MOC)

- [ ] Transport git du dossier projet (commit auto des actions, dépôt distant).
- [ ] Push/pull depuis l'UI ; pull déclenche la fusion sémantique (prête depuis S1).
- [ ] UI de résolution de conflits (liste, choix, placement de blocs).
- [ ] Compaction depuis l'UI avec avertissement collaborateurs.

**Critères** : deux clones divergents modifiés, l'un pousse, l'autre tire et fusionne — les deux contributions sont dans le résultat ; conflit résolu manuellement, revalidé par rejeu.

## Reprises ultérieures (sur le socle)

- **Schéma cinématique** (mécanique) : le cœur des actions est prêt et testé (`creerJoint`, `relierJoints`, `fixerDistance`, `creerTrait`, `creerPoint`, `definirRealisation`, catalogue des 8 joints — spec §6.4) ; une première itération UI est archivée.
- **Schéma électronique** : itération archivée (composants à broches, rotation, fiches PDF).
- **Visualiseur 3D**, **manipulation 3D**, **import externe**, **simulation** : compléments de cahier des charges à rédiger avant de démarrer.

---

## Suivi

- Les critères d'acceptation sont cochés dans ce fichier au fil des phases.
- Documents de référence :
  - `docs/cahier-des-charges.md` — le quoi (réécrit v1.0 MOC) ;
  - `docs/choix-technologiques.md` — le avec quoi (Docker, egui, bibliothèque) ;
  - `docs/spec-journal.md` — le format exact (v1 implémentée ; v2 MOC §7) ;
  - ce document — le quand et les critères.
- Recherche (sources consultées pour le plan) : Unreal Blueprints (reroute nodes, wires typés), Node-RED (palette npm, jonctions de wires — node-red/designs#62), Jupyter (modèle de sorties numérotées par exécution), StackExchange/Unix.SE (scripts bash self-modifiants, bufferisation), bollard (API Docker en Rust), crates egui-snarl/egui_graph (éditeurs de nœuds egui).
