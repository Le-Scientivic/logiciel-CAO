# logiciel-CAO

Un logiciel de CAO open source avec un nouveau paradigme : une **conception fonctionnelle** des produits — on conçoit d'abord ce que le produit *fait* (analyse fonctionnelle A0, schémas cinématiques), avant de concevoir ce qu'il *est* (modèle 3D).

Caractéristiques fondatrices :

- **Historique collaboratif intégré au fichier** : le projet est un journal texte d'actions (`action(entrées):(sorties);`), fusionnable entre utilisateurs (modèle push/pull type git) et compactable à la demande.
- **Tableaux blancs navigables** : on entre dans chaque élément (bulle, joint...) pour le détailler au niveau inférieur.
- **Variantes natives** : plusieurs solutions alternatives pour un même besoin, avec navigation et compteur.
- **Socle multi-modes** : la modélisation 3D est le premier mode ; d'autres (programmation, simulation) s'y brancheront.

## Documentation

- [Cahier des charges](docs/cahier-des-charges.md) — le quoi : exigences fonctionnelles et non fonctionnelles.
- [Choix technologiques](docs/choix-technologiques.md) — le avec quoi : Rust, egui, wgpu, organisation du code.
- [Feuille de route](docs/roadmap.md) — le quand : phases, critères d'acceptation, suivi.

## Lancer l'application

```bash
cargo run -p cao-desktop
```

Linux requis : Wayland ou X11 (dialogues via le portail XDG, présent sur les bureaux modernes).

## État du projet

Phases 0 à 3 de la feuille de route terminées : format du journal d'actions (`fmlog`) spécifié et implémenté, moteur d'historique complet dans `cao-history` (rejeu, transactions, fusion, compaction), application desktop egui avec page d'accueil des modes, gestion de projet, tableau blanc, inspecteur et panneau journal — et **éditeur de diagramme A0** : bulles avec contraintes/action/élément réalisateur, flèches typées reliables, navigation par niveaux (double-clic pour entrer, clic pour sélectionner), variantes avec compteur et suppression historisée. Prochaine étape : phase 4, l'éditeur de schéma cinématique.

## Licence

À déterminer (voir question ouverte n°1 du cahier des charges).
