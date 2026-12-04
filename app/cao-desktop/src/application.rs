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

/// La nature du plateau courant : elle détermine l'éditeur affiché
/// (bulles A0, composants électroniques...).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nature {
    /// Diagramme A0 (défaut : racine, bulles, objets de CAO).
    A0,
    /// Schéma électronique : des composants à broches.
    SchemaElectronique,
    /// Catalogue des types de composants (masqué des plateaux).
    TypeComposant,
}

/// Préfixe des champs broche d'un type de composant
/// (`broche.E1` = `entree`, `broche.S1` = `sortie`).
const PREFIXE_BROCHE: &str = "broche.";

/// Éditeur d'un projet dans un mode donné.
pub struct Editeur {
    projet: Projet,
    mode: &'static Mode,
    selection: Option<Ref>,
    tableau: TableauBlanc,
    /// Conteneurs dans lesquels on est entré, du parent vers l'enfant.
    pile: Vec<Ref>,
    /// Outil « connecter » actif (création de flèches).
    outil_connexion: bool,
    /// Source en attente de cible pour l'outil « connecter ».
    connexion_source: Option<Ref>,
    /// Type de flux de la prochaine flèche.
    type_flux: String,
    /// Type de composant choisi dans la barre de sélection (cdc §4.6).
    type_choisi: Option<Ref>,
    /// Tampons du formulaire « nouveau type de composant ».
    tampon_type_nom: String,
    tampon_type_entrees: String,
    tampon_type_sorties: String,
    tampon_type_fiche: String,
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
            type_choisi: None,
            tampon_type_nom: String::new(),
            tampon_type_entrees: "2".to_string(),
            tampon_type_sorties: "1".to_string(),
            tampon_type_fiche: String::new(),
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
    pub fn enregistrer(&mut self) -> Result<(), ErreurProjet> {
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
            "schemaElectronique" => Nature::SchemaElectronique,
            "typeComposant" => Nature::TypeComposant,
            _ => Nature::A0,
        }
    }

    /// Les éléments du plateau courant, selon sa nature.
    pub fn elements(&self) -> Vec<ElementAffiche> {
        match self.nature() {
            Nature::A0 => self.elements_a0(),
            Nature::SchemaElectronique => self.elements_electronique(),
            Nature::TypeComposant => Vec::new(),
        }
    }

    /// Les éléments d'un plateau A0 (bulles et objets).
    fn elements_a0(&self) -> Vec<ElementAffiche> {
        let plateau = self.plateau();
        self.projet
            .enfants_vivants(&plateau)
            .into_iter()
            .filter(|reference| {
                // L'élément réalisateur du plateau vit dans sa bulle
                // mais n'en est pas la décomposition : il est masqué
                // (la bulle le présente comme un bouton).
                // Les types du catalogue de composants sont masqués
                // de la même façon.
                self.realisateur_de(&plateau).as_ref() != Some(reference)
                    && self.champ_de(reference, "nature") != "typeComposant"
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

    /// Les composants d'un plateau « schéma électronique ».
    fn elements_electronique(&self) -> Vec<ElementAffiche> {
        let plateau = self.plateau();
        self.projet
            .enfants_vivants(&plateau)
            .into_iter()
            .filter_map(|reference| {
                // Un composant est un conteneur typé par un type du
                // catalogue (champ `typeComposant`).
                let type_composant =
                    Ref::depuis_chaine(self.champ_de(&reference, "typeComposant").trim());
                let nom_type = self.nom_de(&type_composant)?;
                let (entrees, sorties) = self.broches_de(&type_composant);
                Some(ElementAffiche {
                    position: self
                        .projet
                        .modele
                        .positions
                        .get(&reference)
                        .copied()
                        .unwrap_or((0.0, 0.0)),
                    corps: CorpsElement::Composant {
                        nom_type,
                        rotation: self.rotation_de(&reference),
                        entrees,
                        sorties,
                    },
                    reference,
                })
            })
            .collect()
    }

    /// Les flèches du plateau courant.
    pub fn fleches(&self) -> Vec<FlecheAffichee> {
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
                // Outil « connecter » : premier clic = source, second = cible.
                if self.outil_connexion {
                    match self.connexion_source.take() {
                        Some(source) => {
                            if source != reference {
                                self.creer_fleche(&source, &reference, auteur, message);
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
                let mut transaction = Transaction::nouvelle(auteur, &self.projet.modele);
                if let Err(erreur) = transaction.deplacer_objet(&reference, position.0, position.1)
                {
                    signaler(message, erreur.to_string(), true);
                    return;
                }
                self.appliquer(transaction, message);
            }
            EvenementTableau::Creation { position } => match self.nature() {
                Nature::SchemaElectronique => {
                    // Pose du composant choisi dans la barre de
                    // sélection (cdc §4.6).
                    match self.type_choisi.clone() {
                        Some(type_composant) => {
                            self.poser_composant(
                                &type_composant,
                                position.0,
                                position.1,
                                auteur,
                                message,
                            );
                        }
                        None => signaler(
                            message,
                            "Choisissez d'abord un composant dans la barre de sélection.",
                            true,
                        ),
                    }
                }
                _ => {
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
            },
            EvenementTableau::Ouverture(reference) => self.entrer(&reference, message),
        }
    }

    /// Entre dans un élément (double-clic, ou bouton réalisateur) :
    /// bulle ou objet conteneur.
    fn entrer(&mut self, reference: &Ref, message: &mut Option<Message>) {
        let entreable = self
            .projet
            .modele
            .objet_vivant(reference)
            .is_some_and(|objet| {
                matches!(objet.type_objet, TypeObjet::BulleA0 | TypeObjet::Conteneur)
            });
        if !entreable {
            signaler(message, "On n'entre que dans une bulle ou un objet.", true);
            return;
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

    /// Le type de composant choisi pour le prochain placement
    /// (barre de sélection, cdc §4.6).
    pub fn definir_type_choisi(&mut self, type_composant: Option<Ref>) {
        self.type_choisi = type_composant;
    }

    /// Le type de composant choisi.
    pub fn type_choisi(&self) -> Option<&Ref> {
        self.type_choisi.as_ref()
    }

    /// Le catalogue : les types de composants du projet (enfants de
    /// la racine, champ `nature` = `typeComposant`).
    pub fn types_composant(&self) -> Vec<Ref> {
        self.projet
            .enfants_vivants(&self.projet.racine)
            .into_iter()
            .filter(|reference| self.champ_de(reference, "nature") == "typeComposant")
            .collect()
    }

    /// Le nom d'un type de composant.
    pub fn nom_du_type(&self, type_composant: &Ref) -> Option<String> {
        self.nom_de(type_composant)
    }

    /// Les broches (entrées, sorties) d'un type de composant, triées
    /// par nom (E1, E2… puis S1, S2…).
    pub fn broches_de(&self, type_composant: &Ref) -> (Vec<String>, Vec<String>) {
        let mut entrees = Vec::new();
        let mut sorties = Vec::new();
        let Some(champs) = self.projet.modele.champs.get(type_composant) else {
            return (entrees, sorties);
        };
        for (champ, valeur) in champs {
            let Some(nom) = champ.strip_prefix(PREFIXE_BROCHE) else {
                continue;
            };
            match valeur.as_str() {
                "entree" => entrees.push(nom.to_string()),
                "sortie" => sorties.push(nom.to_string()),
                _ => {}
            }
        }
        (entrees, sorties)
    }

    /// La fiche technique (PDF) liée à un type de composant, le cas
    /// échéant.
    pub fn fiche_de_type(&self, type_composant: &Ref) -> Option<String> {
        let fiche = self.champ_de(type_composant, "fiche");
        (!fiche.trim().is_empty()).then_some(fiche)
    }

    /// Lie une fiche technique (PDF) à un type de composant.
    pub fn lier_fiche(
        &mut self,
        type_composant: &Ref,
        chemin: &str,
        auteur: &str,
        message: &mut Option<Message>,
    ) {
        let mut transaction = Transaction::nouvelle(auteur, &self.projet.modele);
        if let Err(erreur) = transaction.definir_champ(type_composant, "fiche", chemin) {
            signaler(message, erreur.to_string(), true);
            return;
        }
        self.appliquer(transaction, message);
    }

    /// Crée un type de composant dans le catalogue : nom, nombre
    /// d'entrées et de sorties, fiche technique facultative (cdc
    /// §4.6). Le type créé est sélectionné pour le placement.
    pub fn creer_type_composant(
        &mut self,
        nom: &str,
        nb_entrees: usize,
        nb_sorties: usize,
        fiche: Option<&str>,
        auteur: &str,
        message: &mut Option<Message>,
    ) {
        let nom = nom.trim().to_string();
        if nom.is_empty() {
            signaler(message, "Le nom du composant est vide.", true);
            return;
        }
        if self
            .types_composant()
            .iter()
            .any(|existant| self.nom_de(existant).as_deref() == Some(&nom))
        {
            signaler(
                message,
                format!("Le composant « {nom} » existe déjà."),
                true,
            );
            return;
        }
        let mut transaction = Transaction::nouvelle(auteur, &self.projet.modele);
        let Ok(type_composant) = transaction.creer_objet(&self.projet.racine, TypeObjet::Conteneur)
        else {
            signaler(message, "création de type impossible", true);
            return;
        };
        let _ = transaction.renommer_objet(&type_composant, &nom);
        let _ = transaction.definir_champ(&type_composant, "nature", "typeComposant");
        for index in 1..=nb_entrees {
            let _ = transaction.definir_champ(
                &type_composant,
                &format!("{PREFIXE_BROCHE}E{index}"),
                "entree",
            );
        }
        for index in 1..=nb_sorties {
            let _ = transaction.definir_champ(
                &type_composant,
                &format!("{PREFIXE_BROCHE}S{index}"),
                "sortie",
            );
        }
        if let Some(fiche) = fiche {
            let _ = transaction.definir_champ(&type_composant, "fiche", fiche);
        }
        self.appliquer(transaction, message);
        self.type_choisi = Some(type_composant.clone());
        self.selection = Some(type_composant);
        signaler(message, format!("Composant « {nom} » créé."), false);
    }

    /// Le type d'une instance de composant (champ `typeComposant`).
    pub fn type_du_composant(&self, composant: &Ref) -> Option<Ref> {
        let champ = self.champ_de(composant, "typeComposant");
        (!champ.trim().is_empty()).then(|| Ref::depuis_chaine(champ.trim()))
    }

    /// La rotation d'un composant, en degrés (0, 90, 180, 270).
    fn rotation_de(&self, composant: &Ref) -> u32 {
        self.champ_de(composant, "rotation")
            .trim()
            .parse::<u32>()
            .ok()
            .filter(|rotation| rotation % 90 == 0)
            .unwrap_or(0)
    }

    /// Pose une instance du type de composant à la position donnée.
    pub fn poser_composant(
        &mut self,
        type_composant: &Ref,
        x: f64,
        y: f64,
        auteur: &str,
        message: &mut Option<Message>,
    ) {
        let mut transaction = Transaction::nouvelle(auteur, &self.projet.modele);
        let Ok(composant) = transaction.creer_objet(&self.plateau(), TypeObjet::Conteneur) else {
            signaler(message, "pose de composant impossible", true);
            return;
        };
        let _ = transaction.definir_champ(&composant, "typeComposant", &type_composant.to_string());
        let _ = transaction.definir_champ(&composant, "rotation", "0");
        let _ = transaction.deplacer_objet(&composant, x, y);
        self.appliquer(transaction, message);
        self.selection = Some(composant);
    }

    /// Tourne le composant sélectionné d'un quart de tour (sens
    /// horaire) ; le texte reste horizontal, seules les broches
    /// tournent (cdc §4.6).
    pub fn tourner_selection(&mut self, auteur: &str, message: &mut Option<Message>) {
        let Some(reference) = self.selection.clone() else {
            return;
        };
        if self.champ_de(&reference, "typeComposant").trim().is_empty() {
            signaler(message, "Sélectionnez un composant à tourner.", true);
            return;
        }
        let rotation = format!("{}", (self.rotation_de(&reference) + 90) % 360);
        let mut transaction = Transaction::nouvelle(auteur, &self.projet.modele);
        if let Err(erreur) = transaction.definir_champ(&reference, "rotation", &rotation) {
            signaler(message, erreur.to_string(), true);
            return;
        }
        self.appliquer(transaction, message);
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

    /// Crée l'élément réalisateur typé de la bulle sélectionnée :
    /// `"objetCAO"` ou `"schemaElectronique"` (cdc §4.2 et §4.6).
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
            "schemaElectronique" => {
                let _ = transaction.renommer_objet(&objet, "Schéma électronique");
                let _ = transaction.definir_champ(&objet, "nature", "schemaElectronique");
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
    }
    // R : tourner le composant sélectionné (cdc §4.6).
    if ui.input(|i| i.key_pressed(egui::Key::R))
        && editeur.selection.as_ref().is_some_and(|reference| {
            !editeur
                .champ_de(reference, "typeComposant")
                .trim()
                .is_empty()
        })
    {
        editeur.tourner_selection(auteur, message);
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
            if editeur.mode.identifiant == "electronique" {
                afficher_catalogue(ui, editeur, auteur, message);
            }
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
        let evenements = editeur
            .tableau
            .afficher(ui, &elements, &fleches, selection.as_ref());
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
            Nature::SchemaElectronique => {
                // Barre de sélection de composant (cdc §4.6).
                ui.label("Composant :");
                let types = editeur.types_composant();
                let libelle_choisi = editeur
                    .type_choisi
                    .as_ref()
                    .and_then(|type_composant| editeur.nom_du_type(type_composant))
                    .unwrap_or_else(|| "— choisir —".to_string());
                egui::ComboBox::from_id_salt("type_composant")
                    .selected_text(libelle_choisi)
                    .show_ui(ui, |ui| {
                        for type_composant in &types {
                            let nom = editeur
                                .nom_du_type(type_composant)
                                .unwrap_or_else(|| "(sans nom)".to_string());
                            if ui
                                .selectable_label(
                                    editeur.type_choisi.as_ref() == Some(type_composant),
                                    &nom,
                                )
                                .clicked()
                            {
                                editeur.definir_type_choisi(Some(type_composant.clone()));
                            }
                        }
                        if types.is_empty() {
                            ui.small("(créez un composant dans le panneau de droite)");
                        }
                    });
                if let Some(type_composant) = editeur.type_choisi.clone() {
                    if ui.button("+ Poser").clicked() {
                        let index = editeur.projet.enfants_vivants(&editeur.plateau()).len();
                        let position = decale_new(index);
                        editeur.poser_composant(
                            &type_composant,
                            position.0,
                            position.1,
                            auteur,
                            message,
                        );
                    }
                }
                ui.small("double-clic sur le fond : poser le composant choisi");
            }
            _ => {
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
        }
        ui.separator();
        ui.label(format!("Zoom : {:.0} %", editeur.tableau.zoom() * 100.0));
        if ui.button("Recadrer").clicked() {
            editeur.tableau.recadrer();
        }
        ui.separator();
        ui.small(match editeur.nature() {
            Nature::SchemaElectronique => {
                "Clic : sélectionner — R : tourner (broches) — glisser : déplacer"
            }
            _ => "Clic : sélectionner — double-clic : entrer (fond : créer) — glisser : déplacer",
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
                    editeur.creer_objet_cao(auteur, message);
                    editeur.sync_tampons(&reference);
                }
                if editeur.mode.identifiant == "electronique"
                    && ui.button("+ Schéma électronique").clicked()
                {
                    editeur.creer_realisateur("schemaElectronique", auteur, message);
                    editeur.sync_tampons(&reference);
                }
            });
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

    // Composant électronique (cdc §4.6).
    if !editeur
        .champ_de(&reference, "typeComposant")
        .trim()
        .is_empty()
    {
        afficher_inspecteur_composant(ui, editeur, &reference, auteur, message);
    }

    ui.add_space(8.0);
    if ui.button("Supprimer l'élément").clicked() {
        editeur.supprimer_selection(auteur, message);
    }
}

/// Inspecteur d'un composant : type, broches, rotation et fiche
/// technique (cdc §4.6).
fn afficher_inspecteur_composant(
    ui: &mut egui::Ui,
    editeur: &mut Editeur,
    reference: &Ref,
    auteur: &str,
    message: &mut Option<Message>,
) {
    let Some(type_composant) = editeur.type_du_composant(reference) else {
        return;
    };
    ui.add_space(8.0);
    ui.separator();
    ui.heading("Composant");
    let nom = editeur
        .nom_du_type(&type_composant)
        .unwrap_or_else(|| "(sans nom)".to_string());
    ui.label(format!("Type : {nom}"));
    let (entrees, sorties) = editeur.broches_de(&type_composant);
    ui.label(format!("Entrées : {}", entrees.join(", ")));
    ui.label(format!("Sorties : {}", sorties.join(", ")));
    ui.horizontal(|ui| {
        ui.label(format!("Rotation : {}°", editeur.rotation_de(reference)));
        if ui.button("Tourner (R)").clicked() {
            editeur.tourner_selection(auteur, message);
        }
    });

    // Fiche technique du type, visualisée sur le côté.
    ui.separator();
    ui.label("Fiche technique :");
    match editeur.fiche_de_type(&type_composant) {
        Some(fiche) => {
            ui.monospace(&fiche);
            if ui.button("Ouvrir la fiche").clicked() {
                // Visionneuse système ; l'affichage intégré attend une
                // bibliothèque de rendu PDF (question ouverte, cdc §4.6).
                let _ = std::process::Command::new("xdg-open").arg(&fiche).spawn();
            }
        }
        None => {
            ui.small("(aucune fiche liée à ce type de composant)");
        }
    }
    if ui.button("Lier une fiche (PDF)…").clicked() {
        if let Some(chemin) = rfd::FileDialog::new()
            .set_title("Fiche technique du composant")
            .add_filter("Fiche PDF", &["pdf"])
            .pick_file()
        {
            editeur.lier_fiche(
                &type_composant,
                &chemin.display().to_string(),
                auteur,
                message,
            );
        }
    }
}

/// Catalogue des composants (panneau de droite, mode Électronique) :
/// liste des types et formulaire de création (cdc §4.6).
fn afficher_catalogue(
    ui: &mut egui::Ui,
    editeur: &mut Editeur,
    auteur: &str,
    message: &mut Option<Message>,
) {
    ui.add_space(8.0);
    ui.separator();
    ui.heading("Composants");
    let types = editeur.types_composant();
    for type_composant in &types {
        let nom = editeur
            .nom_du_type(type_composant)
            .unwrap_or_else(|| "(sans nom)".to_string());
        let (entrees, sorties) = editeur.broches_de(type_composant);
        let fiche = if editeur.fiche_de_type(type_composant).is_some() {
            " — fiche liée"
        } else {
            ""
        };
        let libelle = format!("{nom} ({} E, {} S){fiche}", entrees.len(), sorties.len());
        if ui
            .selectable_label(
                editeur.type_choisi.as_ref() == Some(type_composant),
                libelle,
            )
            .clicked()
        {
            editeur.definir_type_choisi(Some(type_composant.clone()));
        }
    }
    if types.is_empty() {
        ui.small("(le catalogue est vide)");
    }

    // Nouveau type de composant.
    ui.separator();
    ui.label("Nouveau composant :");
    ui.horizontal(|ui| {
        ui.label("Nom :");
        egui::TextEdit::singleline(&mut editeur.tampon_type_nom)
            .hint_text("ex. Amplificateur opérationnel")
            .show(ui);
    });
    ui.horizontal(|ui| {
        ui.label("Entrées :");
        egui::TextEdit::singleline(&mut editeur.tampon_type_entrees)
            .desired_width(40.0)
            .show(ui);
        ui.label("Sorties :");
        egui::TextEdit::singleline(&mut editeur.tampon_type_sorties)
            .desired_width(40.0)
            .show(ui);
    });
    ui.horizontal(|ui| {
        ui.label("Fiche (PDF) :");
        if editeur.tampon_type_fiche.trim().is_empty() {
            if ui.button("Choisir un fichier…").clicked() {
                if let Some(chemin) = rfd::FileDialog::new()
                    .set_title("Fiche technique du composant")
                    .add_filter("Fiche PDF", &["pdf"])
                    .pick_file()
                {
                    editeur.tampon_type_fiche = chemin.display().to_string();
                }
            }
        } else {
            ui.monospace(&editeur.tampon_type_fiche);
            if ui.small_button("Retirer").clicked() {
                editeur.tampon_type_fiche.clear();
            }
        }
    });
    if ui.button("Créer le composant").clicked() {
        let nom = editeur.tampon_type_nom.clone();
        let entrees = editeur.tampon_type_entrees.trim().parse::<usize>().ok();
        let sorties = editeur.tampon_type_sorties.trim().parse::<usize>().ok();
        let fiche = editeur.tampon_type_fiche.trim().to_string();
        let fiche = (!fiche.is_empty()).then_some(fiche);
        editeur.creer_type_composant(
            &nom,
            entrees.unwrap_or(0),
            sorties.unwrap_or(0),
            fiche.as_deref(),
            auteur,
            message,
        );
        if editeur
            .type_choisi
            .as_ref()
            .and_then(|type_composant| editeur.nom_du_type(type_composant))
            .as_deref()
            == Some(nom.trim())
        {
            editeur.tampon_type_nom.clear();
            editeur.tampon_type_fiche.clear();
        }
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
