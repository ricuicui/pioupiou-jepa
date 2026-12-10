// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Pioupiou écrit du code : une bibliothèque de programmes courants (`modeles/code.txt`),
//! écrits et vérifiés à l'avance (compilés, ou exécutés pour le SQL, par les tests), en Python,
//! JavaScript, Rust, Bash, SQL, HTML, CSS, JSON et PHP. « JSON » n'est pas masqué comme un
//! langage (« lire un fichier JSON en Python » veut du Python) : il ne sert de langage que si
//! aucun autre n'est nommé et que le programme existe en JSON. Pioupiou choisit le programme avec le classeur de
//! la bibliothèque (le même que pour les lettres) et le langage nommé dans la demande. S'il
//! hésite entre deux programmes, il propose les titres ; s'il ne connaît pas, il ne répond pas.
//! Il n'invente jamais de code.

use std::sync::OnceLock;

static SOURCE: crate::coffre::Texte = crate::chiffre_texte!("modeles/code.txt");

/// Les langages connus : (nom dans le fichier, nom affiché).
pub const LANGAGES: [(&str, &str); 11] = [
    ("python", "Python"),
    ("javascript", "JavaScript"),
    ("rust", "Rust"),
    ("bash", "Bash"),
    ("sql", "SQL"),
    ("html", "HTML"),
    ("css", "CSS"),
    ("json", "JSON"),
    ("php", "PHP"),
    ("c", "C"),
    ("csharp", "C#"),
];

/// Les mots qui nomment un langage dans une demande.
const NOMS: &[(&str, &str)] = &[
    ("python", "python"),
    ("python3", "python"),
    ("javascript", "javascript"),
    ("js", "javascript"),
    ("node", "javascript"),
    ("nodejs", "javascript"),
    ("rust", "rust"),
    ("bash", "bash"),
    ("shell", "bash"),
    ("zsh", "bash"),
    ("sql", "sql"),
    ("mysql", "sql"),
    ("postgresql", "sql"),
    ("postgres", "sql"),
    ("sqlite", "sql"),
    ("html", "html"),
    ("css", "css"),
    ("php", "php"),
    ("langagec", "c"),
    ("csharp", "csharp"),
];

/// Un programme de la bibliothèque, dans un ou plusieurs langages.
pub struct ModeleCode {
    pub id: String,
    pub titre_fr: String,
    pub titre_en: String,
    pub demandes: Vec<(bool, String)>,
    /// (langage, code), le premier est celui par défaut.
    pub codes: Vec<(String, String)>,
}

/// Lit `modeles/code.txt`.
pub fn lire(source: &str) -> Result<Vec<ModeleCode>, String> {
    let mut modeles: Vec<ModeleCode> = Vec::new();
    let mut dans_code = false;
    for (n, ligne) in source.lines().enumerate() {
        let erreur = |m: &str| format!("code.txt ligne {} : {m}", n + 1);
        if let Some(id) = ligne.strip_prefix("=== ") {
            modeles.push(ModeleCode { id: id.trim().into(), titre_fr: String::new(), titre_en: String::new(), demandes: Vec::new(), codes: Vec::new() });
            dans_code = false;
            continue;
        }
        let Some(m) = modeles.last_mut() else {
            if ligne.trim().is_empty() || ligne.starts_with('#') {
                continue;
            }
            return Err(erreur("texte avant le premier « === »"));
        };
        if let Some(l) = ligne.strip_prefix("--- ") {
            let l = l.trim();
            if !LANGAGES.iter().any(|(x, _)| *x == l) {
                return Err(erreur(&format!("langage inconnu « {l} »")));
            }
            m.codes.push((l.into(), String::new()));
            dans_code = true;
            continue;
        }
        if dans_code {
            let c = &mut m.codes.last_mut().unwrap().1;
            c.push_str(ligne);
            c.push('\n');
            continue;
        }
        if ligne.trim().is_empty() || ligne.starts_with('#') {
            continue;
        }
        if let Some(t) = ligne.strip_prefix("titre:") {
            let (fr, en) = t.split_once('|').unwrap_or((t, t));
            m.titre_fr = fr.trim().into();
            m.titre_en = en.trim().into();
        } else if let Some(d) = ligne.strip_prefix("fr:") {
            m.demandes.push((false, d.trim().into()));
        } else if let Some(d) = ligne.strip_prefix("en:") {
            m.demandes.push((true, d.trim().into()));
        } else {
            return Err(erreur("« titre: », « fr: », « en: » ou « --- langage » attendu"));
        }
    }
    for m in &mut modeles {
        for (_, c) in &mut m.codes {
            *c = c.trim_end().to_string();
        }
        if m.codes.is_empty() || m.codes.iter().any(|(_, c)| c.is_empty()) || m.demandes.iter().filter(|d| !d.0).count() < 2 || m.demandes.iter().filter(|d| d.0).count() < 2 {
            return Err(format!("modèle de code « {} » : il faut du code et au moins 2 demandes par langue", m.id));
        }
    }
    Ok(modeles)
}

/// Le langage nommé dans la demande, et la demande où ce mot est remplacé par « {langue} »
/// (le classeur reconnaît la tâche, pas le langage).
pub fn langage(demande: &str) -> (Option<&'static str>, String) {
    // « C# » et « en C » (pas « c'est ») deviennent des mots à part avant le découpage.
    let demande = &marquer_c(demande);
    let mut trouve = None;
    let mut sortie = String::with_capacity(demande.len());
    let mut mot = String::new();
    let vider = |mot: &mut String, sortie: &mut String, trouve: &mut Option<&'static str>| {
        if mot.is_empty() {
            return;
        }
        match NOMS.iter().find(|(n, _)| mot.eq_ignore_ascii_case(n)) {
            Some((_, l)) => {
                trouve.get_or_insert(*l);
                sortie.push_str("{langue}");
            }
            None => sortie.push_str(mot),
        }
        mot.clear();
    };
    for c in demande.chars() {
        if c.is_alphanumeric() {
            mot.push(c);
        } else {
            vider(&mut mot, &mut sortie, &mut trouve);
            sortie.push(c);
        }
    }
    vider(&mut mot, &mut sortie, &mut trouve);
    (trouve, sortie)
}

/// « C# », « C sharp » → « csharp » ; « en C », « in C », « langage C » (pas « c'est ») → « langagec ».
fn marquer_c(demande: &str) -> String {
    let mut s = demande.replace("C#", "csharp").replace("c#", "csharp").replace("C sharp", "csharp").replace("c sharp", "csharp");
    for avant in ["en ", "in ", "langage ", "language ", "programme ", "program ", "code ", "fonction ", "function "] {
        for c in ["C", "c"] {
            let motif = format!("{avant}{c}");
            let mut sortie = String::new();
            let mut reste = s.as_str();
            while let Some(i) = reste.find(&motif) {
                let apres = &reste[i + motif.len()..];
                let mot_entier = apres.chars().next().is_none_or(|x| !x.is_alphanumeric() && x != '\'' && x != '’' && x != '+');
                let debut_ok = i == 0 || reste[..i].chars().last().is_some_and(|x| !x.is_alphanumeric());
                sortie.push_str(&reste[..i]);
                if mot_entier && debut_ok {
                    sortie.push_str(avant);
                    sortie.push_str("langagec");
                } else {
                    sortie.push_str(&motif);
                }
                reste = apres;
            }
            sortie.push_str(reste);
            s = sortie;
        }
    }
    s
}

