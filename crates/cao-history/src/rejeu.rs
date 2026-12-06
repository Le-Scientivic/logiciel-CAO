//! Rejeu du journal : reconstruction déterministe du modèle (NF-6).

use crate::modele::{
    Cable, Fleche, Modele, PointConnexion, PointLiaison, Realisation, CATALOGUE_JOINTS,
    CATALOGUE_TYPES_REALISATION,
};
use cao_journal::{Action, Journal};
use cao_model::{Objet, Ref, TypeObjet, Valeur, REF_RACINE};
use std::collections::BTreeMap;

/// Erreur de rejeu : l'entrée du journal ne peut pas être appliquée.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[error("entrée {index} ({action}) : {message}")]
pub struct ErreurRejeu {
    /// Index (0-based) de l'entrée fautive dans le journal.
    pub index: usize,
    /// Nom de l'action fautive.
    pub action: String,
    /// Description du problème.
    pub message: String,
}

/// Rejoue un journal et reconstruit le modèle de conception.
///
/// Le rejeu est déterministe : un même journal produit toujours le même
/// modèle (NF-6). La première entrée invalide interrompt le rejeu.
pub fn rejouer(journal: &Journal) -> Result<Modele, ErreurRejeu> {
    let mut modele = Modele::default();
    for (index, entree) in journal.entrees.iter().enumerate() {
        appliquer(&mut modele, &entree.action).map_err(|message| ErreurRejeu {
            index,
            action: entree.action.nom.clone(),
            message,
        })?;
    }
    Ok(modele)
}

