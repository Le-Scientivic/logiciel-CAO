//! Tests du rejeu : reconstruction du modèle depuis le journal.

use cao_history::{rejouer, ErreurRejeu};
use cao_journal::Journal;
use cao_model::{Ref, TypeObjet};

const EXEMPLE: &str = include_str!("fixtures/exemple.fmlog");

fn reference(nom: &str) -> Ref {
    Ref::depuis_chaine(nom)
}

fn journal(texte: &str) -> Journal {
    Journal::analyser(texte).expect("journal de test valide syntaxiquement")
}

#[test]
fn exemple_complet_se_rejoue() {
    let modele = rejouer(&journal(EXEMPLE)).expect("le journal d'exemple doit se rejouer");
    assert_eq!(modele.objets.len(), 19);
    assert_eq!(modele.vue_vivante().objets.len(), 19);

    // Bulle A0 : nom, champ, position, variante.
    let bulle = modele
        .objet_vivant(&reference("bulle-1"))
        .expect("bulle-1 vivante");
    assert_eq!(bulle.type_objet, TypeObjet::BulleA0);
    assert_eq!(bulle.nom.as_deref(), Some("Pompe hydraulique"));
    assert_eq!(
        modele
            .champs
            .get(&reference("bulle-1"))
            .unwrap()
            .get("contrainteEnergie"),
        Some(&"220 V triphasé".to_string())
    );
    assert_eq!(
        modele.positions.get(&reference("bulle-1")),
        Some(&(120.5, -40.0))
    );
    assert_eq!(
        modele
            .variantes
            .get(&reference("bulle-1"))
            .map(Vec::as_slice),
        Some(&[reference("variante-1")][..])
    );
    assert_eq!(
        modele.variante_active.get(&reference("bulle-1")),
        Some(&reference("variante-1"))
    );

    // Flèches et liaison.
    assert_eq!(modele.fleches.len(), 2);
    assert_eq!(
        modele.liaisons_fleches,
        vec![(reference("fleche-1"), reference("fleche-2"))]
    );

    // Cinématique : joints, liaison, distance, réalisation.
    assert_eq!(
        modele
            .types_joint
            .get(&reference("joint-1"))
            .map(String::as_str),
        Some("pivot")
    );
    assert_eq!(
        modele.liaisons_joints,
        vec![(reference("joint-1"), reference("joint-2"))]
    );
    assert_eq!(
        modele
            .distances
            .get(&(reference("joint-1"), reference("joint-2"))),
        Some(&150.0)
    );
    let realisation = modele
        .realisations
        .get(&reference("joint-2"))
        .expect("réalisation du joint-2");
    assert_eq!(realisation.type_realisation, "sousSchema");
    assert_eq!(realisation.contenu, reference("sous-schema-1"));
    assert_eq!(
        modele
            .objet_vivant(&reference("sous-schema-1"))
            .expect("vivant")
            .type_objet,
        TypeObjet::Conteneur
    );

    // Traits et point de liaison.
    assert_eq!(modele.traits.len(), 2);
    let point = modele.points.get(&reference("point-1")).expect("point-1");
    assert_eq!(point.trait_a, reference("trait-1"));
    assert_eq!(point.trait_b, reference("trait-2"));
    assert_eq!(point.coordonnees, (50.0, 25.0, 0.0));

    // Points de connexion typés (spec-journal §7.1).
    assert_eq!(modele.points_connexion.len(), 4);
    let connexion_1 = modele
        .points_connexion
        .get(&reference("connexion-1"))
        .expect("connexion-1");
    assert_eq!(connexion_1.bulle, reference("bulle-1"));
    assert_eq!(connexion_1.sens, "entree");
    assert_eq!(
        modele
            .champs
            .get(&reference("connexion-1"))
            .unwrap()
            .get("typePoint"),
        // Redéfini plus loin dans le journal par definirChamp.
        Some(&"tension".to_string())
    );
    let connexion_2 = modele
        .points_connexion
        .get(&reference("connexion-2"))
        .expect("connexion-2");
    assert_eq!(connexion_2.sens, "sortie");
    assert_eq!(
        modele
            .champs
            .get(&reference("connexion-2"))
            .unwrap()
            .get("typePoint"),
        Some(&"fluide".to_string())
    );
    assert_eq!(
        modele
            .objet_vivant(&reference("connexion-1"))
            .expect("vivant")
            .type_objet,
        TypeObjet::PointConnexion
    );
    assert_eq!(
        modele
            .objet_vivant(&reference("connexion-1"))
            .expect("vivant")
            .parent,
        Some(reference("bulle-1"))
    );

    // Environnement : invisible, porte les points de la vue initiale.
    let environnement = modele
        .objet_vivant(&reference("environnement-1"))
        .expect("environnement-1 vivant");
    assert_eq!(environnement.type_objet, TypeObjet::Environnement);
    assert_eq!(environnement.parent, None);
    let connexion_3 = modele
        .points_connexion
        .get(&reference("connexion-3"))
        .expect("connexion-3");
    assert_eq!(connexion_3.bulle, reference("environnement-1"));
    assert_eq!(connexion_3.sens, "entree");
    assert_eq!(
        modele.positions.get(&reference("connexion-3")),
        Some(&(-200.0, 0.0)),
        "un point de connexion est positionné sur son plateau"
    );

    // Câbles routables (spec-journal §7.2).
    assert_eq!(modele.cables.len(), 1);
    let cable = modele.cables.get(&reference("cable-1")).expect("cable-1");
    assert_eq!(cable.sortie, reference("connexion-4"));
    assert_eq!(cable.entree, reference("connexion-3"));
    assert_eq!(
        cable.noeuds,
        vec![reference("noeud-1")],
        "le nœud est dans l'ordre du tracé"
    );
    assert_eq!(
        modele.positions.get(&reference("noeud-1")),
        Some(&(-140.0, 25.0)),
        "le déplacement du nœud est rejoué"
    );
    assert_eq!(
        cable.types_segments.get(&1).map(String::as_str),
        Some("courbe"),
        "le segment 1 (nœud → entrée) est courbé"
    );
    assert_eq!(
        modele
            .objet_vivant(&reference("cable-1"))
            .expect("vivant")
            .parent,
        Some(reference("environnement-1")),
        "le câble vit dans le propriétaire du plateau"
    );
}

