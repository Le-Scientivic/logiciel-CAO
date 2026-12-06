//! Application unifiée (MOC) : un seul projet, aucun mode séparé.
//!
//! Ouverture directe sur le choix du projet, puis éditeur de diagramme
//! A0 : bulles avec paramètres de base, paramètres libres et code bash
//! début/fin (cdc §4.1, §4.6).

use crate::projet::{ErreurProjet, Projet, FICHIER_JOURNAL};
use crate::tableau_blanc::{
    CableAffiche, CorpsElement, ElementAffiche, EvenementTableau, Outil, PointBord, SensPoint,
    TableauBlanc,
};
use cao_biblio::{
    ecrire_manifeste, extraire, fermeture, fusion_imports, instancier, lire_manifeste, Bibliotheque,
};
use cao_history::Transaction;
use cao_model::{Ref, TypeObjet};
use egui::Vec2;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Champs A0 de base, éditables dans l'inspecteur (cdc §4.1).
const CHAMPS_A0: [(&str, &str); 5] = [
    ("action", "Action réalisée"),
    ("contrainteEnergie", "Contrainte d'alimentation en énergie"),
    ("contrainteConfiguration", "Contrainte de configuration"),
    ("contrainteReglage", "Contrainte de réglage"),
    ("contrainteExploitation", "Contrainte d'exploitation"),
];

/// Champs réservés : tout autre champ non vide d'une bulle est un
/// paramètre libre ajouté par l'utilisateur (cdc §4.1).
const CHAMPS_RESERVES: [&str; 7] = [
    "action",
    "contrainteEnergie",
    "contrainteConfiguration",
    "contrainteReglage",
    "contrainteExploitation",
    "codeDebut",
    "codeFin",
];

/// Ordre d'affichage des contraintes sur la bulle.
const CONTRAINTES_A0: [&str; 4] = [
    "contrainteEnergie",
    "contrainteConfiguration",
    "contrainteReglage",
    "contrainteExploitation",
];

/// Marge minimale (unités monde) entre une entrée et une sortie :
/// les entrées restent à gauche des sorties (cdc §4.2).
const MARGE_SENS: f64 = 10.0;

/// Variables d'environnement exposées aux programmes exécutés
/// (cdc §4.6, choix-technologiques §6.3) : (nom, ce qu'elle
/// stocke). Le bouton de l'inspecteur les affiche à côté des
/// éditeurs de code.
pub const VARS_EXECUTION: [(&str, &str); 8] = [
    (
        "CAO_PROGRAMME",
        "le fichier programme (les codes des bulles, ligne par ligne)",
    ),
    (
        "CAO_SORTIES",
        "sorties.out : les infos affichées sous les bulles",
    ),
    (
        "CAO_VALEURS",
        "valeurs.out : les valeurs écrites par les points de sortie",
    ),
    (
        "CAO_LIAISONS",
        "liaisons.txt : les câbles du plateau (qui alimente quelle entrée)",
    ),
    ("CAO_ERREURS", "erreurs.out : les lignes de code en échec"),
    (
        "CAO_BULLES",
        "bulles.txt : noms, points et paramètres des bulles du plateau",
    ),
    ("CAO_PROJET", "le nom du projet"),
    (
        "CAO_BULLE_COURANTE",
        "la référence de la bulle en cours d'exécution (mise à jour par le runner)",
    ),
];

/// Un programme utilitaire de l'image du Run (cdc §4.6) : nom affiché
/// et formes d'appel documentées dans l'inspecteur.
pub struct UtilitaireExecution {
    /// Le nom du programme.
    pub nom: &'static str,
    /// Ses formes d'appel : (appel, description).
    pub appels: &'static [(&'static str, &'static str)],
}

/// Programmes utilitaires de l'image du Run (cdc §4.6) dont les
/// formes d'appel sont **fixes**, affichés en menus dépliants dans
/// l'inspecteur. `cao-ecrire-sortie`, `cao-entree` et
/// `cao-parametres` ont des formes **par point ou paramètre existant**
/// de la bulle sélectionnée
/// ([`Editeur::appels_ecrire_sortie`], [`Editeur::appels_entree`],
/// [`Editeur::appels_parametres`]).
pub const UTILITAIRES_EXECUTION: [UtilitaireExecution; 1] = [UtilitaireExecution {
    nom: "cao-bulle",
    appels: &[
        ("cao-bulle moi", "référence de la bulle courante"),
        ("cao-bulle precedente", "référence de la bulle précédente"),
        ("cao-bulle prochaine", "référence de la bulle suivante"),
    ],
}];

/// Message éphémère affiché en surimpression.
pub struct Message {
    texte: String,
    erreur: bool,
    expiration: Instant,
}

/// Tracé de câble en cours (cdc §4.3) : point de sortie de départ et
/// nœuds déjà posés.
struct TraceCable {
    /// Le point de sortie d'où part le tracé.
    depart: Ref,
    /// Les nœuds déjà posés (positions monde, ordre du tracé).
    noeuds: Vec<(f64, f64)>,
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
    /// Les projets récemment ouverts (page d'accueil).
    recents: ProjetsRecents,
}

/// La liste des projets récents, persistée en JSON (au plus dix
/// chemins de journaux, le plus récent en tête ; les projets
/// disparus sont oubliés au chargement).
pub struct ProjetsRecents {
    /// Le fichier de persistance.
    chemin: PathBuf,
    /// Les chemins des journaux, du plus récent au plus ancien.
    liste: Vec<PathBuf>,
}

impl ProjetsRecents {
    /// La liste par défaut : `~/.cao/projets_recents.json`.
    pub fn par_defaut() -> Self {
        let domicile = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
        Self::ouvrir(
            &Path::new(&domicile)
                .join(".cao")
                .join("projets_recents.json"),
        )
    }

    /// Ouvre (ou crée) la liste dans un fichier.
    pub fn ouvrir(chemin: &Path) -> Self {
        let liste = std::fs::read_to_string(chemin)
            .ok()
            .and_then(|texte| serde_json::from_str::<Vec<String>>(&texte).ok())
            .unwrap_or_default()
            .into_iter()
            .map(PathBuf::from)
            .filter(|journal| journal.exists())
            .collect();
        Self {
            chemin: chemin.to_path_buf(),
            liste,
        }
    }

    /// Les chemins des journaux récents, du plus récent au plus
    /// ancien.
    pub fn liste(&self) -> &[PathBuf] {
        &self.liste
    }

    /// Note un projet fraîchement ouvert ou créé (son journal) : il
    /// passe en tête, la liste est persistée.
    pub fn noter(&mut self, journal: &Path) {
        self.liste.retain(|chemin| chemin != journal);
        self.liste.insert(0, journal.to_path_buf());
        self.liste.truncate(NB_RECENTS_MAX);
        self.enregistrer();
    }

    /// Écrit la liste sur disque (silencieux : la liste est un
    /// confort, pas une donnée de projet).
    fn enregistrer(&self) {
        if let Some(dossier) = self.chemin.parent() {
            let _ = std::fs::create_dir_all(dossier);
        }
        let chemins: Vec<String> = self
            .liste
            .iter()
            .map(|chemin| chemin.display().to_string())
            .collect();
        if let Ok(texte) = serde_json::to_string_pretty(&chemins) {
            let _ = std::fs::write(&self.chemin, texte);
        }
    }
}

/// Le nombre maximal de projets récents conservés.
const NB_RECENTS_MAX: usize = 10;

enum Ecran {
    /// Choix du projet (écran de départ : un seul type de projet).
    ChoixProjet,
    Editeur(Box<Editeur>),
}

/// Éditeur d'un projet.
pub struct Editeur {
    projet: Projet,
    selection: Option<Ref>,
    tableau: TableauBlanc,
    /// Conteneurs dans lesquels on est entré, du parent vers l'enfant.
    pile: Vec<Ref>,
    /// Tampon du champ nom de la sélection.
    tampon_nom: String,
    /// Tampons des champs de la sélection (base, libres, code).
    tampons: BTreeMap<String, String>,
    /// Tampon du nom du prochain paramètre libre.
    tampon_parametre_nom: String,
    /// Tampon de la valeur du prochain paramètre libre.
    tampon_parametre_valeur: String,
    /// Outil actif du tableau (cdc §4.2, §4.3).
    outil: Outil,
    /// Tampon du type des prochains points placés.
    tampon_point_type: String,
    /// Tampon du nom des prochains points placés (unique par bulle,
    /// cdc §4.2 ; vide = le type servira de nom).
    tampon_point_nom: String,
    /// Tracé de câble en cours (cdc §4.3).
    trace: Option<TraceCable>,
    /// Le prochain point créé depuis l'inspecteur est-il une entrée ?
    inspecteur_point_entree: bool,
    /// Tampons du type de chaque point de la bulle sélectionnée.
    tampons_points: BTreeMap<Ref, String>,
    /// Tampon du titre de la variante affichée.
    tampon_titre: String,
    /// Clé de synchronisation du tampon de titre.
    cle_titre: String,
    /// Affichage des noms des variables d'exécution.
    vars_visibles: bool,
    journal_visible: bool,
    /// La bibliothèque applicative (cdc §4.5).
    bibliotheque: Bibliotheque,
    /// Les noms des fonctions enregistrées (cache du volet).
    bibliotheque_noms: Vec<String>,
    /// Les sorties du dernier Run, par bulle émettrice (cdc §4.6).
    sorties_run: BTreeMap<Ref, Vec<String>>,
    /// Les lignes en erreur du dernier Run, par bulle (cdc §4.6).
    erreurs_run: BTreeMap<Ref, Vec<String>>,
    /// Demande de retour au choix du projet (traitée hors de l'emprunt).
    demande_retour: bool,
}

