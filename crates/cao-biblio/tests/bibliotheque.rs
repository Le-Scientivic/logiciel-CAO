//! Tests de la bibliothèque : extraction, instanciation, fermeture
//! transitive des dépendances, cycles.

use cao_biblio::{
    extraire, fermeture, instancier, Bibliotheque, BulleBiblio, ErreurBiblio, FonctionBiblio,
    PointBiblio, CHAMP_FONCTION,
};
use cao_history::{rejouer, Transaction};
use cao_model::{Ref, TypeObjet};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// Un dossier de test jetable.
fn dossier_test(nom: &str) -> PathBuf {
    let dossier = std::env::temp_dir().join(format!(
        "cao-biblio-it-{nom}-{}",
        uuid::Uuid::now_v7().simple()
    ));
    std::fs::create_dir_all(&dossier).expect("dossier de test");
    dossier
}

/// Rejoue les entrées d'une transaction dans un modèle neuf.
fn rejoue(transaction: &Transaction) -> cao_history::Modele {
    rejouer(&cao_journal::Journal {
        version: 1,
        marque_convergence: None,
        entrees: transaction.entrees(),
    })
    .expect("rejeu")
}

/// Une bulle littérale de test.
fn bulle_litterale(position: (f64, f64)) -> BulleBiblio {
    BulleBiblio {
        fonction: None,
        position,
        champs: BTreeMap::from([("action".to_string(), "Sous-fonction".to_string())]),
        code_debut: String::new(),
        code_fin: String::new(),
        points: Vec::new(),
        contenu: Vec::new(),
    }
}

#[test]
fn extraction_dune_bulle_et_de_ses_dependances() {
    let mut transaction = Transaction::nouvelle("alice", &Default::default());
    let projet = transaction
        .creer_objet(&Ref::racine(), TypeObjet::Conteneur)
        .expect("projet");
    let pompe = transaction
        .creer_objet(&projet, TypeObjet::BulleA0)
        .expect("bulle");
    transaction.renommer_objet(&pompe, "Pompe").expect("nom");
    transaction
        .definir_champ(&pompe, "action", "Pomper le fluide")
        .expect("action");
    transaction
        .definir_champ(&pompe, "tension", "12 V")
        .expect("paramètre libre");
    transaction
        .definir_champ(&pompe, "codeDebut", "echo go")
        .expect("code début");
    let entree = transaction
        .creer_point_connexion(&pompe, "entree", "tension")
        .expect("point");
    transaction
        .deplacer_objet(&entree, -250.0, 0.0)
        .expect("position du point");
    // Sous-bulle littérale.
    let sous_bulle = transaction
        .creer_objet(&pompe, TypeObjet::BulleA0)
        .expect("sous-bulle");
    transaction
        .deplacer_objet(&sous_bulle, 100.0, 50.0)
        .expect("position");
    // Sous-bulle dépendance : insérée depuis la bibliothèque
    // (marqueur ~fonction).
    let dependance = transaction
        .creer_objet(&pompe, TypeObjet::BulleA0)
        .expect("dépendance");
    transaction
        .definir_champ(&dependance, CHAMP_FONCTION, "capteur")
        .expect("marqueur");
    transaction
        .definir_champ(&dependance, "action", "Mesurer localement")
        .expect("surcharge locale");
    transaction
        .deplacer_objet(&dependance, 200.0, -50.0)
        .expect("position");
    let transaction_modele = rejoue(&transaction);

    let fonction = extraire(&transaction_modele, &pompe).expect("extraction");
    assert_eq!(fonction.nom, "Pompe");
    assert_eq!(
        fonction.champs.get("action").map(String::as_str),
        Some("Pomper le fluide")
    );
    assert_eq!(
        fonction.champs.get("tension").map(String::as_str),
        Some("12 V")
    );
    assert_eq!(fonction.code_debut, "echo go");
    assert_eq!(fonction.points.len(), 1, "paramètre tension");
    assert_eq!(fonction.points[0].position, (-250.0, 0.0));
    assert_eq!(fonction.contenu.len(), 2);
    // La sous-bulle littérale est enregistrée avec sa structure.
    assert_eq!(fonction.contenu[0].fonction, None);
    assert_eq!(fonction.contenu[0].position, (100.0, 50.0));
    // La dépendance est enregistrée comme appel, avec sa surcharge.
    assert_eq!(fonction.contenu[1].fonction.as_deref(), Some("capteur"));
    assert!(fonction.contenu[1].contenu.is_empty());
    assert_eq!(
        fonction.contenu[1].champs.get("action").map(String::as_str),
        Some("Mesurer localement")
    );

    // Une bulle sans nom ou un non-bulle ne s'extrait pas.
    let sans_nom = transaction
        .creer_objet(&projet, TypeObjet::BulleA0)
        .expect("sans nom");
    let transaction_modele = rejoue(&transaction);
    assert_eq!(extraire(&transaction_modele, &sans_nom), None);
    assert_eq!(extraire(&transaction_modele, &projet), None);
}

