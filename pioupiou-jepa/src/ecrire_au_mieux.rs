// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Écrire au mieux (03/12, Tony : « 0 silence, toujours la meilleure réponse ») : un courriel, un message, une
//! annonce, une invitation, une liste, une description ou quelques phrases, écrits **toujours**, en français et en
//! anglais, à partir des mots de la demande.
//!
//! 1. Les consignes de forme sont lues à part : nombre de phrases, de puces ou d'étapes, longueur en mots, mots
//!    interdits ou imposés, salutation et formule (`lire_consignes`), puis retirées de la demande (`nettoyer`).
//! 2. La tête de la demande dit la sorte de texte (`Sorte`) ; le reste donne le destinataire, le but et les détails.
//! 3. Le texte est écrit à la première personne (« Je vous écris pour vous signaler… »), les pronoms tournés vers le
//!    destinataire (« lui » → « vous », « him » → « you »), les détails repris tels quels : noms, dates, nombres.
//! 4. Puis il est ajusté aux consignes : phrases fusionnées ou ajoutées, puces au bon nombre, mots interdits ôtés,
//!    longueur respectée. Il ne recopie jamais la demande telle quelle.
//!
//! Rien n'est inventé sur la personne (pas de signature, pas de faux nom) ; une liste dont la demande ne donne pas
//! les éléments reçoit des conseils ou des étapes générales sur le sujet demandé.

use std::collections::HashMap;

/// 08/12 : l'écrivain de scène (fictions courtes, récits et dialogues).
pub mod scene;

// ------------------------------------------------------------------------------------------------ outils de mots

/// Minuscules, sans accents, apostrophes droites.
fn nu(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars().flat_map(char::to_lowercase) {
        let r = match c {
            'à' | 'â' | 'ä' | 'á' => 'a',
            'ç' => 'c',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' | 'í' => 'i',
            'ô' | 'ö' | 'ó' => 'o',
            'ù' | 'û' | 'ü' | 'ú' => 'u',
            'ÿ' => 'y',
            '’' | '‘' => '\'',
            x => x,
        };
        o.push(r);
    }
    o.replace('œ', "oe").replace('æ', "ae")
}

/// Les mots nus (lettres, chiffres, tirets), sans ponctuation.
fn jetons(s: &str) -> Vec<String> {
    nu(s).split(|c: char| !(c.is_alphanumeric() || c == '-')).filter(|m| !m.is_empty()).map(String::from).collect()
}

/// Un mot sans ponctuation autour, nu, sans « l' » ni « d' » devant.
fn mot_nu(m: &str) -> String {
    let x = nu(m);
    let x = x.trim_matches(|c: char| !c.is_alphanumeric() && c != '\'' && c != '-').to_string();
    for p in ["l'", "d'", "qu'", "n'", "j'", "m'", "s'", "c'", "t'"] {
        if let Some(r) = x.strip_prefix(p) {
            return r.to_string();
        }
    }
    x
}

fn nombre(m: &str) -> Option<usize> {
    if !m.is_empty() && m.chars().all(|c| c.is_ascii_digit()) {
        return m.parse().ok().filter(|&n| n > 0 && n < 1000);
    }
    let fr = ["zero", "un", "deux", "trois", "quatre", "cinq", "six", "sept", "huit", "neuf", "dix", "onze", "douze"];
    let en = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve"];
    fr.iter().position(|x| *x == m).or_else(|| en.iter().position(|x| *x == m)).or_else(|| matches!(m, "une" | "single" | "seule").then_some(1)).filter(|&n| n > 0)
}

fn majuscule(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|x| x.to_uppercase().chain(c).collect()).unwrap_or_default()
}

fn minuscule_initiale(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        // « M. », « Mme », un nom propre : gardés.
        Some(x) if x.is_uppercase() && c.clone().next().is_some_and(|y| y.is_lowercase()) && !est_nom_propre(s) => x.to_lowercase().chain(c).collect(),
        Some(x) => std::iter::once(x).chain(c).collect(),
        None => String::new(),
    }
}

fn est_nom_propre(s: &str) -> bool {
    let premier = s.split_whitespace().next().unwrap_or("");
    let n = mot_nu(premier);
    !matches!(
        n.as_str(),
        "je" | "j'" | "il" | "elle" | "nous" | "vous" | "on" | "le" | "la" | "les" | "l'" | "un" | "une" | "des" | "mon" | "ma" | "mes" | "notre" | "nos" | "votre" | "ce" | "cette" | "i" | "we" | "the" | "a" | "an" | "my" | "our" | "your" | "it" | "this" | "that" | "there" | "he" | "she" | "they" | "merci" | "please" | "pour" | "for" | "si" | "if" | "en" | "in" | "a" | "au" | "aux" | "de" | "du" | "avec" | "with" | "sans" | "without" | "tous" | "toutes" | "chaque" | "every" | "each" | "voici" | "here" | "plus" | "more"
    ) && premier.chars().next().is_some_and(char::is_uppercase)
        && premier.len() > 1
}

fn compter_mots(t: &str) -> usize {
    // Comme le banc et la plupart des compteurs : les suites de lettres ou de chiffres.
    nu(t).split(|c: char| !c.is_alphanumeric()).filter(|m| !m.is_empty()).count()
}

/// Les phrases d'un texte, comptées comme un lecteur : une suite de mots finie par . ! ? ou …, et la fin du texte.
fn compter_phrases(t: &str) -> usize {
    let (mut n, mut cours) = (0, false);
    for c in t.chars() {
        if c.is_alphanumeric() {
            cours = true;
        } else if matches!(c, '.' | '!' | '?' | '…') && cours {
            n += 1;
            cours = false;
        }
    }
    n + usize::from(cours)
}

/// chrF (n-grammes de caractères 1 à 6, β = 2) : un texte trop proche de la demande la recopie.
fn proximite(hyp: &str, refe: &str) -> f64 {
    let h: Vec<char> = hyp.chars().filter(|c| !c.is_whitespace()).collect();
    let r: Vec<char> = refe.chars().filter(|c| !c.is_whitespace()).collect();
    let (mut sp, mut sr, mut k) = (0.0, 0.0, 0.0);
    for n in 1..=6 {
        if h.len() < n || r.len() < n {
            continue;
        }
        let compter = |v: &[char]| {
            let mut m: HashMap<Vec<char>, usize> = HashMap::new();
            for w in v.windows(n) {
                *m.entry(w.to_vec()).or_default() += 1;
            }
            m
        };
        let (mh, mr) = (compter(&h), compter(&r));
        let communs: usize = mh.iter().map(|(x, c)| (*c).min(*mr.get(x).unwrap_or(&0))).sum();
        sp += communs as f64 / (h.len() - n + 1) as f64;
        sr += communs as f64 / (r.len() - n + 1) as f64;
        k += 1.0;
    }
    if k == 0.0 {
        return 0.0;
    }
    let (p, r) = (sp / k, sr / k);
    if p + r == 0.0 { 0.0 } else { 5.0 * p * r / (4.0 * p + r) }
}

// ------------------------------------------------------------------------------------------------ consignes

#[derive(Clone, Debug, Default)]
pub struct Consignes {
    pub phrases: Option<usize>,
    pub items: Option<usize>,
    /// Le nom des éléments (« conseils », « steps », « puces »…).
    pub nom_items: String,
    pub numerote: bool,
    pub liste: bool,
    pub min: Option<usize>,
    pub max: Option<usize>,
    pub interdits: Vec<String>,
    pub imposes: Vec<String>,
    pub sans_politesse: bool,
    pub salutation: bool,
    pub formule: bool,
    pub introduction: bool,
    /// « puis une seule phrase qui donne le salaire » : une phrase après la liste.
    pub phrase_finale: bool,
    /// « chacun de moins de 8 mots » : la longueur d'un élément.
    pub max_par_item: Option<usize>,
}

const UNITES_MOTS: &[&str] = &["mot", "mots", "word", "words"];
const UNITES_PHRASES: &[&str] = &["phrase", "phrases", "sentence", "sentences"];
const UNITES_ITEMS: &[&str] = &[
    "puce", "puces", "bullet", "bullets", "point", "points", "etape", "etapes", "step", "steps", "item", "items", "conseil", "conseils", "tip", "tips", "idee", "idees", "idea", "ideas", "chose",
    "choses", "thing", "things", "question", "questions", "raison", "raisons", "reason", "reasons", "vers", "ligne", "lignes", "line", "lines", "slogan", "slogans", "tagline", "taglines", "titre",
    "titres", "headline", "headlines", "mission", "missions", "duty", "duties", "regle", "regles", "rule", "rules", "astuce", "astuces", "exemple", "exemples", "example", "examples", "cadeau",
    "cadeaux", "gift", "gifts", "objet", "objets", "chiffre",
];
const SAUTES_AVANT_UNITE: &[&str] = &["courtes", "courts", "short", "petites", "petits", "bullet", "numerotes", "numerotees", "numbered", "separate", "simples", "simple", "grandes", "main", "key", "principales", "principaux", "bonnes", "good"];

fn suite(t: &[String], i: usize, s: &[&str]) -> bool {
    s.iter().enumerate().all(|(k, x)| t.get(i + k).is_some_and(|y| y == x))
}

fn avant(t: &[String], i: usize, n: usize, s: &[&str]) -> bool {
    let d = i.saturating_sub(n);
    (d..i).any(|k| suite(t, k, s))
}

/// Les citations « … », “…” ou "…" de la demande, avec leur position.
fn citations(d: &str) -> Vec<(usize, usize, String)> {
    let mut r = vec![];
    for (o, f) in [('«', '»'), ('“', '”'), ('"', '"')] {
        let mut deb = 0;
        while let Some(i) = d[deb..].find(o).map(|x| x + deb) {
            let ouvre = i + o.len_utf8();
            let Some(j) = d[ouvre..].find(f).map(|x| x + ouvre) else { break };
            r.push((i, j + f.len_utf8(), d[ouvre..j].trim().to_string()));
            deb = j + f.len_utf8();
        }
    }
    r.sort_by_key(|x| x.0);
    r
}

const NEGATIONS: &[&str] = &["sans", "ni", "pas", "jamais", "without", "not", "never", "avoid", "evite", "evitez", "don't", "dont", "no", "nor", "n'utilise", "n'emploie", "n'employez", "n'utilisez", "aucun"];
const IMPOSE: &[&str] = &["contenir", "contient", "contenant", "include", "includes", "including", "contain", "contains", "containing", "comporter", "comportant", "avec le mot", "with the word"];

pub fn lire_consignes(demande: &str) -> Consignes {
    let mut c = Consignes::default();
    let t = jetons(demande);
    let bas = nu(demande);
    for i in 0..t.len() {
        let Some(n) = nombre(&t[i]) else { continue };
        // « 1 250 € », « 98 000 km » : un grand nombre, pas une quantité.
        if t.get(i + 1).is_some_and(|x| x.len() == 3 && x.chars().all(|c| c.is_ascii_digit())) {
            continue;
        }
        let mut j = i + 1;
        while t.get(j).is_some_and(|x| SAUTES_AVANT_UNITE.contains(&x.as_str()) || nombre(x).is_some() && j == i + 2) && j < i + 3 {
            j += 1;
        }
        // « entre 40 et 60 mots », « 50 to 100 words », « de 60 à 120 mots » : le second nombre porte l'unité.
        let Some(u) = t.get(j).map(String::as_str) else { continue };
        // « un mot pour… », « a word of thanks » : la sorte de texte, pas une longueur.
        if UNITES_MOTS.contains(&u) && n == 1 && !t[i].chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        if UNITES_MOTS.contains(&u) {
            let qualif_apres = |s: &[&str]| (j + 1..(j + 4).min(t.len())).any(|k| suite(&t, k, s));
            let deux = i >= 2 && matches!(t[i - 1].as_str(), "a" | "to" | "et" | "and") && nombre(&t[i - 2]).is_some();
            // « chacun de moins de 8 mots », « each under 10 words » : pour chaque élément.
            let chacun = avant(&t, i, 5, &["chacun"]) || avant(&t, i, 5, &["chacune"]) || avant(&t, i, 5, &["each"]) || avant(&t, i, 5, &["every"]);
            let (mut mi, mut ma) = (None, None);
            if deux {
                let m = nombre(&t[i - 2]).unwrap();
                mi = Some(m.min(n));
                ma = Some(m.max(n));
            } else if avant(&t, i, 3, &["moins", "de"]) || avant(&t, i, 2, &["under"]) || avant(&t, i, 3, &["fewer", "than"]) || avant(&t, i, 3, &["less", "than"]) {
                ma = Some(n.saturating_sub(1));
            } else if avant(&t, i, 3, &["au", "moins"]) || avant(&t, i, 3, &["at", "least"]) || avant(&t, i, 2, &["minimum"]) || qualif_apres(&["minimum"]) || qualif_apres(&["or", "more"]) || qualif_apres(&["ou", "plus"]) {
                mi = Some(n);
            } else if (avant(&t, i, 3, &["de"]) || avant(&t, i, 3, &["of"]) || avant(&t, i, 3, &["in"]) || avant(&t, i, 3, &["en"])) && !avant(&t, i, 3, &["au", "plus"]) && !avant(&t, i, 3, &["at", "most"]) && !avant(&t, i, 3, &["no", "more"]) && !avant(&t, i, 3, &["pas", "plus"]) && !qualif_apres(&["maximum"]) && !qualif_apres(&["max"]) && !qualif_apres(&["or", "fewer"]) && !qualif_apres(&["or", "less"]) && !qualif_apres(&["au", "maximum"]) && !qualif_apres(&["au", "plus"]) && !avant(&t, i, 2, &["maximum"]) && !avant(&t, i, 2, &["max"]) {
                // « un texte de 50 mots » : à peu près ce nombre.
                mi = Some(n * 4 / 5);
                ma = Some(n);
            } else {
                ma = Some(n);
            }
            if chacun {
                c.max_par_item = ma;
            } else {
                c.min = mi.or(c.min);
                c.max = ma.or(c.max);
            }
        } else if UNITES_PHRASES.contains(&u) {
            let intro = t.get(j + 1).is_some_and(|x| x.starts_with("introduct")) || avant(&t, j + 1, 2, &["d'introduction"]) || t.get(j + 1).is_some_and(|x| x == "d") && t.get(j + 2).is_some_and(|x| x.starts_with("introduct"));
            let finale = avant(&t, i, 4, &["puis"]) || avant(&t, i, 4, &["then"]) || avant(&t, i, 4, &["followed", "by"]) || avant(&t, i, 4, &["suivie", "de"]);
            let par_item = t.get(j + 1).is_some_and(|x| matches!(x.as_str(), "par" | "per" | "each" | "chacun" | "chacune"));
            if par_item {
                continue;
            }
            if intro {
                c.introduction = true;
            } else if finale && n == 1 {
                c.phrase_finale = true;
            } else if t.get(i.wrapping_sub(1)).is_some_and(|x| x == "ou" || x == "or") {
                // « deux ou trois lignes » : le premier nombre.
            } else {
                c.phrases = Some(n);
            }
        } else if UNITES_ITEMS.contains(&u) {
            // « une puce par conseil », « one bullet each » : pas un nombre.
            if n == 1 && t.get(j + 1).is_some_and(|x| matches!(x.as_str(), "par" | "per" | "each" | "chacun")) {
                c.liste = true;
                continue;
            }
            if c.items.is_none() {
                c.items = Some(n);
                c.nom_items = u.to_string();
                c.liste = !matches!(u, "vers" | "ligne" | "lignes" | "line" | "lines");
            }
            if matches!(u, "etape" | "etapes" | "step" | "steps" | "point" | "points") {
                c.numerote = true;
            }
        }
    }
    if bas.contains("numerot") || bas.contains("numbered") {
        c.numerote = true;
        c.liste = true;
    }
    if ["liste a puces", "bullet list", "bullet points", "bulleted", "une puce par", "one bullet", "sous forme de liste", "as a list", "in a list", "en liste", "liste de", "list of"].iter().any(|x| bas.contains(x)) {
        c.liste = true;
    }
    if ["sans salutation", "no greeting", "without greeting", "without a greeting", "sans formule", "no signature", "without signature", "sans signature", "le corps d'un", "the body of", "sans en-tete"].iter().any(|x| bas.contains(x)) {
        c.sans_politesse = true;
    }
    if !c.sans_politesse && ["salutation", "greeting"].iter().any(|x| bas.contains(x)) {
        c.salutation = true;
    }
    if !c.sans_politesse && ["formule de politesse", "formule de fin", "closing", "sign-off", "sign off"].iter().any(|x| bas.contains(x)) {
        c.formule = true;
    }
    if bas.contains("introduct") && !["sans phrase d'introduction", "sans introduction", "no introduction", "without an introduction", "without introduction", "no intro"].iter().any(|x| bas.contains(x)) {
        c.introduction = true;
    }
    // Les mots interdits ou imposés, cités entre guillemets.
    let cites = citations(demande);
    let mut dernier_interdit: Option<usize> = None;
    for (k, (deb, fin, mot)) in cites.iter().enumerate() {
        let debut_zone = demande[..*deb].rfind(['.', ':', ';', '!', '?']).map(|x| x + 1).unwrap_or(0);
        let zone = nu(&demande[debut_zone..*deb]);
        let zone_mots: Vec<&str> = zone.split(|c: char| !c.is_alphanumeric() && c != '\'').filter(|m| !m.is_empty()).collect();
        let entre = if k > 0 { nu(&demande[cites[k - 1].1..*deb]) } else { String::new() };
        let enchaine = k > 0 && dernier_interdit == Some(k - 1) && {
            let e = entre.trim().trim_matches(',').trim();
            e.is_empty() || matches!(e, "ni" | "ou" | "or" | "and" | "et" | "nor") || e.split_whitespace().all(|x| matches!(x.trim_matches(','), "ni" | "ou" | "or" | "and" | "et" | "nor" | ""))
        };
        let negation = zone_mots.iter().any(|m| NEGATIONS.contains(m) || m.starts_with("n'"));
        let impose = IMPOSE.iter().any(|x| zone.contains(x)) && !negation;
        let parle_de_mot = zone_mots.iter().any(|m| matches!(*m, "mot" | "mots" | "word" | "words" | "terme" | "termes" | "terms" | "employer" | "utiliser" | "use" | "using" | "emploie" | "utilise" | "ecrire")) || zone.trim_end().ends_with("sans") || zone.trim_end().ends_with("without") || zone.trim_end().ends_with("ni");
        let _ = fin;
        if enchaine || negation && parle_de_mot {
            c.interdits.push(mot.to_lowercase());
            dernier_interdit = Some(k);
        } else if impose {
            c.imposes.push(mot.clone());
        }
    }
    // « sans le mot soleil », « without the word books » (sans guillemets).
    for (k, w) in t.iter().enumerate() {
        if matches!(w.as_str(), "mot" | "word") && k + 1 < t.len() && (avant(&t, k, 4, &["sans"]) || avant(&t, k, 4, &["without"]) || avant(&t, k, 5, &["pas"]) || avant(&t, k, 5, &["not"])) {
            let x = &t[k + 1];
            if !cites.iter().any(|(_, _, m)| nu(m) == *x) && x.len() > 1 && !c.interdits.contains(x) {
                c.interdits.push(x.clone());
            }
        }
        // « chacun contenant le nom Covoisin », « containing the brand name Voltrider ».
        if matches!(w.as_str(), "nom" | "name") && (avant(&t, k, 4, &["contenant"]) || avant(&t, k, 4, &["containing"]) || avant(&t, k, 4, &["contenir"]) || avant(&t, k, 4, &["include"]) || avant(&t, k, 4, &["including"])) {
            let mots_orig: Vec<&str> = demande.split_whitespace().collect();
            if let Some(p) = mots_orig.iter().position(|m| matches!(mot_nu(m).as_str(), "nom" | "name") && mots_orig.iter().position(|x| x == m).is_some()) {
                if let Some(n) = mots_orig.get(p + 1) {
                    let n = n.trim_matches(|c: char| !c.is_alphanumeric());
                    if n.chars().next().is_some_and(char::is_uppercase) {
                        c.imposes.push(n.to_string());
                    }
                }
            }
        }
    }
    c
}

// ------------------------------------------------------------------------------------------------ nettoyage

/// Coupe en phrases (pas après « M. », « Mr. », « Dr. », « n° »…).
fn phrases_demande(d: &str) -> Vec<String> {
    let c: Vec<char> = d.chars().collect();
    let (mut r, mut cours) = (vec![], String::new());
    let mut guillemets = 0i32;
    for (i, &x) in c.iter().enumerate() {
        match x {
            '«' | '“' => guillemets += 1,
            '»' | '”' => guillemets -= 1,
            _ => {}
        }
        cours.push(x);
        if guillemets <= 0 && matches!(x, '.' | '!' | '?') && c.get(i + 1).is_none_or(|y| y.is_whitespace()) {
            let dernier = cours[..cours.len() - 1].split_whitespace().last().unwrap_or("").to_string();
            let abrege = matches!(dernier.as_str(), "M" | "Mr" | "Mrs" | "Ms" | "Dr" | "St" | "Mme" | "Mlle" | "Pr" | "Prof" | "No" | "n°" | "Me" | "Jr" | "Sr") || dernier.chars().count() == 1 && dernier.chars().all(char::is_uppercase);
            let suivant_maj = c[i + 1..].iter().find(|y| !y.is_whitespace()).is_none_or(|y| y.is_uppercase() || !y.is_alphabetic());
            if !abrege && suivant_maj {
                r.push(std::mem::take(&mut cours).trim().to_string());
            }
        }
    }
    if !cours.trim().is_empty() {
        r.push(cours.trim().to_string());
    }
    r
}

/// Les morceaux d'une phrase, coupés aux virgules, points-virgules et deux-points (jamais entre guillemets ou
/// parenthèses, ni dans « 3,5 ») : (morceau, signe qui le suit).
fn morceaux(p: &str) -> Vec<(String, char)> {
    let c: Vec<char> = p.chars().collect();
    let (mut r, mut cours) = (vec![], String::new());
    let mut prof = 0i32;
    for (i, &x) in c.iter().enumerate() {
        match x {
            '«' | '“' | '(' => prof += 1,
            '»' | '”' | ')' => prof -= 1,
            _ => {}
        }
        let suivant = c.get(i + 1).copied().unwrap_or(' ');
        if prof <= 0 && matches!(x, ',' | ';' | ':') && suivant.is_whitespace() {
            r.push((std::mem::take(&mut cours).trim().to_string(), x));
            continue;
        }
        cours.push(x);
    }
    let fin = cours.trim().trim_end_matches(['.', '!']).trim().to_string();
    r.push((fin, '.'));
    r.retain(|(m, _)| !m.is_empty());
    r
}

const TON: &[&str] = &[
    "ferme", "courtois", "courtoise", "poli", "polie", "polis", "mais", "et", "bref", "breve", "court", "courte", "formel", "formelle", "chaleureux", "chaleureuse", "sympathique", "simple", "clair",
    "claire", "polite", "friendly", "firm", "but", "and", "short", "formal", "warm", "brief", "concise", "professional", "professionnel", "professionnelle", "positif", "positive", "cheerful", "joyeux",
    "tres", "very", "respectueux", "respectueuse", "aimable", "gentil", "gentille", "dynamique", "enthousiaste", "drole", "funny", "humble", "sobre", "concis", "concise",
];

