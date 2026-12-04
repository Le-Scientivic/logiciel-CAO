//! Application : machine à états Accueil → Mode → Éditeur, et éditeur
//! du mode Modélisation 3D — diagramme A0 (phase 3).

use crate::modes::{Mode, MODES};
use crate::projet::{ErreurProjet, Projet, FICHIER_JOURNAL};
use crate::tableau_blanc::{
    CorpsElement, ElementAffiche, EvenementTableau, FlecheAffichee, TableauBlanc,
};
use cao_history::Transaction;
use cao_model::{Ref, TypeObjet};
use egui::Vec2;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// Champs A0 éditables d'une bulle (cdc §4.1).
const CHAMPS_A0: [(&str, &str); 5] = [
    ("action", "Action réalisée"),
    ("contrainteEnergie", "Contrainte d'alimentation en énergie"),
    ("contrainteConfiguration", "Contrainte de configuration"),
    ("contrainteReglage", "Contrainte de réglage"),
    ("contrainteExploitation", "Contrainte d'exploitation"),
];

/// Ordre d'affichage des contraintes sur la bulle.
const CONTRAINTES_A0: [&str; 4] = [
    "contrainteEnergie",
    "contrainteConfiguration",
    "contrainteReglage",
    "contrainteExploitation",
];

/// Message éphémère affiché en surimpression.
pub struct Message {
    texte: String,
    erreur: bool,
    expiration: Instant,
}

fn signaler(message: &mut Option<Message>, texte: impl Into<String>, erreur: bool) {
    *message = Some(Message {
        texte: texte.into(),
        erreur,
        expiration: Instant::now() + Duration::from_secs(4),
    });
}

/// L'application complète.
pub struct Application {
    ecran: Ecran,
    auteur: String,
    message: Option<Message>,
}

enum Ecran {
    Accueil,
    ChoixProjet { mode: &'static Mode },
    Editeur(Box<Editeur>),
}

/// Catalogue des joints normalisés (spec-journal §6.4).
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

/// La nature du plateau courant : elle détermine l'éditeur affiché
/// (bulles A0, joints, traits et points...).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nature {
    /// Diagramme A0 (défaut : racine, bulles, objets de CAO).
    A0,
    /// Schéma cinématique : des joints que l'on relie.
    SchemaCinematique,
    /// Sous-schéma : des traits (pièces) et des points de liaison.
    SousSchema,
    /// Représentation 3D réservée (visualiseur : phase 6).
    Representation3d,
}

/// Éditeur d'un projet dans un mode donné.
pub struct Editeur {
    projet: Projet,
    mode: &'static Mode,
    selection: Option<Ref>,
    tableau: TableauBlanc,
    /// Conteneurs dans lesquels on est entré, du parent vers l'enfant.
    pile: Vec<Ref>,
    /// Outil « connecter » actif (création de flèches ou de liaisons).
    outil_connexion: bool,
    /// Source en attente de cible pour l'outil « connecter ».
    connexion_source: Option<Ref>,
    /// Type de flux de la prochaine flèche.
    type_flux: String,
    /// Type de joint de la prochaine création (catalogue §6.4).
    type_joint: String,
    /// Outil « tracer un trait » (sous-schéma).
    outil_trace: bool,
    /// Outil « point de liaison » (sous-schéma) et les deux traits
    /// déjà cliqués, en attente du placement.
    outil_point: bool,
    point_trait_a: Option<Ref>,
    point_trait_b: Option<Ref>,
    /// Tampons des distances (mm) vers les joints liés à la sélection.
    tampons_distance: BTreeMap<Ref, String>,
    /// Tampon du champ nom de la sélection.
    tampon_nom: String,
    /// Tampons des champs A0 de la sélection.
    tampons: BTreeMap<String, String>,
    /// Tampon du titre de la variante affichée.
    tampon_titre: String,
    /// Clé de synchronisation du tampon de titre.
    cle_titre: String,
    journal_visible: bool,
    /// Demande de retour à l'accueil (traitée hors de l'emprunt).
    demande_retour: bool,
}

impl Editeur {
    /// Ouvre l'éditeur sur un projet.
    pub fn nouveau(projet: Projet, mode: &'static Mode) -> Self {
        Self {
            projet,
            mode,
            selection: None,
            tableau: TableauBlanc::nouveau(),
            pile: Vec::new(),
            outil_connexion: false,
            connexion_source: None,
            type_flux: "energie".to_string(),
            type_joint: "pivot".to_string(),
            outil_trace: false,
            outil_point: false,
            point_trait_a: None,
            point_trait_b: None,
            tampons_distance: BTreeMap::new(),
            tampon_nom: String::new(),
            tampons: BTreeMap::new(),
            tampon_titre: String::new(),
            cle_titre: String::new(),
            journal_visible: true,
            demande_retour: false,
        }
    }

    /// La sélection courante, le cas échéant.
    pub fn selection(&self) -> Option<&Ref> {
        self.selection.as_ref()
    }

    /// Le projet édité (lecture seule).
    pub fn projet(&self) -> &Projet {
        &self.projet
    }

    /// Enregistre le projet sur disque.
    pub fn enregistrer(&mut self) -> Result<(), crate::projet::ErreurProjet> {
        self.projet.enregistrer()
    }

    /// Le conteneur visité (bulle dans laquelle on est entré, ou racine).
    pub fn conteneur_courant(&self) -> Ref {
        self.pile
            .last()
            .cloned()
            .unwrap_or_else(|| self.projet.racine.clone())
    }

    /// Le plateau affiché : la variante active du conteneur, ou le
    /// conteneur lui-même (vue principale).
    pub fn plateau(&self) -> Ref {
        match self.variante_active() {
            Some(variante) => variante,
            None => self.conteneur_courant(),
        }
    }

    /// La variante active du conteneur courant, si elle existe et vit.
    pub fn variante_active(&self) -> Option<Ref> {
        let conteneur = self.conteneur_courant();
        self.projet
            .modele
            .variante_active
            .get(&conteneur)
            .filter(|variante| self.projet.modele.objet_vivant(variante).is_some())
            .cloned()
    }

    /// Les variantes du conteneur courant, dans l'ordre de création.
    pub fn variantes(&self) -> Vec<Ref> {
        let conteneur = self.conteneur_courant();
        self.projet
            .enfants_vivants(&conteneur)
            .into_iter()
            .filter(|reference| {
                self.projet
                    .modele
                    .objet_vivant(reference)
                    .is_some_and(|objet| objet.type_objet == TypeObjet::Variante)
            })
            .collect()
    }

    /// La nature du plateau courant (champ `nature` du conteneur).
    pub fn nature(&self) -> Nature {
        let conteneur = self.conteneur_courant();
        match self.champ_de(&conteneur, "nature").as_str() {
            "schemaCinematique" => Nature::SchemaCinematique,
            "sousSchema" => Nature::SousSchema,
            "representation3d" => Nature::Representation3d,
            _ => Nature::A0,
        }
    }

    /// Les éléments du plateau courant, selon sa nature.
    pub fn elements(&self) -> Vec<ElementAffiche> {
        match self.nature() {
            Nature::A0 => self.elements_a0(),
            Nature::SchemaCinematique => self.elements_joints(),
            Nature::SousSchema => self.elements_sous_schema(),
            Nature::Representation3d => Vec::new(),
        }
    }

