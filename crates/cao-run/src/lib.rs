//! cao-run : exécution des programmes bash des bulles (cdc §4.6).
//!
//! Le **Run** assemble les programmes (codes début et fin) des bulles
//! du plateau courant dans un fichier texte — chaque bulle est
//! marquée par une borne `#CAO bulle <ref>` — écrit les données des
//! bulles (`bulles.txt`), puis lance le **runner** dans un conteneur
//! Docker : il lit le programme **ligne par ligne en re-ouvrant le
//! fichier** (curseur d'octets), ce qui rend les scripts
//! auto-modifiants fiables. Les sorties vivent dans `sorties.out`
//! (`numero|ref|texte`), les erreurs dans `erreurs.out`
//! (`ref|code|ligne`).
//!
//! L'image du conteneur (runner + utilitaires de chaînage :
//! `cao-ecrire-sortie`, `cao-derniere-sortie`, `cao-bulle`,
//! `cao-parametres`) est **embarquée** dans la crate et matérialisée
//! sur disque à la première exécution.

use cao_history::Modele;
use cao_model::{Ref, TypeObjet};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;
use std::process::Command;

/// Le fichier programme assemblé.
pub const FICHIER_PROGRAMME: &str = "programme.txt";
/// Les données des bulles du plateau (références, noms, paramètres,
/// points).
pub const FICHIER_BULLES: &str = "bulles.txt";
/// Les câbles du plateau : `LIAISON <ref source> <nom> <ref cible>`.
pub const FICHIER_LIAISONS: &str = "liaisons.txt";
/// Les sorties du run : `numero|ref|texte` (affichage sous bulle).
pub const FICHIER_SORTIES: &str = "sorties.out";
/// Les valeurs des points de sortie : `ref|nom|valeur`.
pub const FICHIER_VALEURS: &str = "valeurs.out";
/// Les erreurs d'exécution : `ref|code|ligne`.
pub const FICHIER_ERREURS: &str = "erreurs.out";
/// Le nom de l'image Docker du runner.
pub const IMAGE_RUNNER: &str = "cao-runner";

/// Les fichiers de l'image, embarqués (construits une seule fois).
const FICHIERS_IMAGE: [(&str, &str); 6] = [
    ("Dockerfile", include_str!("../image/Dockerfile")),
    ("runner.sh", include_str!("../image/runner.sh")),
    (
        "cao-ecrire-sortie.sh",
        include_str!("../image/cao-ecrire-sortie.sh"),
    ),
    ("cao-entree.sh", include_str!("../image/cao-entree.sh")),
    ("cao-bulle.sh", include_str!("../image/cao-bulle.sh")),
    (
        "cao-parametres.sh",
        include_str!("../image/cao-parametres.sh"),
    ),
];

/// Une bulle du plateau courant, avec son programme et ses
/// paramètres (cdc §4.6).
#[derive(Debug, Clone, PartialEq)]
pub struct BulleRun {
    /// La référence (identifiant dans `sorties.out`, `cao-bulle`...).
    pub reference: Ref,
    /// Le nom d'affichage.
    pub nom: String,
    /// Les paramètres : champs de base A0 + libres (hors codes).
    pub champs: BTreeMap<String, String>,
    /// Les points de connexion : (sens, nom, type) — le **nom**
    /// (unique par bulle, espaces permis) fait l'identifiant des
    /// sorties et entrées de `cao-ecrire-sortie`/`cao-entree` ; le
    /// **type** reste la clé des câbles (cdc §4.2, §4.6).
    pub points: Vec<(String, String, String)>,
    /// Le code bash de début.
    pub code_debut: String,
    /// Le code bash de fin.
    pub code_fin: String,
}

