# Choix technologiques

> Statut : v0.1. Décisions revues à chaque phase de la roadmap ; toute révision doit être documentée ici.

## 1. Décision centrale : Rust de bout en bout, cœur séparé de l'UI

Le projet est écrit **principalement en Rust**, conformément à l'objectif initial, avec une règle d'architecture non négociable :

> Le **cœur** (modèle de conception, journal d'actions, fusion, compaction, import/export, géométrie) ne dépend **d'aucune bibliothèque d'interface**. L'**UI** est un client du cœur, au même titre qu'un futur serveur.

Justification :

- Le cœur doit pouvoir tourner demain **sur un serveur** (headless) avec une UI distante — décision actée dès maintenant.
- Le journal d'actions est le format de fichier : sa cohérence ne doit jamais dépendre de l'UI.
- Rust offre : typage fort pour un modèle de données intransigeant, tests facilités, performance pour le rejeu du journal et le rendu 3D, un seul outilchain.

## 2. Organisation du code : workspace multi-crates

```
logiciel-cao/
├── Cargo.toml                # workspace
├── crates/
│   ├── cao-model/            # Modèle de conception en mémoire (objets, bulles, joints,
│   │                         #   variantes, hiérarchie, références/IDs)
│   ├── cao-journal/          # Format du journal : parseur, sérialiseur, validation (NF-5)
│   ├── cao-history/          # Rejeu, transactions, undo, fusion (merge), compaction
│   ├── cao-sync/             # Push/pull type git (transport du dossier projet)
│   ├── cao-geom/             # Géométrie et cinématique (points, distances, joints, plus
│   │                         #   tard triangulation pour le rendu)
│   └── cao-import/           # Import externe + intégration de résultats de simulation
├── app/
│   └── cao-desktop/          # Binaire : application desktop (UI egui)
└── docs/
```

Règles :

- `cao-model` est la seule source de vérité des types de données ; les autres crates cœur la consomment.
- Les crates `cao-*` n'ont **pas** de dépendance vers egui/wgpu.
- L'UI n'écrit **jamais** dans le journal directement : elle émet des intentions d'action, le cœur les transforme en actions du journal.

## 3. Interface utilisateur : egui + wgpu

**Décision : `egui` (via `eframe`) pour l'UI, `wgpu` pour le rendu 3D.**

### 3.1 Pourquoi egui

- **Tableaux blancs et éditeurs de diagrammes** (A0, schémas cinématiques) : le mode immédiat d'egui est idéal pour dessiner librement des bulles, flèches et joints, gérer pan/zoom, hit-testing, drag&drop — exactement notre cas d'usage principal.
- **Un seul langage** : pas de front TypeScript ni de pont JS↔Rust à maintenir ; toute la logique d'UI reste en Rust, cohérent avec l'objectif « principalement en Rust ».
- **Écosystème 3D** : intégration directe de `wgpu` à l'intérieur d'une fenêtre egui (`egui-wgpu`) pour les visualiseurs 3D.
- **Linux first** : support X11 et Wayland correct, packaging simple (un binaire), pas de toolchain web nécessaire en v0.
- Maturité suffisante : projets de production notables (ex. Rerun) utilisent egui+wgpu.

### 3.2 Alternatives écartées

| Option | Verdict | Raison |
|---|---|---|
| **Tauri + UI web (TS)** | Écartée en v0 | Excellente pour du desktop avec UI web, mais impose deux langages et un pont ; nous voulons du 100 % Rust et une UI très « canvas » |
| **Iced** | Écartée | Très bon pour formulaires, moins mature pour des canevas libres custom et pour l'intégration 3D |
| **GTK4-rs** | Écartée | Liée à l'écosystème GNOME, portabilité et rendu 3D moins directs |
| **Slint** | Écartée | Orientée UI déclarative embarquée, moins adapté au canevas libre |
| **Application web (WASM)** | Plus tard | Reste possible : egui compile en WASM ; l'UI desktop pourrait être réutilisée. Le cœur étant déjà découplé, la porte reste ouverte |

### 3.3 Rendu 3D

- **wgpu** directement (pas de moteur de jeu type Bevy en v0) : nos visualiseurs 3D (schéma cinématique 3D, modèle 3D) sont des visualisations paramétriques, pas des scènes de jeu. Nous gardons la main sur caméra, grilles, axes et symboles de joints.
- Bibliothèques d'aide utiles : `glam` (maths), `camera_controller` maison simple (orbit/zoom) ; triangulation des volumes dans `cao-geom`.
- Le **noyau géométrique exact** (B-Rep complet type OpenCascade) est **différé** : la v0 n'a pas besoin d'opérations booléennes. Le choix est documenté au §6.2.

## 4. Journal d'actions, fusion, compaction

- **Parseur maison** du format `action(entrées):(sorties);` : grammaire LL très simple, un lexer/parser écrit à la main dans `cao-journal`, sans générateur (pest/LALR) — le format doit rester trivialement analysable par des outils tiers, c'est une garantie de pérennité (NF-5).
- **Rejeu** : le modèle est reconstruit en rejouant le journal ; le rejeu est déterministe (NF-6) et testé par round-trip (écrire → relire → rejouer → comparer).
- **Fusion** : algorithme d'entrelacement par graphe de dépendances (une action dépend d'une autre si elle consomme une sortie de celle-ci). Conflits = actions concurrentes touchant le même objet avec des effets incompatibles.
- **Compaction** : passe de réécriture du journal produisant un journal minimal + un « point de convergence » horodaté.
- **IDs** : identifiants d'objets uniques générés côté client (UUID v7 — triables par temps, ce qui aide à ordonner le journal).