    /// Les éléments d'un plateau A0 (bulles et objets).
    fn elements_a0(&self) -> Vec<ElementAffiche> {
        let plateau = self.plateau();
        self.projet
            .enfants_vivants(&plateau)
            .into_iter()
            .filter(|reference| {
                // L'élément réalisateur du plateau vit dans sa bulle mais
                // n'en est pas la décomposition : il est masqué (la bulle
                // le présente comme un bouton).
                self.realisateur_de(&plateau).as_ref() != Some(reference)
                    && self
                        .projet
                        .modele
                        .objet_vivant(reference)
                        .is_some_and(|objet| {
                            matches!(objet.type_objet, TypeObjet::BulleA0 | TypeObjet::Conteneur)
                        })
            })
            .map(|reference| {
                let objet = self
                    .projet
                    .modele
                    .objet_vivant(&reference)
                    .expect("les enfants vivants sont vivants");
                let corps = match objet.type_objet {
                    TypeObjet::BulleA0 => {
                        let realisateur_ref = self.realisateur_de(&reference);
                        let realisateur = match &realisateur_ref {
                            Some(r) => self.nom_de(r).unwrap_or_else(|| "(sans nom)".to_string()),
                            None => self.champ_de(&reference, "elementRealisateur"),
                        };
                        CorpsElement::BulleA0 {
                            contraintes: CONTRAINTES_A0
                                .iter()
                                .map(|champ| self.champ_de(&reference, champ))
                                .collect(),
                            action: self.champ_de(&reference, "action"),
                            realisateur,
                            reference_realisateur: realisateur_ref,
                        }
                    }
                    _ => CorpsElement::Carte {
                        sous_titre: etiquette_type(objet.type_objet),
                        titre: objet
                            .nom
                            .clone()
                            .unwrap_or_else(|| "(sans nom)".to_string()),
                    },
                };
                ElementAffiche {
                    position: self
                        .projet
                        .modele
                        .positions
                        .get(&reference)
                        .copied()
                        .unwrap_or((0.0, 0.0)),
                    corps,
                    reference,
                }
            })
            .collect()
    }

    /// Les joints d'un plateau « schéma cinématique ».
    fn elements_joints(&self) -> Vec<ElementAffiche> {
        let plateau = self.plateau();
        self.projet
            .enfants_vivants(&plateau)
            .into_iter()
            .filter(|reference| {
                self.projet
                    .modele
                    .objet_vivant(reference)
                    .is_some_and(|objet| objet.type_objet == TypeObjet::Joint)
            })
            .map(|reference| ElementAffiche {
                position: self
                    .projet
                    .modele
                    .positions
                    .get(&reference)
                    .copied()
                    .unwrap_or((0.0, 0.0)),
                corps: CorpsElement::Joint {
                    type_joint: self
                        .projet
                        .modele
                        .types_joint
                        .get(&reference)
                        .cloned()
                        .unwrap_or_else(|| "inconnu".to_string()),
                },
                reference,
            })
            .collect()
    }

    /// Les éléments d'un plateau « sous-schéma » : des joints (le
    /// sous-schéma est un schéma cinématique, ex. 3 ponctuelles),
    /// des traits (pièces) et des points de liaison entre eux.
    fn elements_sous_schema(&self) -> Vec<ElementAffiche> {
        let plateau = self.plateau();
        let mut elements = self.elements_joints();
        // Traits (pièces à interfacer).
        for reference in self.projet.enfants_vivants(&plateau) {
            let Some(objet) = self.projet.modele.objet_vivant(&reference) else {
                continue;
            };
            if objet.type_objet != TypeObjet::Trait {
                continue;
            }
            let Some((debut, fin)) = self.projet.modele.traits.get(&reference) else {
                continue;
            };
            let (debut, fin) = (*debut, *fin);
            elements.push(ElementAffiche {
                position: ((debut.0 + fin.0) / 2.0, (debut.1 + fin.1) / 2.0),
                corps: CorpsElement::Trait {
                    debut: (debut.0, debut.1),
                    fin: (fin.0, fin.1),
                },
                reference,
            });
        }
        // Points de liaison : sans parent dans le cœur, ils sont
        // rattachés au plateau par leurs traits.
        for (reference, point) in &self.projet.modele.points {
            if self.projet.modele.objet_vivant(reference).is_none() {
                continue;
            }
            let traits_du_plateau =
                [point.trait_a.clone(), point.trait_b.clone()]
                    .iter()
                    .all(|trait_ref| {
                        self.projet.modele.objet_vivant(trait_ref).is_some()
                            && self.projet.parent_de(trait_ref) == Some(plateau.clone())
                    });
            if traits_du_plateau {
                elements.push(ElementAffiche {
                    position: (point.coordonnees.0, point.coordonnees.1),
                    corps: CorpsElement::Point,
                    reference: reference.clone(),
                });
            }
        }
        elements
    }

    /// Les flèches (ou liaisons) du plateau courant.
    pub fn fleches(&self) -> Vec<FlecheAffichee> {
        match self.nature() {
            Nature::A0 => self.fleches_a0(),
            Nature::SchemaCinematique | Nature::SousSchema => self.liaisons_joints(),
            _ => Vec::new(),
        }
    }

    /// Les flux typés d'un plateau A0.
    fn fleches_a0(&self) -> Vec<FlecheAffichee> {
        let plateau = self.plateau();
        self.projet
            .modele
            .fleches
            .iter()
            .filter(|(reference, fleche)| {
                self.projet.modele.objet_vivant(reference).is_some()
                    && self.projet.parent_de(reference) == Some(plateau.clone())
                    && self.projet.modele.objet_vivant(&fleche.source).is_some()
                    && self.projet.modele.objet_vivant(&fleche.cible).is_some()
            })
            .map(|(reference, fleche)| FlecheAffichee {
                reference: reference.clone(),
                source: fleche.source.clone(),
                cible: fleche.cible.clone(),
                position_source: self
                    .projet
                    .modele
                    .positions
                    .get(&fleche.source)
                    .copied()
                    .unwrap_or((0.0, 0.0)),
                position_cible: self
                    .projet
                    .modele
                    .positions
                    .get(&fleche.cible)
                    .copied()
                    .unwrap_or((0.0, 0.0)),
                type_flux: fleche.type_flux.clone(),
                avec_pointe: true,
            })
            .collect()
    }

    /// Les liaisons (non orientées) entre joints du plateau.
    fn liaisons_joints(&self) -> Vec<FlecheAffichee> {
        let plateau = self.plateau();
        self.projet
            .modele
            .liaisons_joints
            .iter()
            .filter(|(a, b)| {
                [a, b].iter().all(|joint| {
                    self.projet.modele.objet_vivant(joint).is_some()
                        && self.projet.parent_de(joint) == Some(plateau.clone())
                })
            })
            .map(|(a, b)| FlecheAffichee {
                // Une liaison n'est pas un objet : la sélection tombe sur
                // le joint source.
                reference: a.clone(),
                source: a.clone(),
                cible: b.clone(),
                position_source: self
                    .projet
                    .modele
                    .positions
                    .get(a)
                    .copied()
                    .unwrap_or((0.0, 0.0)),
                position_cible: self
                    .projet
                    .modele
                    .positions
                    .get(b)
                    .copied()
                    .unwrap_or((0.0, 0.0)),
                type_flux: String::new(),
                avec_pointe: false,
            })
            .collect()
    }

    /// Le type de flux de la prochaine connexion.
    pub fn definir_type_flux(&mut self, type_flux: &str) {
        self.type_flux = type_flux.to_string();
    }

    /// Saisit le tampon du champ nom (tests et inspecteur).
    pub fn saisir_nom(&mut self, nom: &str) {
        self.tampon_nom = nom.to_string();
    }

    /// Saisit le tampon d'un champ A0 (tests et inspecteur).
    pub fn saisir_champ(&mut self, champ: &str, valeur: &str) {
        self.tampons.insert(champ.to_string(), valeur.to_string());
    }

