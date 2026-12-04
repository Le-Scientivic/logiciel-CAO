//! Tests du mode Électronique : catalogue de composants, pose sur le
//! schéma, rotation des broches (texte fixe), fiche technique PDF —
//! pilotés par les événements du tableau blanc.

use cao_desktop::application::{Editeur, Nature};
use cao_desktop::modes::mode_par_identifiant;
use cao_desktop::projet::Projet;
use cao_desktop::tableau_blanc::{broche_tournee, CorpsElement, EvenementTableau};
use cao_model::Ref;

fn editeur_test(nom: &str) -> Editeur {
    let dossier = std::env::temp_dir().join(format!(
        "cao-desktop-electronique-{nom}-{}",
        uuid::Uuid::now_v7().simple()
    ));
    std::fs::create_dir_all(&dossier).expect("dossier de test");
    let projet = Projet::nouveau(&dossier, "alice").expect("projet");
    let mode = mode_par_identifiant("electronique").expect("mode électronique");
    Editeur::nouveau(projet, mode)
}

/// Crée une bulle, puis son réalisateur « schéma électronique » ;
/// renvoie (bulle, schéma) et entre dans le schéma.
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
    editeur.creer_realisateur("schemaElectronique", "alice", &mut None);

    let Some(CorpsElement::BulleA0 {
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

    editeur.traiter_evenement(
        EvenementTableau::Ouverture(schema.clone()),
        "alice",
        &mut None,
    );
    assert_eq!(editeur.nature(), Nature::SchemaElectronique);
    (bulle, schema)
}

/// Le corps du composant posé sur le plateau.
fn corps_composant(editeur: &Editeur) -> (String, u32, Vec<String>, Vec<String>) {
    let element = editeur
        .elements()
        .into_iter()
        .find(|element| matches!(element.corps, CorpsElement::Composant { .. }))
        .expect("un composant est posé");
    let CorpsElement::Composant {
        nom_type,
        rotation,
        entrees,
        sorties,
    } = element.corps
    else {
        unreachable!("filtré ci-dessus");
    };
    (nom_type, rotation, entrees, sorties)
}

#[test]
fn catalogue_et_pose_de_composants() {
    let mut editeur = editeur_test("catalogue");
    let (_, schema) = entrer_schema(&mut editeur);

    // Création d'un type : le catalogue se remplit.
    editeur.creer_type_composant("Résistance", 1, 2, None, "alice", &mut None);
    let types = editeur.types_composant();
    assert_eq!(types.len(), 1);
    assert_eq!(
        editeur.nom_du_type(&types[0]).as_deref(),
        Some("Résistance")
    );
    let (entrees, sorties) = editeur.broches_de(&types[0]);
    assert_eq!(entrees, vec!["E1".to_string()]);
    assert_eq!(sorties, vec!["S1".to_string(), "S2".to_string()]);

    // Un doublon de nom est refusé.
    editeur.creer_type_composant("Résistance", 1, 1, None, "alice", &mut None);
    assert_eq!(editeur.types_composant().len(), 1);

    // Les types du catalogue n'apparaissent pas sur les plateaux A0.
    assert!(editeur.projet().modele.objet_vivant(&types[0]).is_some());
    editeur.remonter();
    assert!(
        editeur
            .elements()
            .iter()
            .all(|element| element.reference != types[0]),
        "le type est masqué du tableau blanc A0"
    );

    // Pose d'une instance : le composant affiche le type et ses
    // broches (cdc §4.6).
    editeur.traiter_evenement(EvenementTableau::Ouverture(schema), "alice", &mut None);
    editeur.definir_type_choisi(Some(types[0].clone()));
    editeur.traiter_evenement(
        EvenementTableau::Creation {
            position: (120.0, 80.0),
        },
        "alice",
        &mut None,
    );
    let (nom_type, rotation, entrees, sorties) = corps_composant(&editeur);
    assert_eq!(nom_type, "Résistance");
    assert_eq!(rotation, 0);
    assert_eq!(entrees, vec!["E1".to_string()]);
    assert_eq!(sorties, vec!["S1".to_string(), "S2".to_string()]);
}

#[test]
fn rotation_tourne_les_broches_pas_le_texte() {
    // La géométrie : une broche d'entrée (bord gauche, au milieu)
    // fait le tour du rectangle, quart de tour par quart de tour.
    let (x, y) = broche_tournee(0.0, 0.5, 0);
    assert_eq!((x, y), (0.0, 0.5));
    let (x, y) = broche_tournee(0.0, 0.5, 90);
    assert_eq!((x, y), (0.5, 0.0), "gauche → haut");
    let (x, y) = broche_tournee(0.0, 0.5, 180);
    assert_eq!((x, y), (1.0, 0.5), "gauche → droite");
    let (x, y) = broche_tournee(0.0, 0.5, 270);
    assert_eq!((x, y), (0.5, 1.0), "gauche → bas");

    let mut editeur = editeur_test("rotation");
    entrer_schema(&mut editeur);
    editeur.creer_type_composant("AOP", 2, 1, None, "alice", &mut None);
    let type_composant = editeur
        .type_choisi()
        .cloned()
        .expect("le type créé est choisi");
    editeur.poser_composant(&type_composant, 0.0, 0.0, "alice", &mut None);
    let composant = editeur.selection().cloned().expect("posé et sélectionné");

    // R (ou le bouton Tourner) ajoute un quart de tour ; le type et
    // les broches restent inchangés.
    editeur.tourner_selection("alice", &mut None);
    let (nom_type, rotation, entrees, sorties) = corps_composant(&editeur);
    assert_eq!(nom_type, "AOP", "le texte ne tourne pas");
    assert_eq!(rotation, 90);
    assert_eq!(entrees, vec!["E1".to_string(), "E2".to_string()]);
    assert_eq!(sorties, vec!["S1".to_string()]);

    editeur.tourner_selection("alice", &mut None);
    editeur.tourner_selection("alice", &mut None);
    let (_, rotation, _, _) = corps_composant(&editeur);
    assert_eq!(rotation, 270);
    editeur.tourner_selection("alice", &mut None);
    let (_, rotation, _, _) = corps_composant(&editeur);
    assert_eq!(rotation, 0, "retour à l'orientation initiale");
    assert_eq!(
        editeur.type_du_composant(&composant),
        Some(type_composant),
        "la rotation ne change pas le type"
    );

    // Tourner une bulle ne fait rien (ce n'est pas un composant).
    editeur.remonter();
    editeur.traiter_evenement(
        EvenementTableau::Creation {
            position: (400.0, 0.0),
        },
        "alice",
        &mut None,
    );
    let bulle = editeur.selection().cloned().expect("la bulle est créée");
    editeur.tourner_selection("alice", &mut None);
    assert!(
        !editeur
            .projet()
            .modele
            .champs
            .get(&bulle)
            .is_some_and(|champs| champs.contains_key("rotation")),
        "seuls les composants tournent"
    );
}

#[test]
fn fiche_technique_liee_au_type() {
    let mut editeur = editeur_test("fiche");
    entrer_schema(&mut editeur);

    // Création avec fiche technique liée (cdc §4.6).
    editeur.creer_type_composant(
        "Régulateur",
        1,
        1,
        Some("/tmp/fiche-regulateur.pdf"),
        "alice",
        &mut None,
    );
    let type_composant = editeur
        .type_choisi()
        .cloned()
        .expect("le type créé est choisi");
    assert_eq!(
        editeur.fiche_de_type(&type_composant).as_deref(),
        Some("/tmp/fiche-regulateur.pdf")
    );

    // La fiche est portée par le type : toutes les instances la
    // partagent.
    editeur.poser_composant(&type_composant, 0.0, 0.0, "alice", &mut None);
    let composant = editeur.selection().cloned().expect("composant posé");
    assert_eq!(
        editeur.type_du_composant(&composant),
        Some(type_composant.clone())
    );
    assert_eq!(
        editeur
            .fiche_de_type(&editeur.type_du_composant(&composant).unwrap())
            .as_deref(),
        Some("/tmp/fiche-regulateur.pdf")
    );

    // Sans fiche.
    editeur.creer_type_composant("Résistance", 1, 1, None, "alice", &mut None);
    let resistance = editeur
        .type_choisi()
        .cloned()
        .expect("le type créé est choisi");
    assert!(editeur.fiche_de_type(&resistance).is_none());

    // On peut lier (et remplacer) la fiche après création.
    editeur.lier_fiche(&resistance, "/tmp/resistance.pdf", "alice", &mut None);
    assert_eq!(
        editeur.fiche_de_type(&resistance).as_deref(),
        Some("/tmp/resistance.pdf")
    );
    editeur.lier_fiche(
        &type_composant,
        "/tmp/regulateur-v2.pdf",
        "alice",
        &mut None,
    );
    assert_eq!(
        editeur.fiche_de_type(&type_composant).as_deref(),
        Some("/tmp/regulateur-v2.pdf")
    );
}

#[test]
fn fermer_rouvrir_restitue_catalogue_et_schemas() {
    let mut editeur = editeur_test("persistance");
    let (_, schema) = entrer_schema(&mut editeur);
    editeur.creer_type_composant("AOP", 2, 1, Some("/tmp/aop.pdf"), "alice", &mut None);
    let type_composant = editeur
        .type_choisi()
        .cloned()
        .expect("le type créé est choisi");
    editeur.poser_composant(&type_composant, 10.0, 20.0, "alice", &mut None);
    let composant = editeur.selection().cloned().expect("composant posé");
    editeur.tourner_selection("alice", &mut None);

    // Réouvrir : le journal restitue le catalogue et le schéma.
    let chemin = editeur.projet().chemin.clone();
    editeur.enregistrer().expect("enregistrement");
    let projet = Projet::ouvrir(&chemin).expect("réouverture");
    let mode = mode_par_identifiant("electronique").unwrap();
    let mut relu = Editeur::nouveau(projet, mode);

    let types = relu.types_composant();
    assert_eq!(types.len(), 1);
    assert_eq!(relu.nom_du_type(&types[0]).as_deref(), Some("AOP"));
    assert_eq!(
        relu.fiche_de_type(&types[0]).as_deref(),
        Some("/tmp/aop.pdf")
    );

    relu.traiter_evenement(EvenementTableau::Ouverture(schema), "alice", &mut None);
    assert_eq!(relu.nature(), Nature::SchemaElectronique);
    assert_eq!(relu.type_du_composant(&composant), Some(types[0].clone()));
    let (_, rotation, _, _) = corps_composant(&relu);
    assert_eq!(rotation, 90, "la rotation survit à la réouverture");
}