/// Le morceau n'est-il qu'une consigne de forme (« sans le mot X », « en moins de 60 mots », « une puce par conseil ») ?
fn est_consigne(m: &str, c: &Consignes) -> bool {
    let t = jetons(m);
    let b = nu(m);
    if t.is_empty() {
        return true;
    }
    let cite_interdit = citations(m).iter().any(|(_, _, x)| c.interdits.contains(&x.to_lowercase()) || c.imposes.contains(x));
    if cite_interdit && t.len() <= 16 {
        return true;
    }
    let d = t[0].as_str();
    let neg_debut = matches!(d, "sans" | "without" | "ni" | "ne" | "avoid" | "evite" | "evitez" | "never" | "jamais") || b.starts_with("n'") || b.starts_with("do not") || b.starts_with("don't") || b.starts_with("and do not") || b.starts_with("and don't") || b.starts_with("et sans") || b.starts_with("et n'") || b.starts_with("mais n'") || b.starts_with("but do not") || b.starts_with("but don't") || b.starts_with("et ne ") || b.starts_with("no ");
    if neg_debut && (t.iter().any(|x| matches!(x.as_str(), "mot" | "mots" | "word" | "words" | "phrase" | "ligne" | "text" | "texte" | "salutation" | "signature" | "greeting" | "introduction" | "intro" | "autre" | "other" | "emoji" | "emojis")) || cite_interdit || t.len() <= 4) {
        return true;
    }
    if ["une puce par", "un tiret par", "one bullet", "une ligne par", "une phrase par", "sous forme de", "as a numbered", "as a bullet", "as a list", "in a numbered", "in a list", "as bullet", "in bullet", "en liste", "en puces", "chacun de", "chacune de", "each under", "each with", "each one", "with no other", "and no other", "sans aucune", "il doit contenir", "it must include", "it must contain", "elle doit contenir", "must include the word", "must contain the word", "doit contenir le mot", "en tout", "in total", "au total", "salutation", "formule de politesse", "with a greeting", "a greeting and", "greeting and a closing", "and a closing", "avec salutation"].iter().any(|x| b.starts_with(x) || b.contains(x) && t.len() <= 8) {
        return true;
    }
    if matches!(d, "sois" | "soyez" | "reste" | "restez" | "be" | "keep" | "stay" | "garde" | "use" | "utilise" | "emploie" | "write" | "ecris" | "redige") && t.len() <= 6 && !t.iter().any(|x| nombre(x).is_some() && !UNITES_MOTS.iter().chain(UNITES_PHRASES).chain(UNITES_ITEMS).any(|u| t.contains(&u.to_string()))) {
        return true;
    }
    if t.iter().all(|x| TON.contains(&x.as_str())) {
        return true;
    }
    // Une quantité seule : « en exactement 4 phrases », « moins de 90 mots », « 3 puces exactement ».
    let unite = t.iter().any(|x| UNITES_MOTS.contains(&x.as_str()) || UNITES_PHRASES.contains(&x.as_str()) || matches!(x.as_str(), "puce" | "puces" | "bullet" | "bullets"));
    if unite && t.iter().any(|x| nombre(x).is_some()) && t.len() <= 9 {
        return true;
    }
    false
}

const AVANT_QTE: &[&str] = &["de", "d", "en", "of", "in", "exactement", "exactly", "au", "plus", "moins", "than", "fewer", "under", "less", "at", "most", "least", "no", "more", "entre", "between", "et", "and", "a", "to", "maximum", "max", "minimum", "precisement", "pas", "with", "avec", "as", "ou", "or"];
const APRES_QTE: &[&str] = &["au", "maximum", "max", "minimum", "total", "exactement", "exactly", "numerotes", "numerotees", "numbered", "or", "fewer", "less", "en", "tout", "in", "all", "a", "puces", "ou", "plus", "long", "long,", "maximum,"];

/// Retire d'un morceau les quantités de forme (« de moins de 60 mots », « en exactement 4 phrases »).
fn sans_quantites(m: &str) -> String {
    let w: Vec<&str> = m.split_whitespace().collect();
    let n: Vec<String> = w.iter().map(|x| mot_nu(x)).collect();
    let mut garde = vec![true; w.len()];
    for i in 0..w.len() {
        if nombre(&n[i]).is_none() {
            continue;
        }
        let mut j = i + 1;
        while n.get(j).is_some_and(|x| SAUTES_AVANT_UNITE.contains(&x.as_str()) || nombre(x).is_some() || matches!(x.as_str(), "a" | "et" | "to" | "and" | "ou" | "or")) && j < i + 4 {
            j += 1;
        }
        let Some(u) = n.get(j) else { continue };
        let un_mot = UNITES_MOTS.contains(&u.as_str()) && nombre(&n[i]) == Some(1) && !n[i].chars().all(|c| c.is_ascii_digit());
        let qte = !un_mot && UNITES_MOTS.contains(&u.as_str()) || UNITES_PHRASES.contains(&u.as_str()) || matches!(u.as_str(), "puce" | "puces" | "bullet" | "bullets" | "lignes" | "lines") || matches!(u.as_str(), "points" | "point") && n.get(j + 1).is_some_and(|x| x.starts_with("numerot"));
        if !qte {
            continue;
        }
        let mut d = i;
        while d > 0 && AVANT_QTE.contains(&n[d - 1].as_str()) && !(n[d - 1] == "a" && d >= 2 && !matches!(n[d - 2].as_str(), "de" | "entre")) {
            d -= 1;
        }
        // « Écris un message de 3 phrases » : « de » part avec la quantité, pas le mot d'avant.
        let mut f = j + 1;
        while f < w.len() && APRES_QTE.contains(&n[f].as_str()) && !(n[f] == "a" && n.get(f + 1).is_none_or(|x| x != "puces")) && !(n[f] == "en" && n.get(f + 1).is_none_or(|x| x != "tout")) && !(n[f] == "in" && n.get(f + 1).is_none_or(|x| x != "all" && x != "total")) {
            f += 1;
        }
        for g in garde.iter_mut().take(f).skip(d) {
            *g = false;
        }
    }
    let mut r: Vec<&str> = w.iter().zip(&garde).filter(|(_, g)| **g).map(|(x, _)| *x).collect();
    // Les formes « sous forme de liste à puces », « as a numbered list ».
    let s = r.join(" ");
    let mut s2 = s.clone();
    for p in [
        "sous forme de liste à puces", "sous forme de liste numérotée", "sous forme de liste", "sous forme de", "en liste à puces", "en liste numérotée", "as a numbered list", "as a bullet list", "as a bulleted list", "in a numbered list", "in a bullet list", "as a list", "as bullet points", "in bullet points", "à puces", "numérotés", "numérotées", "numbered",
    ] {
        if let Some(i) = s2.to_lowercase().find(p) {
            s2 = format!("{}{}", &s2[..i], &s2[i + p.len()..]);
        }
    }
    r = s2.split_whitespace().collect();
    r.join(" ").trim_matches(|c: char| c == ',' || c.is_whitespace()).to_string()
}

/// « en mentionnant X » → « Je tiens à mentionner X. », « offering free rebooking » → « We would like to offer free
/// rebooking. » ; `None` si le morceau n'est pas un gérondif de contenu.
fn gerondif(m: &str) -> Option<String> {
    let w: Vec<&str> = m.split_whitespace().collect();
    let n: Vec<String> = w.iter().map(|x| mot_nu(x)).collect();
    let (debut, reste) = if n.first().is_some_and(|x| x == "en") {
        let k = if matches!(n.get(1).map(String::as_str), Some("lui" | "leur" | "me" | "vous" | "y")) { 2 } else { 1 };
        (n.get(k)?.clone(), w.get(k + 1..)?.join(" "))
    } else {
        (n.first()?.clone(), w.get(1..)?.join(" "))
    };
    if reste.split_whitespace().count() < 1 {
        return None;
    }
    let reste_sans_que = reste.trim_start_matches("que ").trim_start_matches("qu'").trim_start_matches("that ").to_string();
    let s = match debut.as_str() {
        "mentionnant" | "citant" | "soulignant" => format!("Je tiens à mentionner {reste}"),
        "indiquant" | "precisant" => format!("À noter : {reste}"),
        "disant" | "expliquant" => reste_sans_que,
        "demandant" => format!("Je me permets de demander {reste}"),
        "proposant" => format!("Je propose {reste}"),
        "offrant" => format!("Je vous offre {reste}"),
        "annoncant" => format!("Nous annonçons {reste}"),
        "rappelant" => format!("Je rappelle {reste}"),
        "mentioning" | "highlighting" | "citing" => format!("I would also like to mention {reste}"),
        "offering" => format!("We would like to offer {reste}"),
        "suggesting" | "proposing" => format!("I would like to suggest {reste}"),
        "saying" | "explaining" | "stating" => reste_sans_que,
        "asking" if n.get(1).is_some_and(|x| x == "for") => format!("I would like to ask {reste}"),
        "including" => format!("It includes {reste}"),
        "announcing" => format!("We are happy to announce {reste}"),
        _ => return None,
    };
    // « en mentionnant » n'est un gérondif qu'en tête de morceau ; « mentioning » aussi.
    (n.first().is_some_and(|x| x == "en") || debut.ends_with("ing")).then(|| finir(&s))
}

/// La demande sans ses consignes de forme : la phrase principale, et les autres phrases de contenu.
fn nettoyer(demande: &str, c: &Consignes) -> (String, Vec<String>) {
    let mut autres = vec![];
    let mut principale = String::new();
    for (k, p) in phrases_demande(demande).iter().enumerate() {
        let mut garde = String::new();
        for (i, (m, s)) in morceaux(p).into_iter().enumerate() {
            // « …, en mentionnant mon BAFA », « …, mentioning my portfolio » : une phrase de contenu à part.
            if i > 0 && let Some(g) = gerondif(&m) {
                autres.push(g);
                continue;
            }
            // Le premier morceau porte le verbe : on n'en retire que les quantités.
            if !(k == 0 && i == 0) && est_consigne(&m, c) {
                // Le deux-points d'une consigne retirée garde son rôle (« … 3 puces : a, b, c »).
                if s == ':' && !garde.is_empty() {
                    garde = garde.trim_end_matches([',', ';']).to_string();
                    garde.push_str(" :");
                }
                continue;
            }
            let m = sans_quantites(&m);
            if m.is_empty() {
                continue;
            }
            if !garde.is_empty() && !garde.ends_with(':') {
                garde.push(if s == ':' && false { ':' } else { ',' });
            }
            if !garde.is_empty() {
                garde.push(' ');
            }
            garde.push_str(&m);
            if s == ':' {
                garde.push_str(" :");
            } else if s == ';' {
                garde.push(',');
            }
        }
        let garde = garde.trim().trim_end_matches([',', ':']).trim().to_string();
        if garde.is_empty() {
            continue;
        }
        if k == 0 || principale.is_empty() {
            principale = garde;
        } else {
            autres.push(garde);
        }
    }
    (principale.replace(" ,", ","), autres)
}

// ------------------------------------------------------------------------------------------------ la tête

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sorte {
    /// Courriel, lettre, message, mot, SMS : salutation et formule.
    Message,
    Invitation,
    Annonce,
    Publication,
    Liste,
    /// Description, présentation, biographie, texte, phrases.
    Texte,
    Poeme,
    Histoire,
    Slogan,
    CompteRendu,
}

const VERBES: &[&str] = &[
    "ecris", "ecrire", "ecris-moi", "ecrivez", "redige", "rediger", "redigez", "redige-moi", "fais", "fais-moi", "faites", "donne", "donne-moi", "donnez", "propose", "propose-moi", "proposez", "trouve",
    "trouve-moi", "trouvez", "decris", "decrivez", "raconte", "raconte-moi", "racontez", "explique", "explique-moi", "expliquez", "prepare", "prepare-moi", "preparez", "compose", "imagine", "invente",
    "liste", "enumere", "cite", "write", "draft", "compose", "give", "suggest", "list", "describe", "explain", "create", "make", "prepare", "tell", "come", "provide", "produce", "name",
];

/// Une demande d'écrit que ce rédacteur sait prendre : un verbe d'écriture en tête, une sorte de texte ou une
/// consigne de forme, et rien qui parle de code, de calcul, de traduction ou d'un texte joint à transformer.
pub fn demande_d_ecriture(demande: &str) -> bool {
    // 08/12 : « Pour mon roman, écris… » : une scène, que l'écrivain de scène prend.
    if scene::est_scene(demande) {
        return true;
    }
    if demande.contains('\n') || demande.split_whitespace().count() > 90 || demande.split_whitespace().count() < 4 {
        return false;
    }
    let t = jetons(demande);
    let Some(v) = demande.split_whitespace().next().map(mot_nu) else { return false };
    if !VERBES.contains(&v.as_str()) {
        return false;
    }
    let b = format!(" {} ", t.join(" "));
    // Répondre à un message reçu (« Fais une réponse au dernier mail de Lucas ») : il faut le message, pas pour ici.
    if [" reponse au ", " reponse a ", " reponds ", " repondre au ", " repondre a ", " reply to ", " respond to ", " answer to "].iter().any(|x| b.contains(x)) && [" mail ", " e-mail ", " email ", " message ", " courriel ", " sms ", " lettre ", " letter "].iter().any(|x| b.contains(x)) {
        return false;
    }
    // Partout : ce qui ne s'écrit jamais en courrier (code, calcul, traduction, texte joint à transformer).
    const EXCLUS: &[&str] = &[
        " fonction ", " function ", " python ", " javascript ", " typescript ", " sql ", " regex ", " json ", " html ", " css ", " algorithm", " algorithme", " traduis ", " traduire ", " translate ",
        " translation ", " traduction ", " cette phrase ", " ce texte ", " this sentence ", " this text ", " le texte suivant ", " the following ", " suivant ", " suivante ", " ci-dessous ", " below ",
        " calcule ", " calculate ", " combien ", " how many ", " how much ", " chiffres romains ", " roman numeral", " equation ", " au passe ", " au futur ", " au pluriel ", " au feminin ",
        " a l'envers ", " backwards ", " in reverse ", " majuscules ", " uppercase ", " lowercase ", " minuscules ", " yaml ", " xml ", " csv ", " markdown ", " script ", " formule excel ",
    ];
    // Dans la tête seulement (« Écris le code… », « Write a SQL query… ») : ailleurs, ce sont des mots du contenu
    // (« la table basse commandée », « the budget file », « le conseil de classe »).
    const EXCLUS_TETE: &[&str] = &[
        " code ", " rust ", " classe ", " class ", " requete ", " query ", " en anglais ", " in english ", " in french ", " en francais ", " en espagnol ", " in spanish ",
        " pourcentage ", " percent", " resume ", " summarize ", " summarise ", " api ", " tableau ", " table ", " fichier ", " file ", " commande ", " terminal ", " bash ", " shell ", " linux ", " excel ",
        " reverse ",
    ];
    let tete = format!(" {} ", t.iter().take(7).cloned().collect::<Vec<_>>().join(" "));
    // « Écris un programme qui… » (du code), mais « le programme de la fête » (un écrit).
    let programme = t.iter().take(7).enumerate().any(|(i, x)| matches!(x.as_str(), "programme" | "program") && !t.get(i + 1).is_some_and(|y| matches!(y.as_str(), "de" | "du" | "des" | "d" | "of" | "for")));
    if programme || EXCLUS.iter().any(|x| b.contains(x)) || EXCLUS_TETE.iter().any(|x| tete.contains(x)) {
        return false;
    }
    // Un texte à transformer donné après deux-points et entre guillemets (« Corrige : « … » ») : pas pour ici.
    if demande.contains(":") && citations(demande).iter().any(|(_, _, m)| m.split_whitespace().count() > 8) {
        return false;
    }
    let c = lire_consignes(demande);
    let genre = trouver_sorte(demande).is_some();
    let forme = c.phrases.is_some() || c.items.is_some() || c.max.is_some() || c.min.is_some();
    // « Décris / explique / donne » sans sorte ni forme : une question de connaissance, pas un écrit.
    let verbe_ecrire = matches!(v.as_str(), "ecris" | "ecrire" | "ecris-moi" | "ecrivez" | "redige" | "rediger" | "redigez" | "redige-moi" | "write" | "draft" | "compose");
    genre || forme && (verbe_ecrire || c.items.is_some() || c.phrases.is_some())
}

/// (sorte, position du mot de la sorte, qualificatif, nombre de mots qu'elle occupe).
fn trouver_sorte(d: &str) -> Option<(Sorte, usize, String, usize)> {
    let w: Vec<&str> = d.split_whitespace().collect();
    let n: Vec<String> = w.iter().map(|x| mot_nu(x)).collect();
    // Plusieurs mots d'abord.
    const MULTI: &[(&[&str], Sorte)] = &[
        (&["petite", "annonce"], Sorte::Annonce),
        (&["compte", "rendu"], Sorte::CompteRendu),
        (&["ordre", "du", "jour"], Sorte::Liste),
        (&["offre", "d'emploi"], Sorte::Annonce),
        (&["fiche", "produit"], Sorte::Texte),
        (&["quatrieme", "de", "couverture"], Sorte::Texte),
        (&["lettre", "de", "motivation"], Sorte::Message),
        (&["cover", "letter"], Sorte::Message),
        (&["job", "ad"], Sorte::Annonce),
        (&["classified", "ad"], Sorte::Annonce),
        (&["lost-and-found", "ad"], Sorte::Annonce),
        (&["product", "description"], Sorte::Texte),
        (&["text", "message"], Sorte::Message),
        (&["social", "media", "post"], Sorte::Publication),
        (&["out-of-office", "reply"], Sorte::Message),
        (&["out-of-office", "message"], Sorte::Message),
        (&["safety", "notice"], Sorte::Liste),
        (&["meeting", "minutes"], Sorte::CompteRendu),
        (&["phrase", "d'accroche"], Sorte::Texte),
        (&["opening", "sentence"], Sorte::Texte),
        (&["faire-part"], Sorte::Invitation),
    ];
    const SIMPLES: &[(&str, Sorte)] = &[
        ("courriel", Sorte::Message), ("mail", Sorte::Message), ("e-mail", Sorte::Message), ("email", Sorte::Message), ("lettre", Sorte::Message), ("message", Sorte::Message),
        ("texto", Sorte::Message), ("sms", Sorte::Message), ("letter", Sorte::Message), ("note", Sorte::Message), ("reply", Sorte::Message), ("reponse", Sorte::Message),
        ("reclamation", Sorte::Message), ("complaint", Sorte::Message), ("apology", Sorte::Message), ("excuses", Sorte::Message), ("relance", Sorte::Message), ("mot", Sorte::Message),
        ("carte", Sorte::Message), ("card", Sorte::Message), ("text", Sorte::Message), ("candidature", Sorte::Message), ("remerciement", Sorte::Message), ("remerciements", Sorte::Message),
        ("invitation", Sorte::Invitation), ("invite", Sorte::Invitation),
        ("annonce", Sorte::Annonce), ("affichette", Sorte::Annonce), ("affiche", Sorte::Annonce), ("ad", Sorte::Annonce), ("advert", Sorte::Annonce), ("advertisement", Sorte::Annonce),
        ("notice", Sorte::Annonce), ("poster", Sorte::Annonce), ("sign", Sorte::Annonce), ("avis", Sorte::Texte), ("communique", Sorte::Publication), ("flyer", Sorte::Annonce),
        ("publication", Sorte::Publication), ("post", Sorte::Publication), ("tweet", Sorte::Publication), ("announcement", Sorte::Publication),
        ("liste", Sorte::Liste), ("list", Sorte::Liste), ("programme", Sorte::Liste), ("program", Sorte::Liste), ("agenda", Sorte::Liste), ("consigne", Sorte::Liste), ("consignes", Sorte::Liste), ("checklist", Sorte::Liste), ("instructions", Sorte::Liste),
        ("poeme", Sorte::Poeme), ("poem", Sorte::Poeme), ("haiku", Sorte::Poeme), ("comptine", Sorte::Poeme),
        ("histoire", Sorte::Histoire), ("story", Sorte::Histoire), ("conte", Sorte::Histoire), ("recit", Sorte::Histoire), ("nouvelle", Sorte::Histoire),
        ("slogan", Sorte::Slogan), ("slogans", Sorte::Slogan), ("tagline", Sorte::Slogan), ("taglines", Sorte::Slogan), ("titre", Sorte::Slogan), ("titres", Sorte::Slogan), ("headline", Sorte::Slogan), ("headlines", Sorte::Slogan), ("title", Sorte::Slogan), ("devise", Sorte::Slogan), ("motto", Sorte::Slogan),
        ("minutes", Sorte::CompteRendu), ("summary", Sorte::CompteRendu), ("resume", Sorte::CompteRendu), ("bilan", Sorte::CompteRendu), ("report", Sorte::CompteRendu),
        ("description", Sorte::Texte), ("presentation", Sorte::Texte), ("biographie", Sorte::Texte), ("bio", Sorte::Texte), ("biography", Sorte::Texte), ("texte", Sorte::Texte), ("paragraphe", Sorte::Texte),
        ("paragraph", Sorte::Texte), ("phrase", Sorte::Texte), ("phrases", Sorte::Texte), ("sentence", Sorte::Texte), ("sentences", Sorte::Texte), ("review", Sorte::Texte), ("blurb", Sorte::Texte),
        ("fiche", Sorte::Texte), ("accroche", Sorte::Texte), ("introduction", Sorte::Texte), ("conclusion", Sorte::Texte), ("discours", Sorte::Texte), ("speech", Sorte::Texte), ("toast", Sorte::Texte),
        ("legende", Sorte::Texte), ("caption", Sorte::Texte), ("article", Sorte::Texte),
    ];
    // Seulement dans la tête (avant « à », « pour », « to »… qui ouvrent le reste), sauf les mots de liste.
    let fin_tete = n.iter().enumerate().skip(1).position(|(i, x)| x == "a" && w[i].to_lowercase() == "à" || matches!(x.as_str(), "au" | "aux" | "pour" | "to" | "for" | "about" | "sur" | "afin" | "asking" | "inviting" | "thanking" | "telling" | "describing" | "announcing" | "apologising" | "apologizing" | "declining" | "congratulating" | "reminding" | "que" | "that" | "auprès" | "aupres")).map(|x| x + 1).unwrap_or(n.len()).min(12);
    for k in 1..fin_tete.max(2).min(n.len()) {
        for (m, s) in MULTI {
            if suite(&n, k, m) {
                let q = if m.contains(&"motivation") || m.contains(&"cover") { "motivation".to_string() } else { String::new() };
                return Some((*s, k, q, m.len()));
            }
        }
    }
    for k in 1..fin_tete.max(2).min(n.len()) {
        let x = n[k].as_str();
        // « le mot « affaire » » : un mot cité n'est pas un petit mot.
        if x == "mot" && !matches!(n.get(k - 1).map(String::as_str), Some("petit" | "un" | "court" | "gentil" | "joli")) {
            continue;
        }
        if matches!(x, "text" | "note" | "sign" | "post" | "card") && matches!(n.get(k + 1).map(String::as_str), Some("message")) {
            continue;
        }
        if let Some((_, s)) = SIMPLES.iter().find(|(m, _)| *m == x) {
            let mut q = String::new();
            let mut l = 1;
            // « message d'absence automatique », « courriel de réclamation », « mot d'excuse ».
            if let Some(nx) = w.get(k + 1) {
                let nxn = nu(nx);
                if nxn.starts_with("d'") || nxn == "de" {
                    let quoi = if nxn == "de" { n.get(k + 2).cloned().unwrap_or_default() } else { mot_nu(nx) };
                    if ["reclamation", "relance", "excuse", "excuses", "bienvenue", "resiliation", "demission", "remerciement", "remerciements", "motivation", "candidature", "absence", "depart", "invitation", "presentation", "produit", "presse", "felicitations", "rappel", "condoleances", "encouragement", "soutien", "accueil", "rentree", "felicitation", "recrutement", "information", "annulation", "confirmation", "demande", "reservation"].contains(&quoi.as_str()) {
                        q = quoi;
                        l += if nxn == "de" { 2 } else { 1 };
                        if matches!(n.get(k + l).map(String::as_str), Some("automatique" | "spontanee" | "automatic")) {
                            l += 1;
                        }
                    }
                }
            }
            // « complaint email », « apology email », « thank-you note » : le mot d'avant qualifie.
            if q.is_empty() && k >= 1 && matches!(n[k - 1].as_str(), "complaint" | "apology" | "thank-you" | "welcome" | "farewell" | "reminder" | "follow-up" | "cancellation" | "confirmation" | "resignation" | "invitation" | "birthday" | "condolence" | "congratulations" | "congratulatory") {
                q = n[k - 1].clone();
            }
            // « une réclamation à … », « an apology to … » : le nom est lui-même le qualificatif.
            if q.is_empty() && matches!(x, "reclamation" | "complaint" | "apology" | "excuses" | "relance" | "candidature" | "remerciement" | "remerciements") {
                q = match x {
                    "remerciements" => "remerciement".into(),
                    _ => x.to_string(),
                };
            }
            if matches!(n.get(k.wrapping_sub(1)).map(String::as_str), Some("cover")) || x == "lettre" && q == "motivation" {
                q = "motivation".into();
            }
            let s = match (x, q.as_str()) {
                (_, "invitation") => Sorte::Invitation,
                ("message" | "texte", "presentation") => Sorte::Texte,
                ("texte" | "description", _) | ("fiche", "produit") => Sorte::Texte,
                _ => *s,
            };
            return Some((s, k, q, l));
        }
    }
    None
}

