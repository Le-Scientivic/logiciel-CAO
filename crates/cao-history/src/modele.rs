//! Modèle de conception en mémoire, résultat du rejeu du journal.
//!
//! Le modèle est l'état vivant reconstruit depuis le journal ; les
//! objets supprimés y restent marqués (l'historique n'oublie jamais),
//! la [`Modele::vue_vivante`] en donne la vue nettoyée.

use cao_model::{Objet, Ref};
use std::collections::BTreeMap;

/// Catalogue des joints normalisés v1 (spec-journal §6.4).
pub const CATALOGUE_JOINTS: [&str; 8] = [
    "pivot",
    "glissiere",
    "ponctuelle",
    "appuiPlan",
    "rotule",
    "encastrement",
    "pivotGlissant",
    "helicoidale",
];

/// Types de réalisation d'un joint (spec-journal §6.4).
pub const CATALOGUE_TYPES_REALISATION: [&str; 2] = ["sousSchema", "representation3d"];

/// Coordonnées 3D.
pub type Coordonnees = (f64, f64, f64);

/// Un trait (pièce à interfacer), par ses deux extrémités.
pub type Trait = (Coordonnees, Coordonnees);

/// Flèche typée (flux) entre deux objets (spec-journal §6.2).
#[derive(Debug, Clone, PartialEq)]
pub struct Fleche {
    /// Objet source du flux.
    pub source: Ref,
    /// Objet cible du flux.
    pub cible: Ref,
    /// Type du flux (ex. `"energie"`).
    pub type_flux: String,
}

/// Point de liaison entre deux traits, avec ses coordonnées.
#[derive(Debug, Clone, PartialEq)]
pub struct PointLiaison {
    /// Premier trait interfaced.
    pub trait_a: Ref,
    /// Second trait interfaced.
    pub trait_b: Ref,
    /// Coordonnées du point.
    pub coordonnees: Coordonnees,
}

/// Réalisation associée à un joint : sous-schéma cinématique ou
/// représentation 3D.
#[derive(Debug, Clone, PartialEq)]
pub struct Realisation {
    /// Type de réalisation (`sousSchema` ou `representation3d`).
    pub type_realisation: String,
    /// Référence du contenu de réalisation.
    pub contenu: Ref,
}

/// Point de connexion typé sur une bulle (spec-journal §7.1) : entrée
/// (`"entree"`, affichée à gauche) ou sortie (`"sortie"`, à droite).
/// Le type du point vit dans le champ `typePoint` de l'objet.
#[derive(Debug, Clone, PartialEq)]
pub struct PointConnexion {
    /// La bulle porteuse.
    pub bulle: Ref,
    /// Le sens : `"entree"` ou `"sortie"`.
    pub sens: String,
}

/// Câble routable entre un point de sortie et un point d'entrée de
/// même type (spec-journal §7.2). Le chemin est : sortie, nœuds
/// intermédiaires dans l'ordre du tracé, entrée. Chaque segment est
/// `droit` par défaut ; `courbe` = spline tangente au segment adjacent
/// (tangente horizontale aux points de connexion).
#[derive(Debug, Clone, PartialEq)]
pub struct Cable {
    /// Le point de sortie (départ du tracé).
    pub sortie: Ref,
    /// Le point d'entrée (arrivée du tracé).
    pub entree: Ref,
    /// Les nœuds intermédiaires, dans l'ordre du tracé.
    pub noeuds: Vec<Ref>,
    /// Type des segments par index (`"courbe"` quand présent, `droit`
    /// sinon) : `0..=noeuds.len()`.
    pub types_segments: BTreeMap<usize, String>,
}

/// Modèle de conception en mémoire.
///
/// Toutes les collections sont ordonnées ([`BTreeMap`]) pour garantir
/// un rejeu déterministe (NF-6) et des comparaisons stables en test.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Modele {
    /// Tous les objets, y compris supprimés (marqués `supprime`).
    pub objets: BTreeMap<Ref, Objet>,
    /// Index parent → enfants directs (y compris supprimés).
    pub enfants: BTreeMap<Ref, Vec<Ref>>,
    /// Champs nommés par objet (definirChamp, spec-journal §6.1).
    pub champs: BTreeMap<Ref, BTreeMap<String, String>>,
    /// Positions dans le tableau blanc parent.
    pub positions: BTreeMap<Ref, (f64, f64)>,
    /// Flèches (flux) par référence.
    pub fleches: BTreeMap<Ref, Fleche>,
    /// Paires de flèches reliées (spec-journal §6.2).
    pub liaisons_fleches: Vec<(Ref, Ref)>,
    /// Type de joint normalisé par joint (spec-journal §6.4).
    pub types_joint: BTreeMap<Ref, String>,
    /// Paires de joints reliés.
    pub liaisons_joints: Vec<(Ref, Ref)>,
    /// Traits (pièces à interfacer) : extrémités 3D.
    pub traits: BTreeMap<Ref, Trait>,
    /// Points de liaison entre traits.
    pub points: BTreeMap<Ref, PointLiaison>,
    /// Points de connexion typés sur les bulles (spec-journal §7.1).
    pub points_connexion: BTreeMap<Ref, PointConnexion>,
    /// Câbles routables par référence (spec-journal §7.2).
    pub cables: BTreeMap<Ref, Cable>,
    /// Distances par paire d'objets (paire ordonnée par référence).
    pub distances: BTreeMap<(Ref, Ref), f64>,
    /// Réalisations par joint.
    pub realisations: BTreeMap<Ref, Realisation>,
    /// Variantes par élément concerné (ordre de création conservé).
    pub variantes: BTreeMap<Ref, Vec<Ref>>,
    /// Variante active par élément concerné.
    pub variante_active: BTreeMap<Ref, Ref>,
}