impl Editeur {
    /// Ouvre l'éditeur sur un projet.
    pub fn nouveau(projet: Projet) -> Self {
        Self {
            projet,
            selection: None,
            tableau: TableauBlanc::nouveau(),
            pile: Vec::new(),
            tampon_nom: String::new(),
            tampons: BTreeMap::new(),
            tampon_parametre_nom: String::new(),
            tampon_parametre_valeur: String::new(),
            outil: Outil::Selection,
            tampon_point_type: String::new(),
            tampon_point_nom: String::new(),
            trace: None,
            inspecteur_point_entree: true,
            tampons_points: BTreeMap::new(),
            tampon_titre: String::new(),
            cle_titre: String::new(),
            vars_visibles: false,
            journal_visible: true,
            bibliotheque: Bibliotheque::par_defaut(),
            bibliotheque_noms: Vec::new(),
            sorties_run: BTreeMap::new(),
            erreurs_run: BTreeMap::new(),
            demande_retour: false,
        }
    }

    /// Pointe l'éditeur sur une autre bibliothèque (tests) et
    /// recharge la liste.
    pub fn definir_bibliotheque(&mut self, chemin: &Path) {
        self.bibliotheque = Bibliotheque::ouvrir(chemin);
        self.recharger_bibliotheque();
    }

    /// Relit la liste des fonctions de la bibliothèque.
    pub fn recharger_bibliotheque(&mut self) {
        self.bibliotheque_noms = self.bibliotheque.lister();
    }

