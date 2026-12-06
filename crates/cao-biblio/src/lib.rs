//! cao-biblio : bibliothèque applicative de bulles (cdc §4.5).
//!
//! Une bulle enregistrée devient une **fonction** de la bibliothèque
//! (JSON, un fichier par fonction dans `~/.cao/bibliotheque/`) : ses
//! points d'entrée sont les paramètres, ses points de sortie les
//! retours, son contenu l'assemblage (sous-bulles littérales ou appels
//! à d'autres fonctions — les **dépendances**).
//!
//! L'insertion dans un projet **génère les actions habituelles du
//! journal** (spec-journal §7 : la bibliothèque n'entre jamais dans le
//! journal) ; le projet référence les fonctions utilisées dans son
//! manifeste `bibliotheque.json` (fermeture transitive des
//! dépendances, modèle package.json).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub mod extraction;
pub mod instanciation;

pub use extraction::extraire;
pub use instanciation::{fermeture, instancier, resume, ResumeFonction};

/// Champ interne porté par une bulle insérée : le nom de la fonction
/// de bibliothèque qui l'a créée (marqueur de dépendance).
pub const CHAMP_FONCTION: &str = "~fonction";

/// Champ interne porté par une bulle insérée : la version de la
/// fonction de bibliothèque utilisée.
pub const CHAMP_VERSION: &str = "~version";

/// Nom du manifeste d'imports d'un projet.
pub const FICHIER_MANIFESTE: &str = "bibliotheque.json";

/// Un point de connexion enregistré : **paramètre** de la fonction
/// (`entree`) ou **retour** (`sortie`), avec son nom unique, son type
/// et sa position sur le plateau intérieur de la bulle (cdc §4.2).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PointBiblio {
    /// Le sens : `"entree"` ou `"sortie"`.
    pub sens: String,
    /// Le nom du point (unique par bulle, utilisé par les programmes
    /// du Run) ; absent = sans nom.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nom: Option<String>,
    /// Le type libre (`tension`, `integer`, ...).
    pub type_point: String,
    /// La position sur le plateau intérieur.
    pub position: (f64, f64),
}

/// L'adresse d'un point dans une fonction enregistrée : un point de
/// la bulle racine (`bulle` à `None`), ou le `point`-ième point de la
/// `bulle`-ième sous-bulle (cdc §4.5). Les points sont numérotés dans
/// l'ordre du journal — le même ordre à l'extraction et à
/// l'instanciation.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AdressePoint {
    /// L'index de la sous-bulle porteuse, `None` = la bulle racine.
    pub bulle: Option<usize>,
    /// L'index du point chez sa bulle porteuse.
    pub point: usize,
}

/// Un câble enregistré dans une fonction (cdc §4.5) : le tracé entre
/// deux points du plateau de la bulle, avec ses nœuds et ses segments
/// courbés. Le point de `sortie` est la **source effective** (sens
/// effectif vu depuis l'intérieur, cdc §4.2), l'`entree` le puits.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CableBiblio {
    /// Le point de départ (source effective).
    pub sortie: AdressePoint,
    /// Le point d'arrivée (puits effectif).
    pub entree: AdressePoint,
    /// Les nœuds intermédiaires, dans l'ordre du tracé.
    #[serde(default)]
    pub noeuds: Vec<(f64, f64)>,
    /// Les segments courbés, par index (`0..=noeuds.len()`).
    #[serde(default)]
    pub courbes: Vec<usize>,
}

/// Une bulle enregistrée : structure **littérale** (champs, codes,
/// points, sous-bulles), ou **appel** à une autre fonction de
/// bibliothèque (`fonction` renseigné) — une dépendance dont la
/// structure vit dans la bibliothèque.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BulleBiblio {
    /// Nom de la fonction appelée (dépendance), `None` = littérale.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fonction: Option<String>,
    /// Position sur le plateau du parent.
    pub position: (f64, f64),
    /// Champs (base A0 + libres) ; pour un appel : les surcharges
    /// locales de l'instance.
    #[serde(default)]
    pub champs: BTreeMap<String, String>,
    /// Code bash de début.
    #[serde(default)]
    pub code_debut: String,
    /// Code bash de fin.
    #[serde(default)]
    pub code_fin: String,
    /// Points de connexion.
    #[serde(default)]
    pub points: Vec<PointBiblio>,
    /// Sous-bulles (vide pour un appel : la structure vit dans la
    /// bibliothèque).
    #[serde(default)]
    pub contenu: Vec<BulleBiblio>,
    /// Câbles du plateau de la bulle (entre ses points et les points
    /// de ses sous-bulles).
    #[serde(default)]
    pub cables: Vec<CableBiblio>,
}

