# logiciel-CAO

Un logiciel open source de **conception fonctionnelle** — on conçoit d'abord ce que le système *fait* (analyse fonctionnelle A0), puis chaque bulle descend vers sa réalisation : du code, de l'électronique, de la mécanique... **tout dans un même projet**, sans modes séparés.

Caractéristiques fondatrices :

- **Historique collaboratif intégré au fichier** : le projet est un journal texte d'actions (`action(entrées):(sorties);`, format `fmlog`), fusionnable entre utilisateurs et compactable à la demande.
- **Tableaux blancs navigables** : on entre dans chaque bulle (double-clic) pour la détailler au niveau inférieur.
- **Points de connexion typés et câbles routables** : entrées à gauche, sorties à droite, types libres (tension, integer, énergie méca...) ; câbles à nœuds, segments droits ou courbes (splines tangentes).
- **Bibliothèque applicative** : des bulles réutilisables entre projets, représentées en fonctions avec dépendances.
- **Exécution** : bouton Run — les codes bash des bulles s'exécutent dans un conteneur Docker, les sorties s'affichent sous les bulles.

> Itération actuelle : **MOC** (maquette opérationnelle de concept). L'application précédente (modes séparés, éditeur électronique) est archivée sur la branche `archive/appli-modes-pre-moc`.

## Documentation

- [Cahier des charges](docs/cahier-des-charges.md) — le quoi : périmètre MOC, points de connexion, bibliothèque, exécution.
- [Choix technologiques](docs/choix-technologiques.md) — le avec quoi : Rust, egui, Docker, bibliothèque JSON.
- [Feuille de route](docs/roadmap.md) — le quand : phases M1-M5, critères d'acceptation, sources des recherches.
- [Spécification du journal](docs/spec-journal.md) — le format exact : catalogue v1 implémenté, v2 MOC prévu.

## État du projet

Socle terminé et testé : format `fmlog` (parseur, round-trip), moteur d'historique complet dans `cao-history` (rejeu déterministe, transactions, fusion sémantique, compaction). **M1-M5 terminées** : application unifiée (un projet, pas de modes), bulles A0 enrichies (paramètres libres, code bash début/fin, variables d'exécution), points de connexion typés déplaçables (outil + inspecteur, objet environnement ; sens effectif inversé pour les points rapportés vus de l'intérieur), **câbles routables** (tracé sortie → nœuds → entrée, segments droit/courbé spline tangente), **bibliothèque applicative** (volet, enregistrement d'une bulle en fonction versionnée — sous-bulles et câbles compris, dépendances transitives notées dans `bibliotheque.json`, insertion par le journal) et **Run** : les codes bash des bulles s'exécutent dans un conteneur Docker (image embarquée, runner ligne par ligne, scripts auto-modifiants), sorties et erreurs affichées sous les bulles ; le chaînage passe par les **câbles** — `cao-ecrire-sortie "valeur" <sortie>` émet par un point de sortie nommé, `cao-entree <nom>` le reçoit sur l'entrée reliée ; avec `cao-bulle moi|precedente|prochaine` et `cao-parametres`. Page d'accueil avec projets récents. Suite : phase S2 (synchronisation type git) — voir la feuille de route.

## Lancer l'application

```bash
cargo run -p cao-desktop
```

Linux requis : Wayland ou X11. Pour le Run (phase M5) : **Docker**.

## Licence

À déterminer — le projet reste privé sans licence pendant le développement (question ouverte n°1 du cahier des charges).