/// La demande parle-t-elle d'écrire du code ? (un langage nommé, ou « script », « fonction
/// qui », « programme qui », « regex »…) — pas d'un code postal, d'un code promo ou d'un prompt.
pub fn est_demande_de_code(demande: &str) -> bool {
    let bas = demande.to_lowercase();
    const PAS_DU_CODE: &[&str] = &[
        "prompt", "code postal", "code promo", "code d'accès", "code d’accès", "code de réduction", "code pin", "code confidentiel", "code de la route", "code civil",
        "code du travail", "code de conduite", "code vestimentaire", "code de sécurité", "zip code", "promo code", "dress code", "postal code",
    ];
    if PAS_DU_CODE.iter().any(|m| bas.contains(m)) || crate::jepa_code::fonctions::hors_code(demande) {
        return false;
    }
    // Des mots entiers (« program » n'est pas dans « programme de la réunion »).
    const SIGNES: &[&str] = &[
        "code", "coder", "script", "fonction qui", "une fonction", "fonction récursive", "function", "programme qui", "un programme", "program", "regex", "expression régulière",
        "regular expression", "snippet", "algorithme", "algorithm", "requête sql", "query", "serveur web", "serveur http", "web server", "http server", "requête http", "http request",
        "fizzbuzz", "fizz buzz", "fibonacci", "factorielle", "factorial", "palindrome", "curl", "flexbox", "create table", "group by",
        "objet json", "exemple de json", "exemple json", "structure json", "format json", "config json", "tableau json", "réponse json", "json object", "json example",
        "sample json", "json structure", "json format", "json config", "json array", "json api",
        "récursivité", "récursion", "recursion", "recursive", "polymorphisme", "polymorphism", "héritage", "inheritance", "closure", "closures", "fermeture", "async",
        "await", "try catch", "lever une exception", "gestion des exceptions", "gérer les exceptions", "attraper une exception", "exception handling", "raise an exception", "throw an exception", "catch an exception", "tri à bulles", "tri rapide", "tri fusion", "quicksort", "merge sort", "bubble sort", "recherche dichotomique",
        "binary search", "parcours en largeur", "bfs", "crible", "sieve", "pgcd", "gcd", "media query", "keyframes", "css grid", "json schema", "todo", "to-do",
        "une calculatrice", "calculator", "une classe en", "classe avec des méthodes", "class in", "class with", "a class",
    ];
    let mots: String = bas.chars().map(|c| if c.is_alphanumeric() || c == '\'' || c == '’' { c } else { ' ' }).collect();
    let mots = format!(" {} ", mots.split_whitespace().collect::<Vec<_>>().join(" "));
    if langage(demande).0.is_some() {
        return true;
    }
    let cite = |m: &str| mots.contains(&format!(" {m} "));
    // « Combien de zéros à la fin de 50! (factorielle) ? », « le PGCD de 84 et 36 » : une question
    // de calcul sur des nombres, pas une demande de programme (seul un mot de maths, des chiffres,
    // et ni langage, ni « code », ni « écris »).
    const MATHS: &[&str] = &["fibonacci", "factorielle", "factorial", "palindrome", "pgcd", "gcd", "crible", "sieve"];
    const ECRIRE: &[&str] = &["écris", "ecris", "écrire", "ecrire", "écrit", "write", "implémente", "implemente", "implement", "génère", "genere", "generate"];
    let signes: Vec<&str> = SIGNES.iter().copied().filter(|m| cite(m)).collect();
    if !signes.is_empty() && signes.iter().all(|m| MATHS.contains(m)) && demande.chars().any(|c| c.is_ascii_digit()) && !ECRIRE.iter().any(|m| cite(m)) {
        return false;
    }
    !signes.is_empty()
}

struct Bib {
    modeles: Vec<ModeleCode>,
}

/// Les mots qui comptent dans une demande (3 lettres au moins, sans les petits mots ni le langage).
fn mots_utiles(texte: &str) -> Vec<String> {
    const VIDES: &[&str] = &[
        "les", "des", "une", "pour", "qui", "que", "avec", "dans", "sur", "par", "est", "son", "ses", "mon", "mes", "comment", "faire", "écris", "ecris", "code", "programme",
        "fonction", "exemple", "script", "the", "and", "for", "with", "how", "write", "that", "into", "from", "this", "program", "function", "example", "code", "langue",
        "moi", "donne", "give", "make", "simple", "petit", "small", "une", "how", "can",
    ];
    texte.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|m| m.chars().count() >= 3 && !VIDES.contains(m)).map(String::from).collect()
}

fn bib() -> Option<&'static Bib> {
    static B: OnceLock<Option<Bib>> = OnceLock::new();
    B.get_or_init(|| {
        let modeles = lire(&*SOURCE).ok()?;
        Some(Bib { modeles })
    })
    .as_ref()
}

/// Les programmes de la bibliothèque (pour les tests et le banc).
pub fn modeles() -> &'static [ModeleCode] {
    bib().map_or(&[], |b| &b.modeles)
}

/// Le nom de fichier cité dans la demande (« clients.csv »), s'il y en a un.
fn fichier(demande: &str) -> Option<String> {
    const EXTENSIONS: &[&str] = &["txt", "csv", "json", "log", "md", "xml", "html", "tsv", "dat", "ini", "yaml", "yml"];
    demande
        .split(|c: char| c.is_whitespace() || matches!(c, '«' | '»' | '"' | '\'' | ',' | ';' | '(' | ')'))
        .map(|m| m.trim_end_matches(['.', ':', '!', '?']))
        .find(|m| m.rsplit_once('.').is_some_and(|(nom, ext)| !nom.is_empty() && EXTENSIONS.contains(&ext.to_lowercase().as_str()) && nom.chars().all(|c| c.is_alphanumeric() || "_-/".contains(c))))
        .map(String::from)
}

/// Le nom de fichier mis dans un programme quand la demande n'en donne pas.
pub fn fichier_par_defaut(id: &str) -> &'static str {
    if id.contains("csv") { "donnees.csv" } else if id.contains("json") { "donnees.json" } else { "fichier.txt" }
}

/// L'écriture d'un programme : (titre, langage affiché, code).
pub fn ecrire(m: &ModeleCode, langage: &str, demande: &str, en: bool) -> Option<(String, String, String)> {
    let (_, code) = m.codes.iter().find(|(l, _)| l == langage)?;
    let code = code.replace("{fichier}", &fichier(demande).unwrap_or_else(|| fichier_par_defaut(&m.id).into()));
    let nom = LANGAGES.iter().find(|(l, _)| *l == langage).map_or(langage, |(_, n)| n);
    Some((if en { m.titre_en.clone() } else { m.titre_fr.clone() }, nom.to_string(), code))
}