/// Applique une action au modèle en la validant intégralement avant de
/// modifier l'état (pré-requis pour les transactions).
///
/// La sémantique de chaque action est définie dans `docs/spec-journal.md`.
pub fn appliquer(modele: &mut Modele, action: &Action) -> Result<(), String> {
    match action.nom.as_str() {
        "creerObjet" => {
            verifier_arite(action, 2, 1)?;
            let conteneur = ref_argument(action, 0)?;
            let type_texte = texte_argument(action, 1)?;
            let type_objet = TypeObjet::depuis_identifiant(type_texte)
                .ok_or_else(|| format!("type d'objet inconnu : \"{type_texte}\""))?;
            if !matches!(
                type_objet,
                TypeObjet::Conteneur | TypeObjet::BulleA0 | TypeObjet::Environnement
            ) {
                return Err(format!(
                    "le type \"{type_texte}\" se crée par une action dédiée (creerJoint, creerPointConnexion, ...)"
                ));
            }
            let reference = ref_sortie(action, 0)?;
            verifier_reference_nouvelle(modele, reference)?;
            let parent = conteneur_vivant(modele, conteneur)?;
            // L'environnement, invisible, porte les points de connexion
            // de la vue initiale : un seul par projet, créé dans le
            // conteneur racine par l'application.
            if type_objet == TypeObjet::Environnement
                && modele
                    .objets
                    .values()
                    .any(|objet| objet.type_objet == TypeObjet::Environnement && !objet.supprime)
            {
                return Err("un seul environnement par projet".to_string());
            }
            modele.creer(Objet {
                id: reference.clone(),
                type_objet,
                parent,
                nom: None,
                supprime: false,
            });
            Ok(())
        }
        "renommerObjet" => {
            verifier_arite(action, 2, 0)?;
            let reference = ref_argument(action, 0)?;
            let nom = texte_argument(action, 1)?;
            modele
                .objet_vivant(reference)
                .ok_or_else(|| format!("objet introuvable ou supprimé : {reference}"))?;
            let objet = modele
                .objets
                .get_mut(reference)
                .expect("l'objet vivant vient d'être vérifié");
            objet.nom = Some(nom.to_string());
            Ok(())
        }
        "deplacerObjet" => {
            verifier_arite(action, 3, 0)?;
            let reference = ref_argument(action, 0)?;
            let x = nombre_argument(action, 1)?;
            let y = nombre_argument(action, 2)?;
            modele
                .objet_vivant(reference)
                .ok_or_else(|| format!("objet introuvable ou supprimé : {reference}"))?;
            modele.positions.insert(reference.clone(), (x, y));
            Ok(())
        }
        "supprimerObjet" => {
            verifier_arite(action, 1, 0)?;
            let reference = ref_argument(action, 0)?;
            modele
                .objet_vivant(reference)
                .ok_or_else(|| format!("objet introuvable ou supprimé : {reference}"))?;
            // La suppression est en cascade : tous les descendants
            // suivent (cdc §4.1, l'objet contient son niveau inférieur).
            let mut pile = vec![reference.clone()];
            while let Some(courante) = pile.pop() {
                if let Some(objet) = modele.objets.get_mut(&courante) {
                    objet.supprime = true;
                }
                if let Some(enfants) = modele.enfants.get(&courante) {
                    pile.extend(enfants.iter().cloned());
                }
            }
            Ok(())
        }
        "definirChamp" => {
            verifier_arite(action, 3, 0)?;
            let reference = ref_argument(action, 0)?;
            let champ = texte_argument(action, 1)?;
            let valeur = texte_argument(action, 2)?;
            if champ.is_empty() {
                return Err("nom de champ vide".to_string());
            }
            modele
                .objet_vivant(reference)
                .ok_or_else(|| format!("objet introuvable ou supprimé : {reference}"))?;
            modele
                .champs
                .entry(reference.clone())
                .or_default()
                .insert(champ.to_string(), valeur.to_string());
            Ok(())
        }
        "creerFleche" => {
            verifier_arite(action, 3, 1)?;
            let source = ref_argument(action, 0)?;
            let cible = ref_argument(action, 1)?;
            let type_flux = texte_argument(action, 2)?;
            if type_flux.is_empty() {
                return Err("type de flux vide".to_string());
            }
            let reference = ref_sortie(action, 0)?;
            verifier_reference_nouvelle(modele, reference)?;
            let source_objet = modele
                .objet_vivant(source)
                .ok_or_else(|| format!("objet source introuvable ou supprimé : {source}"))?;
            modele
                .objet_vivant(cible)
                .ok_or_else(|| format!("objet cible introuvable ou supprimé : {cible}"))?;
            let parent = source_objet.parent.clone();
            modele.creer(Objet {
                id: reference.clone(),
                type_objet: TypeObjet::Fleche,
                parent,
                nom: None,
                supprime: false,
            });
            modele.fleches.insert(
                reference.clone(),
                Fleche {
                    source: source.clone(),
                    cible: cible.clone(),
                    type_flux: type_flux.to_string(),
                },
            );
            Ok(())
        }
        "relierFleches" => {
            verifier_arite(action, 2, 0)?;
            let a = ref_argument(action, 0)?;
            let b = ref_argument(action, 1)?;
            let fleche_a = fleche_vivante(modele, a)?;
            let fleche_b = fleche_vivante(modele, b)?;
            if a == b {
                return Err("une flèche ne peut être reliée à elle-même".to_string());
            }
            if fleche_a.type_flux != fleche_b.type_flux {
                return Err(format!(
                    "types de flux différents (\"{}\" et \"{}\")",
                    fleche_a.type_flux, fleche_b.type_flux
                ));
            }
            if deja_relies(modele, &modele.liaisons_fleches, a, b) {
                return Err(format!("flèches déjà reliées : {a} et {b}"));
            }
            modele.liaisons_fleches.push((a.clone(), b.clone()));
            Ok(())
        }
        "creerPointConnexion" => {
            verifier_arite(action, 3, 1)?;
            let bulle = ref_argument(action, 0)?;
            let sens = texte_argument(action, 1)?;
            let type_point = texte_argument(action, 2)?;
            let reference = ref_sortie(action, 0)?;
            verifier_reference_nouvelle(modele, reference)?;
            let porteuse = modele
                .objet_vivant(bulle)
                .ok_or_else(|| format!("bulle introuvable ou supprimée : {bulle}"))?;
            if !matches!(
                porteuse.type_objet,
                TypeObjet::BulleA0 | TypeObjet::Environnement
            ) {
                return Err(format!(
                    "un point de connexion vit sur une bulle A0 ou l'environnement, pas sur : {bulle}"
                ));
            }
            if sens != "entree" && sens != "sortie" {
                return Err(format!(
                    "sens inconnu : \"{sens}\" (attendu : entree ou sortie)"
                ));
            }
            if type_point.is_empty() {
                return Err("type de point vide".to_string());
            }
            modele.creer(Objet {
                id: reference.clone(),
                type_objet: TypeObjet::PointConnexion,
                parent: Some(bulle.clone()),
                nom: None,
                supprime: false,
            });
            modele.points_connexion.insert(
                reference.clone(),
                PointConnexion {
                    bulle: bulle.clone(),
                    sens: sens.to_string(),
                },
            );
            // Le type du point vit dans son champ `typePoint` : il se
            // redéfinit ensuite par definirChamp (spec-journal §7.1).
            modele
                .champs
                .entry(reference.clone())
                .or_default()
                .insert("typePoint".to_string(), type_point.to_string());
            Ok(())
        }
        "creerCable" => {
            verifier_arite(action, 3, 1)?;
            let proprietaire = ref_argument(action, 0)?;
            let sortie = ref_argument(action, 1)?;
            let entree = ref_argument(action, 2)?;
            let reference = ref_sortie(action, 0)?;
            verifier_reference_nouvelle(modele, reference)?;
            let porte = modele
                .objet_vivant(proprietaire)
                .ok_or_else(|| format!("conteneur introuvable ou supprimé : {proprietaire}"))?;
            if !matches!(
                porte.type_objet,
                TypeObjet::BulleA0 | TypeObjet::Environnement
            ) {
                return Err(format!(
                    "un câble vit sur une bulle A0 ou l'environnement, pas sur : {proprietaire}"
                ));
            }
            let point_sortie = point_connexion_vivant(modele, sortie)?;
            let point_entree = point_connexion_vivant(modele, entree)?;
            // Sens **effectif** (cdc §4.2) : vu depuis l'intérieur
            // d'une bulle, l'entrée de la bulle est une source (c'est
            // la sortie de ce qui la relie) et sa sortie un puits.
            // Les points de la bulle porteuse sont donc inversés ;
            // les pastilles des bulles du plateau et les points de
            // l'environnement (convention A0 : une sortie de
            // l'environnement alimente le système) gardent leur sens.
            if sens_effectif(point_sortie, &porte.type_objet, proprietaire) != "sortie" {
                return Err(format!(
                    "le départ d'un câble est une sortie, pas : {sortie}"
                ));
            }
            if sens_effectif(point_entree, &porte.type_objet, proprietaire) != "entree" {
                return Err(format!(
                    "l'arrivée d'un câble est une entrée, pas : {entree}"
                ));
            }
            let type_sortie = type_point_de(modele, sortie);
            let type_entree = type_point_de(modele, entree);
            if type_sortie != type_entree {
                return Err(format!(
                    "types différents (\"{type_sortie}\" et \"{type_entree}\")"
                ));
            }
            // La paire est-elle déjà reliée par un câble **vivant** ?
            // (un câble supprimé reste dans la carte, marqué mort : il
            // n'empêche pas de retracer la liaison)
            if modele.cables.iter().any(|(reference, cable)| {
                modele.objet_vivant(reference).is_some()
                    && cable.sortie == *sortie
                    && cable.entree == *entree
            }) {
                return Err(format!("points déjà reliés : {sortie} et {entree}"));
            }
            modele.creer(Objet {
                id: reference.clone(),
                type_objet: TypeObjet::Cable,
                parent: Some(proprietaire.clone()),
                nom: None,
                supprime: false,
            });
            modele.cables.insert(
                reference.clone(),
                Cable {
                    sortie: sortie.clone(),
                    entree: entree.clone(),
                    noeuds: Vec::new(),
                    types_segments: BTreeMap::new(),
                },
            );
            Ok(())
        }
        "ajouterNoeud" => {
            verifier_arite(action, 3, 1)?;
            let cable = ref_argument(action, 0)?;
            let x = nombre_argument(action, 1)?;
            let y = nombre_argument(action, 2)?;
            let reference = ref_sortie(action, 0)?;
            verifier_reference_nouvelle(modele, reference)?;
            cable_vivant(modele, cable)?;
            modele.creer(Objet {
                id: reference.clone(),
                type_objet: TypeObjet::NoeudCable,
                parent: Some(cable.clone()),
                nom: None,
                supprime: false,
            });
            modele.positions.insert(reference.clone(), (x, y));
            modele
                .cables
                .get_mut(cable)
                .expect("le câble vient d'être vérifié")
                .noeuds
                .push(reference.clone());
            Ok(())
        }
        "deplacerNoeud" => {
            verifier_arite(action, 3, 0)?;
            let reference = ref_argument(action, 0)?;
            let x = nombre_argument(action, 1)?;
            let y = nombre_argument(action, 2)?;
            modele
                .objet_vivant(reference)
                .filter(|objet| objet.type_objet == TypeObjet::NoeudCable)
                .ok_or_else(|| format!("nœud introuvable ou supprimé : {reference}"))?;
            modele.positions.insert(reference.clone(), (x, y));
            Ok(())
        }
        "definirTypeSegment" => {
            verifier_arite(action, 3, 0)?;
            let cable = ref_argument(action, 0)?;
            let index = nombre_argument(action, 1)?;
            let type_segment = texte_argument(action, 2)?;
            if type_segment != "droit" && type_segment != "courbe" {
                return Err(format!(
                    "type de segment inconnu : \"{type_segment}\" (attendu : droit ou courbe)"
                ));
            }
            let cable_v = cable_vivant(modele, cable)?;
            if index.fract() != 0.0 || index < 0.0 {
                return Err(format!("index de segment invalide : {index}"));
            }
            let index = index as usize;
            if index > cable_v.noeuds.len() {
                return Err(format!(
                    "index de segment {index} hors câble (0..={})",
                    cable_v.noeuds.len()
                ));
            }
            modele
                .cables
                .get_mut(cable)
                .expect("le câble vient d'être vérifié")
                .types_segments
                .insert(index, type_segment.to_string());
            Ok(())
        }
        "creerVariante" => {
            verifier_arite(action, 1, 1)?;
            let cible = ref_argument(action, 0)?;
            let reference = ref_sortie(action, 0)?;
            verifier_reference_nouvelle(modele, reference)?;
            modele
                .objet_vivant(cible)
                .ok_or_else(|| format!("objet introuvable ou supprimé : {cible}"))?;
            modele.creer(Objet {
                id: reference.clone(),
                type_objet: TypeObjet::Variante,
                parent: Some(cible.clone()),
                nom: None,
                supprime: false,
            });
            modele
                .variantes
                .entry(cible.clone())
                .or_default()
                .push(reference.clone());
            Ok(())
        }
        "activerVariante" => {
            verifier_arite(action, 2, 0)?;
            let cible = ref_argument(action, 0)?;
            let variante = ref_argument(action, 1)?;
            modele
                .objet_vivant(cible)
                .ok_or_else(|| format!("objet introuvable ou supprimé : {cible}"))?;
            let liste = modele
                .variantes
                .get(cible)
                .ok_or_else(|| format!("aucune variante n'existe pour : {cible}"))?;
            // Une variante supprimée ne s'active plus (elle peut
            // rester dans la liste, marquée morte).
            if !liste.contains(variante) || modele.objet_vivant(variante).is_none() {
                return Err(format!(
                    "{variante} n'est pas une variante vivante de {cible}"
                ));
            }
            modele
                .variante_active
                .insert(cible.clone(), variante.clone());
            Ok(())
        }
        "desactiverVariante" => {
            verifier_arite(action, 1, 0)?;
            let cible = ref_argument(action, 0)?;
            modele
                .objet_vivant(cible)
                .ok_or_else(|| format!("objet introuvable ou supprimé : {cible}"))?;
            modele.variante_active.remove(cible);
            Ok(())
        }
        "creerJoint" => {
            verifier_arite(action, 2, 1)?;
            let conteneur = ref_argument(action, 0)?;
            let type_joint = texte_argument(action, 1)?;
            if !CATALOGUE_JOINTS.contains(&type_joint) {
                return Err(format!(
                    "type de joint inconnu : \"{type_joint}\" (catalogue : {})",
                    CATALOGUE_JOINTS.join(", ")
                ));
            }
            let reference = ref_sortie(action, 0)?;
            verifier_reference_nouvelle(modele, reference)?;
            let parent = conteneur_vivant(modele, conteneur)?;
            modele.creer(Objet {
                id: reference.clone(),
                type_objet: TypeObjet::Joint,
                parent,
                nom: None,
                supprime: false,
            });
            modele
                .types_joint
                .insert(reference.clone(), type_joint.to_string());
            Ok(())
        }
        "relierJoints" => {
            verifier_arite(action, 2, 0)?;
            let a = ref_argument(action, 0)?;
            let b = ref_argument(action, 1)?;
            joint_vivant(modele, a)?;
            joint_vivant(modele, b)?;
            if a == b {
                return Err("un joint ne peut être relié à lui-même".to_string());
            }
            if deja_relies(modele, &modele.liaisons_joints, a, b) {
                return Err(format!("joints déjà reliés : {a} et {b}"));
            }
            modele.liaisons_joints.push((a.clone(), b.clone()));
            Ok(())
        }
        "creerTrait" => {
            verifier_arite(action, 7, 1)?;
            let conteneur = ref_argument(action, 0)?;
            let x1 = nombre_argument(action, 1)?;
            let y1 = nombre_argument(action, 2)?;
            let z1 = nombre_argument(action, 3)?;
            let x2 = nombre_argument(action, 4)?;
            let y2 = nombre_argument(action, 5)?;
            let z2 = nombre_argument(action, 6)?;
            let reference = ref_sortie(action, 0)?;
            verifier_reference_nouvelle(modele, reference)?;
            let parent = conteneur_vivant(modele, conteneur)?;
            modele.creer(Objet {
                id: reference.clone(),
                type_objet: TypeObjet::Trait,
                parent,
                nom: None,
                supprime: false,
            });
            modele
                .traits
                .insert(reference.clone(), ((x1, y1, z1), (x2, y2, z2)));
            Ok(())
        }
        "creerPoint" => {
            verifier_arite(action, 5, 1)?;
            let trait_a = ref_argument(action, 0)?;
            let trait_b = ref_argument(action, 1)?;
            let x = nombre_argument(action, 2)?;
            let y = nombre_argument(action, 3)?;
            let z = nombre_argument(action, 4)?;
            let reference = ref_sortie(action, 0)?;
            verifier_reference_nouvelle(modele, reference)?;
            trait_vivant(modele, trait_a)?;
            trait_vivant(modele, trait_b)?;
            if trait_a == trait_b {
                return Err("un point relie deux traits différents".to_string());
            }
            modele.creer(Objet {
                id: reference.clone(),
                type_objet: TypeObjet::Point,
                parent: None,
                nom: None,
                supprime: false,
            });
            modele.points.insert(
                reference.clone(),
                PointLiaison {
                    trait_a: trait_a.clone(),
                    trait_b: trait_b.clone(),
                    coordonnees: (x, y, z),
                },
            );
            Ok(())
        }
        "fixerDistance" => {
            verifier_arite(action, 3, 0)?;
            let a = ref_argument(action, 0)?;
            let b = ref_argument(action, 1)?;
            let distance = nombre_argument(action, 2)?;
            modele
                .objet_vivant(a)
                .ok_or_else(|| format!("objet introuvable ou supprimé : {a}"))?;
            modele
                .objet_vivant(b)
                .ok_or_else(|| format!("objet introuvable ou supprimé : {b}"))?;
            if distance < 0.0 {
                return Err(format!("distance négative : {distance}"));
            }
            let cle = if a <= b {
                (a.clone(), b.clone())
            } else {
                (b.clone(), a.clone())
            };
            modele.distances.insert(cle, distance);
            Ok(())
        }
        "definirRealisation" => {
            verifier_arite(action, 2, 1)?;
            let joint = ref_argument(action, 0)?;
            let type_realisation = texte_argument(action, 1)?;
            if !CATALOGUE_TYPES_REALISATION.contains(&type_realisation) {
                return Err(format!(
                    "type de réalisation inconnu : \"{type_realisation}\" (catalogue : {})",
                    CATALOGUE_TYPES_REALISATION.join(", ")
                ));
            }
            let reference = ref_sortie(action, 0)?;
            verifier_reference_nouvelle(modele, reference)?;
            joint_vivant(modele, joint)?;
            let type_objet = if type_realisation == "sousSchema" {
                TypeObjet::Conteneur
            } else {
                TypeObjet::Representation3D
            };
            modele.creer(Objet {
                id: reference.clone(),
                type_objet,
                parent: Some(joint.clone()),
                nom: None,
                supprime: false,
            });
            modele.realisations.insert(
                joint.clone(),
                Realisation {
                    type_realisation: type_realisation.to_string(),
                    contenu: reference.clone(),
                },
            );
            Ok(())
        }
        inconnu => Err(format!("action inconnue : \"{inconnu}\"")),
    }
}

