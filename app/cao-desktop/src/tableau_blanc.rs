//! Composant tableau blanc : canevas réutilisable avec pan/zoom,
//! sélection, déplacement d'éléments.
//!
//! Le composant est volontairement générique : il affiche des éléments
//! positionnés et produit des [`EvenementTableau`] ; les éditeurs
//! traduisent ces événements en transactions du cœur. Aucune règle
//! métier ici.

use cao_model::Ref;
use egui::{Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};

/// Pas de la grille, en unités monde.
const PAS_GRILLE: f32 = 50.0;

/// Le corps d'un élément affiché.
pub enum CorpsElement {
    /// Bulle A0 (cdc §4.1) : contraintes au-dessus, action au centre,
    /// indicateur de code bash en bas.
    BulleA0 {
        /// Contraintes non vides, dans l'ordre d'affichage.
        contraintes: Vec<String>,
        /// La fonction réalisée.
        action: String,
        /// La bulle porte du code bash (début ou fin).
        a_code: bool,
    },
    /// Point de connexion (cdc §4.2) : entrée (flèche entrante, à
    /// gauche sur le plateau) ou sortie (flèche sortante, à droite).
    Point {
        /// Le sens du point.
        sens: SensPoint,
        /// L'étiquette du type (`tension`, `integer`, ...).
        type_point: String,
    },
}

impl CorpsElement {
    /// La taille de l'élément, en unités monde.
    fn taille(&self) -> Vec2 {
        match self {
            Self::BulleA0 { .. } => Vec2::new(240.0, 150.0),
            Self::Point { .. } => Vec2::new(110.0, 40.0),
        }
    }
}

/// Sens d'un point de connexion : entrée (à gauche) ou sortie (à droite).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SensPoint {
    /// Entrée du plateau, gardée à gauche des sorties.
    Entree,
    /// Sortie du plateau, gardée à droite des entrées.
    Sortie,
}

/// Un point de connexion d'une bulle, affiché sur son bord quand la
/// bulle est regardée depuis l'extérieur (cdc §4.2).
pub struct PointBord {
    /// Référence du point dans le modèle.
    pub reference: Ref,
    /// Le sens du point.
    pub sens: SensPoint,
    /// L'étiquette du type (`tension`, `integer`, ...).
    pub type_point: String,
}

