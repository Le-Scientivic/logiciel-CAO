//! cao-journal : lecture et écriture du journal d'actions `fmlog`.
//!
//! Le journal est le fichier de projet : un fichier texte append-only
//! dont chaque ligne est une action de la forme
//! `action(entrée1)(entrée2):(sortie1);` précédée de ses métadonnées
//! (auteur, estampille, transaction optionnelle).
//!
//! La grammaire complète est spécifiée dans `docs/spec-journal.md`.
//! Ce crate est purement syntaxique : il ne connaît pas la sémantique
//! des actions (rejeu, fusion et compaction vivent dans cao-history,
//! phase 1).

use cao_model::Valeur;
use std::fmt;

/// Action élémentaire du journal : `nom(entrées):(sorties);`.
#[derive(Debug, Clone, PartialEq)]
pub struct Action {
    /// Nom de l'action (ex. `creerObjet`).
    pub nom: String,
    /// Entrées consommées par l'action.
    pub arguments: Vec<Valeur>,
    /// Sorties produites par l'action (souvent les objets créés).
    pub sorties: Vec<Valeur>,
}

/// Une entrée du journal : métadonnées + action (spec-journal §5).
#[derive(Debug, Clone, PartialEq)]
pub struct Entree {
    /// Identifiant local de l'utilisateur à l'origine de l'action.
    pub auteur: String,
    /// Date-heure RFC 3339 de l'action.
    pub estampille: String,
    /// Regroupement optionnel des actions d'une même manipulation
    /// utilisateur ; unité de déplacement lors des fusions.
    pub transaction: Option<String>,
    /// L'action proprement dite.
    pub action: Action,
}

/// Marque de convergence posée par une compaction (spec-journal §7) :
/// mémorise quand et par qui le journal a été compacté, et l'empreinte
/// de l'état convergé.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarqueConvergence {
    /// Estampille RFC 3339 de la compaction.
    pub estampille: String,
    /// Auteur ayant déclenché la compaction.
    pub auteur: String,
    /// Empreinte FNV-1a 64 bits du journal compacté sérialisé
    /// (marque exclue).
    pub empreinte: u64,
}

/// Journal complet : version du format + entrées, dans l'ordre de rejeu.
#[derive(Debug, Clone, PartialEq)]
pub struct Journal {
    /// Version du format (spec-journal §2). Seule la version 1 est
    /// actuellement définie.
    pub version: u32,
    /// Marque de convergence de la dernière compaction, le cas échéant.
    pub marque_convergence: Option<MarqueConvergence>,
    /// Entrées du journal, dans l'ordre du fichier.
    pub entrees: Vec<Entree>,
}

/// Erreur d'analyse d'un journal, avec le numéro de ligne en cause.
#[derive(Debug, thiserror::Error)]
#[error("ligne {ligne} : {message}")]
pub struct ErreurAnalyse {
    /// Numéro de ligne (1-based) où l'erreur a été détectée ; 0 pour un
    /// problème de fichier (en-tête absent).
    pub ligne: usize,
    /// Description de l'erreur.
    pub message: String,
}

fn erreur(ligne: usize, message: impl Into<String>) -> ErreurAnalyse {
    ErreurAnalyse {
        ligne,
        message: message.into(),
    }
}

fn est_espace(caractere: char) -> bool {
    caractere == ' ' || caractere == '\t'
}

/// Caractères autorisés dans un `<mot>` (références, auteurs,
/// identifiants) : spec-journal §3.
fn est_caractere_mot(caractere: char) -> bool {
    caractere.is_alphanumeric() || caractere == '_' || caractere == '.' || caractere == '-'
}

fn est_debut_nom_action(caractere: char) -> bool {
    caractere.is_alphabetic() || caractere == '_'
}

/// Vérifie qu'un lexème correspond à `<nombre>` (spec-journal §3).
fn est_nombre(mot: &str) -> bool {
    let octets = mot.as_bytes();
    let mut position = usize::from(octets.first() == Some(&b'-'));
    let debut_entiere = position;
    while position < octets.len() && octets[position].is_ascii_digit() {
        position += 1;
    }
    if position == debut_entiere {
        return false;
    }
    if octets.get(position) == Some(&b'.') {
        position += 1;
        let debut_fraction = position;
        while position < octets.len() && octets[position].is_ascii_digit() {
            position += 1;
        }
        if position == debut_fraction {
            return false;
        }
    }
    position == octets.len()
}