    /// Traduit un événement du tableau en transactions du cœur.
    pub fn traiter_evenement(
        &mut self,
        evenement: EvenementTableau,
        auteur: &str,
        message: &mut Option<Message>,
    ) {
        match evenement {
            EvenementTableau::Selection(reference) => {
                // Outil « point » (sous-schéma) : mémorise les deux
                // traits cliqués avant le placement.
                if self.outil_point
                    && self
                        .projet
                        .modele
                        .objet_vivant(&reference)
                        .is_some_and(|objet| objet.type_objet == TypeObjet::Trait)
                {
                    if self.point_trait_a.is_none() {
                        self.point_trait_a = Some(reference.clone());
                    } else if self.point_trait_b.is_none()
                        && self.point_trait_a.as_ref() != Some(&reference)
                    {
                        self.point_trait_b = Some(reference.clone());
                    }
                }
                // Outil « connecter » : premier clic = source, second = cible.
                if self.outil_connexion {
                    match self.connexion_source.take() {
                        Some(source) => {
                            if source != reference {
                                match self.nature() {
                                    Nature::SchemaCinematique | Nature::SousSchema => {
                                        self.relier_joints(&source, &reference, auteur, message)
                                    }
                                    _ => self.creer_fleche(&source, &reference, auteur, message),
                                }
                            }
                        }
                        None => self.connexion_source = Some(reference.clone()),
                    }
                }
                self.sync_tampons(&reference);
                self.selection = Some(reference);
            }
            EvenementTableau::Deselection => {
                self.selection = None;
                self.connexion_source = None;
            }
            EvenementTableau::Deplacement {
                reference,
                position,
            } => {
                // Traits et points sont figés à ce stade (aucune action
                // de modification dans le cœur).
                let fige = self
                    .projet
                    .modele
                    .objet_vivant(&reference)
                    .is_some_and(|objet| {
                        matches!(objet.type_objet, TypeObjet::Trait | TypeObjet::Point)
                    });
                if fige {
                    return;
                }
                let mut transaction = Transaction::nouvelle(auteur, &self.projet.modele);
                if let Err(erreur) = transaction.deplacer_objet(&reference, position.0, position.1)
                {
                    signaler(message, erreur.to_string(), true);
                    return;
                }
                self.appliquer(transaction, message);
            }
            EvenementTableau::Creation { position } => match self.nature() {
                Nature::SchemaCinematique => {
                    self.creer_joint(position.0, position.1, auteur, message)
                }
                Nature::SousSchema => {
                    // Point armé : le double-clic place le point de
                    // liaison ; sinon on crée un joint.
                    if self.point_trait_a.is_some() && self.point_trait_b.is_some() {
                        self.placer_point(position, auteur, message);
                    } else {
                        self.creer_joint(position.0, position.1, auteur, message);
                    }
                }
                Nature::A0 => {
                    let mut transaction = Transaction::nouvelle(auteur, &self.projet.modele);
                    let Ok(reference) =
                        transaction.creer_objet(&self.plateau(), TypeObjet::BulleA0)
                    else {
                        signaler(message, "création impossible", true);
                        return;
                    };
                    let _ = transaction.renommer_objet(&reference, "Nouvelle bulle");
                    let _ = transaction.deplacer_objet(&reference, position.0, position.1);
                    self.appliquer(transaction, message);
                    self.tampon_nom = "Nouvelle bulle".to_string();
                    self.selection = Some(reference);
                }
                Nature::Representation3d => {}
            },
            EvenementTableau::Tracer { debut, fin } => {
                let mut transaction = Transaction::nouvelle(auteur, &self.projet.modele);
                if let Err(erreur) = transaction.creer_trait(
                    &self.plateau(),
                    (debut.0, debut.1, 0.0),
                    (fin.0, fin.1, 0.0),
                ) {
                    signaler(message, erreur.to_string(), true);
                    return;
                }
                self.appliquer(transaction, message);
            }
            EvenementTableau::Ouverture(reference) => self.entrer(&reference, message),
        }
    }

    /// Entre dans un élément (double-clic, ou bouton réalisateur) :
    /// bulle, objet conteneur, ou joint via sa réalisation.
    fn entrer(&mut self, reference: &Ref, message: &mut Option<Message>) {
        let type_objet = self
            .projet
            .modele
            .objet_vivant(reference)
            .map(|objet| objet.type_objet);
        match type_objet {
            Some(TypeObjet::BulleA0 | TypeObjet::Conteneur) => {}
            Some(TypeObjet::Joint) => {
                // Entrer dans un joint, c'est entrer dans sa réalisation.
                match self
                    .projet
                    .modele
                    .realisations
                    .get(reference)
                    .filter(|realisation| {
                        self.projet
                            .modele
                            .objet_vivant(&realisation.contenu)
                            .is_some()
                    })
                {
                    Some(realisation) => {
                        let contenu = realisation.contenu.clone();
                        // Un double-clic déclenche deux entrées : la
                        // seconde est ignorée.
                        if self.pile.last() == Some(&contenu) {
                            return;
                        }
                        self.pile.push(contenu);
                        self.selection = None;
                        self.connexion_source = None;
                        self.tableau.recadrer();
                    }
                    None => signaler(
                        message,
                        "Joint vide : choisissez sa réalisation dans l'inspecteur (sous-schéma ou représentation 3D).",
                        false,
                    ),
                }
                return;
            }
            _ => {
                signaler(message, "On n'entre que dans une bulle ou un objet.", true);
                return;
            }
        }
        // Un double-clic sur le bouton réalisateur déclenche deux
        // entrées : la seconde est ignorée.
        if self.pile.last() == Some(reference) {
            return;
        }
        self.pile.push(reference.clone());
        self.selection = None;
        self.connexion_source = None;
        self.tableau.recadrer();
    }

    /// Remonte d'un niveau dans la hiérarchie.
    pub fn remonter(&mut self) {
        self.pile.pop();
        self.selection = None;
        self.connexion_source = None;
        self.tableau.recadrer();
    }

    /// Le fil d'Ariane (racine puis bulles visitées).
    fn fil_ariane(&self) -> Vec<(Ref, String)> {
        let mut fil = vec![(self.projet.racine.clone(), self.projet.nom())];
        for conteneur in &self.pile {
            let nom = self
                .projet
                .modele
                .objet_vivant(conteneur)
                .and_then(|objet| objet.nom.clone())
                .unwrap_or_else(|| "(sans nom)".to_string());
            fil.push((conteneur.clone(), nom));
        }
        fil
    }

    /// Crée une flèche typée entre deux éléments du plateau.
    pub fn creer_fleche(
        &mut self,
        source: &Ref,
        cible: &Ref,
        auteur: &str,
        message: &mut Option<Message>,
    ) {
        let type_flux = self.type_flux.trim().to_string();
        if type_flux.is_empty() {
            signaler(message, "Le type de flux est vide.", true);
            return;
        }
        let mut transaction = Transaction::nouvelle(auteur, &self.projet.modele);
        if let Err(erreur) = transaction.creer_fleche(source, cible, &type_flux) {
            signaler(message, erreur.to_string(), true);
            return;
        }
        self.appliquer(transaction, message);
    }

    /// Relie deux flèches de même type (cdc §4.1).
    pub fn relier_fleches(
        &mut self,
        a: &Ref,
        b: &Ref,
        auteur: &str,
        message: &mut Option<Message>,
    ) {
        let mut transaction = Transaction::nouvelle(auteur, &self.projet.modele);
        if let Err(erreur) = transaction.relier_fleches(a, b) {
            signaler(message, erreur.to_string(), true);
            return;
        }
        self.appliquer(transaction, message);
    }

    /// Le type de joint de la prochaine création.
    pub fn definir_type_joint(&mut self, type_joint: &str) {
        self.type_joint = type_joint.to_string();
    }

    /// Crée un joint du type choisi, à la position donnée.
    pub fn creer_joint(&mut self, x: f64, y: f64, auteur: &str, message: &mut Option<Message>) {
        let type_joint = self.type_joint.trim().to_string();
        let mut transaction = Transaction::nouvelle(auteur, &self.projet.modele);
        let Ok(joint) = transaction.creer_joint(&self.plateau(), &type_joint) else {
            signaler(message, "création de joint impossible", true);
            return;
        };
        let _ = transaction.deplacer_objet(&joint, x, y);
        self.appliquer(transaction, message);
        self.selection = Some(joint);
    }