/// Une fonction de bibliothèque : la bulle enregistrée (cdc §4.5).
/// Les points d'entrée sont ses paramètres, les points de sortie ses
/// retours.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FonctionBiblio {
    /// Nom de la fonction (clé, nom de fichier).
    pub nom: String,
    /// Version (incrémentée à chaque enregistrement du même nom).
    #[serde(default = "version_defaut")]
    pub version: u64,
    /// Champs de base A0 + paramètres libres.
    #[serde(default)]
    pub champs: BTreeMap<String, String>,
    /// Code bash de début.
    #[serde(default)]
    pub code_debut: String,
    /// Code bash de fin.
    #[serde(default)]
    pub code_fin: String,
    /// Paramètres (entrées) et retours (sorties).
    #[serde(default)]
    pub points: Vec<PointBiblio>,
    /// Sous-bulles : littérales ou appels (dépendances).
    #[serde(default)]
    pub contenu: Vec<BulleBiblio>,
    /// Câbles du plateau de la bulle enregistrée.
    #[serde(default)]
    pub cables: Vec<CableBiblio>,
}

fn version_defaut() -> u64 {
    1
}

/// Une fonction importée par un projet.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Import {
    /// Nom de la fonction.
    pub fonction: String,
    /// Version utilisée.
    pub version: u64,
}

/// Le manifeste d'imports d'un projet : les fonctions de bibliothèque
/// qu'il utilise (fermeture transitive).
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Manifeste {
    /// Les imports, triés par nom.
    pub imports: Vec<Import>,
}

