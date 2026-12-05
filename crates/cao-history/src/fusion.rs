//! Fusion de deux journaux divergents (modèle push/pull type git).
//!
//! Deux collaborateurs partent du même fichier, modifient chacun de leur
//! côté, puis synchronisent : la fusion identifie le préfixe commun,
//! regroupe les divergences en **blocs** (une transaction = un bloc),
//! propose un ordre, signale les **conflits** et permet de déplacer ou
//! retirer des blocs avec revalidation par rejeu (cdc §3.3).

use crate::rejeu::{rejouer, ErreurRejeu};
use cao_journal::{Action, Entree, Journal};
use cao_model::{Ref, Valeur};
use std::collections::BTreeSet;

/// Côté d'un journal dans une fusion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cote {
    /// Journal gauche (« local »).
    A,
    /// Journal droit (« distant »).
    B,
}

impl std::fmt::Display for Cote {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::A => "A",
            Self::B => "B",
        })
    }
}

/// Catégorie d'impact d'une action sur un objet, utilisée pour détecter
/// les conflits entre deux côtés.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Categorie {
    /// L'action crée l'objet référencé.
    Creation(Ref),
    /// L'action supprime l'objet référencé.
    Suppression(Ref),
    /// L'action écrit le champ nommé de l'objet (le nom propre est le
    /// champ `"nom"` ; les champs internes sont préfixés d'un `~`).
    Champ(Ref, String),
    /// L'action déplace l'objet dans son tableau blanc.
    Position(Ref),
    /// L'action fixe la distance entre deux objets.
    Distance(Ref, Ref),
}

/// Conflit détecté entre les deux côtés d'une fusion.
#[derive(Debug, Clone, PartialEq)]
pub struct Conflit {
    /// Description lisible (qu'objet, quel champ, quelles entrées).
    pub description: String,
    /// Entrée du côté A en cause.
    pub cote_a: Entree,
    /// Entrée du côté B en cause.
    pub cote_b: Entree,
}

/// Bloc de fusion : les entrées d'une même transaction (ou une entrée
/// isolée sans transaction). C'est l'unité de déplacement manuel.
#[derive(Debug, Clone, PartialEq)]
pub struct Bloc {
    /// Identifiant stable du bloc dans la fusion (ex. `A2`, `B0`).
    pub identifiant: String,
    /// Côté d'origine du bloc.
    pub cote: Cote,
    /// Identifiant de transaction, si les entrées en portaient une.
    pub transaction: Option<String>,
    /// Entrées du bloc, dans leur ordre d'origine.
    pub entrees: Vec<Entree>,
}

/// Erreur de fusion.
#[derive(Debug, thiserror::Error)]
pub enum ErreurFusion {
    /// Les deux journaux ne descendent pas du même fichier (ou l'un a
    /// été compacté sans que l'autre n'ait suivi).
    #[error("les journaux n'ont aucun historique commun (fichiers indépendants, ou compaction non suivie d'un côté)")]
    AucuneBaseCommune,
    /// L'un des journaux ne se rejoue pas seul (fichier corrompu).
    #[error("le journal {cote} est invalide : {erreur}")]
    JournalInvalide {
        /// Côté fautif.
        cote: Cote,
        /// Erreur de rejeu correspondante.
        erreur: ErreurRejeu,
    },
}

/// Résultat d'une fusion : journal proposé, blocs, conflits, et validité
/// du rejeu de l'ordre courant.
#[derive(Debug, Clone, PartialEq)]
pub struct Fusion {
    /// Préfixe commun aux deux journaux (base partagée).
    pub base: Vec<Entree>,
    /// Blocs divergents (ceux du côté A puis ceux du côté B).
    pub blocs: Vec<Bloc>,
    /// Ordre courant des blocs (indices dans `blocs`).
    pub ordre: Vec<usize>,
    /// Conflits détectés entre les deux côtés.
    pub conflits: Vec<Conflit>,
    /// Avertissement (ex. fusion au-delà d'une compaction).
    pub avertissement: Option<String>,
    /// Le journal proposé se rejoue-t-il sans erreur ?
    pub valide: bool,
    /// Première erreur de rejeu de l'ordre courant, le cas échéant.
    pub erreur: Option<ErreurRejeu>,
}

