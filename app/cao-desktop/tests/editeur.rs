//! Tests de l'éditeur MOC (M1) : bulles A0 avec paramètres libres et
//! code bash début/fin, décomposition sur plusieurs niveaux,
//! restitution par rejeu du journal.

use cao_desktop::application::{Editeur, VARS_EXECUTION};
use cao_desktop::projet::{Projet, FICHIER_JOURNAL};
use cao_desktop::tableau_blanc::{CorpsElement, EvenementTableau, SensPoint};

/// Un dossier de test jetable.
fn dossier_test(nom: &str) -> std::path::PathBuf {
    let dossier = std::env::temp_dir().join(format!(
        "cao-desktop-editeur-{nom}-{}",
        uuid::Uuid::now_v7().simple()
    ));
    std::fs::create_dir_all(&dossier).expect("création du dossier de test");
    dossier
}

/// Crée un éditeur sur un projet neuf du dossier temporaire.
fn editeur_test(nom: &str) -> Editeur {
    let dossier = dossier_test(nom);
    let projet = Projet::nouveau(&dossier, "alice").expect("création du projet");
    Editeur::nouveau(projet)
}

/// Crée une bulle nommée sur le plateau courant.
fn creer_bulle(editeur: &mut Editeur, nom: &str) -> cao_model::Ref {
    let mut message = None;
    editeur.traiter_evenement(
        EvenementTableau::Creation {
            position: (60.0, 40.0),
        },
        "alice",
        &mut message,
    );
    let reference = editeur
        .selection()
        .expect("la bulle est sélectionnée")
        .clone();
    editeur.saisir_nom(nom);
    editeur.renommer_selection("alice", &mut message);
    reference
}

/// Entre dans une bulle par le double-clic (comme dans l'interface).
fn entrer(editeur: &mut Editeur, reference: &cao_model::Ref) {
    editeur.traiter_evenement(
        EvenementTableau::Ouverture(reference.clone()),
        "alice",
        &mut None,
    );
}

#[test]
fn vars_execution_sont_les_quatre_de_la_doc() {
    assert_eq!(VARS_EXECUTION.len(), 4);
    assert!(VARS_EXECUTION.contains(&"CAO_PROGRAMME"));
    assert!(VARS_EXECUTION.contains(&"CAO_SORTIES"));
    assert!(VARS_EXECUTION.contains(&"CAO_PROJET"));
    assert!(VARS_EXECUTION.contains(&"CAO_BULLE_COURANTE"));
}

#[test]
fn decomposition_trois_niveaux_et_parametres_libres() {
    let mut editeur = editeur_test("niveaux");
    assert_eq!(editeur.elements().len(), 0, "le projet neuf est vide");

    // Niveau 1 : une bulle avec action et contrainte.
    let systeme = creer_bulle(&mut editeur, "Système");
    editeur.saisir_champ("action", "Pomper le fluide");
    editeur.publier_champ("action", "alice", &mut None);
    editeur.saisir_champ("contrainteEnergie", "220 V alternatif");
    editeur.publier_champ("contrainteEnergie", "alice", &mut None);

    // Niveau 2 : on entre dans la bulle et on y crée une sous-bulle.
    entrer(&mut editeur, &systeme);
    assert_eq!(editeur.conteneur_courant(), systeme);
    assert_eq!(editeur.elements().len(), 0, "la bulle neuve est vide");
    let sous_systeme = creer_bulle(&mut editeur, "Sous-système");

    // Niveau 3.
    entrer(&mut editeur, &sous_systeme);
    let element = creer_bulle(&mut editeur, "Élément");
    assert_eq!(editeur.conteneur_courant(), sous_systeme);

    // Paramètres libres sur l'élément du niveau 3.
    editeur.saisir_champ("tension", "12 V");
    editeur.publier_champ("tension", "alice", &mut None);
    assert_eq!(
        editeur.parametres_libres(&element),
        vec![("tension".to_string(), "12 V".to_string())],
        "« tension » est un paramètre libre"
    );

    // Un nom réservé ne devient jamais un paramètre libre.
    editeur.saisir_champ("action", "piratage");
    editeur.publier_champ("action", "alice", &mut None);
    assert_eq!(editeur.champ_de(&element, "action"), "piratage");
    assert!(
        !editeur
            .parametres_libres(&element)
            .iter()
            .any(|(nom, _)| nom == "action"),
        "« action » reste un champ de base"
    );

    // La suppression vide la valeur : le paramètre disparaît.
    editeur.supprimer_parametre("tension", "alice", &mut None);
    assert!(editeur.parametres_libres(&element).is_empty());
    assert_eq!(editeur.champ_de(&element, "tension"), "");

    // Remontée : le niveau 2 montre la sous-bulle, pas l'élément.
    editeur.remonter();
    assert_eq!(editeur.conteneur_courant(), systeme);
    let refs: Vec<_> = editeur
        .elements()
        .iter()
        .map(|e| e.reference.clone())
        .collect();
    assert_eq!(refs, vec![sous_systeme]);
}

