//! Transactions : l'API par laquelle le reste du cœur et l'interface
//! émettent des actions validées, groupées par manipulation utilisateur.
//!
//! Une [`Transaction`] valide chaque action contre un état de travail
//! (copie du modèle courant) : les actions d'une même transaction se
//! voient entre elles. Les entrées produites portent toutes le même
//! identifiant de transaction — c'est l'unité de déplacement lors des
//! fusions (spec-journal §5).

use crate::modele::Modele;
use crate::rejeu::appliquer;
use cao_journal::{Action, Entree};
use cao_model::{Ref, TypeObjet, Valeur};

/// Erreur d'émission : l'action demandée est invalide dans l'état
/// courant.
#[derive(Debug, thiserror::Error)]
#[error("{action} : {message}")]
pub struct ErreurTransaction {
    /// Nom de l'action refusée.
    pub action: String,
    /// Description du problème.
    pub message: String,
}

/// Transaction d'émission d'actions.
///
/// Construite sur un modèle de référence ; chaque méthode émet une
/// action, la valide et l'applique à l'état de travail. Les actions
/// d'une transaction s'enchaînent donc naturellement (créer puis
/// renommer l'objet créé, par exemple).
pub struct Transaction {
    auteur: String,
    identifiant: String,
    estampille: String,
    etat: Modele,
    actions: Vec<Action>,
}

impl Transaction {
    /// Ouvre une transaction au nom d'un auteur, sur un modèle donné.
    pub fn nouvelle(auteur: impl Into<String>, modele: &Modele) -> Self {
        Self {
            auteur: auteur.into(),
            identifiant: format!("tx-{}", uuid::Uuid::now_v7().simple()),
            estampille: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
            etat: modele.clone(),
            actions: Vec::new(),
        }
    }

    /// Les entrées du journal produites par la transaction.
    pub fn entrees(&self) -> Vec<Entree> {
        self.actions
            .iter()
            .map(|action| Entree {
                auteur: self.auteur.clone(),
                estampille: self.estampille.clone(),
                transaction: Some(self.identifiant.clone()),
                action: action.clone(),
            })
            .collect()
    }

    /// L'identifiant de la transaction.
    pub fn identifiant(&self) -> &str {
        &self.identifiant
    }

    /// La transaction est-elle vide ?
    pub fn est_vide(&self) -> bool {
        self.actions.is_empty()
    }

    /// Émet une action : valide puis applique à l'état de travail.
    fn emettre(&mut self, action: Action) -> Result<(), ErreurTransaction> {
        appliquer(&mut self.etat, &action).map_err(|message| ErreurTransaction {
            action: action.nom.clone(),
            message,
        })?;
        self.actions.push(action);
        Ok(())
    }

    /// Crée un objet (conteneur ou bulle A0) dans un conteneur et
    /// renvoie sa référence.
    pub fn creer_objet(
        &mut self,
        conteneur: &Ref,
        type_objet: TypeObjet,
    ) -> Result<Ref, ErreurTransaction> {
        let reference = Ref::nouvelle();
        self.emettre(Action {
            nom: "creerObjet".into(),
            arguments: vec![
                Valeur::Ref(conteneur.clone()),
                Valeur::Texte(type_objet.identifiant().into()),
            ],
            sorties: vec![Valeur::Ref(reference.clone())],
        })?;
        Ok(reference)
    }

    /// Renomme un objet.
    pub fn renommer_objet(&mut self, objet: &Ref, nom: &str) -> Result<(), ErreurTransaction> {
        self.emettre(Action {
            nom: "renommerObjet".into(),
            arguments: vec![Valeur::Ref(objet.clone()), Valeur::Texte(nom.into())],
            sorties: Vec::new(),
        })
    }

    /// Déplace un objet dans son tableau blanc.
    pub fn deplacer_objet(&mut self, objet: &Ref, x: f64, y: f64) -> Result<(), ErreurTransaction> {
        self.emettre(Action {
            nom: "deplacerObjet".into(),
            arguments: vec![
                Valeur::Ref(objet.clone()),
                Valeur::Nombre(formater_nombre(x)),
                Valeur::Nombre(formater_nombre(y)),
            ],
            sorties: Vec::new(),
        })
    }

    /// Supprime un objet (cascade sur ses descendants).
    pub fn supprimer_objet(&mut self, objet: &Ref) -> Result<(), ErreurTransaction> {
        self.emettre(Action {
            nom: "supprimerObjet".into(),
            arguments: vec![Valeur::Ref(objet.clone())],
            sorties: Vec::new(),
        })
    }

