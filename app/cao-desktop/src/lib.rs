//! cao-desktop : application desktop du logiciel de CAO fonctionnelle.
//!
//! Toute la logique métier vit dans les crates du cœur (cao-model,
//! cao-journal, cao-history) ; ce crate ne contient que l'orchestration
//! d'interface (NF-3) et la gestion de projet, testable sans affichage.

pub mod application;
pub mod modes;
pub mod projet;
pub mod tableau_blanc;

pub use application::Application;