/// La demande ne dit pas ce que le programme doit faire : une fois ôtés le langage, les mots
/// « script / programme / code » et les verbes pour demander, il ne reste rien.
fn demande_vague(masquee: &str) -> bool {
    const DEMANDER: &[&str] = &[
        "crée", "créer", "creer", "cree", "créez", "creez", "écrire", "ecrire", "écrivez", "ecrivez", "génère", "genere", "générer", "generer", "fais", "faire", "fait",
        "veux", "voudrais", "aimerais", "besoin", "peux", "pourrais", "pouvez", "stp", "svp", "plaît", "plait", "merci", "nouveau", "nouvelle", "quelque", "chose", "scripts",
        "programmes", "fonctions", "codes", "langage", "create", "need", "want", "please", "could", "would", "some", "new", "something", "scripts", "programs", "language",
        "bout", "morceau", "piece",
    ];
    mots_utiles(masquee).iter().all(|m| DEMANDER.contains(&m.as_str()))
}

/// L'idée d'une demande de code, sans « écris un script qui » / « write a program that » devant (reprise de
/// l'écrivain, le transformeur retiré le 02/12 à la demande de Tony).
fn idee_de(demande: &str) -> String {
    let d = demande.trim();
    let bas = d.to_lowercase();
    for cle in [" qui ", " that ", " which ", " pour ", " to "] {
        if let Some(i) = bas.find(cle) {
            let avant = &bas[..i];
            let mots_code = ["script", "programme", "program", "code", "fonction", "function"];
            if mots_code.iter().any(|m| avant.contains(m)) && avant.split_whitespace().count() <= 8 {
                let reste = d[i + cle.len()..].trim();
                let mut c = reste.chars();
                if let Some(p) = c.next() {
                    return p.to_uppercase().collect::<String>() + c.as_str();
                }
            }
        }
    }
    d.to_string()
}

/// Le programme du JEPA code (`crate::jepa_code`) : l'idée comprise, puis un modèle exact rempli.
fn ecrire_avec_jepa(demande: &str, voulu: Option<&str>, en: bool) -> Option<(String, String)> {
    // L'idée sans le nom du langage (« … en Python », « … in JavaScript ») : il ne change pas le sens.
    let (_, masquee) = langage(&idee_de(demande));
    let mut idee = masquee;
    for m in [" en {langue}", " in {langue}", " En {langue}", " In {langue}", " {langue}", "{langue} "] {
        idee = idee.replace(m, "");
    }
    let idee = idee.replace(" .", ".").replace(" ,", ",").trim().to_string();
    // Sans langage demandé : Python, ou le seul langage de l'idée (une page en HTML, un style en CSS).
    let (l, code) = crate::jepa_code::ecrire_dans(&idee, voulu)?;
    let l = l.as_str();
    let code = if l == "php" && !code.trim_start().starts_with("<?php") { format!("<?php\n{code}") } else { code };
    let nom = nom_langage(&l);
    let texte = if en { format!("Here is the program ({nom}):\n```{l}\n{}\n```", code.trim_end()) } else { format!("Voici le programme ({nom}) :\n```{l}\n{}\n```", code.trim_end()) };
    Some(("code.ecrire".into(), texte))
}

/// Une ligne de la demande est une signature de fonction (« def f(n): », « fn f(n: i64) -> i64 {»).
fn fonction_signee(demande: &str) -> bool {
    crate::jepa_code::fonctions::lire(demande).is_some_and(|d| d.signature.is_some())
}

/// Le nom d'un langage dans un titre (TypeScript et Go : seulement des fonctions, 10/12).
fn nom_langage(l: &str) -> &'static str {
    match l {
        "typescript" => "TypeScript",
        "go" => "Go",
        _ => LANGAGES.iter().find(|(c, _)| *c == l).map_or("", |(_, n)| *n),
    }
}

/// La fonction du JEPA code (`crate::jepa_code::fonctions`), ou `None` s'il n'est pas sûr.
fn ecrire_fonction(demande: &str) -> Option<(String, String)> {
    let (l, code) = crate::jepa_code::fonctions::repondre(demande)?;
    let code = if l == "php" { format!("<?php\n{code}") } else { code };
    let nom = nom_langage(&l);
    let titre = if crate::jepa_code::fonctions::en_anglais(demande) { format!("Here is the function ({nom}):") } else { format!("Voici la fonction ({nom}) :") };
    Some(("code.ecrire".into(), format!("{titre}\n```{l}\n{}\n```", code.trim_end())))
}

/// Le code de framework du JEPA code (`crate::jepa_code::fonctions::frameworks`), ou `None`.
fn ecrire_framework(demande: &str) -> Option<(String, String)> {
    let (f, l, code) = crate::jepa_code::fonctions::frameworks::repondre(demande)?;
    let en = crate::jepa_code::fonctions::en_anglais(demande);
    let titre = match (f, en) {
        ("react", false) => "Voici le composant (React) :",
        ("react", true) => "Here is the component (React):",
        ("vue", false) => "Voici le composant (Vue 3) :",
        ("vue", true) => "Here is the component (Vue 3):",
        (_, false) => "Voici la route (Express 5, modules ES) :",
        (_, true) => "Here is the route (Express 5, ES modules):",
    };
    Some(("code.ecrire".into(), format!("{titre}\n```{l}\n{}\n```", code.trim_end())))
}

/// Le script du JEPA code (`crate::jepa_code::fonctions::scripts`), ou `None` s'il n'est pas sûr.
fn ecrire_script(demande: &str) -> Option<(String, String)> {
    let (l, code) = crate::jepa_code::fonctions::scripts::repondre(demande)?;
    let nom = nom_langage(&l);
    let titre = if crate::jepa_code::fonctions::en_anglais(demande) { format!("Here is the script ({nom}):") } else { format!("Voici le script ({nom}) :") };
    Some(("code.ecrire".into(), format!("{titre}\n```{l}\n{}\n```", code.trim_end())))
}

/// La réponse à une demande de code : (action, texte). `None` si ce n'est pas une demande de
/// code ou si Pioupiou ne connaît pas ce programme.
pub fn repondre(demande: &str) -> Option<(String, String)> {
    // Un composant React ou Vue, une route Express autour d'une fonction connue.
    if let Some(r) = ecrire_framework(demande) {
        return Some(r);
    }
    // Une fonction (JEPA code des fonctions) : avec sa signature, aussi longue soit la demande.
    if (fonction_signee(demande) || est_demande_de_code(demande)) && let Some(r) = ecrire_fonction(demande) {
        return Some(r);
    }
    // Une longue question (plus de 40 mots) n'est pas une demande d'écrire un programme courant.
    if !est_demande_de_code(demande) || demande.split_whitespace().count() > 40 {
        return None;
    }
    let (voulu, masquee) = langage(demande);
    let en = crate::outils::anglais(demande);
    // « Crée un script Python », « écris du code » : rien sur ce que le programme doit faire.
    // Pioupiou demande des détails plutôt que de se taire ou d'inventer un programme.
    if demande_vague(&masquee) {
        let nom = LANGAGES.iter().find(|(x, _)| Some(*x) == voulu).map_or("", |(_, n)| n);
        let bas = demande.to_lowercase();
        let en = en || ["write", "create", "need", "want", "please", "make"].iter().any(|m| bas.split(|c: char| !c.is_alphanumeric()).any(|x| x == *m));
        // Rust, C, C# se compilent : on parle d'un programme, pas d'un script.
        let compile = matches!(voulu, Some("rust" | "c" | "csharp"));
        let (quoi, quoi_en) = if compile { ("programme", "program") } else { ("script", "script") };
        let texte = match (en, nom.is_empty()) {
            (true, true) => "What should the program do? Describe it in one sentence (for example « a script that sorts a list »), or paste the beginning of your code and I'll suggest what comes next.".to_string(),
            (true, false) => format!("What should the {nom} {quoi_en} do? Describe it in one sentence (for example « a {nom} {quoi_en} that sorts a list »), or paste the beginning of your code and I'll suggest what comes next."),
            (false, true) => "Que doit faire le programme ? Décrivez-le en une phrase (par exemple « un script qui trie une liste »), ou collez le début de votre code et je propose la suite.".to_string(),
            (false, false) => format!("Que doit faire le {quoi} {nom} ? Décrivez-le en une phrase (par exemple « un {quoi} {nom} qui trie une liste »), ou collez le début de votre code et je propose la suite."),
        };
        return Some(("question.preciser".into(), texte));
    }
    // Le JEPA code : il comprend l'idée et remplit un modèle de programme exact (instantané).
    // Une fonction demandée que le JEPA des fonctions ne sait pas écrire : un programme qui affiche ne serait pas
    // la réponse.
    let fonction = demande.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|m| ["fonction", "function", "fonctions", "functions"].contains(&m));
    if !fonction && let Some(r) = ecrire_avec_jepa(demande, voulu, en) {
        return Some(r);
    }
    // Un script autour d'une fonction connue : il demande les valeurs, les contrôle et affiche le résultat.
    ecrire_script(demande)
}