    /// Affecte un champ nommé d'un objet.
    pub fn definir_champ(
        &mut self,
        objet: &Ref,
        champ: &str,
        valeur: &str,
    ) -> Result<(), ErreurTransaction> {
        self.emettre(Action {
            nom: "definirChamp".into(),
            arguments: vec![
                Valeur::Ref(objet.clone()),
                Valeur::Texte(champ.into()),
                Valeur::Texte(valeur.into()),
            ],
            sorties: Vec::new(),
        })
    }

    /// Crée une flèche typée entre deux objets.
    pub fn creer_fleche(
        &mut self,
        source: &Ref,
        cible: &Ref,
        type_flux: &str,
    ) -> Result<Ref, ErreurTransaction> {
        let reference = Ref::nouvelle();
        self.emettre(Action {
            nom: "creerFleche".into(),
            arguments: vec![
                Valeur::Ref(source.clone()),
                Valeur::Ref(cible.clone()),
                Valeur::Texte(type_flux.into()),
            ],
            sorties: vec![Valeur::Ref(reference.clone())],
        })?;
        Ok(reference)
    }

    /// Relie deux flèches de même type.
    pub fn relier_fleches(&mut self, a: &Ref, b: &Ref) -> Result<(), ErreurTransaction> {
        self.emettre(Action {
            nom: "relierFleches".into(),
            arguments: vec![Valeur::Ref(a.clone()), Valeur::Ref(b.clone())],
            sorties: Vec::new(),
        })
    }

    /// Crée un point de connexion typé sur une bulle (spec-journal
    /// §7.1). `sens` : `"entree"` ou `"sortie"` ; `type_point` est
    /// libre (`tension`, `integer`, ...).
    pub fn creer_point_connexion(
        &mut self,
        bulle: &Ref,
        sens: &str,
        type_point: &str,
    ) -> Result<Ref, ErreurTransaction> {
        let reference = Ref::nouvelle();
        self.emettre(Action {
            nom: "creerPointConnexion".into(),
            arguments: vec![
                Valeur::Ref(bulle.clone()),
                Valeur::Texte(sens.into()),
                Valeur::Texte(type_point.into()),
            ],
            sorties: vec![Valeur::Ref(reference.clone())],
        })?;
        Ok(reference)
    }

    /// Crée un câble d'un point de sortie vers un point d'entrée de
    /// même type (spec-journal §7.2). `proprietaire` : la bulle
    /// regardée ou l'environnement.
    pub fn creer_cable(
        &mut self,
        proprietaire: &Ref,
        sortie: &Ref,
        entree: &Ref,
    ) -> Result<Ref, ErreurTransaction> {
        let reference = Ref::nouvelle();
        self.emettre(Action {
            nom: "creerCable".into(),
            arguments: vec![
                Valeur::Ref(proprietaire.clone()),
                Valeur::Ref(sortie.clone()),
                Valeur::Ref(entree.clone()),
            ],
            sorties: vec![Valeur::Ref(reference.clone())],
        })?;
        Ok(reference)
    }

    /// Ajoute un nœud intermédiaire au câble, dans l'ordre du tracé.
    pub fn ajouter_noeud(&mut self, cable: &Ref, x: f64, y: f64) -> Result<Ref, ErreurTransaction> {
        let reference = Ref::nouvelle();
        self.emettre(Action {
            nom: "ajouterNoeud".into(),
            arguments: vec![
                Valeur::Ref(cable.clone()),
                Valeur::Nombre(formater_nombre(x)),
                Valeur::Nombre(formater_nombre(y)),
            ],
            sorties: vec![Valeur::Ref(reference.clone())],
        })?;
        Ok(reference)
    }

    /// Déplace un nœud intermédiaire.
    pub fn deplacer_noeud(&mut self, noeud: &Ref, x: f64, y: f64) -> Result<(), ErreurTransaction> {
        self.emettre(Action {
            nom: "deplacerNoeud".into(),
            arguments: vec![
                Valeur::Ref(noeud.clone()),
                Valeur::Nombre(formater_nombre(x)),
                Valeur::Nombre(formater_nombre(y)),
            ],
            sorties: Vec::new(),
        })
    }

    /// Définit le type d'un segment du câble (`"droit"` ou `"courbe"`).
    pub fn definir_type_segment(
        &mut self,
        cable: &Ref,
        index: usize,
        type_segment: &str,
    ) -> Result<(), ErreurTransaction> {
        self.emettre(Action {
            nom: "definirTypeSegment".into(),
            arguments: vec![
                Valeur::Ref(cable.clone()),
                Valeur::Nombre(formater_nombre(index as f64)),
                Valeur::Texte(type_segment.into()),
            ],
            sorties: Vec::new(),
        })
    }

    /// Ajoute une variante à un élément.
    pub fn creer_variante(&mut self, cible: &Ref) -> Result<Ref, ErreurTransaction> {
        let reference = Ref::nouvelle();
        self.emettre(Action {
            nom: "creerVariante".into(),
            arguments: vec![Valeur::Ref(cible.clone())],
            sorties: vec![Valeur::Ref(reference.clone())],
        })?;
        Ok(reference)
    }

