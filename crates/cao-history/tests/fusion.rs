//! Tests de la fusion : scénarios Alice/Bob/Carol du cahier des charges.

use cao_history::{compacter, fusionner, Cote, ErreurFusion};
use cao_journal::Journal;
use cao_model::Ref;

fn journal(texte: &str) -> Journal {
    Journal::analyser(texte).expect("journal de test valide")
}

fn reference(nom: &str) -> Ref {
    Ref::depuis_chaine(nom)
}

fn nom_du<'a>(modele: &'a cao_history::Modele, reference: &Ref) -> Option<&'a str> {
    modele
        .objet_vivant(reference)
        .and_then(|objet| objet.nom.as_deref())
}

const BASE: &str = include_str!("fixtures/base.fmlog");
const ALICE: &str = include_str!("fixtures/alice.fmlog");
const BOB: &str = include_str!("fixtures/bob.fmlog");
const CAROL: &str = include_str!("fixtures/carol.fmlog");

#[test]
fn fusion_sans_conflit() {
    let fusion = fusionner(&journal(ALICE), &journal(BOB)).expect("fusion");
    assert!(fusion.conflits.is_empty(), "aucun conflit attendu");
    assert!(fusion.valide, "le journal fusionné doit se rejouer");
    assert_eq!(
        fusion.base.len(),
        3,
        "préfixe commun : les 3 entrées partagées"
    );
    assert_eq!(fusion.blocs.len(), 2, "un bloc par côté");
    assert_eq!(fusion.ordre, vec![0, 1], "défaut : blocs A puis blocs B");

    let modele = cao_history::rejouer(&fusion.journal()).expect("rejeu");
    assert_eq!(nom_du(&modele, &reference("bulle-1")), Some("Pompe"));
    assert_eq!(nom_du(&modele, &reference("bulle-2")), Some("Filtre"));
}

#[test]
fn fusion_avec_conflit_de_champ() {
    let fusion = fusionner(&journal(ALICE), &journal(CAROL)).expect("fusion");
    assert_eq!(fusion.conflits.len(), 1, "un conflit : le nom de bulle-1");
    assert!(fusion.conflits[0]
        .description
        .contains("modifié des deux côtés"));
    // L'ordre par défaut (A puis B) reste rejouable : dernier gagne.
    assert!(fusion.valide);
    let modele = cao_history::rejouer(&fusion.journal()).expect("rejeu");
    assert_eq!(
        nom_du(&modele, &reference("bulle-1")),
        Some("Moteur"),
        "par défaut, le côté B passe en dernier"
    );

    // Placement manuel : déplacer le bloc B devant le bloc A change
    // l'issue (l'écriture de A écrase maintenant celle de B).
    let mut fusion = fusion;
    fusion.deplacer_bloc("B0", 0).expect("déplacement");
    assert!(fusion.valide, "le réordonnancement reste valide");
    let modele = cao_history::rejouer(&fusion.journal()).expect("rejeu");
    assert_eq!(nom_du(&modele, &reference("bulle-1")), Some("Pompe"));

    // Résolution : retirer le bloc d'un côté.
    fusion.retirer_bloc("B0").expect("retrait");
    assert!(fusion.valide);
    let modele = cao_history::rejouer(&fusion.journal()).expect("rejeu");
    assert_eq!(nom_du(&modele, &reference("bulle-1")), Some("Pompe"));
}

#[test]
fn double_suppression_signalee_et_resoluble() {
    let alice = format!("{BASE}alice@2025-06-01T12:00:00Z#tx-a1 supprimerObjet(bulle-1):();\n");
    let bob = format!("{BASE}bob@2025-06-01T13:00:00Z#tx-b1 supprimerObjet(bulle-1):();\n");
    let fusion = fusionner(&journal(&alice), &journal(&bob)).expect("fusion");
    assert_eq!(fusion.conflits.len(), 1);
    assert!(fusion.conflits[0]
        .description
        .contains("supprimé des deux côtés"));
    assert!(
        !fusion.valide,
        "le journal naïf (A puis B) ne se rejoue pas : double suppression"
    );
    assert!(fusion.erreur.is_some());

    // Résolution : retirer la suppression d'un côté.
    let mut fusion = fusion;
    fusion.retirer_bloc("B0").expect("retrait");
    assert!(fusion.valide, "une seule suppression : rejeu valide");
    assert!(fusion
        .journal()
        .serialiser()
        .contains("supprimerObjet(bulle-1)"));
}

#[test]
fn suppression_contre_modification() {
    let alice = format!("{BASE}alice@2025-06-01T12:00:00Z#tx-a1 supprimerObjet(bulle-1):();\n");
    let bob =
        format!("{BASE}bob@2025-06-01T13:00:00Z#tx-b1 renommerObjet(bulle-1)(\"Filtre\"):();\n");
    let fusion = fusionner(&journal(&alice), &journal(&bob)).expect("fusion");
    assert_eq!(fusion.conflits.len(), 1);
    assert!(fusion.conflits[0]
        .description
        .contains("supprimé d'un côté et modifié de l'autre"));
    assert!(!fusion.valide, "renommage d'un objet supprimé avant lui");

    let mut fusion = fusion;
    fusion
        .retirer_bloc("B0")
        .expect("on garde la version d'Alice");
    assert!(fusion.valide);
    let modele = cao_history::rejouer(&fusion.journal()).expect("rejeu");
    assert!(modele.objet_vivant(&reference("bulle-1")).is_none());
}

#[test]
fn journaux_sans_base_commune_refuses() {
    let independant = concat!(
        "fmlog v1\n",
        "zoe@2025-01-01T00:00:00Z creerObjet(racine)(\"conteneur\"):(autre-projet);\n",
    );
    let erreur = fusionner(&journal(BASE), &journal(independant)).expect_err("aucune base");
    assert!(matches!(erreur, ErreurFusion::AucuneBaseCommune));
}

#[test]
fn journal_invalide_refuse_avant_fusion() {
    let cas = [
        (
            concat!(
                "fmlog v1\n",
                "alice@2025-01-01T00:00:00Z renommerObjet(fantome)(\"x\"):();\n",
            ),
            Cote::A,
        ),
        (
            concat!(
                "fmlog v1\n",
                "alice@2025-01-01T00:00:00Z actionInconnue(racine):();\n",
            ),
            Cote::B,
        ),
    ];
    for (texte, cote_attendu) in cas {
        let resultat = if cote_attendu == Cote::A {
            fusionner(&journal(texte), &journal(BASE))
        } else {
            fusionner(&journal(BASE), &journal(texte))
        };
        let erreur = resultat.expect_err("journal invalide");
        assert!(
            matches!(erreur, ErreurFusion::JournalInvalide { cote, .. } if cote == cote_attendu),
            "côté fautif attendu : {cote_attendu}"
        );
    }
}

#[test]
fn fusion_apres_compaction_avertit() {
    let compactee = compacter(&journal(BASE), "alice", "2025-07-01T18:00:00Z")
        .expect("compaction de la base")
        .journal;
    let fusion = fusionner(&compactee, &journal(ALICE)).expect("fusion");
    assert!(
        fusion.avertissement.is_some(),
        "un côté compacté, l'autre non : avertissement attendu"
    );
    // La base commune existe toujours (entrées conservées à
    // l'identique) : la fusion reste possible.
    assert!(fusion.valide);
    assert!(fusion.conflits.is_empty());
    let modele = cao_history::rejouer(&fusion.journal()).expect("rejeu");
    assert_eq!(nom_du(&modele, &reference("bulle-1")), Some("Pompe"));
}