    /// Les noms des fonctions de la bibliothèque (volet).
    pub fn noms_bibliotheque(&self) -> &[String] {
        &self.bibliotheque_noms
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

    /// La valeur d'un champ d'un objet (tests et inspecteur).
    pub fn champ_de(&self, reference: &Ref, champ: &str) -> String {
        self.projet
            .modele
            .champs
            .get(reference)
            .and_then(|champs| champs.get(champ))
            .cloned()
            .unwrap_or_default()
    }

    /// Les paramètres libres (nom, valeur) d'une bulle : ses champs non
    /// réservés et non vides (cdc §4.1).
    pub fn parametres_libres(&self, reference: &Ref) -> Vec<(String, String)> {
        self.projet
            .modele
            .champs
            .get(reference)
            .into_iter()
            .flat_map(|champs| champs.iter())
            .filter(|(nom, valeur)| {
                !CHAMPS_RESERVES.contains(&nom.as_str()) && !valeur.trim().is_empty()
            })
            .map(|(nom, valeur)| (nom.clone(), valeur.clone()))
            .collect()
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

    /// Les bulles du plateau courant.
    pub fn elements(&self) -> Vec<ElementAffiche> {
        let plateau = self.plateau();
        let mut elements: Vec<ElementAffiche> = self
            .projet
            .enfants_vivants(&plateau)
            .into_iter()
            .filter(|reference| {
                self.projet
                    .modele
                    .objet_vivant(reference)
                    .is_some_and(|objet| objet.type_objet == TypeObjet::BulleA0)
            })
            .map(|reference| {
                let contraintes = CONTRAINTES_A0
                    .iter()
                    .map(|champ| self.champ_de(&reference, champ))
                    .collect();
                let code_debut = self.champ_de(&reference, "codeDebut");
                let code_fin = self.champ_de(&reference, "codeFin");
                // Points de la bulle, en pastilles sur ses bords
                // (vue externe, cdc §4.2).
                let points = self
                    .points_de(&reference)
                    .into_iter()
                    .map(|(reference, sens, type_point)| {
                        let nom = self.nom_du_point(&reference);
                        PointBord {
                            reference,
                            sens,
                            nom,
                            type_point,
                        }
                    })
                    .collect();
                ElementAffiche {
                    position: self
                        .projet
                        .modele
                        .positions
                        .get(&reference)
                        .copied()
                        .unwrap_or((0.0, 0.0)),
                    corps: CorpsElement::BulleA0 {
                        contraintes,
                        action: self.champ_de(&reference, "action"),
                        a_code: !code_debut.trim().is_empty() || !code_fin.trim().is_empty(),
                        sorties: self
                            .sorties_run
                            .get(&reference)
                            .cloned()
                            .unwrap_or_default(),
                        erreurs: self
                            .erreurs_run
                            .get(&reference)
                            .cloned()
                            .unwrap_or_default(),
                    },
                    points,
                    reference,
                }
            })
            .collect();
        // Les points de connexion du plateau (cdc §4.2) : enfants du
        // propriétaire (environnement à la racine, bulle regardée
        // sinon), positionnés comme les bulles.
        for (reference, sens, type_point) in self.points_du_plateau() {
            let nom = self.nom_du_point(&reference);
            elements.push(ElementAffiche {
                position: self
                    .projet
                    .modele
                    .positions
                    .get(&reference)
                    .copied()
                    .unwrap_or((0.0, 0.0)),
                corps: CorpsElement::Point {
                    sens,
                    nom,
                    type_point,
                },
                points: Vec::new(),
                reference,
            });
        }
        elements
    }

    /// L'objet environnement du projet, s'il existe (cdc §4.2).
    fn environnement(&self) -> Option<Ref> {
        self.projet
            .enfants_vivants(&self.projet.racine)
            .into_iter()
            .find(|reference| {
                self.projet
                    .modele
                    .objet_vivant(reference)
                    .is_some_and(|objet| objet.type_objet == TypeObjet::Environnement)
            })
    }

    /// Le propriétaire des points de connexion du plateau courant :
    /// la bulle regardée, ou l'environnement dans la vue initiale
    /// (cdc §4.2).
    fn proprietaire_points(&self) -> Ref {
        match self.pile.last() {
            Some(conteneur) => conteneur.clone(),
            None => self
                .environnement()
                .unwrap_or_else(|| self.projet.racine.clone()),
        }
    }

    /// Les points de connexion du plateau courant : (référence, sens,
    /// type), dans l'ordre du journal.
    pub fn points_du_plateau(&self) -> Vec<(Ref, SensPoint, String)> {
        let proprietaire = self.proprietaire_points();
        self.projet
            .enfants_vivants(&proprietaire)
            .into_iter()
            .filter(|reference| {
                self.projet
                    .modele
                    .objet_vivant(reference)
                    .is_some_and(|objet| objet.type_objet == TypeObjet::PointConnexion)
            })
            .map(|reference| {
                let sens = self
                    .projet
                    .modele
                    .points_connexion
                    .get(&reference)
                    .map(|point| point.sens.clone())
                    .unwrap_or_default();
                (
                    reference.clone(),
                    if sens == "sortie" {
                        SensPoint::Sortie
                    } else {
                        SensPoint::Entree
                    },
                    self.champ_de(&reference, "typePoint"),
                )
            })
            .collect()
    }

    /// Les points de connexion d'un objet donné (tests et cœur).
    pub fn points_de(&self, proprietaire: &Ref) -> Vec<(Ref, SensPoint, String)> {
        self.projet
            .enfants_vivants(proprietaire)
            .into_iter()
            .filter(|reference| {
                self.projet
                    .modele
                    .objet_vivant(reference)
                    .is_some_and(|objet| objet.type_objet == TypeObjet::PointConnexion)
            })
            .map(|reference| {
                let sens = self
                    .projet
                    .modele
                    .points_connexion
                    .get(&reference)
                    .map(|point| point.sens.clone())
                    .unwrap_or_default();
                (
                    reference.clone(),
                    if sens == "sortie" {
                        SensPoint::Sortie
                    } else {
                        SensPoint::Entree
                    },
                    self.champ_de(&reference, "typePoint"),
                )
            })
            .collect()
    }

    /// Les formes d'appel de `cao-ecrire-sortie` pour une bulle
    /// (cdc §4.6) : l'info seule, puis **une par point de sortie
    /// existant** — l'utilisateur copie celle qu'il veut.
    pub fn appels_ecrire_sortie(&self, reference: &Ref) -> Vec<(String, &'static str)> {
        let mut appels = vec![(
            "cao-ecrire-sortie \"info\"".to_string(),
            "affiche l'info sous la bulle lors du Run",
        )];
        for (point, sens, _) in self.points_de(reference) {
            if sens == SensPoint::Sortie {
                let nom = self.nom_du_point(&point);
                appels.push((
                    format!("cao-ecrire-sortie \"valeur\" \"{nom}\""),
                    "affiche l'info et transmet par cette sortie",
                ));
            }
        }
        appels
    }

    /// Les formes d'appel de `cao-entree` pour une bulle (cdc §4.6) :
    /// **une par point d'entrée existant**.
    pub fn appels_entree(&self, reference: &Ref) -> Vec<(String, &'static str)> {
        self.points_de(reference)
            .into_iter()
            .filter(|(_, sens, _)| *sens == SensPoint::Entree)
            .map(|(point, _, _)| {
                let nom = self.nom_du_point(&point);
                (
                    format!("cao-entree \"{nom}\""),
                    "valeur reçue sur cette entrée (via le câble)",
                )
            })
            .collect()
    }

    /// Les formes d'appel de `cao-parametres` pour une bulle (cdc
    /// §4.6) : **une par paramètre libre existant** (le nom entre
    /// guillemets), puis les formes génériques.
    pub fn appels_parametres(&self, reference: &Ref) -> Vec<(String, &'static str)> {
        let mut appels: Vec<(String, &'static str)> = self
            .parametres_libres(reference)
            .into_iter()
            .map(|(nom, _)| {
                (
                    format!("cao-parametres \"{nom}\""),
                    "valeur de ce paramètre de la bulle",
                )
            })
            .collect();
        appels.push((
            "cao-parametres".to_string(),
            "tous les paramètres de la bulle courante (nom=valeur)",
        ));
        appels.push((
            "cao-parametres \"<nom>\" <ref>".to_string(),
            "la valeur d'un paramètre d'une autre bulle, par sa référence",
        ));
        appels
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

    /// Saisit le tampon d'un champ (tests et inspecteur).
    pub fn saisir_champ(&mut self, champ: &str, valeur: &str) {
        self.tampons.insert(champ.to_string(), valeur.to_string());
    }

    /// Sélectionne l'outil du tableau (tests et barre d'outils).
    /// Changer d'outil annule le tracé de câble en cours.
    pub fn choisir_outil(&mut self, outil: Outil) {
        self.outil = outil;
        self.trace = None;
    }

    /// Saisit le type des prochains points placés (tests et barre
    /// d'outils).
    pub fn saisir_type_point(&mut self, type_point: &str) {
        self.tampon_point_type = type_point.to_string();
    }

    /// Saisit le nom des prochains points placés (tests et barre
    /// d'outils) ; vide = le type servira de nom.
    pub fn saisir_nom_point(&mut self, nom: &str) {
        self.tampon_point_nom = nom.to_string();
    }

    /// Le nom d'un point de connexion : celui de l'objet, sinon le
    /// type (identifiant historique, cdc §4.2).
    pub fn nom_du_point(&self, point: &Ref) -> String {
        self.projet
            .modele
            .objet_vivant(point)
            .and_then(|objet| objet.nom.clone())
            .unwrap_or_else(|| self.champ_de(point, "typePoint"))
    }

    /// Le nom d'un point est-il déjà pris par un autre point de la
    /// même bulle ? (unicité par bulle, cdc §4.2).
    fn nom_point_pris(&self, bulle: &Ref, nom: &str, ignore: &Ref) -> bool {
        !nom.is_empty()
            && self
                .points_de(bulle)
                .into_iter()
                .any(|(point, _, _)| point != *ignore && self.nom_du_point(&point) == nom)
    }

    /// Le nom par défaut d'un point dont le nom est laissé vide : le
    /// type, suffixé (« tension 2 », « tension 3 », ...) s'il est
    /// déjà pris dans la bulle (cdc §4.2).
    fn nom_par_defaut(&self, bulle: &Ref, type_point: &str) -> String {
        if !self.nom_point_pris(bulle, type_point, &Ref::racine()) {
            return type_point.to_string();
        }
        let mut index = 2;
        while self.nom_point_pris(bulle, &format!("{type_point} {index}"), &Ref::racine()) {
            index += 1;
        }
        format!("{type_point} {index}")
    }

    /// Saisit le tampon du champ nom (tests et inspecteur).
    pub fn saisir_nom(&mut self, nom: &str) {
        self.tampon_nom = nom.to_string();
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
                self.sync_tampons(&reference);
                self.selection = Some(reference);
            }
            EvenementTableau::Deselection => self.selection = None,
            EvenementTableau::Deplacement {
                reference,
                position,
            } => {
                // Un point de connexion garde les entrées à gauche des
                // sorties (cdc §4.2) : la position est bornée.
                let position = self.borner_position_point(&reference, position);
                let mut transaction = Transaction::nouvelle(auteur, &self.projet.modele);
                if let Err(erreur) = transaction.deplacer_objet(&reference, position.0, position.1)
                {
                    signaler(message, erreur.to_string(), true);
                    return;
                }
                self.appliquer(transaction, message);
            }
            EvenementTableau::Creation { position } => {
                let mut transaction = Transaction::nouvelle(auteur, &self.projet.modele);
                let Ok(reference) = transaction.creer_objet(&self.plateau(), TypeObjet::BulleA0)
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
            EvenementTableau::CreationPoint { position } => {
                self.placer_point(position, auteur, message);
            }
            EvenementTableau::ClicPoint(reference) => {
                self.clic_point_cable(reference, auteur, message);
            }
            EvenementTableau::ClicFond { position } => {
                if let Some(trace) = &mut self.trace {
                    trace.noeuds.push(position);
                }
            }
            EvenementTableau::ClicSegment { cable, index } => {
                self.basculer_segment(&cable, index, auteur, message);
            }
            EvenementTableau::Ouverture(reference) => self.entrer(&reference),
        }
    }

    /// Entre dans une bulle (double-clic) : nouveau tableau blanc.
    fn entrer(&mut self, reference: &Ref) {
        let entreable = self
            .projet
            .modele
            .objet_vivant(reference)
            .is_some_and(|objet| objet.type_objet == TypeObjet::BulleA0);
        if !entreable {
            return;
        }
        // Un double-clic déclenche deux entrées : la seconde est ignorée.
        if self.pile.last() == Some(reference) {
            return;
        }
        self.pile.push(reference.clone());
        self.selection = None;
        self.tableau.recadrer();
    }

    /// Remonte d'un niveau dans la hiérarchie.
    pub fn remonter(&mut self) {
        self.pile.pop();
        self.selection = None;
        self.tableau.recadrer();
    }

    /// Publie le tampon d'un champ de la sélection (base, libre ou
    /// code). Une valeur vide ne fait rien.
    pub fn publier_champ(&mut self, champ: &str, auteur: &str, message: &mut Option<Message>) {
        let Some(reference) = self.selection.clone() else {
            return;
        };
        let Some(valeur) = self.tampons.get(champ) else {
            return;
        };
        let valeur = valeur.to_string();
        if valeur.trim().is_empty() || valeur == self.champ_de(&reference, champ) {
            return;
        }
        let mut transaction = Transaction::nouvelle(auteur, &self.projet.modele);
        if let Err(erreur) = transaction.definir_champ(&reference, champ, &valeur) {
            signaler(message, erreur.to_string(), true);
            return;
        }
        self.appliquer(transaction, message);
    }

    /// Ajoute (ou met à jour) un paramètre libre sur la sélection
    /// (cdc §4.1). Le nom ne doit pas être réservé.
    pub fn ajouter_parametre(
        &mut self,
        nom: &str,
        valeur: &str,
        auteur: &str,
        message: &mut Option<Message>,
    ) {
        let Some(reference) = self.selection.clone() else {
            return;
        };
        let nom = nom.trim().to_string();
        if nom.is_empty() {
            signaler(message, "Le nom du paramètre est vide.", true);
            return;
        }
        if CHAMPS_RESERVES.contains(&nom.as_str()) {
            signaler(message, format!("« {nom} » est un champ réservé."), true);
            return;
        }
        if self.champ_de(&reference, &nom) == valeur {
            return;
        }
        let mut transaction = Transaction::nouvelle(auteur, &self.projet.modele);
        if let Err(erreur) = transaction.definir_champ(&reference, &nom, valeur) {
            signaler(message, erreur.to_string(), true);
            return;
        }
        self.appliquer(transaction, message);
        self.tampons.insert(nom, valeur.to_string());
        self.tampon_parametre_nom.clear();
        self.tampon_parametre_valeur.clear();
    }

    /// Retire un paramètre libre : sa valeur est vidée (le paramètre
    /// disparaît de l'affichage, l'action reste historisée).
    pub fn supprimer_parametre(&mut self, nom: &str, auteur: &str, message: &mut Option<Message>) {
        let Some(reference) = self.selection.clone() else {
            return;
        };
        let mut transaction = Transaction::nouvelle(auteur, &self.projet.modele);
        if let Err(erreur) = transaction.definir_champ(&reference, nom, "") {
            signaler(message, erreur.to_string(), true);
            return;
        }
        self.appliquer(transaction, message);
        self.tampons.remove(nom);
    }

    /// Ajoute un point de connexion sur le plateau courant (cdc §4.2,
    /// spec-journal §7.1) : dans la bulle regardée, ou dans
    /// l'environnement (créé au besoin) depuis la vue initiale.
    /// `sens` : `"entree"` ou `"sortie"`.
    pub fn placer_point(
        &mut self,
        position: (f64, f64),
        auteur: &str,
        message: &mut Option<Message>,
    ) {
        let Outil::Point(sens_point) = self.outil else {
            return;
        };
        let type_point = self.tampon_point_type.trim().to_string();
        if type_point.is_empty() {
            signaler(
                message,
                "Saisissez le type du point (tension, integer, ...) dans la barre d'outils.",
                true,
            );
            return;
        }
        let sens = if sens_point == SensPoint::Sortie {
            "sortie"
        } else {
            "entree"
        };
        let mut transaction = Transaction::nouvelle(auteur, &self.projet.modele);
        let proprietaire = match self.pile.last() {
            Some(conteneur) => conteneur.clone(),
            None => match self.environnement() {
                Some(environnement) => environnement,
                None => {
                    match transaction.creer_objet(&self.projet.racine, TypeObjet::Environnement) {
                        Ok(environnement) => environnement,
                        Err(erreur) => {
                            signaler(message, erreur.to_string(), true);
                            return;
                        }
                    }
                }
            },
        };
        let nom = if self.tampon_point_nom.trim().is_empty() {
            self.nom_par_defaut(&proprietaire, &type_point)
        } else {
            self.tampon_point_nom.trim().to_string()
        };
        if self.nom_point_pris(&proprietaire, &nom, &Ref::racine()) {
            signaler(
                message,
                format!("« {nom} » nomme déjà un point de ce tableau."),
                true,
            );
            return;
        }
        let point = match transaction.creer_point_connexion(&proprietaire, sens, &type_point) {
            Ok(point) => point,
            Err(erreur) => {
                signaler(message, erreur.to_string(), true);
                return;
            }
        };
        // Les entrées restent à gauche des sorties dès la création
        // (le point n'est pas encore dans le modèle : on borne contre
        // les points déjà présents du plateau).
        let position = (self.borner_x_point(sens, position.0), position.1);
        let _ = transaction.deplacer_objet(&point, position.0, position.1);
        let _ = transaction.renommer_objet(&point, &nom);
        self.appliquer(transaction, message);
        self.selection = Some(point);
    }

    /// Crée un point de connexion pour une bulle, depuis son
    /// inspecteur (cdc §4.2) — deuxième chemin de création avec
    /// l'outil du tableau. La position par défaut place les entrées à
    /// gauche et les sorties à droite du plateau intérieur de la bulle.
    pub fn creer_point_pour(
        &mut self,
        bulle: &Ref,
        sens: &str,
        type_point: &str,
        auteur: &str,
        message: &mut Option<Message>,
    ) {
        self.creer_point_nomme(bulle, sens, "", type_point, auteur, message);
    }

    /// Crée un point de connexion **nommé** sur une bulle (cdc
    /// §4.2). Le nom est unique par bulle (les programmes du Run le
    /// désignent) ; vide = le type servira de nom. Deux entrées
    /// peuvent partager le même type.
    pub fn creer_point_nomme(
        &mut self,
        bulle: &Ref,
        sens: &str,
        nom: &str,
        type_point: &str,
        auteur: &str,
        message: &mut Option<Message>,
    ) {
        let type_point = type_point.trim().to_string();
        if type_point.is_empty() {
            signaler(message, "Le type du point de connexion est vide.", true);
            return;
        }
        let nom = if nom.trim().is_empty() {
            self.nom_par_defaut(bulle, &type_point)
        } else {
            nom.trim().to_string()
        };
        if self.nom_point_pris(bulle, &nom, &Ref::racine()) {
            signaler(
                message,
                format!("« {nom} » nomme déjà un point de cette bulle."),
                true,
            );
            return;
        }
        let sens = if sens == "sortie" { "sortie" } else { "entree" };
        // Position par défaut : entrées à gauche, sorties à droite,
        // empilées par le nombre de points du même sens.
        let existants = self.points_de(bulle);
        let index = existants
            .iter()
            .filter(|(_, sens_existant, _)| {
                (sens == "sortie" && *sens_existant == SensPoint::Sortie)
                    || (sens == "entree" && *sens_existant == SensPoint::Entree)
            })
            .count();
        let x = if sens == "sortie" { 250.0 } else { -250.0 };
        let position = (x, 60.0 * index as f64 - 60.0);
        let mut transaction = Transaction::nouvelle(auteur, &self.projet.modele);
        let point = match transaction.creer_point_connexion(bulle, sens, &type_point) {
            Ok(point) => point,
            Err(erreur) => {
                signaler(message, erreur.to_string(), true);
                return;
            }
        };
        let _ = transaction.deplacer_objet(&point, position.0, position.1);
        let _ = transaction.renommer_objet(&point, &nom);
        self.appliquer(transaction, message);
        self.tampons_points.insert(point, type_point);
    }

    /// Renomme un point de connexion (cdc §4.2) : le nom reste unique
    /// par bulle.
    pub fn renommer_point(
        &mut self,
        point: &Ref,
        nom: &str,
        auteur: &str,
        message: &mut Option<Message>,
    ) {
        let nom = nom.trim().to_string();
        if nom.is_empty() || nom == self.nom_du_point(point) {
            return;
        }
        let Some(connexion) = self.projet.modele.points_connexion.get(point) else {
            return;
        };
        let bulle = connexion.bulle.clone();
        if self.nom_point_pris(&bulle, &nom, point) {
            signaler(
                message,
                format!("« {nom} » nomme déjà un point de cette bulle."),
                true,
            );
            return;
        }
        let mut transaction = Transaction::nouvelle(auteur, &self.projet.modele);
        if let Err(erreur) = transaction.renommer_objet(point, &nom) {
            signaler(message, erreur.to_string(), true);
            return;
        }
        self.appliquer(transaction, message);
    }

    /// La position monde d'un point de connexion **sur le plateau
    /// courant** : la sienne s'il est un élément du plateau (enfant du
    /// propriétaire), sinon celle de sa pastille sur le bord de sa
    /// bulle, regardée depuis l'extérieur (même layout que le dessin).
    fn position_du_point(&self, point: &Ref) -> (f64, f64) {
        let Some(connexion) = self.projet.modele.points_connexion.get(point) else {
            return (0.0, 0.0);
        };
        // Élément du plateau courant : sa position lui appartient.
        if connexion.bulle == self.proprietaire_points() {
            return self
                .projet
                .modele
                .positions
                .get(point)
                .copied()
                .unwrap_or((0.0, 0.0));
        }
        // Pastille d'une bulle affichée : position dérivée du bord.
        let position_bulle = self
            .projet
            .modele
            .positions
            .get(&connexion.bulle)
            .copied()
            .unwrap_or((0.0, 0.0));
        let points = self.points_de(&connexion.bulle);
        let (sens_voulu, cote) = if connexion.sens == "sortie" {
            (SensPoint::Sortie, 120.0)
        } else {
            (SensPoint::Entree, -120.0)
        };
        let memes: Vec<_> = points
            .iter()
            .filter(|(_, sens, _)| *sens == sens_voulu)
            .collect();
        let index = memes
            .iter()
            .position(|(reference, _, _)| reference == point)
            .unwrap_or(0);
        let pas = 150.0 / (memes.len() + 1) as f64;
        (
            position_bulle.0 + cote,
            position_bulle.1 - 75.0 + pas * (index + 1) as f64,
        )
    }

    /// Les câbles du plateau courant, prêts à dessiner (cdc §4.3).
    pub fn cables_du_plateau(&self) -> Vec<CableAffiche> {
        let proprietaire = self.proprietaire_points();
        self.projet
            .enfants_vivants(&proprietaire)
            .into_iter()
            .filter(|reference| {
                self.projet
                    .modele
                    .objet_vivant(reference)
                    .is_some_and(|objet| objet.type_objet == TypeObjet::Cable)
                    && self.projet.modele.cables.contains_key(reference)
            })
            .filter_map(|reference| {
                let cable = self.projet.modele.cables.get(&reference)?;
                let mut chemin = vec![self.position_du_point(&cable.sortie)];
                for noeud in &cable.noeuds {
                    chemin.push(
                        self.projet
                            .modele
                            .positions
                            .get(noeud)
                            .copied()
                            .unwrap_or((0.0, 0.0)),
                    );
                }
                chemin.push(self.position_du_point(&cable.entree));
                let courbes = (0..chemin.len().saturating_sub(1))
                    .map(|index| {
                        cable.types_segments.get(&index).map(String::as_str) == Some("courbe")
                    })
                    .collect();
                Some(CableAffiche {
                    reference,
                    chemin,
                    courbes,
                })
            })
            .collect()
    }

    /// Les points déjà posés du tracé en cours (départ + nœuds),
    /// pour l'aperçu élastique.
    fn points_trace(&self) -> Vec<(f64, f64)> {
        match &self.trace {
            Some(trace) => {
                let mut points = vec![self.position_du_point(&trace.depart)];
                points.extend(trace.noeuds.iter().copied());
                points
            }
            None => Vec::new(),
        }
    }

    /// Le sens **effectif** d'un point sur le plateau courant (cdc
    /// §4.2) : vu depuis l'intérieur d'une bulle, l'entrée de la bulle
    /// est une source (la sortie de ce qui la relie) et sa sortie un
    /// puits — les points de la bulle regardée sont inversés. Les
    /// pastilles des bulles du plateau et les points de
    /// l'environnement (convention A0 : sa sortie alimente le système)
    /// gardent leur sens. Le cœur applique la même règle au rejeu.
    fn sens_effectif(&self, connexion: &cao_history::PointConnexion) -> String {
        let proprietaire = self.proprietaire_points();
        let porte_bulle = self
            .projet
            .modele
            .objet_vivant(&proprietaire)
            .is_some_and(|objet| objet.type_objet == TypeObjet::BulleA0);
        if porte_bulle && connexion.bulle == proprietaire {
            if connexion.sens == "sortie" {
                "entree".to_string()
            } else {
                "sortie".to_string()
            }
        } else {
            connexion.sens.clone()
        }
    }

    /// Un clic de l'outil câble sur un point (cdc §4.3) : départ sur
    /// une sortie, nœuds sur le fond, arrivée sur une entrée du même
    /// type.
    fn clic_point_cable(&mut self, reference: Ref, auteur: &str, message: &mut Option<Message>) {
        let Some(connexion) = self
            .projet
            .modele
            .points_connexion
            .get(&reference)
            .filter(|_| self.projet.modele.objet_vivant(&reference).is_some())
            .cloned()
        else {
            return;
        };
        // Sens **effectif** (cdc §4.2) : les points de la bulle
        // regardée sont inversés — depuis l'intérieur, son entrée est
        // une source, sa sortie un puits — ; les pastilles des bulles
        // du plateau et les points de l'environnement gardent leur
        // sens (le cœur applique la même règle au rejeu).
        let sens = self.sens_effectif(&connexion);
        match self.trace.take() {
            None => {
                if sens != "sortie" {
                    signaler(
                        message,
                        "Le tracé d'un câble part d'un point de sortie.",
                        true,
                    );
                    return;
                }
                self.trace = Some(TraceCable {
                    depart: reference,
                    noeuds: Vec::new(),
                });
            }
            Some(trace) => {
                if reference == trace.depart {
                    self.trace = Some(trace);
                    return;
                }
                if sens != "entree" {
                    signaler(message, "Le tracé se termine sur un point d'entrée.", true);
                    self.trace = Some(trace);
                    return;
                }
                let type_depart = self.champ_de(&trace.depart, "typePoint");
                let type_arrivee = self.champ_de(&reference, "typePoint");
                if type_depart != type_arrivee {
                    signaler(
                        message,
                        format!("Types différents : « {type_depart} » et « {type_arrivee} »."),
                        true,
                    );
                    self.trace = Some(trace);
                    return;
                }
                let mut transaction = Transaction::nouvelle(auteur, &self.projet.modele);
                // Le porte-câbles du plateau : la bulle regardée, ou
                // l'environnement (créé au besoin) dans la vue
                // initiale (cdc §4.2).
                let proprietaire = match self.pile.last() {
                    Some(conteneur) => conteneur.clone(),
                    None => match self.environnement() {
                        Some(environnement) => environnement,
                        None => match transaction
                            .creer_objet(&self.projet.racine, TypeObjet::Environnement)
                        {
                            Ok(environnement) => environnement,
                            Err(erreur) => {
                                signaler(message, erreur.to_string(), true);
                                return;
                            }
                        },
                    },
                };
                let cable = match transaction.creer_cable(&proprietaire, &trace.depart, &reference)
                {
                    Ok(cable) => cable,
                    Err(erreur) => {
                        signaler(message, erreur.to_string(), true);
                        return;
                    }
                };
                for (x, y) in &trace.noeuds {
                    if transaction.ajouter_noeud(&cable, *x, *y).is_err() {
                        signaler(message, "nœud impossible", true);
                        return;
                    }
                }
                self.appliquer(transaction, message);
                signaler(message, "Câble tracé.", false);
                self.selection = Some(cable);
            }
        }
    }

    /// Annule le tracé de câble en cours (touche Échap).
    pub fn annuler_trace(&mut self) {
        self.trace = None;
    }

    /// Bascule le type d'un segment de câble : droit ↔ courbé
    /// (cdc §4.3).
    fn basculer_segment(
        &mut self,
        cable: &Ref,
        index: usize,
        auteur: &str,
        message: &mut Option<Message>,
    ) {
        let courbe =
            self.projet.modele.cables.get(cable).is_some_and(|c| {
                c.types_segments.get(&index).map(String::as_str) == Some("courbe")
            });
        let nouveau = if courbe { "droit" } else { "courbe" };
        let mut transaction = Transaction::nouvelle(auteur, &self.projet.modele);
        if let Err(erreur) = transaction.definir_type_segment(cable, index, nouveau) {
            signaler(message, erreur.to_string(), true);
            return;
        }
        self.appliquer(transaction, message);
    }

    /// Les câbles vivants touchés par un objet : ceux dont un
    /// extrémité est l'objet, ou appartient à sa bulle porteuse.
    fn cables_touches(&self, cible: &Ref) -> Vec<Ref> {
        self.projet
            .modele
            .cables
            .iter()
            .filter(|(_, cable)| {
                let proprietaire = |point: &Ref| {
                    self.projet
                        .modele
                        .points_connexion
                        .get(point)
                        .map(|connexion| connexion.bulle.clone())
                };
                cable.sortie == *cible
                    || cable.entree == *cible
                    || proprietaire(&cable.sortie).as_ref() == Some(cible)
                    || proprietaire(&cable.entree).as_ref() == Some(cible)
            })
            .map(|(reference, _)| reference.clone())
            .collect()
    }

    /// Borne l'abscisse d'un point du sens donné contre les points
    /// déjà présents sur le plateau (cdc §4.2) : les entrées restent à
    /// gauche des sorties.
    fn borner_x_point(&self, sens: &str, x: f64) -> f64 {
        let mut x = x;
        for (reference, sens_voisin, _) in self.points_du_plateau() {
            let Some((x_voisin, _)) = self.projet.modele.positions.get(&reference) else {
                continue;
            };
            match (sens, sens_voisin) {
                // Une sortie ne passe pas à gauche d'une entrée.
                ("sortie", SensPoint::Entree) => x = x.max(x_voisin + MARGE_SENS),
                // Une entrée ne passe pas à droite d'une sortie.
                ("entree", SensPoint::Sortie) => x = x.min(x_voisin - MARGE_SENS),
                _ => {}
            }
        }
        x
    }

    /// Borne la position d'un point pour garder les entrées à gauche
    /// des sorties sur leur plateau (cdc §4.2).
    fn borner_position_point(&self, point: &Ref, position: (f64, f64)) -> (f64, f64) {
        let Some(connexion) = self.projet.modele.points_connexion.get(point) else {
            return position;
        };
        let voisins = self.points_de(&connexion.bulle);
        let mut x = position.0;
        for (reference, sens, _) in &voisins {
            if reference == point {
                continue;
            }
            let Some((x_voisin, _)) = self.projet.modele.positions.get(reference) else {
                continue;
            };
            match (connexion.sens.as_str(), sens) {
                // Une sortie ne passe pas à gauche d'une entrée.
                ("sortie", SensPoint::Entree) => x = x.max(x_voisin + MARGE_SENS),
                // Une entrée ne passe pas à droite d'une sortie.
                ("entree", SensPoint::Sortie) => x = x.min(x_voisin - MARGE_SENS),
                _ => {}
            }
        }
        (x, position.1)
    }

    /// Change le type d'un point de connexion (champ `typePoint`,
    /// spec-journal §7.1).
    pub fn changer_type_point(
        &mut self,
        point: &Ref,
        type_point: &str,
        auteur: &str,
        message: &mut Option<Message>,
    ) {
        let type_point = type_point.trim().to_string();
        if type_point.is_empty() || type_point == self.champ_de(point, "typePoint") {
            return;
        }
        let mut transaction = Transaction::nouvelle(auteur, &self.projet.modele);
        if let Err(erreur) = transaction.definir_champ(point, "typePoint", &type_point) {
            signaler(message, erreur.to_string(), true);
            return;
        }
        self.appliquer(transaction, message);
        self.tampons.insert("typePoint".to_string(), type_point);
    }

    /// Supprime un point de connexion (historisé, spec-journal §7.1),
    /// avec les câbles qui s'y raccordent.
    pub fn supprimer_point(&mut self, point: &Ref, auteur: &str, message: &mut Option<Message>) {
        let mut transaction = Transaction::nouvelle(auteur, &self.projet.modele);
        for cable in self.cables_touches(point) {
            let _ = transaction.supprimer_objet(&cable);
        }
        if let Err(erreur) = transaction.supprimer_objet(point) {
            signaler(message, erreur.to_string(), true);
            return;
        }
        self.appliquer(transaction, message);
        self.tampons_points.remove(point);
    }

    /// Publie le tampon nom de la sélection.
    pub fn renommer_selection(&mut self, auteur: &str, message: &mut Option<Message>) {
        let Some(reference) = self.selection.clone() else {
            return;
        };
        let nom = self.tampon_nom.trim().to_string();
        if nom.is_empty() {
            return;
        }
        let actuel = self
            .projet
            .modele
            .objet_vivant(&reference)
            .and_then(|objet| objet.nom.clone());
        if Some(nom.clone()) == actuel {
            return;
        }
        let mut transaction = Transaction::nouvelle(auteur, &self.projet.modele);
        if let Err(erreur) = transaction.renommer_objet(&reference, &nom) {
            signaler(message, erreur.to_string(), true);
            return;
        }
        self.appliquer(transaction, message);
    }

    /// Supprime l'élément sélectionné (la suppression est historisée) ;
    /// les câbles raccordés suivent.
    pub fn supprimer_selection(&mut self, auteur: &str, message: &mut Option<Message>) {
        let Some(reference) = self.selection.clone() else {
            return;
        };
        let mut transaction = Transaction::nouvelle(auteur, &self.projet.modele);
        for cable in self.cables_touches(&reference) {
            let _ = transaction.supprimer_objet(&cable);
        }
        if let Err(erreur) = transaction.supprimer_objet(&reference) {
            signaler(message, erreur.to_string(), true);
            return;
        }
        self.appliquer(transaction, message);
        self.selection = None;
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
    pub fn naviguer_variante(&mut self, en_avant: bool, auteur: &str) {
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
        let _ = self.projet.appliquer(transaction);
        self.tableau.recadrer();
    }

    /// Synchronise les tampons depuis l'élément sélectionné.
    fn sync_tampons(&mut self, reference: &Ref) {
        self.tampon_nom = self
            .projet
            .modele
            .objet_vivant(reference)
            .and_then(|objet| objet.nom.clone())
            .unwrap_or_default();
        self.tampons.clear();
        for (champ, _) in CHAMPS_A0 {
            let valeur = self.champ_de(reference, champ);
            self.tampons.insert(champ.to_string(), valeur);
        }
        for champ in ["codeDebut", "codeFin"] {
            let valeur = self.champ_de(reference, champ);
            self.tampons.insert(champ.to_string(), valeur);
        }
        for (nom, valeur) in self.parametres_libres(reference) {
            self.tampons.insert(nom, valeur);
        }
        // Types des points de la bulle sélectionnée (inspecteur).
        self.tampons_points.clear();
        for (point, _, type_point) in self.points_de(reference) {
            self.tampons_points.insert(point, type_point);
        }
    }

    /// Enregistre la bulle sélectionnée dans la bibliothèque
    /// applicative (cdc §4.5) : elle devient une fonction réutilisable
    /// dans tous les projets. La bibliothèque n'entre jamais dans le
    /// journal du projet.
    pub fn enregistrer_dans_bibliotheque(&mut self, message: &mut Option<Message>) {
        let Some(reference) = self.selection.clone() else {
            signaler(message, "sélectionnez une bulle à enregistrer.", true);
            return;
        };
        let est_bulle = self
            .projet
            .modele
            .objet_vivant(&reference)
            .is_some_and(|objet| objet.type_objet == TypeObjet::BulleA0);
        if !est_bulle {
            signaler(message, "seule une bulle peut être enregistrée.", true);
            return;
        }
        let tampon = self.tampon_nom.trim().to_string();
        let nom = if tampon.is_empty() {
            self.projet
                .modele
                .objet_vivant(&reference)
                .and_then(|objet| objet.nom.clone())
                .unwrap_or_default()
        } else {
            tampon
        };
        let Some(mut fonction) = extraire(&self.projet.modele, &reference) else {
            signaler(
                message,
                "bulle illisible : enregistrement impossible.",
                true,
            );
            return;
        };
        fonction.nom = nom;
        let nom = fonction.nom.clone();
        if let Err(erreur) = self.bibliotheque.enregistrer(&fonction) {
            signaler(message, erreur.to_string(), true);
            return;
        }
        self.recharger_bibliotheque();
        signaler(
            message,
            format!("« {nom} » enregistrée dans la bibliothèque."),
            false,
        );
    }

    /// Insère une fonction de bibliothèque sur le plateau courant : la
    /// structure est rejouée par les actions habituelles du journal
    /// (spec-journal §7) et le manifeste `bibliotheque.json` du projet
    /// est mis à jour (fermeture transitive des dépendances).
    pub fn inserer_de_bibliotheque(
        &mut self,
        nom: &str,
        auteur: &str,
        message: &mut Option<Message>,
    ) {
        let plateau = self.plateau();
        let position = decale_new(self.projet.enfants_vivants(&plateau).len());
        let mut transaction = Transaction::nouvelle(auteur, &self.projet.modele);
        let racine = match instancier(
            &mut transaction,
            &self.bibliotheque,
            nom,
            &plateau,
            position,
        ) {
            Ok(racine) => racine,
            Err(erreur) => {
                signaler(message, erreur.to_string(), true);
                return;
            }
        };
        let imports = match fermeture(&self.bibliotheque, nom) {
            Ok(imports) => imports,
            Err(erreur) => {
                signaler(message, erreur.to_string(), true);
                return;
            }
        };
        let dossier = self
            .projet
            .chemin
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .to_path_buf();
        let manifeste = fusion_imports(&lire_manifeste(&dossier), &imports);
        if let Err(erreur) = ecrire_manifeste(&dossier, &manifeste) {
            signaler(message, erreur.to_string(), true);
            return;
        }
        self.appliquer(transaction, message);
        self.selection = Some(racine);
    }

    /// Lance le **Run** (cdc §4.6) : assemble les programmes des
    /// bulles du plateau courant, les exécute dans le conteneur
    /// Docker, puis affiche les sorties et erreurs sous les bulles.
    pub fn lancer_run(&mut self, message: &mut Option<Message>) {
        let plateau = self.plateau();
        let bulles = cao_run::bulles_du_plateau(&self.projet.modele, &plateau);
        if bulles
            .iter()
            .all(|bulle| bulle.code_debut.trim().is_empty() && bulle.code_fin.trim().is_empty())
        {
            signaler(
                message,
                "Aucune bulle du plateau ne contient de programme.",
                true,
            );
            return;
        }
        let dossier = self
            .projet
            .chemin
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join(".cao-run");
        // Les câbles du plateau (chaînage cao-entree, cdc §4.6) :
        // leur propriétaire est la bulle regardée, ou l'environnement
        // dans la vue initiale.
        let proprietaire = self.proprietaire_points();
        let liaisons = cao_run::texte_liaisons(&self.projet.modele, &proprietaire);
        if let Err(erreur) = cao_run::preparer(&dossier, &bulles, &liaisons, &self.projet.nom()) {
            signaler(message, erreur.to_string(), true);
            return;
        }
        if let Err(erreur) = cao_run::executer(&dossier, &self.projet.nom()) {
            signaler(message, erreur.to_string(), true);
            return;
        }
        let resultats = cao_run::lire_resultats(&dossier);
        let mut sorties: BTreeMap<Ref, Vec<String>> = BTreeMap::new();
        for sortie in &resultats.sorties {
            sorties
                .entry(sortie.reference.clone())
                .or_default()
                .push(format!("#{} {}", sortie.numero, sortie.texte));
        }
        let mut erreurs: BTreeMap<Ref, Vec<String>> = BTreeMap::new();
        for erreur in &resultats.erreurs {
            erreurs
                .entry(erreur.reference.clone())
                .or_default()
                .push(format!("erreur {} : {}", erreur.code, erreur.ligne));
        }
        let nb_sorties = resultats.sorties.len();
        let nb_erreurs = resultats.erreurs.len();
        self.sorties_run = sorties;
        self.erreurs_run = erreurs;
        if nb_erreurs == 0 {
            signaler(
                message,
                format!("Run terminé : {nb_sorties} sortie(s)."),
                false,
            );
        } else {
            signaler(
                message,
                format!("Run terminé : {nb_sorties} sortie(s), {nb_erreurs} erreur(s)."),
                true,
            );
        }
    }

    /// Annule la dernière transaction (Ctrl+Z, cdc §3) : ses entrées
    /// quittent le journal pour la pile d'annulation ; l'état de
    /// l'éditeur est réconcilié avec le modèle rejoué.
    pub fn annuler(&mut self, message: &mut Option<Message>) {
        match self.projet.annuler() {
            Ok(true) => self.reconcilier(),
            Ok(false) => {}
            Err(erreur) => signaler(message, erreur.to_string(), true),
        }
    }

    /// Rétablit la dernière transaction annulée (Ctrl+Y, cdc §3).
    pub fn retablir(&mut self, message: &mut Option<Message>) {
        match self.projet.retablir() {
            Ok(true) => self.reconcilier(),
            Ok(false) => {}
            Err(erreur) => signaler(message, erreur.to_string(), true),
        }
    }

    /// Réconcilie l'état de l'éditeur avec le modèle après un retour
    /// dans l'historique : sélection et pile de navigation ne gardent
    /// que des objets vivants, un tracé de câble abandonné si son
    /// point de départ a disparu.
    fn reconcilier(&mut self) {
        let vivant = |reference: &Ref| self.projet.modele.objet_vivant(reference).is_some();
        if self
            .selection
            .as_ref()
            .is_some_and(|selection| !vivant(selection))
        {
            self.selection = None;
        }
        self.pile.retain(vivant);
        if self
            .trace
            .as_ref()
            .is_some_and(|trace| !vivant(&trace.depart))
        {
            self.trace = None;
        }
        self.tampons_points.retain(|point, _| vivant(point));
    }

    fn appliquer(&mut self, transaction: Transaction, message: &mut Option<Message>) {
        if let Err(erreur) = self.projet.appliquer(transaction) {
            signaler(message, erreur.to_string(), true);
        }
    }
}

impl eframe::App for Application {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.afficher(ui);
    }
}

impl Application {
    /// Nouvelle application, au choix du projet.
    pub fn nouveau() -> Self {
        let auteur = std::env::var("USER")
            .or_else(|_| std::env::var("USERNAME"))
            .unwrap_or_else(|_| "utilisateur".to_string());
        Self {
            ecran: Ecran::ChoixProjet,
            auteur,
            message: None,
            recents: ProjetsRecents::par_defaut(),
        }
    }

    /// Trame complète de l'application.
    pub fn afficher(&mut self, ui: &mut egui::Ui) {
        let Application {
            ecran,
            auteur,
            message,
            recents,
        } = self;

        match ecran {
            Ecran::ChoixProjet => afficher_choix_projet(ui, ecran, auteur, message, recents),
            Ecran::Editeur(editeur) => afficher_editeur(ui, editeur, auteur, message),
        }

        // Retour au choix du projet demandé et projet enregistré.
        let mut revenir = false;
        if let Ecran::Editeur(editeur) = &mut self.ecran {
            if std::mem::take(&mut editeur.demande_retour) && !editeur.projet.modifie {
                revenir = true;
            }
        }
        if revenir {
            self.ecran = Ecran::ChoixProjet;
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

fn afficher_choix_projet(
    ui: &mut egui::Ui,
    ecran: &mut Ecran,
    auteur: &mut String,
    message: &mut Option<Message>,
    recents: &mut ProjetsRecents,
) {
    egui::CentralPanel::default().show(ui, |ui| {
        ui.add_space(28.0);
        ui.heading("Conception fonctionnelle");
        ui.label("Un projet, tous les domaines : analyse A0, code, puis le reste.");
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.label("Auteur :");
            ui.text_edit_singleline(auteur);
        });
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            if ui.button("Nouveau projet…").clicked() {
                match demander_dossier_nouveau(auteur) {
                    Ok(Some(projet)) => {
                        recents.noter(&projet.chemin);
                        *ecran = Ecran::Editeur(Box::new(Editeur::nouveau(projet)));
                    }
                    Ok(None) => {}
                    Err(erreur) => signaler(message, erreur.to_string(), true),
                }
            }
            if ui.button("Ouvrir un projet…").clicked() {
                match demander_fichier_ouvert() {
                    Ok(Some(projet)) => {
                        recents.noter(&projet.chemin);
                        *ecran = Ecran::Editeur(Box::new(Editeur::nouveau(projet)));
                    }
                    Ok(None) => {}
                    Err(erreur) => signaler(message, erreur.to_string(), true),
                }
            }
        });
        ui.add_space(18.0);
        ui.heading("Projets récents");
        if recents.liste().is_empty() {
            ui.small("(aucun pour l'instant)");
        }
        let chemins = recents.liste().to_vec();
        for chemin in chemins {
            let nom = chemin
                .parent()
                .and_then(Path::file_name)
                .map(|nom| nom.to_string_lossy().into_owned())
                .unwrap_or_else(|| "projet".to_string());
            ui.horizontal(|ui| {
                if ui.button(format!("Ouvrir « {nom} »")).clicked() {
                    match Projet::ouvrir(&chemin) {
                        Ok(projet) => {
                            recents.noter(&projet.chemin);
                            *ecran = Ecran::Editeur(Box::new(Editeur::nouveau(projet)));
                        }
                        Err(erreur) => signaler(message, erreur.to_string(), true),
                    }
                }
                ui.small(chemin.display().to_string());
            });
        }
    });
}

fn demander_dossier_nouveau(auteur: &str) -> Result<Option<Projet>, ErreurProjet> {
    let Some(dossier) = rfd::FileDialog::new()
        .set_title("Nouveau projet — choisir un dossier")
        .pick_folder()
    else {
        return Ok(None);
    };
    Projet::nouveau(&dossier, auteur).map(Some)
}

fn demander_fichier_ouvert() -> Result<Option<Projet>, ErreurProjet> {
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
    // Ctrl+Z / Ctrl+Y : annulation et rétablissement (cdc §3) —
    // sauf si un champ de saisie a le focus (l'annulation y est
    // locale au texte).
    let saisie_active = ui.ctx().egui_wants_keyboard_input();
    if !saisie_active {
        if ui.input(|i| i.modifiers.command && !i.modifiers.shift && i.key_pressed(egui::Key::Z)) {
            editeur.annuler(message);
        }
        if ui.input(|i| {
            (i.modifiers.command && i.key_pressed(egui::Key::Y))
                || (i.modifiers.command && i.modifiers.shift && i.key_pressed(egui::Key::Z))
        }) {
            editeur.retablir(message);
        }
    }
    if ui.input(|i| i.key_pressed(egui::Key::Delete)) && editeur.selection.is_some() {
        editeur.supprimer_selection(auteur, message);
    }

    egui::Panel::top("barre").show(ui, |ui| {
        ui.horizontal(|ui| {
            if ui.button("Projets").clicked() {
                if editeur.projet.modifie {
                    signaler(
                        message,
                        "Modifications non enregistrées : Ctrl+S avant de revenir aux projets.",
                        true,
                    );
                }
                editeur.demande_retour = true;
            }
            ui.separator();
            ui.strong(format!("Projet — {}", editeur.projet.nom()));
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

    egui::Panel::left("bibliotheque")
        .default_size(220.0)
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    afficher_bibliotheque(ui, editeur, auteur, message);
                });
        });

    egui::Panel::right("panneaux")
        .default_size(340.0)
        .show(ui, |ui| {
            // L'inspecteur et le journal défilent : le panneau
            // dépasse vite la hauteur de la fenêtre.
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    afficher_inspecteur(ui, editeur, auteur, message);
                    ui.separator();
                    if editeur.journal_visible {
                        afficher_journal(ui, editeur);
                    }
                });
        });

