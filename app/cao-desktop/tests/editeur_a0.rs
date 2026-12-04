//! Tests de l'éditeur A0 : navigation par niveaux, champs, flèches,
//! variantes — pilotés par les événements du tableau blanc.

use cao_desktop::application::Editeur;
use cao_desktop::modes::MODES;
use cao_desktop::projet::Projet;
use cao_desktop::tableau_blanc::{CorpsElement, EvenementTableau, FlecheAffichee};
use cao_model::Ref;

fn editeur_test(nom: &str) -> Editeur {
    let dossier = std::env::temp_dir().join(format!(
        "cao-desktop-editeur-{nom}-{}",
        uuid::Uuid::now_v7().simple()
    ));
    std::fs::create_dir_all(&dossier).expect("dossier de test");
    let projet = Projet::nouveau(&dossier, "alice").expect("projet");
    Editeur::nouveau(projet, &MODES[0])
}

/// Crée une bulle via l'événement « double-clic sur le fond » et
/// renvoie sa référence.
fn creer_bulle(editeur: &mut Editeur, x: f64, y: f64) -> Ref {
    editeur.traiter_evenement(
        EvenementTableau::Creation { position: (x, y) },
        "alice",
        &mut None,
    );
    editeur
        .selection()
        .cloned()
        .expect("la bulle créée est sélectionnée")
}

/// Le corps de l'élément, s'il est sur le plateau.
fn corps_de(editeur: &Editeur, reference: &Ref) -> Option<CorpsElement> {
    editeur
        .elements()
        .into_iter()
        .find(|element| element.reference == *reference)
        .map(|element| element.corps)
}

/// La flèche allant de `source` vers `cible`, si elle est sur le plateau.
fn fleche_de(editeur: &Editeur, source: &Ref, cible: &Ref) -> Option<FlecheAffichee> {
    editeur
        .fleches()
        .into_iter()
        .find(|fleche| fleche.source == *source && fleche.cible == *cible)
}

#[test]
fn navigation_entre_les_niveaux() {
    let mut editeur = editeur_test("navigation");
    let racine = editeur.conteneur_courant();

    let bulle = creer_bulle(&mut editeur, 0.0, 0.0);
    assert_eq!(editeur.elements().len(), 1, "la racine contient la bulle");

    // Double-clic sur la bulle : on entre dedans.
    editeur.traiter_evenement(
        EvenementTableau::Ouverture(bulle.clone()),
        "alice",
        &mut None,
    );
    assert_eq!(editeur.conteneur_courant(), bulle, "on est dans la bulle");
    assert!(
        editeur.elements().is_empty(),
        "le tableau enfant est vide au départ"
    );

    let sous_bulle = creer_bulle(&mut editeur, 100.0, 0.0);
    assert_eq!(editeur.elements().len(), 1);

    // Remonter : la racine retrouve sa bulle.
    editeur.remonter();
    assert_eq!(editeur.conteneur_courant(), racine);
    assert_eq!(editeur.elements().len(), 1);

    // Et redescendre.
    editeur.traiter_evenement(EvenementTableau::Ouverture(bulle), "alice", &mut None);
    assert_eq!(
        editeur.elements()[0].reference,
        sous_bulle,
        "le contenu de la bulle est restitué"
    );
}

#[test]
fn champs_a0_visibles_sur_la_bulle() {
    let mut editeur = editeur_test("champs");
    let bulle = creer_bulle(&mut editeur, 0.0, 0.0);

    // Le nom via le tampon de l'inspecteur.
    editeur.saisir_nom("Pompe");
    editeur.renommer_selection("alice", &mut None);

    // Les champs A0 via les tampons.
    editeur.saisir_champ("action", "Pomper le fluide");
    editeur.publier_champ("action", "alice", &mut None);
    editeur.saisir_champ("contrainteEnergie", "220 V");
    editeur.publier_champ("contrainteEnergie", "alice", &mut None);
    editeur.saisir_champ("elementRealisateur", "objet-42");
    editeur.publier_champ("elementRealisateur", "alice", &mut None);

    let Some(CorpsElement::BulleA0 {
        contraintes,
        action,
        realisateur,
        reference_realisateur,
    }) = corps_de(&editeur, &bulle)
    else {
        panic!("la bulle doit afficher un corps A0");
    };
    assert_eq!(action, "Pomper le fluide");
    assert_eq!(realisateur, "objet-42");
    assert_eq!(
        contraintes.first().map(String::as_str),
        Some("220 V"),
        "les contraintes alimentent la bulle"
    );
    assert!(
        reference_realisateur.is_none(),
        "une référence inconnue n'est pas un bouton"
    );
    assert!(
        editeur
            .projet()
            .modele
            .objet_vivant(&bulle)
            .and_then(|objet| objet.nom.as_deref())
            == Some("Pompe")
    );
}