/// Les bulles à exécuter : les enfants bulle A0 du plateau, dans
/// l'ordre du journal (même celles sans code — elles comptent dans
/// l'ordre `cao-bulle precedente/prochaine`).
pub fn bulles_du_plateau(modele: &Modele, plateau: &Ref) -> Vec<BulleRun> {
    modele
        .enfants
        .get(plateau)
        .into_iter()
        .flatten()
        .filter(|reference| {
            modele
                .objet_vivant(reference)
                .is_some_and(|objet| objet.type_objet == TypeObjet::BulleA0)
        })
        .map(|reference| {
            let champs = modele.champs.get(reference).cloned().unwrap_or_default();
            let code_debut = champs.get("codeDebut").cloned().unwrap_or_default();
            let code_fin = champs.get("codeFin").cloned().unwrap_or_default();
            let champs: BTreeMap<String, String> = champs
                .iter()
                .filter(|(nom, _)| {
                    !nom.starts_with('~') && *nom != "codeDebut" && *nom != "codeFin"
                })
                .map(|(nom, valeur)| (nom.clone(), valeur.clone()))
                .collect();
            let points = modele
                .enfants
                .get(reference)
                .into_iter()
                .flatten()
                .filter(|point| {
                    modele
                        .objet_vivant(point)
                        .is_some_and(|objet| objet.type_objet == TypeObjet::PointConnexion)
                })
                .map(|point| {
                    let sens = modele
                        .points_connexion
                        .get(point)
                        .map(|connexion| connexion.sens.clone())
                        .unwrap_or_default();
                    let type_point = modele
                        .champs
                        .get(point)
                        .and_then(|champs| champs.get("typePoint"))
                        .cloned()
                        .unwrap_or_default();
                    // Le nom du point : celui de l'objet, sinon le
                    // type (identifiant historique, cdc §4.2).
                    let nom = modele
                        .objet_vivant(point)
                        .and_then(|objet| objet.nom.clone())
                        .unwrap_or_else(|| type_point.clone());
                    (sens, nom, type_point)
                })
                .collect();
            BulleRun {
                reference: reference.clone(),
                nom: modele
                    .objet_vivant(reference)
                    .and_then(|objet| objet.nom.clone())
                    .unwrap_or_else(|| "(sans nom)".to_string()),
                champs,
                points,
                code_debut,
                code_fin,
            }
        })
        .collect()
}

/// Attention : `champs` exclut les codes — ils sont relus séparément.
impl BulleRun {
    /// Le programme de la bulle : bornes + code début + code fin,
    /// prêt pour le runner.
    pub fn texte(&self) -> String {
        let mut texte = format!(
            "#CAO bulle {} {}\n",
            self.reference.comme_chaine(),
            self.nom
        );
        for code in [&self.code_debut, &self.code_fin] {
            if code.trim().is_empty() {
                continue;
            }
            texte.push_str(code.trim_end());
            texte.push('\n');
        }
        texte
    }
}

/// Le fichier programme complet : chaque bulle, dans l'ordre.
pub fn texte_programme(bulles: &[BulleRun]) -> String {
    bulles.iter().map(BulleRun::texte).collect()
}

/// Le fichier des données des bulles : l'ordre des `BULLE` fait
/// l'ordre `cao-bulle precedente/prochaine`, les `CHAMP` les
/// paramètres de `cao-parametres`, les `POINT` (format `|`
/// séparateur — noms et types peuvent contenir des espaces) les
/// sorties et entrées **nommées** de `cao-ecrire-sortie`/`cao-entree`.
pub fn texte_bulles(bulles: &[BulleRun], projet: &str) -> String {
    let plat = |texte: &str| texte.replace('|', " ");
    let mut texte = format!("PROJET {projet}\n");
    for bulle in bulles {
        texte.push_str(&format!("BULLE {}\n", bulle.reference.comme_chaine()));
        texte.push_str(&format!("NOM {}\n", bulle.nom));
        for (sens, nom, type_point) in &bulle.points {
            texte.push_str(&format!(
                "POINT|{}|{}|{}\n",
                plat(sens),
                plat(nom),
                plat(type_point)
            ));
        }
        for (nom, valeur) in &bulle.champs {
            // Une valeur sur une seule ligne (format plat).
            let valeur = valeur.replace(['\n', '\r'], "  ");
            texte.push_str(&format!("CHAMP {nom}={valeur}\n"));
        }
    }
    texte
}