#[test]
fn instanciation_genere_les_actions_et_se_rejoue() {
    let dossier = dossier_test("instanciation");
    let biblio = Bibliotheque::ouvrir(&dossier);
    biblio
        .enregistrer(&FonctionBiblio {
            nom: "Pompe".into(),
            version: 1,
            champs: BTreeMap::from([
                ("action".to_string(), "Pomper le fluide".to_string()),
                ("tension".to_string(), "12 V".to_string()),
            ]),
            code_debut: "echo go".into(),
            code_fin: String::new(),
            points: vec![PointBiblio {
                sens: "entree".into(),
                type_point: "tension".into(),
                position: (-250.0, 0.0),
            }],
            contenu: vec![bulle_litterale((100.0, 50.0))],
        })
        .expect("enregistrement");

    let mut transaction = Transaction::nouvelle("alice", &Default::default());
    let projet = transaction
        .creer_objet(&Ref::racine(), TypeObjet::Conteneur)
        .expect("projet");
    let racine = instancier(&mut transaction, &biblio, "Pompe", &projet, (30.0, -20.0))
        .expect("instanciation");

    let modele = rejoue(&transaction);

    let pompe = modele.objet_vivant(&racine).expect("bulle vivante");
    assert_eq!(pompe.nom.as_deref(), Some("Pompe"));
    assert_eq!(
        modele.positions.get(&racine),
        Some(&(30.0, -20.0)),
        "position d'insertion"
    );
    let champs = modele.champs.get(&racine).expect("champs");
    assert_eq!(champs.get("action"), Some(&"Pomper le fluide".to_string()));
    assert_eq!(champs.get("tension"), Some(&"12 V".to_string()));
    assert_eq!(champs.get("codeDebut"), Some(&"echo go".to_string()));
    assert_eq!(champs.get(CHAMP_FONCTION), Some(&"Pompe".to_string()));
    assert_eq!(champs.get("~version"), Some(&"1".to_string()));
    // Point de connexion + position.
    let point = modele
        .points_connexion
        .iter()
        .find(|(_, point)| point.bulle == racine)
        .expect("point instancié");
    assert_eq!(point.1.sens, "entree");
    assert_eq!(
        modele
            .champs
            .get(point.0)
            .and_then(|champs| champs.get("typePoint")),
        Some(&"tension".to_string())
    );
    // Sous-bulle littérale instanciée à sa position (le point de
    // connexion est aussi un enfant : 2 enfants au total).
    let enfants = modele.enfants.get(&racine).expect("enfants");
    assert_eq!(enfants.len(), 2, "sous-bulle + point de connexion");
    let sous_bulle = enfants
        .iter()
        .find(|enfant| {
            modele
                .objet_vivant(enfant)
                .is_some_and(|objet| objet.type_objet == TypeObjet::BulleA0)
        })
        .expect("la sous-bulle est créée");
    assert_eq!(
        modele.positions.get(sous_bulle),
        Some(&(100.0, 50.0)),
        "position de la sous-bulle"
    );
}