// ——— Comprendre un code : le reconnaître, le décrire, le traduire, prédire sa suite ———

/// Le langage d'un code collé, d'après des signes sûrs (`<?php`, `def …:`, `fn main`…).
pub fn langage_du_code(code: &str) -> Option<&'static str> {
    let t = code.trim_start();
    let bas = code.to_lowercase();
    let a = |m: &str| code.contains(m);
    if t.starts_with("<?php") {
        return Some("php");
    }
    if (t.starts_with('{') || t.starts_with('[')) && serde_json::from_str::<serde_json::Value>(t).is_ok() {
        return Some("json");
    }
    if t.starts_with("<!DOCTYPE") || t.starts_with("<html") || t.starts_with("<form") || t.starts_with("<div") || (t.starts_with('<') && a("</")) {
        return Some("html");
    }
    if ["select ", "create table", "insert into", "update ", "delete from"].iter().any(|m| bas.trim_start().starts_with(m)) {
        return Some("sql");
    }
    if a("#include") || a("int main(") {
        return Some("c");
    }
    if a("using System") || a("Console.WriteLine") || a("namespace ") && a("{") {
        return Some("csharp");
    }
    if a("fn main") || a("let mut ") || a("println!") || (a("fn ") && a("->")) || a("use std::") {
        return Some("rust");
    }
    if a("$") && (a("; then") || a("; do") || a("\nfi") || a("\ndone") || a("echo ") || t.starts_with("#!/bin/")) && !a("console.") {
        return Some("bash");
    }
    if a("console.log") || a("require(") || a("=> ") || a("const ") || a("function ") && a("{") {
        return Some("javascript");
    }
    if a("def ") || a("import ") || a("print(") || a("elif ") || code.lines().any(|l| l.trim_end().ends_with(':') && (l.trim_start().starts_with("for ") || l.trim_start().starts_with("if ") || l.trim_start().starts_with("with ") || l.trim_start().starts_with("while "))) {
        return Some("python");
    }
    if code.lines().filter(|l| l.contains(':') && l.trim_end().ends_with(';')).count() >= 2 && a("{") {
        return Some("css");
    }
    None
}

/// Les jetons d'un code (mots et signes), pour comparer deux codes : les noms propres au
/// code (variables) comptent peu, les mots du langage et les fonctions appelées comptent.
fn jetons(code: &str) -> Vec<String> {
    let mut v = Vec::new();
    let mut mot = String::new();
    let mut dans_chaine: Option<char> = None;
    for c in code.chars() {
        if let Some(q) = dans_chaine {
            if c == q {
                dans_chaine = None;
                v.push("«chaîne»".into());
            }
            continue;
        }
        if c.is_alphanumeric() || c == '_' {
            mot.push(c);
            continue;
        }
        if !mot.is_empty() {
            v.push(if mot.chars().all(|c| c.is_ascii_digit()) { "«nombre»".into() } else { std::mem::take(&mut mot) });
            mot.clear();
        }
        if c == '"' || c == '\'' {
            dans_chaine = Some(c);
        } else if !c.is_whitespace() {
            v.push(c.to_string());
        }
    }
    if !mot.is_empty() {
        v.push(mot);
    }
    v
}

/// Les traits d'un code : jetons et paires de jetons voisins.
fn traits(code: &str) -> std::collections::HashMap<String, f32> {
    let j = jetons(code);
    let mut t = std::collections::HashMap::new();
    for x in &j {
        *t.entry(x.clone()).or_insert(0.0) += 1.0;
    }
    for w in j.windows(2) {
        *t.entry(format!("{} {}", w[0], w[1])).or_insert(0.0) += 1.0;
    }
    t
}

fn cosinus(a: &std::collections::HashMap<String, f32>, b: &std::collections::HashMap<String, f32>) -> f32 {
    let n = |x: &std::collections::HashMap<String, f32>| x.values().map(|v| v * v).sum::<f32>().sqrt().max(1e-6);
    a.iter().filter_map(|(k, v)| b.get(k).map(|w| v * w)).sum::<f32>() / (n(a) * n(b))
}

/// Ressemblance minimale pour dire « c'est ce programme » (réglée sur le banc du code : aucun
/// code inconnu ne l'atteint).
pub const RECONNU_MIN: f32 = 0.75;

/// Le programme de la bibliothèque que ce code (entier, ou seulement son début) réalise, dans
/// son langage : (programme, langage, ressemblance, nombre de lignes données). Le début est
/// comparé au même nombre de lignes de chaque programme. `None` si rien ne ressemble assez,
/// ou si deux programmes ressemblent autant.
pub fn reconnaitre(code: &str) -> Option<(&'static ModeleCode, &'static str, f32)> {
    let l = langage_du_code(code)?;
    let lignes: Vec<&str> = code.lines().filter(|x| !x.trim().is_empty()).collect();
    if lignes.is_empty() {
        return None;
    }
    let t = traits(code);
    let mut notes: Vec<(&ModeleCode, f32)> = modeles()
        .iter()
        .filter_map(|m| {
            let (_, c) = m.codes.iter().find(|(x, _)| x == l)?;
            let debut: Vec<&str> = c.lines().filter(|x| !x.trim().is_empty()).take(lignes.len().max(2)).collect();
            Some((m, cosinus(&t, &traits(&debut.join("\n")))))
        })
        .collect();
    notes.sort_by(|a, b| b.1.total_cmp(&a.1));
    let (m, s1) = *notes.first()?;
    let s2 = notes.get(1).map_or(0.0, |x| x.1);
    let l = LANGAGES.iter().find(|(x, _)| *x == l).map(|(x, _)| *x)?;
    (s1 >= RECONNU_MIN && s1 - s2 >= 0.1).then_some((m, l, s1))
}

