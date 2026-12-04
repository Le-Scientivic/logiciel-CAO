//! Tests de l'éditeur de schéma cinématique : joints du catalogue,
//! liaisons, distances, réalisation en sous-schéma (traits + points),
//! variantes — pilotés par les événements du tableau blanc.

use cao_desktop::application::{Editeur, Nature};
use cao_desktop::modes::MODES;
use cao_desktop::projet::Projet;
use cao_desktop::tableau_blanc::{CorpsElement, EvenementTableau};
use cao_model::Ref;

fn editeur_test(nom: &str) -> Editeur {
    let dossier = std::env::temp_dir().join(format!(
        "cao-desktop-cinematique-{nom}-{}",
        uuid::Uuid::now_v7().simple()
    ));
    std::fs::create_dir_all(&dossier).expect("dossier de test");
    let projet = Projet::nouveau(&dossier, "alice").expect("projet");
    Editeur::nouveau(projet, &MODES[0])
}

/// Crée une bulle, la sélectionne, puis son réalisateur « schéma
/// cinématique » ; renvoie (bulle, schéma) et entre dans le schéma.
fn entrer_schema(editeur: &mut Editeur) -> (Ref, Ref) {
    editeur.traiter_evenement(
        EvenementTableau::Creation {
            position: (0.0, 0.0),
        },
        "alice",
        &mut None,
    );
    let bulle = editeur
        .selection()
        .cloned()
        .expect("la bulle créée est sélectionnée");
    editeur.creer_realisateur("schemaCinematique", "alice", &mut None);

    // Le bouton réalisateur de la bulle pointe vers le schéma.
    let Some(CorpsElement::BulleA0 {
        realisateur,
        reference_realisateur: Some(schema),
        ..
    }) = editeur
        .elements()
        .into_iter()
        .find(|element| element.reference == bulle)
        .map(|element| element.corps)
    else {
        panic!("la bulle doit afficher un corps A0 avec réalisateur");
    };
    assert_eq!(realisateur, "Schéma cinématique");

    editeur.traiter_evenement(
        EvenementTableau::Ouverture(schema.clone()),
        "alice",
        &mut None,
    );
    assert_eq!(editeur.nature(), Nature::SchemaCinematique);
    (bulle, schema)
}

/// Crée un joint du type donné à la position donnée ; renvoie sa
/// référence (le joint créé est sélectionné).
fn creer_joint(editeur: &mut Editeur, type_joint: &str, x: f64, y: f64) -> Ref {
    editeur.definir_type_joint(type_joint);
    editeur.traiter_evenement(
        EvenementTableau::Creation { position: (x, y) },
        "alice",
        &mut None,
    );
    editeur.selection().cloned().expect("joint sélectionné")
}

#[test]
fn joints_du_catalogue_lies_avec_distance() {
    let mut editeur = editeur_test("joints");
    let (_, _schema) = entrer_schema(&mut editeur);

    let appui = creer_joint(&mut editeur, "appuiPlan", 0.0, 0.0);
    let ponctuelle = creer_joint(&mut editeur, "ponctuelle", 300.0, 0.0);
    assert_eq!(editeur.elements().len(), 2);
    assert!(editeur
        .elements()
        .iter()
        .all(|element| matches!(element.corps, CorpsElement::Joint { .. })));

    // Liaison + distance (cdc §4.3 : le schéma a une échelle métrique).
    editeur.relier_joints(&appui, &ponctuelle, "alice", &mut None);
    assert_eq!(editeur.fleches().len(), 1, "la liaison est affichée");
    editeur.fixer_distance(&appui, &ponctuelle, 150.0, "alice", &mut None);
    assert_eq!(editeur.distance_entre(&appui, &ponctuelle), Some(150.0));
    assert_eq!(
        editeur.joints_lies(&appui),
        vec![ponctuelle.clone()],
        "les joints liés alimentent l'inspecteur"
    );

    // Une double liaison est refusée par le cœur.
    editeur.relier_joints(&appui, &ponctuelle, "alice", &mut None);
    assert_eq!(editeur.projet().modele.liaisons_joints.len(), 1);

    // Le schéma est bien dans la bulle : remonter retourne à la racine.
    editeur.remonter();
    assert_eq!(editeur.nature(), Nature::A0);
    assert_eq!(editeur.conteneur_courant(), editeur.projet().racine);
}