    /// Relie deux joints du plateau courant (cdc §4.3).
    pub fn relier_joints(&mut self, a: &Ref, b: &Ref, auteur: &str, message: &mut Option<Message>) {
        let mut transaction = Transaction::nouvelle(auteur, &self.projet.modele);
        if let Err(erreur) = transaction.relier_joints(a, b) {
            signaler(message, erreur.to_string(), true);
            return;
        }
        self.appliquer(transaction, message);
    }

    /// Fixe la distance (en millimètres) entre deux éléments.
    pub fn fixer_distance(
        &mut self,
        a: &Ref,
        b: &Ref,
        distance: f64,
        auteur: &str,
        message: &mut Option<Message>,
    ) {
        let mut transaction = Transaction::nouvelle(auteur, &self.projet.modele);
        if let Err(erreur) = transaction.fixer_distance(a, b, distance) {
            signaler(message, erreur.to_string(), true);
            return;
        }
        self.appliquer(transaction, message);
    }

    /// La distance (mm) entre deux éléments, si elle est fixée.
    pub fn distance_entre(&self, a: &Ref, b: &Ref) -> Option<f64> {
        let cle = if a <= b {
            (a.clone(), b.clone())
        } else {
            (b.clone(), a.clone())
        };
        self.projet.modele.distances.get(&cle).copied()
    }

    /// Les joints liés au joint donné, présents sur le plateau courant.
    pub fn joints_lies(&self, joint: &Ref) -> Vec<Ref> {
        self.projet
            .modele
            .liaisons_joints
            .iter()
            .filter(|(a, b)| a == joint || b == joint)
            .map(|(a, b)| if a == joint { b.clone() } else { a.clone() })
            .filter(|autre| {
                self.projet.modele.objet_vivant(autre).is_some()
                    && self.projet.parent_de(autre) == Some(self.plateau())
            })
            .collect()
    }

    /// Crée la réalisation du joint sélectionné : `"sousSchema"` ou
    /// `"representation3d"` (cdc §4.3).
    pub fn creer_realisation(
        &mut self,
        type_realisation: &str,
        auteur: &str,
        message: &mut Option<Message>,
    ) {
        let Some(joint) = self.selection.clone() else {
            return;
        };
        if !self
            .projet
            .modele
            .objet_vivant(&joint)
            .is_some_and(|objet| objet.type_objet == TypeObjet::Joint)
        {
            signaler(message, "Sélectionnez d'abord un joint.", true);
            return;
        }
        let mut transaction = Transaction::nouvelle(auteur, &self.projet.modele);
        let Ok(contenu) = transaction.definir_realisation(&joint, type_realisation) else {
            signaler(message, "création de réalisation impossible", true);
            return;
        };
        match type_realisation {
            "sousSchema" => {
                let _ = transaction.renommer_objet(&contenu, "Sous-schéma");
                let _ = transaction.definir_champ(&contenu, "nature", "sousSchema");
            }
            "representation3d" => {
                let _ = transaction.renommer_objet(&contenu, "Représentation 3D");
                let _ = transaction.definir_champ(&contenu, "nature", "representation3d");
            }
            _ => {}
        }
        self.appliquer(transaction, message);
        signaler(
            message,
            "Réalisation créée : double-cliquez le joint pour y entrer.",
            false,
        );
    }

    /// Crée l'élément réalisateur typé de la bulle sélectionnée :
    /// `"objetCAO"` ou `"schemaCinematique"` (cdc §4.2).
    pub fn creer_realisateur(&mut self, nature: &str, auteur: &str, message: &mut Option<Message>) {
        let Some(bulle) = self.selection.clone() else {
            return;
        };
        let mut transaction = Transaction::nouvelle(auteur, &self.projet.modele);
        // Le réalisateur vit dans la bulle ; il est masqué du plateau
        // de décomposition et présenté comme bouton en bas de la bulle.
        let Ok(objet) = transaction.creer_objet(&bulle, TypeObjet::Conteneur) else {
            signaler(message, "création impossible", true);
            return;
        };
        match nature {
            "schemaCinematique" => {
                let _ = transaction.renommer_objet(&objet, "Schéma cinématique");
                let _ = transaction.definir_champ(&objet, "nature", "schemaCinematique");
            }
            _ => {
                let _ = transaction.renommer_objet(&objet, "Objet de CAO");
            }
        }
        let _ = transaction.definir_champ(&bulle, "elementRealisateur", &objet.to_string());
        self.appliquer(transaction, message);
        signaler(
            message,
            "Élément créé : cliquez son bouton en bas de la bulle.",
            false,
        );
    }

    /// Crée une variante du conteneur courant et l'active.
    pub fn creer_variante(&mut self, auteur: &str, message: &mut Option<Message>) {
        let conteneur = self.conteneur_courant();
        let numero = self.variantes().len() + 1;
        let mut transaction = Transaction::nouvelle(auteur, &self.projet.modele);
        let Ok(variante) = transaction.creer_variante(&conteneur) else {
            signaler(message, "création de variante impossible", true);
            return;
        };
        let _ = transaction.renommer_objet(&variante, &format!("Variante {numero}"));
        let _ = transaction.activer_variante(&conteneur, &variante);
        self.appliquer(transaction, message);
        signaler(message, "Variante créée.", false);
    }

    /// Navigue entre les variantes du conteneur courant (position 0 =
    /// vue principale).
    pub fn naviguer_variante(
        &mut self,
        en_avant: bool,
        auteur: &str,
        message: &mut Option<Message>,
    ) {
        let conteneur = self.conteneur_courant();
        let variantes = self.variantes();
        let active = self.variante_active();
        let position = match &active {
            Some(variante) => variantes
                .iter()
                .position(|v| v == variante)
                .map(|index| index + 1)
                .unwrap_or(0),
            None => 0,
        };
        let cible = if en_avant {
            position + 1
        } else {
            position.saturating_sub(1)
        };
        if cible > variantes.len() {
            return;
        }
        let mut transaction = Transaction::nouvelle(auteur, &self.projet.modele);
        if cible == 0 {
            let _ = transaction.desactiver_variante(&conteneur);
        } else {
            let _ = transaction.activer_variante(&conteneur, &variantes[cible - 1]);
        }
        self.appliquer(transaction, message);
        self.tableau.recadrer();
    }

    /// Publie le tampon d'un champ A0 de la sélection.
    pub fn publier_champ(&mut self, champ: &str, auteur: &str, message: &mut Option<Message>) {
        let Some(reference) = self.selection.clone() else {
            return;
        };
        let Some(valeur) = self.tampons.get(champ) else {
            return;
        };
        let valeur = valeur.trim().to_string();
        if valeur.is_empty() || valeur == self.champ_de(&reference, champ) {
            return;
        }
        let mut transaction = Transaction::nouvelle(auteur, &self.projet.modele);
        if let Err(erreur) = transaction.definir_champ(&reference, champ, &valeur) {
            signaler(message, erreur.to_string(), true);
            return;
        }
        self.appliquer(transaction, message);
    }

    /// Publie le tampon nom de la sélection.
    pub fn renommer_selection(&mut self, auteur: &str, message: &mut Option<Message>) {
        let Some(reference) = self.selection.clone() else {
            return;
        };
        let nom = self.tampon_nom.trim().to_string();
        if nom.is_empty() || Some(nom.clone()) == self.nom_de(&reference) {
            return;
        }
        let mut transaction = Transaction::nouvelle(auteur, &self.projet.modele);
        if let Err(erreur) = transaction.renommer_objet(&reference, &nom) {
            signaler(message, erreur.to_string(), true);
            return;
        }
        self.appliquer(transaction, message);
    }