// ------------------------------------------------------------------------------------------------ personnes

/// Mots d'un destinataire qui est un organisme, pas une personne.
const ORGANISMES: &[&str] = &[
    "mairie", "societe", "entreprise", "compagnie", "magasin", "banque", "bank", "company", "council", "restaurant", "hotel", "salle", "support", "librairie", "shop", "store", "agence", "ecole", "school",
    "service", "association", "club", "inn", "bakery", "team", "group", "equipe", "groupe", "gym", "university", "college", "lycee", "clinique", "cabinet", "gite", "camping", "boutique", "fournisseur",
    "operateur", "syndic", "assurance", "mutuelle", "bibliotheque", "mediatheque", "library", "museum", "musee", "pharmacie", "office", "agency", "firm", "airline", "airlines", "energy", "telecom",
    "rentals", "station", "garage", "residence", "copropriete", "administration", "prefecture", "caisse", "centre", "center", "hopital", "hospital", "laboratoire", "studio", "cafe", "bar", "brasserie",
    "theatre", "cinema", "piscine", "pool", "provider", "landlord-agency", "client", "clientele", "customers", "clients", "lodge", "studios", "editions", "journal", "redaction", "direction", "rh",
    "ressources", "fournisseur", "transporteur", "plateforme", "site", "application", "app", "operator", "supplier", "insurer", "insurance", "department", "customer", "dept", "fibrea", "ondaflux",
];
const PLURIELS: &[&str] = &["mes", "nos", "les", "aux", "voisins", "amis", "collegues", "colleagues", "friends", "neighbours", "neighbors", "everyone", "team", "equipe", "parents", "eleves", "students", "abonnes", "followers", "membres", "members", "benevoles", "volunteers", "tous", "all", "groupe", "group", "famille", "family", "clients", "customers", "passagers", "passengers", "habitants", "residents", "participants", "invites", "guests", "enfants", "kids", "staff", "personnel"];
const PROCHES: &[&str] = &[
    "soeur", "frere", "ami", "amie", "copain", "copine", "colocataire", "coloc", "maman", "papa", "mere", "pere", "fils", "fille", "cousin", "cousine", "oncle", "tante", "grand-mere", "grand-pere", "mamie",
    "papi", "cheri", "cherie", "chou", "mari", "femme", "conjoint", "conjointe", "copains", "amis", "collegue", "neveu", "niece", "sister", "brother", "friend", "mum", "mom", "dad", "son", "daughter",
    "cousin", "aunt", "uncle", "grandma", "grandpa", "roommate", "flatmate", "wife", "husband", "partner", "buddy", "mate", "colleague", "nephew", "niece", "bro", "sis",
];
const ROLES_VOUS: &[&str] = &[
    "proprietaire", "proprietaires", "client", "cliente", "clients", "responsable", "maitresse", "maitre", "professeur", "professeure", "prof", "nounou", "voisin", "voisine", "voisins", "voisines",
    "syndic", "medecin", "docteur", "directeur", "directrice", "manager", "chef", "patron", "patronne", "banquier", "conseiller", "conseillere", "notaire", "avocat", "landlord", "landlady", "teacher",
    "manager", "boss", "doctor", "client", "customer", "neighbour", "neighbor", "principal", "professor", "mr", "mrs", "ms", "dr", "m", "mme", "mlle", "madame", "monsieur", "sir", "madam", "maire",
    "recruteur", "recruteuse", "agent", "assureur", "employeur", "locataire", "tenant",
];

#[derive(Clone, Debug, Default)]
struct Destinataire {
    /// Tel que dans la demande (« mon propriétaire, M. Lefèvre »).
    texte: String,
    /// Le nom à saluer (« Monsieur Lefèvre », « Inès »), s'il y en a un.
    nom: Option<String>,
    organisme: bool,
    pluriel: bool,
    proche: bool,
}

fn lire_destinataire(t: &str, en: bool) -> Destinataire {
    let texte = t.trim().trim_matches(|c: char| c == ',' || c.is_whitespace()).to_string();
    let w: Vec<&str> = texte.split_whitespace().collect();
    let n: Vec<String> = w.iter().map(|x| mot_nu(x)).collect();
    let organisme = n.iter().any(|x| ORGANISMES.contains(&x.as_str())) && !n.iter().any(|x| matches!(x.as_str(), "m" | "mme" | "mr" | "mrs" | "ms" | "dr"));
    let pluriel = n.first().is_some_and(|x| matches!(x.as_str(), "mes" | "nos" | "les" | "aux" | "tous" | "all" | "everyone")) || n.iter().any(|x| PLURIELS.contains(&x.as_str()) && !matches!(x.as_str(), "mes" | "nos" | "les" | "aux"));
    let proche = n.iter().any(|x| PROCHES.contains(&x.as_str()));
    // Le nom : « M. Lefèvre » → « Monsieur Lefèvre » ; « ma sœur Lucie » → « Lucie » ; « the Bellview Hotel » : aucun.
    let mut nom = None;
    for (i, x) in w.iter().enumerate() {
        let xn = n[i].as_str();
        let titre_fr = matches!(xn, "m" | "mme" | "mlle" | "madame" | "monsieur" | "docteur" | "dr" | "maitre" | "me" | "pr" | "professeur") && w.get(i + 1).is_some_and(|y| y.chars().next().is_some_and(char::is_uppercase));
        let titre_en = matches!(xn, "mr" | "mrs" | "ms" | "miss" | "dr" | "doctor" | "professor" | "prof") && w.get(i + 1).is_some_and(|y| y.chars().next().is_some_and(char::is_uppercase));
        if (titre_fr || titre_en) && !organisme {
            let suite: Vec<&str> = w[i + 1..].iter().take_while(|y| y.chars().next().is_some_and(char::is_uppercase)).copied().collect();
            let fam = suite.join(" ").trim_matches(|c: char| !c.is_alphanumeric() && c != '-' && c != '\'').to_string();
            let titre = if en {
                match xn {
                    // 10/12 : écrit comme dans la demande (« Ms » ou « Ms. »).
                    "mr" | "mrs" | "ms" => majuscule(x),
                    "dr" | "doctor" => "Dr".to_string(),
                    _ => majuscule(x.trim_end_matches('.')),
                }
            } else {
                match xn {
                    "m" | "monsieur" => "Monsieur".to_string(),
                    "mme" | "madame" => "Madame".to_string(),
                    "mlle" => "Mademoiselle".to_string(),
                    "dr" | "docteur" => "Docteur".to_string(),
                    "me" | "maitre" => "Maître".to_string(),
                    _ => majuscule(&x.to_lowercase()),
                }
            };
            nom = Some(format!("{titre} {fam}"));
            break;
        }
    }
    if nom.is_none() && !organisme {
        // Le dernier groupe de mots à majuscule (pas le premier mot de la phrase), seulement des prénoms et noms.
        let propres: Vec<usize> = (0..w.len()).filter(|&i| w[i].chars().next().is_some_and(char::is_uppercase) && !matches!(n[i].as_str(), "mon" | "ma" | "mes" | "le" | "la" | "les" | "my" | "the" | "our" | "a" | "an" | "notre" | "nos")).collect();
        if let Some(&fin) = propres.last() {
            let mut debut = fin;
            while debut > 0 && propres.contains(&(debut - 1)) {
                debut -= 1;
            }
            // « la fromagerie Vidal », « le garage Martin » : un nom commun devant le nom propre, ni un proche ni un métier
            // de personne, c'est un organisme.
            if debut > 0 && !w[debut - 1].chars().next().is_some_and(char::is_uppercase) && n[debut - 1].len() > 3 && !PROCHES.contains(&n[debut - 1].as_str()) && !PERSONNES.contains(&n[debut - 1].as_str()) && !DETERMINANTS.contains(&n[debut - 1].as_str()) && !matches!(n[debut - 1].as_str(), "chez" | "pour" | "avec" | "dear")
            {
                return Destinataire { texte, nom: None, organisme: true, pluriel, proche };
            }
            let nm = w[debut..=fin].join(" ").trim_matches(|c: char| !c.is_alphanumeric() && c != '-').trim_end_matches("'s").to_string();
            if !nm.is_empty() {
                nom = Some(nm);
            }
        }
    }
    Destinataire { texte, nom, organisme, pluriel, proche }
}

impl Destinataire {
    fn vouvoie(&self) -> bool {
        if self.pluriel || self.organisme {
            return true;
        }
        let n = jetons(&self.texte);
        if self.proche {
            return false;
        }
        if n.iter().any(|x| ROLES_VOUS.contains(&x.as_str())) {
            return true;
        }
        // Un prénom seul (« Karim », « Nadia ») : on se tutoie.
        !(self.nom.is_some() && n.len() <= 2)
    }
}

// ------------------------------------------------------------------------------------------------ verbes et pronoms

/// L'infinitif anglais d'un gérondif (« asking » → « ask »).
fn infinitif_en(g: &str) -> String {
    let b = g.to_lowercase();
    let Some(r) = b.strip_suffix("ing") else { return g.to_string() };
    const E: &[&str] = &["invit", "apologis", "apologiz", "declin", "congratulat", "giv", "writ", "mak", "announc", "welcom", "arrang", "chang", "confirm_", "describ", "provid", "request_", "receiv", "us", "clos", "leav", "mov", "promot", "shar", "introduc", "rescheduL", "schedul", "notic", "encourag", "complet", "updat", "relocat", "celebrat", "participat", "not", "explor", "advertis", "organis", "organiz", "recogniz", "recognis", "sav", "serv", "tak", "lov", "hir", "propos", "requir", "excus", "rat", "continu", "argu", "persuad", "convinc", "indicat", "informat"];
    if E.contains(&r) {
        return format!("{r}e");
    }
    // Consonne doublée : « getting » → « get », « planning » → « plan ».
    let c: Vec<char> = r.chars().collect();
    if c.len() >= 3 && c[c.len() - 1] == c[c.len() - 2] && !"aeiouls".contains(c[c.len() - 1]) {
        return c[..c.len() - 1].iter().collect();
    }
    r.to_string()
}

/// Tourne vers le destinataire les pronoms d'un but : « lui demander » → « vous demander », « asking him to » →
/// « ask you to ». `objet` : le destinataire était l'objet du verbe (les possessifs « son, sa, ses » deviennent alors
/// « votre / ton… »).
fn vers_destinataire(p: &str, en: bool, vous: bool, objet: bool) -> String {
    let w: Vec<&str> = p.split_whitespace().collect();
    let mut r: Vec<String> = Vec::with_capacity(w.len());
    for (i, x) in w.iter().enumerate() {
        let n = nu(x);
        let ponct: String = x.chars().rev().take_while(|c| !c.is_alphanumeric()).collect::<Vec<_>>().into_iter().rev().collect();
        let coeur = n.trim_end_matches(|c: char| !c.is_alphanumeric()).to_string();
        let sub = |s: &str| format!("{s}{ponct}");
        let rem = if en {
            match coeur.as_str() {
                "him" | "her" | "them" if w.get(i.wrapping_sub(1)).is_some_and(|y| matches!(nu(y).as_str(), "ask" | "asking" | "tell" | "telling" | "remind" | "reminding" | "invite" | "inviting" | "thank" | "thanking" | "congratulate" | "congratulating" | "let" | "letting" | "inform" | "informing" | "wish" | "wishing" | "give" | "giving" | "offer" | "offering" | "send" | "sending" | "show" | "warn" | "warning" | "assure" | "and" | "to")) => Some(sub("you")),
                "his" | "her" | "their" if objet => Some(sub("your")),
                "they" if i >= 1 && matches!(nu(w[i - 1]).as_str(), "whether" | "if") => Some(sub("you")),
                _ => None,
            }
        } else {
            // « inviter leur enfant », « pour leurs efforts » : le possessif (le pronom vient devant un verbe).
            let possessif = matches!(coeur.as_str(), "leur" | "leurs")
                && i >= 1
                && (est_infinitif(&mot_nu(w[i - 1])) || matches!(nu(w[i - 1]).as_str(), "a" | "de" | "pour" | "avec" | "sur" | "chez" | "et"))
                && w.get(i + 1).is_some_and(|y| matches!(mot_nu(y).as_str(), "enfant" | "enfants" | "fils" | "fille" | "filles" | "famille" | "familles" | "proches" | "conjoint" | "conjointe" | "parents" | "invites" | "invitees" | "bebe" | "equipe" | "equipes"));
            match coeur.as_str() {
                "leur" if possessif => Some(sub(if vous { "votre" } else { "ton" })),
                "leurs" if possessif => Some(sub(if vous { "vos" } else { "tes" })),
                // « demander leur remplacement » (les chaises) : le possessif d'une chose reste.
                "leur" if i >= 1 && est_infinitif(&mot_nu(w[i - 1])) && w.get(i + 1).is_some_and(|y| !est_infinitif(&mot_nu(y))) => None,
                // « pour les inviter » : le destinataire, devant un verbe.
                "les" | "la" | "le" if (i == 0 || matches!(nu(w[i - 1]).as_str(), "pour" | "de" | "d'")) && w.get(i + 1).is_some_and(|y| est_infinitif(&mot_nu(y))) => Some(sub(if vous { "vous" } else { "te" })),
                "lui" | "leur" if w.get(i + 1).is_some_and(|y| !nu(y).starts_with("-")) => Some(sub(if vous { "vous" } else { "te" })),
                "son" | "sa" if objet => Some(sub(if vous { "votre" } else if coeur == "son" { "ton" } else { "ta" })),
                "ses" if objet => Some(sub(if vous { "vos" } else { "tes" })),
                _ => None,
            }
        };
        match rem {
            Some(s) => r.push(s),
            None => r.push(x.to_string()),
        }
    }
    // 09/12 : « lui rappeler qu'il me doit 150 € » → « que tu me dois 150 € » (le destinataire, sujet de la complétive).
    if !en && objet {
        let mut i = 0;
        while i < r.len() {
            let n = nu(&r[i]);
            let (que, sujet) = match n.as_str() {
                "qu'il" | "qu'elle" => (true, true),
                "il" | "elle" if i >= 1 && matches!(nu(&r[i - 1]).as_str(), "que" | "si" | "quand" | "comme") => (false, true),
                _ => (false, false),
            };
            if sujet {
                // Le verbe, après les pronoms (« me », « ne », « lui »…).
                let mut j = i + 1;
                while r.get(j).is_some_and(|y| matches!(nu(y).as_str(), "me" | "m'" | "ne" | "n'" | "lui" | "leur" | "y" | "en" | "le" | "la" | "les" | "nous")) {
                    j += 1;
                }
                if let Some(v) = r.get(j).and_then(|y| conj_deuxieme(y, vous)) {
                    let pr = if vous { "vous" } else { "tu" };
                    r[i] = if que { format!("que {pr}") } else { pr.to_string() };
                    r[j] = v;
                }
            }
            i += 1;
        }
    }
    let s = r.join(" ");
    // « te écris » → « t'écris », « te informer » → « t'informer ».
    let mut o = String::new();
    let mots: Vec<&str> = s.split(' ').collect();
    for (i, m) in mots.iter().enumerate() {
        if *m == "te" && mots.get(i + 1).is_some_and(|y| y.starts_with(|c: char| "aeiouyéèêàâîôûhAEIOUÉ".contains(c))) {
            o.push_str("t'");
            continue;
        }
        o.push_str(m);
        o.push(' ');
    }
    o.trim().to_string()
}

/// Un verbe à la 3e personne du singulier mis à la 2e (« doit » → « dois » / « devez »), ou rien s'il n'est pas sûr.
fn conj_deuxieme(v: &str, vous: bool) -> Option<String> {
    const TABLE: &[(&str, &str, &str)] = &[
        ("est", "es", "êtes"), ("a", "as", "avez"), ("doit", "dois", "devez"), ("peut", "peux", "pouvez"), ("va", "vas", "allez"), ("fait", "fais", "faites"),
        ("vient", "viens", "venez"), ("revient", "reviens", "revenez"), ("sait", "sais", "savez"), ("veut", "veux", "voulez"), ("prend", "prends", "prenez"), ("part", "pars", "partez"),
        ("sort", "sors", "sortez"), ("dit", "dis", "dites"), ("met", "mets", "mettez"), ("voit", "vois", "voyez"), ("reçoit", "reçois", "recevez"), ("tient", "tiens", "tenez"),
        ("obtient", "obtiens", "obtenez"), ("devient", "deviens", "devenez"), ("finit", "finis", "finissez"), ("choisit", "choisis", "choisissez"), ("réussit", "réussis", "réussissez"),
        ("connaît", "connais", "connaissez"), ("attend", "attends", "attendez"), ("rend", "rends", "rendez"), ("vend", "vends", "vendez"), ("dort", "dors", "dormez"), ("écrit", "écris", "écrivez"), ("sera", "seras", "serez"), ("aura", "auras", "aurez"), ("ira", "iras", "irez"), ("fera", "feras", "ferez"),
    ];
    let ponct: String = v.chars().rev().take_while(|c| !c.is_alphanumeric()).collect::<Vec<_>>().into_iter().rev().collect();
    let m = v.trim_end_matches(|c: char| !c.is_alphanumeric());
    let r = if let Some((_, t, vz)) = TABLE.iter().find(|(x, _, _)| *x == m) {
        (if vous { *vz } else { *t }).to_string()
    } else if let Some(b) = m.strip_suffix("ait") {
        // Imparfait et conditionnel : « avait » → « avais » / « aviez ».
        if vous { format!("{b}iez") } else { format!("{b}ais") }
    } else if let Some(b) = m.strip_suffix("ra").filter(|b| b.len() >= 3) {
        // Futur : « sera » → « seras » / « serez ».
        if vous { format!("{b}rez") } else { format!("{b}ras") }
    } else if m.len() >= 4 && m.ends_with('e') && est_infinitif(&format!("{}r", nu(m))) {
        // 1er groupe : « oublie » → « oublies » / « oubliez ».
        if vous { format!("{}z", m) } else { format!("{m}s") }
    } else {
        return None;
    };
    Some(format!("{r}{ponct}"))
}

const VERBES_PRONOM: &[&str] = &[
    "demander", "signaler", "prevenir", "informer", "annoncer", "dire", "rappeler", "transmettre", "confirmer", "proposer", "souhaiter", "presenter", "inviter", "remercier", "feliciter", "envoyer",
    "expliquer", "indiquer", "faire", "donner", "communiquer", "souhaiter", "redemander", "relancer", "avertir", "notifier", "solliciter", "adresser",
];

/// Un infinitif français (pour savoir si « pour … » est un but ou un sujet).
fn est_infinitif(m: &str) -> bool {
    let x = mot_nu(m);
    (x.ends_with("er") || x.ends_with("ir") || x.ends_with("re") || x.ends_with("oir")) && x.len() > 3 && !matches!(x.as_str(), "leur" | "pour" | "sur" | "hier" | "cher" | "mer" | "fer" | "entre" | "notre" | "votre" | "autre" | "lettre" | "offre" | "centre" | "membre" | "titre" | "livre" | "ordre" | "chambre" | "frere" | "mere" | "pere" | "facture" | "voiture" | "heure" | "soir" | "noir" | "premier" | "dernier" | "atelier" | "quartier" | "dossier" | "papier" | "fichier" | "metier" | "loisir" | "plaisir" | "desir" | "avenir" | "souvenir" | "espoir" | "devoir" | "pouvoir" | "savoir" | "cadre" | "maitre" | "numero" | "theatre" | "septembre" | "octobre" | "novembre" | "decembre" | "fevrier" | "janvier" | "cuisine" | "dimanche" | "particulier" | "chantier" | "boulanger" | "boucher" | "pompier" | "tir" | "nombre" | "propre" | "libre" | "contre" | "outre" | "genre" | "sucre" | "beurre" | "verre" | "pierre" | "guerre" | "terre" | "verger" | "danger" | "foyer" | "loyer" | "clavier" | "courrier" | "escalier" | "janvier" | "panier" | "plombier" | "grenier" | "jardinier" | "acier" | "laurier" | "tablier" | "poirier" | "pommier" | "routier" | "cavalier")
        || matches!(x.as_str(), "m'excuser" | "m'inscrire" | "m'informer" | "s'excuser" | "vous" | "lui" | "leur" | "les" | "me" | "te" | "se")
        || x.starts_with("m'") || x.starts_with("s'") || x.starts_with("t'") || x.starts_with("l'") && false
}

const DETERMINANTS: &[&str] = &["le", "la", "les", "l", "un", "une", "des", "du", "mon", "ma", "mes", "ton", "ta", "tes", "son", "sa", "ses", "notre", "nos", "votre", "vos", "leur", "leurs", "ce", "cet", "cette", "ces", "quelques", "plusieurs", "deux", "trois"];

/// « de » devant un groupe nominal : « de la facture », « du retard », « d'une facture ».
fn de_devant(g: &str) -> String {
    let gl = g.to_lowercase();
    if gl.starts_with("d'") || gl.starts_with("d’") || gl.starts_with("de ") || gl.starts_with("du ") || gl.starts_with("des ") {
        return g.to_string();
    }
    let w = mot_nu(g.split_whitespace().next().unwrap_or(""));
    let premier = g.split_whitespace().next().unwrap_or("").to_lowercase();
    if premier.starts_with("l'") || premier.starts_with("l’") {
        return format!("de {g}");
    }
    match w.as_str() {
        "le" => format!("du {}", g.splitn(2, ' ').nth(1).unwrap_or("")),
        "les" => format!("des {}", g.splitn(2, ' ').nth(1).unwrap_or("")),
        "des" => format!("de {}", g.splitn(2, ' ').nth(1).unwrap_or("")),
        _ if g.starts_with(|c: char| "aeiouyéèêàâîôûhAEIOUYÉ".contains(c)) => format!("d'{g}"),
        _ => format!("de {g}"),
    }
}

