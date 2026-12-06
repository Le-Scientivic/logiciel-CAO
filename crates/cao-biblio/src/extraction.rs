//! Extraction : une bulle du modèle devient une fonction de
//! bibliothèque (cdc §4.5).
//!
//! Les sous-bulles marquées `~fonction` (insérées depuis la
//! bibliothèque) sont enregistrées comme **appels** — des dépendances
//! — et non comme des structures littérales.

use crate::{AdressePoint, BulleBiblio, CableBiblio, FonctionBiblio, PointBiblio, CHAMP_FONCTION};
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
    cables: Vec<CableBiblio>,
}

/// Extrait la fonction correspondant à une bulle vivante du modèle.
/// Renvoie `None` si la référence n'est pas une bulle A0 nommée.
pub fn extraire(modele: &Modele, bulle: &Ref) -> Option<FonctionBiblio> {
    let nom_bulle = extraire_nom(modele, bulle)?;
    let structure = extraire_structure(modele, bulle)?;
    Some(FonctionBiblio {
        nom: nom_bulle,
        version: 1,
        champs: structure.champs,
        code_debut: structure.code_debut,
        code_fin: structure.code_fin,
        points: structure.points,
        contenu: structure.contenu,
        cables: structure.cables,
    })
}

/// Le nom d'une bulle vivante.
fn extraire_nom(modele: &Modele, bulle: &Ref) -> Option<String> {
    let objet = modele.objet_vivant(bulle)?;
    if objet.type_objet != TypeObjet::BulleA0 {
        return None;
    }
    objet.nom.clone()
}

/// Extrait la structure d'une bulle : champs, codes, points,
/// sous-bulles et câbles.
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
    let bulles_enfants: Vec<Ref> = contenu
        .iter()
        .filter(|enfant| {
            modele
                .objet_vivant(enfant)
                .is_some_and(|objet| objet.type_objet == TypeObjet::BulleA0)
        })
        .cloned()
        .collect();
    let contenu: Vec<BulleBiblio> = bulles_enfants
        .iter()
        .map(|enfant| extraire_sous_bulle(modele, enfant))
        .collect::<Option<_>>()?;
    let cables = cables_extraits(modele, bulle, &points, &bulles_enfants);
    Some(StructureExtraite {
        champs,
        code_debut,
        code_fin,
        points: points.into_iter().map(|(_, point)| point).collect(),
        contenu,
        cables,
    })
}

/// Les points de connexion d'une bulle avec leurs références :
/// paramètres et retours de la fonction (cdc §4.5), dans l'ordre du
/// journal (l'ordre fait l'adresse, cdc §4.5).
fn points_extraits(modele: &Modele, bulle: &Ref) -> Vec<(Ref, PointBiblio)> {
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
        .map(|enfant| {
            (
                enfant.clone(),
                PointBiblio {
                    sens: modele
                        .points_connexion
                        .get(enfant)
                        .map(|point| point.sens.clone())
                        .unwrap_or_default(),
                    nom: modele
                        .objet_vivant(enfant)
                        .and_then(|objet| objet.nom.clone()),
                    type_point: modele
                        .champs
                        .get(enfant)
                        .and_then(|champs| champs.get("typePoint"))
                        .cloned()
                        .unwrap_or_default(),
                    position: modele.positions.get(enfant).copied().unwrap_or((0.0, 0.0)),
                },
            )
        })
        .collect()
}

/// Les câbles du plateau d'une bulle (cdc §4.5) : ceux vivant sur
/// elle, entre ses propres points et les points de ses sous-bulles.
/// Chaque extrémité est **adressée** (index du point, index de la
/// sous-bulle) pour être recréée à l'instanciation.
fn cables_extraits(
    modele: &Modele,
    bulle: &Ref,
    points: &[(Ref, PointBiblio)],
    bulles_enfants: &[Ref],
) -> Vec<CableBiblio> {
    // Adresse de chaque point adressable du plateau.
    let mut adresses: BTreeMap<Ref, AdressePoint> = points
        .iter()
        .enumerate()
        .map(|(index, (reference, _))| {
            (
                reference.clone(),
                AdressePoint {
                    bulle: None,
                    point: index,
                },
            )
        })
        .collect();
    for (index_bulle, enfant) in bulles_enfants.iter().enumerate() {
        for (index_point, (reference, _)) in points_extraits(modele, enfant).iter().enumerate() {
            adresses.insert(
                reference.clone(),
                AdressePoint {
                    bulle: Some(index_bulle),
                    point: index_point,
                },
            );
        }
    }
    modele
        .cables
        .iter()
        .filter(|(reference, _)| {
            modele.objet_vivant(reference).is_some()
                && modele
                    .objets
                    .get(reference)
                    .and_then(|objet| objet.parent.as_ref())
                    == Some(bulle)
        })
        .filter_map(|(_, cable)| {
            let sortie = adresses.get(&cable.sortie)?;
            let entree = adresses.get(&cable.entree)?;
            let noeuds = cable
                .noeuds
                .iter()
                .filter_map(|noeud| modele.positions.get(noeud).copied())
                .collect();
            let courbes = cable
                .types_segments
                .iter()
                .filter(|(_, type_segment)| type_segment.as_str() == "courbe")
                .map(|(index, _)| *index)
                .collect();
            Some(CableBiblio {
                sortie: sortie.clone(),
                entree: entree.clone(),
                noeuds,
                courbes,
            })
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
            cables: Vec::new(),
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
        cables: structure.cables,
    })
}