impl Fusion {
    /// Le journal correspondant à l'ordre courant des blocs.
    pub fn journal(&self) -> Journal {
        let mut entrees = self.base.clone();
        for index in &self.ordre {
            entrees.extend(self.blocs[*index].entrees.iter().cloned());
        }
        Journal {
            version: 1,
            marque_convergence: None,
            entrees,
        }
    }

    /// Déplace un bloc à une autre position de l'ordre, puis revalide le
    /// journal par rejeu.
    pub fn deplacer_bloc(&mut self, identifiant: &str, position: usize) -> Result<(), String> {
        let index_bloc = self
            .blocs
            .iter()
            .position(|bloc| bloc.identifiant == identifiant)
            .ok_or_else(|| format!("bloc inconnu : {identifiant}"))?;
        let position_courante = self
            .ordre
            .iter()
            .position(|&index| index == index_bloc)
            .ok_or_else(|| format!("bloc déjà retiré : {identifiant}"))?;
        self.ordre.remove(position_courante);
        let position = position.min(self.ordre.len());
        self.ordre.insert(position, index_bloc);
        self.revalider();
        Ok(())
    }

    /// Retire un bloc de l'ordre (résolution de conflit : écarter la
    /// version d'un côté), puis revalide.
    pub fn retirer_bloc(&mut self, identifiant: &str) -> Result<(), String> {
        let index_bloc = self
            .blocs
            .iter()
            .position(|bloc| bloc.identifiant == identifiant)
            .ok_or_else(|| format!("bloc inconnu : {identifiant}"))?;
        let position_courante = self
            .ordre
            .iter()
            .position(|&index| index == index_bloc)
            .ok_or_else(|| format!("bloc déjà retiré : {identifiant}"))?;
        self.ordre.remove(position_courante);
        self.revalider();
        Ok(())
    }

    /// Rejoue le journal courant et met à jour `valide`/`erreur`.
    fn revalider(&mut self) {
        match rejouer(&self.journal()) {
            Ok(_) => {
                self.valide = true;
                self.erreur = None;
            }
            Err(erreur) => {
                self.valide = false;
                self.erreur = Some(erreur);
            }
        }
    }
}

/// Fusionne deux journaux partageant un préfixe commun.
///
/// - Le préfixe commun est conservé tel quel.
/// - Les divergences sont regroupées en blocs : par défaut, les blocs du
///   côté A puis ceux du côté B (chaque côté est cohérent en lui-même).
/// - Les conflits (même objet touché incompatiblement des deux côtés)
///   sont listés ; la fusion reste retournée, la validité du journal
///   proposé est signalée par [`Fusion::valide`].
pub fn fusionner(gauche: &Journal, droite: &Journal) -> Result<Fusion, ErreurFusion> {
    rejouer(gauche).map_err(|erreur| ErreurFusion::JournalInvalide {
        cote: Cote::A,
        erreur,
    })?;
    rejouer(droite).map_err(|erreur| ErreurFusion::JournalInvalide {
        cote: Cote::B,
        erreur,
    })?;

    let base_len = gauche
        .entrees
        .iter()
        .zip(droite.entrees.iter())
        .take_while(|(a, b)| a == b)
        .count();
    if base_len == 0 && (!gauche.entrees.is_empty() || !droite.entrees.is_empty()) {
        return Err(ErreurFusion::AucuneBaseCommune);
    }

    let base = gauche.entrees[..base_len].to_vec();
    let divergence_a = &gauche.entrees[base_len..];
    let divergence_b = &droite.entrees[base_len..];

    let mut blocs = grouper(divergence_a, Cote::A);
    blocs.extend(grouper(divergence_b, Cote::B));

    let conflits = detecter_conflits(divergence_a, divergence_b);

    let avertissement = match (
        gauche.marque_convergence.is_some(),
        droite.marque_convergence.is_some(),
    ) {
        (true, false) | (false, true) => Some(
            "l'un des deux journaux a été compacté et l'autre non : vérifiez que les \
             modifications non poussées ont bien été fusionnées avant la compaction (cdc §3.4)"
                .to_string(),
        ),
        _ => None,
    };

    let mut fusion = Fusion {
        base,
        blocs,
        ordre: Vec::new(),
        conflits,
        avertissement,
        valide: false,
        erreur: None,
    };
    fusion.ordre = (0..fusion.blocs.len()).collect();
    fusion.revalider();
    Ok(fusion)
}