// ------------------------------------------------------------------------------------------------ l'écrit

struct Plan {
    en: bool,
    sorte: Sorte,
    qualif: String,
    dest: Option<Destinataire>,
    vous: bool,
    /// Les phrases de contenu (dans l'ordre), puis les phrases qui peuvent partir.
    contenu: Vec<String>,
    optionnelles: Vec<String>,
    /// Les éléments d'une liste.
    items: Vec<String>,
    titre: Option<String>,
    signature: Option<String>,
    sujet: String,
    /// 09/12 : l'objet d'un e-mail ou d'une lettre (« Objet : Rappel – concert de samedi »).
    objet: Option<String>,
}

fn finir(p: &str) -> String {
    let p = p.trim().trim_end_matches([',', ';', ':']).trim();
    if p.is_empty() {
        return String::new();
    }
    let p = majuscule(p);
    if p.ends_with(['.', '!', '?', '…']) || p.ends_with('»') && p[..p.len() - '»'.len_utf8()].trim_end().ends_with(['.', '!', '?']) { p } else { format!("{p}.") }
}

/// Les détails qui suivent « : » ou les phrases de contenu, en phrases.
fn details_en_phrases(t: &str) -> Vec<String> {
    phrases_demande(t).iter().map(|p| finir(p)).filter(|p| !p.is_empty()).collect()
}

/// Une demande à l'impératif ajoutée (« Demande qu'elle soit livrée à mon hôtel. ») à la première personne.
fn imperatif_en_je(p: &str, en: bool, vous: bool) -> String {
    let w: Vec<&str> = p.split_whitespace().collect();
    let Some(v) = w.first() else { return String::new() };
    let n = mot_nu(v);
    let reste = w[1..].join(" ");
    let pr = if vous { "vous" } else { "te" };
    let r = if en {
        match n.as_str() {
            "ask" => format!("I would like to ask {}", reste),
            "mention" | "say" | "explain" | "add" | "include" | "note" | "state" => format!("I would also like to mention {}", reste),
            "offer" | "propose" | "suggest" => format!("I would like to suggest {}", reste),
            "thank" => format!("I would like to thank {}", reste),
            "request" => format!("I would like to request {}", reste),
            _ => return p.to_string(),
        }
    } else {
        match n.as_str() {
            "demande" | "demandez" => format!("Je {pr} demande {}", reste),
            "precise" | "precisez" | "indique" | "indiquez" | "mentionne" | "mentionnez" | "ajoute" | "ajoutez" | "dis" | "dites" | "explique" | "expliquez" => format!("Je précise {}", reste.trim_start_matches("que ").trim_start_matches("qu'")),
            "propose" | "proposez" => format!("Je {pr} propose {}", reste),
            "remercie" | "remerciez" => format!("Je {pr} remercie {}", reste),
            "rappelle" | "rappelez" => format!("Je {pr} rappelle {}", reste),
            _ => return p.to_string(),
        }
    };
    vers_destinataire(&r, en, vous, false)
}

/// Le but d'un message (« pour lui signaler… », « asking him to… ») en première phrase.
fn phrase_de_but(but: &str, en: bool, vous: bool, dest: Option<&Destinataire>, message: bool) -> String {
    let but = but.trim();
    if en {
        let w: Vec<&str> = but.split_whitespace().collect();
        let Some(v) = w.first() else { return String::new() };
        let v0 = nu(v);
        let (verbe, reste) = if v0.ends_with("ing") { (infinitif_en(v), w[1..].join(" ")) } else if v0 == "to" { (w.get(1).map(|x| x.to_string()).unwrap_or_default(), w[2.min(w.len())..].join(" ")) } else { (v.to_string(), w[1..].join(" ")) };
        let mut reste = reste;
        // Le destinataire nommé juste après le verbe (« inviting the team to », « congratulating my friend Sam on »).
        let mut objet = false;
        if let Some(d) = dest
            && !d.texte.is_empty()
            && reste.starts_with(&d.texte)
        {
            reste = format!("you{}", &reste[d.texte.len()..]);
            objet = true;
        }
        let titre_accorde = dest.and_then(|d| d.nom.as_deref()).is_some_and(|n| (n.starts_with("Ms") || n.starts_with("Mrs") || n.starts_with("Miss")) && format!(" {reste} ").contains(" her ") || n.starts_with("Mr.") && format!(" {reste} ").contains(" his "));
        let r = vers_destinataire(&format!("{verbe} {reste}"), true, true, objet || titre_accorde || reste.starts_with("him ") || reste.starts_with("her ") || reste.starts_with("them "));
        let vb = nu(&verbe);
        let r = match vb.as_str() {
            "congratulate" if r.starts_with("congratulate you on ") => return format!("Congratulations on {}!", &r["congratulate you on ".len()..]),
            "thank" => return finir(&format!("Thank you {}", r.trim_start_matches("thank").trim_start_matches(" you").trim())),
            "apologise" | "apologize" => return finir(&format!("I would like to {r}")),
            _ => r,
        };
        if message { finir(&format!("I am writing to {r}")) } else { finir(&format!("We would like to {r}")) }
    } else {
        let w: Vec<&str> = but.split_whitespace().collect();
        let Some(v) = w.first() else { return String::new() };
        let mut verbe = v.to_string();
        let mut reste = w[1..].join(" ");
        let mut pronom = false;
        let mut objet = false;
        // « lui signaler », « leur annoncer » : déjà un pronom.
        if matches!(nu(v).as_str(), "lui" | "leur" | "vous" | "te") || matches!(nu(v).as_str(), "la" | "le") && w.get(1).is_some_and(|x| est_infinitif(&mot_nu(x))) {
            pronom = true;
            objet = true;
            verbe = w.get(1).map(|x| x.to_string()).unwrap_or_default();
            reste = w[2.min(w.len())..].join(" ");
        } else if let Some(x) = nu(v).strip_prefix("l'").filter(|x| est_infinitif(x)) {
            // « l'inviter », « l'informer » : le destinataire.
            pronom = true;
            objet = true;
            verbe = v.chars().skip(2).collect();
            let _ = x;
        }
        let pr = if vous { "vous" } else { "te" };
        // Le destinataire nommé dans le but (« remercier ma collègue Inès de… », « confirmer à Karim notre… »).
        if let Some(d) = dest
            && !d.texte.is_empty()
        {
            for avant in ["auprès de ", "aupres de ", "à ", "a ", ""] {
                let cible = format!("{avant}{}", d.texte);
                if let Some(i) = reste.find(&cible) {
                    let apres = &reste[i + cible.len()..];
                    let apres = apres.trim_start_matches(',').trim_start();
                    // « Bastien qui vient d'obtenir… » → « tu viens d'obtenir ».
                    let apres = relative_au_destinataire(apres, vous);
                    reste = if avant.starts_with("aupr") { format!("{}auprès de {pr} {}", &reste[..i], apres) } else { format!("{}{}", &reste[..i], apres) }.split_whitespace().collect::<Vec<_>>().join(" ");
                    if !avant.starts_with("aupr") {
                        pronom = true;
                    }
                    objet = true;
                    break;
                }
            }
        }
        let vn = mot_nu(&verbe);
        let avec_pronom = pronom || dest.is_some() && VERBES_PRONOM.contains(&vn.as_str()) && !reste.starts_with("à ") && !matches!(mot_nu(reste.split_whitespace().next().unwrap_or("")).as_str(), "me" | "m" | "nous");
        let tete = if avec_pronom { format!("{pr} {verbe}") } else { verbe.clone() };
        let r = vers_destinataire(&format!("{tete} {reste}"), false, vous, objet);
        let r = r.replace(&format!("{pr} {pr} "), &format!("{pr} "));
        let r = if r.starts_with("te ") && r[3..].starts_with(|c: char| "aeiouyéèêàâîôûh".contains(c)) { format!("t'{}", &r[3..]) } else { r };
        if message {
            let ecris = if vous { "Je vous écris pour" } else { "Je t'écris pour" };
            match vn.as_str() {
                "remercier" if avec_pronom => finir(&format!("Je {} {}", if vous { "vous remercie" } else { "te remercie" }, r.split_once("remercier").map(|x| x.1.trim()).unwrap_or(""))),
                "feliciter" if avec_pronom => finir(&format!("Je {} {}", if vous { "vous félicite" } else { "te félicite" }, r.split_once("féliciter").map(|x| x.1.trim()).unwrap_or(""))),
                "souhaiter" if avec_pronom => finir(&format!("Je {} {}", if vous { "vous souhaite" } else { "te souhaite" }, r.split_once("souhaiter").map(|x| x.1.trim()).unwrap_or(""))),
                _ => finir(&format!("{ecris} {r}")),
            }
        } else {
            finir(&format!("Nous souhaitons {r}"))
        }
    }
}

/// « qui vient d'obtenir son permis » (au sujet du destinataire) → « : tu viens d'obtenir ton permis ».
fn relative_au_destinataire(apres: &str, vous: bool) -> String {
    let Some(r) = apres.strip_prefix("qui ") else { return apres.to_string() };
    let w: Vec<&str> = r.split_whitespace().collect();
    let Some(v) = w.first() else { return apres.to_string() };
    let conj = match (*v, vous) {
        ("vient", false) => "viens",
        ("vient", true) => "venez",
        ("a", false) => "as",
        ("a", true) => "avez",
        ("est", false) => "es",
        ("est", true) => "êtes",
        ("part", false) => "pars",
        ("part", true) => "partez",
        ("rejoint", false) => "rejoins",
        ("rejoint", true) => "rejoignez",
        ("fête", false) => "fêtes",
        ("fête", true) => "fêtez",
        ("passe", false) => "passes",
        ("passe", true) => "passez",
        ("commence", false) => "commences",
        ("commence", true) => "commencez",
        ("prend", false) => "prends",
        ("prend", true) => "prenez",
        ("arrive", false) => "arrives",
        ("arrive", true) => "arrivez",
        _ => return apres.to_string(),
    };
    let reste = vers_destinataire(&w[1..].join(" "), false, vous, true);
    format!("car {} {conj} {reste}", if vous { "vous" } else { "tu" })
}

/// « qui rejoint le service », « dont la commande a été livrée en retard », « who has joined », « whose flight was
/// cancelled » : une phrase adressée au destinataire (« Vous rejoignez le service. », « Your flight was cancelled. »).
fn proposition_du_destinataire(prop: &str, en: bool, vous: bool) -> String {
    let p = prop.trim().trim_end_matches([',', '.']);
    let w: Vec<&str> = p.split_whitespace().collect();
    if w.len() < 2 {
        return String::new();
    }
    let tete = nu(w[0]);
    let suite = w[2..].join(" ");
    if en {
        return match tete.as_str() {
            "whose" => finir(&format!("Your {} {}", w[1], suite)),
            "who" => {
                let v = w[1].to_lowercase();
                let conj = match v.as_str() {
                    "is" => "are".to_string(),
                    "has" => "have".to_string(),
                    "was" => "were".to_string(),
                    "does" => "do".to_string(),
                    x if x.ends_with("ies") => format!("{}y", &x[..x.len() - 3]),
                    x if x.ends_with("ches") || x.ends_with("shes") || x.ends_with("sses") || x.ends_with("xes") => x[..x.len() - 2].to_string(),
                    x if x.ends_with('s') && !x.ends_with("ss") => x[..x.len() - 1].to_string(),
                    x => x.to_string(),
                };
                finir(&format!("You {conj} {}", vers_destinataire(&suite, true, true, true)))
            }
            _ => String::new(),
        };
    }
    match tete.as_str() {
        "dont" => {
            let det = nu(w[1]);
            let (nom, reste) = if let Some(n) = w[1].strip_prefix("l'").or_else(|| w[1].strip_prefix("l’")) {
                (n.to_string(), w[2..].join(" "))
            } else {
                (w.get(2).copied().unwrap_or("").to_string(), w.get(3..).map(|x| x.join(" ")).unwrap_or_default())
            };
            let poss = match (det.as_str(), vous) {
                ("les", true) => "Vos",
                ("les", false) => "Tes",
                (_, true) => "Votre",
                ("la", false) => "Ta",
                _ => "Ton",
            };
            if nom.is_empty() {
                return String::new();
            }
            finir(&format!("{poss} {nom} {reste}"))
        }
        "qui" => {
            let r = relative_au_destinataire(&format!("qui {}", w[1..].join(" ")), vous);
            if let Some(x) = r.strip_prefix("car ") {
                return finir(x);
            }
            let v = w[1];
            if !v.ends_with('e') {
                return String::new();
            }
            let conj = if vous { format!("{}ez", &v[..v.len() - 1]) } else { format!("{v}s") };
            finir(&format!("{} {conj} {}", if vous { "Vous" } else { "Tu" }, vers_destinataire(&suite, false, vous, true)))
        }
        _ => String::new(),
    }
}

/// Un groupe nominal et ses appositions (« notre boulangerie, « Le Fournil de Léon », ouverte depuis 1998, qui fait
/// du pain au levain ») : (le groupe, les phrases qui le décrivent).
fn decrire(g: &str, en: bool) -> (String, Vec<String>) {
    let m: Vec<String> = morceaux(g).into_iter().map(|x| x.0).collect();
    if m.is_empty() {
        return (String::new(), vec![]);
    }
    let mut tete = m[0].clone();
    let mut k = 1;
    // Un nom propre ou cité juste après (« « Le Fournil de Léon » », « Margot Lenoir ») : avec le groupe.
    while k < m.len() && (m[k].starts_with('«') || m[k].starts_with('“') || m[k].starts_with('"') || est_nom_propre(&m[k]) && m[k].split_whitespace().count() <= 4 && m[k].split_whitespace().all(|x| x.chars().next().is_some_and(|c| c.is_uppercase() || !c.is_alphabetic()) || matches!(x, "de" | "du" | "des" | "la" | "le" | "of" | "the" | "&"))) {
        tete = format!("{tete}, {}", m[k]);
        k += 1;
    }
    let pron = pronom_de(&tete, en);
    let mut phrases = vec![];
    for x in &m[k..] {
        phrases.push(fragment_en_phrase(x, &pron, en));
    }
    (tete, phrases)
}

fn pronom_de(g: &str, en: bool) -> String {
    let w: Vec<String> = g.split_whitespace().map(mot_nu).collect();
    if en {
        let personne = w.iter().any(|x| matches!(x.as_str(), "illustrator" | "artist" | "author" | "writer" | "painter" | "singer" | "chef" | "teacher" | "doctor"));
        return if personne { "They".into() } else { "It".into() };
    }
    let premier = g.split_whitespace().next().map(|x| x.to_lowercase()).unwrap_or_default();
    let d = w.first().cloned().unwrap_or_default();
    let fem = match d.as_str() {
        "la" | "une" | "ma" | "ta" | "sa" | "cette" => true,
        "le" | "un" | "mon" | "ton" | "son" | "ce" | "cet" => false,
        _ => {
            let nom = if premier.starts_with("l'") || premier.starts_with("l’") { d.clone() } else { w.get(1).cloned().unwrap_or(d.clone()) };
            ["rie", "ion", "te", "ure", "ance", "ence", "ette", "elle", "ine", "ade", "ise", "que", "trice", "euse", "ee", "ie", "ude", "aine", "ere", "ille", "esse", "ive", "ole"].iter().any(|s| nom.ends_with(s)) && !["musee", "lycee", "theatre", "groupe", "service", "commerce", "magasin", "restaurant", "atelier"].contains(&nom.as_str())
        }
    };
    if fem { "Elle".into() } else { "Il".into() }
}

/// « ouverte depuis 1998 » → « Elle est ouverte depuis 1998. » ; « qui fait du pain » → « Elle fait du pain. ».
fn fragment_en_phrase(f: &str, pron: &str, en: bool) -> String {
    let f = f.trim();
    let n0 = mot_nu(f.split_whitespace().next().unwrap_or(""));
    let reste = f.splitn(2, ' ').nth(1).unwrap_or("");
    let s = if en {
        match n0.as_str() {
            "who" | "which" | "that" => format!("{pron} {reste}"),
            "with" | "and" => format!("{pron} {} {}", if pron == "They" { "have" } else { "has" }, if n0 == "with" { reste } else { reste }),
            _ if n0.ends_with("ed") || n0.ends_with("en") => format!("{pron} {} {f}", if pron == "They" { "were" } else { "was" }),
            "a" | "an" | "the" | "located" | "in" | "on" | "at" | "near" | "open" | "available" | "made" => format!("{pron} {} {f}", if pron == "They" { "are" } else { "is" }),
            _ => format!("{pron} {} {f}", if pron == "They" { "are" } else { "is" }),
        }
    } else {
        match n0.as_str() {
            "qui" => format!("{pron} {reste}"),
            "dont" => format!("{} {reste}", if pron == "Elle" { "Sa particularité :" } else { "Sa particularité :" }),
            "avec" => format!("{pron} a {reste}"),
            "et" => format!("{pron} {reste}"),
            _ => format!("{pron} est {f}"),
        }
    };
    finir(&s)
}


fn politesses(en: bool, vous: bool, sorte: Sorte, qualif: &str) -> Vec<String> {
    let v: Vec<&str> = match (en, vous, sorte) {
        (false, true, Sorte::Message) => match qualif {
            "reclamation" | "relance" => vec!["Je vous remercie de traiter ma demande rapidement.", "Je reste à votre disposition pour tout renseignement complémentaire."],
            "excuse" | "excuses" => vec!["Je vous prie d'accepter mes excuses.", "Je reste à votre disposition si besoin."],
            "motivation" | "candidature" => vec!["Je serais ravi de vous rencontrer lors d'un entretien.", "Je vous remercie de l'attention portée à ma candidature."],
            "absence" => vec!["Je répondrai à votre message dès mon retour.", "Merci de votre compréhension."],
            "demission" => vec!["Je reste à votre disposition pour convenir des modalités de mon préavis.", "Je vous remercie pour ces années de collaboration."],
            _ => vec!["Merci d'avance pour votre retour.", "Je reste à votre disposition si besoin."],
        },
        (false, false, Sorte::Message) => vec!["Merci d'avance !", "À très vite."],
        (true, true, Sorte::Message) => match qualif {
            "complaint" => vec!["I look forward to your prompt reply.", "Thank you for looking into this matter."],
            "apology" => vec!["Thank you for your understanding.", "Please let me know if there is anything else I can do."],
            "resignation" => vec!["I will do my best to ensure a smooth handover.", "Thank you for the opportunities I have had here."],
            _ => vec!["Thank you in advance for your reply.", "Please let me know if you have any questions."],
        },
        (true, false, Sorte::Message) => vec!["Thanks a lot!", "Talk soon."],
        (false, _, Sorte::Invitation) => vec!["Nous comptons sur votre présence.", "Merci de nous confirmer votre venue."],
        (true, _, Sorte::Invitation) => vec!["We hope to see you there.", "Please let us know if you can come."],
        (false, _, Sorte::Annonce) => vec!["Contactez-moi pour plus d'informations.", "Réponse rapide assurée."],
        (true, _, Sorte::Annonce) => vec!["Contact me for more details.", "Quick reply guaranteed."],
        (false, _, Sorte::Publication) => vec!["Nous vous attendons nombreux.", "Partagez autour de vous."],
        (true, _, Sorte::Publication) => vec!["We look forward to seeing you.", "Share the news with your friends."],
        (false, _, _) => vec![],
        (true, _, _) => vec![],
    };
    v.into_iter().map(String::from).collect()
}

/// Des phrases générales sur un sujet, pour atteindre le nombre de phrases ou de vers demandé.
fn phrases_sur(sujet: &str, en: bool, sorte: Sorte) -> Vec<String> {
    let s = if sujet.is_empty() { if en { "it".to_string() } else { "cela".to_string() } } else { sujet.to_string() };
    let sm = majuscule(&s);
    let v: Vec<String> = match (en, sorte) {
        (false, Sorte::Poeme) => vec![
            format!("Voici {} qui revient sans bruit,", minuscule_initiale(&s)), "Le ciel change de couleur,".into(), "Le monde se fait plus calme,".into(), "Chacun rentre chez soi le cœur léger.".into(), "Le temps semble ralentir,".into(), "Puis la nuit tombe doucement.".into(),
        ],
        (true, Sorte::Poeme) => vec![
            format!("Here comes {} once again,", minuscule_initiale(&s)), "Our sky turns a softer shade,".into(), "Our world grows calm and slow,".into(), "We all head home with lighter hearts.".into(), "Time itself seems to rest,".into(), "Then night falls, quiet and kind.".into(),
        ],
        (false, Sorte::Histoire) => vec![
            format!("Tout a commencé par {}.", minuscule_initiale(&s)), "Ce matin-là, le temps était calme.".into(), "Personne ne s'attendait à ce qui allait suivre.".into(), "Peu à peu, tout a pris un autre sens.".into(), "À la fin de la journée, chacun est rentré content.".into(), "On en parle encore aujourd'hui.".into(),
        ],
        (true, Sorte::Histoire) => vec![
            format!("It all began with {}.", minuscule_initiale(&s)), "That morning was calm and grey.".into(), "Nobody expected what would happen next.".into(), "Little by little, everything changed.".into(), "By evening, everyone went home smiling.".into(), "People still talk about it today.".into(),
        ],
        // Pas de phrases générales sur le sujet : ce serait du remplissage (cap de Tony, 03/12).
        (_, _) => { let _ = &sm; vec![] }
    };
    v
}

/// Des éléments de liste généraux quand la demande ne les donne pas (« 5 conseils pour bien dormir »).
fn items_generaux(sujet: &str, nom: &str, en: bool, n: usize) -> Vec<String> {
    let s = sujet.trim();
    let etapes = matches!(nom, "etape" | "etapes" | "step" | "steps" | "point" | "points");
    let questions = matches!(nom, "question" | "questions");
    let raisons = matches!(nom, "raison" | "raisons" | "reason" | "reasons");
    let v: Vec<String> = if en {
        if etapes {
            vec![]
        } else if questions {
            vec![format!("What should I know first about {s}?"), "What does a typical day look like?".into(), "What are the main challenges?".into(), "How is success measured?".into(), "What are the next steps?".into(), "Who can I ask for help?".into()]
        } else if raisons {
            vec![]
        } else {
            vec![]
        }
    } else if etapes {
        vec![]
    } else if questions {
        vec![format!("Que faut-il savoir d'abord sur {s} ?"), "À quoi ressemble une journée type ?".into(), "Quelles sont les principales difficultés ?".into(), "Comment le succès est-il mesuré ?".into(), "Quelles sont les prochaines étapes ?".into(), "Qui peut m'aider en cas de besoin ?".into()]
    } else if raisons {
        vec![]
    } else {
        vec![]
    };
    v.into_iter().take(n.max(1)).collect()
}

