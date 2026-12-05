//! Extraction : une bulle du modèle devient une fonction de
//! bibliothèque (cdc §4.5).
//!
//! Les sous-bulles marquées `~fonction` (insérées depuis la
//! bibliothèque) sont enregistrées comme **appels** — des dépendances
//! — et non comme des structures littérales.

use crate::{BulleBiblio, FonctionBiblio, PointBiblio, CHAMP_FONCTION};
use cao_history::Modele;
use cao_model::{Ref, TypeObjet};
use std::collections::BTreeMap;

/// Champs de base A0 (cdc §4.1), enregistrés tels quels.
pub const CHAMPS_BASE: [&str; 5] = [
    "action",
    "contrainteEnergie",
    "contrainteConfiguration",
    "contrainteReglage",
    "contrainteExploitation",
];

/// La structure extraite d'une bulle.
struct StructureExtraite {
    champs: BTreeMap<String, String>,
    code_debut: String,
    code_fin: String,
    points: Vec<PointBiblio>,
    contenu: Vec<BulleBiblio>,
}

/// Extrait la fonction correspondant à une bulle vivante du modèle.
/// Renvoie `None` si la référence n'est pas une bulle A0 nommée.
pub fn extraire(modele: &Modele, bulle: &Ref) -> Option<FonctionBiblio> {
    let objet = modele.objet_vivant(bulle)?;
    if objet.type_objet != TypeObjet::BulleA0 {
        return None;
    }
    let nom = objet.nom.clone()?;
    let structure = extraire_structure(modele, bulle)?;
    Some(FonctionBiblio {
        nom,
        version: 1,
        champs: structure.champs,
        code_debut: structure.code_debut,
        code_fin: structure.code_fin,
        points: structure.points,
        contenu: structure.contenu,
    })
}

/// Extrait la structure d'une bulle : champs, codes, points,
/// sous-bulles.
fn extraire_structure(modele: &Modele, bulle: &Ref) -> Option<StructureExtraite> {
    let champs = modele.champs.get(bulle).cloned().unwrap_or_default();
    // Champs enregistrés : base + libres (hors préfixe `~`, hors
    // codes, portés à part).
    let champs: BTreeMap<String, String> = champs
        .iter()
        .filter(|(nom, _)| !nom.starts_with('~') && *nom != "codeDebut" && *nom != "codeFin")
        .map(|(nom, valeur)| (nom.clone(), valeur.clone()))
        .collect();
    let code_debut = modele
        .champs
        .get(bulle)
        .and_then(|champs| champs.get("codeDebut"))
        .cloned()
        .unwrap_or_default();
    let code_fin = modele
        .champs
        .get(bulle)
        .and_then(|champs| champs.get("codeFin"))
        .cloned()
        .unwrap_or_default();
    let points = points_extraits(modele, bulle);
    let contenu: Vec<Ref> = modele
        .enfants
        .get(bulle)
        .map(|enfants| enfants.to_vec())
        .unwrap_or_default();
    let contenu: Vec<BulleBiblio> = contenu
        .iter()
        .filter(|enfant| {
            modele
                .objet_vivant(enfant)
                .is_some_and(|objet| objet.type_objet == TypeObjet::BulleA0)
        })
        .map(|enfant| extraire_sous_bulle(modele, enfant))
        .collect::<Option<_>>()?;
    Some(StructureExtraite {
        champs,
        code_debut,
        code_fin,
        points,
        contenu,
    })
}

/// Les points de connexion d'une bulle : paramètres et retours de la
/// fonction (cdc §4.5).
fn points_extraits(modele: &Modele, bulle: &Ref) -> Vec<PointBiblio> {
    modele
        .enfants
        .get(bulle)
        .into_iter()
        .flatten()
        .filter(|enfant| {
            modele
                .objet_vivant(enfant)
                .is_some_and(|objet| objet.type_objet == TypeObjet::PointConnexion)
        })
        .map(|enfant| PointBiblio {
            sens: modele
                .points_connexion
                .get(enfant)
                .map(|point| point.sens.clone())
                .unwrap_or_default(),
            type_point: modele
                .champs
                .get(enfant)
                .and_then(|champs| champs.get("typePoint"))
                .cloned()
                .unwrap_or_default(),
            position: modele.positions.get(enfant).copied().unwrap_or((0.0, 0.0)),
        })
        .collect()
}

/// Extrait une sous-bulle : appel de dépendance (marqueur `~fonction`)
/// ou structure littérale.
fn extraire_sous_bulle(modele: &Modele, enfant: &Ref) -> Option<BulleBiblio> {
    let position = modele.positions.get(enfant).copied().unwrap_or((0.0, 0.0));
    let fonction = modele
        .champs
        .get(enfant)
        .and_then(|champs| champs.get(CHAMP_FONCTION))
        .cloned();
    if fonction.is_some() {
        // Dépendance : on enregistre l'appel et les surcharges
        // locales, pas la structure (elle vit dans la bibliothèque).
        let champs = modele.champs.get(enfant).cloned().unwrap_or_default();
        let surcharges: BTreeMap<String, String> = champs
            .iter()
            .filter(|(nom, _)| !nom.starts_with('~') && *nom != "codeDebut" && *nom != "codeFin")
            .map(|(nom, valeur)| (nom.clone(), valeur.clone()))
            .collect();
        let code_debut = champs.get("codeDebut").cloned().unwrap_or_default();
        let code_fin = champs.get("codeFin").cloned().unwrap_or_default();
        return Some(BulleBiblio {
            fonction,
            position,
            champs: surcharges,
            code_debut,
            code_fin,
            points: Vec::new(),
            contenu: Vec::new(),
        });
    }
    let structure = extraire_structure(modele, enfant)?;
    Some(BulleBiblio {
        fonction: None,
        position,
        champs: structure.champs,
        code_debut: structure.code_debut,
        code_fin: structure.code_fin,
        points: structure.points,
        contenu: structure.contenu,
    })
}
