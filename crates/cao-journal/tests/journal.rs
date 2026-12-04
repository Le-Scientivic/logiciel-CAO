//! Tests d'intégration du format fmlog : aller-retour texte ↔ structure,
//! échappements, nombres, métadonnées et rejet des entrées invalides.

use cao_journal::{ErreurAnalyse, Journal};
use cao_model::{Ref, Valeur};

const FIXTURE: &str = include_str!("exemple.fmlog");

#[test]
fn le_fixture_est_valide() {
    let journal = Journal::analyser(FIXTURE).expect("le fixture doit être analysable");
    assert_eq!(journal.version, 1);
    assert_eq!(journal.entrees.len(), 11);
}

#[test]
fn aller_retour_du_fixture() {
    let journal = Journal::analyser(FIXTURE).expect("le fixture doit être analysable");
    let texte = journal.serialiser();
    let relu = Journal::analyser(&texte).expect("la sérialisation doit être analysable");
    assert_eq!(
        journal, relu,
        "aller-retour : la relecture doit être identique"
    );
}

#[test]
fn structure_exacte_de_premieres_entrees() {
    let journal = Journal::analyser(FIXTURE).expect("le fixture doit être analysable");

    let premiere = &journal.entrees[0];
    assert_eq!(premiere.auteur, "alice");
    assert_eq!(premiere.estampille, "2025-06-01T10:00:00Z");
    assert_eq!(premiere.transaction, None);
    assert_eq!(premiere.action.nom, "creerObjet");
    assert_eq!(
        premiere.action.arguments,
        vec![
            Valeur::Ref(Ref::depuis_chaine("racine")),
            Valeur::Texte("conteneur".into()),
        ]
    );
    assert_eq!(
        premiere.action.sorties,
        vec![Valeur::Ref(Ref::depuis_chaine("conteneur-1"))]
    );

    // Entrée avec transaction, dans le désordre des types de valeurs
    // (ref, texte, nombre négatif, nombre décimal).
    let sixieme = &journal.entrees[6];
    assert_eq!(sixieme.auteur, "bob");
    assert_eq!(sixieme.transaction.as_deref(), Some("tx-a7f3"));
    assert_eq!(sixieme.action.nom, "deplacerObjet");
    assert_eq!(
        sixieme.action.arguments,
        vec![
            Valeur::Ref(Ref::depuis_chaine("bulle-2")),
            Valeur::Nombre("120.5".into()),
            Valeur::Nombre("-40".into()),
        ]
    );
    assert!(sixieme.action.sorties.is_empty());
}

#[test]
fn textes_avec_echappements_et_accents() {
    let brut = "fmlog v1\nalice@2025-01-01T00:00:00Z definirChamp(b1)(\"note\")(\"guillemet \\\" antislash \\\\ saut \\n tab \\t retour \\r accent é : ; ( ) #\"):();\n";
    let journal = Journal::analyser(brut).expect("les échappements doivent être acceptés");
    let attendu = "guillemet \" antislash \\ saut \n tab \t retour \r accent é : ; ( ) #";
    assert_eq!(
        journal.entrees[0].action.arguments[2].comme_texte(),
        Some(attendu)
    );

    let reserialise = Journal::analyser(&journal.serialiser()).expect("reserialisation valide");
    assert_eq!(journal, reserialise, "aller-retour avec échappements");
}

#[test]
fn nombres_et_references() {
    let brut = concat!(
        "fmlog v1\n",
        "alice@2025-01-01T00:00:00Z fixerDistance(joint-1)(150):();\n",
        "alice@2025-01-01T00:00:01Z fixerDistance(joint-1)(-0.125):();\n",
        "alice@2025-01-01T00:00:02Z renommerObjet(018f3a2e-7b0c-7cc2-9ec3-1c5b5a9d1234)(\"objet uuid\"):();\n",
    );
    let journal = Journal::analyser(brut).expect("nombres et uuid valides");
    assert_eq!(
        journal.entrees[0].action.arguments[1].comme_nombre(),
        Some(150.0)
    );
    assert_eq!(
        journal.entrees[1].action.arguments[1].comme_nombre(),
        Some(-0.125)
    );
    assert!(journal.entrees[2].action.arguments[0].comme_ref().is_some());
}

#[test]
fn espaces_souples_entre_jetons() {
    let brut = "fmlog v1\n  alice@2025-01-01T00:00:00Z   creerObjet ( racine ) ( \"conteneur\" ) : ( c1 ) ;  \n";
    let journal = Journal::analyser(brut).expect("les espaces entre jetons sont autorisés");
    assert_eq!(journal.entrees.len(), 1);
    assert_eq!(journal.entrees[0].action.nom, "creerObjet");
}