## 5. Synchronisation type git

**Décision v1 : git comme transport.**

- Le dossier projet est un dépôt git ; le journal d'actions est un fichier texte dedans (les journaux en append-only se « merge » mal au niveau texte, donc git se contente de transporter, **jamais de fusionner** : les branches sont résolues par notre fusion sémantique).
- Bibliothèque : **`git2-rs`** (libgit2) dans `cao-sync` : init, remote, commit, push, pull, sans dépendre du binaire git installé.
- Pour éviter les conflits texte git sur le journal : une transaction = une ligne (ou un petit fichier) ; en cas de conflit texte, on accepte les deux versions et on laisse notre mergeur sémantique décider.
- **Long terme** : protocole natif client/serveur (voir §6.3), le modèle mental « dépôt distant + push/pull » restant inchangé.

## 6. Décisions différées (avec recommandation)

1. **Serveur de collaboration** : quand le besoin arrivera — un binaire `cao-server` (framework HTTP recommandé : `axum`) exposant le cœur via API REST/WebSocket. Le cœur étant déjà découplé, rien à refaire.
2. **Noyau géométrique** pour le vrai modelage 3D : recommandation **`opencascade-sys`/`opencascade` (bindings Rust d'OpenCascade)** si la licence (LGPL) convient ; alternative à suivre : **Fornjot** (noyau Rust natif, encore jeune). Décision en phase « manipulation 3D » de la roadmap.
3. **Simulation** : intégration de solveurs externes via exécution pilotée (`std::process`) puis import des résultats ; format d'échange (CSV/JSON/HDF5) à choisir au moment de la phase concernée.
4. **Licence du projet** : décision v0.1 — projet privé sans licence tant qu'il n'est pas publié. Pour la publication future, recommandation : **GPL-3.0** pour garantir que le projet et ses dérivés restent open source, ou **Apache-2.0** si l'adoption industrielle est prioritaire.

## 7. Outillage de développement

| Besoin | Outil |
|---|---|
| Build, tests | `cargo` (workspace), `cargo test` |
| Qualité | `rustfmt`, `clippy` (CI bloquante), `cargo-deny` (audit licences/vulnérabilités) |
| CI | GitHub Actions : build + tests + clippy + fmt sur Linux |
| Documentation | `cargo doc` + les documents de `docs/` |
| Journal | Tests snapshot du format (fichiers d'exemple rejoués et comparés) |
| Versionnage | SemVer pour les crates ; le format du journal porte son propre numéro de version |

## 8. Récapitulatif

| Domaine | Choix |
|---|---|
| Langage | Rust (édition 2021) |
| UI desktop | egui (eframe) |
| Rendu 3D | wgpu (+ glam) |
| Maths | `glam` |
| Journal | parseur maison, texte UTF-8 |
| IDs | UUID v7 |
| Sync | git2-rs (transport), fusion sémantique maison |
| Serveur (futur) | axum |
| CI | GitHub Actions |