#[test]
fn aller_retour_texte_modele_texte() {
    let journal = journal(EXEMPLE);
    let modele = rejouer(&journal).expect("rejeu");
    // Sérialiser puis réanalyser puis rejouer donne le même modèle
    // (NF-6, rejeu déterministe).
    let relu = Journal::analyser(&journal.serialiser()).expect("reserialisation valide");
    assert_eq!(rejouer(&relu).expect("rejeu"), modele);
}

#[test]
fn suppression_en_cascade() {
    let texte = concat!(
        "fmlog v1\n",
        "alice@2025-01-01T00:00:00Z creerObjet(racine)(\"conteneur\"):(p);\n",
        "alice@2025-01-01T00:00:01Z creerObjet(p)(\"bulleA0\"):(b);\n",
        "alice@2025-01-01T00:00:02Z creerVariante(b):(v);\n",
        "alice@2025-01-01T00:00:03Z supprimerObjet(p):();\n",
    );
    let modele = rejouer(&journal(texte)).expect("rejeu");
    assert!(modele.objet_vivant(&reference("p")).is_none());
    assert!(modele.objet_vivant(&reference("b")).is_none());
    assert!(modele.objet_vivant(&reference("v")).is_none());
    assert_eq!(modele.vue_vivante().objets.len(), 0);
}

/// Journal de base pour les cas de câbles : environnement, points,
/// un câble.
const BASE_CABLES: &str = concat!(
    "fmlog v1\n",
    "alice@2025-01-01T00:00:00Z creerObjet(racine)(\"environnement\"):(e);\n",
    "alice@2025-01-01T00:00:01Z creerPointConnexion(e)(\"sortie\")(\"tension\"):(s);\n",
    "alice@2025-01-01T00:00:02Z creerPointConnexion(e)(\"entree\")(\"tension\"):(i);\n",
    "alice@2025-01-01T00:00:03Z creerPointConnexion(e)(\"entree\")(\"courant\"):(i2);\n",
    "alice@2025-01-01T00:00:04Z creerCable(e)(s)(i):(c);\n",
    "alice@2025-01-01T00:00:05Z ajouterNoeud(c)(10)(10):(n);\n",
);

