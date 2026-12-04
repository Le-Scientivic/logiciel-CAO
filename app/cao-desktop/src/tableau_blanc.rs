//! Composant tableau blanc : canevas réutilisable avec pan/zoom,
//! sélection, déplacement d'éléments et flèches typées.
//!
//! Le composant est volontairement générique : il affiche des éléments
//! positionnés et des flèches entre eux, et produit des
//! [`EvenementTableau`] ; les éditeurs (A0, schéma cinématique...)
//! traduisent ces événements en transactions du cœur. Aucune règle
//! métier ici.

use cao_model::Ref;
use egui::{Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use std::collections::HashMap;

/// Pas de la grille, en unités monde.
const PAS_GRILLE: f32 = 50.0;
/// Épaisseur de tolérance du clic sur une flèche, en unités monde.
const TOLERANCE_FLECHE: f32 = 12.0;

/// Le corps d'un élément affiché.
pub enum CorpsElement {
    /// Carte simple : titre + sous-titre.
    Carte {
        /// Titre principal.
        titre: String,
        /// Ligne secondaire.
        sous_titre: String,
    },
    /// Bulle A0 (cdc §4.1) : contraintes au-dessus, action au centre,
    /// élément réalisateur en bas.
    BulleA0 {
        /// Contraintes non vides, dans l'ordre d'affichage.
        contraintes: Vec<String>,
        /// La fonction réalisée.
        action: String,
        /// L'élément qui réalise la fonction.
        realisateur: String,
    },
}

impl CorpsElement {
    /// La taille de l'élément, en unités monde.
    fn taille(&self) -> Vec2 {
        match self {
            Self::Carte { .. } => Vec2::new(180.0, 64.0),
            Self::BulleA0 { .. } => Vec2::new(240.0, 150.0),
        }
    }
}

/// Un élément à afficher sur le tableau.
pub struct ElementAffiche {
    /// Référence de l'objet du modèle.
    pub reference: Ref,
    /// Position du centre, en unités monde.
    pub position: (f64, f64),
    /// Le corps de l'élément.
    pub corps: CorpsElement,
}

/// Une flèche (flux) à afficher entre deux éléments.
pub struct FlecheAffichee {
    /// Référence de la flèche.
    pub reference: Ref,
    /// Référence de l'élément source.
    pub source: Ref,
    /// Référence de l'élément cible.
    pub cible: Ref,
    /// Position du centre de la source, en unités monde.
    pub position_source: (f64, f64),
    /// Position du centre de la cible, en unités monde.
    pub position_cible: (f64, f64),
    /// Type du flux (sert d'étiquette).
    pub type_flux: String,
}

/// Événements produits par le tableau, à traduire en actions.
#[derive(Debug, Clone)]
pub enum EvenementTableau {
    /// L'élément (ou la flèche) a été cliqué (sélection).
    Selection(Ref),
    /// Clic sur une zone vide (désélection).
    Deselection,
    /// Fin de déplacement d'un élément : nouvelle position monde.
    Deplacement {
        /// Élément déplacé.
        reference: Ref,
        /// Nouvelle position du centre.
        position: (f64, f64),
    },
    /// Double-clic sur une zone vide : créer un élément à cette position.
    Creation {
        /// Position du centre du nouvel élément.
        position: (f64, f64),
    },
    /// Double-clic sur un élément (entrer dedans).
    Ouverture(Ref),
}

/// État du tableau blanc (pan/zoom persistants entre les trames).
pub struct TableauBlanc {
    pan: Vec2,
    zoom: f32,
    interaction: Interaction,
}

#[derive(Default)]
enum Interaction {
    #[default]
    Aucune,
    Pan {
        origine: Pos2,
        pan_initial: Vec2,
    },
    Deplacement {
        reference: Ref,
        origine: Pos2,
        position_initiale: (f64, f64),
    },
}

impl Default for TableauBlanc {
    fn default() -> Self {
        Self::nouveau()
    }
}

impl TableauBlanc {
    /// Un tableau blanc recentré, zoom 100 %.
    pub fn nouveau() -> Self {
        Self {
            pan: Vec2::ZERO,
            zoom: 1.0,
            interaction: Interaction::Aucune,
        }
    }

    /// Le zoom courant (1.0 = 100 %).
    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    /// Recentre la vue (pan nul, zoom 100 %).
    pub fn recadrer(&mut self) {
        self.pan = Vec2::ZERO;
        self.zoom = 1.0;
        self.interaction = Interaction::Aucune;
    }

    /// Affiche le tableau et retourne les événements de la trame.
    pub fn afficher(
        &mut self,
        ui: &mut egui::Ui,
        elements: &[ElementAffiche],
        fleches: &[FlecheAffichee],
        selection: Option<&Ref>,
    ) -> Vec<EvenementTableau> {
        let (reponse, peintre) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        peintre.rect_filled(
            reponse.rect,
            CornerRadius::ZERO,
            Color32::from_rgb(30, 32, 38),
        );
        self.dessiner_grille(&peintre, reponse.rect);

        let mut evenements = Vec::new();
        let pointeur = reponse.interact_pointer_pos();

        // Zoom molette, centré sur le pointeur.
        if reponse.hovered() {
            let molette = ui.input(|i| i.smooth_scroll_delta.y);
            if molette != 0.0 {
                if let Some(point) = pointeur {
                    self.zoomer(point, molette);
                }
            }
        }

        // Flèches sous les éléments.
        let tailles: HashMap<Ref, Vec2> = elements
            .iter()
            .map(|element| (element.reference.clone(), element.corps.taille()))
            .collect();
        for fleche in fleches {
            self.dessiner_fleche(
                &peintre,
                fleche,
                &tailles,
                selection == Some(&fleche.reference),
            );
        }

        // Éléments (avec aperçu de déplacement en cours).
        for element in elements {
            let apercu = match (&self.interaction, pointeur) {
                (
                    Interaction::Deplacement {
                        reference,
                        origine,
                        position_initiale,
                    },
                    Some(pointeur),
                ) if reference == &element.reference => {
                    let delta = (pointeur - *origine) / self.zoom;
                    Vec2::new(
                        position_initiale.0 as f32 + delta.x,
                        position_initiale.1 as f32 + delta.y,
                    )
                }
                _ => Vec2::new(element.position.0 as f32, element.position.1 as f32),
            };
            let centre = self.monde_vers_ecran(apercu);
            self.dessiner_element(
                &peintre,
                &element.corps,
                centre,
                selection == Some(&element.reference),
            );
        }

        // Interactions pointeur.
        if let Some(pointeur) = pointeur {
            let monde = self.ecran_vers_monde(pointeur.to_vec2());
            let vise = element_a(monde, elements);
            let vise_fleche = if vise.is_none() {
                fleche_a(monde, fleches)
            } else {
                None
            };

            if reponse.drag_started() {
                self.interaction = match vise {
                    Some((element, _)) => Interaction::Deplacement {
                        reference: element.reference.clone(),
                        origine: pointeur,
                        position_initiale: element.position,
                    },
                    None => Interaction::Pan {
                        origine: pointeur,
                        pan_initial: self.pan,
                    },
                };
            }
            if reponse.dragged() {
                if let Interaction::Pan {
                    origine,
                    pan_initial,
                } = &self.interaction
                {
                    self.pan = *pan_initial + (pointeur - *origine);
                }
            }
            if reponse.drag_stopped() {
                if let Interaction::Deplacement {
                    reference,
                    origine,
                    position_initiale,
                } = &self.interaction
                {
                    let delta = (pointeur - *origine) / self.zoom;
                    evenements.push(EvenementTableau::Deplacement {
                        reference: reference.clone(),
                        position: (
                            position_initiale.0 + delta.x as f64,
                            position_initiale.1 + delta.y as f64,
                        ),
                    });
                }
                self.interaction = Interaction::Aucune;
            }
            if reponse.clicked() {
                if let Some((element, _)) = vise {
                    evenements.push(EvenementTableau::Selection(element.reference.clone()));
                } else if let Some(fleche) = vise_fleche {
                    evenements.push(EvenementTableau::Selection(fleche.reference.clone()));
                } else {
                    evenements.push(EvenementTableau::Deselection);
                }
            }
            if reponse.double_clicked() {
                if let Some((element, _)) = vise {
                    evenements.push(EvenementTableau::Ouverture(element.reference.clone()));
                } else if vise_fleche.is_none() {
                    evenements.push(EvenementTableau::Creation {
                        position: (monde.x as f64, monde.y as f64),
                    });
                }
            }
        }

        evenements
    }

    fn zoomer(&mut self, pointeur: Pos2, molette: f32) {
        let monde = self.ecran_vers_monde(pointeur.to_vec2());
        self.zoom = (self.zoom * (1.0 + molette / 600.0)).clamp(0.15, 6.0);
        self.pan = pointeur.to_vec2() - monde * self.zoom;
    }

    fn ecran_vers_monde(&self, point: Vec2) -> Vec2 {
        (point - self.pan) / self.zoom
    }

    fn monde_vers_ecran(&self, monde: Vec2) -> Pos2 {
        Pos2::new(
            monde.x * self.zoom + self.pan.x,
            monde.y * self.zoom + self.pan.y,
        )
    }

    fn dessiner_grille(&self, peintre: &egui::Painter, zone: Rect) {
        let couleur = Color32::from_rgb(45, 48, 56);
        let debut = self.ecran_vers_monde(zone.left_top().to_vec2());
        let fin = self.ecran_vers_monde(zone.right_bottom().to_vec2());
        let mut x = (debut.x / PAS_GRILLE).floor() * PAS_GRILLE;
        while x <= fin.x {
            let ecran = self.monde_vers_ecran(Vec2::new(x, 0.0)).x;
            peintre.line_segment(
                [
                    Pos2::new(ecran, zone.top()),
                    Pos2::new(ecran, zone.bottom()),
                ],
                Stroke::new(1.0, couleur),
            );
            x += PAS_GRILLE;
        }
        let mut y = (debut.y / PAS_GRILLE).floor() * PAS_GRILLE;
        while y <= fin.y {
            let ecran = self.monde_vers_ecran(Vec2::new(0.0, y)).y;
            peintre.line_segment(
                [
                    Pos2::new(zone.left(), ecran),
                    Pos2::new(zone.right(), ecran),
                ],
                Stroke::new(1.0, couleur),
            );
            y += PAS_GRILLE;
        }
    }

    fn dessiner_element(
        &self,
        peintre: &egui::Painter,
        corps: &CorpsElement,
        centre: Pos2,
        selectionne: bool,
    ) {
        match corps {
            CorpsElement::Carte { titre, sous_titre } => {
                let taille = corps.taille() * self.zoom;
                let rect = Rect::from_center_size(centre, taille);
                self.dessiner_cadre(peintre, rect, selectionne);
                if self.zoom >= 0.4 {
                    peintre.text(
                        centre + Vec2::new(0.0, -8.0 * self.zoom),
                        egui::Align2::CENTER_CENTER,
                        titre,
                        FontId::proportional(15.0 * self.zoom),
                        Color32::from_rgb(235, 238, 245),
                    );
                    peintre.text(
                        centre + Vec2::new(0.0, 14.0 * self.zoom),
                        egui::Align2::CENTER_CENTER,
                        sous_titre,
                        FontId::proportional(11.0 * self.zoom),
                        Color32::from_rgb(155, 165, 185),
                    );
                }
            }
            CorpsElement::BulleA0 {
                contraintes,
                action,
                realisateur,
            } => {
                let taille = corps.taille() * self.zoom;
                let rect = Rect::from_center_size(centre, taille);
                self.dessiner_cadre(peintre, rect, selectionne);
                if self.zoom < 0.35 {
                    return;
                }
                // Contraintes (au-dessus).
                let mut y = rect.top() + 14.0 * self.zoom;
                for contrainte in contraintes {
                    if contrainte.is_empty() {
                        continue;
                    }
                    peintre.text(
                        Pos2::new(rect.center().x, y),
                        egui::Align2::CENTER_CENTER,
                        contrainte,
                        FontId::proportional(10.0 * self.zoom),
                        Color32::from_rgb(170, 180, 200),
                    );
                    y += 13.0 * self.zoom;
                }
                // Séparateur au-dessus de la zone réalisateur.
                peintre.line_segment(
                    [
                        Pos2::new(rect.left() + 8.0, rect.bottom() - 30.0 * self.zoom),
                        Pos2::new(rect.right() - 8.0, rect.bottom() - 30.0 * self.zoom),
                    ],
                    Stroke::new(1.0, Color32::from_rgb(90, 98, 114)),
                );
                // Action (au centre, avec retour à la ligne).
                let action = if action.is_empty() {
                    "(action à définir)".to_string()
                } else {
                    action.clone()
                };
                let galley = peintre.layout(
                    action,
                    FontId::proportional(14.0 * self.zoom),
                    Color32::from_rgb(235, 238, 245),
                    rect.width() - 16.0,
                );
                peintre.galley(
                    Pos2::new(
                        rect.center().x - galley.size().x / 2.0,
                        rect.center().y - 14.0 * self.zoom - galley.size().y / 2.0,
                    ),
                    galley,
                    Color32::WHITE,
                );
                // Élément réalisateur (en bas).
                let realisateur = if realisateur.is_empty() {
                    "(élément à définir)".to_string()
                } else {
                    realisateur.clone()
                };
                peintre.text(
                    Pos2::new(rect.center().x, rect.bottom() - 16.0 * self.zoom),
                    egui::Align2::CENTER_CENTER,
                    realisateur,
                    FontId::proportional(11.0 * self.zoom),
                    Color32::from_rgb(140, 210, 255),
                );
            }
        }
    }

    fn dessiner_cadre(&self, peintre: &egui::Painter, rect: Rect, selectionne: bool) {
        peintre.rect_filled(rect, CornerRadius::same(6), Color32::from_rgb(52, 58, 70));
        let contour = if selectionne {
            Stroke::new(2.5, Color32::from_rgb(126, 178, 255))
        } else {
            Stroke::new(1.5, Color32::from_rgb(90, 98, 114))
        };
        peintre.rect_stroke(rect, CornerRadius::same(6), contour, StrokeKind::Inside);
    }

    fn dessiner_fleche(
        &self,
        peintre: &egui::Painter,
        fleche: &FlecheAffichee,
        tailles: &HashMap<Ref, Vec2>,
        selectionnee: bool,
    ) {
        let source = self.monde_vers_ecran(Vec2::new(
            fleche.position_source.0 as f32,
            fleche.position_source.1 as f32,
        ));
        let cible = self.monde_vers_ecran(Vec2::new(
            fleche.position_cible.0 as f32,
            fleche.position_cible.1 as f32,
        ));
        let direction = cible - source;
        if direction.length_sq() < 1.0 {
            return;
        }
        let direction = direction.normalized();
        let demi = |reference: &Ref| {
            tailles
                .get(reference)
                .map(|taille| *taille * self.zoom / 2.0)
                .unwrap_or(Vec2::splat(30.0 * self.zoom))
        };
        let demi_source = demi(&fleche.source);
        let demi_cible = demi(&fleche.cible);
        let debut = source + direction * distance_bord(demi_source, direction) + direction * 4.0;
        let fin = cible
            - direction * distance_bord(demi_cible, direction)
            - direction * (12.0 * self.zoom);

        let couleur = if selectionnee {
            Color32::from_rgb(255, 255, 255)
        } else {
            couleur_flux(&fleche.type_flux)
        };
        peintre.line_segment(
            [debut, fin],
            Stroke::new(if selectionnee { 3.0 } else { 2.0 }, couleur),
        );
        // Pointe de flèche.
        let pointe = Vec2::new(-direction.y, direction.x);
        let gauche = fin - direction * (12.0 * self.zoom) + pointe * (5.0 * self.zoom);
        let droite = fin - direction * (12.0 * self.zoom) - pointe * (5.0 * self.zoom);
        peintre.line_segment(
            [fin, Pos2::new(gauche.x, gauche.y)],
            Stroke::new(2.0, couleur),
        );
        peintre.line_segment(
            [fin, Pos2::new(droite.x, droite.y)],
            Stroke::new(2.0, couleur),
        );

        // Étiquette du type, au milieu.
        if self.zoom >= 0.4 && !fleche.type_flux.is_empty() {
            let milieu_vec = (fin.to_vec2() + debut.to_vec2()) / 2.0;
            let milieu = Pos2::new(milieu_vec.x, milieu_vec.y);
            let galley = peintre.layout(
                format!(" {} ", fleche.type_flux),
                FontId::proportional(11.0 * self.zoom),
                couleur,
                300.0,
            );
            let rect = Rect::from_center_size(milieu, galley.size() + Vec2::splat(4.0));
            peintre.rect_filled(rect, CornerRadius::same(4), Color32::from_rgb(30, 32, 38));
            peintre.galley(rect.left_top() + Vec2::splat(2.0), galley, Color32::WHITE);
        }
    }
}

/// L'élément sous un point monde, le cas échéant.
fn element_a(monde: Vec2, elements: &[ElementAffiche]) -> Option<(&ElementAffiche, Vec2)> {
    elements
        .iter()
        .find(|element| {
            let demi = element.corps.taille() / 2.0;
            (monde.x - element.position.0 as f32).abs() <= demi.x
                && (monde.y - element.position.1 as f32).abs() <= demi.y
        })
        .map(|element| (element, element.corps.taille()))
}

/// La flèche sous un point monde (distance au segment), le cas échéant.
fn fleche_a(monde: Vec2, fleches: &[FlecheAffichee]) -> Option<&FlecheAffichee> {
    fleches
        .iter()
        .filter(|fleche| {
            let source = Vec2::new(
                fleche.position_source.0 as f32,
                fleche.position_source.1 as f32,
            );
            let cible = Vec2::new(
                fleche.position_cible.0 as f32,
                fleche.position_cible.1 as f32,
            );
            distance_segment(monde, source, cible) <= TOLERANCE_FLECHE
        })
        .min_by(|a, b| {
            let da = distance_segment(
                monde,
                Vec2::new(a.position_source.0 as f32, a.position_source.1 as f32),
                Vec2::new(a.position_cible.0 as f32, a.position_cible.1 as f32),
            );
            let db = distance_segment(
                monde,
                Vec2::new(b.position_source.0 as f32, b.position_source.1 as f32),
                Vec2::new(b.position_cible.0 as f32, b.position_cible.1 as f32),
            );
            da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
        })
}

/// Distance d'un point à un segment.
fn distance_segment(point: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let longueur = ab.length_sq();
    if longueur < 1e-6 {
        return (point - a).length();
    }
    let t = ((point - a).dot(ab) / longueur).clamp(0.0, 1.0);
    (point - (a + ab * t)).length()
}

/// Distance du centre d'un rectangle à son bord, dans la direction donnée.
fn distance_bord(demi: Vec2, direction: Vec2) -> f32 {
    let mut distance = f32::INFINITY;
    if direction.x.abs() > 1e-6 {
        distance = distance.min(demi.x / direction.x.abs());
    }
    if direction.y.abs() > 1e-6 {
        distance = distance.min(demi.y / direction.y.abs());
    }
    if distance.is_finite() {
        distance
    } else {
        0.0
    }
}

/// Couleur stable d'un type de flux (hash simple sur une palette).
fn couleur_flux(type_flux: &str) -> Color32 {
    const PALETTE: [Color32; 6] = [
        Color32::from_rgb(255, 159, 67),
        Color32::from_rgb(84, 210, 255),
        Color32::from_rgb(255, 121, 198),
        Color32::from_rgb(139, 220, 120),
        Color32::from_rgb(255, 220, 100),
        Color32::from_rgb(180, 160, 255),
    ];
    let somme: u32 = type_flux.bytes().map(u32::from).sum();
    PALETTE[(somme % PALETTE.len() as u32) as usize]
}
