//! Tests de l'éditeur MOC (M1) : bulles A0 avec paramètres libres et
//! code bash début/fin, décomposition sur plusieurs niveaux,
//! restitution par rejeu du journal.

use cao_desktop::application::{Editeur, UTILITAIRES_EXECUTION, VARS_EXECUTION};
use cao_desktop::projet::{Projet, FICHIER_JOURNAL};
use cao_desktop::tableau_blanc::{CorpsElement, EvenementTableau, Outil, SensPoint};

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
fn vars_execution_sont_les_huit_de_la_doc() {
    assert_eq!(VARS_EXECUTION.len(), 8);
    let noms: Vec<&str> = VARS_EXECUTION.iter().map(|(nom, _)| *nom).collect();
    for attendu in [
        "CAO_PROGRAMME",
        "CAO_SORTIES",
        "CAO_VALEURS",
        "CAO_LIAISONS",
        "CAO_ERREURS",
        "CAO_BULLES",
        "CAO_PROJET",
        "CAO_BULLE_COURANTE",
    ] {
        assert!(noms.contains(&attendu), "{attendu} est documenté");
    }
    // Chaque variable décrit ce qu'elle stocke.
    assert!(
        VARS_EXECUTION
            .iter()
            .all(|(_, stockee)| !stockee.is_empty()),
        "chaque variable a sa description"
    );
    // L'utilitaire à formes fixes (cao-bulle) est documenté dans
    // l'inspecteur ; cao-ecrire-sortie, cao-entree et cao-parametres
    // ont une forme par point ou paramètre existant (tests dédiés
    // ci-dessous).
    assert_eq!(UTILITAIRES_EXECUTION.len(), 1);
    assert!(
        UTILITAIRES_EXECUTION
            .iter()
            .any(|utilitaire| utilitaire.nom == "cao-bulle"),
        "cao-bulle est documenté"
    );
}

#[test]
fn appels_parametres_par_parametre_existant() {
    let mut editeur = editeur_test("appels-parametres");
    let mut message = None;
    let bulle = creer_bulle(&mut editeur, "Pompe");
    editeur.traiter_evenement(
        EvenementTableau::Selection(bulle.clone()),
        "alice",
        &mut message,
    );
    editeur.ajouter_parametre("valeur constante", "12 V", "alice", &mut message);
    editeur.ajouter_parametre("pression", "3 bar", "alice", &mut message);

    // Une forme par paramètre libre (nom entre guillemets), puis les
    // formes génériques.
    let appels = editeur.appels_parametres(&bulle);
    let formes: Vec<_> = appels.iter().map(|(appel, _)| appel.as_str()).collect();
    assert!(
        formes.contains(&"cao-parametres \"valeur constante\""),
        "une forme par paramètre libre, nom entre guillemets"
    );
    assert!(formes.contains(&"cao-parametres \"pression\""));
    assert!(formes.contains(&"cao-parametres"));
    assert!(formes.contains(&"cao-parametres \"<nom>\" <ref>"));
    assert_eq!(formes[formes.len() - 2], "cao-parametres");
    assert_eq!(formes[formes.len() - 1], "cao-parametres \"<nom>\" <ref>");

    // Sans paramètre libre : les formes génériques seules.
    let vide = creer_bulle(&mut editeur, "Vide");
    assert_eq!(
        editeur
            .appels_parametres(&vide)
            .iter()
            .map(|(appel, _)| appel.as_str())
            .collect::<Vec<_>>(),
        vec!["cao-parametres", "cao-parametres \"<nom>\" <ref>"]
    );
}