fn verifier_arite(action: &Action, arguments: usize, sorties: usize) -> Result<(), String> {
    if action.arguments.len() != arguments {
        return Err(format!(
            "{arguments} argument(s) attendu(s), {} trouvé(s)",
            action.arguments.len()
        ));
    }
    if action.sorties.len() != sorties {
        return Err(format!(
            "{sorties} sortie(s) attendue(s), {} trouvée(s)",
            action.sorties.len()
        ));
    }
    Ok(())
}

fn ref_argument(action: &Action, index: usize) -> Result<&Ref, String> {
    action
        .arguments
        .get(index)
        .and_then(Valeur::comme_ref)
        .ok_or_else(|| format!("argument {} : référence attendue", index + 1))
}

fn texte_argument(action: &Action, index: usize) -> Result<&str, String> {
    action
        .arguments
        .get(index)
        .and_then(Valeur::comme_texte)
        .ok_or_else(|| format!("argument {} : texte attendu", index + 1))
}

fn nombre_argument(action: &Action, index: usize) -> Result<f64, String> {
    action
        .arguments
        .get(index)
        .and_then(Valeur::comme_nombre)
        .ok_or_else(|| format!("argument {} : nombre attendu", index + 1))
}

fn ref_sortie(action: &Action, index: usize) -> Result<&Ref, String> {
    action
        .sorties
        .get(index)
        .and_then(Valeur::comme_ref)
        .ok_or_else(|| format!("sortie {} : référence attendue", index + 1))
}