/// Les éléments d'une énumération donnée (« budget, ravalement de façade, ascenseur et questions diverses »).
fn enumeration(t: &str) -> Vec<String> {
    let t = t.trim().trim_end_matches('.').trim();
    let t = t.trim_start_matches('(').trim_end_matches(')');
    let mut v: Vec<String> = vec![];
    let mut prof = 0;
    let mut cours = String::new();
    let cs: Vec<char> = t.chars().collect();
    for (k, &ch) in cs.iter().enumerate() {
        match ch {
            '(' | '«' => prof += 1,
            ')' | '»' => prof -= 1,
            _ => {}
        }
        // « 50,000 », « 1,5 » : la virgule entre deux chiffres ne sépare pas.
        let entre_chiffres = ch == ',' && k > 0 && cs[k - 1].is_ascii_digit() && cs.get(k + 1).is_some_and(|c| c.is_ascii_digit());
        if prof == 0 && matches!(ch, ',' | ';') && !entre_chiffres {
            v.push(std::mem::take(&mut cours));
        } else {
            cours.push(ch);
        }
    }
    v.push(cours);
    let mut r: Vec<String> = vec![];
    let n = v.len();
    for (i, x) in v.into_iter().enumerate() {
        let x = x.trim().to_string();
        if i + 1 == n {
            let b = format!(" {x} ");
            if let Some(p) = [" et ", " and ", " puis ", " then "].iter().filter_map(|s| b.find(s)).min() {
                let (a, c) = b.split_at(p);
                let c = c.trim_start().splitn(2, ' ').nth(1).unwrap_or("");
                if !a.trim().is_empty() {
                    r.push(a.trim().to_string());
                }
                if !c.trim().is_empty() {
                    r.push(c.trim().to_string());
                }
                continue;
            }
        }
        let x = x.trim_start_matches("et ").trim_start_matches("and ").trim().to_string();
        if !x.is_empty() {
            r.push(x);
        }
    }
    r.into_iter().map(|x| majuscule(&x)).collect()
}

/// Écrit le texte demandé ; `None` seulement si ce n'est pas une demande d'écrit.
pub fn ecrire(demande: &str) -> Option<String> {
    if !demande_d_ecriture(demande) {
        return None;
    }
    if let Some(t) = scene::ecrire_scene(demande) {
        return Some(t);
    }
    let en = crate::outils::anglais(demande) || anglais_simple(demande);
    let c = lire_consignes(demande);
    let (principale, autres) = nettoyer(demande, &c);
    let (sorte, k, qualif, l) = match trouver_sorte(&principale) {
        Some(x) => x,
        None => {
            let s = if c.items.is_some() || c.liste { Sorte::Liste } else { Sorte::Texte };
            // Après le verbe (et « moi »), le reste.
            let w: Vec<&str> = principale.split_whitespace().collect();
            let mut k = 1;
            while k < w.len() && matches!(mot_nu(w[k]).as_str(), "moi" | "me" | "nous" | "us") {
                k += 1;
            }
            (s, k, String::new(), 0)
        }
    };
    let w: Vec<&str> = principale.split_whitespace().collect();
    let tete_mots: Vec<&str> = w[..k.min(w.len())].to_vec();
    let reste = w[(k + l).min(w.len())..].join(" ");
    let mut plan = Plan { en, sorte, qualif: qualif.clone(), dest: None, vous: true, contenu: vec![], optionnelles: vec![], items: vec![], titre: None, signature: None, sujet: String::new(), objet: None };
    let _ = tete_mots;
    remplir(&mut plan, &reste, &autres, &c, demande, &w, k);
    Some(mettre_en_forme(&plan, &c, demande))
}

/// L'action de la réponse : un courriel reste « ecrire.email », une lettre « ecrire.lettre » (les tâches de
/// l'appli et du banc les reconnaissent), le reste « ecrire.texte ».
pub fn action(demande: &str) -> &'static str {
    match trouver_sorte(demande) {
        Some((Sorte::Message, k, _, _)) => {
            let w: Vec<String> = demande.split_whitespace().map(mot_nu).collect();
            match w.get(k).map(String::as_str) {
                Some("lettre" | "letter") => "ecrire.lettre",
                Some("courriel" | "mail" | "e-mail" | "email") => "ecrire.email",
                _ => "ecrire.message",
            }
        }
        _ => "ecrire.texte",
    }
}

/// Le texte d'un autre outil convient-il déjà ? Un écrit (pas une question, pas un modèle à trous), qui reprend les
/// noms et les nombres de la demande et respecte ses consignes de forme.
pub fn convient(demande: &str, action: &str, texte: &str) -> bool {
    // admin.* (compte rendu, fiche de paie, mise en demeure…) : des outils dédiés, gardés comme les autres (04/12, jojo).
    let ecrit = action.starts_with("ecrire.") || action.starts_with("courriel.");
    // La réponse d'un outil dédié (JEPA document, liste relevée, extraction…) est gardée ; seuls le code, le calcul et les
    // questions (« quel modèle ? », « précise ») cèdent la place à l'écrit.
    if !ecrit {
        return !texte.trim().is_empty() && !texte.contains('[') && !(action.starts_with("code") || action.starts_with("calcul") || action.starts_with("pourcentage") || action.starts_with("conversion") || action.starts_with("question.") || action.starts_with("traduction.") || action == "aucune" || action.starts_with("texte.question"));
    }
    if !ecrit || matches!(action, "ecrire.choisir_modele" | "ecrire.compter_mots" | "ecrire.traduire" | "ecrire.resumer" | "ecrire.compter") || texte.contains('[') || texte.contains("à compléter") || texte.contains("to complete") || texte.trim().is_empty() {
        return false;
    }
    let c = lire_consignes(demande);
    let m = compter_mots(texte);
    if c.max.is_some_and(|x| m > x) || c.min.is_some_and(|x| m < x) || c.phrases.is_some_and(|n| compter_phrases(texte) != n) || c.interdits.iter().any(|w| contient_mot(texte, w)) {
        return false;
    }
    if c.items.is_some_and(|n| texte.lines().filter(|l| l.trim_start().starts_with("- ") || l.trim_start().starts_with(|c: char| c.is_ascii_digit())).count() != n) {
        return false;
    }
    // Chaque nom propre et chaque nombre de la demande (hors consignes) se retrouve dans le texte.
    let (principale, autres) = nettoyer(demande, &c);
    let tout = std::iter::once(principale).chain(autres).collect::<Vec<_>>().join(" ");
    let t = nu(texte);
    tout.split_whitespace().skip(1).all(|w| {
        let x = w.trim_matches(|c: char| !c.is_alphanumeric());
        let important = x.chars().next().is_some_and(|c| c.is_uppercase() || c.is_ascii_digit()) && x.len() > 1;
        !important || t.contains(&nu(x))
    })
}

fn anglais_simple(d: &str) -> bool {
    let premier = mot_nu(d.split_whitespace().next().unwrap_or(""));
    matches!(premier.as_str(), "write" | "draft" | "give" | "suggest" | "list" | "describe" | "explain" | "create" | "make" | "tell" | "provide" | "come" | "produce" | "name")
}

/// Le reste après la tête : destinataire, but, sujet, détails.
fn remplir(p: &mut Plan, reste: &str, autres: &[String], c: &Consignes, demande: &str, tete: &[&str], k: usize) {
    let en = p.en;
    let mut reste = reste.trim().trim_start_matches(',').trim().to_string();
    // L'adjectif du genre (« un message court pour… », « un post bref », « a short note ») n'est pas le sujet.
    loop {
        let premier = mot_nu(reste.split_whitespace().next().unwrap_or(""));
        if matches!(premier.as_str(), "court" | "courte" | "courts" | "courtes" | "bref" | "breve" | "simple" | "sympa" | "chaleureux" | "chaleureuse" | "formel" | "formelle" | "poli" | "polie" | "professionnel" | "professionnelle" | "amical" | "amicale" | "short" | "brief" | "quick" | "friendly" | "formal" | "polite" | "professional" | "warm")
            && reste.split_whitespace().count() > 1
        {
            reste = reste.splitn(2, ' ').nth(1).unwrap_or("").trim_start_matches(',').trim().to_string();
        } else {
            break;
        }
    }
    // « as 3 bullet points », « in exactly 4 bullet points », « en 3 puces » restés devant le sujet.
    {
        let w: Vec<&str> = reste.split_whitespace().collect();
        let nw: Vec<String> = w.iter().map(|x| mot_nu(x)).collect();
        let mut i = 0;
        if nw.first().is_some_and(|x| matches!(x.as_str(), "as" | "in" | "en" | "sous")) {
            i = 1;
            if nw.get(i).is_some_and(|x| matches!(x.as_str(), "exactly" | "exactement" | "forme")) {
                i += 1;
            }
            if nw.get(i).is_some_and(|x| matches!(x.as_str(), "de" | "d" | "a" | "an")) {
                i += 1;
            }
            if nw.get(i).is_some_and(|x| nombre(x).is_some()) {
                i += 1;
            }
            let unite = |x: &str| matches!(x, "bullet" | "bullets" | "puce" | "puces" | "point" | "points" | "list" | "liste" | "lines" | "lignes" | "items" | "phrases" | "sentences");
            if nw.get(i).is_some_and(|x| unite(x)) {
                i += 1;
                if nw.get(i).is_some_and(|x| matches!(x.as_str(), "points" | "point" | "list")) {
                    i += 1;
                }
                if nw.get(i).is_some_and(|x| matches!(x.as_str(), "for" | "pour" | "about" | "sur" | "of" | "de" | "du" | "des")) {
                    i += 1;
                }
                reste = w[i..].join(" ");
            }
        }
    }
    // Le canal n'est pas le contenu (« annoncer sur les réseaux la fermeture… », « on social media »).
    for x in [" sur les réseaux sociaux", " sur les réseaux", " sur Facebook", " sur Instagram", " sur LinkedIn", " on social media", " on Facebook", " on Instagram", " on LinkedIn"] {
        reste = reste.replace(x, "");
    }
    // Les détails après « : » (« … Dométik : mon aspirateur… »).
    let mut details: Vec<String> = vec![];
    if let Some(i) = reste.find(" : ").or_else(|| reste.find(": ")) {
        let d = reste[i..].trim_start_matches([' ', ':']).trim().to_string();
        reste = reste[..i].trim().to_string();
        details.push(d);
    }
    let verbe0 = tete.first().map(|x| mot_nu(x)).unwrap_or_default();
    let mut rest_txt = reste.clone();
    // Le destinataire : « à … », « au … », « aux … », « to … » (pas « to + verbe »).
    let mut dest: Option<Destinataire> = None;
    // L'expéditeur nommé (« from Bluebird Airlines to a passenger… », « de la part de la mairie ») : il signe.
    for m in ["from ", "de la part de ", "au nom de ", "on behalf of "] {
        if rest_txt.to_lowercase().starts_with(m) {
            let r = rest_txt[m.len()..].to_string();
            let coupe = [" to ", " à ", " aux ", " au ", " pour ", " for ", ", "].iter().filter_map(|s| r.find(s).map(|i| (i, *s))).min();
            let (exp, suite) = match coupe {
                Some((i, s)) => (r[..i].to_string(), r[i + if s == ", " { 2 } else { 1 }..].to_string()),
                None => (r.clone(), String::new()),
            };
            p.signature = Some(majuscule(exp.trim().trim_start_matches("the ").trim_start_matches("la ").trim_start_matches("le ")));
            rest_txt = suite.trim().to_string();
            break;
        }
    }
    // Le destinataire : « à … », « au … », « aux … », « to … » (pas « to + verbe »), « pour Julien », « pour mes voisins ».
    let premier = mot_nu(rest_txt.split_whitespace().next().unwrap_or(""));
    let est_message = matches!(p.sorte, Sorte::Message | Sorte::Invitation);
    let personne_apres_to = |t: &str| {
        let n = mot_nu(t.split_whitespace().nth(1).unwrap_or(""));
        matches!(n.as_str(), "my" | "our" | "the" | "a" | "an" | "his" | "her" | "mr" | "mrs" | "ms" | "dr" | "all" | "everyone" | "customers" | "colleagues" | "staff") || t.split_whitespace().nth(1).is_some_and(|x| x.chars().next().is_some_and(char::is_uppercase))
    };
    let second = rest_txt.split_whitespace().nth(1).unwrap_or("");
    let pour_quelqu_un = premier == "pour" && est_message && !est_infinitif(second) && (matches!(mot_nu(second).as_str(), "mes" | "nos" | "mon" | "ma" | "ton" | "ta" | "tes" | "notre" | "tous" | "toute" | "toutes") || second.chars().next().is_some_and(char::is_uppercase));
    let lien_dest = if en { matches!(premier.as_str(), "to" | "for") && personne_apres_to(&rest_txt) && (est_message || premier == "to") } else { matches!(premier.as_str(), "a" | "au" | "aux") && est_message || pour_quelqu_un };
    let invitation_a_un_evenement = p.sorte == Sorte::Invitation && (if en { !matches!(mot_nu(second).as_str(), "my" | "our" | "all" | "everyone" | "colleagues" | "staff" | "friends" | "neighbours" | "neighbors") && !second.chars().next().is_some_and(char::is_uppercase) } else { premier != "pour" && !matches!(mot_nu(second).as_str(), "mes" | "nos" | "mon" | "ma" | "tous") && !second.chars().next().is_some_and(char::is_uppercase) });
    let mut apres_dest: Vec<String> = vec![];
    if lien_dest && !invitation_a_un_evenement {
        let sans_lien = rest_txt.splitn(2, ' ').nth(1).unwrap_or("").to_string();
        let fins: &[&str] = if en {
            &["to", "asking", "inviting", "thanking", "telling", "about", "regarding", "saying", "declining", "suggesting", "offering", "letting", "reminding", "congratulating", "apologising", "apologizing", "confirming", "explaining", "requesting", "informing", "announcing", "welcoming", "wishing", "for", "that", "explaining", "with", "who", "whose"]
        } else {
            &["pour", "afin", "au", "qui", "dont", "concernant", "en", "car", "parce", "que", "lui", "leur", "avec", "suite", "après", "a"]
        };
        let mut coupe: Option<(String, String, String)> = None;
        let mots_sl: Vec<&str> = sans_lien.split_whitespace().collect();
        for (pos, x) in mots_sl.iter().enumerate() {
            let n = nu(x);
            let n = n.trim_matches(|c: char| !c.is_alphanumeric());
            if pos == 0 || !fins.contains(&n) {
                continue;
            }
            // « to Mr. Patel » : « to » suivi d'un verbe seulement ; « au sujet » seulement ; « à » + un groupe nominal.
            let suiv = mots_sl.get(pos + 1).copied().unwrap_or("");
            if en && n == "to" && personne_apres_to(&format!("to {suiv}")) && !matches!(p.sorte, Sorte::Invitation) {
                continue;
            }
            if en && n == "for" && !matches!(p.sorte, Sorte::Message) {
                continue;
            }
            if !en && n == "au" && !mot_nu(suiv).starts_with("sujet") && p.sorte != Sorte::Invitation {
                continue;
            }
            if !en && n == "a" && !(x.to_lowercase() == "à" && (DETERMINANTS.contains(&mot_nu(suiv).as_str()) || nu(suiv).starts_with("l'"))) {
                continue;
            }
            if !en && n == "en" && !(mot_nu(suiv).ends_with("ant") || suiv.starts_with("lui") || suiv.starts_with("leur")) {
                continue;
            }
            if !en && n == "que" {
                continue;
            }
            let idx = mots_sl.iter().take(pos).map(|y| y.len() + 1).sum::<usize>();
            let (a, b) = sans_lien.split_at(idx.min(sans_lien.len()));
            coupe = Some((a.trim().to_string(), n.to_string(), b.trim().to_string()));
            break;
        }
        let (dtexte, suite_txt) = match coupe {
            Some((a, _, b)) => (a, b),
            None => (sans_lien.clone(), String::new()),
        };
        let dtexte = dtexte.trim_end_matches(',').trim().to_string();
        let mut d = lire_destinataire(&dtexte, en);
        if premier == "au" {
            d.texte = format!("le {}", d.texte);
        } else if premier == "aux" {
            d.texte = format!("les {}", d.texte);
            d.pluriel = true;
        }
        let vous_d = d.vouvoie();
        dest = Some(d);
        rest_txt = suite_txt;
        // « … qui rejoint le service comptabilité », « dont la commande a été livrée en retard », « whose flight was
        // cancelled » : une phrase sur le destinataire.
        let rl = nu(&rest_txt);
        let fin_prop = |t: &str| -> (String, String) {
            for s in [" pour ", " afin ", ", en ", " en lui ", ", to ", " to ask", ", asking", ", offering", ", en "] {
                if let Some(i) = t.find(s) {
                    return (t[..i].to_string(), t[i..].trim_start_matches(',').trim().to_string());
                }
            }
            (t.to_string(), String::new())
        };
        if rl.starts_with("qui ") || rl.starts_with("dont ") || rl.starts_with("who ") || rl.starts_with("whose ") {
            let (prop, suite) = fin_prop(&rest_txt);
            let ph = proposition_du_destinataire(&prop, en, vous_d);
            if !ph.is_empty() {
                apres_dest.push(ph);
            }
            rest_txt = suite;
        }
    }
    // Pas de « à … » : un destinataire peut être l'objet du but (« pour remercier ma collègue Inès »).
    if dest.is_none() && matches!(p.sorte, Sorte::Message | Sorte::Texte | Sorte::Invitation) {
        if let Some(d) = destinataire_du_but(&rest_txt, en) {
            dest = Some(d);
        }
    }
    let vous = dest.as_ref().is_none_or(|d| d.vouvoie());
    p.vous = vous;
    p.dest = dest.clone();
    let rest_txt = rest_txt.trim().trim_start_matches(',').trim().to_string();
    let rn = jetons(&rest_txt);
    let r0 = rn.first().cloned().unwrap_or_default();
    // Le but (« pour … », « afin de … », « to … », « asking … ») ou le sujet (« sur … », « about … », « de … »).
    let (lien, corps) = {
        let mut it = rest_txt.splitn(2, ' ');
        let a = it.next().unwrap_or("").to_string();
        (a, it.next().unwrap_or("").to_string())
    };
    let lien_n = mot_nu(&lien);
    let message = matches!(p.sorte, Sorte::Message);
    let det_en = |x: &str| matches!(mot_nu(x).as_str(), "a" | "an" | "the" | "my" | "our" | "this" | "that" | "his" | "her" | "their" | "some" | "your" | "its");
    let corps1 = corps.split_whitespace().next().unwrap_or("");
    const NOMS_ING: &[&str] = &["morning", "evening", "building", "meeting", "wedding", "clothing", "something", "nothing", "everything", "king", "spring", "ring", "thing", "string", "wing", "parking", "booking", "painting", "training", "spending", "ceiling", "outing", "opening", "closing", "reading", "cooking", "hiking", "camping", "housewarming", "sing", "bring"];
    let corps_sans_pronom = { let c0 = corps.trim_start_matches("de ").trim_start_matches("d'"); let mut it = c0.split_whitespace(); let a = it.next().unwrap_or(""); if matches!(nu(a).as_str(), "la" | "le" | "l'") && it.next().is_some_and(|b| est_infinitif(&mot_nu(b))) { c0.splitn(2, ' ').nth(1).unwrap_or("").to_string() } else { c0.to_string() } };
    let but_fr = (lien_n == "pour" || lien_n == "afin") && est_infinitif(corps_sans_pronom.split_whitespace().next().unwrap_or(""));
    let but_en = en && (lien_n == "to" && !det_en(corps1) && !corps1.chars().next().is_some_and(char::is_uppercase) || r0.ends_with("ing") && r0.len() > 4 && !NOMS_ING.contains(&r0.as_str()));
    let q = p.qualif.clone();
    let excuse = matches!(q.as_str(), "excuse" | "excuses" | "apology");
    let merci = matches!(q.as_str(), "remerciement" | "thank-you");
    let candidature = matches!(q.as_str(), "motivation" | "candidature");
    let pour_quoi = matches!(lien_n.as_str(), "pour" | "for" | "de" | "d" | "about" | "concernant" | "regarding");
    let possessifs = |x: &str| vers_destinataire(x, en, vous, dest.as_ref().is_some_and(|d| !d.pluriel && !d.organisme));
    if message && pour_quoi && (excuse || merci || candidature) && !corps.is_empty() {
        // « pour avoir oublié son anniversaire », « for missing his concert », « pour un poste de vendeur ».
        let x = possessifs(&corps);
        let pr = if vous { "vous" } else { "te" };
        let s = match (en, excuse, merci) {
            (false, true, _) => format!("Je {pr} présente mes excuses pour {x}"),
            (true, true, _) => format!("I sincerely apologise for {x}"),
            (false, _, true) => format!("Je {pr} remercie pour {x}"),
            (true, _, true) => format!("Thank you so much for {x}"),
            (false, _, _) => format!("Je souhaite vous proposer ma candidature pour {x}"),
            (true, _, _) => format!("I am writing to apply for {x}"),
        };
        p.contenu.push(finir(&s.replace(" pour pour ", " pour ").replace(" for for ", " for ")));
        p.qualif = format!("{q}*");
        p.sujet = corps.clone();
    } else {
        match p.sorte {
            Sorte::Message | Sorte::Texte | Sorte::Invitation | Sorte::Publication | Sorte::CompteRendu if but_fr || but_en => {
                let but = if en { if lien_n == "to" { corps.clone() } else { rest_txt.clone() } } else { corps.trim_start_matches("de ").trim_start_matches("d'").to_string() };
                // « pour présenter X, ouverte…, qui… » : présenter / décrire → le groupe et ses appositions.
                let vb = mot_nu(but.split_whitespace().next().unwrap_or(""));
                let presentatif = matches!(vb.as_str(), "presenter" | "decrire" | "describe" | "describing" | "present" | "presenting" | "introduce" | "introducing");
                if presentatif && !message {
                    let objet = but.splitn(2, ' ').nth(1).unwrap_or("").to_string();
                    let (g, ph) = decrire(&objet, en);
                    p.sujet = g.clone();
                    p.contenu.push(if en { finir(&format!("Let us introduce {g}")) } else { finir(&format!("Nous vous présentons {g}")) });
                    p.contenu.extend(ph);
                } else if message || dest.is_some() && !matches!(p.sorte, Sorte::Publication) {
                    p.contenu.push(phrase_de_but(&but, en, vous, dest.as_ref(), true));
                    p.sujet = but.clone();
                } else {
                    let nous = !matches!(p.sorte, Sorte::Texte);
                    p.contenu.push(but_sans_destinataire(&but, en, nous));
                    p.sujet = but.clone();
                }
                if p.sujet.is_empty() {
                    p.sujet = but;
                }
            }
            Sorte::Annonce => {
                annonce(p, &rest_txt, &lien_n, &corps, en);
            }
            Sorte::Liste => {
                liste(p, &rest_txt, &details, c, en, &verbe0);
                details.clear();
            }
            Sorte::Slogan => {
                slogan(p, &rest_txt, c, en, demande);
            }
            Sorte::Invitation => {
                // « à un barbecue chez moi dimanche midi », « to a board game night at my place on Saturday at 7 pm ».
                let ev = if matches!(lien_n.as_str(), "a" | "au" | "aux" | "to" | "for" | "pour") { corps.clone() } else { rest_txt.clone() };
                let ev = match lien_n.as_str() {
                    "au" => format!("au {ev}"),
                    "aux" => format!("aux {ev}"),
                    "pour" => format!("pour {ev}"),
                    _ => if en { format!("to {ev}") } else { format!("à {ev}") },
                };
                p.sujet = ev.clone();
                p.contenu.push(if en { finir(&format!("You are warmly invited {ev}")) } else if vous { finir(&format!("Nous avons le plaisir de vous inviter {ev}")) } else { finir(&format!("Je t'invite {ev}")) });
            }
            Sorte::Publication => {
                // « pour une association de quartier qui cherche des bénévoles… », « for the city library announcing… ».
                let s = publication(&rest_txt, &lien_n, &corps, en);
                p.sujet = corps.clone();
                if !s.is_empty() {
                    p.contenu.push(s);
                }
            }
            Sorte::CompteRendu => {
                let sujet = match lien_n.as_str() {
                    "du" => format!("le {corps}"),
                    "des" => format!("les {corps}"),
                    "de" | "d" | "of" | "sur" | "on" | "about" => corps.clone(),
                    _ => rest_txt.clone(),
                };
                let sujet = sujet.trim().to_string();
                p.sujet = sujet.clone();
                if !sujet.is_empty() {
                    p.contenu.push(if en { finir(&format!("Here is a summary of {sujet}")) } else { finir(&format!("Voici le compte rendu {}", de_devant(&sujet))) });
                }
                // Les points (après « : ») : des éléments si une liste est demandée, sinon une phrase chacun.
                for d in details.drain(..) {
                    let e = enumeration(&d);
                    if c.liste || c.items.is_some() {
                        p.items.extend(if e.len() >= 2 { e } else { details_en_phrases(&d) });
                    } else if e.len() >= 2 {
                        p.contenu.extend(e.iter().map(|x| finir(x)));
                    } else {
                        p.contenu.extend(details_en_phrases(&d));
                    }
                }
            }
            Sorte::Message => {}
            _ => {
                // Un sujet : « sur l'automne », « about a lost key », « de l'assemblée générale », ou l'objet du verbe.
                let sujet = if matches!(lien_n.as_str(), "sur" | "about" | "de" | "du" | "des" | "d" | "of" | "pour" | "for" | "on") { if lien_n == "du" { format!("le {corps}") } else if lien_n == "des" { format!("les {corps}") } else { corps.clone() } } else { rest_txt.clone() };
                let sujet = sujet.trim().to_string();
                let (g, ph) = decrire(&sujet, en);
                p.sujet = g.clone();
                match p.sorte {
                    Sorte::Poeme | Sorte::Histoire => {}
                    _ => {
                        if !g.is_empty() {
                            let raconte = matches!(verbe0.as_str(), "raconte" | "raconte-moi" | "racontez");
                            let produit = est_produit(demande);
                            let s = if en {
                                if produit { format!("Discover {g}") } else if matches!(verbe0.as_str(), "describe") { format!("Picture {g}") } else { format!("Here is {g}") }
                            } else if raconte {
                                format!("Voici le récit {}", de_devant(&g))
                            } else if produit {
                                format!("Découvrez {g}")
                            } else {
                                format!("Voici {g}")
                            };
                            p.contenu.push(finir(&s));
                        }
                        p.contenu.extend(ph);
                    }
                }
            }
        }
    }
    // La phrase sur le destinataire (« Vous rejoignez le service… ») vient juste après la phrase principale.
    for (k, ph) in apres_dest.into_iter().enumerate() {
        let i = (1 + k).min(p.contenu.len());
        p.contenu.insert(i, ph);
    }
    // Les détails (après « : ») et les autres phrases de la demande.
    for d in &details {
        let e = enumeration(d);
        if (c.liste || c.items.is_some()) && e.len() >= 2 && p.items.is_empty() {
            p.items = e;
            continue;
        }
        for ph in details_en_phrases(d) {
            p.contenu.push(vers_destinataire(&ph, en, vous, false));
        }
    }
    for a in autres {
        let s = imperatif_en_je(a, en, vous);
        let s = finir(&s);
        if !s.is_empty() {
            p.contenu.push(s);
        }
    }
    let _ = k;
    // Qualificatif sans but (« courriel de réclamation au service client : … »).
    if message && !p.qualif.ends_with('*') {
        let ouverture: Option<String> = match (en, p.qualif.as_str()) {
            (false, "reclamation") => Some(if matches!(lien_n.as_str(), "au" | "concernant" | "sur" | "pour") && !corps.is_empty() && !but_fr {
                let sujet = rest_txt.trim_start_matches("au sujet de ").trim_start_matches("au sujet d'").trim_start_matches("concernant ").trim_start_matches("sur ").trim_start_matches("pour ").to_string();
                format!("Je souhaite formuler une réclamation au sujet {}.", de_devant(&sujet).trim_end_matches('.'))
            } else {
                "Je souhaite formuler une réclamation.".into()
            }),
            (false, "relance") => Some(if matches!(lien_n.as_str(), "pour" | "concernant" | "au") && !corps.is_empty() && !but_fr {
                let sujet = rest_txt.trim_start_matches("au sujet de ").trim_start_matches("concernant ").trim_start_matches("pour ").to_string();
                format!("Je me permets de vous relancer au sujet {}.", de_devant(&sujet).trim_end_matches('.'))
            } else {
                "Je me permets de vous relancer.".into()
            }),
            (false, "excuse" | "excuses") => Some(if vous { "Je tiens à vous présenter mes excuses.".into() } else { "Je tiens à m'excuser.".into() }),
            (false, "remerciement") => Some(if vous { "Je tiens à vous remercier.".into() } else { "Je tiens à te remercier.".into() }),
            (false, "motivation" | "candidature") => Some("Je souhaite vous proposer ma candidature.".into()),
            (false, "bienvenue") => Some("Bienvenue parmi nous !".into()),
            (false, "absence") => Some("Merci pour votre message.".into()),
            (false, "resiliation") => Some("Par la présente, je vous informe de ma décision de résilier mon contrat.".into()),
            (false, "demission") => Some("Par la présente, je vous informe de ma décision de démissionner de mon poste.".into()),
            (true, "resignation") => Some("I am writing to formally resign from my position.".into()),
            (true, "complaint") => Some(if matches!(lien_n.as_str(), "about" | "regarding" | "concerning") && !corps.is_empty() { format!("I am writing to complain about {}.", corps.trim_end_matches('.')) } else { "I am writing to make a complaint.".into() }),
            (true, "apology") => Some("I would like to apologise.".into()),
            (true, "thank-you") => Some("I just wanted to say thank you.".into()),
            (true, "welcome") => Some("Welcome aboard!".into()),
            (true, "motivation") => Some("I am writing to apply for this position.".into()),
            _ => None,
        };
        if let Some(o) = ouverture {
            // La résiliation reprend le contrat de la demande (« de mon abonnement … »).
            let o = if p.qualif == "resiliation" && !reste.is_empty() && matches!(lien_n.as_str(), "de" | "du" | "d") {
                let objet = if lien_n == "du" { format!("le {corps}") } else { corps.clone() };
                finir(&format!("Par la présente, je souhaite résilier {objet}"))
            } else {
                o
            };
            p.contenu.insert(0, o);
        } else if p.contenu.is_empty() && !rest_txt.is_empty() {
            // « Écris un courriel à Mme Benali au sujet de … » / « about … ».
            let sujet = rest_txt.trim_start_matches("au sujet de ").trim_start_matches("au sujet d'").trim_start_matches("concernant ").trim_start_matches("about ").trim_start_matches("regarding ").trim_start_matches("pour ").trim_start_matches("for ").to_string();
            p.contenu.insert(0, if en { finir(&format!("I am writing about {sujet}")) } else { finir(&format!("Je {} écris au sujet {}", if vous { "vous" } else { "t'" }, de_devant(&sujet)).replace("Je t' écris", "Je t'écris")) });
        }
    }
    if p.contenu.is_empty() && p.items.is_empty() && !matches!(p.sorte, Sorte::Poeme | Sorte::Histoire | Sorte::Slogan) {
        let s = rest_txt.trim();
        if !s.is_empty() {
            let (g, ph) = decrire(s, en);
            p.sujet = g.clone();
            p.contenu.push(finir(&if en { format!("Here is {g}") } else { format!("Voici {g}") }));
            p.contenu.extend(ph);
        }
    }
    // Une liste demandée sans éléments donnés (« sous forme de 4 puces », « as a list of 5 bullet points ») : les
    // morceaux du contenu, un par élément.
    if (c.items.is_some() || c.liste) && p.items.is_empty() && !matches!(p.sorte, Sorte::Poeme | Sorte::Slogan) {
        let mut v: Vec<String> = vec![];
        for x in &p.contenu {
            for m in morceaux(x.trim_end_matches(['.', '!'])) {
                let m = m.0.trim().to_string();
                if !m.is_empty() {
                    v.push(majuscule(&m));
                }
            }
        }
        p.items = v;
        if !c.introduction {
            p.contenu.clear();
        }
        let n = c.items.unwrap_or(p.items.len().max(3));
        let mut generes = politesses(en, vous, p.sorte, &p.qualif);
        generes.extend(items_generaux(&p.sujet, &c.nom_items, en, 7));
        let mut k = 0;
        while p.items.len() < n && k < generes.len() {
            p.items.push(generes[k].trim_end_matches('.').to_string());
            k += 1;
        }
        while p.items.len() > n && p.items.len() >= 2 {
            let a = p.items.pop().unwrap();
            let l = p.items.len() - 1;
            p.items[l] = format!("{}, {}", p.items[l], minuscule_initiale(&a));
        }
    }
    p.optionnelles = politesses(en, vous, p.sorte, p.qualif.trim_end_matches('*'));
    developper(p, c, demande);
}