#[test]
fn annuler_et_retablir() {
    let mut editeur = editeur_test("annuler-retablir");
    let mut message = None;

    // Annuler la création de la racine (seule transaction d'un projet
    // neuf) est refusé : le journal est restitué.
    let entrees_avant = editeur.projet().journal.entrees.len();
    editeur.annuler(&mut message);
    assert_eq!(
        editeur.projet().journal.entrees.len(),
        entrees_avant,
        "l'annulation de la création de la racine est refusée"
    );

    // Ctrl+Z retire la dernière transaction ; Ctrl+Y la remet. Une
    // bulle nommée, c'est deux transactions (création puis
    // renommage) : deux annulations.
    let bulle = creer_bulle(&mut editeur, "Pompe");
    assert_eq!(editeur.elements().len(), 1);
    editeur.annuler(&mut message); // le renommage
    assert_eq!(editeur.elements().len(), 1, "seul le nom est annulé");
    editeur.annuler(&mut message); // la création
    assert!(editeur.elements().is_empty(), "la création est annulée");
    editeur.retablir(&mut message);
    editeur.retablir(&mut message);
    assert_eq!(editeur.elements().len(), 1, "la création est rétablie");
    assert_eq!(
        editeur.elements()[0].reference,
        bulle,
        "le rejeu redonne la même référence"
    );

    // Une nouvelle manipulation vide la pile : le rétablissement ne
    // fait plus rien.
    editeur.annuler(&mut message);
    editeur.annuler(&mut message);
    let autre = creer_bulle(&mut editeur, "Autre");
    editeur.retablir(&mut message);
    editeur.retablir(&mut message);
    assert_eq!(
        editeur.elements().len(),
        1,
        "une nouvelle manipulation vide la pile d'annulation"
    );
    assert_eq!(editeur.elements()[0].reference, autre);

    // Annulations en chaîne, puis rétablissements dans l'ordre.
    editeur.annuler(&mut message);
    editeur.annuler(&mut message);
    assert!(editeur.elements().is_empty(), "tout est annulé");
    editeur.retablir(&mut message);
    editeur.retablir(&mut message);
    assert_eq!(editeur.elements().len(), 1, "tout est rétabli");
    assert_eq!(editeur.elements()[0].reference, autre);
}

#[test]
fn annulation_reconcilie_la_navigation() {
    let mut editeur = editeur_test("annuler-navigation");
    let mut message = None;
    let bulle = creer_bulle(&mut editeur, "Système");
    entrer(&mut editeur, &bulle);
    creer_bulle(&mut editeur, "Intérieure");
    assert_eq!(editeur.elements().len(), 1, "vue intérieure");

    // Annuler la bulle englobante depuis l'intérieur : la pile de
    // navigation ne garde que des objets vivants (une bulle nommée =
    // deux transactions : création, puis renommage).
    editeur.annuler(&mut message); // le renommage intérieur
    editeur.annuler(&mut message); // la création intérieure
    assert_eq!(editeur.elements().len(), 0);
    editeur.annuler(&mut message); // le renommage de l'englobante
    editeur.annuler(&mut message); // la création de l'englobante
    let racine = editeur.projet().racine.clone();
    let nouvelle = creer_bulle(&mut editeur, "À la racine");
    assert_eq!(
        editeur.projet().parent_de(&nouvelle).as_ref(),
        Some(&racine),
        "la navigation est retombée sur la vue racine après annulation"
    );
}

#[test]
fn appels_utilitaires_par_point_existant() {
    let mut editeur = editeur_test("appels-utilitaires");
    let mut message = None;
    let bulle = creer_bulle(&mut editeur, "Pompe");
    editeur.creer_point_pour(&bulle, "sortie", "pression", "alice", &mut message);
    editeur.creer_point_pour(&bulle, "entree", "tension", "alice", &mut message);

    // cao-ecrire-sortie : l'info seule, puis une forme par sortie.
    let sorties = editeur.appels_ecrire_sortie(&bulle);
    assert_eq!(
        sorties
            .iter()
            .map(|(appel, _)| appel.as_str())
            .collect::<Vec<_>>(),
        vec![
            "cao-ecrire-sortie \"info\"",
            "cao-ecrire-sortie \"valeur\" \"pression\"",
        ],
        "une forme par point de sortie existant (nom entre guillemets)"
    );
    // cao-entree : une forme par entrée.
    let entrees = editeur.appels_entree(&bulle);
    assert_eq!(
        entrees
            .iter()
            .map(|(appel, _)| appel.as_str())
            .collect::<Vec<_>>(),
        vec!["cao-entree \"tension\""],
        "une forme par point d'entrée existant (nom entre guillemets)"
    );
    // Sans points : l'info seule, aucune entrée.
    let vide = creer_bulle(&mut editeur, "Vide");
    assert_eq!(
        editeur
            .appels_ecrire_sortie(&vide)
            .iter()
            .map(|(appel, _)| appel.as_str())
            .collect::<Vec<_>>(),
        vec!["cao-ecrire-sortie \"info\""]
    );
    assert!(editeur.appels_entree(&vide).is_empty());
}