/// Erreur de bibliothèque.
#[derive(Debug, thiserror::Error)]
pub enum ErreurBiblio {
    /// La fonction demandée n'existe pas dans la bibliothèque.
    #[error("fonction inconnue dans la bibliothèque : {0}")]
    FonctionInconnue(String),
    /// Le fichier de la fonction est illisible ou invalide.
    #[error("fonction « {0} » illisible : {1}")]
    Illisible(String, #[source] serde_json::Error),
    /// Erreur d'entrée/sortie.
    #[error("erreur d'entrée/sortie : {0}")]
    Io(#[from] std::io::Error),
    /// Erreur de sérialisation JSON.
    #[error("erreur de sérialisation : {0}")]
    Serde(#[from] serde_json::Error),
    /// Dépendance cyclique.
    #[error("dépendance cyclique : {0}")]
    Cycle(String),
    /// Une action générée a été refusée par le cœur.
    #[error("insertion impossible : {0}")]
    Transaction(String),
}

/// La bibliothèque applicative : un dossier de fonctions JSON.
#[derive(Debug, Clone)]
pub struct Bibliotheque {
    chemin: PathBuf,
}

impl Bibliotheque {
    /// La bibliothèque par défaut de l'application :
    /// `~/.cao/bibliotheque/`.
    pub fn par_defaut() -> Self {
        let domicile = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
        Self::ouvrir(&Path::new(&domicile).join(".cao").join("bibliotheque"))
    }

    /// Ouvre (sans le créer) une bibliothèque dans un dossier.
    pub fn ouvrir(chemin: &Path) -> Self {
        Self {
            chemin: chemin.to_path_buf(),
        }
    }

    /// Le dossier de la bibliothèque.
    pub fn chemin(&self) -> &Path {
        &self.chemin
    }

    /// Les noms des fonctions enregistrées (ordre alphabétique).
    pub fn lister(&self) -> Vec<String> {
        let Ok(entrees) = std::fs::read_dir(&self.chemin) else {
            return Vec::new();
        };
        let mut noms: Vec<String> = entrees
            .flatten()
            .filter_map(|entree| {
                let chemin = entree.path();
                if chemin.extension().is_some_and(|e| e == "json") {
                    Some(chemin.file_stem()?.to_string_lossy().into_owned())
                } else {
                    None
                }
            })
            .collect();
        noms.sort();
        noms
    }

    /// Enregistre une fonction (écrase ; la version repart de la
    /// version existante + 1).
    pub fn enregistrer(&self, fonction: &FonctionBiblio) -> Result<(), ErreurBiblio> {
        let mut fonction = fonction.clone();
        if let Ok(existante) = self.charger(&fonction.nom) {
            fonction.version = fonction.version.max(existante.version + 1);
        }
        std::fs::create_dir_all(&self.chemin)?;
        let chemin = self.chemin_fichier(&fonction.nom);
        let texte = serde_json::to_string_pretty(&fonction)?;
        std::fs::write(chemin, texte)?;
        Ok(())
    }

    /// Charge une fonction par son nom.
    pub fn charger(&self, nom: &str) -> Result<FonctionBiblio, ErreurBiblio> {
        let chemin = self.chemin_fichier(nom);
        if !chemin.exists() {
            return Err(ErreurBiblio::FonctionInconnue(nom.to_string()));
        }
        let texte = std::fs::read_to_string(chemin)?;
        serde_json::from_str(&texte)
            .map_err(|erreur| ErreurBiblio::Illisible(nom.to_string(), erreur))
    }

    /// Le chemin du fichier d'une fonction (nom nettoyé).
    fn chemin_fichier(&self, nom: &str) -> PathBuf {
        self.chemin.join(format!("{}.json", nom_fichier(nom)))
    }
}

/// Nettoie un nom en nom de fichier sûr (lettres, chiffres, - et _).
pub fn nom_fichier(nom: &str) -> String {
    let nettoye: String = nom
        .trim()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    if nettoye.is_empty() {
        "sans-nom".to_string()
    } else {
        nettoye
    }
}

/// Lit le manifeste d'imports d'un projet ; absent = vide.
pub fn lire_manifeste(dossier: &Path) -> Manifeste {
    let chemin = dossier.join(FICHIER_MANIFESTE);
    let Ok(texte) = std::fs::read_to_string(chemin) else {
        return Manifeste::default();
    };
    serde_json::from_str(&texte).unwrap_or_default()
}

/// Écrit le manifeste d'imports d'un projet.
pub fn ecrire_manifeste(dossier: &Path, manifeste: &Manifeste) -> Result<(), ErreurBiblio> {
    let mut manifeste = manifeste.clone();
    manifeste
        .imports
        .sort_by(|a, b| a.fonction.cmp(&b.fonction));
    let texte = serde_json::to_string_pretty(&manifeste)?;
    std::fs::write(dossier.join(FICHIER_MANIFESTE), texte)?;
    Ok(())
}

/// Fusionne des imports : union par fonction, version maximale.
pub fn fusion_imports(manifeste: &Manifeste, ajouts: &[Import]) -> Manifeste {
    let mut imports = manifeste.imports.clone();
    for ajout in ajouts {
        match imports
            .iter_mut()
            .find(|import| import.fonction == ajout.fonction)
        {
            Some(existant) => existant.version = existant.version.max(ajout.version),
            None => imports.push(ajout.clone()),
        }
    }
    imports.sort_by(|a, b| a.fonction.cmp(&b.fonction));
    Manifeste { imports }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dossier_test(nom: &str) -> PathBuf {
        let dossier = std::env::temp_dir().join(format!(
            "cao-biblio-test-{nom}-{}",
            uuid::Uuid::now_v7().simple()
        ));
        std::fs::create_dir_all(&dossier).expect("dossier de test");
        dossier
    }

    fn fonction_exemple() -> FonctionBiblio {
        FonctionBiblio {
            nom: "Pompe hydraulique".into(),
            version: 1,
            champs: BTreeMap::from([("action".to_string(), "Pomper le fluide".to_string())]),
            code_debut: "echo demarrage".into(),
            code_fin: String::new(),
            points: vec![PointBiblio {
                nom: None,
                sens: "entree".into(),
                type_point: "tension".into(),
                position: (-250.0, 0.0),
            }],
            cables: Vec::new(),
            contenu: vec![BulleBiblio {
                fonction: None,
                position: (0.0, 0.0),
                champs: BTreeMap::new(),
                code_debut: String::new(),
                code_fin: String::new(),
                points: Vec::new(),
                contenu: Vec::new(),
                cables: Vec::new(),
            }],
        }
    }

    #[test]
    fn enregistrement_puis_lecture_roundtrip() {
        let dossier = dossier_test("roundtrip");
        let biblio = Bibliotheque::ouvrir(&dossier);
        biblio
            .enregistrer(&fonction_exemple())
            .expect("enregistrement");
        assert_eq!(biblio.lister(), vec!["Pompe-hydraulique".to_string()]);
        let lue = biblio.charger("Pompe hydraulique").expect("lecture");
        assert_eq!(lue.nom, "Pompe hydraulique");
        assert_eq!(lue.points.len(), 1);
        assert_eq!(lue.contenu.len(), 1);
    }

    #[test]
    fn reenregistrement_incremente_la_version() {
        let dossier = dossier_test("version");
        let biblio = Bibliotheque::ouvrir(&dossier);
        biblio.enregistrer(&fonction_exemple()).expect("v1");
        biblio.enregistrer(&fonction_exemple()).expect("v2");
        assert_eq!(biblio.charger("Pompe hydraulique").unwrap().version, 2);
    }

    #[test]
    fn fonction_inconnue_et_noms_fichiers() {
        let dossier = dossier_test("inconnue");
        let biblio = Bibliotheque::ouvrir(&dossier);
        assert!(matches!(
            biblio.charger("absente"),
            Err(ErreurBiblio::FonctionInconnue(_))
        ));
        assert_eq!(nom_fichier("Électrovanne 12V !"), "Électrovanne-12V--");
        assert_eq!(nom_fichier("  "), "sans-nom");
    }

    #[test]
    fn manifeste_fusion_et_persistance() {
        let dossier = dossier_test("manifeste");
        let manifeste = fusion_imports(
            &Manifeste::default(),
            &[Import {
                fonction: "pompe".into(),
                version: 1,
            }],
        );
        let manifeste = fusion_imports(
            &manifeste,
            &[Import {
                fonction: "pompe".into(),
                version: 3,
            }],
        );
        ecrire_manifeste(&dossier, &manifeste).expect("écriture");
        let relue = lire_manifeste(&dossier);
        assert_eq!(relue.imports.len(), 1, "union par fonction");
        assert_eq!(relue.imports[0].version, 3, "version maximale");
    }
}