    /// Supprime l'élément (ou la flèche) sélectionné.
    pub fn supprimer_selection(&mut self, auteur: &str, message: &mut Option<Message>) {
        let Some(reference) = self.selection.clone() else {
            return;
        };
        let mut transaction = Transaction::nouvelle(auteur, &self.projet.modele);
        if let Err(erreur) = transaction.supprimer_objet(&reference) {
            signaler(message, erreur.to_string(), true);
            return;
        }
        self.appliquer(transaction, message);
        self.selection = None;
    }

    /// Crée l'objet de CAO réalisant la sélection (bouton « + », cdc
    /// §4.2) et l'enregistre dans le champ `elementRealisateur`.
    pub fn creer_objet_cao(&mut self, auteur: &str, message: &mut Option<Message>) {
        self.creer_realisateur("objetCAO", auteur, message);
    }

    /// Crée le point de liaison entre deux traits (outil « point »,
    /// cdc §4.3).
    pub fn creer_point(
        &mut self,
        trait_a: &Ref,
        trait_b: &Ref,
        x: f64,
        y: f64,
        auteur: &str,
        message: &mut Option<Message>,
    ) {
        let mut transaction = Transaction::nouvelle(auteur, &self.projet.modele);
        if let Err(erreur) = transaction.creer_point(trait_a, trait_b, (x, y, 0.0)) {
            signaler(message, erreur.to_string(), true);
            return;
        }
        self.appliquer(transaction, message);
    }

    /// Place le point de liaison entre les deux traits mémorisés par
    /// l'outil « point » (sous-schéma).
    fn placer_point(&mut self, position: (f64, f64), auteur: &str, message: &mut Option<Message>) {
        let (Some(trait_a), Some(trait_b)) =
            (self.point_trait_a.clone(), self.point_trait_b.clone())
        else {
            signaler(
                message,
                "Cliquez d'abord deux traits avec l'outil Point, puis double-cliquez pour placer le point.",
                true,
            );
            return;
        };
        self.creer_point(&trait_a, &trait_b, position.0, position.1, auteur, message);
        self.point_trait_a = None;
        self.point_trait_b = None;
        self.outil_point = false;
    }

    fn nom_de(&self, reference: &Ref) -> Option<String> {
        self.projet
            .modele
            .objet_vivant(reference)
            .and_then(|objet| objet.nom.clone())
    }

    fn champ_de(&self, reference: &Ref, champ: &str) -> String {
        self.projet
            .modele
            .champs
            .get(reference)
            .and_then(|champs| champs.get(champ))
            .cloned()
            .unwrap_or_default()
    }

    /// L'élément réalisateur d'une bulle, s'il est défini et vit.
    fn realisateur_de(&self, reference: &Ref) -> Option<Ref> {
        let champ = self.champ_de(reference, "elementRealisateur");
        let candidat = Ref::depuis_chaine(champ.trim());
        (!champ.trim().is_empty() && self.projet.modele.objet_vivant(&candidat).is_some())
            .then_some(candidat)
    }

    /// Synchronise les tampons depuis l'élément sélectionné.
    fn sync_tampons(&mut self, reference: &Ref) {
        self.tampon_nom = self.nom_de(reference).unwrap_or_default();
        self.tampons.clear();
        for (champ, _) in CHAMPS_A0 {
            let valeur = self.champ_de(reference, champ);
            self.tampons.insert(champ.to_string(), valeur);
        }
        let element_realisateur = self.champ_de(reference, "elementRealisateur");
        self.tampons
            .insert("elementRealisateur".to_string(), element_realisateur);
        // Distances (mm) vers les joints liés à la sélection.
        self.tampons_distance.clear();
        for autre in self.joints_lies(reference) {
            let valeur = self
                .distance_entre(reference, &autre)
                .map(|d| format!("{d}"))
                .unwrap_or_default();
            self.tampons_distance.insert(autre, valeur);
        }
    }

    fn appliquer(&mut self, transaction: Transaction, message: &mut Option<Message>) {
        if let Err(erreur) = self.projet.appliquer(transaction) {
            signaler(message, erreur.to_string(), true);
        }
    }
}

fn etiquette_type(type_objet: TypeObjet) -> String {
    match type_objet {
        TypeObjet::Conteneur => "objet de CAO".to_string(),
        TypeObjet::BulleA0 => "fonction".to_string(),
        TypeObjet::Fleche => "flux".to_string(),
        TypeObjet::Variante => "variante".to_string(),
        TypeObjet::Joint => "joint".to_string(),
        TypeObjet::Trait => "trait".to_string(),
        TypeObjet::Point => "point".to_string(),
        TypeObjet::Representation3D => "représentation 3D".to_string(),
    }
}

impl eframe::App for Application {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.afficher(ui);
    }
}

impl Application {
    /// Nouvelle application, à l'accueil.
    pub fn nouveau() -> Self {
        let auteur = std::env::var("USER")
            .or_else(|_| std::env::var("USERNAME"))
            .unwrap_or_else(|_| "utilisateur".to_string());
        Self {
            ecran: Ecran::Accueil,
            auteur,
            message: None,
        }
    }

    /// Trame complète de l'application.
    pub fn afficher(&mut self, ui: &mut egui::Ui) {
        let Application {
            ecran,
            auteur,
            message,
        } = self;

        match ecran {
            Ecran::Accueil => afficher_accueil(ui, ecran, auteur, message),
            Ecran::ChoixProjet { mode } => {
                let mode = *mode;
                afficher_choix_projet(ui, mode, ecran, auteur, message);
            }
            Ecran::Editeur(editeur) => afficher_editeur(ui, editeur, auteur, message),
        }

        // Retour à l'accueil demandé et projet enregistré.
        let mut revenir = false;
        if let Ecran::Editeur(editeur) = &mut self.ecran {
            if std::mem::take(&mut editeur.demande_retour) && !editeur.projet.modifie {
                revenir = true;
            }
        }
        if revenir {
            self.ecran = Ecran::Accueil;
        }

        // Message éphémère en surimpression.
        if self
            .message
            .as_ref()
            .is_some_and(|message| message.expiration < Instant::now())
        {
            self.message = None;
        }
        if let Some(message) = &self.message {
            let contexte = ui.ctx().clone();
            egui::Area::new(egui::Id::unique("message"))
                .anchor(egui::Align2::LEFT_TOP, Vec2::new(12.0, 12.0))
                .order(egui::Order::Foreground)
                .show(&contexte, |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.set_max_width(560.0);
                        ui.colored_label(
                            if message.erreur {
                                egui::Color32::from_rgb(255, 120, 110)
                            } else {
                                egui::Color32::from_rgb(150, 220, 160)
                            },
                            &message.texte,
                        );
                    });
                });
        }
    }
}

impl Default for Application {
    fn default() -> Self {
        Self::nouveau()
    }
}

fn afficher_accueil(
    ui: &mut egui::Ui,
    ecran: &mut Ecran,
    auteur: &mut String,
    _message: &mut Option<Message>,
) {
    egui::CentralPanel::default().show(ui, |ui| {
        ui.add_space(28.0);
        ui.heading("CAO fonctionnelle");
        ui.label(
            "Choisissez un mode de conception. Tous partagent le même historique collaboratif.",
        );
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.label("Auteur :");
            ui.text_edit_singleline(auteur);
        });
        ui.add_space(14.0);
        for mode in MODES {
            ui.add_enabled_ui(mode.actif, |ui| {
                egui::Frame::group(ui.style())
                    .inner_margin(egui::Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            if ui.button(format!("Ouvrir « {} »", mode.titre)).clicked() {
                                *ecran = Ecran::ChoixProjet { mode };
                            }
                            if !mode.actif {
                                ui.label("(à venir)");
                            }
                        });
                        ui.label(mode.description);
                    });
            });
            ui.add_space(8.0);
        }
    });
}