#[test]
fn code_bash_multiligne_est_stocke_et_signale_sur_la_bulle() {
    let mut editeur = editeur_test("code-bash");
    let bulle = creer_bulle(&mut editeur, "Bulle programmée");
    assert!(
        editeur.elements().iter().all(|e| !corps_a_code(&e.corps)),
        "sans code, pas de badge"
    );

    // Un code de début multi-lignes.
    let code = "echo a\necho b";
    editeur.saisir_champ("codeDebut", code);
    editeur.publier_champ("codeDebut", "alice", &mut None);
    assert_eq!(editeur.champ_de(&bulle, "codeDebut"), code);

    // Le badge bash apparaît sur la bulle affichée.
    assert!(
        editeur
            .elements()
            .iter()
            .any(|e| e.reference == bulle && corps_a_code(&e.corps)),
        "la bulle porte le badge bash"
    );

    // Dans le journal, le saut de ligne est échappé (spec-journal §7.3).
    let texte = editeur.projet().journal.serialiser();
    assert!(texte.contains("\\n"), "le saut de ligne est échappé");
    assert!(texte.contains("codeDebut"), "le champ est historisé");
}

/// Indique si un corps de bulle porte le badge bash.
fn corps_a_code(corps: &CorpsElement) -> bool {
    match corps {
        CorpsElement::BulleA0 { a_code, .. } => *a_code,
    }
}

#[test]
fn fermer_rouvrir_restitue_le_tableau_et_les_champs() {
    let dossier = dossier_test("rouvrir");
    let auteur = "alice";
    let mut projet = Projet::nouveau(&dossier, auteur).expect("projet");
    let racine = projet.racine.clone();

    // Construction manuelle : deux bulles dont une avec code et paramètre.
    let mut transaction = cao_history::Transaction::nouvelle(auteur, &projet.modele);
    let bulle_1 = transaction
        .creer_objet(&racine, cao_model::TypeObjet::BulleA0)
        .expect("bulle 1");
    let bulle_2 = transaction
        .creer_objet(&bulle_1, cao_model::TypeObjet::BulleA0)
        .expect("bulle 2");
    transaction
        .renommer_objet(&bulle_1, "Système")
        .expect("nom 1");
    transaction
        .renommer_objet(&bulle_2, "Sous-bulle")
        .expect("nom 2");
    transaction
        .definir_champ(&bulle_1, "action", "Pomper")
        .expect("action");
    transaction
        .definir_champ(&bulle_1, "codeDebut", "echo a\necho b")
        .expect("code début");
    transaction
        .definir_champ(&bulle_1, "tension", "12 V")
        .expect("paramètre libre");
    transaction
        .deplacer_objet(&bulle_2, 80.0, -30.0)
        .expect("déplacement");
    projet.appliquer(transaction).expect("application");
    projet.enregistrer().expect("enregistrement");

    // Réouverture : un éditeur neuf restitue tout par rejeu.
    let rouvert = Projet::ouvrir(&dossier.join(FICHIER_JOURNAL)).expect("réouverture");
    let mut editeur = Editeur::nouveau(rouvert);
    let elements = editeur.elements();
    assert_eq!(elements.len(), 1, "seule bulle_1 est sur la racine");
    assert_eq!(elements[0].reference, bulle_1);
    assert_eq!(
        editeur.champ_de(&bulle_1, "action"),
        "Pomper",
        "l'action est restituée"
    );
    assert_eq!(
        editeur.champ_de(&bulle_1, "codeDebut"),
        "echo a\necho b",
        "le code multi-lignes est restitué"
    );
    assert_eq!(
        editeur.parametres_libres(&bulle_1),
        vec![("tension".to_string(), "12 V".to_string())],
        "le paramètre libre est restitué"
    );
    assert!(
        corps_a_code(&elements[0].corps),
        "le badge bash est restitué"
    );

    // La sous-bulle est dans bulle_1, à sa position.
    entrer(&mut editeur, &bulle_1);
    let enfants = editeur.elements();
    assert_eq!(enfants.len(), 1);
    assert_eq!(enfants[0].reference, bulle_2);
    assert_eq!(enfants[0].position, (80.0, -30.0));
}

