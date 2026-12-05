//! cao-model : types fondamentaux du modèle de conception.
//!
//! Ce crate est la source de vérité des données du cœur : références,
//! valeurs d'actions, types d'objets. Il ne dépend d'aucune interface ni
//! d'aucune entrée/sortie (exigence NF-3 du cahier des charges).
//!
//! La spécification du format du journal, qui utilise ces types, est dans
//! `docs/spec-journal.md`.

use std::fmt;

/// Référence réservée désignant le conteneur racine virtuel
/// (spec-journal §4) : seul parent accepté pour créer un objet de
/// premier niveau.
pub const REF_RACINE: &str = "racine";

/// Référence unique vers un objet du modèle. Les références ne sont jamais
/// réutilisées (spec-journal §4).
///
/// La forme canonique générée par l'application est un UUID v7 (triable
/// par temps, utile pour ordonner le journal). Les fichiers écrits à la
/// main peuvent utiliser des identifiants lisibles (`bulle-1`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Ref(String);

impl Ref {
    /// Génère une nouvelle référence (UUID v7).
    pub fn nouvelle() -> Self {
        Self(uuid::Uuid::now_v7().to_string())
    }

    /// Adapte une chaîne existante en référence. La validation
    /// syntaxique se fait à l'analyse du journal, pas ici.
    pub fn depuis_chaine(chaine: impl Into<String>) -> Self {
        Self(chaine.into())
    }

    /// La référence du conteneur racine virtuel.
    pub fn racine() -> Self {
        Self(REF_RACINE.into())
    }

    /// La référence sous forme de chaîne.
    pub fn comme_chaine(&self) -> &str {
        &self.0
    }
}

impl Default for Ref {
    fn default() -> Self {
        Self::nouvelle()
    }
}

impl fmt::Display for Ref {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Valeur d'argument ou de sortie d'une action du journal
/// (spec-journal §4).
#[derive(Debug, Clone, PartialEq)]
pub enum Valeur {
    /// Référence vers un objet du modèle.
    Ref(Ref),
    /// Valeur littérale textuelle (lexème déjà déséchappé).
    Texte(String),
    /// Valeur numérique ; le lexème brut est conservé pour garantir un
    /// aller-retour texte exact.
    Nombre(String),
}

impl Valeur {
    /// Interprète la valeur comme nombre, si c'en est une.
    pub fn comme_nombre(&self) -> Option<f64> {
        match self {
            Valeur::Nombre(brut) => brut.parse::<f64>().ok(),
            _ => None,
        }
    }

    /// Le texte, si la valeur est textuelle.
    pub fn comme_texte(&self) -> Option<&str> {
        match self {
            Valeur::Texte(texte) => Some(texte),
            _ => None,
        }
    }

    /// La référence, si la valeur en est une.
    pub fn comme_ref(&self) -> Option<&Ref> {
        match self {
            Valeur::Ref(reference) => Some(reference),
            _ => None,
        }
    }
}

/// Type d'un objet du modèle (spec-journal §6.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TypeObjet {
    /// Tableau blanc ou projet, pouvant contenir d'autres objets.
    Conteneur,
    /// Bulle du diagramme A0.
    BulleA0,
    /// Flux typé (entrée/sortie) entre deux bulles.
    Fleche,
    /// Solution alternative attachée à un élément.
    Variante,
    /// Liaison normalisée d'un schéma cinématique.
    Joint,
    /// Pièce à interfacer dans un schéma cinématique.
    Trait,
    /// Point de liaison entre deux traits.
    Point,
    /// Représentation 3D réalisant une fonction ou un joint.
    Representation3D,
    /// Point de connexion typé sur une bulle (spec-journal §7.1) :
    /// entrée (gauche) ou sortie (droite).
    PointConnexion,
    /// Conteneur invisible de premier niveau portant les points de
    /// connexion de l'environnement du projet (spec-journal §7.1) :
    /// les interactions du système avec le monde extérieur.
    Environnement,
    /// Nœud intermédiaire d'un câble (spec-journal §7.2).
    NoeudCable,
    /// Câble routable entre deux points de connexion de même type
    /// (spec-journal §7.2).
    Cable,
}