    /// Mémorise la variante active d'un élément.
    pub fn activer_variante(
        &mut self,
        cible: &Ref,
        variante: &Ref,
    ) -> Result<(), ErreurTransaction> {
        self.emettre(Action {
            nom: "activerVariante".into(),
            arguments: vec![Valeur::Ref(cible.clone()), Valeur::Ref(variante.clone())],
            sorties: Vec::new(),
        })
    }

    /// Fait revenoir l'élément à sa vue principale (sort de la variante
    /// active).
    pub fn desactiver_variante(&mut self, cible: &Ref) -> Result<(), ErreurTransaction> {
        self.emettre(Action {
            nom: "desactiverVariante".into(),
            arguments: vec![Valeur::Ref(cible.clone())],
            sorties: Vec::new(),
        })
    }

    /// Crée un joint normalisé dans un conteneur.
    pub fn creer_joint(
        &mut self,
        conteneur: &Ref,
        type_joint: &str,
    ) -> Result<Ref, ErreurTransaction> {
        let reference = Ref::nouvelle();
        self.emettre(Action {
            nom: "creerJoint".into(),
            arguments: vec![
                Valeur::Ref(conteneur.clone()),
                Valeur::Texte(type_joint.into()),
            ],
            sorties: vec![Valeur::Ref(reference.clone())],
        })?;
        Ok(reference)
    }

    /// Relie deux joints.
    pub fn relier_joints(&mut self, a: &Ref, b: &Ref) -> Result<(), ErreurTransaction> {
        self.emettre(Action {
            nom: "relierJoints".into(),
            arguments: vec![Valeur::Ref(a.clone()), Valeur::Ref(b.clone())],
            sorties: Vec::new(),
        })
    }

    /// Crée un trait (pièce à interfacer) par ses deux extrémités.
    pub fn creer_trait(
        &mut self,
        conteneur: &Ref,
        debut: (f64, f64, f64),
        fin: (f64, f64, f64),
    ) -> Result<Ref, ErreurTransaction> {
        let reference = Ref::nouvelle();
        let nombres = [debut.0, debut.1, debut.2, fin.0, fin.1, fin.2]
            .into_iter()
            .map(|n| Valeur::Nombre(formater_nombre(n)))
            .collect::<Vec<_>>();
        let mut arguments = vec![Valeur::Ref(conteneur.clone())];
        arguments.extend(nombres);
        self.emettre(Action {
            nom: "creerTrait".into(),
            arguments,
            sorties: vec![Valeur::Ref(reference.clone())],
        })?;
        Ok(reference)
    }

    /// Crée le point de liaison entre deux traits.
    pub fn creer_point(
        &mut self,
        trait_a: &Ref,
        trait_b: &Ref,
        coordonnees: (f64, f64, f64),
    ) -> Result<Ref, ErreurTransaction> {
        let reference = Ref::nouvelle();
        self.emettre(Action {
            nom: "creerPoint".into(),
            arguments: vec![
                Valeur::Ref(trait_a.clone()),
                Valeur::Ref(trait_b.clone()),
                Valeur::Nombre(formater_nombre(coordonnees.0)),
                Valeur::Nombre(formater_nombre(coordonnees.1)),
                Valeur::Nombre(formater_nombre(coordonnees.2)),
            ],
            sorties: vec![Valeur::Ref(reference.clone())],
        })?;
        Ok(reference)
    }

    /// Fixe la distance entre deux objets.
    pub fn fixer_distance(
        &mut self,
        a: &Ref,
        b: &Ref,
        distance: f64,
    ) -> Result<(), ErreurTransaction> {
        self.emettre(Action {
            nom: "fixerDistance".into(),
            arguments: vec![
                Valeur::Ref(a.clone()),
                Valeur::Ref(b.clone()),
                Valeur::Nombre(formater_nombre(distance)),
            ],
            sorties: Vec::new(),
        })
    }

    /// Associe à un joint une réalisation (sous-schéma ou
    /// représentation 3D), créée dans la foulée.
    pub fn definir_realisation(
        &mut self,
        joint: &Ref,
        type_realisation: &str,
    ) -> Result<Ref, ErreurTransaction> {
        let reference = Ref::nouvelle();
        self.emettre(Action {
            nom: "definirRealisation".into(),
            arguments: vec![
                Valeur::Ref(joint.clone()),
                Valeur::Texte(type_realisation.into()),
            ],
            sorties: vec![Valeur::Ref(reference.clone())],
        })?;
        Ok(reference)
    }
}

/// Formate un nombre pour le journal (lexème valide du format fmlog).
fn formater_nombre(n: f64) -> String {
    format!("{n}")
}
