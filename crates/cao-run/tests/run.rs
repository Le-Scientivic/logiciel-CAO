//! Test d'intégration du Run : trois bulles chaînées dans un vrai
//! conteneur Docker (sauté si Docker est absent du poste, NF-9).

use cao_history::{rejouer, Transaction};
use cao_journal::Journal;
use cao_model::{Ref, TypeObjet};
use cao_run::{bulles_du_plateau, docker_disponible, executer, lire_resultats, preparer};

fn dossier_test() -> std::path::PathBuf {
    let dossier =
        std::env::temp_dir().join(format!("cao-run-it-{}", uuid::Uuid::now_v7().simple()));
    std::fs::create_dir_all(&dossier).expect("dossier de test");
    dossier
}

fn rejoue(transaction: &Transaction) -> cao_history::Modele {
    rejouer(&Journal {
        version: 1,
        marque_convergence: None,
        entrees: transaction.entrees(),
    })
    .expect("rejeu")
}

#[test]
fn trois_bulles_chainees_dans_docker() {
    if !docker_disponible() {
        eprintln!("Docker absent : test sauté (NF-9).");
        return;
    }
    // Trois bulles : la première modifie le programme (script
    // auto-modifiant), la deuxième chaîne la sortie, la troisième lit
    // les paramètres de la précédente via sa référence.
    let mut transaction = Transaction::nouvelle("alice", &Default::default());
    let projet = transaction
        .creer_objet(&Ref::racine(), TypeObjet::Conteneur)
        .expect("projet");
    let b1 = transaction
        .creer_objet(&projet, TypeObjet::BulleA0)
        .expect("b1");
    transaction.renommer_objet(&b1, "Premiere").expect("nom b1");
    transaction
        .definir_champ(
            &b1,
            "codeDebut",
            // Le motif INCON[N]U ne se matche pas lui-même (sa propre
            // ligne reste intacte) : il remplace INCONNU dans la
            // ligne de b2, encore non lue par le runner.
            "sed -i 's/INCON[N]U/chose/' \"$CAO_PROGRAMME\"\ncao-ecrire-sortie \"bonjour\"",
        )
        .expect("code b1");
    let b2 = transaction
        .creer_objet(&projet, TypeObjet::BulleA0)
        .expect("b2");
    transaction.renommer_objet(&b2, "Deuxieme").expect("nom b2");
    transaction
        .definir_champ(&b2, "action", "Transformer")
        .expect("action b2");
    transaction
        .definir_champ(&b2, "tension", "24 V")
        .expect("tension b2");
    transaction
        .definir_champ(
            &b2,
            "codeDebut",
            "cao-ecrire-sortie \"reçu : $(cao-derniere-sortie) INCONNU\"",
        )
        .expect("code b2");
    let b3 = transaction
        .creer_objet(&projet, TypeObjet::BulleA0)
        .expect("b3");
    transaction
        .renommer_objet(&b3, "Troisieme")
        .expect("nom b3");
    transaction
        .definir_champ(&b3, "codeDebut", "echo \"moi = $(cao-bulle moi)\"")
        .expect("code début b3");
    transaction
        .definir_champ(
            &b3,
            "codeFin",
            "REF=$(cao-bulle precedente)\ncao-ecrire-sortie \"params : $(cao-parametres \"$REF\" | head -n 1)\"",
        )
        .expect("code b3");

    let modele = rejoue(&transaction);
    let bulles = bulles_du_plateau(&modele, &projet);
    assert_eq!(bulles.len(), 3, "trois bulles sur le plateau");

    let dossier = dossier_test();
    preparer(&dossier, &bulles, "projet-test").expect("préparation");
    let journal = executer(&dossier, "projet-test").expect("exécution Docker");
    eprintln!("{journal}");

    let resultats = lire_resultats(&dossier);
    assert!(
        resultats.erreurs.is_empty(),
        "erreurs inattendues : {:?}",
        resultats.erreurs
    );
    assert_eq!(resultats.sorties.len(), 3, "trois sorties");
    assert_eq!(resultats.sorties[0].reference, b1);
    assert_eq!(resultats.sorties[0].texte, "bonjour");
    // La chaîne : la sortie de b1 est l'entrée de b2, et la
    // modification du programme par b1 a porté (INCONNU → chose).
    assert_eq!(resultats.sorties[1].reference, b2);
    assert_eq!(
        resultats.sorties[1].texte, "reçu : bonjour chose",
        "sortie chaînée + script auto-modifiant"
    );
    // Les paramètres de la bulle précédente, via sa référence.
    assert_eq!(resultats.sorties[2].reference, b3);
    assert_eq!(
        resultats.sorties[2].texte, "params : action=Transformer",
        "paramètres de la précédente récupérés"
    );
    std::fs::remove_dir_all(&dossier).ok();
}