fn verifier_reference_nouvelle(modele: &Modele, reference: &Ref) -> Result<(), String> {
    if modele.objets.contains_key(reference) {
        return Err(format!("référence déjà utilisée : {reference}"));
    }
    Ok(())
}

/// Le conteneur d'un objet nouvellement créé : `racine` donne un objet
/// de premier niveau (`None`), sinon le conteneur doit exister et vivre.
fn conteneur_vivant(modele: &Modele, conteneur: &Ref) -> Result<Option<Ref>, String> {
    if conteneur.comme_chaine() == REF_RACINE {
        return Ok(None);
    }
    modele
        .objet_vivant(conteneur)
        .ok_or_else(|| format!("conteneur introuvable ou supprimé : {conteneur}"))?;
    Ok(Some(conteneur.clone()))
}

fn fleche_vivante<'a>(modele: &'a Modele, reference: &Ref) -> Result<&'a Fleche, String> {
    modele
        .fleches
        .get(reference)
        .filter(|_| modele.objet_vivant(reference).is_some())
        .ok_or_else(|| format!("flèche introuvable ou supprimée : {reference}"))
}

/// Le point de connexion vivant correspondant à la référence.
fn point_connexion_vivant<'a>(
    modele: &'a Modele,
    reference: &Ref,
) -> Result<&'a PointConnexion, String> {
    modele
        .points_connexion
        .get(reference)
        .filter(|_| modele.objet_vivant(reference).is_some())
        .ok_or_else(|| format!("point de connexion introuvable ou supprimé : {reference}"))
}