#[test]
fn entrees_invalides_rejetees_avec_index() {
    let cas = [
        (
            concat!(
                "fmlog v1\n",
                "alice@2025-01-01T00:00:00Z peindreObjet(p)(\"rouge\"):();\n",
            ),
            "action inconnue",
        ),
        (
            concat!(
                "fmlog v1\n",
                "alice@2025-01-01T00:00:00Z renommerObjet(fantome)(\"x\"):();\n",
            ),
            "objet inexistant",
        ),
        (
            concat!(
                "fmlog v1\n",
                "alice@2025-01-01T00:00:00Z creerObjet(racine)(\"conteneur\"):(p);\n",
                "alice@2025-01-01T00:00:01Z creerObjet(racine)(\"conteneur\"):(p);\n",
            ),
            "référence déjà utilisée",
        ),
        (
            concat!(
                "fmlog v1\n",
                "alice@2025-01-01T00:00:00Z creerJoint(racine)(\"cardan\"):(j);\n",
            ),
            "type de joint inconnu",
        ),
        (
            concat!(
                "fmlog v1\n",
                "alice@2025-01-01T00:00:00Z creerObjet(racine)(\"conteneur\"):(p);\n",
                "alice@2025-01-01T00:00:01Z supprimerObjet(p):();\n",
                "alice@2025-01-01T00:00:02Z renommerObjet(p)(\"x\"):();\n",
            ),
            "objet supprimé",
        ),
        (
            concat!(
                "fmlog v1\n",
                "alice@2025-01-01T00:00:00Z creerObjet(racine)(\"conteneur\"):(p);\n",
                "alice@2025-01-01T00:00:01Z supprimerObjet(p):();\n",
                "alice@2025-01-01T00:00:02Z supprimerObjet(p):();\n",
            ),
            "double suppression",
        ),
        (
            concat!(
                "fmlog v1\n",
                "alice@2025-01-01T00:00:00Z creerObjet(racine)(\"joint\"):(j);\n",
            ),
            "type réservé à une action dédiée",
        ),
        (
            concat!(
                "fmlog v1\n",
                "alice@2025-01-01T00:00:00Z creerObjet(racine)(\"conteneur\"):(p);\n",
                "alice@2025-01-01T00:00:01Z creerPointConnexion(p)(\"entree\")(\"tension\"):(c);\n",
            ),
            "point de connexion hors d'une bulle A0",
        ),
        (
            concat!(
                "fmlog v1\n",
                "alice@2025-01-01T00:00:00Z creerObjet(racine)(\"environnement\"):(e1);\n",
                "alice@2025-01-01T00:00:01Z creerObjet(racine)(\"environnement\"):(e2);\n",
            ),
            "un seul environnement",
        ),
        (
            concat!(
                "fmlog v1\n",
                "alice@2025-01-01T00:00:00Z creerObjet(racine)(\"conteneur\"):(p);\n",
                "alice@2025-01-01T00:00:01Z creerObjet(p)(\"bulleA0\"):(b);\n",
                "alice@2025-01-01T00:00:02Z creerPointConnexion(b)(\"gauche\")(\"tension\"):(c);\n",
            ),
            "sens inconnu",
        ),
        (
            concat!(
                "fmlog v1\n",
                "alice@2025-01-01T00:00:00Z creerObjet(racine)(\"conteneur\"):(p);\n",
                "alice@2025-01-01T00:00:01Z creerObjet(p)(\"bulleA0\"):(b);\n",
                "alice@2025-01-01T00:00:02Z creerPointConnexion(b)(\"entree\")(\"\"):(c);\n",
            ),
            "type de point vide",
        ),
        (
            &format!("{BASE_CABLES}alice@2025-01-01T00:00:06Z creerCable(e)(s)(i):(c2);\n"),
            "points déjà reliés",
        ),
        (
            &format!("{BASE_CABLES}alice@2025-01-01T00:00:06Z creerCable(e)(s)(i2):(c2);\n"),
            "types différents",
        ),
        (
            &format!("{BASE_CABLES}alice@2025-01-01T00:00:06Z creerCable(e)(i)(s):(c2);\n"),
            "le départ d'un câble est une sortie",
        ),
        (
            &format!("{BASE_CABLES}alice@2025-01-01T00:00:06Z creerCable(e)(s)(s):(c2);\n"),
            "l'arrivée d'un câble est une entrée",
        ),
        (
            &format!("{BASE_CABLES}alice@2025-01-01T00:00:06Z definirTypeSegment(c)(2)(\"droit\"):();\n"),
            "index de segment hors câble",
        ),
        (
            &format!("{BASE_CABLES}alice@2025-01-01T00:00:06Z definirTypeSegment(c)(0)(\"zigzag\"):();\n"),
            "type de segment inconnu",
        ),
        (
            &format!("{BASE_CABLES}alice@2025-01-01T00:00:06Z deplacerNoeud(s)(1)(2):();\n"),
            "nœud introuvable",
        ),
    ];
    for (texte, cas) in cas {
        let erreur: ErreurRejeu = rejouer(&journal(texte))
            .err()
            .unwrap_or_else(|| panic!("cas attendu invalide : {cas}"));
        assert!(
            erreur.message.contains("introuvable")
                || erreur.message.contains("inconnu")
                || erreur.message.contains("déjà")
                || erreur.message.contains("supprimé")
                || erreur.message.contains("dédiée")
                || erreur.message.contains("vit sur")
                || erreur.message.contains("vide")
                || erreur.message.contains("un seul")
                || erreur.message.contains("différents")
                || erreur.message.contains("départ")
                || erreur.message.contains("arrivée")
                || erreur.message.contains("hors câble"),
            "cas {cas} : message inattendu : {erreur}"
        );
    }
}

