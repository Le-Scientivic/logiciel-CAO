//! Tests de la compaction : journal minimal, vue vivante préservée,
//! marque de convergence.

use cao_history::{compacter, empreinte_fnv1a, rejouer};
use cao_journal::Journal;
use cao_model::Ref;

const EXEMPLE: &str = include_str!("fixtures/exemple.fmlog");

fn journal(texte: &str) -> Journal {
    Journal::analyser(texte).expect("journal de test valide")
}

#[test]
fn exemple_compacte_sans_perte_visible() {
    let original = journal(EXEMPLE);
    let resultat = compacter(&original, "alice", "2025-07-01T18:00:00Z").expect("compaction");
    assert_eq!(resultat.entrees_avant, 25);
    // Rien à compacter : aucune suppression, aucune écriture écrasée.
    assert_eq!(resultat.entrees_apres, 25);

    let avant = rejouer(&original).expect("rejeu original");
    let apres = rejouer(&resultat.journal).expect("rejeu compacté");
    assert_eq!(avant.vue_vivante(), apres.vue_vivante());

    let marque = resultat
        .journal
        .marque_convergence
        .as_ref()
        .expect("marque posée");
    assert_eq!(marque.estampille, "2025-07-01T18:00:00Z");
    assert_eq!(marque.auteur, "alice");
    assert_eq!(marque.empreinte, resultat.empreinte);
    assert!(resultat
        .journal
        .serialiser()
        .contains("# convergence 2025-07-01T18:00:00Z alice empreinte="));
}

#[test]
fn objets_supprimes_et_ecritures_ecrasees_disparaissent() {
    let texte = concat!(
        "fmlog v1\n",
        "alice@2025-01-01T00:00:00Z#tx-1 creerObjet(racine)(\"conteneur\"):(p);\n",
        "alice@2025-01-01T00:00:01Z#tx-1 creerObjet(p)(\"bulleA0\"):(b);\n",
        "alice@2025-01-01T00:00:02Z renommerObjet(b)(\"premier nom\"):();\n",
        "alice@2025-01-01T00:00:03Z renommerObjet(b)(\"second nom\"):();\n",
        "alice@2025-01-01T00:00:04Z definirChamp(b)(\"action\")(\"v1\"):();\n",
        "alice@2025-01-01T00:00:05Z definirChamp(b)(\"action\")(\"v2\"):();\n",
        "alice@2025-01-01T00:00:06Z deplacerObjet(b)(1)(2):();\n",
        "alice@2025-01-01T00:00:07Z deplacerObjet(b)(3)(4):();\n",
        "alice@2025-01-01T00:00:08Z creerObjet(p)(\"bulleA0\"):(b2);\n",
        "alice@2025-01-01T00:00:09Z renommerObjet(b2)(\"jeté\"):();\n",
        "alice@2025-01-01T00:00:10Z supprimerObjet(b2):();\n",
        "alice@2025-01-01T00:00:11Z#tx-2 creerVariante(b):(v);\n",
        "alice@2025-01-01T00:00:12Z#tx-2 activerVariante(b)(v):();\n",
        "alice@2025-01-01T00:00:13Z#tx-2 activerVariante(b)(v):();\n",
    );
    let original = journal(texte);
    let resultat = compacter(&original, "alice", "2025-07-01T18:00:00Z").expect("compaction");

    // Disparaissent : premier renommage, première écriture du champ,
    // premier déplacement, la création et la suppression de b2 (mort),
    // la première activation. Restent : 2 créations, le second renommage,
    // la seconde écriture du champ, le second déplacement, la variante
    // et sa dernière activation.
    assert_eq!(resultat.entrees_avant, 14);
    assert_eq!(resultat.entrees_apres, 7);

    let compacte = resultat.journal.serialiser();
    assert!(!compacte.contains("premier nom"));
    assert!(compacte.contains("second nom"));
    assert!(!compacte.contains("\"v1\""));
    assert!(compacte.contains("\"v2\""));
    assert!(!compacte.contains("jeté"));
    assert!(!compacte.contains("b2"));
    assert_eq!(
        compacte.matches("activerVariante").count(),
        1,
        "seule la dernière activation est conservée"
    );

    // La vue vivante est préservée.
    let avant = rejouer(&original).expect("rejeu original");
    let apres = rejouer(&resultat.journal).expect("rejeu compacté");
    assert_eq!(avant.vue_vivante(), apres.vue_vivante());
    assert_eq!(
        apres.objets.values().filter(|objet| objet.supprime).count(),
        0
    );
}

#[test]
fn suppression_en_cascade_nentraine_que_ses_traces() {
    let texte = concat!(
        "fmlog v1\n",
        "alice@2025-01-01T00:00:00Z creerObjet(racine)(\"conteneur\"):(p);\n",
        "alice@2025-01-01T00:00:01Z creerObjet(p)(\"bulleA0\"):(b);\n",
        "alice@2025-01-01T00:00:02Z creerVariante(b):(v);\n",
        "alice@2025-01-01T00:00:03Z renommerObjet(b)(\"nom perdu\"):();\n",
        "alice@2025-01-01T00:00:04Z creerObjet(racine)(\"conteneur\"):(p2);\n",
        "alice@2025-01-01T00:00:05Z supprimerObjet(p):();\n",
    );
    let original = journal(texte);
    let resultat = compacter(&original, "alice", "2025-07-01T18:00:00Z").expect("compaction");
    // Tout ce qui touche p, b ou v disparaît (cascade) ; seule p2 reste.
    assert_eq!(resultat.entrees_apres, 1);
    let modele = rejouer(&resultat.journal).expect("rejeu compacté");
    assert_eq!(modele.objets.len(), 1);
    assert!(modele.objets.contains_key(&Ref::depuis_chaine("p2")));
}

#[test]
fn compaction_idempotente() {
    let original = journal(EXEMPLE);
    let premiere = compacter(&original, "alice", "2025-07-01T18:00:00Z").expect("compaction");
    let seconde = compacter(&premiere.journal, "bob", "2025-08-01T09:00:00Z").expect("compaction");
    assert_eq!(premiere.entrees_apres, seconde.entrees_apres);
    // L'empreinte ne dépend que des entrées, pas de la marque : deux
    // compactages successifs d'un état stable donnent la même empreinte.
    assert_eq!(premiere.empreinte, seconde.empreinte);
}

#[test]
fn empreinte_est_fnv1a_du_journal_sans_marque() {
    let original = journal(EXEMPLE);
    let resultat = compacter(&original, "alice", "2025-07-01T18:00:00Z").expect("compaction");
    let sans_marque = Journal {
        version: resultat.journal.version,
        marque_convergence: None,
        entrees: resultat.journal.entrees.clone(),
    };
    assert_eq!(
        resultat.empreinte,
        empreinte_fnv1a(&sans_marque.serialiser())
    );
}
