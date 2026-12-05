//! Compaction : réécriture manuelle du journal (cdc §3.4).
//!
//! La compaction supprime du journal ce qui ne se voit plus dans le
//! modèle vivant : les objets créés puis supprimés (et tout ce qui les
//! touche) et les écritures écrasées (renommages, champs, positions,
//! distances, activations de variante). Le journal compacté préserve
//! la **vue vivante** du modèle : [`crate::rejeu::rejouer`] du journal
//! compacté donne le même état vivant que le journal d'origine.
//!
//! Le journal compacté porte une marque de convergence
//! `# convergence <estampille> <auteur> empreinte=<hexa>` (spec-journal
//! §7), mémorisant le point de convergence créé.

use crate::rejeu::{rejouer, ErreurRejeu};
use cao_journal::{Journal, MarqueConvergence};
use cao_model::Ref;
use std::collections::HashSet;

/// Statistiques et résultat d'une compaction.
#[derive(Debug, Clone, PartialEq)]
pub struct ResultatCompaction {
    /// Le journal compacté (avec sa marque de convergence).
    pub journal: Journal,
    /// Nombre d'entrées du journal d'origine.
    pub entrees_avant: usize,
    /// Nombre d'entrées conservées.
    pub entrees_apres: usize,
    /// Empreinte du journal compacté (FNV-1a 64 bits).
    pub empreinte: u64,
}

/// Compacte un journal.
///
/// L'estampille (RFC 3339) et l'auteur alimentent la marque de
/// convergence ; ils sont fournis par l'appelant pour rester maître du
/// contenu produit (et testable).
pub fn compacter(
    journal: &Journal,
    auteur: &str,
    estampille: &str,
) -> Result<ResultatCompaction, ErreurRejeu> {
    // L'état final détermine les objets morts (supprimés, cascade
    // comprise) : tout ce qui les touche disparaît du journal.
    let modele = rejouer(journal)?;
    let morts: HashSet<&Ref> = modele
        .objets
        .iter()
        .filter(|(_, objet)| objet.supprime)
        .map(|(reference, _)| reference)
        .collect();

    let nombre = journal.entrees.len();
    let mut garder = vec![true; nombre];

    // Écritures écrasables : seule la dernière est conservée.
    // Le balayage se fait de la fin vers le début : la première
    // écriture rencontrée est la dernière en temps.
    let mut vus_champ: HashSet<(Ref, String)> = HashSet::new();
    let mut vus_position: HashSet<Ref> = HashSet::new();
    let mut vus_distance: HashSet<(Ref, Ref)> = HashSet::new();
    let mut vus_activation: HashSet<Ref> = HashSet::new();
    let mut vus_segment: HashSet<(Ref, usize)> = HashSet::new();

    for index in (0..nombre).rev() {
        let action = &journal.entrees[index].action;

        // Toute entrée touchant un objet mort ne produit que des
        // traces invisibles : elle disparaît.
        let touche_un_mort = action
            .arguments
            .iter()
            .chain(action.sorties.iter())
            .any(|valeur| valeur.comme_ref().is_some_and(|r| morts.contains(r)));
        if touche_un_mort {
            garder[index] = false;
            continue;
        }

        garder[index] = match action.nom.as_str() {
            "renommerObjet" => {
                let cle = (
                    action.arguments[0]
                        .comme_ref()
                        .expect("arité vérifiée au rejeu")
                        .clone(),
                    "nom".to_string(),
                );
                vus_champ.insert(cle)
            }
            "definirChamp" => {
                let cle = (
                    action.arguments[0]
                        .comme_ref()
                        .expect("arité vérifiée au rejeu")
                        .clone(),
                    action.arguments[1]
                        .comme_texte()
                        .expect("arité vérifiée au rejeu")
                        .to_string(),
                );
                vus_champ.insert(cle)
            }
            "deplacerObjet" | "deplacerNoeud" => vus_position.insert(
                action.arguments[0]
                    .comme_ref()
                    .expect("arité vérifiée au rejeu")
                    .clone(),
            ),
            "definirTypeSegment" => {
                let cable = action.arguments[0]
                    .comme_ref()
                    .expect("arité vérifiée au rejeu");
                let index = action.arguments[1]
                    .comme_nombre()
                    .expect("arité vérifiée au rejeu") as usize;
                vus_segment.insert((cable.clone(), index))
            }
            "fixerDistance" => {
                let a = action.arguments[0]
                    .comme_ref()
                    .expect("arité vérifiée au rejeu");
                let b = action.arguments[1]
                    .comme_ref()
                    .expect("arité vérifiée au rejeu");
                let cle = if a <= b {
                    (a.clone(), b.clone())
                } else {
                    (b.clone(), a.clone())
                };
                vus_distance.insert(cle)
            }
            "activerVariante" | "desactiverVariante" => vus_activation.insert(
                action.arguments[0]
                    .comme_ref()
                    .expect("arité vérifiée au rejeu")
                    .clone(),
            ),
            // Une suppression ne vise jamais un objet vivant : l'objet
            // est mort, l'entrée disparaît avec lui.
            "supprimerObjet" => false,
            // Créations, liaisons et réalisations : conservées telles
            // quelles (aucune n'est écrasée, toutes leurs cibles vivent).
            _ => true,
        };
    }

    let entrees: Vec<_> = journal
        .entrees
        .iter()
        .zip(garder)
        .filter(|(_, garde)| *garde)
        .map(|(entree, _)| entree.clone())
        .collect();

    // Empreinte du journal compacté, marque exclue : elle identifie le
    // point de convergence.
    let empreinte = empreinte_fnv1a(
        &Journal {
            version: journal.version,
            marque_convergence: None,
            entrees: entrees.clone(),
        }
        .serialiser(),
    );

    let journal_final = Journal {
        version: journal.version,
        entrees,
        marque_convergence: Some(MarqueConvergence {
            estampille: estampille.to_string(),
            auteur: auteur.to_string(),
            empreinte,
        }),
    };

    Ok(ResultatCompaction {
        entrees_avant: nombre,
        entrees_apres: journal_final.entrees.len(),
        journal: journal_final,
        empreinte,
    })
}

/// Empreinte FNV-1a 64 bits d'un texte (spécifiée dans
/// `docs/spec-journal.md` §7 pour la marque de convergence).
pub fn empreinte_fnv1a(texte: &str) -> u64 {
    let mut empreinte: u64 = 0xcbf2_9ce4_8422_2325;
    for octet in texte.as_bytes() {
        empreinte ^= u64::from(*octet);
        empreinte = empreinte.wrapping_mul(0x0000_0100_0000_01b3);
    }
    empreinte
}