#[test]
#[ignore = "critère NF-7 : exécuter en release (cargo test --release -- --ignored)"]
fn rejeu_de_cent_mille_actions() {
    use cao_journal::{Action, Entree};
    use cao_model::Valeur;
    use std::time::Instant;

    let mut entrees = Vec::with_capacity(100_000);
    let racine = Ref::racine();
    for numero in 0..50_000u32 {
        let nouvelle = reference(&format!("obj-{numero}"));
        entrees.push(Entree {
            auteur: "perf".into(),
            estampille: "2025-01-01T00:00:00Z".into(),
            transaction: None,
            action: Action {
                nom: "creerObjet".into(),
                arguments: vec![Valeur::Ref(racine.clone()), Valeur::Texte("bulleA0".into())],
                sorties: vec![Valeur::Ref(nouvelle)],
            },
        });
        entrees.push(Entree {
            auteur: "perf".into(),
            estampille: "2025-01-01T00:00:00Z".into(),
            transaction: None,
            action: Action {
                nom: "deplacerObjet".into(),
                arguments: vec![
                    Valeur::Ref(reference(&format!("obj-{numero}"))),
                    Valeur::Nombre(format!("{numero}")),
                    Valeur::Nombre(format!("{numero}")),
                ],
                sorties: Vec::new(),
            },
        });
    }
    let journal = Journal {
        version: 1,
        marque_convergence: None,
        entrees,
    };

    let debut = Instant::now();
    let modele = rejouer(&journal).expect("rejeu");
    let duree = debut.elapsed();
    assert_eq!(modele.objets.len(), 50_000);
    assert!(
        duree.as_secs_f64() < 1.0,
        "NF-7 : 100 000 actions rejouées en {:?}, budget 1 s",
        duree
    );
}

/// Le sens **effectif** des points de la bulle porteuse est inversé
/// (cdc §4.2) : depuis l'intérieur, l'entrée de la bulle est une
/// source, sa sortie un puits. Les points de l'environnement gardent
/// leur sens (convention A0).
#[test]
fn sens_effectif_des_points_de_la_bulle_porteuse() {
    // Depuis l'intérieur de la bulle b : son entrée pi alimente
    // l'entrée ci de la sous-bulle c, et la sortie po de c se déverse
    // dans la sortie de b.
    let texte = concat!(
        "fmlog v1\n",
        "alice@2025-01-01T00:00:00Z creerObjet(racine)(\"conteneur\"):(p);\n",
        "alice@2025-01-01T00:00:01Z creerObjet(p)(\"bulleA0\"):(b);\n",
        "alice@2025-01-01T00:00:02Z creerPointConnexion(b)(\"entree\")(\"tension\"):(pi);\n",
        "alice@2025-01-01T00:00:03Z creerPointConnexion(b)(\"sortie\")(\"tension\"):(po);\n",
        "alice@2025-01-01T00:00:04Z creerObjet(b)(\"bulleA0\"):(c);\n",
        "alice@2025-01-01T00:00:05Z creerPointConnexion(c)(\"entree\")(\"tension\"):(ci);\n",
        "alice@2025-01-01T00:00:06Z creerPointConnexion(c)(\"sortie\")(\"tension\"):(co);\n",
        "alice@2025-01-01T00:00:07Z creerCable(b)(pi)(ci):(k1);\n",
        "alice@2025-01-01T00:00:08Z creerCable(b)(co)(po):(k2);\n",
    );
    let modele = rejouer(&journal(texte)).expect("sens effectif accepté");
    assert_eq!(modele.cables.len(), 2);
    assert_eq!(
        modele
            .cables
            .get(&reference("k1"))
            .map(|c| c.sortie.clone()),
        Some(reference("pi")),
        "l'entrée de la bulle est une source depuis l'intérieur"
    );
    assert_eq!(
        modele
            .cables
            .get(&reference("k2"))
            .map(|c| c.entree.clone()),
        Some(reference("po")),
        "la sortie de la bulle est un puits depuis l'intérieur"
    );

    // Sans inversion : l'entrée de b ne peut pas être une arrivée, ni
    // sa sortie un départ.
    let texte_refuse = concat!(
        "fmlog v1\n",
        "alice@2025-01-01T00:00:00Z creerObjet(racine)(\"conteneur\"):(p);\n",
        "alice@2025-01-01T00:00:01Z creerObjet(p)(\"bulleA0\"):(b);\n",
        "alice@2025-01-01T00:00:02Z creerPointConnexion(b)(\"entree\")(\"tension\"):(pi);\n",
        "alice@2025-01-01T00:00:03Z creerPointConnexion(b)(\"sortie\")(\"tension\"):(po);\n",
        "alice@2025-01-01T00:00:04Z creerCable(b)(po)(pi):(k);\n",
    );
    let erreur = rejouer(&journal(texte_refuse)).expect_err("inversion obligatoire");
    assert!(
        erreur
            .to_string()
            .contains("le départ d'un câble est une sortie"),
        "message inattendu : {erreur}"
    );
}