#[test]
fn fleches_typées_et_liees() {
    let mut editeur = editeur_test("fleches");
    let a = creer_bulle(&mut editeur, 0.0, 0.0);
    let b = creer_bulle(&mut editeur, 300.0, 0.0);
    let c = creer_bulle(&mut editeur, 0.0, 200.0);

    editeur.definir_type_flux("energie");
    editeur.creer_fleche(&a, &b, "alice", &mut None);
    editeur.creer_fleche(&c, &a, "alice", &mut None);
    assert_eq!(editeur.fleches().len(), 2);

    let energie_ab = fleche_de(&editeur, &a, &b).expect("flèche a vers b");
    let energie_ca = fleche_de(&editeur, &c, &a).expect("flèche c vers a");
    assert_eq!(energie_ab.type_flux, "energie");
    assert_eq!(energie_ab.position_source, (0.0, 0.0));

    // Relier deux flèches de même type.
    editeur.relier_fleches(
        &energie_ab.reference,
        &energie_ca.reference,
        "alice",
        &mut None,
    );
    assert_eq!(editeur.projet().modele.liaisons_fleches.len(), 1);

    // Types différents refusés par le cœur.
    editeur.definir_type_flux("matiere");
    editeur.creer_fleche(&a, &c, "alice", &mut None);
    let matiere_ac = fleche_de(&editeur, &a, &c).expect("flèche de matière");
    editeur.relier_fleches(
        &energie_ab.reference,
        &matiere_ac.reference,
        "alice",
        &mut None,
    );
    assert_eq!(
        editeur.projet().modele.liaisons_fleches.len(),
        1,
        "la liaison entre types différents est refusée"
    );

    // Supprimer une bulle fait disparaître ses flèches du tableau.
    editeur.traiter_evenement(EvenementTableau::Selection(a), "alice", &mut None);
    editeur.supprimer_selection("alice", &mut None);
    assert!(
        editeur.fleches().is_empty(),
        "les flèches de la bulle supprimée disparaissent"
    );
}

#[test]
fn variantes_avec_compteur_et_contenu_distinct() {
    let mut editeur = editeur_test("variantes");
    let bulle = creer_bulle(&mut editeur, 0.0, 0.0);
    editeur.traiter_evenement(
        EvenementTableau::Ouverture(bulle.clone()),
        "alice",
        &mut None,
    );

    // Vue principale : une bulle dedans.
    creer_bulle(&mut editeur, 0.0, 0.0);
    assert_eq!(editeur.elements().len(), 1);
    assert!(editeur.variante_active().is_none());
    assert_eq!(editeur.variantes().len(), 0);

    // Création d'une variante : elle devient active, son contenu est vide.
    editeur.creer_variante("alice", &mut None);
    let variante = editeur.variante_active().expect("variante active");
    assert_eq!(editeur.variantes().len(), 1);
    assert!(
        editeur.elements().is_empty(),
        "le contenu de la variante est vide"
    );
    assert_eq!(editeur.plateau(), variante);

    // Un contenu propre à la variante.
    let propre = creer_bulle(&mut editeur, 10.0, 10.0);
    assert_eq!(editeur.elements().len(), 1);

    // Retour à la vue principale : le contenu de la variante disparaît.
    editeur.naviguer_variante(false, "alice", &mut None);
    assert!(editeur.variante_active().is_none());
    assert_eq!(
        editeur.elements().len(),
        1,
        "la vue principale retrouve son contenu"
    );
    assert!(
        editeur
            .elements()
            .iter()
            .all(|element| element.reference != propre),
        "la bulle de la variante n'est pas dans la vue principale"
    );

    // Et retour à la variante.
    editeur.naviguer_variante(true, "alice", &mut None);
    assert_eq!(editeur.variante_active(), Some(variante));
    assert_eq!(editeur.elements().len(), 1);
}

#[test]
fn objet_de_cao_dans_le_champ_realisateur() {
    let mut editeur = editeur_test("realisateur");
    let bulle = creer_bulle(&mut editeur, 0.0, 0.0);

    // Sélection puis création de l'objet de CAO (bouton + de l'inspecteur).
    editeur.traiter_evenement(
        EvenementTableau::Selection(bulle.clone()),
        "alice",
        &mut None,
    );
    editeur.creer_objet_cao("alice", &mut None);

    let realisateur = editeur
        .projet()
        .modele
        .champs
        .get(&bulle)
        .and_then(|champs| champs.get("elementRealisateur"))
        .cloned()
        .expect("le champ elementRealisateur est rempli");
    let reference_objet = Ref::depuis_chaine(realisateur.trim());

    // L'objet vit dans la bulle, présenté comme bouton — pas comme
    // carte sur le plateau.
    assert_eq!(editeur.elements().len(), 1, "seule la bulle est affichée");
    let Some(CorpsElement::BulleA0 {
        realisateur,
        reference_realisateur,
        ..
    }) = corps_de(&editeur, &bulle)
    else {
        panic!("la bulle doit afficher un corps A0");
    };
    assert_eq!(realisateur, "Objet de CAO");
    assert_eq!(reference_realisateur, Some(reference_objet.clone()));

    // L'intérieur de la bulle est la décomposition : l'objet
    // réalisateur n'y figure pas.
    editeur.traiter_evenement(
        EvenementTableau::Ouverture(bulle.clone()),
        "alice",
        &mut None,
    );
    assert!(editeur.elements().is_empty());

    // On entre dans l'objet (clic sur son bouton) : plateau vide.
    editeur.traiter_evenement(
        EvenementTableau::Ouverture(reference_objet.clone()),
        "alice",
        &mut None,
    );
    assert_eq!(editeur.conteneur_courant(), reference_objet);
    assert!(editeur.elements().is_empty());
}