fn afficher_choix_projet(
    ui: &mut egui::Ui,
    mode: &'static Mode,
    ecran: &mut Ecran,
    auteur: &str,
    message: &mut Option<Message>,
) {
    egui::CentralPanel::default().show(ui, |ui| {
        ui.add_space(28.0);
        ui.heading(format!("Mode : {}", mode.titre));
        ui.label(mode.description);
        ui.add_space(12.0);
        if ui.button("← Retour à l'accueil").clicked() {
            *ecran = Ecran::Accueil;
            return;
        }
        ui.separator();
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            if ui.button("Nouveau projet…").clicked() {
                match creer_projet(auteur) {
                    Ok(Some(projet)) => {
                        signaler(message, "Projet créé et enregistré.", false);
                        *ecran = Ecran::Editeur(Box::new(Editeur::nouveau(projet, mode)));
                    }
                    Ok(None) => {}
                    Err(erreur) => signaler(message, erreur.to_string(), true),
                }
            }
            if ui.button("Ouvrir un projet…").clicked() {
                match ouvrir_projet() {
                    Ok(Some(projet)) => {
                        signaler(message, "Projet ouvert.", false);
                        *ecran = Ecran::Editeur(Box::new(Editeur::nouveau(projet, mode)));
                    }
                    Ok(None) => {}
                    Err(erreur) => signaler(message, erreur.to_string(), true),
                }
            }
        });
        ui.add_space(8.0);
        ui.small(
            "Un projet est un dossier contenant un fichier texte « projet.fmlog » : \
             l'historique intégral du projet.",
        );
    });
}

/// Dialogue de création ; `Ok(None)` = dialogue annulé.
fn creer_projet(auteur: &str) -> Result<Option<Projet>, ErreurProjet> {
    let Some(dossier) = rfd::FileDialog::new()
        .set_title("Dossier du nouveau projet")
        .pick_folder()
    else {
        return Ok(None);
    };
    Projet::nouveau(&dossier, auteur).map(Some)
}

/// Dialogue d'ouverture ; `Ok(None)` = dialogue annulé.
fn ouvrir_projet() -> Result<Option<Projet>, ErreurProjet> {
    let Some(chemin) = rfd::FileDialog::new()
        .set_title("Ouvrir un projet")
        .add_filter("Journal fmlog", &["fmlog"])
        .set_file_name(FICHIER_JOURNAL)
        .pick_file()
    else {
        return Ok(None);
    };
    Projet::ouvrir(&chemin).map(Some)
}

fn afficher_editeur(
    ui: &mut egui::Ui,
    editeur: &mut Editeur,
    auteur: &str,
    message: &mut Option<Message>,
) {
    // Raccourcis clavier globaux de l'éditeur.
    if ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::S)) {
        enregistrer(editeur, message);
    }
    if ui.input(|i| i.key_pressed(egui::Key::Delete)) && editeur.selection.is_some() {
        editeur.supprimer_selection(auteur, message);
    }
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        editeur.outil_connexion = false;
        editeur.connexion_source = None;
        editeur.outil_trace = false;
        editeur.outil_point = false;
        editeur.point_trait_a = None;
        editeur.point_trait_b = None;
    }

    egui::Panel::top("barre").show(ui, |ui| {
        ui.horizontal(|ui| {
            if ui.button("Accueil").clicked() {
                if editeur.projet.modifie {
                    signaler(
                        message,
                        "Modifications non enregistrées : Ctrl+S avant de revenir à l'accueil.",
                        true,
                    );
                }
                editeur.demande_retour = true;
            }
            ui.separator();
            ui.strong(format!("{} — {}", editeur.mode.titre, editeur.projet.nom()));
            if editeur.projet.modifie {
                ui.colored_label(egui::Color32::from_rgb(255, 200, 90), "modifié");
            }
            ui.separator();
            if ui.button("Enregistrer (Ctrl+S)").clicked() {
                enregistrer(editeur, message);
            }
            if ui.button("Compacter le journal").clicked() {
                match editeur.projet.compacter(auteur) {
                    Ok(resultat) => signaler(
                        message,
                        format!(
                            "Journal compacté : {} entrées → {}.",
                            resultat.entrees_avant, resultat.entrees_apres
                        ),
                        false,
                    ),
                    Err(erreur) => signaler(message, erreur.to_string(), true),
                }
            }
            ui.separator();
            ui.label(format!("Auteur : {auteur}"));
            ui.separator();
            ui.checkbox(&mut editeur.journal_visible, "Journal");
        });
    });

    egui::Panel::right("panneaux")
        .default_size(320.0)
        .show(ui, |ui| {
            afficher_inspecteur(ui, editeur, auteur, message);
            ui.separator();
            if editeur.journal_visible {
                afficher_journal(ui, editeur);
            }
        });

    egui::CentralPanel::default().show(ui, |ui| {
        afficher_barre_niveaux(ui, editeur, auteur, message);
        afficher_barre_outils(ui, editeur, auteur, message);
        let elements = editeur.elements();
        let fleches = editeur.fleches();
        let selection = editeur.selection.clone();
        let outil_trace = editeur.outil_trace && editeur.nature() == Nature::SousSchema;
        let evenements =
            editeur
                .tableau
                .afficher(ui, &elements, &fleches, selection.as_ref(), outil_trace);
        for evenement in evenements {
            editeur.traiter_evenement(evenement, auteur, message);
        }
    });
}

fn afficher_barre_niveaux(
    ui: &mut egui::Ui,
    editeur: &mut Editeur,
    auteur: &str,
    message: &mut Option<Message>,
) {
    ui.horizontal(|ui| {
        if ui
            .add_enabled(!editeur.pile.is_empty(), egui::Button::new("← Remonter"))
            .clicked()
        {
            editeur.remonter();
        }
        // Fil d'Ariane.
        let fil = editeur.fil_ariane();
        ui.label(
            fil.iter()
                .map(|(_, nom)| nom.clone())
                .collect::<Vec<_>>()
                .join(" / "),
        );

        ui.separator();
        // Variantes du conteneur courant (cdc §4.4).
        let variantes = editeur.variantes();
        let active = editeur.variante_active();
        let position = match &active {
            Some(variante) => variantes
                .iter()
                .position(|v| v == variante)
                .map(|index| index + 1)
                .unwrap_or(0),
            None => 0,
        };
        if ui
            .add_enabled(position > 0, egui::Button::new("‹"))
            .clicked()
        {
            editeur.naviguer_variante(false, auteur, message);
        }
        // Titre de la vue courante (+ compteur).
        let cle = format!("{}|{:?}", editeur.conteneur_courant(), active);
        if editeur.cle_titre != cle {
            editeur.cle_titre = cle;
            editeur.tampon_titre = match &active {
                Some(variante) => editeur.nom_de(variante).unwrap_or_default(),
                None => "Principal".to_string(),
            };
        }
        let reponse = egui::TextEdit::singleline(&mut editeur.tampon_titre)
            .desired_width(140.0)
            .show(ui)
            .response;
        if reponse.lost_focus() {
            if let Some(variante) = active.clone() {
                let titre = editeur.tampon_titre.trim().to_string();
                if !titre.is_empty() && editeur.nom_de(&variante).as_deref() != Some(&titre) {
                    let mut transaction = Transaction::nouvelle(auteur, &editeur.projet.modele);
                    if let Err(erreur) = transaction.renommer_objet(&variante, &titre) {
                        signaler(message, erreur.to_string(), true);
                    } else if let Err(erreur) = editeur.projet.appliquer(transaction) {
                        signaler(message, erreur.to_string(), true);
                    }
                }
            }
        }
        ui.label(format!("{}/{}", position + 1, variantes.len() + 1));
        if ui
            .add_enabled(position < variantes.len(), egui::Button::new("›"))
            .clicked()
        {
            editeur.naviguer_variante(true, auteur, message);
        }
        if ui.button("+ Variante").clicked() {
            editeur.creer_variante(auteur, message);
        }
    });
}

