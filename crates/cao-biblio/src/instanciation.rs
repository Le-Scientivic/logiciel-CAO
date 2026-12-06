//! Instanciation : insérer une fonction de bibliothèque **génère les
//! actions habituelles du journal** du projet (spec-journal §7 : la
//! bibliothèque n'entre jamais dans le journal).
//!
//! Les bulles insérées portent les marqueurs internes `~fonction` et
//! `~version` (provenance) ; un appel de dépendance instancie la
//! fonction appelée, puis applique les surcharges locales.

use crate::{
    AdressePoint, Bibliotheque, BulleBiblio, ErreurBiblio, FonctionBiblio, Import, CHAMP_FONCTION,
    CHAMP_VERSION,
};
use cao_history::Transaction;
use cao_model::{Ref, TypeObjet};
use std::collections::BTreeMap;

/// Insère une fonction de bibliothèque dans un conteneur, à une
/// position, en générant les actions du journal. Renvoie la référence
/// de la bulle racine créée.
pub fn instancier(
    transaction: &mut Transaction,
    biblio: &Bibliotheque,
    nom: &str,
    conteneur: &Ref,
    position: (f64, f64),
) -> Result<Ref, ErreurBiblio> {
    let mut pile: Vec<String> = Vec::new();
    instancier_nom(transaction, biblio, nom, conteneur, position, &mut pile)
        .map(|(racine, _)| racine)
}

/// La fermeture transitive des dépendances d'une fonction : elle et
/// toutes les fonctions qu'elle appelle, directement ou non.
pub fn fermeture(biblio: &Bibliotheque, nom: &str) -> Result<Vec<Import>, ErreurBiblio> {
    let mut versions: BTreeMap<String, u64> = BTreeMap::new();
    let mut pile = vec![nom.to_string()];
    while let Some(courante) = pile.pop() {
        if versions.contains_key(&courante) {
            continue;
        }
        let fonction = biblio.charger(&courante)?;
        versions.insert(courante.clone(), fonction.version);
        for enfant in &fonction.contenu {
            if let Some(dep) = &enfant.fonction {
                pile.push(dep.clone());
            }
        }
    }
    Ok(versions
        .into_iter()
        .map(|(fonction, version)| Import { fonction, version })
        .collect())
}

/// Instancie une fonction nommée : charge sa définition, crée la
/// structure, marque la provenance (`~fonction`, `~version`). Renvoie
/// la racine et les points de la racine (pour les câbles de
/// l'appelant, cdc §4.5).
fn instancier_nom(
    transaction: &mut Transaction,
    biblio: &Bibliotheque,
    nom: &str,
    conteneur: &Ref,
    position: (f64, f64),
    pile: &mut Vec<String>,
) -> Result<(Ref, Vec<Ref>), ErreurBiblio> {
    if pile.iter().any(|vu| vu == nom) {
        return Err(ErreurBiblio::Cycle(nom.to_string()));
    }
    pile.push(nom.to_string());
    let fonction = biblio.charger(nom)?;
    let (racine, points) = creer(
        transaction,
        biblio,
        &BulleBiblio {
            fonction: None,
            position,
            champs: fonction.champs.clone(),
            code_debut: fonction.code_debut.clone(),
            code_fin: fonction.code_fin.clone(),
            points: fonction.points.clone(),
            contenu: fonction.contenu.clone(),
            cables: fonction.cables.clone(),
        },
        conteneur,
        pile,
    )?;
    let _ = transaction.renommer_objet(&racine, &fonction.nom);
    marquer(transaction, &racine, nom, fonction.version)?;
    pile.pop();
    Ok((racine, points))
}

