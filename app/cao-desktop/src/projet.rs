//! Gestion de projet : création, ouverture, enregistrement, édition.
//!
//! Toute manipulation du journal et du modèle passe par [`Projet`] :
//! l'interface ne construit jamais d'entrée de journal elle-même, elle
//! passe des [`Transaction`]s du cœur.

use cao_history::{
    compacter, rejouer, ErreurRejeu, ErreurTransaction, Modele, ResultatCompaction, Transaction,
};
use cao_journal::Journal;
use cao_model::{Ref, TypeObjet};
use std::path::{Path, PathBuf};

/// Nom du fichier journal dans un dossier projet.
pub const FICHIER_JOURNAL: &str = "projet.fmlog";

/// Erreur de gestion de projet.
#[derive(Debug, thiserror::Error)]
pub enum ErreurProjet {
    /// Erreur de lecture ou d'écriture du fichier.
    #[error("{0}")]
    Io(#[from] std::io::Error),
    /// Le fichier n'est pas du fmlog valide.
    #[error("journal illisible : {0}")]
    Analyse(#[from] cao_journal::ErreurAnalyse),
    /// Le journal ne se rejoue pas.
    #[error("journal invalide : {0}")]
    Rejeu(#[from] ErreurRejeu),
    /// Aucun conteneur de premier niveau dans le journal.
    #[error("le projet n'a pas de conteneur racine")]
    SansRacine,
    /// Une transaction a été refusée par le cœur.
    #[error("action refusée : {0}")]
    Transaction(#[from] ErreurTransaction),
    /// Le dossier contient déjà un projet.
    #[error("un projet existe déjà dans ce dossier ({FICHIER_JOURNAL})")]
    DejaExistant,
}

/// Projet ouvert : fichier journal, modèle reconstitué, état modifié.
#[derive(Debug)]
pub struct Projet {
    /// Chemin du fichier journal (`projet.fmlog`).
    pub chemin: PathBuf,
    /// Journal complet des actions.
    pub journal: Journal,
    /// Modèle reconstitué par rejeu du journal.
    pub modele: Modele,
    /// Conteneur racine du projet (tableau blanc de premier niveau).
    pub racine: Ref,
    /// Des modifications non enregistrées existent.
    pub modifie: bool,
}

impl Projet {
    /// Crée un projet neuf dans un dossier existant et l'écrit sur disque.
    pub fn nouveau(dossier: &Path, auteur: &str) -> Result<Self, ErreurProjet> {
        let chemin = dossier.join(FICHIER_JOURNAL);
        if chemin.exists() {
            return Err(ErreurProjet::DejaExistant);
        }
        let journal = Journal {
            version: 1,
            marque_convergence: None,
            entrees: Vec::new(),
        };
        let mut projet = Self {
            chemin,
            journal,
            modele: Modele::default(),
            racine: Ref::racine(),
            modifie: false,
        };
        let mut transaction = Transaction::nouvelle(auteur, &projet.modele);
        transaction.creer_objet(&Ref::racine(), TypeObjet::Conteneur)?;
        projet.appliquer(transaction)?;
        projet.enregistrer()?;
        Ok(projet)
    }

    /// Ouvre un projet depuis son fichier journal.
    pub fn ouvrir(chemin: &Path) -> Result<Self, ErreurProjet> {
        let texte = std::fs::read_to_string(chemin)?;
        let journal = Journal::analyser(&texte)?;
        let mut projet = Self {
            chemin: chemin.to_path_buf(),
            journal,
            modele: Modele::default(),
            racine: Ref::racine(),
            modifie: false,
        };
        projet.rafraichir()?;
        Ok(projet)
    }

    /// Écrit le journal sur disque.
    pub fn enregistrer(&mut self) -> Result<(), ErreurProjet> {
        if let Some(dossier) = self.chemin.parent() {
            std::fs::create_dir_all(dossier)?;
        }
        std::fs::write(&self.chemin, self.journal.serialiser())?;
        self.modifie = false;
        Ok(())
    }

    /// Applique une transaction : les entrées vont dans le journal, le
    /// modèle est revalidé par rejeu.
    pub fn appliquer(&mut self, transaction: Transaction) -> Result<(), ErreurProjet> {
        let entrees = transaction.entrees();
        if entrees.is_empty() {
            return Ok(());
        }
        self.journal.entrees.extend(entrees);
        self.rafraichir()?;
        self.modifie = true;
        Ok(())
    }

    /// Compacte le journal (cdc §3.4) : le journal compacté remplace
    /// l'actuel, la marque de convergence est posée.
    pub fn compacter(&mut self, auteur: &str) -> Result<ResultatCompaction, ErreurProjet> {
        let estampille = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        let resultat = compacter(&self.journal, auteur, &estampille)?;
        self.journal = resultat.journal.clone();
        self.rafraichir()?;
        self.modifie = true;
        Ok(resultat)
    }

    /// Rejoue le journal et retrouve le conteneur racine.
    fn rafraichir(&mut self) -> Result<(), ErreurProjet> {
        self.modele = rejouer(&self.journal)?;
        let racine = self
            .modele
            .objets
            .values()
            .find(|objet| {
                !objet.supprime
                    && objet.parent.is_none()
                    && objet.type_objet == TypeObjet::Conteneur
            })
            .map(|objet| objet.id.clone())
            .ok_or(ErreurProjet::SansRacine)?;
        self.racine = racine;
        Ok(())
    }

    /// Les enfants vivants d'un conteneur, dans l'ordre du journal.
    pub fn enfants_vivants(&self, conteneur: &Ref) -> Vec<Ref> {
        self.modele
            .enfants
            .get(conteneur)
            .map(|liste| {
                liste
                    .iter()
                    .filter(|reference| self.modele.objet_vivant(reference).is_some())
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Le conteneur parent d'un objet vivant, le cas échéant.
    pub fn parent_de(&self, reference: &Ref) -> Option<Ref> {
        self.modele
            .objets
            .get(reference)
            .filter(|objet| !objet.supprime)
            .and_then(|objet| objet.parent.clone())
    }

    /// Le nom du projet (nom du dossier).
    pub fn nom(&self) -> String {
        self.chemin
            .parent()
            .and_then(Path::file_name)
            .map(|nom| nom.to_string_lossy().into_owned())
            .unwrap_or_else(|| "projet".to_string())
    }
}
