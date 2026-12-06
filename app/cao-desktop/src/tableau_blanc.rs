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
        /// Les sorties du dernier Run, affichées sous la bulle
        /// (cdc §4.6).
        sorties: Vec<String>,
        /// Les lignes en erreur du dernier Run, affichées sous la
        /// bulle (cdc §4.6).
        erreurs: Vec<String>,
    },
    /// Point de connexion (cdc §4.2) : entrée (flèche entrante, à
    /// gauche sur le plateau) ou sortie (flèche sortante, à droite).
    Point {
        /// Le sens du point.
        sens: SensPoint,
        /// Le nom unique du point (cdc §4.2).
        nom: String,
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
    /// Le nom unique du point dans sa bulle (cdc §4.2).
    pub nom: String,
    /// L'étiquette du type (`tension`, `integer`, ...).
    pub type_point: String,
}

/// L'étiquette d'un point (cdc §4.2) : « nom : type », ou seulement
/// l'un des deux s'ils coïncident ou manquent.
pub fn etiquette_point(nom: &str, type_point: &str) -> String {
    match (nom.is_empty(), type_point.is_empty(), nom == type_point) {
        (true, true, _) => "(type)".to_string(),
        (true, false, _) => type_point.to_string(),
        (false, true, _) => nom.to_string(),
        (false, false, true) => nom.to_string(),
        (false, false, false) => format!("{nom} : {type_point}"),
    }
}

/// Outil actif du tableau (cdc §4.2, §4.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outil {
    /// Sélectionner, déplacer, entrer dans les bulles.
    Selection,
    /// Placer un point de connexion du sens donné.
    Point(SensPoint),
    /// Tracer un câble : clic sortie, clics nœuds, clic entrée.
    Cable,
    /// Basculer le type d'un segment (droit ↔ courbé).
    TypeSegment,
}