#[test]
fn dependances_transitives_et_imports() {
    let dossier = dossier_test("dependances");
    let biblio = Bibliotheque::ouvrir(&dossier);
    biblio
        .enregistrer(&FonctionBiblio {
            nom: "capteur".into(),
            version: 1,
            champs: BTreeMap::from([("action".to_string(), "Mesurer".to_string())]),
            code_debut: String::new(),
            code_fin: String::new(),
            points: Vec::new(),
            contenu: Vec::new(),
        })
        .expect("capteur");
    biblio
        .enregistrer(&FonctionBiblio {
            nom: "module".into(),
            version: 1,
            champs: BTreeMap::new(),
            code_debut: String::new(),
            code_fin: String::new(),
            points: Vec::new(),
            contenu: vec![BulleBiblio {
                fonction: Some("capteur".into()),
                position: (0.0, 0.0),
                champs: BTreeMap::new(),
                code_debut: String::new(),
                code_fin: String::new(),
                points: Vec::new(),
                contenu: Vec::new(),
            }],
        })
        .expect("module");
    biblio
        .enregistrer(&FonctionBiblio {
            nom: "systeme".into(),
            version: 1,
            champs: BTreeMap::new(),
            code_debut: String::new(),
            code_fin: String::new(),
            points: Vec::new(),
            contenu: vec![BulleBiblio {
                fonction: Some("module".into()),
                position: (10.0, 0.0),
                champs: BTreeMap::new(),
                code_debut: String::new(),
                code_fin: String::new(),
                points: Vec::new(),
                contenu: Vec::new(),
            }],
        })
        .expect("systeme");

    // Fermeture transitive : systeme → module → capteur.
    let imports = fermeture(&biblio, "systeme").expect("fermeture");
    let noms: Vec<&str> = imports.iter().map(|i| i.fonction.as_str()).collect();
    assert_eq!(noms, vec!["capteur", "module", "systeme"]);

    // L'instanciation reconstruit la chaîne complète, avec les
    // marqueurs de provenance.
    let mut transaction = Transaction::nouvelle("alice", &Default::default());
    let projet = transaction
        .creer_objet(&Ref::racine(), TypeObjet::Conteneur)
        .expect("projet");
    let racine =
        instancier(&mut transaction, &biblio, "systeme", &projet, (0.0, 0.0)).expect("insertion");
    let modele = rejoue(&transaction);
    assert_eq!(
        modele
            .champs
            .get(&racine)
            .and_then(|c| c.get(CHAMP_FONCTION)),
        Some(&"systeme".to_string())
    );
    let module = modele
        .enfants
        .get(&racine)
        .expect("module inséré")
        .first()
        .cloned()
        .expect("module");
    assert_eq!(
        modele
            .champs
            .get(&module)
            .and_then(|c| c.get(CHAMP_FONCTION)),
        Some(&"module".to_string())
    );
    let capteur = modele
        .enfants
        .get(&module)
        .expect("capteur inséré")
        .first()
        .cloned()
        .expect("capteur");
    assert_eq!(
        modele
            .champs
            .get(&capteur)
            .and_then(|c| c.get(CHAMP_FONCTION)),
        Some(&"capteur".to_string())
    );
    assert_eq!(
        modele.objet_vivant(&capteur).and_then(|o| o.nom.clone()),
        Some("capteur".to_string()),
        "la dépendance porte le nom de sa fonction"
    );
}

#[test]
fn dependance_cyclique_refusee() {
    let dossier = dossier_test("cycle");
    let biblio = Bibliotheque::ouvrir(&dossier);
    for (nom, dep) in [("a", "b"), ("b", "a")] {
        biblio
            .enregistrer(&FonctionBiblio {
                nom: nom.into(),
                version: 1,
                champs: BTreeMap::new(),
                code_debut: String::new(),
                code_fin: String::new(),
                points: Vec::new(),
                contenu: vec![BulleBiblio {
                    fonction: Some(dep.into()),
                    position: (0.0, 0.0),
                    champs: BTreeMap::new(),
                    code_debut: String::new(),
                    code_fin: String::new(),
                    points: Vec::new(),
                    contenu: Vec::new(),
                }],
            })
            .expect("enregistrement");
    }
    let projet = Ref::racine();
    let mut transaction = Transaction::nouvelle("alice", &Default::default());
    let erreur =
        instancier(&mut transaction, &biblio, "a", &projet, (0.0, 0.0)).expect_err("cycle refusé");
    assert!(matches!(erreur, ErreurBiblio::Cycle(_)));
}