/// Regroupe les entrées divergentes d'un côté en blocs.
fn grouper(entrees: &[Entree], cote: Cote) -> Vec<Bloc> {
    let mut blocs: Vec<Bloc> = Vec::new();
    for entree in entrees {
        let transaction = &entree.transaction;
        if let Some(dernier) = blocs.last_mut() {
            if transaction.is_some() && dernier.transaction == *transaction {
                dernier.entrees.push(entree.clone());
                continue;
            }
        }
        blocs.push(Bloc {
            identifiant: String::new(),
            cote,
            transaction: transaction.clone(),
            entrees: vec![entree.clone()],
        });
    }
    for (numero, bloc) in blocs.iter_mut().enumerate() {
        bloc.identifiant = format!("{cote}{numero}");
    }
    blocs
}

/// Détection des conflits : deux entrées divergentes sont en conflit si
/// elles touchent le même objet de façon incompatible (même champ écrit,
/// même position, suppression contre modification, double création).
fn detecter_conflits(divergence_a: &[Entree], divergence_b: &[Entree]) -> Vec<Conflit> {
    let mut conflits = Vec::new();
    let mut vus: BTreeSet<(usize, usize)> = BTreeSet::new();
    for (index_a, entree_a) in divergence_a.iter().enumerate() {
        for (index_b, entree_b) in divergence_b.iter().enumerate() {
            let paire = touches(&entree_a.action)
                .into_iter()
                .flat_map(|categorie_a| {
                    touches(&entree_b.action)
                        .into_iter()
                        .map(move |categorie_b| (categorie_a.clone(), categorie_b))
                })
                .find(|(categorie_a, categorie_b)| en_conflit(categorie_a, categorie_b));
            let Some((categorie_a, categorie_b)) = paire else {
                continue;
            };
            if !vus.insert((index_a, index_b)) {
                continue;
            }
            conflits.push(Conflit {
                description: decrire_conflit(&categorie_a, &categorie_b),
                cote_a: entree_a.clone(),
                cote_b: entree_b.clone(),
            });
        }
    }
    conflits
}