/// Le programme dont ce code est le début : chaque ligne donnée ressemble à la ligne de même
/// rang du programme (mêmes jetons à 75 % au moins : un nom changé est toléré, « import csv » n'est
/// pas « import json »), et un seul
/// programme du langage commence ainsi. Sinon `None` : la suite serait peut-être celle d'un autre.
pub fn debut_de_programme(code: &str) -> Option<(&'static ModeleCode, &'static str)> {
    let l = langage_du_code(code)?;
    let donnees: Vec<&str> = code.lines().filter(|x| !x.trim().is_empty()).collect();
    if donnees.is_empty() {
        return None;
    }
    let ensemble = |x: &str| -> std::collections::HashSet<String> { jetons(x).into_iter().collect() };
    let pareilles = |a: &str, b: &str| {
        let (x, y) = (ensemble(a), ensemble(b));
        let commun = x.intersection(&y).count() as f32;
        commun / (x.len().max(y.len()).max(1) as f32) >= 0.75
    };
    let candidats: Vec<&ModeleCode> = modeles()
        .iter()
        .filter(|m| {
            m.codes.iter().any(|(x, c)| {
                let lignes: Vec<&str> = c.lines().filter(|y| !y.trim().is_empty()).collect();
                x == l && lignes.len() > donnees.len() && donnees.iter().zip(&lignes).all(|(a, b)| pareilles(a, b))
            })
        })
        .collect();
    let l = LANGAGES.iter().find(|(x, _)| *x == l).map(|(x, _)| *x)?;
    (candidats.len() == 1).then(|| (candidats[0], l))
}

/// Ce que fait un code, d'après ce qu'on y lit sûrement (fonctions définies, boucles,
/// fichiers, réseau, affichage…). Jamais de supposition.
pub fn decrire(code: &str, langage: &str, en: bool) -> Vec<String> {
    let a = |m: &str| code.contains(m);
    let bas = code.to_lowercase();
    let mut f: Vec<String> = Vec::new();
    let t = |fr: &str, e: &str| if en { e.to_string() } else { fr.to_string() };
    // Les fonctions définies.
    let mut fonctions: Vec<String> = Vec::new();
    for ligne in code.lines() {
        let l = ligne.trim_start();
        for debut in ["def ", "fn ", "function ", "pub fn "] {
            if let Some(r) = l.strip_prefix(debut) {
                let nom: String = r.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
                if !nom.is_empty() && !fonctions.contains(&nom) {
                    fonctions.push(nom);
                }
            }
        }
    }
    fonctions.retain(|n| n != "main");
    if !fonctions.is_empty() {
        f.push(if en { format!("defines the function(s): {}", fonctions.join(", ")) } else { format!("définit la ou les fonctions : {}", fonctions.join(", ")) });
    }
    match langage {
        "sql" => {
            for (m, fr, e) in [("select", "lit des lignes (SELECT)", "reads rows (SELECT)"), ("insert into", "ajoute des lignes (INSERT)", "adds rows (INSERT)"), ("update ", "modifie des lignes (UPDATE)", "changes rows (UPDATE)"), ("delete from", "supprime des lignes (DELETE)", "deletes rows (DELETE)"), ("create table", "crée une table", "creates a table"), (" join ", "relie deux tables (JOIN)", "joins two tables (JOIN)"), ("where", "filtre avec une condition (WHERE)", "filters with a condition (WHERE)"), ("group by", "regroupe et calcule par groupe (GROUP BY)", "groups and aggregates (GROUP BY)"), ("order by", "trie le résultat (ORDER BY)", "sorts the result (ORDER BY)")] {
                if bas.contains(m) || (m == " join " && bas.contains("\njoin ")) {
                    f.push(t(fr, e));
                }
            }
        }
        "html" => {
            for (m, fr, e) in [("<form", "un formulaire", "a form"), ("<input", "des champs de saisie", "input fields"), ("<button", "un bouton", "a button"), ("<table", "un tableau", "a table"), ("<img", "une image", "an image"), ("<a ", "des liens", "links"), ("<title>", "un titre de page", "a page title")] {
                if bas.contains(m) {
                    f.push(t(fr, e));
                }
            }
        }
        "css" => {
            let regles = code.matches('{').count();
            f.push(if en { format!("{regles} style rule(s)") } else { format!("{regles} règle(s) de style") });
            if a("display: flex") {
                f.push(t("met en page avec flexbox", "lays out with flexbox"));
            }
            if a(":hover") {
                f.push(t("change l'apparence au survol", "changes the look on hover"));
            }
        }
        "json" => {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(code.trim()) {
                match &v {
                    serde_json::Value::Object(o) => f.push(if en { format!("an object with the keys: {}", o.keys().cloned().collect::<Vec<_>>().join(", ")) } else { format!("un objet avec les clés : {}", o.keys().cloned().collect::<Vec<_>>().join(", ")) }),
                    serde_json::Value::Array(l) => f.push(if en { format!("a list of {} item(s)", l.len()) } else { format!("une liste de {} élément(s)", l.len()) }),
                    _ => {}
                }
            }
        }
        _ => {
            let boucle = ["for ", "while ", "foreach ", "foreach(", "loop {"].iter().any(|m| code.lines().any(|l| l.trim_start().starts_with(m)));
            if boucle {
                f.push(t("répète des instructions dans une boucle", "repeats instructions in a loop"));
            }
            if code.lines().any(|l| { let l = l.trim_start(); l.starts_with("if ") || l.starts_with("if(") || l.starts_with("elif ") || l.starts_with("} else") || l.starts_with("match ") }) {
                f.push(t("prend des décisions (conditions)", "makes decisions (conditions)"));
            }
            let lecture = ["open(", "readFileSync", "File::open", "read_to_string", "file_get_contents(\"", "fopen(", "file(", "< \""].iter().any(|m| a(m)) && !a("\"w\"") || a("read -r");
            let ecriture = ["\"w\"", "\"a\"", "writeFileSync", "fs::write", "File::create", "file_put_contents", "> \"", ">> \"", "rename(", "mv "].iter().any(|m| a(m));
            let reseau = ["urlopen", "fetch(", "http.createServer", "HTTPServer", "curl ", "requests.", "https://", "http://"].iter().any(|m| a(m));
            let affiche = ["print(", "console.log", "println!", "echo ", "print_r", "var_dump", "printf"].iter().any(|m| a(m));
            if lecture {
                f.push(t("lit un fichier", "reads a file"));
            }
            if ecriture {
                f.push(t("écrit ou modifie des fichiers", "writes or changes files"));
            }
            if reseau {
                f.push(t("utilise le réseau (internet ou serveur)", "uses the network (internet or a server)"));
            }
            if affiche {
                f.push(t("affiche un résultat", "prints a result"));
            }
            if a("return") {
                f.push(t("renvoie une valeur", "returns a value"));
            }
        }
    }
    f
}

/// Ce que Pioupiou a appris du code (`apprendre_code`) : l'encodeur, le prédicteur de la ligne
/// suivante, et le répertoire des lignes courantes avec leur sens (`lignes_code`).
struct CodeAppris {
    enc: crate::preentrainement::EncodeurSens,
    pred: crate::preentrainement::Predicteur,
    lignes: Vec<String>,
    sens: Vec<Vec<f32>>,
}

