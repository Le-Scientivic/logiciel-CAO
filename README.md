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

## État du projet

Phases 0 et 1 de la feuille de route terminées : format du journal d'actions (`fmlog`) spécifié et implémenté, et moteur d'historique complet dans `cao-history` — rejeu déterministe, transactions d'émission, fusion multi-utilisateurs (blocs, conflits, revalidation) et compaction avec marque de convergence. Prochaine étape : phase 2, la coquille applicative desktop (egui).

## Licence

À déterminer (voir question ouverte n°1 du cahier des charges).