/// Les impacts d'une action sur des objets du modèle.
fn touches(action: &Action) -> Vec<Categorie> {
    let ref_argument = |index: usize| {
        action
            .arguments
            .get(index)
            .and_then(Valeur::comme_ref)
            .cloned()
    };
    let creation = || {
        action
            .sorties
            .iter()
            .find_map(|valeur| valeur.comme_ref().cloned())
            .map(Categorie::Creation)
    };
    let champ =
        |nom: &str| ref_argument(0).map(|reference| Categorie::Champ(reference, nom.to_string()));
    match action.nom.as_str() {
        "creerObjet"
        | "creerJoint"
        | "creerTrait"
        | "creerPoint"
        | "creerFleche"
        | "creerPointConnexion"
        | "creerCable"
        | "ajouterNoeud" => creation().into_iter().collect(),
        "creerVariante" => creation().into_iter().collect(),
        "definirRealisation" => {
            // La réalisation écrit le champ interne du joint et crée
            // son contenu.
            let mut impacts = champ(REALISATION).into_iter().collect::<Vec<_>>();
            impacts.extend(creation());
            impacts
        }
        "renommerObjet" => champ("nom").into_iter().collect(),
        "definirChamp" => {
            let nom = action
                .arguments
                .get(1)
                .and_then(Valeur::comme_texte)
                .unwrap_or_default();
            ref_argument(0)
                .map(|reference| Categorie::Champ(reference, nom.to_string()))
                .into_iter()
                .collect()
        }
        "deplacerObjet" | "deplacerNoeud" => ref_argument(0)
            .map(Categorie::Position)
            .into_iter()
            .collect(),
        "definirTypeSegment" => {
            let index = action
                .arguments
                .get(1)
                .and_then(Valeur::comme_nombre)
                .unwrap_or_default();
            ref_argument(0)
                .map(|reference| Categorie::Champ(reference, format!("segment {index}")))
                .into_iter()
                .collect()
        }
        "supprimerObjet" => ref_argument(0)
            .map(Categorie::Suppression)
            .into_iter()
            .collect(),
        "activerVariante" | "desactiverVariante" => champ(VARIANTE_ACTIVE).into_iter().collect(),
        "fixerDistance" => ref_argument(0)
            .and_then(|a| ref_argument(1).map(|b| Categorie::Distance(a, b)))
            .into_iter()
            .collect(),
        _ => Vec::new(),
    }
}

/// Champ interne porté par `activerVariante`.
const VARIANTE_ACTIVE: &str = "~varianteActive";
/// Champ interne porté par `definirRealisation`.
const REALISATION: &str = "~realisation";

fn en_conflit(a: &Categorie, b: &Categorie) -> bool {
    match (a, b) {
        (Categorie::Creation(x), Categorie::Creation(y)) => x == y,
        (Categorie::Suppression(x), Categorie::Suppression(y)) => x == y,
        (Categorie::Suppression(x), Categorie::Champ(y, _))
        | (Categorie::Champ(y, _), Categorie::Suppression(x)) => x == y,
        (Categorie::Suppression(x), Categorie::Position(y))
        | (Categorie::Position(y), Categorie::Suppression(x)) => x == y,
        (Categorie::Suppression(x), Categorie::Distance(y, z))
        | (Categorie::Distance(y, z), Categorie::Suppression(x)) => x == y || x == z,
        (Categorie::Champ(x, champ_a), Categorie::Champ(y, champ_b)) => {
            x == y && champ_a == champ_b
        }
        (Categorie::Position(x), Categorie::Position(y)) => x == y,
        (Categorie::Distance(x1, y1), Categorie::Distance(x2, y2)) => {
            (x1 == x2 && y1 == y2) || (x1 == y2 && y1 == x2)
        }
        _ => false,
    }
}

/// Décrit le conflit à partir de la première paire de catégories en
/// conflit (une de chaque côté).
fn decrire_conflit(a: &Categorie, b: &Categorie) -> String {
    match (a, b) {
        (Categorie::Creation(x), Categorie::Creation(_)) => {
            format!("l'objet {x} est créé des deux côtés")
        }
        (Categorie::Suppression(x), Categorie::Suppression(_)) => {
            format!("l'objet {x} est supprimé des deux côtés")
        }
        (Categorie::Suppression(x), _) | (_, Categorie::Suppression(x)) => {
            format!("l'objet {x} est supprimé d'un côté et modifié de l'autre")
        }
        (Categorie::Champ(x, champ), Categorie::Champ(_, _)) => {
            format!("le champ « {champ} » de {x} est modifié des deux côtés")
        }
        (Categorie::Position(x), Categorie::Position(_)) => {
            format!("la position de {x} est modifiée des deux côtés")
        }
        (Categorie::Distance(x, y), Categorie::Distance(_, _)) => {
            format!("la distance entre {x} et {y} est modifiée des deux côtés")
        }
        _ => "modification incompatible du même objet".to_string(),
    }
}
