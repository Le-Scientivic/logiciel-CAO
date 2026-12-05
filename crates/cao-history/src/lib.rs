//! cao-history : moteur d'historique du journal d'actions.
//!
//! Ce crate donne au journal sa vie : rejeu déterministe vers un modèle
//! en mémoire, émission d'actions par transactions, fusion de journaux
//! divergents (modèle « push/pull » type git) et compaction manuelle.
//! Il est indépendant de toute interface (NF-3).

pub mod compaction;
pub mod fusion;
pub mod modele;
pub mod rejeu;
pub mod transaction;

pub use compaction::{compacter, empreinte_fnv1a, ResultatCompaction};
pub use fusion::{fusionner, Bloc, Categorie, Conflit, Cote, ErreurFusion, Fusion};
pub use modele::{
    Cable, Fleche, Modele, PointConnexion, PointLiaison, Realisation, CATALOGUE_JOINTS,
    CATALOGUE_TYPES_REALISATION,
};
pub use rejeu::{appliquer, rejouer, ErreurRejeu};
pub use transaction::{ErreurTransaction, Transaction};
