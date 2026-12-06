# Choix technologiques

> Statut : v1.0 (réécriture MOC). Décisions revues à chaque phase de la roadmap ; toute révision doit être documentée ici.

## 1. Décision centrale : Rust de bout en bout, cœur séparé de l'UI

Le projet est écrit **principalement en Rust**, conformément à l'objectif initial, avec une règle d'architecture non négociable :

> Le **cœur** (modèle de conception, journal d'actions, fusion, compaction, import/export, exécution) ne dépend **d'aucune bibliothèque d'interface**. L'**UI** est un client du cœur, au même titre qu'un futur serveur.

Justification :

- Le cœur doit pouvoir tourner demain **sur un serveur** (headless) avec une UI distante — décision actée dès maintenant.
- Le journal d'actions est le format de fichier : sa cohérence ne doit jamais dépendre de l'UI.
- Rust offre : typage fort pour un modèle de données intransigeant, tests facilités, performance pour le rejeu du journal, un seul outilchain.

## 2. Organisation du code : workspace multi-crates

```
logiciel-cao/
├── Cargo.toml                # workspace
├── crates/
│   ├── cao-model/            # Modèle de conception en mémoire (objets, bulles,
│   │                         #   points de connexion, hiérarchie, références/IDs)
│   ├── cao-journal/          # Format du journal : parseur, sérialiseur, validation (NF-5)
│   ├── cao-history/          # Rejeu, transactions, fusion (merge), compaction
│   ├── cao-run/              # (MOC, M5) Exécution : assemblage des programmes,
│   │                         #   pilotage Docker, lecture des sorties ; image
│   │                         #   embarquée (runner + utilitaires de chaînage)
│   ├── cao-biblio/           # (MOC, M4) Bibliothèque applicative : fonctions,
│   │                         #   dépendances transitives, instanciation
│   ├── cao-sync/             # (S2) Push/pull type git (transport du dossier projet)
│   └── cao-import/           # (plus tard) Import externe + résultats de simulation
├── app/
│   └── cao-desktop/          # Binaire : application desktop (UI egui) — un projet unique
└── docs/
```

Règles :

- `cao-model` est la seule source de vérité des types de données ; les autres crates cœur la consomment.
- Les crates `cao-*` n'ont **pas** de dépendance vers egui/wgpu.
- L'UI n'écrit **jamais** dans le journal directement : elle émet des intentions d'action, le cœur les transforme en actions du journal.
- L'application unifiée n'a **pas de modes** : un projet contient toute la conception (NF-4).

## 3. Interface utilisateur : egui + wgpu

**Décision : `egui` (via `eframe`) pour l'UI, `wgpu` pour le rendu 3D (futur).**

### 3.1 Pourquoi egui

- **Tableaux blancs et éditeurs de diagrammes** : le mode immédiat d'egui est idéal pour dessiner librement bulles, points de connexion et câbles routables, gérer pan/zoom, hit-testing, drag&drop — notre cas d'usage principal.
- **Un seul langage** : toute la logique d'UI reste en Rust.
- **Écosystème 3D** : intégration directe de `wgpu` dans une fenêtre egui (`egui-wgpu`) pour les visualiseurs futurs.
- **Linux first** : support X11 et Wayland correct, packaging simple (un binaire).
- Maturité suffisante : projets de production notables (ex. Rerun) utilisent egui+wgpu.

### 3.2 Alternatives écartées

| Option | Verdict | Raison |
|---|---|---|
| **Tauri + UI web (TS)** | Écartée en v0 | Deux langages et un pont ; nous voulons du 100 % Rust et une UI très « canvas » |
| **Iced** | Écartée | Moins mature pour des canevas libres custom |
| **GTK4-rs** | Écartée | Liée à GNOME, rendu 3D moins direct |
| **Slint** | Écartée | Orientée UI déclarative embarquée |

### 3.3 Éditeurs de nœuds : construire plutôt qu'adopter

Des crates d'éditeurs de graphes egui existent (`egui-snarl` — nœuds + fils, serde ; `egui_graph` ; `nodui` ; `egui_node_editor`). **Décision MOC : ne pas les adopter** et étendre notre composant tableau blanc :

- nos données font autorité (le journal rejoué) ; un crate impose sa structure de graphe et sa sérialisation — double source de vérité ;
- il nous faut des interactions spécifiques (nœuds de câble, segments droit/courbé, tangence aux ports, héritage des points dans le tableau enfant) ;
- l'existant archivé (pan/zoom, hit-testing, sélection, variantes) couvre déjà 80 % du besoin.

Références d'inspiration (recherches) : Unreal Blueprints (pins typés, **reroute nodes** = nos nœuds de câble), Node-RED (discussion `node-red/designs#62` sur les jonctions de wires), LabVIEW.

### 3.4 Rendu 3D

Différé (hors MOC). wgpu + `glam` quand la phase arrivera ; le noyau géométrique exact (B-Rep) reste une décision différée (§6.2).

## 4. Journal d'actions, fusion, compaction — inchangé

- **Parseur maison** du format `action(entrées):(sorties);` dans `cao-journal` (NF-5 : analysable par des outils tiers).
- **Rejeu** déterministe (NF-6), round-trip testé.
- **Fusion** : entrelacement par préfixe commun, blocs, conflits.
- **Compaction** : réécriture manuelle + point de convergence (empreinte FNV-1a).
- **IDs** : UUID v7 (triables par temps).
- Les briques MOC (points, câbles, code bash, paramètres libres) sont de nouvelles **actions/champs** du journal (spec-journal §7) : fusion et compaction gratuites.

## 5. Synchronisation type git (S2, inchangée dans son principe)

git comme transport (`git2-rs` dans `cao-sync`) ; la fusion sémantique reste faite par notre cœur, jamais par git. Long terme : protocole natif optionnel.

## 6. Exécution des programmes en conteneur (MOC, M5) — NOUVEAU

### 6.1 Modèle

Le Run assemble les codes bash des bulles dans un **fichier programme**, l'exécute dans un **conteneur Docker**, et récupère les **sorties**. Recherches menées (voir roadmap « Suivi ») : ce modèle s'inspire de Jupyter (sorties numérotées liées à la cellule émettrice) et des moteurs de workflow (artefacts d'exécution).

### 6.2 Pilotage Docker

| Option | Verdict |
|---|---|
| **CLI `docker` via `std::process::Command`** | **Décision MOC** : simple, synchrone, aucun runtime async requis ; `docker run --rm -v … -e …` + `docker cp` |
| `bollard` (API Docker en Rust, async, Docker **et Podman**) | Recommandé ensuite : contrôles fins (logs en flux, arrêt, santé) ; impose un runtime tokio dans `cao-exec` |

### 6.3 Runner et scripts auto-modifiants

- Le conteneur exécute un **runner** bash (entrypoint de l'image MOC) qui **lit le programme ligne par ligne en ré-ouvrant le fichier à chaque ligne** (curseur d'octets). Motif : bash bufferise ses lectures de script de façon non fiable (Unix.SE/SO : comportement dépendant de la version) ; la religne-à-ligne du runner rend les **scripts auto-modifiants** bien définis (une ligne modifie le fichier → les lignes suivantes sont relues modifiées).
- Le runner **marque les bornes de chaque bulle** dans le programme et met à jour `CAO_BULLE_COURANTE` en entrant dans chaque section.
- **Variables d'environnement** exposées au conteneur (bouton d'affichage dans l'UI) :
  - `CAO_PROGRAMME` : chemin du fichier programme dans le conteneur ;
  - `CAO_SORTIES` : chemin du fichier `sorties.out` à écrire (info affichée sous la bulle) ;
  - `CAO_VALEURS` : chemin du fichier `valeurs.out` (valeurs des points de sortie, `ref|nom|valeur`) ;
  - `CAO_LIAISONS` : chemin du fichier `liaisons.txt` (câbles du plateau, `LIAISON <ref source> <nom source> <ref cible> <nom cible>`) ;
  - `CAO_ERREURS` : chemin du fichier `erreurs.out` (`ref|code|ligne`) ;
  - `CAO_BULLES` : chemin du fichier `bulles.txt` (données des bulles : noms, points, paramètres) ;
  - `CAO_PROJET` : nom du projet (journalisation) ;
  - `CAO_BULLE_COURANTE` : identifiant de la bulle en cours d'exécution (mise à jour par le runner).
- **Programmes utilitaires livrés dans l'image** (le chaînage passe par les **câbles** : un point y est désigné par son **nom**, unique dans sa bulle — passé entre guillemets pour admettre les espaces) :
  - `cao-ecrire-sortie "info"` : affiche l'info sous la bulle lors du Run (`numero|ref|texte` dans `$CAO_SORTIES`) ;
  - `cao-ecrire-sortie "valeur" "<nom de sortie>"` : en plus, transmet la valeur par le point de sortie nommé (qui doit exister sur la bulle) — `ref|nom|valeur` dans `$CAO_VALEURS` ;
  - `cao-entree "<nom d'entrée>"` : imprime la valeur reçue sur le point d'entrée nommé — celle écrite par la bulle reliée par le câble (`$CAO_LIAISONS` + `$CAO_VALEURS`) ;
  - `cao-bulle [moi|precedente|prochaine]` : référence d'une bulle, dans l'ordre du programme ;
  - `cao-parametres [ref]` : tous les paramètres d'une bulle (`nom=valeur` par ligne, défaut : la courante) ; `cao-parametres "<nom>" [ref]` : la valeur du paramètre nommé (guillemets : le nom peut contenir des espaces).
- Image MOC : base `debian:bookworm-slim` (bash + coreutils) ; le runner et les utilitaires sont **embarqués dans la crate `cao-run`** (matérialisés dans `~/.cao/runner`, image reconstruite à chaque Run).

### 6.4 Sorties

- `sorties.out` : lignes `numero|ref|texte` — l'info affichée sous la bulle émettrice (modèle Jupyter : sorties numérotées liées à la cellule).
- `valeurs.out` : lignes `ref|nom|valeur` — les valeurs transmises par les points de sortie nommés (`cao-entree` les relit par le câble).
- L'application relit ces fichiers après exécution et affiche chaque sortie **sous la bulle** émettrice ; les erreurs d'exécution sont signalées de la même façon.

## 7. Bibliothèque applicative (MOC, M4) — NOUVEAU

- **Stockage** : dossier applicatif `~/.cao/bibliotheque/` (niveau application, hors projets). Recommandation de format : **JSON** (un fichier par bulle enregistrée) — lisible, diffable, serde en Rust ; un manifeste (index + dépendances) par bulle.
- **Modèle « fonctions »** (décision CDC §4.5) : une bulle enregistrée = une fonction (nom, paramètres, retours, corps = assemblage d'appels aux autres fonctions de bibliothèque + actions de base). Modèle validé par l'existant : Node-RED (palette npm, `package.json` par projet, dépendances transitives).
- **Import projet** : le projet référence les fonctions de bibliothèque utilisées (fermeture transitive) ; l'insertion **génère les actions** dans le journal du projet (la bibliothèque n'entre jamais dans le journal — spec-journal §7 note).

## 8. Décisions différées (avec recommandation)

1. **Serveur de collaboration** : `cao-server` (axum) quand le besoin arrivera.
2. **Noyau géométrique** (3D) : `opencascade` bindings si LGPL convient, ou Fornjot. Décision en phase 3D.
3. **Simulation** : exécution pilotée + import de résultats ; format d'échange à choisir.
4. **Licence** : privé sans licence tant que non publié ; recommandation GPL-3.0 (protection) ou Apache-2.0 (adoption).
5. **Sorties en flux** (temps réel pendant le Run) vs lecture différée : décision en M5 (le CLI donne déjà `docker logs` en attaché).

## 9. Outillage de développement

| Besoin | Outil |
|---|---|
| Build, tests | `cargo` (workspace), `cargo test` |
| Qualité | `rustfmt`, `clippy` (CI bloquante), `cargo-deny` |
| CI | GitHub Actions : build + tests + clippy + fmt sur Linux |
| Documentation | `cargo doc` + les documents de `docs/` |
| Journal | Tests snapshot du format (fichiers d'exemple rejoués et comparés) |
| Conteneur | Dockerfile de l'image MOC versionné dans le dépôt, testé en CI (facultatif si runner indisponible) |

## 10. Récapitulatif

| Domaine | Choix |
|---|---|
| Langage | Rust (édition 2021) |
| UI desktop | egui (eframe), un projet unique sans modes |
| Éditeur de nœuds | composant tableau blanc maison (pas de crate graphe) |
| Rendu 3D | différé (wgpu + glam) |
| Journal | parseur maison, texte UTF-8, UUID v7 |
| Fusion/compaction | maison (déjà implémentées) |
| Exécution (M5) | Docker via CLI ; runner bash dans l'image ; env `CAO_*` ; `sorties.out` |
| Bibliothèque (M4) | JSON + serde, `~/.cao/bibliotheque/`, dépendances transitives |
| Sync (S2) | git2-rs (transport), fusion sémantique maison |
| Serveur (futur) | axum |
| CI | GitHub Actions |
