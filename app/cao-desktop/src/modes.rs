//! Registre des modes de l'application (page d'accueil).
//!
//! Ajouter un mode = ajouter une entrée ici ; ni le socle ni les autres
//! modes ne changent (NF-4 du cahier des charges).

/// Un mode de conception proposé sur la page d'accueil.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mode {
    /// Identifiant stable du mode.
    pub identifiant: &'static str,
    /// Titre affiché.
    pub titre: &'static str,
    /// Description affichée sur la page d'accueil.
    pub description: &'static str,
    /// Le mode est-il ouvert (faux : « à venir »).
    pub actif: bool,
}

/// Les modes de l'application, dans l'ordre d'affichage.
pub const MODES: &[Mode] = &[
    Mode {
        identifiant: "modelisation3d",
        titre: "Modélisation 3D",
        description: "Analyse fonctionnelle descendante (A0), schémas cinématiques, modèle 3D.",
        actif: true,
    },
    Mode {
        identifiant: "electronique",
        titre: "Électronique",
        description: "Analyse fonctionnelle A0 puis schéma électronique : catalogue de composants, entrées/sorties, fiches techniques.",
        actif: true,
    },
    Mode {
        identifiant: "programmation",
        titre: "Programmation",
        description: "Conception dirigée par le code, sur le même socle d'historique.",
        actif: false,
    },
    Mode {
        identifiant: "simulation",
        titre: "Simulation",
        description: "Pilotage de solveurs externes et analyse de leurs résultats.",
        actif: false,
    },
];

/// Retrouve un mode par identifiant.
pub fn mode_par_identifiant(identifiant: &str) -> Option<&'static Mode> {
    MODES.iter().find(|mode| mode.identifiant == identifiant)
}