/// Un câble affiché sur le plateau (cdc §4.3).
pub struct CableAffiche {
    /// Référence du câble dans le modèle.
    pub reference: Ref,
    /// Chemin monde : sortie, nœuds (ordre du tracé), entrée.
    pub chemin: Vec<(f64, f64)>,
    /// Type par segment : `true` = courbé (spline tangente), `false`
    /// = droit.
    pub courbes: Vec<bool>,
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
    /// Clic de l'outil « câble » sur un point de connexion (élément du
    /// plateau ou pastille d'une bulle) (cdc §4.3).
    ClicPoint(Ref),
    /// Clic de l'outil « câble » ailleurs : pose un nœud du tracé en
    /// cours (cdc §4.3).
    ClicFond {
        /// Position monde du nœud.
        position: (f64, f64),
    },
    /// Clic de l'outil « type de segment » près d'un segment de câble
    /// (cdc §4.3).
    ClicSegment {
        /// Le câble visé.
        cable: Ref,
        /// L'index du segment (0..chemin-1).
        index: usize,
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
    /// `trace` : points déjà posés du câble en cours de tracé.
    pub fn afficher(
        &mut self,
        ui: &mut egui::Ui,
        elements: &[ElementAffiche],
        selection: Option<&Ref>,
        cables: &[CableAffiche],
        trace: Option<&[(f64, f64)]>,
        outil: Outil,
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

        // Câbles (sous les éléments), puis tracé en cours (au-dessus).
        self.dessiner_cables(&peintre, cables);
        if let Some(points) = trace {
            self.dessiner_trace(&peintre, points, pointeur);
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
            let vise = element_a(monde, elements);

            // Le pan reste disponible partout ; le déplacement
            // d'éléments n'existe qu'avec l'outil sélection.
            if reponse.drag_started() {
                self.interaction = match (outil, vise) {
                    (Outil::Selection, Some((element, _))) => Interaction::Deplacement {
                        reference: element.reference.clone(),
                        origine: pointeur,
                        position_initiale: element.position,
                    },
                    _ => Interaction::Pan {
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

            match outil {
                Outil::Selection => {
                    if reponse.clicked() {
                        match vise {
                            Some((element, _)) => evenements
                                .push(EvenementTableau::Selection(element.reference.clone())),
                            None => {
                                // Un câble est sélectionnable au clic.
                                match segment_proche(cables, monde, self.seuil_monde()) {
                                    Some((cable, _)) => {
                                        evenements.push(EvenementTableau::Selection(cable))
                                    }
                                    None => evenements.push(EvenementTableau::Deselection),
                                }
                            }
                        }
                    }
                    if reponse.double_clicked() {
                        match vise {
                            Some((element, _)) => evenements
                                .push(EvenementTableau::Ouverture(element.reference.clone())),
                            None => evenements.push(EvenementTableau::Creation { position }),
                        }
                    }
                }
                Outil::Point(_) => {
                    if reponse.clicked() || reponse.double_clicked() {
                        evenements.push(EvenementTableau::CreationPoint { position });
                    }
                }
                Outil::Cable => {
                    if reponse.clicked() {
                        if let Some(reference) = point_vise(monde, elements) {
                            evenements.push(EvenementTableau::ClicPoint(reference));
                        } else {
                            evenements.push(EvenementTableau::ClicFond { position });
                        }
                    }
                }
                Outil::TypeSegment => {
                    if reponse.clicked() {
                        if let Some((cable, index)) =
                            segment_proche(cables, monde, self.seuil_monde())
                        {
                            evenements.push(EvenementTableau::ClicSegment { cable, index });
                        }
                    }
                }
            }
        }

        evenements
    }

    /// Seuil de visée, en unités monde : assez large dézoomé.
    fn seuil_monde(&self) -> f64 {
        (10.0 / self.zoom as f64).max(6.0)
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
                sorties,
                erreurs,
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
                // Sorties du dernier Run sous la bulle (cdc §4.6) ;
                // les lignes en erreur en rouge.
                let mut y = rect.bottom() + 12.0 * self.zoom;
                for texte in erreurs {
                    peintre.text(
                        Pos2::new(rect.left() + 8.0 * self.zoom, y),
                        egui::Align2::LEFT_TOP,
                        texte,
                        FontId::proportional(10.0 * self.zoom),
                        Color32::from_rgb(255, 120, 110),
                    );
                    y += 12.0 * self.zoom;
                }
                for texte in sorties {
                    peintre.text(
                        Pos2::new(rect.left() + 8.0 * self.zoom, y),
                        egui::Align2::LEFT_TOP,
                        texte,
                        FontId::proportional(10.0 * self.zoom),
                        Color32::from_rgb(150, 220, 160),
                    );
                    y += 12.0 * self.zoom;
                }
            }
            CorpsElement::Point {
                sens,
                nom,
                type_point,
            } => {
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
                let texte = etiquette_point(nom, type_point);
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
            if self.zoom < 0.35 {
                continue;
            }
            // Le type s'affiche à l'extérieur de la bulle, le nom à
            // l'intérieur (révision utilisateur, cdc §4.2) ; s'ils
            // coïncident, une seule étiquette côté type.
            if !point.type_point.is_empty() {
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
            if !point.nom.is_empty() && point.nom != point.type_point {
                peintre.text(
                    Pos2::new(
                        match sens {
                            SensPoint::Entree => rect.left() + 8.0 * self.zoom,
                            SensPoint::Sortie => rect.right() - 8.0 * self.zoom,
                        },
                        centre.y,
                    ),
                    match sens {
                        SensPoint::Entree => egui::Align2::LEFT_CENTER,
                        SensPoint::Sortie => egui::Align2::RIGHT_CENTER,
                    },
                    &point.nom,
                    FontId::proportional(10.0 * self.zoom),
                    Color32::from_rgb(200, 208, 224),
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

    /// Dessine les câbles du plateau (cdc §4.3) : segments droits, ou
    /// courbes = splines tangentes au segment adjacent (horizontales
    /// aux points de connexion).
    fn dessiner_cables(&self, peintre: &egui::Painter, cables: &[CableAffiche]) {
        let contour = Stroke::new((1.8 * self.zoom).max(1.2), Color32::from_rgb(160, 175, 200));
        for cable in cables {
            let ecran: Vec<Pos2> = cable
                .chemin
                .iter()
                .map(|point| self.monde_vers_ecran(Vec2::new(point.0 as f32, point.1 as f32)))
                .collect();
            for index in 0..ecran.len().saturating_sub(1) {
                let points = if cable.courbes.get(index).copied().unwrap_or(false) {
                    spline_segment(&ecran, index)
                } else {
                    vec![ecran[index], ecran[index + 1]]
                };
                for suite in points.windows(2) {
                    peintre.line_segment([suite[0], suite[1]], contour);
                }
            }
        }
    }

    /// Dessine le tracé de câble en cours : points posés + curseur.
    fn dessiner_trace(
        &self,
        peintre: &egui::Painter,
        points: &[(f64, f64)],
        pointeur: Option<Pos2>,
    ) {
        let contour = Stroke::new(1.5, Color32::from_rgb(200, 215, 240));
        let mut chemin: Vec<Pos2> = points
            .iter()
            .map(|point| self.monde_vers_ecran(Vec2::new(point.0 as f32, point.1 as f32)))
            .collect();
        if let Some(pointeur) = pointeur {
            chemin.push(pointeur);
        }
        for point in &chemin {
            peintre.circle_filled(*point, 3.0, Color32::from_rgb(200, 215, 240));
        }
        for suite in chemin.windows(2) {
            peintre.line_segment([suite[0], suite[1]], contour);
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

/// Les pastilles d'une bulle avec leurs positions monde (même layout
/// que le dessin) : entrées au bord gauche, sorties au bord droit.
fn positions_pastilles(element: &ElementAffiche) -> Vec<(&PointBord, (f64, f64))> {
    let mut positions = Vec::new();
    for (sens, cote) in [(SensPoint::Entree, -120.0), (SensPoint::Sortie, 120.0)] {
        let memes: Vec<&PointBord> = element
            .points
            .iter()
            .filter(|point| point.sens == sens)
            .collect();
        let pas = 150.0 / (memes.len() + 1) as f64;
        for (index, point) in memes.iter().enumerate() {
            positions.push((
                *point,
                (
                    element.position.0 + cote,
                    element.position.1 - 75.0 + pas * (index + 1) as f64,
                ),
            ));
        }
    }
    positions
}

/// Le point de connexion visé par un clic de l'outil câble : un
/// élément point du plateau, ou une pastille de bulle.
fn point_vise(monde: Vec2, elements: &[ElementAffiche]) -> Option<Ref> {
    for element in elements {
        if let CorpsElement::Point { .. } = element.corps {
            let demi = element.corps.taille() / 2.0;
            if (monde.x - element.position.0 as f32).abs() <= demi.x
                && (monde.y - element.position.1 as f32).abs() <= demi.y
            {
                return Some(element.reference.clone());
            }
        }
    }
    for element in elements {
        if let CorpsElement::BulleA0 { .. } = element.corps {
            for (_, position) in positions_pastilles(element) {
                let dx = monde.x - position.0 as f32;
                let dy = monde.y - position.1 as f32;
                if dx * dx + dy * dy <= 14.0 * 14.0 {
                    return Some(element_point_proche(element, position));
                }
            }
        }
    }
    None
}

/// La référence de la pastille à une position monde donnée.
fn element_point_proche(element: &ElementAffiche, position: (f64, f64)) -> Ref {
    positions_pastilles(element)
        .into_iter()
        .find(|(_, pastille)| *pastille == position)
        .map(|(point, _)| point.reference.clone())
        .expect("la position vient des pastilles de l'élément")
}

/// Le segment de câble le plus proche d'un point monde, sous le seuil.
fn segment_proche(cables: &[CableAffiche], monde: Vec2, seuil: f64) -> Option<(Ref, usize)> {
    let monde = (monde.x as f64, monde.y as f64);
    let mut meilleur: Option<(f64, Ref, usize)> = None;
    for cable in cables {
        for index in 0..cable.chemin.len().saturating_sub(1) {
            let points = if cable.courbes.get(index).copied().unwrap_or(false) {
                spline_segment_monde(&cable.chemin, index)
            } else {
                vec![cable.chemin[index], cable.chemin[index + 1]]
            };
            for suite in points.windows(2) {
                let distance = distance_point_segment(monde, suite[0], suite[1]);
                if distance <= seuil && meilleur.as_ref().is_none_or(|(d, _, _)| distance < *d) {
                    meilleur = Some((distance, cable.reference.clone(), index));
                }
            }
        }
    }
    meilleur.map(|(_, cable, index)| (cable, index))
}

/// Distance d'un point à un segment [a, b].
fn distance_point_segment(point: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let abx = b.0 - a.0;
    let aby = b.1 - a.1;
    let longueur2 = abx * abx + aby * aby;
    if longueur2 == 0.0 {
        return (point.0 - a.0).hypot(point.1 - a.1);
    }
    let t = (((point.0 - a.0) * abx + (point.1 - a.1) * aby) / longueur2).clamp(0.0, 1.0);
    (point.0 - (a.0 + t * abx)).hypot(point.1 - (a.1 + t * aby))
}

/// Les tangentes unitaires d'un segment de spline : tangente au
/// segment adjacent aux nœuds partagés, horizontale aux points de
/// connexion (extrémités du chemin) (cdc §4.3).
fn tangentes_segment(chemin: &[(f64, f64)], index: usize) -> ((f64, f64), (f64, f64)) {
    let a = chemin[index];
    let b = chemin[index + 1];
    // Tangente au départ : extrémité → horizontale, sinon direction
    // du segment précédent (continuité).
    let depart = if index == 0 {
        direction_horizontale(a, b)
    } else {
        direction_unitaire(chemin[index - 1], a)
    };
    // Tangente à l'arrivée : extrémité → horizontale, sinon direction
    // du segment suivant.
    let arrivee = if index + 2 == chemin.len() {
        direction_horizontale(b, a)
    } else {
        direction_unitaire(b, chemin[index + 2])
    };
    (depart, arrivee)
}

/// Direction horizontale de `a` vers `b` (tangente aux points de
/// connexion), repli sur la direction réelle si aligné verticalement.
fn direction_horizontale(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    if (b.0 - a.0).abs() > 1e-9 {
        ((b.0 - a.0).signum(), 0.0)
    } else {
        direction_unitaire(a, b)
    }
}

/// Direction unitaire de `a` vers `b`.
fn direction_unitaire(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let norme = dx.hypot(dy);
    if norme == 0.0 {
        (1.0, 0.0)
    } else {
        (dx / norme, dy / norme)
    }
}

/// Échantillonne un segment courbé du chemin monde (spline d'Hermite,
/// tangentes proportionnelles à la longueur du segment).
fn spline_segment_monde(chemin: &[(f64, f64)], index: usize) -> Vec<(f64, f64)> {
    let a = chemin[index];
    let b = chemin[index + 1];
    let (ta, tb) = tangentes_segment(chemin, index);
    let longueur = (b.0 - a.0).hypot(b.1 - a.1);
    hermite(a, b, ta, tb, longueur)
}

/// Échantillonne un segment courbé du chemin écran (spline d'Hermite).
fn spline_segment(ecran: &[Pos2], index: usize) -> Vec<Pos2> {
    let chemin: Vec<(f64, f64)> = ecran
        .iter()
        .map(|point| (point.x as f64, point.y as f64))
        .collect();
    spline_segment_monde(&chemin, index)
        .into_iter()
        .map(|(x, y)| Pos2::new(x as f32, y as f32))
        .collect()
}

/// Spline cubique d'Hermite entre `a` et `b`, tangentes unitaires
/// `ta`/`tb` (à l'arrivée, orientée vers l'avant du chemin).
fn hermite(
    a: (f64, f64),
    b: (f64, f64),
    ta: (f64, f64),
    tb: (f64, f64),
    longueur: f64,
) -> Vec<(f64, f64)> {
    const ECHANTILLONS: usize = 16;
    (0..=ECHANTILLONS)
        .map(|pas| {
            let t = pas as f64 / ECHANTILLONS as f64;
            let t2 = t * t;
            let t3 = t2 * t;
            let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
            let h10 = t3 - 2.0 * t2 + t;
            let h01 = -2.0 * t3 + 3.0 * t2;
            let h11 = t3 - t2;
            (
                h00 * a.0 + h10 * ta.0 * longueur + h01 * b.0 + h11 * tb.0 * longueur,
                h00 * a.1 + h10 * ta.1 * longueur + h01 * b.1 + h11 * tb.1 * longueur,
            )
        })
        .collect()
}