/// Lit une suite de caractères-mots et avance la position.
fn lire_mot(caracteres: &[char], position: &mut usize) -> String {
    let mut mot = String::new();
    while let Some(caractere) = caracteres.get(*position) {
        if !est_caractere_mot(*caractere) {
            break;
        }
        mot.push(*caractere);
        *position += 1;
    }
    mot
}

fn passer_espaces(caracteres: &[char], position: &mut usize) {
    while let Some(caractere) = caracteres.get(*position) {
        if !est_espace(*caractere) {
            break;
        }
        *position += 1;
    }
}

impl Journal {
    /// Analyse un journal complet depuis son texte.
    ///
    /// La première ligne non vide et non commentée doit être l'en-tête
    /// `fmlog v1` ; chaque ligne suivante non vide et non commentée doit
    /// être une entrée complète.
    pub fn analyser(texte: &str) -> Result<Self, ErreurAnalyse> {
        let mut version: Option<u32> = None;
        let mut marque_convergence: Option<MarqueConvergence> = None;
        let mut entrees = Vec::new();

        for (index, brute) in texte.lines().enumerate() {
            let numero = index + 1;
            let ligne = brute.trim_matches(est_espace);
            if ligne.is_empty() {
                continue;
            }
            if ligne.starts_with('#') {
                if version.is_some() && marque_convergence.is_none() {
                    if let Some(corps) = ligne.strip_prefix("# convergence ") {
                        marque_convergence = Some(analyser_marque(corps, numero)?);
                    }
                }
                continue;
            }
            if version.is_none() {
                version = Some(analyser_en_tete(ligne, numero)?);
                continue;
            }
            entrees.push(analyser_entree(ligne, numero)?);
        }

        let version = version.ok_or_else(|| {
            erreur(
                0,
                "en-tête manquant : la première ligne doit être 'fmlog v1'",
            )
        })?;
        Ok(Self {
            version,
            marque_convergence,
            entrees,
        })
    }

    /// Sérialise le journal en texte `fmlog` (une entrée par ligne,
    /// fins de ligne LF).
    ///
    /// L'aller-retour est garanti : analyser puis sérialiser puis
    /// analyser redonne un journal identique (testé par la CI).
    pub fn serialiser(&self) -> String {
        let mut sortie = String::new();
        sortie.push_str("fmlog v");
        sortie.push_str(&self.version.to_string());
        sortie.push('\n');
        if let Some(marque) = &self.marque_convergence {
            sortie.push_str(&format!(
                "# convergence {} {} empreinte={:016x}\n",
                marque.estampille, marque.auteur, marque.empreinte
            ));
        }
        for entree in &self.entrees {
            sortie.push_str(&entree.auteur);
            sortie.push('@');
            sortie.push_str(&entree.estampille);
            if let Some(transaction) = &entree.transaction {
                sortie.push('#');
                sortie.push_str(transaction);
            }
            sortie.push(' ');
            sortie.push_str(&entree.action.nom);
            for argument in &entree.action.arguments {
                sortie.push('(');
                ecrire_valeur(&mut sortie, argument);
                sortie.push(')');
            }
            // Forme canonique : une paire vide dénote une liste vide
            // (spec-journal §3).
            if entree.action.arguments.is_empty() {
                sortie.push_str("()");
            }
            sortie.push(':');
            for resultat in &entree.action.sorties {
                sortie.push('(');
                ecrire_valeur(&mut sortie, resultat);
                sortie.push(')');
            }
            if entree.action.sorties.is_empty() {
                sortie.push_str("()");
            }
            sortie.push_str(";\n");
        }
        sortie
    }
}

fn analyser_en_tete(ligne: &str, numero: usize) -> Result<u32, ErreurAnalyse> {
    let apres = ligne
        .strip_prefix("fmlog")
        .ok_or_else(|| erreur(numero, "en-tête invalide : 'fmlog v<N>' attendu"))?;
    let apres = apres.trim_start_matches(est_espace);
    let apres = apres
        .strip_prefix('v')
        .ok_or_else(|| erreur(numero, "version manquante : 'fmlog v<N>' attendu"))?;
    let chiffres: String = apres.chars().take_while(char::is_ascii_digit).collect();
    if chiffres.is_empty() || chiffres != apres {
        return Err(erreur(numero, "version invalide dans l'en-tête"));
    }
    let version: u32 = chiffres
        .parse()
        .map_err(|_| erreur(numero, "version illisible dans l'en-tête"))?;
    if version != 1 {
        return Err(erreur(
            numero,
            format!("version {version} non supportée (attendue : 1)"),
        ));
    }
    Ok(version)
}