fn afficher_barre_outils(
    ui: &mut egui::Ui,
    editeur: &mut Editeur,
    auteur: &str,
    message: &mut Option<Message>,
) {
    ui.horizontal(|ui| {
        match editeur.nature() {
            Nature::A0 => {
                if ui.button("+ Ajouter une bulle").clicked() {
                    let index = editeur.projet.enfants_vivants(&editeur.plateau()).len();
                    let position = decale_new(index);
                    editeur.traiter_evenement(
                        EvenementTableau::Creation { position },
                        auteur,
                        message,
                    );
                }
                let libelle_connexion = if editeur.connexion_source.is_some() {
                    "Connecter : cliquez la cible (Échap pour annuler)"
                } else {
                    "Connecter des bulles"
                };
                if ui
                    .selectable_label(editeur.outil_connexion, libelle_connexion)
                    .clicked()
                {
                    editeur.outil_connexion = !editeur.outil_connexion;
                    editeur.connexion_source = None;
                }
                if editeur.outil_connexion {
                    ui.label("type de flux :");
                    egui::TextEdit::singleline(&mut editeur.type_flux)
                        .desired_width(90.0)
                        .show(ui);
                }
            }
            Nature::SchemaCinematique => {
                ui.label("Joint à créer :");
                egui::ComboBox::from_id_salt("type_joint")
                    .selected_text(&editeur.type_joint)
                    .show_ui(ui, |ui| {
                        for type_joint in CATALOGUE_JOINTS {
                            ui.selectable_value(
                                &mut editeur.type_joint,
                                type_joint.to_string(),
                                type_joint,
                            );
                        }
                    });
                if ui.button("+ Ajouter le joint").clicked() {
                    let index = editeur.projet.enfants_vivants(&editeur.plateau()).len();
                    let position = decale_new(index);
                    editeur.creer_joint(position.0, position.1, auteur, message);
                }
                let libelle = if editeur.connexion_source.is_some() {
                    "Relier : cliquez le second joint (Échap pour annuler)"
                } else {
                    "Relier des joints"
                };
                if ui.selectable_label(editeur.outil_connexion, libelle).clicked() {
                    editeur.outil_connexion = !editeur.outil_connexion;
                    editeur.connexion_source = None;
                }
            }
            Nature::SousSchema => {
                ui.label("Joint à créer :");
                egui::ComboBox::from_id_salt("type_joint_sous_schema")
                    .selected_text(&editeur.type_joint)
                    .show_ui(ui, |ui| {
                        for type_joint in CATALOGUE_JOINTS {
                            ui.selectable_value(
                                &mut editeur.type_joint,
                                type_joint.to_string(),
                                type_joint,
                            );
                        }
                    });
                if ui.button("+ Ajouter le joint").clicked() {
                    let index = editeur.projet.enfants_vivants(&editeur.plateau()).len();
                    let position = decale_new(index);
                    editeur.creer_joint(position.0, position.1, auteur, message);
                }
                let libelle = if editeur.connexion_source.is_some() {
                    "Relier : cliquez le second joint (Échap pour annuler)"
                } else {
                    "Relier des joints"
                };
                if ui.selectable_label(editeur.outil_connexion, libelle).clicked() {
                    editeur.outil_connexion = !editeur.outil_connexion;
                    editeur.connexion_source = None;
                }
                ui.separator();
                if ui
                    .selectable_label(editeur.outil_trace, "Tracer un trait")
                    .clicked()
                {
                    editeur.outil_trace = !editeur.outil_trace;
                }
                let libelle_point = match (
                    editeur.point_trait_a.is_some(),
                    editeur.point_trait_b.is_some(),
                ) {
                    (false, _) => "Point : cliquez deux traits…",
                    (true, false) => "Point : cliquez le second trait…",
                    (true, true) => "Point : double-cliquez pour placer…",
                };
                if ui.selectable_label(editeur.outil_point, libelle_point).clicked() {
                    editeur.outil_point = !editeur.outil_point;
                    editeur.point_trait_a = None;
                    editeur.point_trait_b = None;
                }
            }
            Nature::Representation3d => {
                ui.small("Visualiseur 3D à venir (phase 6).");
            }
        }
        ui.separator();
        ui.label(format!("Zoom : {:.0} %", editeur.tableau.zoom() * 100.0));
        if ui.button("Recadrer").clicked() {
            editeur.tableau.recadrer();
        }
        ui.separator();
        ui.small(match editeur.nature() {
            Nature::A0 => "Clic : sélectionner — double-clic : entrer (fond : créer) — glisser : déplacer",
            Nature::SchemaCinematique => "Double-clic : créer le joint choisi — clic : sélectionner — Relier : lier deux joints",
            Nature::SousSchema => "Joints comme au niveau supérieur — Tracer : glissez sur le fond — Point : deux traits puis double-clic",
            Nature::Representation3d => "(réservé)",
        });
    });
}

fn enregistrer(editeur: &mut Editeur, message: &mut Option<Message>) {
    match editeur.projet.enregistrer() {
        Ok(()) => signaler(message, "Projet enregistré.", false),
        Err(erreur) => signaler(message, erreur.to_string(), true),
    }
}

fn afficher_inspecteur(
    ui: &mut egui::Ui,
    editeur: &mut Editeur,
    auteur: &str,
    message: &mut Option<Message>,
) {
    let Some(reference) = editeur.selection.clone() else {
        ui.label("Aucun élément sélectionné.");
        ui.small("Cliquez un élément du tableau pour l'éditer.");
        return;
    };
    ui.heading("Élément sélectionné");
    ui.monospace(format!("{reference}"));

    let est_fleche = editeur.projet.modele.fleches.contains_key(&reference);
    if est_fleche {
        afficher_inspecteur_fleche(ui, editeur, &reference, auteur, message);
        return;
    }

    // Nom.
    ui.label("Nom :");
    let reponse = egui::TextEdit::singleline(&mut editeur.tampon_nom)
        .hint_text("Nom de l'élément")
        .show(ui)
        .response;
    if reponse.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
        editeur.renommer_selection(auteur, message);
        ui.memory_mut(|memoire| memoire.request_focus(reponse.id));
    }
    if let Some(objet) = editeur.projet.modele.objet_vivant(&reference) {
        ui.label(etiquette_type(objet.type_objet));
    }
    if let Some(position) = editeur.projet.modele.positions.get(&reference) {
        ui.label(format!("Position : ({:.1}, {:.1})", position.0, position.1));
    }

    // Champs A0 (bulles uniquement).
    if editeur
        .projet
        .modele
        .objet_vivant(&reference)
        .is_some_and(|objet| objet.type_objet == TypeObjet::BulleA0)
    {
        ui.add_space(8.0);
        ui.separator();
        for (champ, libelle) in CHAMPS_A0 {
            ui.label(libelle);
            let tampon = editeur.tampons.entry(champ.to_string()).or_default();
            let reponse = egui::TextEdit::singleline(tampon)
                .hint_text(libelle)
                .show(ui)
                .response;
            if reponse.lost_focus() {
                editeur.publier_champ(champ, auteur, message);
            }
        }
        ui.separator();
        ui.label("Élément réalisateur :");
        let realisateur = editeur
            .tampons
            .get("elementRealisateur")
            .cloned()
            .unwrap_or_default();
        if realisateur.trim().is_empty() {
            ui.horizontal(|ui| {
                if ui.button("+ Objet de CAO").clicked() {
                    editeur.creer_realisateur("objetCAO", auteur, message);
                    editeur.sync_tampons(&reference);
                }
                if ui.button("+ Schéma cinématique").clicked() {
                    editeur.creer_realisateur("schemaCinematique", auteur, message);
                    editeur.sync_tampons(&reference);
                }
            });
            ui.small("(D'autres types viendront s'ajouter au bouton +.)");
        } else {
            ui.monospace(&realisateur);
            ui.horizontal(|ui| {
                if ui.button("Entrer dans l'élément").clicked() {
                    editeur.entrer(&Ref::depuis_chaine(realisateur.trim()), message);
                }
                if ui.button("+ Remplacer").clicked() {
                    editeur.creer_objet_cao(auteur, message);
                    editeur.sync_tampons(&reference);
                }
            });
        }
    }

    // Joint (schéma cinématique).
    if editeur
        .projet
        .modele
        .objet_vivant(&reference)
        .is_some_and(|objet| objet.type_objet == TypeObjet::Joint)
    {
        afficher_inspecteur_joint(ui, editeur, &reference, auteur, message);
    }

    // Trait ou point (sous-schéma).
    if editeur
        .projet
        .modele
        .objet_vivant(&reference)
        .is_some_and(|objet| matches!(objet.type_objet, TypeObjet::Trait | TypeObjet::Point))
    {
        afficher_inspecteur_geometrie(ui, editeur, &reference);
    }

    ui.add_space(8.0);
    if ui.button("Supprimer l'élément").clicked() {
        editeur.supprimer_selection(auteur, message);
    }
}