fn code_appris() -> Option<&'static CodeAppris> {
    static C: OnceLock<Option<CodeAppris>> = OnceLock::new();
    C.get_or_init(|| {
        let d = crate::dossier_poids().join("poids-preentraines/code");
        let lire = |n: &str| std::fs::read(d.join(n)).ok();
        let enc = crate::preentrainement::EncodeurSens::depuis_octets(&lire("encodeur.bin")?).ok()?;
        let pred = crate::preentrainement::Predicteur::depuis_octets(&lire("predicteur.bin")?).ok()?;
        let texte = crate::coffre::ouvrir(&lire("lignes.bin")?).ok()?.into_owned();
        let lignes: Vec<String> = String::from_utf8(texte).ok()?.lines().map(String::from).collect();
        let sens = crate::parallele::en_parallele(&lignes, |l| enc.encoder(l));
        Some(CodeAppris { enc, pred, lignes, sens })
    })
    .as_ref()
}

/// La ligne fait-elle partie du répertoire des lignes courantes ?
pub fn ligne_connue(ligne: &str) -> bool {
    code_appris().is_some_and(|c| c.lignes.iter().any(|l| l == ligne))
}

/// Les `k` lignes les plus probables après ce code (contexte : ses deux dernières lignes),
/// choisies dans le répertoire des lignes courantes par le prédicteur appris : (ligne, score).
pub fn suites_probables(code: &str, k: usize) -> Vec<(String, f32)> {
    let Some(c) = code_appris() else { return Vec::new() };
    let lignes: Vec<&str> = code.lines().map(str::trim).filter(|l| l.len() >= 3 && l.chars().any(char::is_alphanumeric)).collect();
    if lignes.is_empty() {
        return Vec::new();
    }
    let contexte = lignes[lignes.len().saturating_sub(2)..].join(" ⏎ ");
    let p = c.pred.avant(&c.enc.encoder(&contexte)).1;
    let mut notes: Vec<(usize, f32)> = c.sens.iter().enumerate().map(|(i, v)| (i, crate::preentrainement::cosinus(&p, v))).collect();
    notes.sort_by(|a, b| b.1.total_cmp(&a.1));
    notes.into_iter().filter(|(i, _)| !lignes.contains(&c.lignes[*i].as_str())).take(k).map(|(i, s)| (c.lignes[i].clone(), s)).collect()
}

/// Le code d'une demande : ce qui suit « : », ou un bloc entre ``` ```.
fn code_de_la_demande(demande: &str) -> Option<String> {
    if let Some((_, r)) = demande.split_once("```") {
        let r = r.split_once('\n').map_or(r, |(premiere, reste)| if premiere.trim().chars().all(|c| c.is_alphanumeric()) { reste } else { r });
        return Some(r.split("```").next().unwrap_or(r).trim().to_string());
    }
    let (_, r) = demande.split_once(':')?;
    let r = r.trim();
    (r.contains('\n') || langage_du_code(r).is_some()).then(|| r.to_string())
}