    egui::CentralPanel::default().show(ui, |ui| {
        afficher_barre_niveaux(ui, editeur, auteur, message);
        afficher_barre_outils(ui, editeur, auteur, message);
        let elements = editeur.elements();
        let selection = editeur.selection.clone();
        let cables = editeur.cables_du_plateau();
        let points_trace = editeur.points_trace();
        let trace: Option<&[(f64, f64)]> = if editeur.trace.is_some() {
            Some(&points_trace)
        } else {
            None
        };
        // Échap : annule le tracé de câble en cours.
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            editeur.annuler_trace();
        }
        let evenements = editeur.tableau.afficher(
            ui,
            &elements,
            selection.as_ref(),
            &cables,
            trace,
            editeur.outil,
        );
        for evenement in evenements {
            editeur.traiter_evenement(evenement, auteur, message);
        }
    });
}

fn enregistrer(editeur: &mut Editeur, message: &mut Option<Message>) {
    match editeur.projet.enregistrer() {
        Ok(()) => signaler(message, "Projet enregistré.", false),
        Err(erreur) => signaler(message, erreur.to_string(), true),
    }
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
            editeur.naviguer_variante(false, auteur);
        }
        // Titre de la vue courante (+ compteur).
        let cle = format!("{}|{:?}", editeur.conteneur_courant(), active);
        if editeur.cle_titre != cle {
            editeur.cle_titre = cle;
            editeur.tampon_titre = match &active {
                Some(variante) => editeur
                    .projet
                    .modele
                    .objet_vivant(variante)
                    .and_then(|objet| objet.nom.clone())
                    .unwrap_or_default(),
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
                if !titre.is_empty() {
                    let mut transaction = Transaction::nouvelle(auteur, &editeur.projet.modele);
                    if transaction.renommer_objet(&variante, &titre).is_ok() {
                        let _ = editeur.projet.appliquer(transaction);
                    }
                }
            }
        }
        ui.label(format!("{}/{}", position + 1, variantes.len() + 1));
        if ui
            .add_enabled(position < variantes.len(), egui::Button::new("›"))
            .clicked()
        {
            editeur.naviguer_variante(true, auteur);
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
        if ui.button("+ Ajouter une bulle").clicked() {
            let index = editeur.projet.enfants_vivants(&editeur.plateau()).len();
            let position = decale_new(index);
            editeur.traiter_evenement(EvenementTableau::Creation { position }, auteur, message);
        }
        // Run : les programmes des bulles du plateau tournent dans le
        // conteneur (cdc §4.6) ; les sorties s'affichent sous les
        // bulles.
        if ui.button("Run").clicked() {
            editeur.lancer_run(message);
        }
        ui.separator();
        // Outil « point de connexion » (cdc §4.2) : un clic sur le
        // tableau place un point du sens choisi.
        if ui
            .selectable_label(
                matches!(editeur.outil, Outil::Point(SensPoint::Entree)),
                "← Point d'entrée",
            )
            .clicked()
        {
            let outil = if matches!(editeur.outil, Outil::Point(SensPoint::Entree)) {
                Outil::Selection
            } else {
                Outil::Point(SensPoint::Entree)
            };
            editeur.choisir_outil(outil);
        }
        if ui
            .selectable_label(
                matches!(editeur.outil, Outil::Point(SensPoint::Sortie)),
                "Point de sortie →",
            )
            .clicked()
        {
            let outil = if matches!(editeur.outil, Outil::Point(SensPoint::Sortie)) {
                Outil::Selection
            } else {
                Outil::Point(SensPoint::Sortie)
            };
            editeur.choisir_outil(outil);
        }
        if matches!(editeur.outil, Outil::Point(_)) {
            egui::TextEdit::singleline(&mut editeur.tampon_point_type)
                .hint_text("type (tension, integer, ...)")
                .desired_width(160.0)
                .show(ui);
            ui.label("nom :");
            egui::TextEdit::singleline(&mut editeur.tampon_point_nom)
                .hint_text("nom unique (vide = type)")
                .desired_width(140.0)
                .show(ui);
            ui.small("Cliquez le tableau pour placer le point.");
        }
        ui.separator();
        // Outil « câble » (cdc §4.3) : sortie → nœuds → entrée.
        if ui
            .selectable_label(editeur.outil == Outil::Cable, "Câble")
            .clicked()
        {
            let outil = if editeur.outil == Outil::Cable {
                Outil::Selection
            } else {
                Outil::Cable
            };
            editeur.choisir_outil(outil);
        }
        if editeur.outil == Outil::Cable {
            ui.small("Clic : sortie — clics : nœuds — clic : entrée — Échap : annuler");
        }
        // Outil « type de segment » (cdc §4.3) : droit ↔ courbé.
        if ui
            .selectable_label(editeur.outil == Outil::TypeSegment, "Type de segment")
            .clicked()
        {
            let outil = if editeur.outil == Outil::TypeSegment {
                Outil::Selection
            } else {
                Outil::TypeSegment
            };
            editeur.choisir_outil(outil);
        }
        if editeur.outil == Outil::TypeSegment {
            ui.small("Cliquez un segment de câble : droit ↔ courbé.");
        }
        ui.separator();
        ui.label(format!("Zoom : {:.0} %", editeur.tableau.zoom() * 100.0));
        if ui.button("Recadrer").clicked() {
            editeur.tableau.recadrer();
        }
        ui.separator();
        ui.small("Clic : sélectionner — double-clic : entrer (fond : créer) — glisser : déplacer");
    });
}