/// Le sens effectif d'un point pour un câble vivant sur `proprietaire`
/// (cdc §4.2) : les points de la bulle porteuse sont inversés — depuis
/// l'intérieur, l'entrée de la bulle est la sortie de ce qui la
/// relie — ; les autres points gardent leur sens (l'environnement
/// suit la convention A0 : sa sortie alimente le système).
fn sens_effectif<'a>(
    point: &'a PointConnexion,
    type_porte: &TypeObjet,
    proprietaire: &Ref,
) -> &'a str {
    if *type_porte == TypeObjet::BulleA0 && point.bulle == *proprietaire {
        if point.sens == "sortie" {
            "entree"
        } else {
            "sortie"
        }
    } else {
        point.sens.as_str()
    }
}

/// Le câble vivant correspondant à la référence.
fn cable_vivant<'a>(modele: &'a Modele, reference: &Ref) -> Result<&'a Cable, String> {
    modele
        .cables
        .get(reference)
        .filter(|_| modele.objet_vivant(reference).is_some())
        .ok_or_else(|| format!("câble introuvable ou supprimé : {reference}"))
}

/// Le type (`typePoint`) d'un point de connexion (spec-journal §7.1).
fn type_point_de(modele: &Modele, point: &Ref) -> String {
    modele
        .champs
        .get(point)
        .and_then(|champs| champs.get("typePoint"))
        .cloned()
        .unwrap_or_default()
}

fn joint_vivant<'a>(modele: &'a Modele, reference: &Ref) -> Result<&'a str, String> {
    if modele.objet_vivant(reference).is_none() {
        return Err(format!("joint introuvable ou supprimé : {reference}"));
    }
    modele
        .types_joint
        .get(reference)
        .map(String::as_str)
        .ok_or_else(|| format!("ce n'est pas un joint : {reference}"))
}

fn trait_vivant(modele: &Modele, reference: &Ref) -> Result<(), String> {
    if modele.objet_vivant(reference).is_none() {
        return Err(format!("trait introuvable ou supprimé : {reference}"));
    }
    if !modele.traits.contains_key(reference) {
        return Err(format!("ce n'est pas un trait : {reference}"));
    }
    Ok(())
}

fn deja_relies(modele: &Modele, liaisons: &[(Ref, Ref)], a: &Ref, b: &Ref) -> bool {
    liaisons.iter().any(|(x, y)| {
        (x == a && y == b)
            || (x == b && y == a)
            // Une liaison entre objets supprimés ne compte plus.
            && modele.objet_vivant(x).is_some()
            && modele.objet_vivant(y).is_some()
    })
}