fn analyser_marque(corps: &str, numero: usize) -> Result<MarqueConvergence, ErreurAnalyse> {
    let mut parties = corps.split_whitespace();
    let estampille = parties
        .next()
        .ok_or_else(|| erreur(numero, "marque de convergence : estampille manquante"))?;
    let auteur = parties
        .next()
        .ok_or_else(|| erreur(numero, "marque de convergence : auteur manquant"))?;
    let empreinte_texte = parties
        .next()
        .ok_or_else(|| erreur(numero, "marque de convergence : empreinte manquante"))?;
    let hexa = empreinte_texte
        .strip_prefix("empreinte=")
        .ok_or_else(|| erreur(numero, "marque de convergence : 'empreinte=<hexa>' attendu"))?;
    let empreinte = u64::from_str_radix(hexa, 16)
        .map_err(|_| erreur(numero, "marque de convergence : empreinte invalide"))?;
    if parties.next().is_some() {
        return Err(erreur(numero, "marque de convergence : contenu en trop"));
    }
    Ok(MarqueConvergence {
        estampille: estampille.into(),
        auteur: auteur.into(),
        empreinte,
    })
}

fn analyser_entree(ligne: &str, numero: usize) -> Result<Entree, ErreurAnalyse> {
    let caracteres: Vec<char> = ligne.chars().collect();
    let mut position = 0usize;

    // Métadonnées : auteur@estampille[#transaction]
    let auteur = lire_mot(&caracteres, &mut position);
    if auteur.is_empty() {
        return Err(erreur(numero, "auteur manquant"));
    }
    if caracteres.get(position) != Some(&'@') {
        return Err(erreur(numero, "caractère '@' attendu après l'auteur"));
    }
    position += 1;

    let debut_estampille = position;
    while position < caracteres.len()
        && !est_espace(caracteres[position])
        && caracteres[position] != '#'
    {
        position += 1;
    }
    let estampille: String = caracteres[debut_estampille..position].iter().collect();
    if estampille.is_empty() {
        return Err(erreur(numero, "estampille manquante après '@'"));
    }

    let mut transaction = None;
    if caracteres.get(position) == Some(&'#') {
        position += 1;
        let mot = lire_mot(&caracteres, &mut position);
        if mot.is_empty() {
            return Err(erreur(
                numero,
                "identifiant de transaction manquant après '#'",
            ));
        }
        transaction = Some(mot);
    }

    // Au moins un espace sépare les métadonnées de l'action.
    if caracteres
        .get(position)
        .copied()
        .is_none_or(|c| !est_espace(c))
    {
        return Err(erreur(
            numero,
            "espace attendu entre les métadonnées et l'action",
        ));
    }
    passer_espaces(&caracteres, &mut position);

    // Nom de l'action
    if !caracteres
        .get(position)
        .copied()
        .is_some_and(est_debut_nom_action)
    {
        return Err(erreur(numero, "nom d'action manquant"));
    }
    // Le nom d'action est plus strict qu'un mot : lettres et chiffres
    // uniquement (ni '.' ni '-'), le premier caractère n'étant pas un
    // chiffre (déjà vérifié ci-dessus).
    let mut nom = String::new();
    while let Some(caractere) = caracteres.get(position) {
        if !caractere.is_alphanumeric() && *caractere != '_' {
            break;
        }
        nom.push(*caractere);
        position += 1;
    }

    // Arguments puis sorties
    let mut arguments = Vec::new();
    let mut sorties = Vec::new();
    loop {
        passer_espaces(&caracteres, &mut position);
        match caracteres.get(position) {
            Some('(') => {
                position += 1;
                passer_espaces(&caracteres, &mut position);
                // Paire vide : marqueur de liste vide (spec-journal §3).
                if caracteres.get(position) == Some(&')') {
                    position += 1;
                    continue;
                }
                let valeur = lire_valeur(&caracteres, &mut position, numero)?;
                arguments.push(valeur);
                passer_espaces(&caracteres, &mut position);
                if caracteres.get(position) != Some(&')') {
                    return Err(erreur(numero, "')' attendu après l'argument"));
                }
                position += 1;
            }
            Some(':') => {
                position += 1;
                break;
            }
            _ => return Err(erreur(numero, "argument ou ':' attendu")),
        }
    }
    loop {
        passer_espaces(&caracteres, &mut position);
        match caracteres.get(position) {
            Some('(') => {
                position += 1;
                passer_espaces(&caracteres, &mut position);
                // Paire vide : marqueur de liste vide (spec-journal §3).
                if caracteres.get(position) == Some(&')') {
                    position += 1;
                    continue;
                }
                let valeur = lire_valeur(&caracteres, &mut position, numero)?;
                sorties.push(valeur);
                passer_espaces(&caracteres, &mut position);
                if caracteres.get(position) != Some(&')') {
                    return Err(erreur(numero, "')' attendu après la sortie"));
                }
                position += 1;
            }
            Some(';') => {
                position += 1;
                break;
            }
            _ => return Err(erreur(numero, "sortie ou ';' attendue")),
        }
    }
    passer_espaces(&caracteres, &mut position);
    if position != caracteres.len() {
        return Err(erreur(numero, "contenu inattendu après ';'"));
    }

    Ok(Entree {
        auteur,
        estampille,
        transaction,
        action: Action {
            nom,
            arguments,
            sorties,
        },
    })
}