/// Le fichier des câbles du plateau (cdc §4.3, §4.6) : une ligne
/// `LIAISON|<ref source>|<nom source>|<ref cible>|<nom cible>` par
/// câble vivant — les noms (avec espaces permis) sont ceux des points
/// reliés, le type reste la clé des câbles. `cao-entree` s'en sert
/// pour retrouver la valeur émise par la bulle source.
/// `proprietaire` : le porte-câbles du plateau — la bulle regardée,
/// ou l'environnement dans la vue initiale.
pub fn texte_liaisons(modele: &Modele, proprietaire: &Ref) -> String {
    modele
        .cables
        .iter()
        .filter(|(reference, _)| {
            modele.objet_vivant(reference).is_some()
                && modele
                    .objets
                    .get(reference)
                    .and_then(|objet| objet.parent.as_ref())
                    == Some(proprietaire)
        })
        .filter_map(|(_, cable)| {
            let source = modele.points_connexion.get(&cable.sortie)?;
            let cible = modele.points_connexion.get(&cable.entree)?;
            let nom_de = |point: &Ref, type_par_defaut: &str| {
                modele
                    .objet_vivant(point)
                    .and_then(|objet| objet.nom.clone())
                    .unwrap_or_else(|| type_par_defaut.to_string())
                    .replace('|', " ")
            };
            let type_source = modele
                .champs
                .get(&cable.sortie)
                .and_then(|champs| champs.get("typePoint"))
                .cloned()
                .unwrap_or_default();
            Some(format!(
                "LIAISON|{}|{}|{}|{}\n",
                source.bulle.comme_chaine(),
                nom_de(&cable.sortie, &type_source),
                cible.bulle.comme_chaine(),
                nom_de(&cable.entree, &type_source),
            ))
        })
        .collect()
}

/// Prépare un dossier de run : programme, données, liaisons,
/// sorties, valeurs et erreurs vides.
pub fn preparer(
    dossier: &Path,
    bulles: &[BulleRun],
    liaisons: &str,
    projet: &str,
) -> std::io::Result<()> {
    std::fs::create_dir_all(dossier)?;
    std::fs::write(dossier.join(FICHIER_PROGRAMME), texte_programme(bulles))?;
    std::fs::write(dossier.join(FICHIER_BULLES), texte_bulles(bulles, projet))?;
    std::fs::write(dossier.join(FICHIER_LIAISONS), liaisons)?;
    std::fs::write(dossier.join(FICHIER_SORTIES), "")?;
    std::fs::write(dossier.join(FICHIER_VALEURS), "")?;
    std::fs::write(dossier.join(FICHIER_ERREURS), "")?;
    Ok(())
}

/// Une sortie d'exécution : numéro, bulle émettrice, texte (cdc §4.6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sortie {
    /// Le numéro (1, 2, ...).
    pub numero: u64,
    /// La bulle émettrice.
    pub reference: Ref,
    /// Le texte.
    pub texte: String,
}

/// Une erreur d'exécution : ligne refusée (code non nul) d'une bulle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErreurLigne {
    /// La bulle en cours d'exécution.
    pub reference: Ref,
    /// Le code de sortie de la ligne.
    pub code: i32,
    /// La ligne fautive.
    pub ligne: String,
}

/// Les résultats d'un run : sorties et erreurs, regroupées par bulle.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Resultats {
    /// Les sorties, dans l'ordre d'écriture.
    pub sorties: Vec<Sortie>,
    /// Les erreurs, dans l'ordre.
    pub erreurs: Vec<ErreurLigne>,
}

/// Relit `sorties.out` et `erreurs.out` d'un dossier de run.
pub fn lire_resultats(dossier: &Path) -> Resultats {
    let sorties = std::fs::read_to_string(dossier.join(FICHIER_SORTIES))
        .unwrap_or_default()
        .lines()
        .filter_map(ligne_sortie)
        .collect();
    let erreurs = std::fs::read_to_string(dossier.join(FICHIER_ERREURS))
        .unwrap_or_default()
        .lines()
        .filter_map(ligne_erreur)
        .collect();
    Resultats { sorties, erreurs }
}