/// Volet bibliothèque applicative (cdc §4.5) : liste des fonctions
/// enregistrées, insertion sur le plateau courant.
fn afficher_bibliotheque(
    ui: &mut egui::Ui,
    editeur: &mut Editeur,
    auteur: &str,
    message: &mut Option<Message>,
) {
    ui.heading("Bibliothèque");
    if ui.button("Recharger").clicked() {
        editeur.recharger_bibliotheque();
    }
    ui.add_space(4.0);
    let noms = editeur.bibliotheque_noms.clone();
    if noms.is_empty() {
        ui.small("(vide — enregistrez une bulle)");
        return;
    }
    for nom in &noms {
        ui.horizontal(|ui| {
            ui.label(nom);
            if ui.button("Insérer").clicked() {
                editeur.inserer_de_bibliotheque(nom, auteur, message);
            }
        });
    }
    ui.add_space(4.0);
    ui.small("Insertion : les imports sont notés dans bibliotheque.json du projet.");
}

fn afficher_inspecteur(
    ui: &mut egui::Ui,
    editeur: &mut Editeur,
    auteur: &str,
    message: &mut Option<Message>,
) {
    let Some(reference) = editeur.selection.clone() else {
        ui.label("Aucun élément sélectionné.");
        ui.small("Cliquez une bulle du tableau pour l'éditer.");
        return;
    };
    // Un point de connexion a son propre inspecteur (cdc §4.2).
    if editeur
        .projet
        .modele
        .objet_vivant(&reference)
        .is_some_and(|objet| objet.type_objet == TypeObjet::PointConnexion)
    {
        afficher_inspecteur_point(ui, editeur, &reference, auteur, message);
        return;
    }
    // Un câble aussi (cdc §4.3).
    if editeur
        .projet
        .modele
        .objet_vivant(&reference)
        .is_some_and(|objet| objet.type_objet == TypeObjet::Cable)
    {
        afficher_inspecteur_cable(ui, editeur, &reference, auteur, message);
        return;
    }
    ui.heading("Bulle sélectionnée");
    ui.monospace(format!("{reference}"));

    // Nom.
    ui.label("Nom :");
    let reponse = egui::TextEdit::singleline(&mut editeur.tampon_nom)
        .hint_text("Nom de la bulle")
        .show(ui)
        .response;
    if reponse.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
        editeur.renommer_selection(auteur, message);
        ui.memory_mut(|memoire| memoire.request_focus(reponse.id));
    }
    if let Some(position) = editeur.projet.modele.positions.get(&reference) {
        ui.label(format!("Position : ({:.1}, {:.1})", position.0, position.1));
    }

    // Champs A0 de base (cdc §4.1).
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

    // Paramètres libres (cdc §4.1).
    ui.separator();
    ui.label("Paramètres :");
    let parametres = editeur.parametres_libres(&reference);
    if parametres.is_empty() {
        ui.small("(aucun paramètre libre)");
    }
    for (nom, _) in parametres {
        ui.horizontal(|ui| {
            // Le nom du paramètre, visible à côté de sa valeur.
            ui.monospace(&nom);
            let tampon = editeur.tampons.entry(nom.clone()).or_default();
            let reponse = egui::TextEdit::singleline(tampon)
                .desired_width(140.0)
                .show(ui)
                .response;
            if reponse.lost_focus() {
                editeur.publier_champ(&nom, auteur, message);
            }
            if ui.small_button("×").clicked() {
                editeur.supprimer_parametre(&nom, auteur, message);
            }
        });
    }
    ui.horizontal(|ui| {
        egui::TextEdit::singleline(&mut editeur.tampon_parametre_nom)
            .hint_text("nom")
            .desired_width(90.0)
            .show(ui);
        egui::TextEdit::singleline(&mut editeur.tampon_parametre_valeur)
            .hint_text("valeur")
            .desired_width(90.0)
            .show(ui);
        if ui.small_button("+ paramètre").clicked() {
            let nom = editeur.tampon_parametre_nom.clone();
            let valeur = editeur.tampon_parametre_valeur.clone();
            editeur.ajouter_parametre(&nom, &valeur, auteur, message);
        }
    });

    // Points de connexion de la bulle (cdc §4.2) : deuxième chemin de
    // création/suppression, avec l'outil du tableau.
    ui.separator();
    ui.label("Points de connexion :");
    let points = editeur.points_de(&reference);
    if points.is_empty() {
        ui.small("(aucun point)");
    }
    for (point, sens, _) in points {
        ui.horizontal(|ui| {
            ui.label(match sens {
                SensPoint::Entree => "← entrée",
                SensPoint::Sortie => "sortie →",
            });
            // Le nom du point (unique par bulle, cdc §4.2), éditable
            // à côté de son type.
            let cle_nom = format!("nom-point:{point}");
            let nom_courant = editeur.nom_du_point(&point);
            let tampon_nom = editeur.tampons.entry(cle_nom).or_default();
            if tampon_nom.is_empty() {
                tampon_nom.push_str(&nom_courant);
            }
            let reponse_nom = egui::TextEdit::singleline(tampon_nom)
                .desired_width(110.0)
                .hint_text("nom")
                .show(ui)
                .response;
            let valeur_nom = tampon_nom.clone();
            if reponse_nom.lost_focus() {
                editeur.renommer_point(&point, &valeur_nom, auteur, message);
            }
            let tampon = editeur.tampons_points.entry(point.clone()).or_default();
            let reponse = egui::TextEdit::singleline(tampon)
                .desired_width(110.0)
                .hint_text("type")
                .show(ui)
                .response;
            let valeur = tampon.clone();
            if reponse.lost_focus() {
                editeur.changer_type_point(&point, &valeur, auteur, message);
            }
            if ui.small_button("×").clicked() {
                editeur.supprimer_point(&point, auteur, message);
            }
        });
    }
    ui.horizontal(|ui| {
        egui::ComboBox::from_id_salt("sens-point")
            .selected_text(if editeur.inspecteur_point_entree {
                "← entrée"
            } else {
                "sortie →"
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut editeur.inspecteur_point_entree, true, "← entrée");
                ui.selectable_value(&mut editeur.inspecteur_point_entree, false, "sortie →");
            });
        egui::TextEdit::singleline(&mut editeur.tampon_point_type)
            .hint_text("type (tension, integer, ...)")
            .desired_width(150.0)
            .show(ui);
        egui::TextEdit::singleline(&mut editeur.tampon_point_nom)
            .hint_text("nom (vide = type)")
            .desired_width(120.0)
            .show(ui);
        if ui.small_button("+ point").clicked() {
            let sens = if editeur.inspecteur_point_entree {
                "entree"
            } else {
                "sortie"
            };
            let nom = editeur.tampon_point_nom.clone();
            let type_point = editeur.tampon_point_type.clone();
            editeur.creer_point_nomme(&reference, sens, &nom, &type_point, auteur, message);
        }
    });

    // Code bash début / fin (cdc §4.1, §4.6).
    ui.separator();
    ui.label("Code bash début :");
    let tampon_debut = editeur.tampons.entry("codeDebut".to_string()).or_default();
    let reponse = egui::TextEdit::multiline(tampon_debut)
        .desired_rows(4)
        .desired_width(f32::INFINITY)
        .font(egui::TextStyle::Monospace)
        .show(ui)
        .response;
    if reponse.lost_focus() {
        editeur.publier_champ("codeDebut", auteur, message);
    }
    ui.label("Code bash fin :");
    let tampon_fin = editeur.tampons.entry("codeFin".to_string()).or_default();
    let reponse = egui::TextEdit::multiline(tampon_fin)
        .desired_rows(4)
        .desired_width(f32::INFINITY)
        .font(egui::TextStyle::Monospace)
        .show(ui)
        .response;
    if reponse.lost_focus() {
        editeur.publier_champ("codeFin", auteur, message);
    }

    // Variables d'environnement et programmes utilitaires du Run
    // (cdc §4.6) : un bouton les affiche ; les utilitaires sont en
    // menus dépliants, une entrée cliquable par forme d'appel (copie
    // dans le presse-papiers) — pour cao-ecrire-sortie et cao-entree,
    // une entrée par point existant de la bulle sélectionnée.
    if ui.button("Variables d'exécution").clicked() {
        editeur.vars_visibles = !editeur.vars_visibles;
    }
    if editeur.vars_visibles {
        ui.label("Variables d'environnement :");
        for (variable, stockee) in VARS_EXECUTION {
            ui.horizontal(|ui| {
                ui.monospace(variable);
                ui.small(stockee);
            });
        }
        ui.small("Exposées par le Run aux programmes, dans le conteneur.");
        ui.add_space(6.0);
        ui.label("Programmes utilitaires de l'image (clic : copier) :");
        egui::CollapsingHeader::new("cao-ecrire-sortie")
            .default_open(false)
            .show(ui, |ui| {
                for (appel, description) in editeur.appels_ecrire_sortie(&reference) {
                    appel_copiable(ui, message, &appel, description);
                }
            });
        egui::CollapsingHeader::new("cao-entree")
            .default_open(false)
            .show(ui, |ui| {
                let appels = editeur.appels_entree(&reference);
                if appels.is_empty() {
                    ui.small("(aucune entrée sur cette bulle)");
                }
                for (appel, description) in appels {
                    appel_copiable(ui, message, &appel, description);
                }
            });
        egui::CollapsingHeader::new("cao-parametres")
            .default_open(false)
            .show(ui, |ui| {
                let libres = editeur.parametres_libres(&reference);
                if libres.is_empty() {
                    ui.small("(aucun paramètre libre sur cette bulle)");
                }
                for (appel, description) in editeur.appels_parametres(&reference) {
                    appel_copiable(ui, message, &appel, description);
                }
            });
        for utilitaire in &UTILITAIRES_EXECUTION {
            egui::CollapsingHeader::new(utilitaire.nom)
                .default_open(false)
                .show(ui, |ui| {
                    for (appel, description) in utilitaire.appels {
                        appel_copiable(ui, message, appel, description);
                    }
                });
        }
    }

    ui.add_space(8.0);
    if ui.button("Supprimer la bulle").clicked() {
        editeur.supprimer_selection(auteur, message);
    }
    ui.add_space(4.0);
    // Bibliothèque applicative (cdc §4.5) : la bulle sélectionnée
    // devient une fonction réutilisable dans tous les projets.
    if ui.button("Enregistrer dans la bibliothèque").clicked() {
        editeur.enregistrer_dans_bibliotheque(message);
    }
}