fn lire_valeur(
    caracteres: &[char],
    position: &mut usize,
    numero: usize,
) -> Result<Valeur, ErreurAnalyse> {
    match caracteres.get(*position).copied() {
        Some('"') => Ok(Valeur::Texte(lire_texte(caracteres, position, numero)?)),
        Some(caractere) if caractere == '-' || caractere.is_ascii_digit() => {
            let mot = lire_mot(caracteres, position);
            if est_nombre(&mot) {
                Ok(Valeur::Nombre(mot))
            } else {
                Ok(Valeur::Ref(cao_model::Ref::depuis_chaine(mot)))
            }
        }
        Some(caractere) if est_caractere_mot(caractere) => {
            let mot = lire_mot(caracteres, position);
            if mot.is_empty() {
                Err(erreur(numero, "valeur manquante"))
            } else {
                Ok(Valeur::Ref(cao_model::Ref::depuis_chaine(mot)))
            }
        }
        _ => Err(erreur(numero, "valeur manquante ou invalide")),
    }
}

fn lire_texte(
    caracteres: &[char],
    position: &mut usize,
    numero: usize,
) -> Result<String, ErreurAnalyse> {
    *position += 1; // guillemet ouvrant
    let mut texte = String::new();
    loop {
        match caracteres.get(*position).copied() {
            None => {
                return Err(erreur(
                    numero,
                    "texte non terminé (guillemet fermant manquant)",
                ))
            }
            Some('"') => {
                *position += 1;
                return Ok(texte);
            }
            Some('\\') => {
                *position += 1;
                let echappement = caracteres
                    .get(*position)
                    .copied()
                    .ok_or_else(|| erreur(numero, "échappement incomplet en fin de ligne"))?;
                let caractere = match echappement {
                    'n' => '\n',
                    't' => '\t',
                    'r' => '\r',
                    '"' => '"',
                    '\\' => '\\',
                    autre => {
                        return Err(erreur(numero, format!("échappement inconnu : '\\{autre}'")))
                    }
                };
                texte.push(caractere);
                *position += 1;
            }
            Some(caractere) => {
                texte.push(caractere);
                *position += 1;
            }
        }
    }
}

fn ecrire_valeur(sortie: &mut String, valeur: &Valeur) {
    match valeur {
        Valeur::Ref(reference) => sortie.push_str(reference.comme_chaine()),
        Valeur::Texte(texte) => ecrire_texte(sortie, texte),
        Valeur::Nombre(nombre) => sortie.push_str(nombre),
    }
}

fn ecrire_texte(sortie: &mut String, texte: &str) {
    sortie.push('"');
    for caractere in texte.chars() {
        match caractere {
            '"' => sortie.push_str("\\\""),
            '\\' => sortie.push_str("\\\\"),
            '\n' => sortie.push_str("\\n"),
            '\t' => sortie.push_str("\\t"),
            '\r' => sortie.push_str("\\r"),
            autre => sortie.push(autre),
        }
    }
    sortie.push('"');
}

impl fmt::Display for Action {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut texte = String::new();
        texte.push_str(&self.nom);
        for argument in &self.arguments {
            texte.push('(');
            ecrire_valeur(&mut texte, argument);
            texte.push(')');
        }
        texte.push(':');
        for sortie in &self.sorties {
            texte.push('(');
            ecrire_valeur(&mut texte, sortie);
            texte.push(')');
        }
        texte.push(';');
        f.write_str(&texte)
    }
}