#[test]
fn points_de_connexion_edition_heritage_et_rouverture() {
    let dossier = dossier_test("points");
    let projet = Projet::nouveau(&dossier, "alice").expect("projet");
    let mut editeur = Editeur::nouveau(projet);
    let systeme = creer_bulle(&mut editeur, "Système");
    assert!(editeur.points_de(&systeme).is_empty());

    // Deux points : une entrée tension, une sortie fluide.
    editeur.creer_point_connexion("entree", "tension", "alice", &mut None);
    editeur.creer_point_connexion("sortie", "fluide", "alice", &mut None);
    let points = editeur.points_de(&systeme);
    assert_eq!(points.len(), 2);
    assert_eq!(points[0].sens, SensPoint::Entree);
    assert_eq!(points[0].type_point, "tension");
    assert_eq!(points[1].sens, SensPoint::Sortie);
    assert_eq!(points[1].type_point, "fluide");

    // Les pastilles voyagent avec l'élément affiché.
    let elements = editeur.elements();
    assert_eq!(elements[0].points.len(), 2);

    // Un type vide est refusé.
    editeur.creer_point_connexion("entree", "  ", "alice", &mut None);
    assert_eq!(editeur.points_de(&systeme).len(), 2);

    // Le type se redéfinit (champ typePoint).
    let entree = points[0].reference.clone();
    editeur.changer_type_point(&entree, "courant", "alice", &mut None);
    assert_eq!(editeur.champ_de(&entree, "typePoint"), "courant");
    assert_eq!(editeur.points_de(&systeme)[0].type_point, "courant");

    // Suppression d'un point : historisée, la pastille disparaît.
    editeur.supprimer_point(&points[1].reference, "alice", &mut None);
    assert_eq!(editeur.points_de(&systeme).len(), 1);

    // Héritage : en entrant dans la bulle, ses points restent ceux
    // que le tableau enfant affiche en bords (cdc §4.2).
    entrer(&mut editeur, &systeme);
    assert_eq!(editeur.conteneur_courant(), systeme);
    let herites = editeur.points_de(&editeur.conteneur_courant());
    assert_eq!(herites.len(), 1);
    assert_eq!(herites[0].sens, SensPoint::Entree);
    // Une sous-bulle vit à côté, sans hériter des points du parent
    // (ils appartiennent à la bulle, pas au plateau).
    let sous_bulle = creer_bulle(&mut editeur, "Sous-bulle");
    assert!(editeur.points_de(&sous_bulle).is_empty());

    // Fermer / rouvrir : les points sont restitués par rejeu.
    editeur.enregistrer().expect("enregistrement");
    let chemin = dossier.join(FICHIER_JOURNAL);
    let rouvert = Projet::ouvrir(&chemin).expect("réouverture");
    let editeur_2 = Editeur::nouveau(rouvert);
    let points = editeur_2.points_de(&systeme);
    assert_eq!(points.len(), 1);
    assert_eq!(points[0].sens, SensPoint::Entree);
    assert_eq!(points[0].type_point, "courant");
}

#[test]
fn variantes_du_conteneur_courant() {
    let mut editeur = editeur_test("variantes");
    let principale = editeur.plateau();
    assert!(editeur.variantes().is_empty());

    editeur.creer_variante("alice", &mut None);
    assert_eq!(editeur.variantes().len(), 1);
    let variante = editeur.variante_active().expect("variante active");
    assert_eq!(
        editeur.plateau(),
        variante,
        "la variante devient le plateau"
    );

    // Une bulle créée ici vit dans la variante, pas dans la vue principale.
    let bulle = creer_bulle(&mut editeur, "Dans la variante");

    // Retour à la vue principale par navigation arrière.
    editeur.naviguer_variante(false, "alice");
    assert_eq!(editeur.plateau(), principale);
    assert!(editeur.variante_active().is_none());
    assert!(
        !editeur.elements().iter().any(|e| e.reference == bulle),
        "la bulle de la variante n'est pas dans la vue principale"
    );
}