/// Un élément à afficher sur le tableau.
pub struct ElementAffiche {
    /// Référence de l'objet du modèle.
    pub reference: Ref,
    /// Position du centre, en unités monde.
    pub position: (f64, f64),
    /// Le corps de l'élément.
    pub corps: CorpsElement,
    /// Les points de connexion de la bulle, en pastilles sur ses bords
    /// (cdc §4.2) ; vide pour un point de connexion.
    pub points: Vec<PointBord>,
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
    /// Clic de l'outil « point de connexion » : créer un point à cette
    /// position, dans le conteneur regardé (cdc §4.2).
    CreationPoint {
        /// Position du centre du nouveau point.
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
    /// Zone occupée à la dernière trame (le pan/zoom est relatif à elle).
    zone: Rect,
    /// Recadrage demandé, appliqué à la prochaine trame (la zone n'est
    /// connue qu'au moment de l'affichage).
    a_recadrer: bool,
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
            zone: Rect::ZERO,
            a_recadrer: true,
        }
    }

    /// Le zoom courant (1.0 = 100 %).
    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    /// Demande un recadrage sur le contenu (appliqué à la prochaine
    /// trame, quand la zone d'affichage est connue).
    pub fn recadrer(&mut self) {
        self.a_recadrer = true;
    }

    /// Affiche le tableau et retourne les événements de la trame.
    /// `outil_point` : sens du point à placer, `None` = outil sélection.
    pub fn afficher(
        &mut self,
        ui: &mut egui::Ui,
        elements: &[ElementAffiche],
        selection: Option<&Ref>,
        outil_point: Option<SensPoint>,
    ) -> Vec<EvenementTableau> {
        let (reponse, peintre) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        self.zone = reponse.rect;
        if self.a_recadrer {
            self.cadrer(elements);
            self.a_recadrer = false;
        }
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
            let position = (monde.x as f64, monde.y as f64);

            // Outil « point de connexion » : chaque clic place un point.
            if outil_point.is_some() {
                if reponse.clicked() || reponse.double_clicked() {
                    evenements.push(EvenementTableau::CreationPoint { position });
                }
                return evenements;
            }

            let vise = element_a(monde, elements);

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
                match vise {
                    Some((element, _)) => {
                        evenements.push(EvenementTableau::Selection(element.reference.clone()))
                    }
                    None => evenements.push(EvenementTableau::Deselection),
                }
            }
            if reponse.double_clicked() {
                match vise {
                    Some((element, _)) => {
                        evenements.push(EvenementTableau::Ouverture(element.reference.clone()))
                    }
                    None => evenements.push(EvenementTableau::Creation { position }),
                }
            }
        }

        evenements
    }

    /// Ajuste pan et zoom pour que le contenu tienne dans la zone
    /// (marge de 25 %), ou centre l'origine si le plateau est vide.
    fn cadrer(&mut self, elements: &[ElementAffiche]) {
        let centre_zone = self.zone.size() / 2.0;
        if elements.is_empty() {
            self.zoom = 1.0;
            self.pan = centre_zone;
            return;
        }
        let mut min = Vec2::new(f32::MAX, f32::MAX);
        let mut max = Vec2::new(f32::MIN, f32::MIN);
        for element in elements {
            let demi = element.corps.taille() / 2.0;
            let position = Vec2::new(element.position.0 as f32, element.position.1 as f32);
            min = min.min(position - demi);
            max = max.max(position + demi);
        }
        let centre_contenu = (min + max) / 2.0;
        let taille_contenu = (max - min).max(Vec2::splat(1.0));
        let zoom_x = self.zone.width() / (taille_contenu.x * 1.25);
        let zoom_y = self.zone.height() / (taille_contenu.y * 1.25);
        self.zoom = zoom_x.min(zoom_y).clamp(0.15, 1.5);
        self.pan = centre_zone - centre_contenu * self.zoom;
    }

    fn zoomer(&mut self, pointeur: Pos2, molette: f32) {
        let monde = self.ecran_vers_monde(pointeur.to_vec2());
        self.zoom = (self.zoom * (1.0 + molette / 600.0)).clamp(0.15, 6.0);
        self.pan = pointeur.to_vec2() - self.zone.left_top().to_vec2() - monde * self.zoom;
    }

    fn ecran_vers_monde(&self, point: Vec2) -> Vec2 {
        (point - self.zone.left_top().to_vec2() - self.pan) / self.zoom
    }

    fn monde_vers_ecran(&self, monde: Vec2) -> Pos2 {
        let local = monde * self.zoom + self.pan;
        Pos2::new(self.zone.left() + local.x, self.zone.top() + local.y)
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
        let corps = &element.corps;
        match corps {
            CorpsElement::BulleA0 {
                contraintes,
                action,
                a_code,
            } => {
                let taille = corps.taille() * self.zoom;
                let rect = Rect::from_center_size(centre, taille);
                self.dessiner_cadre(peintre, rect, selectionne);
                // Les points de la bulle, en pastilles sur ses bords
                // quand on la regarde depuis l'extérieur (cdc §4.2).
                self.dessiner_pastilles(peintre, &element.points, rect);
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
                        rect.center().y - 12.0 * self.zoom - galley.size().y / 2.0,
                    ),
                    galley,
                    Color32::WHITE,
                );
                // Indicateur de code bash (en bas à droite, discret).
                if *a_code {
                    peintre.text(
                        Pos2::new(
                            rect.right() - 10.0 * self.zoom,
                            rect.bottom() - 10.0 * self.zoom,
                        ),
                        egui::Align2::RIGHT_BOTTOM,
                        "bash",
                        FontId::proportional(9.0 * self.zoom),
                        Color32::from_rgb(140, 210, 255),
                    );
                }
            }
            CorpsElement::Point { sens, type_point } => {
                let taille = corps.taille() * self.zoom;
                let rect = Rect::from_center_size(centre, taille);
                let couleur = match sens {
                    SensPoint::Entree => Color32::from_rgb(120, 88, 40),
                    SensPoint::Sortie => Color32::from_rgb(38, 84, 48),
                };
                peintre.rect_filled(rect, CornerRadius::same(12), couleur);
                let contour = if selectionne {
                    Stroke::new(2.5, Color32::from_rgb(126, 178, 255))
                } else {
                    Stroke::new(
                        1.5,
                        match sens {
                            SensPoint::Entree => Color32::from_rgb(255, 190, 100),
                            SensPoint::Sortie => Color32::from_rgb(140, 220, 160),
                        },
                    )
                };
                peintre.rect_stroke(rect, CornerRadius::same(12), contour, StrokeKind::Inside);
                if self.zoom < 0.35 {
                    return;
                }
                let texte = if type_point.is_empty() {
                    "(type)".to_string()
                } else {
                    type_point.clone()
                };
                let (etiquette, fleche_gauche) = match sens {
                    SensPoint::Entree => (format!("← {texte}"), true),
                    SensPoint::Sortie => (format!("{texte} →"), false),
                };
                peintre.text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    etiquette,
                    FontId::proportional(12.0 * self.zoom),
                    if fleche_gauche {
                        Color32::from_rgb(255, 215, 160)
                    } else {
                        Color32::from_rgb(180, 240, 195)
                    },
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

    /// Dessine les pastilles d'un côté du rect : cercle collé au bord,
    /// étiquette du type vers l'extérieur.
    fn dessiner_cote_points(
        &self,
        peintre: &egui::Painter,
        points: &[&PointBord],
        rect: Rect,
        sens: SensPoint,
    ) {
        let pas = rect.height() / (points.len() + 1) as f32;
        for (index, point) in points.iter().enumerate() {
            let centre = Pos2::new(
                match sens {
                    SensPoint::Entree => rect.left(),
                    SensPoint::Sortie => rect.right(),
                },
                rect.top() + pas * (index + 1) as f32,
            );
            let couleur = match sens {
                SensPoint::Entree => Color32::from_rgb(255, 190, 100),
                SensPoint::Sortie => Color32::from_rgb(140, 220, 160),
            };
            peintre.circle_filled(centre, 4.5 * self.zoom, couleur);
            if self.zoom >= 0.35 && !point.type_point.is_empty() {
                peintre.text(
                    Pos2::new(
                        match sens {
                            SensPoint::Entree => rect.left() - 8.0 * self.zoom,
                            SensPoint::Sortie => rect.right() + 8.0 * self.zoom,
                        },
                        centre.y,
                    ),
                    match sens {
                        SensPoint::Entree => egui::Align2::RIGHT_CENTER,
                        SensPoint::Sortie => egui::Align2::LEFT_CENTER,
                    },
                    &point.type_point,
                    FontId::proportional(10.0 * self.zoom),
                    couleur,
                );
            }
        }
    }

    /// Pastilles des points d'une bulle, regardée depuis l'extérieur
    /// (cdc §4.2) : entrées à gauche, sorties à droite.
    fn dessiner_pastilles(&self, peintre: &egui::Painter, points: &[PointBord], rect: Rect) {
        if points.is_empty() {
            return;
        }
        let entrees: Vec<_> = points
            .iter()
            .filter(|point| point.sens == SensPoint::Entree)
            .collect();
        let sorties: Vec<_> = points
            .iter()
            .filter(|point| point.sens == SensPoint::Sortie)
            .collect();
        self.dessiner_cote_points(peintre, &entrees, rect, SensPoint::Entree);
        self.dessiner_cote_points(peintre, &sorties, rect, SensPoint::Sortie);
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