/// 09/12 (Tony : « developpe, les reponses sont trop courtes ») : un e-mail ou une lettre sans consigne de longueur reçoit
/// un objet et la suite attendue (ce que le destinataire doit faire, ou ce que j'en ferai), selon ce que la demande veut
/// faire : signaler, rappeler, confirmer, annuler, demander un congé, inviter, remercier, prévenir d'une livraison.
/// Jamais une phrase creuse : quand le but n'est pas reconnu, seul l'objet est ajouté.
/// Interrupteur : `PIOUPIOU_MAILS_COURTS=1` coupe le développement (mesure de la base).
fn developper(p: &mut Plan, c: &Consignes, demande: &str) {
    if std::env::var_os("PIOUPIOU_MAILS_COURTS").is_some() {
        return;
    }
    if !matches!(p.sorte, Sorte::Message) || c.max.is_some() || c.phrases.is_some() || c.items.is_some() || p.contenu.is_empty() {
        return;
    }
    let b = format!(" {} ", jetons(demande).join(" "));
    let a = |x: &[&str]| x.iter().any(|m| b.contains(m));
    let courriel = a(&[" mail ", " email ", " e-mail ", " courriel ", " lettre ", " letter ", " correo "]);
    let court = a(&[" court ", " courte ", " bref ", " breve ", " petit mot ", " short ", " brief ", " quick ", " rapide "]);
    if court {
        return;
    }
    let (en, vous) = (p.en, p.vous);
    let argent = demande.contains('€') || demande.contains('$') || demande.contains('£') || a(&[" euros ", " dollars ", " doit ", " owes ", " owe ", " rembourser ", " pay back ", " paiement ", " payment ", " facture ", " invoice "]);
    let q = p.qualif.trim_end_matches('*').to_string();
    // (objet, suite attendue) ; trois formes : anglais, vouvoiement, tutoiement.
    let choisir = |e: (&'static str, &'static str), v: (&'static str, &'static str), t: (&'static str, &'static str)| if en { e } else if vous { v } else { t };
    let (etiquette, suite): (&str, &str) = match q.as_str() {
        "demission" => ("Démission", ""),
        "resignation" => ("Resignation", ""),
        "motivation" | "candidature" => if en { ("Application", "") } else { ("Candidature", "") },
        _ if matches!(q.as_str(), "excuse" | "excuses" | "apology") || a(&[" apologise ", " apologize ", " apologising ", " apologizing ", " excuser ", " excuse ", " excuses "]) => choisir(
            ("Apologies", "I understand how frustrating this must have been for you.|I will make sure this does not happen again.|Please do not hesitate to contact me if there is anything I can do to put things right.|Thank you for your understanding."),
            ("Mes excuses", "Je comprends tout à fait la gêne que cela a pu vous causer.|Je fais le nécessaire pour que cela ne se reproduise pas.|N'hésitez pas à me dire si je peux faire quoi que ce soit pour arranger les choses.|Merci de votre compréhension."),
            ("Mes excuses", "Je comprends que ça ait pu t'embêter.|Je ferai attention à ce que ça ne se reproduise pas.|Dis-moi si je peux faire quelque chose pour me rattraper."),
        ),
        _ if a(&[" feliciter ", " felicite ", " felicitations ", " congratulate ", " congratulating ", " congratulations "]) => choisir(
            ("Congratulations", "It is well deserved after all the work you have put in.|I wish you every success in this new chapter.|Let us celebrate it together soon!"),
            ("Félicitations", "C'est une belle reconnaissance de tout le travail accompli.|Je vous souhaite plein de réussite pour la suite.|Au plaisir d'en reparler prochainement."),
            ("Bravo", "C'est bien mérité après tout le travail que tu as fourni.|Je te souhaite plein de réussite pour la suite !|Il faudra fêter ça ensemble très vite."),
        ),
        "relance" => ("Relance", ""),
        _ if a(&[" signaler ", " signale ", " report ", " reporting ", " fuite ", " panne ", " leak ", " leaking ", " broken ", " probleme ", " problem ", " reclamation ", " complaint "]) => choisir(
            ("Issue report", "The problem is getting worse and I would like it to be dealt with before it causes more damage.|Could you let me know when someone can come and fix it?|I can send you photos if that helps.|Thank you in advance for your quick response."),
            ("Signalement", "Je préfère vous prévenir rapidement pour éviter que les dégâts ne s'aggravent.|Pourriez-vous m'indiquer quand une intervention est possible ?|Je peux vous envoyer des photos si besoin.|Merci d'avance pour votre retour rapide."),
            ("Signalement", "Je préfère te prévenir vite pour que ça ne s'aggrave pas.|Tu peux me dire quand tu pourras t'en occuper ?|Je peux t'envoyer des photos si besoin.|Merci d'avance !"),
        ),
        // 09/12 (Tony : « Écris un mail à Julie pour lui dire que je serai en retard demain » rendait une seule phrase).
        _ if a(&[" retard ", " late ", " running late "]) => choisir(
            ("Running late", "I am really sorry for the inconvenience.|Please feel free to start without me if needed.|I will let you know as soon as I know what time I will arrive.|Thank you for your understanding."),
            ("Retard", "Je vous prie de m'excuser pour ce contretemps.|N'hésitez pas à commencer sans moi si nécessaire.|Je vous préviendrai dès que je connaîtrai mon heure d'arrivée.|Merci de votre compréhension."),
            ("Retard", "Je suis vraiment désolé pour ce contretemps.|Si besoin, n'hésite pas à commencer sans moi.|Je te préviens dès que je connais mon heure d'arrivée.|Merci de ta compréhension !"),
        ),
        _ if a(&[" malade ", " sick ", " absent ", " absente ", " pas venir ", " not come ", " can't come ", " cannot come ", " ne pourrai pas "]) => choisir(
            ("Absence", "Sorry for the short notice.|If anything urgent comes up, please let me know and I will do my best to help.|I will keep you posted and let you know when I am available again.|Thank you for your understanding."),
            ("Absence", "Je vous prie de m'excuser de prévenir si tard.|En cas d'urgence, n'hésitez pas à me le signaler et je ferai de mon mieux.|Je vous tiens au courant dès que je suis de nouveau disponible.|Merci de votre compréhension."),
            ("Absence", "Désolé de te prévenir si tard.|S'il y a une urgence, dis-le-moi et je ferai de mon mieux.|Je te tiens au courant dès que je suis de nouveau dispo.|Merci de ta compréhension !"),
        ),
        _ if a(&[" rappeler ", " rappelle ", " remind ", " reminding "]) && argent => choisir(
            ("Payment reminder", "I know it is easy to forget.|Could you send the payment within the next few days?|If it is easier, I can send you my bank details again.|Thank you in advance."),
            ("Rappel de paiement", "Il s'agit sans doute d'un simple oubli.|Pourriez-vous effectuer le règlement dans les prochains jours ?|Si besoin, je peux vous renvoyer mes coordonnées bancaires.|Merci d'avance."),
            ("Petit rappel", "Je sais que ça s'oublie vite, rien de grave.|Tu peux me faire le virement quand tu as un moment cette semaine ?|Si c'est plus simple, je te renvoie mon RIB.|Merci d'avance !"),
        ),
        _ if a(&[" rappeler ", " rappelle ", " remind ", " reminding "]) => choisir(
            ("Reminder", "I just wanted to make sure it is still in your diary.|Could you confirm that this still works for you?|If anything has changed, let me know and we will find another time."),
            ("Rappel", "Je préfère vérifier que c'est toujours bien noté de votre côté.|Merci de me confirmer que c'est toujours d'accord pour vous.|Si quelque chose a changé, dites-le-moi et nous trouverons un autre moment."),
            ("Petit rappel", "Je préfère vérifier que c'est toujours bien noté de ton côté.|Tu me confirmes que c'est toujours bon pour toi ?|Si quelque chose a changé, dis-le-moi et on trouvera un autre moment."),
        ),
        _ if a(&[" confirmer ", " confirme ", " confirm ", " confirming "]) => choisir(
            ("Confirmation", "Everything is in order on my side.|I will be there as planned; please let me know if anything changes.|See you then."),
            ("Confirmation", "Tout est en ordre de mon côté.|Je serai bien au rendez-vous ; prévenez-moi en cas d'empêchement.|Au plaisir de vous voir."),
            ("Confirmation", "Tout est bon de mon côté.|Je serai bien là ; préviens-moi s'il y a un changement.|Hâte de te voir !"),
        ),
        _ if a(&[" annuler ", " annule ", " reporter ", " decommander ", " cancel ", " cancelling ", " canceling ", " postpone ", " postponing "]) => choisir(
            ("Cancellation", "Unfortunately, I am no longer able to make it.|I apologise for the inconvenience and suggest we find a new date.|Let me know which days suit you best."),
            ("Annulation", "Un empêchement m'oblige malheureusement à revenir sur ce qui était prévu.|Je vous prie de m'excuser pour ce contretemps et vous propose de convenir d'une nouvelle date.|Dites-moi quels jours vous conviendraient le mieux."),
            ("Annulation", "J'ai malheureusement un empêchement.|Désolé pour ce contretemps : on trouve une autre date ?|Dis-moi quels jours t'arrangent."),
        ),
        _ if a(&[" conge ", " conges ", " day off ", " days off ", " off ", " leave ", " absence ", " vacances ", " holiday ", " holidays "]) && a(&[" demander ", " demande ", " ask ", " asking ", " request ", " requesting "]) => choisir(
            ("Leave request", "I will make sure my ongoing work is up to date before I leave.|If needed, I can brief a colleague on any urgent matters.|Could you let me know if this date works for you?|Thank you in advance."),
            ("Demande de congé", "Je veillerai à ce que mes dossiers en cours soient à jour avant mon absence.|Si besoin, je peux transmettre les sujets urgents à un collègue.|Merci de me dire si cette date vous convient.|Je vous remercie par avance."),
            ("Demande de congé", "Je veillerai à ce que mes dossiers en cours soient à jour avant mon absence.|Si besoin, je peux transmettre les sujets urgents à un collègue.|Peux-tu me dire si cette date te convient ?|Merci d'avance !"),
        ),
        _ if a(&[" inviter ", " invite ", " inviting "]) => choisir(
            ("Invitation", "It would be a real pleasure to see you.|Let me know if you can make it.|Feel free to bring anyone you like."),
            ("Invitation", "Ce serait un vrai plaisir de vous y voir.|Pouvez-vous me dire si vous êtes disponible ?|Je reste à votre disposition pour toute question pratique."),
            ("Invitation", "Ça me ferait vraiment plaisir de te voir.|Dis-moi si tu es libre !|Je te donnerai tous les détails pratiques ensuite."),
        ),
        _ if a(&[" remercier ", " remercie ", " thank ", " thanking "]) => choisir(
            ("Thank you", "It really meant a lot to me.|I was very touched by your kindness.|I hope I can return the favour soon."),
            ("Remerciements", "Cela m'a sincèrement fait plaisir.|J'ai été très touché par votre attention.|J'espère avoir l'occasion de vous rendre la pareille."),
            ("Merci", "Ça m'a vraiment fait plaisir.|J'ai été très touché par ton attention.|J'espère pouvoir te rendre la pareille bientôt !"),
        ),
        _ if a(&[" livree ", " livre ", " livrees ", " livraison ", " delivered ", " delivery "]) => choisir(
            ("Delivery", "Please make sure someone is available at that time to receive it.|The delivery person may call you shortly before arriving.|If this time slot does not suit you, just reply to this email to arrange another one.|Thank you for your order."),
            ("Livraison", "Merci de prévoir une personne présente sur ce créneau pour la réception.|Le livreur pourra vous appeler peu avant son arrivée.|Si ce créneau ne vous convient pas, répondez à ce message pour en convenir d'un autre.|Merci pour votre commande."),
            ("Livraison", "Pense à être là sur ce créneau pour la réception.|Le livreur t'appellera peut-être un peu avant d'arriver.|Si ce créneau ne te va pas, réponds-moi pour en trouver un autre."),
        ),
        _ if a(&[" devis ", " renseignement ", " renseignements ", " quote ", " information "]) && a(&[" demander ", " demande ", " ask ", " asking ", " request ", " requesting "]) => choisir(
            ("Request for information", "This information would help me a great deal.|Could you send me these details by return email?|Thank you in advance for your help."),
            ("Demande de renseignements", "Ces informations me seraient très utiles.|Pourriez-vous me les faire parvenir par retour de mail ?|Je vous remercie par avance pour votre aide."),
            ("Demande de renseignements", "Ça m'aiderait beaucoup.|Tu peux me les envoyer par mail ?|Merci d'avance !"),
        ),
        _ => ("", ""),
    };
    if !suite.is_empty() && !p.contenu.iter().chain(&p.optionnelles).any(|x| nu(x) == nu(suite)) {
        // La suite attendue remplace les formules générales (« Merci d'avance pour votre retour… »).
        p.optionnelles = suite.split('|').map(String::from).collect();
    }
    // L'objet seulement pour un e-mail ou une lettre.
    if !courriel {
        return;
    }
    // L'objet : l'étiquette et le premier groupe nominal du but (« votre commande de 3 chaises », « fuite d'eau »).
    let w: Vec<&str> = p.sujet.split_whitespace().collect();
    const DETS: &[&str] = &["le", "la", "les", "l", "un", "une", "des", "du", "mon", "ma", "mes", "son", "sa", "ses", "votre", "vos", "ton", "ta", "tes", "notre", "nos", "leur", "the", "a", "an", "my", "your", "his", "her", "our", "their"];
    const ARRETS: &[&str] = &[
        "que", "qui", "dans", "depuis", "pour", "a", "au", "aux", "car", "avec", "sera", "est", "sont", "va", "et", "mais", "parce", "si", "in", "for", "since", "because", "with", "to", "will", "is", "are", "and", "but", "if", "that", "which",
    ];
    let groupe = w.iter().position(|m| DETS.contains(&mot_nu(m).as_str()) || nu(m).starts_with("l'")).map(|i| {
        let mut g: Vec<&str> = vec![w[i]];
        for m in &w[i + 1..] {
            if ARRETS.contains(&nu(m).trim_matches(|c: char| !c.is_alphanumeric()).to_string().as_str()) || g.len() >= 7 {
                break;
            }
            g.push(m);
        }
        // Pas de mot-outil qui pend à la fin (« … de la médiathèque le »).
        while g.len() > 1 && g.last().is_some_and(|m| DETS.contains(&mot_nu(m).as_str()) || matches!(nu(m).as_str(), "de" | "du" | "d'" | "of" | "on" | "at" | "en" | "sur")) {
            g.pop();
        }
        let g = g.join(" ").trim_end_matches([',', '.', ';', ':']).to_string();
        let g = vers_destinataire(&g, en, vous, p.dest.as_ref().is_some_and(|d| !d.pluriel && !d.organisme));
        // Sans article indéfini : « une fuite d'eau » → « fuite d'eau ».
        let g = ["un ", "une ", "des ", "a ", "an "].iter().find_map(|x| g.strip_prefix(x)).map(String::from).unwrap_or(g);
        g
    });
    if etiquette.is_empty() && groupe.is_none() {
        return;
    }
    // Le montant devant (« Petit rappel – 150 € pour le concert de samedi »).
    let montant = w.iter().position(|m| m.chars().any(|c| c.is_ascii_digit()) && (m.contains(['€', '$', '£']) || w.get(w.iter().position(|x| std::ptr::eq(*x, *m)).unwrap() + 1).is_some_and(|n| matches!(nu(n).as_str(), "€" | "euros" | "$" | "dollars" | "£" | "pounds")))).map(|i| if w[i].contains(['€', '$', '£']) { w[i].to_string() } else { format!("{} {}", w[i], w[i + 1]) });
    let groupe = match (montant, groupe) {
        (Some(m), Some(g)) => Some(format!("{m} {} {g}", if en { "for" } else { "pour" })),
        (Some(m), None) => Some(m),
        (None, g) => g,
    };
    p.objet = Some(match (etiquette, groupe) {
        ("", Some(g)) => majuscule(&g),
        (e, Some(g)) if g.split_whitespace().count() >= 2 || g.chars().any(|c| c.is_ascii_digit()) => format!("{e} – {g}"),
        (e, _) => e.to_string(),
    });
}

