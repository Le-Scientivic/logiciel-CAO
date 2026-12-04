//! Composant tableau blanc : canevas réutilisable avec pan/zoom,
//! sélection et déplacement d'éléments.
//!
//! Le composant est volontairement générique : il affiche des éléments
//! rectangulaires positionnés et produit des [`EvenementTableau`] ; les
//! éditeurs (A0, schéma cinématique...) traduisent ces événements en
//! transactions du cœur. Aucune règle métier ici.

use cao_model::Ref;
use egui::{Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};

/// Taille d'un élément, en unités monde.
const TAILLE: Vec2 = Vec2::new(160.0, 64.0);
/// Pas de la grille, en unités monde.
const PAS_GRILLE: f32 = 50.0;

/// Un élément à afficher sur le tableau.
pub struct ElementAffiche {
    /// Référence de l'objet du modèle.
    pub reference: Ref,
    /// Titre principal (nom de l'objet).
    pub titre: String,
    /// Ligne secondaire (type, par exemple).
    pub sous_titre: String,
    /// Position du centre, en unités monde.
    pub position: (f64, f64),
}

/// Événements produits par le tableau, à traduire en actions.
#[derive(Debug, Clone)]
pub enum EvenementTableau {
    /// L'élément a été cliqué (sélection).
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
    /// Double-clic sur un élément (entrer dedans, phase 3).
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
                element,
                centre,
                selection == Some(&element.reference),
            );
        }

        // Interactions pointeur.
        if let Some(pointeur) = pointeur {
            let monde = self.ecran_vers_monde(pointeur.to_vec2());
            let vise = element_a(monde, elements);

            if reponse.drag_started() {
                self.interaction = match vise {
                    Some(element) => Interaction::Deplacement {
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
                match vise {
                    Some(element) => {
                        evenements.push(EvenementTableau::Selection(element.reference.clone()))
                    }
                    None => evenements.push(EvenementTableau::Deselection),
                }
            }
            if reponse.double_clicked() {
                match vise {
                    Some(element) => {
                        evenements.push(EvenementTableau::Ouverture(element.reference.clone()))
                    }
                    None => evenements.push(EvenementTableau::Creation {
                        position: (monde.x as f64, monde.y as f64),
                    }),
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
        element: &ElementAffiche,
        centre: Pos2,
        selectionne: bool,
    ) {
        let taille = TAILLE * self.zoom;
        let rect = Rect::from_center_size(centre, taille);
        peintre.rect_filled(rect, CornerRadius::same(6), Color32::from_rgb(52, 58, 70));
        let contour = if selectionne {
            Stroke::new(2.5, Color32::from_rgb(126, 178, 255))
        } else {
            Stroke::new(1.5, Color32::from_rgb(90, 98, 114))
        };
        peintre.rect_stroke(rect, CornerRadius::same(6), contour, StrokeKind::Inside);

        // Les textes disparaissent quand on dézoome trop.
        if self.zoom < 0.4 {
            return;
        }
        peintre.text(
            centre + Vec2::new(0.0, -8.0 * self.zoom),
            egui::Align2::CENTER_CENTER,
            &element.titre,
            FontId::proportional(15.0 * self.zoom),
            Color32::from_rgb(235, 238, 245),
        );
        peintre.text(
            centre + Vec2::new(0.0, 14.0 * self.zoom),
            egui::Align2::CENTER_CENTER,
            &element.sous_titre,
            FontId::proportional(11.0 * self.zoom),
            Color32::from_rgb(155, 165, 185),
        );
    }
}

/// L'élément sous un point monde, le cas échéant.
fn element_a(monde: Vec2, elements: &[ElementAffiche]) -> Option<&ElementAffiche> {
    elements.iter().find(|element| {
        (monde.x - element.position.0 as f32).abs() <= TAILLE.x * 0.5
            && (monde.y - element.position.1 as f32).abs() <= TAILLE.y * 0.5
    })
}