/// Analyse une ligne de sortie : `numero|ref|texte`.
fn ligne_sortie(ligne: &str) -> Option<Sortie> {
    let mut morceaux = ligne.splitn(3, '|');
    let numero = morceaux.next()?.parse().ok()?;
    let reference = Ref::depuis_chaine(morceaux.next()?);
    let texte = morceaux.next()?.to_string();
    Some(Sortie {
        numero,
        reference,
        texte,
    })
}

/// Analyse une ligne d'erreur : `ref|code|ligne`.
fn ligne_erreur(ligne: &str) -> Option<ErreurLigne> {
    let mut morceaux = ligne.splitn(3, '|');
    let reference = Ref::depuis_chaine(morceaux.next()?);
    let code = morceaux.next()?.parse().ok()?;
    let ligne = morceaux.next()?.to_string();
    Some(ErreurLigne {
        reference,
        code,
        ligne,
    })
}

/// Erreur d'exécution.
#[derive(Debug, thiserror::Error)]
pub enum ErreurRun {
    /// Docker est absent du poste (NF-9).
    #[error("Docker est absent de ce poste — le Run en a besoin (NF-9)")]
    DockerAbsent,
    /// Échec de la construction de l'image.
    #[error("construction de l'image {IMAGE_RUNNER} impossible : {0}")]
    Construction(String),
    /// Le lancement du conteneur a échoué.
    #[error("lancement du conteneur impossible : {0}")]
    Conteneur(String),
    /// Erreur d'entrée/sortie.
    #[error("erreur d'entrée/sortie : {0}")]
    Io(#[from] std::io::Error),
}

/// Docker est-il utilisable sur ce poste ?
pub fn docker_disponible() -> bool {
    Command::new("docker")
        .arg("--version")
        .output()
        .is_ok_and(|sortie| sortie.status.success())
}

/// Exécute le programme du dossier dans le conteneur, avec les
/// variables d'environnement `CAO_*` (cdc §4.6). Renvoie le journal
/// (sortie standard + erreurs du conteneur).
pub fn executer(dossier: &Path, projet: &str) -> Result<String, ErreurRun> {
    if !docker_disponible() {
        return Err(ErreurRun::DockerAbsent);
    }
    let dossier = dossier
        .canonicalize()
        .unwrap_or_else(|_| dossier.to_path_buf());
    assurer_image()?;
    let sortie = Command::new("docker")
        .args(["run", "--rm", "--volume"])
        .arg(format!("{}:/cao", dossier.display()))
        .args(["--workdir", "/cao"])
        .args(["-e", "CAO_PROGRAMME=/cao/programme.txt"])
        .args(["-e", "CAO_SORTIES=/cao/sorties.out"])
        .args(["-e", "CAO_VALEURS=/cao/valeurs.out"])
        .args(["-e", "CAO_LIAISONS=/cao/liaisons.txt"])
        .args(["-e", "CAO_ERREURS=/cao/erreurs.out"])
        .args(["-e", "CAO_BULLES=/cao/bulles.txt"])
        .arg("-e")
        .arg(format!("CAO_PROJET={projet}"))
        .arg(IMAGE_RUNNER)
        .output()?;
    if !sortie.status.success() {
        return Err(ErreurRun::Conteneur(
            String::from_utf8_lossy(&sortie.stderr).into_owned(),
        ));
    }
    let mut journal = String::from_utf8_lossy(&sortie.stdout).into_owned();
    journal.push_str(&String::from_utf8_lossy(&sortie.stderr));
    Ok(journal)
}

/// Matérialise les fichiers embarqués dans `~/.cao/runner` et
/// (re)construit l'image — le cache Docker rend les builds suivants
/// rapides, et une image périmée ne survit jamais à un changement des
/// scripts embarqués.
fn assurer_image() -> Result<(), ErreurRun> {
    let domicile = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    let dossier_image = Path::new(&domicile).join(".cao").join("runner");
    std::fs::create_dir_all(&dossier_image)?;
    for (nom, contenu) in FICHIERS_IMAGE {
        let chemin = dossier_image.join(nom);
        let mut fichier = std::fs::File::create(chemin)?;
        fichier.write_all(contenu.as_bytes())?;
    }
    let sortie = Command::new("docker")
        .args(["build", "-t"])
        .arg(IMAGE_RUNNER)
        .arg(&dossier_image)
        .output()?;
    if !sortie.status.success() {
        return Err(ErreurRun::Construction(
            String::from_utf8_lossy(&sortie.stderr).into_owned(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bulles_exemple() -> Vec<BulleRun> {
        vec![
            BulleRun {
                reference: Ref::depuis_chaine("aaa"),
                nom: "Première".into(),
                champs: BTreeMap::from([
                    ("action".to_string(), "Écrire une sortie".to_string()),
                    ("tension".to_string(), "12 V".to_string()),
                ]),
                points: vec![
                    (
                        "entree".to_string(),
                        "alimentation".to_string(),
                        "tension".to_string(),
                    ),
                    (
                        "sortie".to_string(),
                        "pression de travail".to_string(),
                        "pression".to_string(),
                    ),
                ],
                code_debut: "cao-ecrire-sortie \"hello\"".into(),
                code_fin: String::new(),
            },
            BulleRun {
                reference: Ref::depuis_chaine("bbb"),
                nom: "Deuxième".into(),
                champs: BTreeMap::new(),
                points: Vec::new(),
                code_debut: String::new(),
                code_fin: String::new(),
            },
        ]
    }

    #[test]
    fn programme_assemble_bornes_et_codes() {
        let texte = texte_programme(&bulles_exemple());
        assert!(texte.starts_with("#CAO bulle aaa Première\n"));
        assert!(texte.contains("cao-ecrire-sortie \"hello\"\n"));
        assert!(
            texte.contains("#CAO bulle bbb Deuxième\n"),
            "les bulles sans code ont leur borne (ordre cao-bulle)"
        );
    }

    #[test]
    fn donnees_bulles_sont_plates_et_dans_l_ordre() {
        let texte = texte_bulles(&bulles_exemple(), "Projet test");
        assert!(texte.starts_with("PROJET Projet test\n"));
        let lignes: Vec<&str> = texte.lines().collect();
        let position_aaa = lignes.iter().position(|l| *l == "BULLE aaa").unwrap();
        let position_bbb = lignes.iter().position(|l| *l == "BULLE bbb").unwrap();
        assert!(position_aaa < position_bbb, "ordre du journal");
        assert!(texte.contains("NOM Première\n"));
        assert!(
            texte.contains(
                "POINT|entree|alimentation|tension\nPOINT|sortie|pression de travail|pression\n"
            ),
            "les points nommés font les entrées/sorties des programmes"
        );
        assert!(texte.contains("CHAMP action=Écrire une sortie\n"));
        assert!(texte.contains("CHAMP tension=12 V\n"));
        assert!(
            !texte.contains("codeDebut"),
            "les codes restent au programme"
        );
    }

    #[test]
    fn resultats_se_relisent() {
        let dossier =
            std::env::temp_dir().join(format!("cao-run-test-{}", uuid::Uuid::now_v7().simple()));
        std::fs::create_dir_all(&dossier).unwrap();
        preparer(&dossier, &bulles_exemple(), "", "test").unwrap();
        std::fs::write(
            dossier.join(FICHIER_SORTIES),
            "1|aaa|première sortie\n2|bbb|avec | dans le texte\n",
        )
        .unwrap();
        std::fs::write(
            dossier.join(FICHIER_ERREURS),
            "bbb|127| commande_inconnue\n",
        )
        .unwrap();
        let resultats = lire_resultats(&dossier);
        assert_eq!(resultats.sorties.len(), 2);
        assert_eq!(resultats.sorties[0].numero, 1);
        assert_eq!(resultats.sorties[0].reference, Ref::depuis_chaine("aaa"));
        assert_eq!(
            resultats.sorties[1].texte, "avec | dans le texte",
            "le texte garde ses séparateurs"
        );
        assert_eq!(resultats.erreurs.len(), 1);
        assert_eq!(resultats.erreurs[0].code, 127);
        std::fs::remove_dir_all(&dossier).ok();
    }
}
