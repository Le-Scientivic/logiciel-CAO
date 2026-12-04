//! Tests de la gestion de projet : créer, rouvrir, restituer.

use cao_desktop::projet::{ErreurProjet, Projet, FICHIER_JOURNAL};
use cao_history::Transaction;
use cao_model::TypeObjet;
use std::path::Path;

/// Un dossier de test jetable.
fn dossier_test(nom: &str) -> std::path::PathBuf {
    let dossier = std::env::temp_dir().join(format!(
        "cao-desktop-test-{nom}-{}",
        uuid::Uuid::now_v7().simple()
    ));
    std::fs::create_dir_all(&dossier).expect("création du dossier de test");
    dossier
}

#[test]
fn nouveau_projet_possede_sa_racine_et_son_fichier() {
    let dossier = dossier_test("nouveau");
    let projet = Projet::nouveau(&dossier, "alice").expect("création du projet");

    assert!(
        dossier.join(FICHIER_JOURNAL).exists(),
        "le fichier journal est écrit"
    );
    assert!(!projet.modifie, "le projet neuf vient d'être enregistré");
    assert_eq!(
        projet.modele.objets.len(),
        1,
        "seul le conteneur racine existe"
    );
    assert!(projet.racine.comme_chaine() != "racine");

    // Un second projet dans le même dossier est refusé.
    let erreur = Projet::nouveau(&dossier, "alice").expect_err("déjà existant");
    assert!(matches!(erreur, ErreurProjet::DejaExistant));
}

#[test]
fn cycle_complet_creer_deplacer_rouvrir() {
    let dossier = dossier_test("cycle");
    let auteur = "alice";

    // Création du projet et de trois bulles, dont une renommée puis
    // déplacée, et une supprimée.
    let mut projet = Projet::nouveau(&dossier, auteur).expect("projet");
    let racine = projet.racine.clone();

    let mut transaction = Transaction::nouvelle(auteur, &projet.modele);
    let bulle_1 = transaction
        .creer_objet(&racine, TypeObjet::BulleA0)
        .expect("bulle 1");
    let bulle_2 = transaction
        .creer_objet(&racine, TypeObjet::BulleA0)
        .expect("bulle 2");
    transaction
        .deplacer_objet(&bulle_1, 120.0, -40.0)
        .expect("déplacement");
    transaction
        .renommer_objet(&bulle_1, "Pompe hydraulique")
        .expect("renommage");
    transaction.supprimer_objet(&bulle_2).expect("suppression");
    projet.appliquer(transaction).expect("application");

    let enfants = projet.enfants_vivants(&racine);
    assert_eq!(enfants.len(), 1, "bulle_2 est supprimée");
    assert_eq!(
        projet
            .modele
            .objet_vivant(&bulle_1)
            .and_then(|objet| objet.nom.clone()),
        Some("Pompe hydraulique".to_string())
    );

    projet.enregistrer().expect("enregistrement");

    // Réouverture : le journal rejoué restitue le tableau blanc.
    let rouvert = Projet::ouvrir(&dossier.join(FICHIER_JOURNAL)).expect("réouverture");
    assert_eq!(rouvert.racine, projet.racine, "la racine est la même");
    assert_eq!(rouvert.enfants_vivants(&rouvert.racine).len(), 1);
    assert_eq!(
        rouvert.modele.positions.get(&bulle_1),
        Some(&(120.0, -40.0)),
        "la position est restituée"
    );
    assert_eq!(
        rouvert
            .modele
            .objet_vivant(&bulle_1)
            .and_then(|objet| objet.nom.clone()),
        Some("Pompe hydraulique".to_string()),
        "le nom est restitué"
    );
}

#[test]
fn compaction_du_projet_disparait_les_traces() {
    let dossier = dossier_test("compaction");
    let auteur = "alice";
    let mut projet = Projet::nouveau(&dossier, auteur).expect("projet");
    let racine = projet.racine.clone();

    let mut transaction = Transaction::nouvelle(auteur, &projet.modele);
    let bulle = transaction
        .creer_objet(&racine, TypeObjet::BulleA0)
        .expect("bulle");
    transaction.renommer_objet(&bulle, "un").expect("nom 1");
    transaction.renommer_objet(&bulle, "deux").expect("nom 2");
    projet.appliquer(transaction).expect("application");

    let avant = projet.journal.entrees.len();
    let resultat = projet.compacter(auteur).expect("compaction");
    assert!(resultat.entrees_apres < avant, "le journal rétrécit");
    projet.enregistrer().expect("enregistrement");

    let texte = std::fs::read_to_string(dossier.join(FICHIER_JOURNAL)).expect("relecture");
    assert!(
        !texte.contains("\"un\""),
        "le renommage écrasé a disparu du fichier"
    );
    assert!(texte.contains("# convergence"), "la marque est posée");

    // Le projet compacté se rouvre et garde son état.
    let rouvert = Projet::ouvrir(&dossier.join(FICHIER_JOURNAL)).expect("réouverture");
    assert_eq!(
        rouvert
            .modele
            .objet_vivant(&bulle)
            .and_then(|objet| objet.nom.clone()),
        Some("deux".to_string())
    );
}

#[test]
fn ouverture_refuse_un_journal_sans_racine() {
    let dossier = dossier_test("sans-racine");
    let chemin = dossier.join(FICHIER_JOURNAL);
    std::fs::write(&chemin, "fmlog v1\n").expect("écriture");
    let erreur = Projet::ouvrir(&chemin).expect_err("aucune racine");
    assert!(matches!(erreur, ErreurProjet::SansRacine));
    let _ = Path::new(&chemin).exists();
}