/// Inspecteur d'un joint : liaisons, distances, réalisation.
fn afficher_inspecteur_joint(
    ui: &mut egui::Ui,
    editeur: &mut Editeur,
    reference: &Ref,
    auteur: &str,
    message: &mut Option<Message>,
) {
    ui.add_space(8.0);
    ui.separator();
    ui.heading("Joint");
    let type_joint = editeur
        .projet
        .modele
        .types_joint
        .get(reference)
        .cloned()
        .unwrap_or_else(|| "inconnu".to_string());
    ui.label(format!("Type : {type_joint}"));

    // Liaisons et distances (mm).
    let lies = editeur.joints_lies(reference);
    if lies.is_empty() {
        ui.small("(aucune liaison — barre d'outils « Relier des joints »)");
    } else {
        ui.label("Distances :");
        for autre in lies {
            ui.horizontal(|ui| {
                let nom = editeur
                    .projet
                    .modele
                    .objet_vivant(&autre)
                    .and_then(|objet| objet.nom.clone())
                    .unwrap_or_else(|| format!("{autre}"));
                ui.label(nom);
                let tampon = editeur.tampons_distance.entry(autre.clone()).or_default();
                let reponse = egui::TextEdit::singleline(tampon)
                    .hint_text("mm")
                    .desired_width(70.0)
                    .show(ui)
                    .response;
                if reponse.lost_focus() {
                    let saisie = tampon.trim().to_string();
                    match saisie.parse::<f64>() {
                        Ok(distance) => {
                            editeur.fixer_distance(reference, &autre, distance, auteur, message)
                        }
                        Err(_) if saisie.is_empty() => {}
                        Err(_) => {
                            signaler(message, "Distance invalide (nombre en mm).", true);
                        }
                    }
                }
                ui.label("mm");
            });
        }
    }

    // Réalisation (cdc §4.3).
    ui.add_space(4.0);
    ui.separator();
    ui.label("Réalisation du joint :");
    match editeur.projet.modele.realisations.get(reference) {
        Some(realisation) => {
            let nom = editeur
                .projet
                .modele
                .objet_vivant(&realisation.contenu)
                .and_then(|objet| objet.nom.clone())
                .unwrap_or_else(|| "(sans nom)".to_string());
            ui.label(format!("{nom} ({})", realisation.type_realisation));
            if ui.button("Entrer").clicked() {
                editeur.entrer(reference, message);
            }
        }
        None => {
            if ui.button("Créer un sous-schéma cinématique").clicked() {
                editeur.creer_realisation("sousSchema", auteur, message);
            }
            if ui.button("Créer une représentation 3D").clicked() {
                editeur.creer_realisation("representation3d", auteur, message);
            }
        }
    }
}

/// Inspecteur d'un trait ou d'un point (sous-schéma) : lecture seule.
fn afficher_inspecteur_geometrie(ui: &mut egui::Ui, editeur: &Editeur, reference: &Ref) {
    ui.add_space(8.0);
    ui.separator();
    if let Some((debut, fin)) = editeur.projet.modele.traits.get(reference) {
        ui.label(format!(
            "Trait : ({:.0}, {:.0}) → ({:.0}, {:.0})",
            debut.0, debut.1, fin.0, fin.1
        ));
        ui.small("(pièce à interfacer — figé à ce stade)");
    }
    if let Some(point) = editeur.projet.modele.points.get(reference) {
        ui.label(format!(
            "Point de liaison : ({:.0}, {:.0}, {:.0})",
            point.coordonnees.0, point.coordonnees.1, point.coordonnees.2
        ));
        ui.small("(figé à ce stade)");
    }
}

fn afficher_inspecteur_fleche(
    ui: &mut egui::Ui,
    editeur: &mut Editeur,
    reference: &Ref,
    auteur: &str,
    message: &mut Option<Message>,
) {
    let Some(fleche) = editeur.projet.modele.fleches.get(reference).cloned() else {
        return;
    };
    ui.heading("Flux");
    ui.label(format!("Type : {}", fleche.type_flux));
    ui.label(format!("De {} vers {}", fleche.source, fleche.cible));
    ui.add_space(8.0);
    ui.label("Relier à un flux de même type :");
    let memes_types: Vec<Ref> = editeur
        .fleches()
        .into_iter()
        .filter(|autre| autre.reference != *reference && autre.type_flux == fleche.type_flux)
        .map(|autre| autre.reference)
        .collect();
    if memes_types.is_empty() {
        ui.small("(aucune autre flèche de ce type sur ce tableau)");
    }
    for autre in memes_types {
        if ui.small_button(format!("relier à {autre}")).clicked() {
            editeur.relier_fleches(reference, &autre, auteur, message);
        }
    }
    ui.add_space(8.0);
    if ui.button("Supprimer la flèche").clicked() {
        editeur.supprimer_selection(auteur, message);
    }
}

fn afficher_journal(ui: &mut egui::Ui, editeur: &Editeur) {
    ui.heading(format!(
        "Journal ({})",
        editeur.projet.journal.entrees.len()
    ));
    egui::ScrollArea::vertical().show(ui, |ui| {
        for entree in &editeur.projet.journal.entrees {
            let transaction = entree
                .transaction
                .as_deref()
                .map(|tx| format!(" [{tx}]"))
                .unwrap_or_default();
            ui.small(format!(
                "{} {}{transaction} : {}",
                date_courte(&entree.estampille),
                entree.auteur,
                entree.action
            ));
        }
    });
}

fn date_courte(estampille: &str) -> String {
    // RFC 3339 : garder la date et l'heure à la minute.
    let Some(separateur) = estampille.find('T') else {
        return estampille.to_string();
    };
    let minutes = &estampille[separateur + 1..];
    let Some(deuxieme_points) = minutes.find(':') else {
        return estampille.to_string();
    };
    format!(
        "{} {}:{}",
        &estampille[..separateur],
        &minutes[..deuxieme_points],
        &minutes[deuxieme_points + 1..deuxieme_points + 3]
    )
}

fn decale_new(index: usize) -> (f64, f64) {
    const ESPACEMENT_X: f64 = 300.0;
    const ESPACEMENT_Y: f64 = 200.0;
    const PAR_RANGEE: usize = 4;
    (
        (index % PAR_RANGEE) as f64 * ESPACEMENT_X - 450.0,
        (index / PAR_RANGEE) as f64 * ESPACEMENT_Y - 100.0,
    )
}