impl Modele {
    /// L'objet vivant (non supprimé) correspondant à la référence.
    pub fn objet_vivant(&self, reference: &Ref) -> Option<&Objet> {
        self.objets.get(reference).filter(|objet| !objet.supprime)
    }

    /// Enregistre un objet et met à jour l'index des enfants.
    pub fn creer(&mut self, objet: Objet) {
        if let Some(parent) = &objet.parent {
            self.enfants
                .entry(parent.clone())
                .or_default()
                .push(objet.id.clone());
        }
        self.objets.insert(objet.id.clone(), objet);
    }

    /// Vue vivante du modèle : objets supprimés et toute trace qui les
    /// référence (flèches, liaisons, points, distances, variantes...)
    /// en sont retirés. C'est l'état « utile », celui que la compaction
    /// préserve et que l'interface affichera.
    pub fn vue_vivante(&self) -> Modele {
        let vivant = |reference: &Ref| {
            self.objets
                .get(reference)
                .is_some_and(|objet| !objet.supprime)
        };
        let vivants = |paire: &(Ref, Ref)| vivant(&paire.0) && vivant(&paire.1);

        Modele {
            objets: self
                .objets
                .iter()
                .filter(|(_, objet)| !objet.supprime)
                .map(|(reference, objet)| (reference.clone(), objet.clone()))
                .collect(),
            enfants: self
                .enfants
                .iter()
                .filter(|(parent, _)| vivant(parent))
                .map(|(parent, enfants)| {
                    (
                        parent.clone(),
                        enfants
                            .iter()
                            .filter(|enfant| vivant(enfant))
                            .cloned()
                            .collect(),
                    )
                })
                .collect(),
            champs: self
                .champs
                .iter()
                .filter(|(reference, _)| vivant(reference))
                .map(|(reference, champs)| (reference.clone(), champs.clone()))
                .collect(),
            positions: self
                .positions
                .iter()
                .filter(|(reference, _)| vivant(reference))
                .map(|(reference, position)| (reference.clone(), *position))
                .collect(),
            fleches: self
                .fleches
                .iter()
                .filter(|(reference, fleche)| {
                    vivant(reference) && vivant(&fleche.source) && vivant(&fleche.cible)
                })
                .map(|(reference, fleche)| (reference.clone(), fleche.clone()))
                .collect(),
            liaisons_fleches: self
                .liaisons_fleches
                .iter()
                .filter(|paire| vivants(paire))
                .cloned()
                .collect(),
            types_joint: self
                .types_joint
                .iter()
                .filter(|(reference, _)| vivant(reference))
                .map(|(reference, type_joint)| (reference.clone(), type_joint.clone()))
                .collect(),
            liaisons_joints: self
                .liaisons_joints
                .iter()
                .filter(|paire| vivants(paire))
                .cloned()
                .collect(),
            traits: self
                .traits
                .iter()
                .filter(|(reference, _)| vivant(reference))
                .map(|(reference, trait_)| (reference.clone(), *trait_))
                .collect(),
            points: self
                .points
                .iter()
                .filter(|(reference, point)| {
                    vivant(reference) && vivant(&point.trait_a) && vivant(&point.trait_b)
                })
                .map(|(reference, point)| (reference.clone(), point.clone()))
                .collect(),
            points_connexion: self
                .points_connexion
                .iter()
                .filter(|(reference, point)| vivant(reference) && vivant(&point.bulle))
                .map(|(reference, point)| (reference.clone(), point.clone()))
                .collect(),
            cables: self
                .cables
                .iter()
                .filter(|(reference, cable)| {
                    vivant(reference)
                        && vivant(&cable.sortie)
                        && vivant(&cable.entree)
                        && cable.noeuds.iter().all(vivant)
                })
                .map(|(reference, cable)| (reference.clone(), cable.clone()))
                .collect(),
            distances: self
                .distances
                .iter()
                .filter(|(paire, _)| vivants(paire))
                .map(|(paire, distance)| (paire.clone(), *distance))
                .collect(),
            realisations: self
                .realisations
                .iter()
                .filter(|(joint, _)| vivant(joint))
                .map(|(joint, realisation)| (joint.clone(), realisation.clone()))
                .collect(),
            variantes: self
                .variantes
                .iter()
                .filter(|(cible, _)| vivant(cible))
                .map(|(cible, liste)| {
                    (
                        cible.clone(),
                        liste
                            .iter()
                            .filter(|variante| vivant(variante))
                            .cloned()
                            .collect(),
                    )
                })
                .collect(),
            variante_active: self
                .variante_active
                .iter()
                .filter(|(cible, variante)| vivant(cible) && vivant(variante))
                .map(|(cible, variante)| (cible.clone(), variante.clone()))
                .collect(),
        }
    }
}
