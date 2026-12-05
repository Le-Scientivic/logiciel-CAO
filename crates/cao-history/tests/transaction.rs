//! Tests des transactions : émission d'actions validées et groupées.

use cao_history::{rejouer, Modele, Transaction};
use cao_journal::Journal;
use cao_model::{Ref, TypeObjet};

fn reference(nom: &str) -> Ref {
    Ref::depuis_chaine(nom)
}

fn journal_des(entrees: &[cao_journal::Entree]) -> Journal {
    Journal {
        version: 1,
        marque_convergence: None,
        entrees: entrees.to_vec(),
    }
}

#[test]
fn une_transaction_construit_un_etat_complet() {
    let mut transaction = Transaction::nouvelle("alice", &Modele::default());

    let projet = transaction
        .creer_objet(&Ref::racine(), TypeObjet::Conteneur)
        .expect("création du projet");
    let pompe = transaction
        .creer_objet(&projet, TypeObjet::BulleA0)
        .expect("création de la pompe");
    let filtre = transaction
        .creer_objet(&projet, TypeObjet::BulleA0)
        .expect("création du filtre");
    let fleche = transaction
        .creer_fleche(&pompe, &filtre, "energie")
        .expect("création du flux");
    transaction
        .relier_fleches(&fleche, &fleche)
        .expect_err("une flèche ne se relie pas à elle-même");
    transaction
        .renommer_objet(&pompe, "Pompe hydraulique")
        .expect("renommage");
    transaction
        .definir_champ(&pompe, "contrainteEnergie", "220 V triphasé")
        .expect("champ");
    transaction
        .deplacer_objet(&pompe, 10.0, -4.5)
        .expect("déplacement");
    let variante = transaction.creer_variante(&pompe).expect("variante");
    transaction
        .activer_variante(&pompe, &variante)
        .expect("activation");
    let joint = transaction.creer_joint(&projet, "pivot").expect("joint");
    let appui = transaction
        .creer_joint(&projet, "appuiPlan")
        .expect("appui plan");
    transaction.relier_joints(&joint, &appui).expect("liaison");
    transaction
        .fixer_distance(&joint, &appui, 150.0)
        .expect("distance");
    let sous_schema = transaction
        .definir_realisation(&appui, "sousSchema")
        .expect("réalisation");
    let trait_a = transaction
        .creer_trait(&sous_schema, (0.0, 0.0, 0.0), (100.0, 0.0, 0.0))
        .expect("trait");
    let trait_b = transaction
        .creer_trait(&sous_schema, (0.0, 50.0, 0.0), (100.0, 50.0, 0.0))
        .expect("trait");
    transaction
        .creer_point(&trait_a, &trait_b, (50.0, 25.0, 0.0))
        .expect("point");
    let entree = transaction
        .creer_point_connexion(&pompe, "entree", "energieMeca")
        .expect("point de connexion entrée");
    let sortie = transaction
        .creer_point_connexion(&pompe, "sortie", "fluide")
        .expect("point de connexion sortie");
    transaction
        .definir_champ(&entree, "typePoint", "tension")
        .expect("changement de type du point");
    // Refus : un point de connexion vit sur une bulle A0, et le sens
    // est « entree » ou « sortie ».
    transaction
        .creer_point_connexion(&projet, "entree", "tension")
        .expect_err("un point ne vit pas sur un conteneur");
    transaction
        .creer_point_connexion(&pompe, "gauche", "tension")
        .expect_err("sens inconnu refusé");
    // L'environnement porte les points de la vue initiale : un seul,
    // au premier niveau.
    let environnement = transaction
        .creer_objet(&Ref::racine(), TypeObjet::Environnement)
        .expect("environnement");
    transaction
        .creer_point_connexion(&environnement, "sortie", "chaleur")
        .expect("point de connexion de l'environnement");
    transaction
        .creer_objet(&Ref::racine(), TypeObjet::Environnement)
        .expect_err("un seul environnement");
    // Câble : sortie → entrée de même type, avec nœuds et segments.
    let sortie_env = transaction
        .creer_point_connexion(&environnement, "sortie", "chaleur")
        .expect("sortie de l'environnement");
    let entree_env = transaction
        .creer_point_connexion(&environnement, "entree", "chaleur")
        .expect("entrée de l'environnement");
    let cable = transaction
        .creer_cable(&environnement, &sortie_env, &entree_env)
        .expect("câble");
    let noeud = transaction
        .ajouter_noeud(&cable, -150.0, 30.0)
        .expect("nœud");
    transaction
        .deplacer_noeud(&noeud, -140.0, 25.0)
        .expect("déplacement du nœud");
    transaction
        .definir_type_segment(&cable, 1, "courbe")
        .expect("segment courbé");
    // Refus : types différents, et paire déjà reliée.
    transaction
        .creer_cable(&environnement, &sortie_env, &entree)
        .expect_err("types différents refusés");
    transaction
        .creer_cable(&environnement, &sortie_env, &entree_env)
        .expect_err("paire déjà reliée refusée");

    assert!(!transaction.est_vide());
    let entrees = transaction.entrees();
    assert!(entrees
        .iter()
        .all(|entree| entree.transaction.as_deref() == Some(transaction.identifiant())));
    assert!(entrees.iter().all(|entree| entree.auteur == "alice"));

    // Les entrées se rejouent : la transaction a construit un vrai état.
    let modele = rejouer(&journal_des(&entrees)).expect("rejeu");
    let pompe = modele.objet_vivant(&pompe).expect("pompe vivante");
    assert_eq!(pompe.nom.as_deref(), Some("Pompe hydraulique"));
    assert_eq!(modele.fleches.len(), 1);
    assert_eq!(modele.liaisons_joints.len(), 1);
    assert_eq!(modele.points.len(), 1);
    assert_eq!(modele.points_connexion.len(), 5);
    assert_eq!(modele.cables.len(), 1);
    let cable_rejoue = modele.cables.get(&cable).expect("câble rejoué");
    assert_eq!(cable_rejoue.sortie, sortie_env);
    assert_eq!(cable_rejoue.entree, entree_env);
    assert_eq!(cable_rejoue.noeuds, vec![noeud.clone()]);
    assert_eq!(
        modele.positions.get(&noeud),
        Some(&(-140.0, 25.0)),
        "le déplacement du nœud est rejoué"
    );
    assert_eq!(
        cable_rejoue.types_segments.get(&1).map(String::as_str),
        Some("courbe")
    );
    assert_eq!(
        modele
            .points_connexion
            .get(&entree)
            .map(|p| p.sens.as_str()),
        Some("entree")
    );
    assert_eq!(
        modele
            .champs
            .get(&entree)
            .and_then(|champs| champs.get("typePoint")),
        Some(&"tension".to_string())
    );
    assert_eq!(
        modele
            .points_connexion
            .get(&sortie)
            .map(|p| p.sens.as_str()),
        Some("sortie")
    );
    assert_eq!(
        modele
            .variantes
            .get(&pompe.id)
            .map(Vec::as_slice)
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn les_actions_dune_transaction_se_voient_entre_elles() {
    let mut transaction = Transaction::nouvelle("alice", &Modele::default());
    let projet = transaction
        .creer_objet(&Ref::racine(), TypeObjet::Conteneur)
        .expect("projet");
    // Créer puis renommer dans la même transaction : la validation
    // intermédiaire voit l'objet fraîchement créé.
    let bulle = transaction
        .creer_objet(&projet, TypeObjet::BulleA0)
        .expect("bulle");
    transaction
        .renommer_objet(&bulle, "Nouvelle bulle")
        .expect("renommage immédiat");
}

#[test]
fn une_liaison_supprimee_peut_etre_retacee() {
    let mut transaction = Transaction::nouvelle("alice", &Modele::default());
    let environnement = transaction
        .creer_objet(&Ref::racine(), TypeObjet::Environnement)
        .expect("environnement");
    let sortie = transaction
        .creer_point_connexion(&environnement, "sortie", "tension")
        .expect("sortie");
    let entree = transaction
        .creer_point_connexion(&environnement, "entree", "tension")
        .expect("entrée");

    // Câble supprimé : la même paire se retrace (régression : le
    // câble mort restait dans la carte et bloquait « déjà reliés »).
    let cable = transaction
        .creer_cable(&environnement, &sortie, &entree)
        .expect("câble");
    transaction.supprimer_objet(&cable).expect("suppression");
    transaction
        .creer_cable(&environnement, &sortie, &entree)
        .expect("recâblage après suppression");

    // Flèches : une liaison entre flèches supprimées se refait.
    let fleche_a = transaction
        .creer_fleche(&sortie, &entree, "x")
        .expect("flèche a");
    let fleche_b = transaction
        .creer_fleche(&entree, &sortie, "x")
        .expect("flèche b");
    transaction
        .relier_fleches(&fleche_a, &fleche_b)
        .expect("liaison");
    transaction
        .supprimer_objet(&fleche_a)
        .expect("suppression flèche a");
    let fleche_c = transaction
        .creer_fleche(&sortie, &entree, "x")
        .expect("flèche c");
    transaction
        .relier_fleches(&fleche_c, &fleche_b)
        .expect("reliaison après suppression");

    // Joints : idem.
    let projet = transaction
        .creer_objet(&Ref::racine(), TypeObjet::Conteneur)
        .expect("projet");
    let joint_a = transaction.creer_joint(&projet, "pivot").expect("joint a");
    let joint_b = transaction.creer_joint(&projet, "pivot").expect("joint b");
    transaction
        .relier_joints(&joint_a, &joint_b)
        .expect("liaison");
    transaction
        .supprimer_objet(&joint_a)
        .expect("suppression joint a");
    let joint_c = transaction.creer_joint(&projet, "pivot").expect("joint c");
    transaction
        .relier_joints(&joint_c, &joint_b)
        .expect("reliaison après suppression");

    // Une variante supprimée ne s'active plus.
    let bulle = transaction
        .creer_objet(&projet, TypeObjet::BulleA0)
        .expect("bulle");
    let variante = transaction.creer_variante(&bulle).expect("variante");
    transaction
        .supprimer_objet(&variante)
        .expect("suppression variante");
    transaction
        .activer_variante(&bulle, &variante)
        .expect_err("une variante morte ne s'active pas");
}

#[test]
fn suppression_en_cascade_depuis_une_transaction() {
    let mut transaction = Transaction::nouvelle("alice", &Modele::default());
    let projet = transaction
        .creer_objet(&Ref::racine(), TypeObjet::Conteneur)
        .expect("projet");
    let bulle = transaction
        .creer_objet(&projet, TypeObjet::BulleA0)
        .expect("bulle");
    transaction.creer_variante(&bulle).expect("variante");
    transaction.supprimer_objet(&projet).expect("suppression");

    let modele = rejouer(&journal_des(&transaction.entrees())).expect("rejeu");
    assert!(modele.objet_vivant(&projet).is_none());
    assert!(modele.objet_vivant(&bulle).is_none());
    assert_eq!(modele.vue_vivante().objets.len(), 0);
}

#[test]
fn actions_invalides_refusees() {
    let mut transaction = Transaction::nouvelle("alice", &Modele::default());
    let errante = reference("fantome");
    let erreur = transaction.creer_objet(&errante, TypeObjet::BulleA0);
    assert!(erreur.is_err(), "création dans un conteneur inexistant");
    assert!(transaction.est_vide(), "rien n'est émis en cas d'échec");

    let erreur = transaction.creer_joint(&Ref::racine(), "cardan");
    assert!(erreur.is_err(), "joint hors catalogue");

    let projet = transaction
        .creer_objet(&Ref::racine(), TypeObjet::Conteneur)
        .expect("projet");
    let erreur = transaction.creer_objet(&projet, TypeObjet::Joint);
    assert!(erreur.is_err(), "type réservé à une action dédiée");
}

#[test]
fn une_variante_active_peut_etre_desactivee() {
    let mut transaction = Transaction::nouvelle("alice", &Modele::default());
    let bulle = transaction
        .creer_objet(&Ref::racine(), TypeObjet::BulleA0)
        .expect("bulle");
    let variante = transaction.creer_variante(&bulle).expect("variante");
    transaction
        .activer_variante(&bulle, &variante)
        .expect("activation");
    transaction
        .desactiver_variante(&bulle)
        .expect("désactivation");

    // Désactiver sans variante active reste sans effet.
    transaction
        .desactiver_variante(&bulle)
        .expect("désactivation idempotente");

    let modele = rejouer(&journal_des(&transaction.entrees())).expect("rejeu");
    assert!(
        !modele.variante_active.contains_key(&bulle),
        "aucune variante active après désactivation"
    );
    assert_eq!(
        modele
            .variantes
            .get(&bulle)
            .map(Vec::as_slice)
            .unwrap()
            .len(),
        1,
        "la variante existe toujours, elle n'est plus active"
    );
}

#[test]
fn transaction_vide_ne_produit_rien() {
    let transaction = Transaction::nouvelle("bob", &Modele::default());
    assert!(transaction.est_vide());
    assert!(transaction.entrees().is_empty());
}