#[test]
fn appui_plan_realise_en_trois_appuis_ponctuels() {
    let mut editeur = editeur_test("sous-schema");
    entrer_schema(&mut editeur);
    let appui = creer_joint(&mut editeur, "appuiPlan", 0.0, 0.0);

    // Joint sélectionné : création du sous-schéma réalisant le joint.
    editeur.traiter_evenement(
        EvenementTableau::Selection(appui.clone()),
        "alice",
        &mut None,
    );
    editeur.creer_realisation("sousSchema", "alice", &mut None);

    // Entrer dans le joint vide ne fait rien tant qu'il n'a pas de
    // réalisation ; après, on entre dans le sous-schéma.
    editeur.traiter_evenement(
        EvenementTableau::Ouverture(appui.clone()),
        "alice",
        &mut None,
    );
    assert_eq!(editeur.nature(), Nature::SousSchema);
    assert!(editeur.elements().is_empty());

    // Le sous-schéma est un schéma cinématique : l'appui plan y est
    // réalisé comme 3 appuis ponctuels.
    let _p1 = creer_joint(&mut editeur, "ponctuelle", 0.0, 0.0);
    let _p2 = creer_joint(&mut editeur, "ponctuelle", 120.0, 0.0);
    let _p3 = creer_joint(&mut editeur, "ponctuelle", 240.0, 0.0);
    assert_eq!(editeur.elements().len(), 3, "trois appuis ponctuels");

    // On peut aussi y tracer des traits (pièces à interfacer) puis
    // créer un point de liaison entre eux.
    editeur.traiter_evenement(
        EvenementTableau::Tracer {
            debut: (0.0, 0.0),
            fin: (200.0, 0.0),
        },
        "alice",
        &mut None,
    );
    editeur.traiter_evenement(
        EvenementTableau::Tracer {
            debut: (0.0, 80.0),
            fin: (200.0, 80.0),
        },
        "alice",
        &mut None,
    );
    let traits: Vec<Ref> = editeur
        .elements()
        .into_iter()
        .filter(|element| matches!(element.corps, CorpsElement::Trait { .. }))
        .map(|element| element.reference)
        .collect();
    assert_eq!(traits.len(), 2, "deux traits tracés");

    editeur.creer_point(&traits[0], &traits[1], 100.0, 40.0, "alice", &mut None);
    let points: Vec<Ref> = editeur
        .elements()
        .into_iter()
        .filter(|element| matches!(element.corps, CorpsElement::Point))
        .map(|element| element.reference)
        .collect();
    assert_eq!(points.len(), 1, "un point de liaison");
    let point = editeur
        .projet()
        .modele
        .points
        .get(&points[0])
        .expect("le point existe dans le modèle");
    assert_eq!(point.trait_a, traits[0]);
    assert_eq!(point.trait_b, traits[1]);

    // Navigation retour : sous-schéma → schéma → bulle.
    editeur.remonter();
    assert_eq!(editeur.nature(), Nature::SchemaCinematique);
    assert_eq!(editeur.elements().len(), 1, "le joint est toujours là");
    editeur.remonter();
    assert_eq!(editeur.nature(), Nature::A0);
}

#[test]
fn variantes_d_un_schema_cinematique() {
    let mut editeur = editeur_test("variantes");
    entrer_schema(&mut editeur);
    creer_joint(&mut editeur, "pivot", 0.0, 0.0);
    assert_eq!(editeur.elements().len(), 1);

    // Une variante du schéma : contenu vide, puis propre à elle.
    editeur.creer_variante("alice", &mut None);
    let variante = editeur.variante_active().expect("variante active");
    assert!(editeur.elements().is_empty());
    creer_joint(&mut editeur, "rotule", 10.0, 10.0);
    assert_eq!(editeur.elements().len(), 1);

    // Retour à la vue principale : la variante disparaît.
    editeur.naviguer_variante(false, "alice", &mut None);
    assert!(editeur.variante_active().is_none());
    assert_eq!(editeur.elements().len(), 1, "le joint principal reste");

    // Et retour à la variante : toujours un seul joint, le sien.
    editeur.naviguer_variante(true, "alice", &mut None);
    assert_eq!(editeur.variante_active(), Some(variante));
    assert_eq!(editeur.elements().len(), 1);
}

#[test]
fn fermer_rouvrir_restitue_le_schema() {
    let mut editeur = editeur_test("persistance");
    let (_, schema) = entrer_schema(&mut editeur);
    let a = creer_joint(&mut editeur, "pivot", 0.0, 0.0);
    let b = creer_joint(&mut editeur, "glissiere", 300.0, 0.0);
    editeur.relier_joints(&a, &b, "alice", &mut None);
    editeur.fixer_distance(&a, &b, 250.0, "alice", &mut None);

    // Réouvrir le projet depuis le disque : le journal restitue tout.
    let chemin = editeur.projet().chemin.clone();
    editeur.enregistrer().expect("enregistrement");
    let projet = Projet::ouvrir(&chemin).expect("réouverture");
    let mut relu = Editeur::nouveau(projet, &MODES[0]);
    relu.traiter_evenement(EvenementTableau::Ouverture(schema), "alice", &mut None);
    assert_eq!(relu.nature(), Nature::SchemaCinematique);
    assert_eq!(relu.elements().len(), 2);
    assert_eq!(relu.fleches().len(), 1);
    assert_eq!(relu.distance_entre(&a, &b), Some(250.0));
}