/// Crée une bulle depuis une spécification : littérale, ou appel de
/// dépendance (instanciation de la fonction appelée + surcharges).
/// Renvoie la bulle créée et **ses propres points**, dans l'ordre de
/// la spécification — l'ordre fait l'adresse des câbles (cdc §4.5).
fn creer(
    transaction: &mut Transaction,
    biblio: &Bibliotheque,
    spec: &BulleBiblio,
    conteneur: &Ref,
    pile: &mut Vec<String>,
) -> Result<(Ref, Vec<Ref>), ErreurBiblio> {
    if let Some(nom) = &spec.fonction {
        // Appel de dépendance : la structure vit dans la bibliothèque.
        let (reference, points) =
            instancier_nom(transaction, biblio, nom, conteneur, spec.position, pile)?;
        for (champ, valeur) in &spec.champs {
            definir(transaction, &reference, champ, valeur)?;
        }
        if !spec.code_debut.is_empty() {
            definir(transaction, &reference, "codeDebut", &spec.code_debut)?;
        }
        if !spec.code_fin.is_empty() {
            definir(transaction, &reference, "codeFin", &spec.code_fin)?;
        }
        return Ok((reference, points));
    }
    // Structure littérale.
    let reference = creer_bulle(transaction, conteneur)?;
    let _ = transaction.deplacer_objet(&reference, spec.position.0, spec.position.1);
    for (champ, valeur) in &spec.champs {
        definir(transaction, &reference, champ, valeur)?;
    }
    if !spec.code_debut.is_empty() {
        definir(transaction, &reference, "codeDebut", &spec.code_debut)?;
    }
    if !spec.code_fin.is_empty() {
        definir(transaction, &reference, "codeFin", &spec.code_fin)?;
    }
    let mut points: Vec<Ref> = Vec::new();
    for point in &spec.points {
        let point_ref = transaction
            .creer_point_connexion(&reference, &point.sens, &point.type_point)
            .map_err(|erreur| ErreurBiblio::Transaction(erreur.to_string()))?;
        let _ = transaction.deplacer_objet(&point_ref, point.position.0, point.position.1);
        if let Some(nom) = &point.nom {
            let _ = transaction.renommer_objet(&point_ref, nom);
        }
        points.push(point_ref);
    }
    // Sous-bulles : leurs points servent d'adresses aux câbles.
    let mut points_enfants: Vec<Vec<Ref>> = Vec::new();
    for enfant in &spec.contenu {
        let (_, points_enfant) = creer(transaction, biblio, enfant, &reference, pile)?;
        points_enfants.push(points_enfant);
    }
    // Câbles du plateau de la bulle : entre ses points et ceux de ses
    // sous-bulles (adresses dans l'ordre de création).
    for cable in &spec.cables {
        let sortie = resoudre_point(&cable.sortie, &points, &points_enfants)?;
        let entree = resoudre_point(&cable.entree, &points, &points_enfants)?;
        let cable_ref = transaction
            .creer_cable(&reference, &sortie, &entree)
            .map_err(|erreur| ErreurBiblio::Transaction(erreur.to_string()))?;
        for (x, y) in &cable.noeuds {
            transaction
                .ajouter_noeud(&cable_ref, *x, *y)
                .map_err(|erreur| ErreurBiblio::Transaction(erreur.to_string()))?;
        }
        for index in &cable.courbes {
            transaction
                .definir_type_segment(&cable_ref, *index, "courbe")
                .map_err(|erreur| ErreurBiblio::Transaction(erreur.to_string()))?;
        }
    }
    Ok((reference, points))
}

/// Résout l'adresse d'un point en référence vivante : un point de la
/// bulle (`bulle` à `None`) ou d'une de ses sous-bulles.
fn resoudre_point(
    adresse: &AdressePoint,
    points: &[Ref],
    points_enfants: &[Vec<Ref>],
) -> Result<Ref, ErreurBiblio> {
    let trouve = match adresse.bulle {
        None => points.get(adresse.point),
        Some(index) => points_enfants
            .get(index)
            .and_then(|points| points.get(adresse.point)),
    };
    trouve.cloned().ok_or_else(|| {
        ErreurBiblio::Transaction(format!(
            "point absent de la fonction (bulle {:?}, point {})",
            adresse.bulle, adresse.point
        ))
    })
}

fn creer_bulle(transaction: &mut Transaction, conteneur: &Ref) -> Result<Ref, ErreurBiblio> {
    transaction
        .creer_objet(conteneur, TypeObjet::BulleA0)
        .map_err(|erreur| ErreurBiblio::Transaction(erreur.to_string()))
}

fn definir(
    transaction: &mut Transaction,
    reference: &Ref,
    champ: &str,
    valeur: &str,
) -> Result<(), ErreurBiblio> {
    transaction
        .definir_champ(reference, champ, valeur)
        .map_err(|erreur| ErreurBiblio::Transaction(erreur.to_string()))
}

fn marquer(
    transaction: &mut Transaction,
    reference: &Ref,
    nom: &str,
    version: u64,
) -> Result<(), ErreurBiblio> {
    definir(transaction, reference, CHAMP_FONCTION, nom)?;
    definir(transaction, reference, CHAMP_VERSION, &version.to_string())
}

/// La définition d'une fonction, pour affichage (volet) : nom,
/// paramètres (entrées) et retours (sorties).
pub fn resume(fonction: &FonctionBiblio) -> ResumeFonction {
    ResumeFonction {
        nom: fonction.nom.clone(),
        version: fonction.version,
        parametres: fonction
            .points
            .iter()
            .filter(|point| point.sens == "entree")
            .map(|point| point.type_point.clone())
            .collect(),
        retours: fonction
            .points
            .iter()
            .filter(|point| point.sens == "sortie")
            .map(|point| point.type_point.clone())
            .collect(),
    }
}

/// Le résumé d'une fonction de bibliothèque (volet).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResumeFonction {
    /// Nom de la fonction.
    pub nom: String,
    /// Version.
    pub version: u64,
    /// Les types des points d'entrée (paramètres).
    pub parametres: Vec<String>,
    /// Les types des points de sortie (retours).
    pub retours: Vec<String>,
}