impl TypeObjet {
    /// Identifiant utilisé dans le journal (valeur `"typeObjet"`).
    pub fn identifiant(&self) -> &'static str {
        match self {
            Self::Conteneur => "conteneur",
            Self::BulleA0 => "bulleA0",
            Self::Fleche => "fleche",
            Self::Variante => "variante",
            Self::Joint => "joint",
            Self::Trait => "trait",
            Self::Point => "point",
            Self::Representation3D => "representation3d",
            Self::PointConnexion => "pointConnexion",
            Self::Environnement => "environnement",
            Self::NoeudCable => "noeudCable",
            Self::Cable => "cable",
        }
    }

    /// Retrouve le type depuis son identifiant journal.
    pub fn depuis_identifiant(identifiant: &str) -> Option<Self> {
        Some(match identifiant {
            "conteneur" => Self::Conteneur,
            "bulleA0" => Self::BulleA0,
            "fleche" => Self::Fleche,
            "variante" => Self::Variante,
            "joint" => Self::Joint,
            "trait" => Self::Trait,
            "point" => Self::Point,
            "representation3d" => Self::Representation3D,
            "pointConnexion" => Self::PointConnexion,
            "environnement" => Self::Environnement,
            "noeudCable" => Self::NoeudCable,
            "cable" => Self::Cable,
            _ => return None,
        })
    }
}

/// Objet du modèle, tel que reconstruit par le rejeu du journal.
#[derive(Debug, Clone, PartialEq)]
pub struct Objet {
    /// Référence unique, jamais réutilisée.
    pub id: Ref,
    /// Type de l'objet.
    pub type_objet: TypeObjet,
    /// Conteneur parent, `None` pour un objet de premier niveau.
    pub parent: Option<Ref>,
    /// Nom affichable.
    pub nom: Option<String>,
    /// Un objet supprimé reste présent dans le journal (l'action n'est
    /// jamais retirée) mais n'appartient plus au modèle vivant.
    pub supprime: bool,
}

impl Objet {
    /// Crée un objet neuf avec une référence (UUID v7) fraîche.
    pub fn nouveau(type_objet: TypeObjet, parent: Option<Ref>, nom: Option<String>) -> Self {
        Self {
            id: Ref::nouvelle(),
            type_objet,
            parent,
            nom,
            supprime: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn racine_est_la_reference_reservee() {
        assert_eq!(Ref::racine().comme_chaine(), REF_RACINE);
        assert_eq!(REF_RACINE, "racine");
    }

    #[test]
    fn types_objet_font_laller_retour_identifiant() {
        for type_objet in [
            TypeObjet::Conteneur,
            TypeObjet::BulleA0,
            TypeObjet::Fleche,
            TypeObjet::Variante,
            TypeObjet::Joint,
            TypeObjet::Trait,
            TypeObjet::Point,
            TypeObjet::Representation3D,
            TypeObjet::PointConnexion,
            TypeObjet::Environnement,
            TypeObjet::NoeudCable,
            TypeObjet::Cable,
        ] {
            let retour =
                TypeObjet::depuis_identifiant(type_objet.identifiant()).expect("identifiant connu");
            assert_eq!(retour, type_objet);
        }
        assert_eq!(TypeObjet::depuis_identifiant("inconnu"), None);
    }

    #[test]
    fn valeurs_accedeuses() {
        let nombre = Valeur::Nombre("-40.5".into());
        assert_eq!(nombre.comme_nombre(), Some(-40.5));
        let texte = Valeur::Texte("Vérin".into());
        assert_eq!(texte.comme_texte(), Some("Vérin"));
        let reference = Valeur::Ref(Ref::depuis_chaine("bulle-1"));
        assert_eq!(
            reference.comme_ref().map(Ref::comme_chaine),
            Some("bulle-1")
        );
    }
}
