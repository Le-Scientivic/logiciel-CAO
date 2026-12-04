//! Application : machine à états Accueil → Mode → Éditeur, et éditeur
//! du mode Modélisation 3D (coquille de la phase 2).

use crate::modes::{Mode, MODES};
use crate::projet::{ErreurProjet, Projet, FICHIER_JOURNAL};
use crate::tableau_blanc::{ElementAffiche, EvenementTableau, TableauBlanc};
use cao_history::Transaction;
use cao_model::{Ref, TypeObjet};
use egui::Vec2;
use std::time::{Duration, Instant};

/// Message éphémère affiché en surimpression.
struct Message {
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

/// Éditeur d'un projet dans un mode donné.
pub struct Editeur {
    projet: Projet,
    mode: &'static Mode,
    selection: Option<Ref>,
    tableau: TableauBlanc,
    tampon_nom: String,
    journal_visible: bool,
    /// Demande de retour à l'accueil (traitée hors de l'emprunt).
    demande_retour: bool,
}

impl Editeur {
    fn nouveau(projet: Projet, mode: &'static Mode) -> Self {
        Self {
            projet,
            mode,
            selection: None,
            tableau: TableauBlanc::nouveau(),
            tampon_nom: String::new(),
            journal_visible: true,
            demande_retour: false,
        }
    }

    /// Les éléments du tableau blanc courant.
    fn elements(&self) -> Vec<ElementAffiche> {
        self.projet
            .enfants_vivants(&self.projet.racine)
            .into_iter()
            .map(|reference| {
                let objet = self
                    .projet
                    .modele
                    .objet_vivant(&reference)
                    .expect("les enfants vivants sont vivants");
                ElementAffiche {
                    sous_titre: etiquette_type(objet.type_objet),
                    titre: objet
                        .nom
                        .clone()
                        .unwrap_or_else(|| "(sans nom)".to_string()),
                    position: self
                        .projet
                        .modele
                        .positions
                        .get(&reference)
                        .copied()
                        .unwrap_or((0.0, 0.0)),
                    reference,
                }
            })
            .collect()
    }

    /// Traduit un événement du tableau en transactions du cœur.
    fn traiter_evenement(
        &mut self,
        evenement: EvenementTableau,
        auteur: &str,
        message: &mut Option<Message>,
    ) {
        match evenement {
            EvenementTableau::Selection(reference) => {
                self.tampon_nom = self.nom_de(&reference).unwrap_or_default();
                self.selection = Some(reference);
            }
            EvenementTableau::Deselection => self.selection = None,
            EvenementTableau::Deplacement { reference, position } => {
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
                let Ok(reference) = transaction.creer_objet(&self.projet.racine, TypeObjet::BulleA0)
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
            EvenementTableau::Ouverture(reference) => signaler(
                message,
                format!(
                    "Entrer dans {reference} : disponible avec l'éditeur A0 (phase 3 de la feuille de route)."
                ),
                false,
            ),
        }
    }

    fn nom_de(&self, reference: &Ref) -> Option<String> {
        self.projet
            .modele
            .objet_vivant(reference)
            .and_then(|objet| objet.nom.clone())
    }

    fn appliquer(&mut self, transaction: Transaction, message: &mut Option<Message>) {
        if let Err(erreur) = self.projet.appliquer(transaction) {
            signaler(message, erreur.to_string(), true);
        }
    }

    fn renommer_selection(&mut self, auteur: &str, message: &mut Option<Message>) {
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

    fn supprimer_selection(&mut self, auteur: &str, message: &mut Option<Message>) {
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
}

fn etiquette_type(type_objet: TypeObjet) -> String {
    match type_objet {
        TypeObjet::Conteneur => "conteneur".to_string(),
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
        .default_size(300.0)
        .show(ui, |ui| {
            afficher_inspecteur(ui, editeur, auteur, message);
            ui.separator();
            if editeur.journal_visible {
                afficher_journal(ui, editeur);
            }
        });

    egui::CentralPanel::default().show(ui, |ui| {
        ui.horizontal(|ui| {
            if ui.button("+ Ajouter une bulle").clicked() {
                let index = editeur.projet.enfants_vivants(&editeur.projet.racine).len();
                let position = decale_new(index);
                editeur.traiter_evenement(EvenementTableau::Creation { position }, auteur, message);
            }
            ui.separator();
            ui.label(format!("Zoom : {:.0} %", editeur.tableau.zoom() * 100.0));
            if ui.button("Recadrer").clicked() {
                editeur.tableau.recadrer();
            }
            ui.separator();
            ui.small(
                "Molette : zoom — glisser le fond : déplacer la vue — glisser un élément : le déplacer — double-clic sur le fond : créer une bulle",
            );
        });
        let elements = editeur.elements();
        let selection = editeur.selection.clone();
        let evenements = editeur.tableau.afficher(ui, &elements, selection.as_ref());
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
    if let Some(objet) = editeur.projet.modele.objet_vivant(&reference) {
        ui.label(etiquette_type(objet.type_objet));
    }
    if let Some(position) = editeur.projet.modele.positions.get(&reference) {
        ui.label(format!("Position : ({:.1}, {:.1})", position.0, position.1));
    }
    ui.add_space(6.0);
    let reponse = egui::TextEdit::singleline(&mut editeur.tampon_nom)
        .hint_text("Nom de l'élément")
        .show(ui)
        .response;
    if reponse.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
        editeur.renommer_selection(auteur, message);
        ui.memory_mut(|memoire| memoire.request_focus(reponse.id));
    }
    ui.add_space(6.0);
    if ui.button("Supprimer l'élément").clicked() {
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
    const ESPACEMENT_X: f64 = 200.0;
    const ESPACEMENT_Y: f64 = 130.0;
    const PAR_RANGEE: usize = 5;
    (
        (index % PAR_RANGEE) as f64 * ESPACEMENT_X - 400.0,
        (index / PAR_RANGEE) as f64 * ESPACEMENT_Y - 130.0,
    )
}