#[test]
fn commentaires_et_lignes_vides_ignores() {
    let brut = "fmlog v1\n\n# un commentaire\n# un autre\nalice@2025-01-01T00:00:00Z creerObjet(racine)(\"conteneur\"):(c1);\n";
    let journal = Journal::analyser(brut).expect("commentaires acceptés");
    assert_eq!(journal.entrees.len(), 1);
}

#[test]
fn entrees_invalides_rejetees_avec_ligne() {
    let cas = [
        (
            "alice@2025-01-01T00:00:00Z creerObjet(racine)(\"conteneur\"):(c1);",
            "en-tête absent",
        ),
        ("fmlog v2\n", "version non supportée"),
        ("fmlog v\n", "version illisible"),
        ("fmlog v1\nalice creerObjet(racine):();", "'@' manquant"),
        (
            "fmlog v1\nalice@2025-01-01T00:00:00Z creerObjet(racine)(\"conteneur\"):(c1)",
            "';' manquant",
        ),
        (
            "fmlog v1\nalice@2025-01-01T00:00:00Z creerObjet(racine)(@):();",
            "caractère invalide en valeur",
        ),
        (
            "fmlog v1\nalice@2025-01-01T00:00:00Z creerObjet(racine:(c1);",
            "parenthèse non fermée",
        ),
        (
            "fmlog v1\nalice@2025-01-01T00:00:00Z creerObjet(racine)(\"a\\qb\"):();",
            "échappement inconnu",
        ),
        (
            "fmlog v1\nalice@2025-01-01T00:00:00Z creerObjet(racine)(\"non termine):();",
            "texte non terminé",
        ),
        (
            "fmlog v1\nalice@2025-01-01T00:00:00Z creerObjet(racine)(\"conteneur\"):(); reste",
            "contenu après ';'",
        ),
        (
            "fmlog v1\nalice@2025-01-01T00:00:00Z# creerObjet(racine):();",
            "transaction vide",
        ),
    ];
    for (texte, cas) in cas {
        let erreur: ErreurAnalyse = Journal::analyser(texte)
            .err()
            .unwrap_or_else(|| panic!("cas attendu invalide : {cas}"));
        assert!(
            erreur.ligne >= 1,
            "cas {cas} : numéro de ligne attendu, obtenu {erreur}"
        );
    }
}

#[test]
fn en_tete_manquante_rapporte_ligne_zero() {
    let erreur = Journal::analyser("").expect_err("fichier vide");
    assert_eq!(erreur.ligne, 0);
    assert!(erreur.message.contains("en-tête"));
}

#[test]
fn marque_de_convergence_preservee_par_aller_retour() {
    let brut = concat!(
        "fmlog v1\n",
        "# convergence 2025-07-01T18:00:00Z alice empreinte=0149f2a3c0de1b2e\n",
        "alice@2025-06-01T10:00:00Z creerObjet(racine)(\"conteneur\"):(conteneur-1);\n",
    );
    let journal = Journal::analyser(brut).expect("la marque doit être acceptée");
    let marque = journal
        .marque_convergence
        .as_ref()
        .expect("marque attendue");
    assert_eq!(marque.estampille, "2025-07-01T18:00:00Z");
    assert_eq!(marque.auteur, "alice");
    assert_eq!(marque.empreinte, 0x0149_f2a3_c0de_1b2e);

    let relu = Journal::analyser(&journal.serialiser()).expect("reserialisation valide");
    assert_eq!(journal, relu, "aller-retour avec marque de convergence");
    assert!(journal
        .serialiser()
        .contains("# convergence 2025-07-01T18:00:00Z alice empreinte=0149f2a3c0de1b2e"));
}

#[test]
fn marque_de_convergence_mal_formee_rejetee() {
    let cas = [
        ("fmlog v1\n# convergence bob\n", "estampille manquante"),
        (
            "fmlog v1\n# convergence 2025-07-01T18:00:00Z\n",
            "auteur manquant",
        ),
        (
            "fmlog v1\n# convergence 2025-07-01T18:00:00Z alice\n",
            "empreinte manquante",
        ),
        (
            "fmlog v1\n# convergence 2025-07-01T18:00:00Z alice empreinte=zz\n",
            "empreinte invalide",
        ),
        (
            "fmlog v1\n# convergence 2025-07-01T18:00:00Z alice empreinte=1 en_trop\n",
            "contenu en trop",
        ),
    ];
    for (texte, cas) in cas {
        assert!(
            Journal::analyser(texte).is_err(),
            "cas attendu invalide : {cas}"
        );
    }
}