#[test]
fn points_nommes_uniques_par_bulle() {
    let mut editeur = editeur_test("points-nommes");
    let mut message = None;
    let bulle = creer_bulle(&mut editeur, "Pompe");

    // Nom explicite (avec espace) : c'est lui que les programmes
    // désignent (cdc §4.2).
    editeur.creer_point_nomme(
        &bulle,
        "sortie",
        "pression de travail",
        "pression",
        "alice",
        &mut message,
    );
    let point = editeur.points_de(&bulle)[0].0.clone();
    assert_eq!(editeur.nom_du_point(&point), "pression de travail");

    // Un doublon de nom est refusé, même avec un type différent.
    editeur.creer_point_nomme(
        &bulle,
        "sortie",
        "pression de travail",
        "tension",
        "alice",
        &mut message,
    );
    assert_eq!(editeur.points_de(&bulle).len(), 1, "doublon de nom refusé");

    // Deux entrées peuvent partager le même type avec des noms
    // distincts.
    editeur.creer_point_nomme(
        &bulle,
        "entree",
        "secteur",
        "tension",
        "alice",
        &mut message,
    );
    editeur.creer_point_nomme(
        &bulle,
        "entree",
        "batterie",
        "tension",
        "alice",
        &mut message,
    );
    assert_eq!(
        editeur
            .points_de(&bulle)
            .iter()
            .filter(|(_, sens, _)| *sens == SensPoint::Entree)
            .count(),
        2,
        "deux entrées de même type, noms distincts"
    );

    // Le nom vide retombe sur le type.
    editeur.creer_point_pour(&bulle, "sortie", "debit", "alice", &mut message);
    let debit = editeur
        .points_de(&bulle)
        .iter()
        .find(|(_, _, type_point)| type_point == "debit")
        .map(|(reference, _, _)| reference.clone())
        .unwrap();
    assert_eq!(editeur.nom_du_point(&debit), "debit");

    // Renommage : possible vers un nom libre, refusé vers un nom pris.
    editeur.renommer_point(&debit, "débit utile", "alice", &mut message);
    assert_eq!(editeur.nom_du_point(&debit), "débit utile");
    editeur.renommer_point(&debit, "pression de travail", "alice", &mut message);
    assert_eq!(
        editeur.nom_du_point(&debit),
        "débit utile",
        "renommage vers un nom pris refusé"
    );

    // Les formes d'appel reprennent le nom, entre guillemets.
    let appels = editeur.appels_ecrire_sortie(&bulle);
    let sorties: Vec<_> = appels.iter().map(|(appel, _)| appel.as_str()).collect();
    assert!(sorties.contains(&"cao-ecrire-sortie \"valeur\" \"pression de travail\""));
    assert!(sorties.contains(&"cao-ecrire-sortie \"valeur\" \"débit utile\""));
    let appels = editeur.appels_entree(&bulle);
    let entrees: Vec<_> = appels.iter().map(|(appel, _)| appel.as_str()).collect();
    assert!(entrees.contains(&"cao-entree \"secteur\""));
    assert!(entrees.contains(&"cao-entree \"batterie\""));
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
        CorpsElement::Point { .. } => false,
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
fn points_de_connexion_plateau_environment_et_bornage() {
    let dossier = dossier_test("points");
    let projet = Projet::nouveau(&dossier, "alice").expect("projet");
    let mut editeur = Editeur::nouveau(projet);

    // Vue initiale : les points placés appartiennent à l'environnement
    // (invisible), pas à la racine (cdc §4.2).
    editeur.choisir_outil(Outil::Point(SensPoint::Entree));
    editeur.saisir_type_point("lumiere");
    let mut message = None;
    editeur.traiter_evenement(
        EvenementTableau::CreationPoint {
            position: (-300.0, 0.0),
        },
        "alice",
        &mut message,
    );
    let points = editeur.points_du_plateau();
    assert_eq!(points.len(), 1, "le point est créé");
    assert_eq!(points[0].1, SensPoint::Entree);
    assert_eq!(points[0].2, "lumiere");
    let entree_env = points[0].0.clone();
    // Position propre, sur le plateau.
    assert_eq!(
        editeur.projet().modele.positions.get(&entree_env),
        Some(&(-300.0, 0.0))
    );

    // Le propriétaire est l'objet environnement, enfant de la racine.
    let parent = editeur
        .projet()
        .modele
        .objet_vivant(&entree_env)
        .expect("vivant")
        .parent
        .clone()
        .expect("un point a un parent");
    assert_eq!(
        editeur
            .projet()
            .modele
            .objet_vivant(&parent)
            .unwrap()
            .type_objet,
        cao_model::TypeObjet::Environnement
    );

    // Une sortie placée à gauche d'une entrée est bornée à droite.
    editeur.choisir_outil(Outil::Point(SensPoint::Sortie));
    editeur.saisir_type_point("chaleur");
    editeur.traiter_evenement(
        EvenementTableau::CreationPoint {
            position: (-400.0, 40.0),
        },
        "alice",
        &mut message,
    );
    let points = editeur.points_du_plateau();
    assert_eq!(points.len(), 2);
    let sortie_env = points[1].0.clone();
    assert_eq!(
        editeur.projet().modele.positions.get(&sortie_env),
        Some(&(-290.0, 40.0)),
        "la sortie est bornée à droite de l'entrée (marge 10)"
    );

    // Un type vide est refusé.
    editeur.saisir_type_point("  ");
    editeur.traiter_evenement(
        EvenementTableau::CreationPoint {
            position: (0.0, 0.0),
        },
        "alice",
        &mut message,
    );
    assert_eq!(editeur.points_du_plateau().len(), 2);

    // L'environnement n'apparaît pas sur le tableau : les éléments
    // sont les bulles et les points.
    let systeme = creer_bulle(&mut editeur, "Système");
    let corps: Vec<_> = editeur
        .elements()
        .iter()
        .map(|element| match &element.corps {
            CorpsElement::BulleA0 { .. } => "bulle",
            CorpsElement::Point { .. } => "point",
        })
        .collect();
    assert_eq!(corps, vec!["bulle", "point", "point"]);

    // Dans une bulle : les points placés appartiennent à la bulle.
    entrer(&mut editeur, &systeme);
    editeur.choisir_outil(Outil::Point(SensPoint::Sortie));
    editeur.saisir_type_point("fluide");
    editeur.traiter_evenement(
        EvenementTableau::CreationPoint {
            position: (200.0, 0.0),
        },
        "alice",
        &mut message,
    );
    let sortie_bulle = editeur.points_du_plateau()[0].0.clone();
    assert_eq!(editeur.points_de(&systeme).len(), 1);

    // Déplacer une entrée à droite d'une sortie : bornée à gauche.
    editeur.choisir_outil(Outil::Point(SensPoint::Entree));
    editeur.saisir_type_point("tension");
    editeur.traiter_evenement(
        EvenementTableau::CreationPoint {
            position: (0.0, 80.0),
        },
        "alice",
        &mut message,
    );
    let entree_bulle = editeur.points_du_plateau()[1].0.clone();
    editeur.traiter_evenement(
        EvenementTableau::Deplacement {
            reference: entree_bulle.clone(),
            position: (500.0, 80.0),
        },
        "alice",
        &mut message,
    );
    assert_eq!(
        editeur.projet().modele.positions.get(&entree_bulle),
        Some(&(190.0, 80.0)),
        "l'entrée ne passe pas à droite de la sortie"
    );

    // Le type se redéfinit, le point se supprime.
    editeur.changer_type_point(&entree_bulle, "courant", "alice", &mut message);
    assert_eq!(editeur.champ_de(&entree_bulle, "typePoint"), "courant");
    editeur.supprimer_point(&sortie_bulle, "alice", &mut message);
    assert_eq!(editeur.points_de(&systeme).len(), 1);

    // Création depuis l'inspecteur de la bulle (deuxième chemin) :
    // position par défaut, entrées à gauche, sorties à droite.
    editeur.creer_point_pour(&systeme, "sortie", "fluide", "alice", &mut message);
    let points = editeur.points_de(&systeme);
    assert_eq!(points.len(), 2);
    let sortie_inspecteur = points[1].0.clone();
    assert_eq!(points[1].1, SensPoint::Sortie);
    assert_eq!(
        editeur.projet().modele.positions.get(&sortie_inspecteur),
        Some(&(250.0, -60.0)),
        "première sortie : x = 250, y = -60"
    );

    // En remontant, les points de la bulle s'affichent sur ses bords
    // (vue externe).
    editeur.remonter();
    let elements = editeur.elements();
    let bulle_affichee = elements
        .iter()
        .find(|element| element.reference == systeme)
        .expect("la bulle est affichée à la racine");
    assert_eq!(bulle_affichee.points.len(), 2, "pastilles sur la bulle");
    assert_eq!(bulle_affichee.points[0].type_point, "courant");
    assert_eq!(bulle_affichee.points[1].type_point, "fluide");

    // Fermer / rouvrir : l'environnement, ses points, le point de la
    // bulle et les positions sont restitués par rejeu.
    editeur.enregistrer().expect("enregistrement");
    let rouvert = Projet::ouvrir(&dossier.join(FICHIER_JOURNAL)).expect("réouverture");
    let editeur_2 = Editeur::nouveau(rouvert);
    assert_eq!(editeur_2.points_du_plateau().len(), 2, "points racine");
    let points_systeme = editeur_2.points_de(&systeme);
    assert_eq!(points_systeme.len(), 2, "points de la bulle");
    assert_eq!(points_systeme[0].1, SensPoint::Entree);
    assert_eq!(points_systeme[0].2, "courant");
    assert_eq!(points_systeme[1].1, SensPoint::Sortie);
    assert_eq!(points_systeme[1].2, "fluide");
    assert_eq!(
        editeur_2.projet().modele.positions.get(&entree_bulle),
        Some(&(190.0, 80.0))
    );
}

#[test]
fn cables_traces_noeuds_segments_et_cascade() {
    let dossier = dossier_test("cables");
    let projet = Projet::nouveau(&dossier, "alice").expect("projet");
    let mut editeur = Editeur::nouveau(projet);
    let mut message = None;

    // Quatre points sur la vue initiale (environnement) : les
    // entrées à gauche, la sortie à droite (cdc §4.2).
    editeur.choisir_outil(Outil::Point(SensPoint::Sortie));
    editeur.saisir_type_point("tension");
    editeur.traiter_evenement(
        EvenementTableau::CreationPoint {
            position: (200.0, 0.0),
        },
        "alice",
        &mut message,
    );
    editeur.choisir_outil(Outil::Point(SensPoint::Entree));
    editeur.traiter_evenement(
        EvenementTableau::CreationPoint {
            position: (-200.0, 0.0),
        },
        "alice",
        &mut message,
    );
    editeur.saisir_type_point("courant");
    editeur.traiter_evenement(
        EvenementTableau::CreationPoint {
            position: (-200.0, 120.0),
        },
        "alice",
        &mut message,
    );
    editeur.saisir_type_point("tension");
    editeur.traiter_evenement(
        EvenementTableau::CreationPoint {
            position: (-200.0, -120.0),
        },
        "alice",
        &mut message,
    );
    let points = editeur.points_du_plateau();
    let sortie = points[0].0.clone();
    let entree_1 = points[1].0.clone();
    let entree_courant = points[2].0.clone();
    let entree_2 = points[3].0.clone();

    // Outil câble : le tracé part d'une sortie, pas d'une entrée.
    editeur.choisir_outil(Outil::Cable);
    editeur.traiter_evenement(
        EvenementTableau::ClicPoint(entree_1.clone()),
        "alice",
        &mut message,
    );
    assert!(
        editeur.cables_du_plateau().is_empty(),
        "pas de départ sur une entrée"
    );

    // Tracé : sortie → nœud → arrivée.
    editeur.traiter_evenement(
        EvenementTableau::ClicPoint(sortie.clone()),
        "alice",
        &mut message,
    );
    editeur.traiter_evenement(
        EvenementTableau::ClicFond {
            position: (-50.0, 30.0),
        },
        "alice",
        &mut message,
    );
    // Arrivée d'un type différent : refusée, le tracé continue.
    editeur.traiter_evenement(
        EvenementTableau::ClicPoint(entree_courant.clone()),
        "alice",
        &mut message,
    );
    assert!(
        editeur.cables_du_plateau().is_empty(),
        "types différents refusés"
    );
    // Arrivée de même type : le câble est créé, avec son nœud.
    editeur.traiter_evenement(
        EvenementTableau::ClicPoint(entree_1.clone()),
        "alice",
        &mut message,
    );
    let cables = editeur.cables_du_plateau();
    assert_eq!(cables.len(), 1, "câble créé");
    let cable_1 = cables[0].reference.clone();
    assert_eq!(
        cables[0].chemin,
        vec![(200.0, 0.0), (-50.0, 30.0), (-200.0, 0.0)],
        "chemin : sortie, nœud, entrée"
    );
    assert_eq!(
        cables[0].courbes,
        vec![false, false],
        "segments droits par défaut"
    );

    // Un câble peut partir d'une pastille de bulle (vue externe) :
    // sa position de départ est celle de la pastille sur le bord.
    let bulle = creer_bulle(&mut editeur, "Module");
    editeur.creer_point_pour(&bulle, "sortie", "tension", "alice", &mut message);
    // Position de la bulle (60, 40) : première pastille de sortie à
    // (60 + 120, 40 - 75 + 75) = (180, 40).
    editeur.traiter_evenement(
        EvenementTableau::ClicPoint(editeur.points_de(&bulle)[0].0.clone()),
        "alice",
        &mut message,
    );
    editeur.traiter_evenement(
        EvenementTableau::ClicPoint(entree_2.clone()),
        "alice",
        &mut message,
    );
    let cables = editeur.cables_du_plateau();
    assert_eq!(cables.len(), 2, "câble depuis la pastille");
    assert_eq!(cables[1].chemin[0], (180.0, 40.0), "départ sur la pastille");

    // Bascule du type d'un segment : droit ↔ courbé.
    editeur.traiter_evenement(
        EvenementTableau::ClicSegment {
            cable: cable_1.clone(),
            index: 0,
        },
        "alice",
        &mut message,
    );
    assert_eq!(
        editeur
            .projet()
            .modele
            .cables
            .get(&cable_1)
            .and_then(|cable| cable.types_segments.get(&0)),
        Some(&"courbe".to_string()),
        "segment 0 courbé"
    );
    editeur.traiter_evenement(
        EvenementTableau::ClicSegment {
            cable: cable_1.clone(),
            index: 0,
        },
        "alice",
        &mut message,
    );
    assert!(
        editeur
            .projet()
            .modele
            .cables
            .get(&cable_1)
            .is_none_or(|cable| {
                cable.types_segments.get(&0).map(String::as_str) != Some("courbe")
            }),
        "segment 0 redevenu droit"
    );

    // Supprimer un point supprime les câbles qui s'y raccordent.
    editeur.supprimer_point(&entree_1, "alice", &mut message);
    assert_eq!(
        editeur.cables_du_plateau().len(),
        1,
        "le câble raccordé à l'entrée supprimée disparaît"
    );

    // Fermer / rouvrir : le câble restant est restitué par rejeu.
    editeur.enregistrer().expect("enregistrement");
    let rouvert = Projet::ouvrir(&dossier.join(FICHIER_JOURNAL)).expect("réouverture");
    let editeur_2 = Editeur::nouveau(rouvert);
    let cables = editeur_2.cables_du_plateau();
    assert_eq!(cables.len(), 1);
    assert_eq!(
        cables[0].chemin,
        vec![(180.0, 40.0), (-200.0, -120.0)],
        "chemin restitué"
    );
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

#[test]
fn bibliotheque_enregistrement_insertion_et_manifeste() {
    let lib = dossier_test("biblio-lib");
    let dossier = dossier_test("biblio-projet");
    let projet = Projet::nouveau(&dossier, "alice").expect("projet");
    let mut editeur = Editeur::nouveau(projet);
    editeur.definir_bibliotheque(&lib);

    // Une bulle « Pompe » : une sous-bulle et un point d'entrée.
    let pompe = creer_bulle(&mut editeur, "Pompe");
    entrer(&mut editeur, &pompe);
    let moteur = creer_bulle(&mut editeur, "Moteur");
    editeur.choisir_outil(Outil::Point(SensPoint::Entree));
    editeur.saisir_type_point("tension");
    let mut message = None;
    editeur.traiter_evenement(
        EvenementTableau::CreationPoint {
            position: (-250.0, 0.0),
        },
        "alice",
        &mut message,
    );
    assert_eq!(editeur.points_du_plateau().len(), 1);

    // Enregistrement de la bulle sélectionnée dans la bibliothèque.
    editeur.remonter();
    editeur.traiter_evenement(
        EvenementTableau::Selection(pompe.clone()),
        "alice",
        &mut None,
    );
    editeur.saisir_nom("Pompe");
    editeur.enregistrer_dans_bibliotheque(&mut message);
    assert!(lib.join("Pompe.json").exists(), "fichier de la fonction");
    assert!(editeur.noms_bibliotheque().contains(&"Pompe".to_string()));
    let _ = moteur;

    // Second projet, même bibliothèque : insertion de « Pompe ».
    let dossier_2 = dossier_test("biblio-projet-2");
    let projet_2 = Projet::nouveau(&dossier_2, "bob").expect("projet 2");
    let mut editeur_2 = Editeur::nouveau(projet_2);
    editeur_2.definir_bibliotheque(&lib);
    let mut message = None;
    editeur_2.inserer_de_bibliotheque("Pompe", "bob", &mut message);

    let elements = editeur_2.elements();
    assert_eq!(elements.len(), 1, "la bulle insérée est sur le plateau");
    let inseree = elements[0].reference.clone();
    assert_eq!(
        editeur_2
            .projet()
            .modele
            .objet_vivant(&inseree)
            .and_then(|objet| objet.nom.clone()),
        Some("Pompe".to_string()),
        "la racine porte le nom de la fonction"
    );
    assert_eq!(
        editeur_2.projet().modele.champs.get(&inseree).unwrap()["~fonction"],
        "Pompe",
        "marqueur de provenance"
    );

    // Le contenu suit : sous-bulle + point de connexion.
    entrer(&mut editeur_2, &inseree);
    let enfants = editeur_2.projet().enfants_vivants(&inseree);
    assert_eq!(enfants.len(), 2, "une sous-bulle et un point");
    assert_eq!(editeur_2.points_du_plateau().len(), 1);

    // Le manifeste d'imports vit à côté du journal du projet.
    let manifeste_texte =
        std::fs::read_to_string(dossier_2.join("bibliotheque.json")).expect("manifeste");
    assert!(manifeste_texte.contains("Pompe"), "import noté");

    // La réouverture du projet rejoue l'insertion.
    editeur_2.remonter();
    editeur_2.enregistrer().expect("enregistrement sur disque");
    let rouvert = Projet::ouvrir(&dossier_2.join(FICHIER_JOURNAL)).expect("réouverture");
    assert_eq!(
        rouvert.enfants_vivants(&rouvert.racine.clone()).len(),
        1,
        "la bulle insérée est reconstituée par rejeu"
    );
    assert!(
        rouvert
            .enfants_vivants(&rouvert.racine.clone())
            .contains(&inseree),
        "même référence après rejeu"
    );
}

#[test]
fn sens_effectif_des_points_rapportes_dans_une_bulle() {
    let mut editeur = editeur_test("sens-effectif");
    let mut message = None;
    let systeme = creer_bulle(&mut editeur, "Système");
    entrer(&mut editeur, &systeme);

    // Les points de la bulle regardée : une entrée à gauche, une
    // sortie à droite (cdc §4.2).
    editeur.choisir_outil(Outil::Point(SensPoint::Entree));
    editeur.saisir_type_point("tension");
    editeur.traiter_evenement(
        EvenementTableau::CreationPoint {
            position: (-300.0, 0.0),
        },
        "alice",
        &mut message,
    );
    editeur.choisir_outil(Outil::Point(SensPoint::Sortie));
    editeur.traiter_evenement(
        EvenementTableau::CreationPoint {
            position: (300.0, 0.0),
        },
        "alice",
        &mut message,
    );
    let points = editeur.points_du_plateau();
    assert_eq!(points[0].1, SensPoint::Entree);
    assert_eq!(points[1].1, SensPoint::Sortie);
    let entree_systeme = points[0].0.clone();
    let sortie_systeme = points[1].0.clone();

    // Une sous-bulle avec une entrée et une sortie.
    let moteur = creer_bulle(&mut editeur, "Moteur");
    editeur.creer_point_pour(&moteur, "entree", "tension", "alice", &mut message);
    editeur.creer_point_pour(&moteur, "sortie", "tension", "alice", &mut message);
    let entree_moteur = editeur.points_de(&moteur)[0].0.clone();
    let sortie_moteur = editeur.points_de(&moteur)[1].0.clone();

    // Vu depuis l'intérieur, l'entrée de la bulle regardée est une
    // source : le tracé part d'elle vers l'entrée de la sous-bulle.
    editeur.choisir_outil(Outil::Cable);
    editeur.traiter_evenement(
        EvenementTableau::ClicPoint(entree_systeme.clone()),
        "alice",
        &mut message,
    );
    editeur.traiter_evenement(
        EvenementTableau::ClicPoint(entree_moteur),
        "alice",
        &mut message,
    );
    assert_eq!(
        editeur.cables_du_plateau().len(),
        1,
        "entrée de la bulle → entrée de la sous-bulle"
    );

    // Sa sortie est un puits : le tracé ne peut pas en partir.
    editeur.traiter_evenement(
        EvenementTableau::ClicPoint(sortie_systeme.clone()),
        "alice",
        &mut message,
    );
    assert_eq!(
        editeur.cables_du_plateau().len(),
        1,
        "pas de départ sur la sortie de la bulle regardée"
    );
    editeur.annuler_trace();

    // ... mais elle reçoit la sortie de la sous-bulle.
    editeur.traiter_evenement(
        EvenementTableau::ClicPoint(sortie_moteur),
        "alice",
        &mut message,
    );
    editeur.traiter_evenement(
        EvenementTableau::ClicPoint(sortie_systeme),
        "alice",
        &mut message,
    );
    assert_eq!(
        editeur.cables_du_plateau().len(),
        2,
        "sortie de la sous-bulle → sortie de la bulle"
    );
}

#[test]
fn run_affiche_les_sorties_sous_les_bulles() {
    if !cao_run::docker_disponible() {
        eprintln!("Docker absent : test sauté (NF-9).");
        return;
    }
    let mut editeur = editeur_test("run");
    let mut message = None;
    // Deux bulles programmées et reliées par un câble : la première
    // émet par sa sortie « pression », la deuxième la reçoit sur son
    // entrée du même nom (cdc §4.6).
    let premiere = creer_bulle(&mut editeur, "Premiere");
    editeur.saisir_champ(
        "codeDebut",
        "cao-ecrire-sortie \"pression : 3 bar\" \"pression\"",
    );
    editeur.publier_champ("codeDebut", "alice", &mut message);
    editeur.creer_point_pour(&premiere, "sortie", "pression", "alice", &mut message);
    let deuxieme = creer_bulle(&mut editeur, "Deuxieme");
    editeur.saisir_champ(
        "codeDebut",
        "cao-ecrire-sortie \"reçu : $(cao-entree \"pression\")\"",
    );
    editeur.publier_champ("codeDebut", "alice", &mut message);
    editeur.creer_point_pour(&deuxieme, "entree", "pression", "alice", &mut message);
    // Le câble : sortie de la première -> entrée de la deuxième.
    editeur.choisir_outil(Outil::Cable);
    let sortie = editeur.points_de(&premiere)[0].0.clone();
    let entree = editeur.points_de(&deuxieme)[0].0.clone();
    editeur.traiter_evenement(EvenementTableau::ClicPoint(sortie), "alice", &mut message);
    editeur.traiter_evenement(EvenementTableau::ClicPoint(entree), "alice", &mut message);
    assert_eq!(editeur.cables_du_plateau().len(), 1, "câble tracé");

    editeur.lancer_run(&mut message);

    let sorties_de = |reference: &cao_model::Ref| -> Vec<String> {
        editeur
            .elements()
            .into_iter()
            .find(|element| element.reference == *reference)
            .and_then(|element| match element.corps {
                CorpsElement::BulleA0 { sorties, .. } => Some(sorties),
                _ => None,
            })
            .unwrap_or_default()
    };
    assert_eq!(
        sorties_de(&premiere),
        vec!["#1 pression : 3 bar".to_string()],
        "la sortie s'affiche sous la bulle émettrice"
    );
    assert_eq!(
        sorties_de(&deuxieme),
        vec!["#2 reçu : pression : 3 bar".to_string()],
        "l'entrée arrive par le câble : la valeur de la sortie reliée"
    );
}