/// Une forme d'appel d'un utilitaire du Run (cdc §4.6) : l'appel en
/// monospace, cliquable — le clic **copie l'appel dans le
/// presse-papiers** pour le coller dans l'éditeur de code.
fn appel_copiable(
    ui: &mut egui::Ui,
    message: &mut Option<Message>,
    appel: &str,
    description: &str,
) {
    ui.horizontal(|ui| {
        if ui
            .add(egui::Button::new(egui::RichText::new(appel).monospace()).small())
            .clicked()
        {
            ui.ctx().copy_text(appel.to_string());
            signaler(
                message,
                format!("« {appel} » copié dans le presse-papiers."),
                false,
            );
        }
        ui.small(description);
    });
}

/// Inspecteur d'un point de connexion (cdc §4.2) : sens, type,
/// position, suppression.
fn afficher_inspecteur_point(
    ui: &mut egui::Ui,
    editeur: &mut Editeur,
    reference: &Ref,
    auteur: &str,
    message: &mut Option<Message>,
) {
    ui.heading("Point de connexion");
    let sens = editeur
        .projet
        .modele
        .points_connexion
        .get(reference)
        .map(|point| point.sens.clone())
        .unwrap_or_default();
    ui.label(if sens == "sortie" {
        "sortie → (gardée à droite des entrées)"
    } else {
        "← entrée (gardée à gauche des sorties)"
    });
    ui.label("Nom :");
    let cle_nom = format!("nom-point:{reference}");
    let nom_courant = editeur.nom_du_point(reference);
    let tampon_nom = editeur.tampons.entry(cle_nom).or_default();
    if tampon_nom.is_empty() {
        tampon_nom.push_str(&nom_courant);
    }
    let reponse_nom = egui::TextEdit::singleline(tampon_nom)
        .hint_text("nom unique dans la bulle")
        .show(ui)
        .response;
    if reponse_nom.lost_focus() {
        let valeur = tampon_nom.clone();
        editeur.renommer_point(reference, &valeur, auteur, message);
    }
    ui.label("Type :");
    let tampon = editeur.tampons.entry("typePoint".to_string()).or_default();
    let reponse = egui::TextEdit::singleline(tampon)
        .hint_text("type (tension, integer, ...)")
        .show(ui)
        .response;
    if reponse.lost_focus() {
        let valeur = tampon.clone();
        editeur.changer_type_point(reference, &valeur, auteur, message);
    }
    if let Some(position) = editeur.projet.modele.positions.get(reference) {
        ui.label(format!("Position : ({:.1}, {:.1})", position.0, position.1));
    }
    ui.add_space(8.0);
    if ui.button("Supprimer le point").clicked() {
        editeur.supprimer_point(reference, auteur, message);
    }
}

/// Inspecteur d'un câble (cdc §4.3) : extrémités, nœuds, suppression.
fn afficher_inspecteur_cable(
    ui: &mut egui::Ui,
    editeur: &mut Editeur,
    reference: &Ref,
    auteur: &str,
    message: &mut Option<Message>,
) {
    ui.heading("Câble");
    let Some(cable) = editeur.projet.modele.cables.get(reference).cloned() else {
        return;
    };
    ui.label(format!(
        "sortie « {} » → entrée « {} »",
        editeur.nom_du_point(&cable.sortie),
        editeur.nom_du_point(&cable.entree)
    ));
    ui.label(format!("{} nœud(s) intermédiaire(s)", cable.noeuds.len()));
    ui.small("Outil « Type de segment » : cliquez un segment pour basculer droit ↔ courbé.");
    ui.add_space(8.0);
    if ui.button("Supprimer le câble").clicked() {
        editeur.supprimer_point(reference, auteur, message);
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