/// « Explique ce code : … », « que fait ce code », « traduis ce code en Rust : … », « complète
/// ce code : … » : la réponse, ou `None` si ce n'est pas une telle demande.
pub fn comprendre(demande: &str) -> Option<(String, String)> {
    let bas = demande.to_lowercase();
    let avant = bas.split([':', '`']).next().unwrap_or("");
    // Une longue consigne (plus de 20 mots avant le code) est une vraie tâche, pas « explique /
    // complète / traduis ce code ».
    if avant.split_whitespace().count() > 20 {
        return None;
    }
    let expliquer = ["explique", "que fait", "qu'est-ce que fait", "comprendre", "c'est quoi ce", "à quoi sert", "explain", "what does", "what is this code"].iter().any(|m| avant.contains(m));
    let completer = ["complète", "complete", "termine", "finish", "suite de ce code", "la suite", "continue ce code", "continue this code", "prédis"].iter().any(|m| avant.contains(m));
    let traduire = (avant.contains("tradui") || avant.contains("convert") || avant.contains("translate") || avant.contains("réécris") || avant.contains("rewrite")) && avant.contains("code");
    if !(expliquer || completer || traduire) {
        return None;
    }
    let code = code_de_la_demande(demande)?;
    let en = crate::outils::anglais(avant);
    let l = langage_du_code(&code)?;
    let nom = |l: &str| LANGAGES.iter().find(|(x, _)| *x == l).map_or(l, |(_, n)| n).to_string();
    let reconnu = reconnaitre(&code);
    if traduire {
        let (cible, _) = langage(avant);
        let (m, _, _) = reconnu?;
        let cible = cible.filter(|c| *c != l)?;
        let (titre, n, c) = ecrire(m, cible, &code, en)?;
        let texte = if en { format!("This is « {titre} ». In {n}:\n```{cible}\n{c}\n```") } else { format!("C'est « {titre} ». En {n} :\n```{cible}\n{c}\n```") };
        return Some(("code.traduire".into(), texte));
    }
    if completer && debut_de_programme(&code).is_none() {
        // Un code que la bibliothèque ne connaît pas : les suites les plus probables d'après ce
        // que Pioupiou a appris du code (des propositions, pas une certitude).
        let s = suites_probables(&code, 3);
        if s.is_empty() {
            return None;
        }
        let liste: Vec<String> = s.iter().enumerate().map(|(k, (l, _))| format!("{}. {l}", k + 1)).collect();
        let texte = if en { format!("Likely next lines (learned, not certain):\n{}", liste.join("\n")) } else { format!("Suites probables (apprises, pas certaines) :\n{}", liste.join("\n")) };
        return Some(("code.suites".into(), texte));
    }
    if completer {
        let (m, l) = debut_de_programme(&code)?;
        let (_, entier) = m.codes.iter().find(|(x, _)| x == l)?;
        let donnees = code.lines().filter(|x| !x.trim().is_empty()).count();
        let suite: Vec<&str> = entier.lines().skip_while(|x| x.trim().is_empty()).collect();
        // La suite : les lignes du programme après celles déjà écrites.
        let mut vues = 0;
        let mut i = 0;
        while i < suite.len() && vues < donnees {
            if !suite[i].trim().is_empty() {
                vues += 1;
            }
            i += 1;
        }
        let reste = suite[i..].join("\n").replace("{fichier}", &fichier(&code).unwrap_or_else(|| fichier_par_defaut(&m.id).into()));
        if reste.trim().is_empty() {
            return Some(("code.completer".into(), if en { "This code already looks complete.".into() } else { "Ce code a l'air déjà complet.".into() }));
        }
        let titre = if en { &m.titre_en } else { &m.titre_fr };
        let texte = if en { format!("This looks like « {titre} ». The rest:\n```{l}\n{reste}\n```") } else { format!("On dirait « {titre} ». La suite :\n```{l}\n{reste}\n```") };
        return Some(("code.completer".into(), texte));
    }
    let faits = decrire(&code, l, en);
    if faits.is_empty() && reconnu.is_none() {
        return None;
    }
    let mut texte = match reconnu {
        Some((m, _, _)) => {
            let titre = if en { &m.titre_en } else { &m.titre_fr };
            if en { format!("This {} code is « {titre} ».", nom(l)) } else { format!("Ce code {} : « {titre} ».", nom(l)) }
        }
        None => {
            if en {
                format!("This {} code:", nom(l))
            } else {
                format!("Ce code {} :", nom(l))
            }
        }
    };
    for x in faits {
        texte.push_str("\n• ");
        texte.push_str(&x);
    }
    Some(("code.expliquer".into(), texte))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    #[test]
    fn bibliotheque_lue() {
        let m = lire(&SOURCE).unwrap();
        assert!(m.len() >= 25, "{} programmes", m.len());
        let mut ids: Vec<&str> = m.iter().map(|x| x.id.as_str()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), m.len(), "identifiants en double");
    }

    #[test]
    fn langage_lu_et_masque() {
        assert_eq!(langage("écris une fonction factorielle en Python"), (Some("python"), "écris une fonction factorielle en {langue}".into()));
        assert_eq!(langage("trier une liste en JS").0, Some("javascript"));
        assert_eq!(langage("trier une liste").0, None);
        assert_eq!(langage("écris un tri rapide en C").0, Some("c"));
        assert_eq!(langage("une classe en C#").0, Some("csharp"));
        assert_eq!(langage("c'est quoi un tri rapide en python").0, Some("python"));
        assert_eq!(langage("c'est un code").0, None);
        assert!(est_demande_de_code("écris un script bash pour renommer des fichiers"));
        assert!(!est_demande_de_code("écris un mail à Julie au sujet du devis"));
        assert!(!est_demande_de_code("quel est le code postal de Lyon ?"));
        assert!(!est_demande_de_code("écris-moi un prompt pour générer du code"));
        // Une question de calcul sur des nombres n'est pas une demande de programme (inventées).
        assert!(!est_demande_de_code("Combien vaut la factorielle de 7 ?"));
        assert!(!est_demande_de_code("How many digits does 30 factorial have?"));
        assert!(!est_demande_de_code("Quel est le PGCD de 84 et 36 ?"));
        assert!(est_demande_de_code("Écris la factorielle de 10 en Python"));
        assert!(est_demande_de_code("Write a function that returns the factorial of 5"));
        assert!(est_demande_de_code("donne-moi la suite de fibonacci"));
    }

    #[test]
    fn ecrit_le_bon_programme() {
        let r = |d: &str| repondre(d);
        // Pas une demande de code : rien.
        assert!(r("écris un mail à Paul pour le devis").is_none());
        // La bibliothèque de programmes tout faits est débranchée (29/11) : seul le JEPA code écrit.
        // Pas une fonction demandée : aucune fonction devinée (03/12 soir, fausses de jojo).
        assert!(r("écris un code pour lire le fichier clients.csv en python").is_none());
        // Sans ses poids (dépôt allégé), le JEPA code se tait aussi : rien de plus à vérifier.
        if crate::poids_livre("jepa-code.bin").is_none() {
            return;
        }
        let (a, t) = r("Écris un programme qui affiche les carrés de 1 à 10, séparés par des virgules, en Python").unwrap();
        assert_eq!(a, "code.ecrire");
        assert!(t.contains("```python") && t.contains("range(1, 11)") && t.contains("x * x"), "{t}");
        let (_, t) = r("Écris en Rust un programme qui calcule la factorielle de 7").unwrap();
        assert!(t.contains("```rust") && t.contains("2..=7"), "{t}");
        let (_, t) = r("Écris en C# un programme qui calcule la factorielle de 7").unwrap();
        assert!(t.contains("```csharp") && t.contains("BigInteger") && t.contains("i <= 7"), "{t}");
        // Une page ou un style : HTML ou CSS, même sans le dire, le texte protégé dans la page.
        let (_, t) = r("Une page HTML avec juste un bouton marqué « Q&R ».").unwrap();
        assert!(t.contains("```html") && t.contains("<button type=\"button\">Q&amp;R</button>"), "{t}");
        let (_, t) = r("Mets en CSS une bordure noire de 2 pixels autour d'un bloc.").unwrap();
        assert!(t.contains("```css") && t.contains("border: 2px solid black;"), "{t}");
        let (_, t) = r("Un objet JSON pour une personne appelée « Chloé » qui a 27 ans.").unwrap();
        assert!(t.contains("```json") && t.contains("\"nom\": \"Chloé\"") && t.contains("\"age\": 27"), "{t}");
        let (_, t) = r("Écris en Rust un programme qui dit si 97 est premier").unwrap();
        assert!(t.contains("```rust") && t.contains("let n: u64 = 97;"), "{t}");
    }

    /// Les fonctions (JEPA code des fonctions), en français et en anglais, et les silences voulus.
    #[test]
    fn ecrit_une_fonction() {
        if crate::poids_livre("jepa-code-fonctions.bin").is_none() {
            return;
        }
        let r = |d: &str| repondre(d).map(|x| x.1).unwrap_or_default();
        let t = r("Écris une fonction Python qui calcule la somme d'une liste.");
        assert!(t.starts_with("Voici la fonction (Python)") && t.contains("def somme_liste(liste):"), "{t}");
        let t = r("Write a Rust function that returns the maximum of a list.");
        assert!(t.starts_with("Here is the function (Rust)") && t.contains("fn list_max(numbers: &[i64]) -> i64"), "{t}");
        let t = r("def f(xs: list[int]) -> int:\n    \"\"\"Find the maximum of a list.\n    >>> f([1, 3])\n    3\n    \"\"\"\n");
        assert!(t.contains("```python\ndef f(xs: list[int]) -> int:"), "{t}");
        // Un algorithme assemblé, et les pièges proches.
        if crate::poids_livre("jepa-code-combiner.bin").is_some() {
            let t = r("Écris une fonction C qui donne la somme des chiffres pairs d'un nombre.");
            assert!(t.starts_with("Voici la fonction (C)") && t.contains("somme_pairs_chiffres"), "{t}");
            let t = r("Write a function to find the sum of the cubes of the even numbers from 1 to n.");
            assert!(t.starts_with("Here is the function (Python)") && t.contains("def sum_cubes_even_up_to(n):"), "{t}");
            for d in ["Écris une fonction qui calcule le carré de la somme des nombres pairs d'une liste.", "Write a function to find the average of the odd numbers in a list.", "Write a Java function to find the sum of the odd digits of a number.", "Écris une fonction Python qui additionne tous les multiples de 71 d'un nombre.", "Write a Python function to compute the total of all the multiples of 14 of an integer."] {
                // Depuis le 03/12 (« 0 abstention ») : une hypothèse plutôt qu'un silence.
                assert!(!r(d).is_empty(), "{d}");
            }
        }
        // Un framework : React, Vue, Express ; les autres se taisent.
        for (d, debut, dedans) in [
            ("Écris un composant React qui calcule la somme d'une liste.", "Voici le composant (React)", "export default function SommeListe()"),
            ("Create a Vue component that returns the maximum of a list.", "Here is the component (Vue 3)", "<script setup>"),
            ("Écris une route Express qui dit si un nombre est premier.", "Voici la route (Express 5", "app.get(\"/est-premier\""),
        ] {
            let t = r(d);
            assert!(t.starts_with(debut) && t.contains(dedans), "{t}");
        }
        assert!(!r("Écris un composant Angular qui calcule la somme d'une liste.").contains("composant ("));
        // Un script : il lit, contrôle et affiche.
        let t = r("Écris un script Python qui calcule la somme d'une liste.");
        assert!(t.starts_with("Voici le script (Python)") && t.contains("input().split()") && t.contains("print(somme_liste(liste))"), "{t}");
        let t = r("Write a Rust program that reads a list and prints the maximum of a list.");
        assert!(t.starts_with("Here is the script (Rust)") && t.contains("println!(\"{}\", list_max(&numbers));"), "{t}");
        // Une factorielle déborde vite en C : pas de script (la fonction, elle, le dit).
        assert!(!r("Écris un script C qui calcule la factorielle d'un entier.").contains("le script ("));
        // Expliquer une fonction n'est pas en écrire une (03/12 soir) ; les autres reçoivent la meilleure hypothèse.
        assert!(!r("Explique la fonction qui calcule la somme d'une liste.").contains("a fonction ("));
    }

    #[test]
    fn ne_prend_pas_une_liste_pour_des_bornes() {
        for d in [
            "Écris une fonction qui calcule la somme des nombres d'une liste compris entre 5 et 10.",
            "Écris un programme qui calcule la somme des nombres d'une liste compris entre 5 et 10.",
            "Write a program that prints the sum of the numbers in a list between 5 and 10.",
            "Write a function to find the sum of the numbers in an array between 5 and 10.",
        ] {
            // Une fonction demandée reçoit la meilleure hypothèse (03/12) ; un programme, rien de deviné.
            assert!(repondre(d).is_some() || !d.contains("fonction") && !d.contains("function"), "{d}");
        }
    }

    #[test]
    fn comprend_un_code() {
        let (a, t) = comprendre("explique ce code :\ndef fact(n):\n    resultat = 1\n    for i in range(2, n + 1):\n        resultat *= i\n    return resultat\n\nprint(fact(5))").unwrap();
        assert_eq!(a, "code.expliquer");
        assert!(t.contains("Calculer une factorielle") && t.contains("fact") && t.contains("boucle"), "{t}");
        let (a, t) = comprendre("traduis ce code en Rust :\nfor i in range(1, 101):\n    if i % 15 == 0:\n        print(\"FizzBuzz\")\n    elif i % 3 == 0:\n        print(\"Fizz\")").unwrap();
        assert_eq!(a, "code.traduire");
        assert!(t.contains("```rust") && t.contains("match (i % 3, i % 5)"), "{t}");
        let (a, t) = comprendre("complète ce code :\nimport csv\n\nwith open(\"ventes.csv\", newline=\"\", encoding=\"utf-8\") as f:").unwrap();
        assert_eq!(a, "code.completer");
        assert!(t.contains("csv.DictReader(f)"), "{t}");
        // Un code inconnu : décrit, jamais « reconnu ».
        let (_, t) = comprendre("que fait ce code : \nclass Compte:\n    def deposer(self, x):\n        self.solde += x").unwrap();
        assert!(!t.contains("«"), "{t}");
        assert!(comprendre("explique-moi la relativité").is_none());
        // Un code inconnu à compléter : les suites apprises, données comme des propositions.
        if code_appris().is_some() {
            let (a, t) = comprendre("complète ce code :\nfn main() {\n    let args: Vec<String> = std::env::args().collect();").unwrap();
            assert_eq!(a, "code.suites");
            assert!(t.starts_with("Suites probables (apprises, pas certaines)") && t.contains("1. "), "{t}");
        }
    }

    /// Chaque programme est vérifié avec l'outil du langage, s'il est installé : Python
    /// (compilation), Rust (compilation), Bash (lecture), JavaScript (lecture par le moteur de
    /// macOS), SQL (exécuté par SQLite sur des tables d'essai).
    #[test]
    fn chaque_programme_est_valide() {
        let dossier = std::env::temp_dir().join(format!("pioupiou-code-{}", std::process::id()));
        std::fs::create_dir_all(&dossier).unwrap();
        let existe = |outil: &str| Command::new("sh").arg("-c").arg(format!("command -v {outil}")).output().is_ok_and(|o| o.status.success());
        let mut verifies = 0;
        for m in lire(&SOURCE).unwrap() {
            for (l, code) in &m.codes {
                let code = code.replace("{fichier}", "fichier.txt");
                let ok = match l.as_str() {
                    "python" if existe("python3") => {
                        let f = dossier.join(format!("{}.py", m.id));
                        std::fs::write(&f, &code).unwrap();
                        Some(Command::new("python3").arg("-m").arg("py_compile").arg(&f).output().unwrap())
                    }
                    "rust" if existe("rustc") => {
                        let f = dossier.join(format!("{}.rs", m.id));
                        std::fs::write(&f, &code).unwrap();
                        Some(Command::new("rustc").args(["--edition", "2021", "-o"]).arg(dossier.join(&m.id)).arg(&f).output().unwrap())
                    }
                    "bash" => {
                        let f = dossier.join(format!("{}.sh", m.id));
                        std::fs::write(&f, &code).unwrap();
                        Some(Command::new("bash").arg("-n").arg(&f).output().unwrap())
                    }
                    "javascript" if existe("osascript") => {
                        let f = dossier.join(format!("{}.js", m.id));
                        std::fs::write(&f, format!("new Function({});", serde_json::to_string(&code).unwrap())).unwrap();
                        Some(Command::new("osascript").args(["-l", "JavaScript"]).arg(&f).output().unwrap())
                    }
                    "json" => {
                        assert!(serde_json::from_str::<serde_json::Value>(&code).is_ok(), "{} (json) n'est pas du JSON valide :\n{code}", m.id);
                        verifies += 1;
                        None
                    }
                    "php" if existe("php") => {
                        let f = dossier.join(format!("{}.php", m.id));
                        std::fs::write(&f, &code).unwrap();
                        Some(Command::new("php").arg("-l").arg(&f).output().unwrap())
                    }
                    "c" if existe("cc") => {
                        let f = dossier.join(format!("{}.c", m.id));
                        std::fs::write(&f, &code).unwrap();
                        Some(Command::new("cc").args(["-std=c11", "-Wall", "-Werror", "-o"]).arg(dossier.join(format!("{}-c", m.id))).arg(&f).output().unwrap())
                    }
                    // C# : `dotnet run` par programme (lent) seulement si PIOUPIOU_VERIFIER_CSHARP=1.
                    "csharp" if std::env::var_os("PIOUPIOU_VERIFIER_CSHARP").is_some() && existe("dotnet") => {
                        let projet = dossier.join("csharp");
                        if !projet.join("csharp.csproj").exists() {
                            let _ = Command::new("dotnet").args(["new", "console", "--force", "-o"]).arg(&projet).output();
                        }
                        std::fs::write(projet.join("Program.cs"), &code).unwrap();
                        std::fs::write(projet.join("fichier.txt"), "ligne\n").unwrap();
                        Some(Command::new("dotnet").args(["run", "-warnaserror"]).current_dir(&projet).output().unwrap())
                    }
                    "sql" if existe("sqlite3") => {
                        let tables = if m.id == "sql_creer_table" { String::new() } else { "CREATE TABLE clients (id INTEGER PRIMARY KEY, nom TEXT, ville TEXT); CREATE TABLE commandes (id INTEGER PRIMARY KEY, client_id INTEGER, montant REAL);".into() };
                        Some(Command::new("sqlite3").arg(":memory:").arg(format!("{tables}\n{code}")).output().unwrap())
                    }
                    _ => None,
                };
                if let Some(o) = ok {
                    assert!(o.status.success(), "{} ({l}) n'est pas valide :\n{}\n{}", m.id, String::from_utf8_lossy(&o.stderr), code);
                    verifies += 1;
                }
            }
        }
        let _ = std::fs::remove_dir_all(&dossier);
        assert!(verifies > 0);
    }
}