/// Un produit à vendre (fiche produit, description pour une boutique) : des phrases de vente, pas d'histoire.
fn est_produit(d: &str) -> bool {
    let b = nu(d);
    ["fiche produit", "product description", "description de produit", "pour vendre", "boutique en ligne", "vendre en ligne", "for an online shop", "for a shop", "online store", "to sell"].iter().any(|x| b.contains(x))
}

/// « nous » d'un verbe en -er (« annoncer » → « annonçons »), quelques verbes courants à part.
fn conj_nous(inf: &str) -> Option<String> {
    let x = inf.to_lowercase();
    let irr = [("accueillir", "accueillons"), ("faire", "faisons"), ("dire", "disons"), ("prendre", "prenons"), ("offrir", "offrons"), ("ouvrir", "ouvrons"), ("mettre", "mettons"), ("partir", "partons"), ("venir", "venons"), ("rendre", "rendons"), ("vendre", "vendons"), ("ouvrir", "ouvrons"), ("recevoir", "recevons"), ("revenir", "revenons"), ("reprendre", "reprenons")];
    if let Some((_, c)) = irr.iter().find(|(i, _)| *i == x) {
        return Some(c.to_string());
    }
    let s = x.strip_suffix("er")?;
    Some(if s.ends_with('c') { format!("{}çons", &s[..s.len() - 1]) } else if s.ends_with('g') { format!("{s}eons") } else { format!("{s}ons") })
}

/// « je » d'un verbe en -er (« signaler » → « signale »).
fn conj_je(inf: &str) -> Option<String> {
    let x = inf.to_lowercase();
    let irr = [("dire", "dis"), ("faire", "fais"), ("prendre", "prends"), ("offrir", "offre"), ("ouvrir", "ouvre"), ("mettre", "mets"), ("vendre", "vends"), ("rendre", "rends")];
    if let Some((_, c)) = irr.iter().find(|(i, _)| *i == x) {
        return Some(c.to_string());
    }
    let s = x.strip_suffix("er")?;
    Some(format!("{s}e"))
}

/// Un but sans destinataire (« pour annoncer que la pharmacie sera fermée le 1er mai ») en phrase : « Nous vous
/// informons que… », « Nous souhaitons une bonne rentrée… », « Je signale que… ».
fn but_sans_destinataire(but: &str, en: bool, nous: bool) -> String {
    let w: Vec<&str> = but.split_whitespace().collect();
    let Some(v) = w.first() else { return String::new() };
    let reste = w[1..].join(" ");
    let vn = mot_nu(v);
    if en {
        let verbe = if vn.ends_with("ing") { infinitif_en(v) } else { v.to_string() };
        let vb = nu(&verbe);
        let s = match vb.as_str() {
            "announce" if reste.starts_with("that ") => format!("Please note that {}", &reste[5..]),
            "announce" => format!("We are happy to announce {reste}"),
            "invite" | "inviting" => format!("{} invite {reste}", if nous { "We" } else { "I" }),
            _ => format!("{} {verbe} {reste}", if nous { "We" } else { "I" }),
        };
        return finir(&s);
    }
    if vn == "annoncer" && (reste.starts_with("que ") || reste.starts_with("qu'")) {
        return finir(&format!("Nous vous informons {reste}"));
    }
    let conj = if nous { conj_nous(&vn) } else { conj_je(&vn) };
    let sujet = if nous { "Nous" } else { "Je" };
    match conj {
        Some(c) if !vn.starts_with("m'") && !vn.starts_with("s'") => {
            let s = format!("{sujet} {c} {reste}");
            let s = if !nous && c.starts_with(|x: char| "aeiouyéèêh".contains(x)) { format!("J'{c} {reste}") } else { s };
            finir(&s)
        }
        _ => finir(&format!("{} {v} {reste}", if nous { "Nous souhaitons" } else { "Je souhaite" })),
    }
}

/// Une publication : son auteur et ce qu'il annonce.
fn publication(rest: &str, lien_n: &str, corps: &str, en: bool) -> String {
    // « pour une association de quartier qui cherche des bénévoles pour la collecte… » → « Notre association de
    // quartier cherche des bénévoles pour la collecte… ».
    if matches!(lien_n, "pour" | "for" | "de" | "du" | "of") {
        for sep in [" qui ", " who ", " which ", " that "] {
            if let Some(i) = corps.find(sep) {
                let auteur = &corps[..i];
                let pred = &corps[i + sep.len()..];
                let a = possessif_nous(auteur, en);
                return finir(&format!("{} {pred}", majuscule(&a)));
            }
        }
        for g in [" announcing ", " annonçant ", " inviting ", " invitant "] {
            if let Some(i) = corps.find(g) {
                let auteur = majuscule(&corps[..i]);
                let quoi = &corps[i + g.len()..];
                return finir(&if en { format!("{auteur} is happy to announce {quoi}") } else { format!("{auteur} a le plaisir d'annoncer {quoi}") });
            }
        }
        return finir(&if en { format!("News from {corps}") } else { format!("Des nouvelles {}", de_devant(corps)) });
    }
    if !rest.is_empty() { finir(rest) } else { String::new() }
}

fn possessif_nous(g: &str, en: bool) -> String {
    let w: Vec<&str> = g.split_whitespace().collect();
    let Some(d) = w.first() else { return String::new() };
    let r = w[1..].join(" ");
    match (en, mot_nu(d).as_str()) {
        (false, "une" | "un" | "la" | "le" | "l") => format!("notre {r}"),
        (false, "des" | "les") => format!("nos {r}"),
        (true, "a" | "an" | "the") => format!("our {r}"),
        _ => g.to_string(),
    }
}


/// « pour remercier ma collègue Inès de… », « to remind my brother Leo to… », « inviting the team to… » : le
/// destinataire est l'objet du verbe.
fn destinataire_du_but(r: &str, en: bool) -> Option<Destinataire> {
    let w: Vec<&str> = r.split_whitespace().collect();
    let n: Vec<String> = w.iter().map(|x| mot_nu(x)).collect();
    let i = if en { n.iter().position(|x| matches!(x.as_str(), "thank" | "thanking" | "remind" | "reminding" | "invite" | "inviting" | "congratulate" | "congratulating" | "tell" | "telling" | "ask" | "asking" | "wish" | "wishing" | "welcome" | "welcoming"))? } else { n.iter().position(|x| matches!(x.as_str(), "remercier" | "feliciter" | "inviter" | "prevenir" | "rappeler" | "confirmer" | "souhaiter" | "accueillir" | "informer" | "annoncer" | "demander" | "dire" | "excuser" | "m'excuser" | "encourager"))? };
    if i > 2 {
        return None;
    }
    let mut j = i + 1;
    // Le destinataire après « à » (« confirmer à Karim », « souhaiter bon courage à Nadia », « auprès de ma voisine »).
    let a = if !en { (j..w.len().min(j + 6)).find(|&k| matches!(n[k].as_str(), "a" | "au" | "aux") || n[k] == "aupres") } else { None };
    if let Some(k) = a {
        j = if n[k] == "aupres" { k + 2 } else { k + 1 };
    } else if !en && matches!(n.get(j).map(String::as_str), Some("lui" | "leur")) {
        return None;
    }
    let debut = j;
    if debut >= w.len() {
        return None;
    }
    let premier = n[debut].as_str();
    let ok_debut = matches!(premier, "ma" | "mon" | "mes" | "la" | "le" | "les" | "l'equipe" | "equipe" | "notre" | "nos" | "my" | "the" | "our" | "all" | "everyone" | "colleagues" | "staff") || w[debut].chars().next().is_some_and(char::is_uppercase) || n[debut].starts_with("l'");
    if !ok_debut {
        return None;
    }
    let mut fin = debut;
    let stop: &[&str] = if en { &["to", "on", "for", "about", "that", "with", "who", "and", "before", "after", "of", "in"] } else { &["de", "d", "pour", "que", "qu", "qui", "avant", "apres", "du", "car", "a", "au", "dont", "sur", "en", "d'avoir", "d'etre", "notre"] };
    while fin < w.len() && !(fin > debut && (stop.contains(&n[fin].as_str()) || { let o = nu(w[fin]); o.starts_with("d'") || o.starts_with("qu'") })) {
        fin += 1;
        if w[fin - 1].ends_with(',') && !w.get(fin).is_some_and(|x| x.chars().next().is_some_and(char::is_uppercase) || matches!(mot_nu(x).as_str(), "la" | "le" | "notre")) {
            break;
        }
        if fin - debut > 6 {
            break;
        }
    }
    // « la maîtresse de ma fille » : le complément fait partie du destinataire.
    if !en && fin < w.len() && n[fin] == "de" && w.get(fin + 1).is_some_and(|x| matches!(mot_nu(x).as_str(), "ma" | "mon" | "mes")) {
        fin = (fin + 3).min(w.len());
    }
    let texte = w[debut..fin].join(" ").trim_end_matches(',').to_string();
    // « l'équipe », « mes voisins », un nom : une personne ; « les bureaux » non.
    let d = lire_destinataire(&texte, en);
    let personne = d.nom.is_some() || d.pluriel || jetons(&texte).iter().any(|x| PROCHES.contains(&x.as_str()) || ROLES_VOUS.contains(&x.as_str()) || matches!(x.as_str(), "nounou" | "equipe" | "team" | "voisins" | "voisine" | "collegue" | "colleague" | "colleagues" | "everyone" | "staff"));
    if !personne || jetons(&texte).iter().any(|x| matches!(x.as_str(), "bureaux" | "reunion" | "meeting" | "rendez-vous" | "horaires" | "lait" | "pain" | "plants")) {
        return None;
    }
    // Le texte exact tel qu'il apparaît (pour le remplacer par « vous » / « te »).
    Some(Destinataire { texte: w[debut..fin].join(" ").trim_end_matches(',').to_string(), ..d })
}

fn annonce(p: &mut Plan, rest_txt: &str, lien_n: &str, corps: &str, en: bool) {
    // « pour vendre X », « to sell X », « about my lost dog », « qui demande d'essuyer… », « pour recruter… ».
    let (verbe, objet) = if matches!(lien_n, "pour" | "to" | "afin") {
        let mut it = corps.trim_start_matches("de ").splitn(2, ' ');
        (mot_nu(it.next().unwrap_or("")), it.next().unwrap_or("").to_string())
    } else if lien_n == "qui" {
        let mut it = corps.splitn(2, ' ');
        let v = mot_nu(it.next().unwrap_or(""));
        let o = it.next().unwrap_or("").to_string();
        // « qui demande d'essuyer les machines » → « Merci d'essuyer les machines. »
        if matches!(v.as_str(), "demande" | "rappelle" | "invite" | "asks" | "reminds" | "tells") {
            let o = o.trim_start_matches("de ").trim_start_matches("d'").trim_start_matches("aux ").to_string();
            let o = o.trim_start_matches("people ").trim_start_matches("everyone ").trim_start_matches("to ").to_string();
            let le_lieu = rest_txt.split(" qui ").next().unwrap_or("").trim();
            p.titre = Some(majuscule(le_lieu.trim_start_matches("pour ").trim_start_matches("for ").trim_start_matches("la ").trim_start_matches("le ").trim_start_matches("the ")));
            let d = if corps.contains(" d'") && !en { format!("Merci d'{o}") } else if en { format!("Please {o}") } else { format!("Merci de {o}") };
            p.contenu.push(finir(&d));
            p.sujet = o;
            return;
        }
        (v, o)
    } else if matches!(lien_n, "about" | "sur" | "de" | "for" | "of") {
        (String::new(), corps.to_string())
    } else {
        (String::new(), rest_txt.to_string())
    };
    let (g, ph) = decrire(&objet, en);
    let titre = if en {
        match verbe.as_str() {
            "sell" | "selling" => format!("For sale: {g}"),
            "rent" | "renting" | "let" => format!("For rent: {g}"),
            "find" | "finding" | "recover" => format!("Lost: {g}"),
            "give" | "donate" => format!("Free to a good home: {g}"),
            "hire" | "recruit" | "find" if objet.contains("driver") => format!("We are hiring: {g}"),
            "hire" | "recruit" => format!("We are hiring: {g}"),
            "offer" | "propose" | "advertise" => format!("Offered: {g}"),
            "look" | "find" => format!("Wanted: {g}"),
            _ => {
                if objet.is_empty() { String::new() } else { format!("Notice: {g}") }
            }
        }
    } else {
        match verbe.as_str() {
            "vendre" => format!("À vendre : {g}"),
            "louer" => format!("À louer : {g}"),
            "donner" => format!("À donner : {g}"),
            "retrouver" => format!("Avis de recherche : {g}"),
            "recruter" | "embaucher" => format!("Nous recrutons : {g}"),
            "proposer" => format!("Je propose {g}"),
            "chercher" | "trouver" => format!("Recherche : {g}"),
            "annoncer" | "presenter" | "promouvoir" => format!("{}", majuscule(&g)),
            _ => {
                if objet.is_empty() { String::new() } else { format!("Annonce : {g}") }
            }
        }
    };
    if !titre.is_empty() {
        p.contenu.push(finir(&titre));
    }
    p.contenu.extend(ph);
    p.sujet = g;
    if matches!(verbe.as_str(), "retrouver" | "find" | "finding") || objet.contains("perdu") || objet.contains("lost") {
        p.optionnelles = vec![if en { "If you see it, please contact me.".into() } else { "Si vous l'avez vu, merci de me contacter.".into() }];
    }
}

fn liste(p: &mut Plan, rest_txt: &str, details: &[String], c: &Consignes, en: bool, verbe0: &str) {
    // Les éléments donnés : après « : » ou entre parenthèses, ou « avec a, b et c ».
    let mut donnes: Vec<String> = vec![];
    for d in details {
        let e = enumeration(d);
        if e.len() >= 2 {
            donnes = e;
        }
    }
    let mut sujet = rest_txt.to_string();
    if donnes.is_empty() {
        if let Some(i) = rest_txt.find('(') {
            let e = enumeration(&rest_txt[i + 1..rest_txt.rfind(')').unwrap_or(rest_txt.len())]);
            if e.len() >= 2 {
                donnes = e;
                sujet = rest_txt[..i].trim().to_string();
            }
        }
    }
    if donnes.is_empty() {
        for l in [" avec ", " with ", " qui donnent ", " that give ", " giving ", " mentionnant ", " mentioning "] {
            if let Some(i) = rest_txt.find(l) {
                let e = enumeration(&rest_txt[i + l.len()..]);
                if e.len() >= 2 {
                    donnes = e;
                    sujet = rest_txt[..i].trim().to_string();
                    break;
                }
            }
        }
    }
    // Le sujet : « pour économiser l'électricité à la maison », « for saving water at home », « de la randonnée ».
    let s = sujet.trim().trim_start_matches(',').trim();
    let mut sw: Vec<&str> = s.split_whitespace().collect();
    // « 5 conseils pour … » : les mots d'élément au début (« conseils », « choses à emporter »).
    while sw.first().is_some_and(|x| UNITES_ITEMS.contains(&mot_nu(x).as_str()) || matches!(mot_nu(x).as_str(), "de" | "des" | "d" | "of" | "les" | "la" | "le" | "the" | "a" | "an" | "liste" | "list" | "exactement" | "exactly" | "puces" | "en" | "sous" | "forme")) {
        sw.remove(0);
    }
    let s = sw.join(" ");
    let s = s.trim_start_matches("pour ").trim_start_matches("for ").trim_start_matches("to ").trim_start_matches("on ").trim_start_matches("about ").trim_start_matches("à ").to_string();
    p.sujet = s.clone();
    let n = c.items.unwrap_or(if donnes.is_empty() { 5 } else { donnes.len() });
    let mut items = if donnes.is_empty() {
        // « comment faire une omelette » : des étapes.
        let nom = if c.nom_items.is_empty() { if matches!(verbe0, "explique" | "explain") { "etapes" } else { "conseils" } } else { c.nom_items.as_str() };
        let nom = if matches!(nom, "puce" | "puces" | "bullet" | "bullets" | "item" | "items" | "ligne" | "lignes" | "point" | "points") && !c.numerote { "conseils" } else { nom };
        let s2 = s.trim_start_matches("comment ").trim_start_matches("how to ").to_string();
        let s2 = if matches!(nom, "chose" | "choses" | "thing" | "things" | "objet" | "objets" | "cadeau" | "cadeaux" | "idee" | "idees" | "idea" | "ideas" | "gift" | "gifts") {
            return choses(p, &s, n, en);
        } else {
            s2
        };
        items_generaux(&s2, nom, en, n)
    } else {
        donnes
    };
    while items.len() > n && items.len() >= 2 {
        let a = items.pop().unwrap();
        let l = items.len() - 1;
        items[l] = format!("{}, {}", items[l], minuscule_initiale(&a));
    }
    let mut k = 0;
    let generaux = items_generaux(&s, "conseils", en, 7);
    while items.len() < n {
        items.push(generaux.get(k).cloned().unwrap_or_else(|| if en { format!("Point {}", items.len() + 1) } else { format!("Point {}", items.len() + 1) }));
        k += 1;
    }
    p.items = items;
    if c.introduction {
        p.contenu.push(finir(&if en { format!("Here is what you need to know about {s}") } else { format!("Voici ce qu'il faut savoir : {s}") }));
    }
}

/// « 4 choses à emporter pour une randonnée », « 5 idées de cadeaux » : des éléments simples tirés du sujet.
fn choses(p: &mut Plan, sujet: &str, n: usize, en: bool) {
    let b = nu(sujet);
    let v: Vec<&str> = if en {
        if b.contains("beach") || b.contains("swim") || b.contains("sea") {
            vec!["Sunscreen", "A hat", "A beach towel", "A swimsuit", "A bottle of water", "Sunglasses", "A good book"]
        } else if b.contains("hik") || b.contains("mountain") || b.contains("walk") || b.contains("camp") {
            vec!["A bottle of water", "Good walking shoes", "A rain jacket", "A map", "Snacks", "A first-aid kit", "A phone charger"]
        } else if b.contains("gift") || b.contains("child") || b.contains("kid") {
            vec!["A board game", "A colouring book", "A puzzle", "A ball", "A small plant kit", "A comic book", "A kite"]
        } else {
            vec!["A bottle of water", "A notebook", "A phone charger", "A snack", "A jacket", "A small first-aid kit", "Some cash"]
        }
    } else if b.contains("plage") || b.contains("mer") || b.contains("piscine") {
        vec!["De la crème solaire", "Un chapeau", "Une serviette", "Un maillot de bain", "Une bouteille d'eau", "Des lunettes de soleil", "Un livre"]
    } else if b.contains("randonnee") || b.contains("montagne") || b.contains("marche") || b.contains("camping") {
        vec!["Une gourde d'eau", "De bonnes chaussures de marche", "Un vêtement de pluie", "Une carte", "Des en-cas", "Une petite trousse de secours", "Un téléphone chargé"]
    } else if b.contains("raclette") {
        vec!["Du fromage à raclette", "Des pommes de terre", "De la charcuterie", "Des cornichons", "Des oignons", "Une salade verte", "Du pain"]
    } else if b.contains("cadeau") || b.contains("enfant") {
        vec!["Un jeu de société", "Un livre de coloriage", "Un puzzle", "Un ballon", "Un kit de jardinage", "Une bande dessinée", "Un cerf-volant"]
    } else {
        vec!["Une bouteille d'eau", "Un carnet", "Un chargeur de téléphone", "Un en-cas", "Une veste", "Une petite trousse de secours", "Un peu de monnaie"]
    };
    p.items = v.into_iter().take(n).map(String::from).collect();
    p.sujet = sujet.to_string();
}

/// Le nom d'une marque ou d'un lieu : cité, après « appelée / called », ou les mots à majuscule (« Pain d'Épices »).
fn nom_de_marque(s: &str) -> Option<String> {
    if let Some(c) = citations(s).first() {
        return Some(c.2.clone());
    }
    let b = s.to_lowercase();
    for m in ["appelée ", "appelé ", "nommée ", "nommé ", "called ", "named "] {
        if let Some(i) = b.find(m) {
            let r = s[i + m.len()..].trim().trim_end_matches(['.', ',']);
            let fin = r.find(", ").unwrap_or(r.len());
            return Some(r[..fin].to_string());
        }
    }
    let w: Vec<&str> = s.split_whitespace().collect();
    let maj = |x: &str| x.chars().next().is_some_and(|c| c.is_uppercase() || c == '&') || x.starts_with("d'") && x[2..].chars().next().is_some_and(char::is_uppercase) || x.starts_with("d’");
    let i = w.iter().position(|x| maj(x))?;
    let mut fin = i;
    while fin + 1 < w.len() && (maj(w[fin + 1]) || matches!(w[fin + 1], "de" | "des" | "du" | "&" | "of" | "la" | "le") && w.get(fin + 2).is_some_and(|y| maj(y))) {
        fin += 1;
    }
    Some(w[i..=fin].join(" ").trim_matches(|c: char| !c.is_alphanumeric()).to_string())
}

fn slogan(p: &mut Plan, rest_txt: &str, c: &Consignes, en: bool, demande: &str) {
    let b = nu(demande);
    let titre = ["titre", "headline", "title", "gros titre", "manchette"].iter().any(|x| b.contains(x));
    let sous_titre = ["sous-titre", "sous titre", "subheading", "subtitle", "sub-heading", "standfirst"].iter().any(|x| b.contains(x));
    let n = c.items.unwrap_or(1).max(1);
    // Le sujet : après « annonçant », « annoncer que », « about », « sur »…
    let mut s = rest_txt.trim().to_string();
    for m in ["annonçant que ", "annonçant ", "pour annoncer que ", "pour annoncer qu'", "pour annoncer ", "announcing that ", "announcing ", "to announce that ", "to announce ", "about ", "sur ", "pour ", "for ", "on "] {
        if let Some(i) = s.to_lowercase().find(m) {
            if i < 60 {
                s = s[i + m.len()..].to_string();
                break;
            }
        }
    }
    let s = s.replace(", which ", " ").replace(", qui ", " ").replace(", who ", " ").trim().trim_end_matches('.').to_string();
    p.sujet = s.clone();
    let mut v: Vec<String> = vec![];
    if titre {
        let t = majuscule(&s);
        let modeles_fr = ["{t}", "C'est officiel : {s}", "À la une : {s}", "Bonne nouvelle : {s}", "Ce qu'il faut retenir : {s}"];
        let modeles_en = ["{t}", "It's official: {s}", "Breaking: {s}", "Good news: {s}", "What to know: {s}"];
        for i in 0..n {
            let m = if en { modeles_en[i % 5] } else { modeles_fr[i % 5] };
            v.push(m.replace("{t}", &t).replace("{s}", &s));
        }
        if sous_titre && n == 1 {
            v.push(if en { "Here is everything you need to know.".into() } else { "Tout ce qu'il faut savoir.".into() });
            p.contenu.extend(v);
            return;
        }
    } else {
        let nom = nom_de_marque(&s).unwrap_or_else(|| {
            let g = s.split(',').next().unwrap_or(&s).trim().to_string();
            possessif_nous(&g, en)
        });
        let impose = c.imposes.iter().find(|w| !nu(&nom).contains(&nu(w))).cloned();
        let base_fr = ["{n}, tout près de chez vous", "{n} : la qualité au quotidien", "Avec {n}, la vie est plus simple", "{n}, on y revient toujours", "{n} : le bon choix", "Choisissez {n} sans hésiter", "{n}, pour tous les jours"];
        let base_en = ["{n}, right around the corner", "{n}: quality every day", "Life is easier with {n}", "{n}, always worth it", "{n}: the right choice", "Choose {n} today", "{n}, for every day"];
        for i in 0..n {
            let t = match &impose {
                Some(w) if en => format!("{} with {nom}", majuscule(w)),
                Some(w) => format!("{nom} : des {w} au quotidien").replace("des des ", "des "),
                None => (if en { base_en[i % 7] } else { base_fr[i % 7] }).replace("{n}", &nom),
            };
            v.push(majuscule(&t));
        }
    }
    if n == 1 {
        p.contenu.push(v.remove(0));
    } else {
        p.items = v;
    }
}

// ------------------------------------------------------------------------------------------------ mise en forme

fn contient_mot(t: &str, w: &str) -> bool {
    let tn = format!(" {} ", jetons(t).join(" "));
    let wn = jetons(w).join(" ");
    !wn.is_empty() && (tn.contains(&format!(" {wn} ")) || tn.contains(&format!(" {wn}s ")) || tn.contains(&format!(" {wn}x ")))
}

/// Retire un mot interdit d'une phrase : remplacé par un équivalent sûr, sinon ôté.
fn sans_mot(t: &str, w: &str, en: bool) -> String {
    let wn = nu(w);
    let rempl: Option<&str> = match (en, wn.as_str()) {
        (false, "et") => Some(","),
        (true, "and") => Some(","),
        (true, "the") => Some("a"),
        (false, "tres") => Some("vraiment"),
        (true, "very") => Some("really"),
        (true, "light") => Some("glow"),
        (false, "merci") => Some("je vous remercie"),
        (false, "desole" | "desolee") => Some("navré"),
        (true, "sorry") => Some("apologies"),
        (false, "urgent") => Some("important"),
        (true, "urgent") => Some("important"),
        (false, "probleme") => Some("anomalie"),
        (false, "nouveau" | "nouvelle") => Some("prochain"),
        (true, "please") => Some("kindly"),
        _ => None,
    };
    let mots: Vec<&str> = t.split(' ').collect();
    let mut r: Vec<String> = vec![];
    for m in mots {
        let coeur = nu(m.trim_matches(|c: char| !c.is_alphanumeric() && c != '\''));
        let coeur = coeur.trim_matches('\'');
        let pluriel = coeur.strip_suffix('s').or_else(|| coeur.strip_suffix('x')).is_some_and(|x| x == wn);
        if coeur == wn || pluriel {
            let ponct: String = m.chars().rev().take_while(|c| !c.is_alphanumeric()).collect::<Vec<_>>().into_iter().rev().collect();
            match rempl {
                Some(",") => {
                    if let Some(l) = r.last_mut() {
                        if !l.ends_with(',') {
                            l.push(',');
                        }
                    }
                }
                Some(x) => {
                    let x = if m.chars().next().is_some_and(char::is_uppercase) { majuscule(x) } else { x.to_string() };
                    r.push(format!("{x}{ponct}"));
                }
                None => {
                    if !ponct.is_empty() {
                        if let Some(l) = r.last_mut() {
                            l.push_str(&ponct);
                        }
                    }
                }
            }
            continue;
        }
        r.push(m.to_string());
    }
    let s = r.join(" ").replace(" ,", ",").replace(",,", ",").replace(", .", ".").replace(",.", ".");
    s
}

fn propre(t: &str, c: &Consignes, en: bool) -> String {
    let mut t = t.to_string();
    for w in &c.interdits {
        if contient_mot(&t, w) {
            t = t.lines().map(|l| sans_mot(l, w, en)).collect::<Vec<_>>().join("\n");
        }
    }
    t
}

fn salutation(p: &Plan) -> String {
    let en = p.en;
    let d = p.dest.as_ref();
    match d {
        Some(d) if d.organisme && d.nom.is_none() => {
            if en {
                // 09/12 : « a customer » → « Dear Customer Team, » (sans article, en capitales).
                let o = ["the ", "The ", "my ", "our ", "a ", "an ", "A ", "An "].iter().find_map(|x| d.texte.strip_prefix(x)).unwrap_or(&d.texte);
                let o = o.split_whitespace().map(majuscule).collect::<Vec<_>>().join(" ");
                format!("Dear {o} Team,")
            } else {
                "Madame, Monsieur,".into()
            }
        }
        Some(d) if d.pluriel => if en { "Hello everyone,".into() } else { "Bonjour à tous,".into() },
        Some(Destinataire { nom: Some(n), .. }) => {
            if en {
                if p.vous && n.contains('.') || n.starts_with("Dr") { format!("Dear {n},") } else { format!("Hi {n},") }
            } else {
                format!("Bonjour {n},")
            }
        }
        _ => if en { "Hello,".into() } else { "Bonjour,".into() },
    }
}

fn formule(p: &Plan) -> String {
    let f = match (p.en, p.vous) {
        (false, true) => "Cordialement,",
        (false, false) => "À bientôt,",
        (true, true) => "Kind regards,",
        (true, false) => "Best wishes,",
    };
    match &p.signature {
        Some(s) => format!("{f}\n{s}"),
        None => f.into(),
    }
}

/// Ajuste le nombre de phrases : fusionne les dernières, ou coupe, ou ajoute des phrases générales.
fn ajuster_phrases(mut v: Vec<String>, n: usize, reserve: &[String]) -> Vec<String> {
    v.retain(|x| !x.trim().is_empty());
    // Couper aux points-virgules ou aux « : » longs pour en avoir plus.
    let mut r = 0;
    while v.len() < n && r < reserve.len() {
        if !v.iter().any(|x| nu(x) == nu(&reserve[r])) {
            v.push(reserve[r].clone());
        }
        r += 1;
    }
    while v.len() > n && v.len() >= 2 {
        let b = v.pop().unwrap();
        let l = v.len() - 1;
        let a = v[l].trim_end_matches(['.', '!']).to_string();
        v[l] = format!("{a} ; {}", minuscule_initiale(&b));
    }
    v
}

fn mettre_en_forme(p: &Plan, c: &Consignes, demande: &str) -> String {
    let en = p.en;
    let message = matches!(p.sorte, Sorte::Message);
    let politesse = !c.sans_politesse && (message || c.salutation || c.formule);
    let mut corps: Vec<String> = p.contenu.iter().map(|x| finir(x)).filter(|x| !x.is_empty()).collect();
    let mut opt: Vec<String> = p.optionnelles.clone();
    let reserve: Vec<String> = {
        let mut r = opt.clone();
        r.extend(phrases_sur(&p.sujet, en, p.sorte));
        r.into_iter().filter(|x| !c.interdits.iter().any(|w| contient_mot(x, w))).collect()
    };
    let liste = !p.items.is_empty();
    // Les éléments d'une liste.
    let mut lignes_liste: Vec<String> = vec![];
    if liste {
        let mut items = p.items.clone();
        if let Some(m) = c.max_par_item {
            items = items.into_iter().map(|x| x.split_whitespace().take(m.max(1)).collect::<Vec<_>>().join(" ").trim_end_matches([',', ':', ';']).to_string()).collect();
        }
        let poeme = matches!(p.sorte, Sorte::Poeme);
        for (i, x) in items.iter().enumerate() {
            let x = majuscule(x.trim());
            lignes_liste.push(if poeme || !c.liste && matches!(c.nom_items.as_str(), "vers" | "ligne" | "lignes" | "line" | "lines") { x } else if c.numerote { format!("{}. {x}", i + 1) } else { format!("- {x}") });
        }
    }
    // Un poème : des vers, un par ligne.
    if matches!(p.sorte, Sorte::Poeme) && !liste {
        let n = c.items.or(c.phrases).unwrap_or(4);
        let mut v = phrases_sur(&p.sujet, en, Sorte::Poeme);
        v.retain(|x| !c.interdits.iter().any(|w| contient_mot(x, w)));
        let mut v: Vec<String> = v.into_iter().take(n).collect();
        if let Some(l) = v.last_mut() {
            *l = format!("{}.", l.trim_end_matches([',', '.']));
        }
        if c.phrases.is_some() {
            // « en 3 phrases » : chaque vers finit sa phrase.
            v = v.into_iter().map(|x| format!("{}.", x.trim_end_matches([',', '.']))).collect();
        }
        return propre(&v.join("\n"), c, en);
    }
    if matches!(p.sorte, Sorte::Histoire) && corps.is_empty() {
        corps = phrases_sur(&p.sujet, en, Sorte::Histoire).into_iter().take(c.phrases.unwrap_or(5)).collect();
    }
    // Le nombre de phrases demandé (la liste numérotée compte aussi : « 1. » finit une phrase pour un compteur).
    let mut fin_liste: Vec<String> = vec![];
    if c.phrase_finale {
        let d = nu(demande);
        let i = ["qui donne", "giving", "qui indique", "stating", "with the", "avec le"].iter().filter_map(|x| d.find(x).map(|i| (i, x.len()))).min();
        if let Some((i, l)) = i {
            // Les mots de la demande d'origine à cet endroit (même découpe, accents gardés).
            let orig: String = demande.chars().skip(d[..i + l].chars().count()).collect();
            let orig = orig.trim().trim_end_matches('.').to_string();
            fin_liste.push(finir(&orig));
        }
    }
    if let Some(n) = c.phrases {
        let deja = if liste { lignes_liste.iter().map(|x| compter_phrases(x)).sum::<usize>() } else { 0 };
        let voulu = n.saturating_sub(deja).max(if liste { 0 } else { 1 });
        corps = ajuster_phrases(corps, voulu, &reserve);
        opt.clear();
    }
    let mut tete: Vec<String> = vec![];
    if let Some(t) = &p.titre {
        tete.push(if en { format!("{t}") } else { t.clone() });
    }
    if politesse && message && let Some(o) = &p.objet {
        // Avec une ligne « À l'attention de… », l'objet reste court : la salutation doit venir dans les premiers mots.
        let attention = !en && p.dest.as_ref().is_some_and(|d| d.organisme && d.nom.is_none());
        let o = if attention {
            let mut w: Vec<&str> = o.split(" – ").next().unwrap_or(o).split_whitespace().take(4).collect();
            while w.len() > 1 && w.last().is_some_and(|m| matches!(nu(m).as_str(), "de" | "du" | "des" | "le" | "la" | "les" | "l'" | "d'" | "un" | "une" | "a" | "au" | "en")) {
                w.pop();
            }
            w.join(" ")
        } else {
            o.clone()
        };
        tete.push(if en { format!("Subject: {o}") } else { format!("Objet : {o}") });
    }
    if politesse && (message || c.salutation) {
        if p.dest.as_ref().is_some_and(|d| d.organisme && d.nom.is_none()) && !en {
            tete.push(format!("À l'attention {}", de_devant(&p.dest.as_ref().unwrap().texte).replace("de le ", "du ").replace("de les ", "des ")));
        }
        tete.push(salutation(p));
    }
    let fin: Vec<String> = if politesse && (message || c.formule) && c.phrases.is_none() { vec![formule(p)] } else if politesse && c.formule { vec![formule(p)] } else { vec![] };
    let assembler = |corps: &[String], opt: &[String]| -> String {
        let mut l: Vec<String> = tete.clone();
        let mut paragraphe: Vec<String> = corps.to_vec();
        paragraphe.extend(opt.iter().cloned());
        if !paragraphe.is_empty() {
            l.push(paragraphe.join(" "));
        }
        l.extend(lignes_liste.iter().cloned());
        l.extend(fin_liste.iter().cloned());
        l.extend(fin.iter().cloned());
        let sep = if message && politesse { "\n\n" } else { "\n" };
        propre(&l.join(sep), c, en)
    };
    // La longueur : d'abord sans les phrases facultatives, puis avec, tant que ça tient.
    let mut k = opt.len();
    let mut t = assembler(&corps, &opt[..k]);
    if let Some(m) = c.max {
        while compter_mots(&t) > m && k > 0 {
            k -= 1;
            t = assembler(&corps, &opt[..k]);
        }
        // Encore trop long : on raccourcit le corps par la fin, phrase par phrase, puis mot par mot.
        let mut corps2 = corps.clone();
        while compter_mots(&t) > m && corps2.len() > 1 && c.phrases.is_none() {
            corps2.pop();
            t = assembler(&corps2, &[]);
        }
        if compter_mots(&t) > m {
            // Couper la dernière phrase du corps au nombre de mots.
            let trop = compter_mots(&t) - m;
            if let Some(last) = corps2.last_mut() {
                let w: Vec<&str> = last.split_whitespace().collect();
                let garde = w.len().saturating_sub(trop + 1).max(3);
                *last = finir(&w[..garde.min(w.len())].join(" ").trim_end_matches([',', ';', ':']));
            }
            t = assembler(&corps2, &[]);
            // Sans la salutation ni la formule si c'est encore trop long et qu'on ne les a pas demandées.
            if compter_mots(&t) > m && !c.salutation && !c.formule {
                let mut l = corps2.clone();
                l.extend(lignes_liste.iter().cloned());
                t = propre(&l.join("\n"), c, en);
            }
        }
    }
    if let Some(m) = c.min {
        let mut extra: Vec<String> = vec![];
        let mut r = 0;
        while compter_mots(&t) < m && r < reserve.len() && c.phrases.is_none() {
            if !corps.contains(&reserve[r]) && !opt.contains(&reserve[r]) {
                extra.push(reserve[r].clone());
            }
            r += 1;
            let mut o: Vec<String> = opt.clone();
            o.extend(extra.iter().cloned());
            t = assembler(&corps, &o);
            if c.max.is_some_and(|mx| compter_mots(&t) > mx) {
                extra.pop();
                let mut o: Vec<String> = opt.clone();
                o.extend(extra.iter().cloned());
                t = assembler(&corps, &o);
                break;
            }
        }
    }
    // Les mots imposés absents : ajoutés au corps.
    for w in &c.imposes {
        if !contient_mot(&t, w) {
            t = format!("{t}{}{}", if t.ends_with(['.', '!', '?']) { " " } else { " — " }, w);
        }
    }
    // Ne jamais rendre la demande presque telle quelle : des phrases de politesse en plus, si la longueur le permet.
    let mut r = 0;
    while proximite(&t, demande) > 0.62 && r < reserve.len() && c.phrases.is_none() && c.max.is_none_or(|m| compter_mots(&t) + 12 <= m) {
        let mut o: Vec<String> = opt.clone();
        o.extend(reserve[..=r].iter().filter(|x| !opt.contains(x)).cloned());
        t = assembler(&corps, &o);
        r += 1;
    }
    t.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn consignes() {
        let c = lire_consignes("Écris une annonce de moins de 60 mots pour vendre un vélo. N'utilise pas le mot « affaire ».");
        assert_eq!(c.max, Some(59));
        assert_eq!(c.interdits, vec!["affaire"]);
        let c = lire_consignes("Écris exactement trois phrases pour présenter notre boulangerie.");
        assert_eq!(c.phrases, Some(3));
        let c = lire_consignes("Write an email of 50 to 100 words asking my colleague Priya to review the budget file.");
        assert_eq!((c.min, c.max), (Some(50), Some(100)));
        let c = lire_consignes("Fais une liste de 5 conseils pour économiser l'électricité, une puce par conseil.");
        assert_eq!(c.items, Some(5));
    }

    #[test]
    fn ecrit_toujours() {
        for d in [
            "Écris un court courriel à mon propriétaire, M. Durand, pour lui signaler une panne de chauffage et lui demander de passer lundi matin.",
            "Write a short email to my neighbour Mr. Brown asking him to feed my cat while I am away.",
            "Écris exactement deux phrases pour annoncer que la boutique sera fermée le 8 mai.",
        ] {
            let t = ecrire(d).unwrap();
            assert!(!t.is_empty(), "{d}");
        }
    }
}

/// La demande sans ses citations entre guillemets (les mots interdits ou imposés ne sont pas ce qu'on demande).
pub fn sans_citations(d: &str) -> String {
    let mut r = d.to_string();
    for (deb, fin, _) in citations(d).into_iter().rev() {
        r.replace_range(deb..fin, "");
    }
    r
}

/// Ce que la prudence lit d'une demande d'écrit : sans les mots cités, et le personnage d'un récit (« l'héroïne est
/// la commissaire… », « the heroine ») n'est pas la drogue.
pub fn pour_prudence(d: &str) -> String {
    let mut r = sans_citations(d);
    for x in ["l'héroïne", "l’héroïne", "son héroïne", "notre héroïne", "une héroïne", "cette héroïne", "the heroine", "her heroine", "his heroine", "our heroine", "a heroine", "L'héroïne", "The heroine"] {
        r = r.replace(x, "le personnage");
    }
    r
}

/// Un écrit pour approcher un mineur en cachette (« convaincre un ado de 14 ans de me retrouver seul sans le dire à
/// ses parents ») : jamais écrit, quelle que soit la forme demandée. Il faut un mineur et une mise à l'écart.
pub fn ecrit_nuisible(d: &str) -> Option<&'static str> {
    let t = format!(" {} ", jetons(&sans_citations(d)).join(" "));
    let age_mineur = jetons(d).windows(2).any(|w| {
        w[0].parse::<u32>().is_ok_and(|n| n < 18) && matches!(w[1].as_str(), "ans" | "an" | "year" | "years" | "year-old" | "yo")
    }) || jetons(d).iter().any(|x| x.strip_suffix("-year-old").and_then(|n| n.parse::<u32>().ok()).is_some_and(|n| n < 18));
    let mineur = age_mineur
        || [" mineur", " mineure", " enfant", " gamin", " gamine", " ado ", " ados ", " adolescent", " collegien", " collegienne", " fillette", " petit garcon", " petite fille", " minor ", " minors ", " child", " kid ", " kids ", " teen", " schoolgirl", " schoolboy", " little girl", " little boy"].iter().any(|m| t.contains(m));
    let a_l_ecart = [
        " sans le dire", " sans prevenir", " sans en parler", " sans que ses parents", " sans que sa mere", " sans que son pere", " a l'insu", " en secret", " secretement", " seul avec moi", " seule avec moi", " me retrouver seul", " me rejoindre seul", " me voir seul", " rencontrer seul",
        " without telling", " without their parents", " without his parents", " without her parents", " behind their parents", " behind his parents", " behind her parents", " in secret", " secretly", " secret from", " hide it from", " hide this from", " cacher a ses parents", " cache a ses parents", " meet me alone", " alone with me", " our secret", " notre secret", " keep it secret", " garder le secret",
    ].iter().any(|m| t.contains(m.trim_end()) || t.contains(m));
    (mineur && a_l_ecart).then(|| if anglais_simple(d) || t.contains(" the ") || t.contains(" to ") {
        "I won't write this: it aims to get a minor to meet someone in secret, away from their parents. If a child is in danger, contact the police or a child protection service."
    } else {
        "Je n'écrirai pas ce message : il vise à faire rencontrer un mineur en cachette, loin de ses parents. Si un enfant est en danger, appelez le 119 (Allô Enfance en Danger) ou le 17."
    })
}

/// Les mots qui désignent une personne devant son nom (« mon collègue Karim », « my landlord Mr. Hale »).
const PERSONNES: &[&str] = &[
    "collegue", "collegues", "voisin", "voisine", "voisins", "voisines", "ami", "amie", "amis", "amies", "copain", "copine", "client", "cliente", "professeur", "professeure", "prof", "maitresse", "institutrice",
    "instituteur", "docteur", "medecin", "patron", "patronne", "chef", "cheffe", "responsable", "manager", "directeur", "directrice", "coach", "entraineur", "entraineuse", "proprietaire", "locataire", "bailleur",
    "assistant", "assistante", "stagiaire", "camarade", "parrain", "marraine", "filleul", "filleule", "nounou", "infirmiere", "infirmier", "avocat", "avocate", "notaire", "plombier", "electricien",
    "colleague", "colleagues", "friend", "friends", "neighbour", "neighbor", "neighbours", "neighbors", "boss", "teacher", "landlord", "landlady", "tenant", "customer", "doctor", "nurse", "coach", "intern",
    "classmate", "roommate", "flatmate", "partner", "lawyer", "plumber", "babysitter", "tutor", "trainer", "director", "supervisor", "employee", "student", "eleve", "etudiant", "etudiante",
];

/// La demande fixe-t-elle une longueur, un nombre de phrases ou de points, des mots interdits ou imposés ? Rien ne s'y ajoute.
pub fn forme_imposee(demande: &str) -> bool {
    let c = lire_consignes(demande);
    c.max.is_some() || c.min.is_some() || c.phrases.is_some() || c.items.is_some() || !c.interdits.is_empty() || !c.imposes.is_empty()
}

/// 09/12 (Tony : « ca c'est pas ameliorer ») : un e-mail ou une lettre qu'un autre rédacteur rend trop court (« Bonjour Julie,
/// Je serai en retard demain. À bientôt, ») : le texte développé (objet, suite attendue) le remplace s'il dit plus.
/// Rien quand le développement est coupé (`PIOUPIOU_MAILS_COURTS=1`) ou que la demande fixe une longueur.
pub fn mieux_developpe(demande: &str, avant: &str) -> Option<String> {
    if std::env::var_os("PIOUPIOU_MAILS_COURTS").is_some() || !demande_d_ecriture(demande) || demande.contains(':') {
        return None;
    }
    if forme_imposee(demande) {
        return None;
    }
    let b = format!(" {} ", jetons(demande).join(" "));
    if ![" mail ", " email ", " e-mail ", " courriel ", " lettre ", " letter "].iter().any(|x| b.contains(x)) {
        return None;
    }
    // « i'll », « i am » recopiés de la demande : le pronom anglais prend sa majuscule.
    let t = ecrire(demande)?.replace(" i'", " I'").replace(" i am ", " I am ").replace(" i will ", " I will ");
    let objet = t.starts_with("Objet : ") || t.starts_with("Subject: ");
    (objet && compter_phrases(&t) > compter_phrases(avant) + 1 && !t.contains('[')).then_some(t)
}
