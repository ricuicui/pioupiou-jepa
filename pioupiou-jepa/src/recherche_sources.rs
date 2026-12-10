// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Répondre d'après des pages numérotées (« [1] titre (site) » puis le texte de la page) en
//! citant la source : « 17 h [1] ». Règles strictes, jamais deviné (session « recherche », 28/11).
//!
//! 1. Les pages qui parlent du sujet : elles contiennent tous les noms propres de la question.
//! 2. Le genre de valeur demandé : heure, date, année, montant, nombre avec unité, population, nom.
//! 3. Chaque valeur de ce genre est lue dans son morceau de phrase ; elle ne compte que si ce
//!    morceau (avec le début de la phrase avant « : » et le titre de la page) reprend TOUS les
//!    mots de la question.
//! 4. Une seule valeur doit rester, sinon rien. Un calcul, une condition, un changement
//!    (« reporté », « à partir de », « environ ») : rien. Seule exception : un total « en tout »
//!    de deux pages, chacune donnant un seul montant sûr.
//!
//! Quand rien n'est sûr, l'outil le dit : « Je ne sais pas : … ».

/// Une page jointe.
#[derive(Debug, Clone, PartialEq)]
pub struct Source {
    pub numero: u32,
    pub titre: String,
    pub corps: String,
}

/// La question et ses pages, si la demande a la forme « question\n\n[1] titre (site)\ntexte… ».
pub fn lire(demande: &str) -> Option<(String, Vec<Source>)> {
    let d = demande.trim();
    // Le début de la première page : « [1] » en début de ligne, ou après « : » (consigne recollée).
    let debut = d.match_indices("[1] ").map(|(i, _)| i).find(|&i| i == 0 || d[..i].ends_with('\n') || d[..i].ends_with(": "))?;
    let question = d[..debut].trim().trim_end_matches(':').trim().to_string();
    if question.is_empty() || question.split_whitespace().count() > 60 {
        return None;
    }
    let mut sources: Vec<Source> = Vec::new();
    for ligne in d[debut..].lines() {
        let l = ligne.trim();
        let attendu = format!("[{}] ", sources.len() + 1);
        if let Some(reste) = l.strip_prefix(&attendu)
            && reste.ends_with(')')
            && reste.contains('(')
        {
            sources.push(Source { numero: sources.len() as u32 + 1, titre: reste.to_string(), corps: String::new() });
            continue;
        }
        let s = sources.last_mut()?;
        if !l.is_empty() {
            if !s.corps.is_empty() {
                s.corps.push('\n');
            }
            s.corps.push_str(l);
        }
    }
    // Chaque titre nomme un site (« (ville.exemple) », « (site.fr, publié le …) ») et chaque page a un texte.
    let site_ok = |t: &str| {
        let p = &t[t.rfind('(').unwrap_or(0)..];
        p.split([',', ' ', ')']).next().is_some_and(|x| x.contains('.') && !x.ends_with('.'))
    };
    if sources.is_empty() || sources.iter().any(|s| s.corps.is_empty() || !site_ok(&s.titre)) {
        return None;
    }
    Some((question, sources))
}

// ---------------------------------------------------------------------------------------
// Mots
// ---------------------------------------------------------------------------------------

fn sans_accent(c: char) -> char {
    match c {
        'à' | 'â' | 'ä' | 'á' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'î' | 'ï' | 'í' => 'i',
        'ô' | 'ö' | 'ó' => 'o',
        'ù' | 'û' | 'ü' | 'ú' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        c => c,
    }
}

/// Minuscules sans accents, tout ce qui n'est ni lettre ni chiffre devient une espace.
fn norm(s: &str) -> String {
    let t: String = s.chars().flat_map(char::to_lowercase).map(sans_accent).map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// La racine d'un mot : ses 5 premières lettres (« samedi », « samedis » ; « fermé », « ferme »).
fn racine(m: &str) -> String {
    m.chars().take(5).collect()
}

fn racines(s: &str) -> std::collections::HashSet<String> {
    norm(s).split(' ').filter(|m| !m.is_empty()).map(racine).collect()
}

const PETITS_MOTS: &[&str] = &[
    // fr
    "a", "au", "aux", "ce", "ces", "cet", "cette", "d", "de", "des", "du", "elle", "en", "est", "et", "il", "j", "je", "l", "la", "le", "les", "leur",
    "m", "ma", "me", "mes", "mon", "n", "ne", "on", "ou", "par", "pour", "qu", "que", "quel", "quelle", "quels", "quelles", "s", "sa", "se", "ses",
    "son", "sont", "sur", "t", "ta", "te", "un", "une", "y", "dans", "avec", "il", "ils", "elles", "faut", "fait", "lui", "nous", "vous", "moi",
    "apres", "selon", "pages", "page", "sources", "source", "resultats", "dis", "donne", "trouve", "cherche", "ces", "ici", "cette", "annee", "an",
    "est", "etait", "sera", "seront", "ont", "avait", "avoir", "etre", "peut", "peuvent", "doit", "veut", "sais", "savoir", "dit", "dite", "c",
    // en
    "the", "an", "of", "to", "in", "on", "at", "for", "is", "are", "was", "were", "be", "been", "does", "do", "did", "has", "have", "had", "will",
    "would", "can", "could", "it", "its", "this", "that", "these", "those", "and", "or", "by", "with", "from", "as", "what", "which", "according",
    "based", "using", "results", "result", "sources", "pages", "page", "below", "above", "me", "tell", "i", "my", "you", "your", "there", "s", "t",
    "year", "current", "currently", "now", "today",
    // Verbes vides : « combien d'habitants compte X », « how many seats does X have ».
    "compte", "comptent", "compter", "count", "counts", "has", "possede", "contient", "contains",
];

/// Les mots de la question qui disent seulement le genre de réponse (jamais exigés dans la page).
const MOTS_DU_GENRE: &[&str] = &[
    "heure", "heures", "time", "date", "jour", "quand", "when", "combien", "coute", "coutent", "cout", "prix", "tarif", "price", "cost", "costs",
    "much", "many", "how", "qui", "who", "ouvre", "ouvrent", "ouvert", "ouverte", "ferme", "ferment", "fermeture", "open", "opens", "close", "closes",
    "closing", "opening", "jusqu", "until", "till", "quelle", "what", "which", "year", "annee", "paie", "payer", "pay", "nombre", "number",
];

// ---------------------------------------------------------------------------------------
// Les jetons d'un morceau de phrase
// ---------------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
enum Jeton {
    /// Un nombre : son texte, sa valeur.
    Nombre(String, f64),
    /// Un mot, normalisé (minuscules sans accents).
    Mot(String),
    /// Un mot écrit avec une majuscule (pour les noms) : le mot tel quel.
    Signe(char),
}

fn jetons(s: &str, anglais: bool) -> Vec<(Jeton, Option<String>)> {
    // Chaque jeton, avec le mot d'origine s'il commence par une majuscule.
    let c: Vec<char> = s.chars().collect();
    let mut v: Vec<(Jeton, Option<String>)> = Vec::new();
    let mut i = 0;
    while i < c.len() {
        let x = c[i];
        if x.is_ascii_digit() {
            let mut t = String::new();
            while i < c.len() && (c[i].is_ascii_digit() || ((c[i] == ',' || c[i] == '.') && c.get(i + 1).is_some_and(|y| y.is_ascii_digit()))) {
                t.push(c[i]);
                i += 1;
            }
            // Les milliers séparés par une espace (« 12 480 », « 1 250 000 ») : recollés.
            loop {
                let esp = c.get(i).is_some_and(|&y| y == ' ' || y == '\u{a0}' || y == '\u{202f}');
                let trois = (1..=3).all(|k| c.get(i + k).is_some_and(|y| y.is_ascii_digit())) && !c.get(i + 4).is_some_and(|y| y.is_ascii_digit());
                let court = t.len() <= 3 || t.chars().rev().nth(3) == Some(' ');
                // Pas un numéro de téléphone (« 01 47 29 … ») : le groupe d'après ne compte pas 2 chiffres.
                if esp && trois && court && !t.contains([',', '.']) {
                    t.push(' ');
                    t.extend(&c[i + 1..i + 4]);
                    i += 4;
                } else {
                    break;
                }
            }
            if let Some(val) = valeur_nombre(&t, anglais) {
                v.push((Jeton::Nombre(t, val), None));
            }
            continue;
        }
        if x.is_alphabetic() {
            let mut t = String::new();
            while i < c.len() && c[i].is_alphabetic() {
                t.push(c[i]);
                i += 1;
            }
            let maj = t.chars().next().is_some_and(char::is_uppercase).then(|| t.clone());
            v.push((Jeton::Mot(norm(&t)), maj));
            continue;
        }
        if !x.is_whitespace() {
            v.push((Jeton::Signe(x), None));
        }
        i += 1;
    }
    v
}

fn valeur_nombre(t: &str, anglais: bool) -> Option<f64> {
    let t = t.replace(' ', "");
    let (v, p) = (t.matches(',').count(), t.matches('.').count());
    let propre = if v > 0 && p > 0 {
        let d = t.rfind([',', '.'])?;
        format!("{}.{}", t[..d].replace([',', '.'], ""), &t[d + 1..])
    } else if v == 1 {
        let apres = t.rsplit(',').next().unwrap_or("").len();
        if anglais && apres == 3 { t.replace(',', "") } else { t.replace(',', ".") }
    } else if v > 1 {
        t.replace(',', "")
    } else if p == 1 {
        let apres = t.rsplit('.').next().unwrap_or("").len();
        if !anglais && apres == 3 { t.replace('.', "") } else { t }
    } else if p > 1 {
        t.replace('.', "")
    } else {
        t
    };
    propre.parse().ok()
}

fn mot(j: &(Jeton, Option<String>)) -> &str {
    match &j.0 {
        Jeton::Mot(m) => m,
        _ => "",
    }
}

fn nombre(j: &(Jeton, Option<String>)) -> Option<(&str, f64)> {
    match &j.0 {
        Jeton::Nombre(t, v) => Some((t, *v)),
        _ => None,
    }
}

fn signe(j: &(Jeton, Option<String>)) -> Option<char> {
    match j.0 {
        Jeton::Signe(c) => Some(c),
        _ => None,
    }
}

// ---------------------------------------------------------------------------------------
// Les valeurs
// ---------------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
enum Valeur {
    Heure(u32, u32),
    Date(u32, u32, Option<u32>),
    Annee(u32),
    Montant(f64, char),
    Nombre(f64),
    Nom(String),
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Role {
    Debut,
    Fin,
    Seule,
}

/// Les heures d'un morceau, avec leur rôle (début ou fin d'un « de 10 h à 18 h »).
fn heures(j: &[(Jeton, Option<String>)]) -> Vec<(u32, u32, usize, usize)> {
    // (h, m, début du jeton, fin du jeton)
    let mut v = Vec::new();
    let mut i = 0;
    while i < j.len() {
        let mut lu = None;
        if let Some((t, h)) = nombre(&j[i])
            && !t.contains([',', '.', ' '])
            && h <= 24.0
        {
            let h = h as u32;
            let suivant = j.get(i + 1).map(mot).unwrap_or("");
            if suivant == "h" || suivant == "heures" || suivant == "heure" {
                // « 10 h », « 10 h 30 », « 10h30 »
                if let Some((tm, m)) = j.get(i + 2).and_then(nombre)
                    && tm.len() == 2
                    && m < 60.0
                {
                    lu = Some((h, m as u32, i + 3));
                } else {
                    lu = Some((h, 0, i + 2));
                }
            } else if j.get(i + 1).and_then(signe) == Some(':')
                && let Some((tm, m)) = j.get(i + 2).and_then(nombre)
                && tm.len() == 2
                && m < 60.0
            {
                lu = Some((h, m as u32, i + 3));
            } else if h <= 12 && ["am", "pm"].contains(&suivant) {
                lu = Some((h, 0, i + 1));
            }
            // am / pm (« 9 am », « 7:30 pm », « 7 p.m. »)
            if let Some((h2, m2, fin)) = lu {
                let (ap, fin2) = match (j.get(fin).map(mot), j.get(fin + 1).and_then(signe), j.get(fin + 2).map(mot)) {
                    (Some("am"), _, _) => (Some(false), fin + 1),
                    (Some("pm"), _, _) => (Some(true), fin + 1),
                    (Some("a"), Some('.'), Some("m")) => (Some(false), fin + 3),
                    (Some("p"), Some('.'), Some("m")) => (Some(true), fin + 3),
                    _ => (None, fin),
                };
                let h3 = match ap {
                    Some(true) if h2 < 12 => h2 + 12,
                    Some(false) if h2 == 12 => 0,
                    _ => h2,
                };
                if h3 <= 24 {
                    v.push((h3, m2, i, fin2));
                }
                i = fin2;
                continue;
            }
        }
        match mot(&j[i]) {
            "midi" | "noon" => v.push((12, 0, i, i + 1)),
            "minuit" | "midnight" => v.push((0, 0, i, i + 1)),
            _ => {}
        }
        i += 1;
    }
    v
}

fn avec_roles(j: &[(Jeton, Option<String>)]) -> Vec<(u32, u32, Role)> {
    let h = heures(j);
    let mut roles = vec![Role::Seule; h.len()];
    for k in 0..h.len().saturating_sub(1) {
        let entre = &j[h[k].3..h[k + 1].2];
        let lien = entre.len() <= 2
            && !entre.is_empty()
            && entre.iter().all(|x| ["a", "au", "to", "until", "till", "jusqu"].contains(&mot(x)) || matches!(signe(x), Some('-' | '–' | '—' | '\'')));
        if lien {
            roles[k] = Role::Debut;
            roles[k + 1] = Role::Fin;
        }
    }
    // « ferme à 18 h », « closes at 6 pm » ; « ouvre à 9 h », « opens at 9 am ».
    for (k, x) in h.iter().enumerate() {
        let avant: Vec<&str> = j[x.2.saturating_sub(3)..x.2].iter().map(mot).collect();
        let a = |l: &[&str]| avant.iter().any(|m| l.contains(m));
        if roles[k] == Role::Seule {
            if a(&["ferme", "fermeture", "closes", "close", "closing", "jusqu", "until"]) {
                roles[k] = Role::Fin;
            } else if a(&["ouvre", "ouverture", "opens", "opening"]) {
                roles[k] = Role::Debut;
            }
        }
    }
    h.into_iter().zip(roles).map(|(x, r)| (x.0, x.1, r)).collect()
}

const MOIS: &[(&str, u32)] = &[
    ("janvier", 1), ("fevrier", 2), ("mars", 3), ("avril", 4), ("mai", 5), ("juin", 6), ("juillet", 7), ("aout", 8), ("septembre", 9), ("octobre", 10),
    ("novembre", 11), ("decembre", 12), ("january", 1), ("february", 2), ("march", 3), ("april", 4), ("may", 5), ("june", 6), ("july", 7),
    ("august", 8), ("september", 9), ("october", 10), ("november", 11), ("december", 12),
];

fn mois(m: &str) -> Option<u32> {
    MOIS.iter().find(|(n, _)| *n == m).map(|(_, x)| *x)
}

fn jour(j: &(Jeton, Option<String>)) -> Option<u32> {
    nombre(j).filter(|(t, v)| !t.contains([',', '.', ' ']) && (1.0..=31.0).contains(v)).map(|(_, v)| v as u32)
}

fn annee(j: Option<&(Jeton, Option<String>)>) -> Option<u32> {
    j.and_then(nombre).filter(|(t, v)| t.len() == 4 && (1000.0..=2100.0).contains(v)).map(|(_, v)| v as u32)
}

/// Les dates d'un morceau : (jour, mois, année ?, début, fin) ; `None` si une plage de jours s'y lit.
fn dates(j: &[(Jeton, Option<String>)]) -> Option<Vec<(u32, u32, Option<u32>, usize, usize)>> {
    let mut v = Vec::new();
    let mut i = 0;
    while i < j.len() {
        // « 14 mars 2026 », « 1er mai », « 3 April 2027 »
        if let Some(d) = jour(&j[i]) {
            let mut k = i + 1;
            if ["er", "st", "nd", "rd", "th"].contains(&j.get(k).map(mot).unwrap_or("")) {
                k += 1;
            }
            if let Some(m) = j.get(k).map(mot).and_then(mois) {
                // « les 4 et 5 septembre », « du 3 au 7 mai » : plage, rien.
                if i >= 2 && jour(&j[i - 2]).is_some() && ["et", "au", "and", "to"].contains(&mot(&j[i - 1])) || i >= 1 && matches!(signe(&j[i - 1]), Some('-' | '–')) {
                    return None;
                }
                let y = annee(j.get(k + 1));
                v.push((d, m, y, i, k + 1 + usize::from(y.is_some())));
                i = k + 1;
                continue;
            }
        }
        // « April 12, 2027 », « March 3 »
        if let Some(m) = mois(mot(&j[i]))
            && let Some(d) = j.get(i + 1).and_then(jour)
        {
            let mut k = i + 2;
            if ["st", "nd", "rd", "th"].contains(&j.get(k).map(mot).unwrap_or("")) {
                k += 1;
            }
            if matches!(j.get(k).and_then(signe), Some('-' | '–')) || ["and", "to"].contains(&j.get(k).map(mot).unwrap_or("")) && j.get(k + 1).and_then(jour).is_some() {
                return None;
            }
            let virgule = usize::from(j.get(k).and_then(signe) == Some(','));
            let y = annee(j.get(k + virgule));
            v.push((d, m, y, i, if y.is_some() { k + virgule + 1 } else { k }));
            i = k;
            continue;
        }
        i += 1;
    }
    Some(v)
}

const DEVISES: &[(&str, char)] = &[("euros", '€'), ("euro", '€'), ("eur", '€'), ("dollars", '$'), ("dollar", '$'), ("usd", '$'), ("pounds", '£'), ("pound", '£'), ("gbp", '£')];

fn montants(j: &[(Jeton, Option<String>)]) -> Vec<(f64, char, usize)> {
    let mut v = Vec::new();
    for i in 0..j.len() {
        let Some((_, x)) = nombre(&j[i]) else { continue };
        let apres = j.get(i + 1);
        let s_apres = apres.and_then(signe).filter(|c| ['€', '$', '£'].contains(c));
        let m_apres = apres.and_then(|a| DEVISES.iter().find(|(n, _)| *n == mot(a)).map(|(_, c)| *c));
        let s_avant = (i > 0).then(|| signe(&j[i - 1])).flatten().filter(|c| ['€', '$', '£'].contains(c));
        if let Some(c) = s_apres.or(m_apres).or(s_avant) {
            v.push((x, c, i));
        }
    }
    v
}

/// Unités écrites de plusieurs façons : la forme commune (racine).
fn unite_commune(m: &str) -> String {
    let r = racine(m);
    let g = match r.as_str() {
        "g" | "gramm" | "grams" | "gram" => "gramm",
        "kg" | "kilog" | "kilos" | "kilo" => "kilog",
        "km" | "kilom" => "kilom",
        "m" | "metre" | "meter" | "metres" | "meters" => "metre",
        "cm" | "centi" => "centi",
        "l" | "litre" | "liter" => "litre",
        "min" | "minut" | "mn" => "minut",
        "h" | "heure" | "hour" | "hours" | "hr" | "hrs" => "heure",
        "s" | "sec" | "secon" => "secon",
        "place" | "seats" | "seat" | "siege" => "place",
        "habit" | "inhab" | "resid" | "peopl" | "perso" | "gens" => "habit",
        _ => return r,
    };
    g.to_string()
}

fn nombres_avec_unite(j: &[(Jeton, Option<String>)], unite: &str) -> Vec<(f64, usize)> {
    let mut v = Vec::new();
    for i in 0..j.len() {
        let Some((t, x)) = nombre(&j[i]) else { continue };
        // Ni une heure (« 10:30 »), ni une partie de nombre.
        if j.get(i + 1).and_then(signe) == Some(':') || (i > 0 && matches!(signe(&j[i - 1]), Some(':' | '/' | '-'))) && t.len() == 2 {
            continue;
        }
        let u = j.get(i + 1).map(mot).unwrap_or("");
        if !u.is_empty() && unite_commune(u) == unite {
            v.push((x, i));
        }
    }
    v
}

/// La population : « 46 000 habitants », « Population: 8,300 », « population of 8,300 ».
fn populations(j: &[(Jeton, Option<String>)]) -> Vec<(f64, usize)> {
    let mut v = nombres_avec_unite(j, "habit");
    for i in 0..j.len() {
        if racine(mot(&j[i])) != "popul" {
            continue;
        }
        let mut k = i + 1;
        while k < j.len() && k <= i + 3 && (matches!(signe(&j[k]), Some(':')) || ["of", "de", "is", "est", "d", "totale", "total"].contains(&mot(&j[k]))) {
            k += 1;
        }
        if let Some((_, x)) = j.get(k).and_then(nombre)
            && !v.iter().any(|(_, p)| *p == k)
        {
            v.push((x, k));
        }
    }
    v
}

/// Les mots qui, avant un nom, disent son rôle (« par l'architecte X », « by the author X »).
const ROLES_DE_NOM: &[&str] = &["l", "le", "la", "the", "architecte", "architect", "auteur", "autrice", "author", "ingenieur", "engineer", "ecrivain", "ecrivaine", "writer", "realisateur", "realisatrice", "director", "chef", "peintre", "painter", "compositeur", "composer", "romancier", "romanciere", "novelist", "createur", "creatrice", "fondateur", "fondatrice", "founder"];
const PARTICULES: &[&str] = &["de", "du", "van", "von", "der", "le", "la", "da", "di", "del", "des"];

/// Les noms après « par » / « by » : (le nom, position).
fn noms(j: &[(Jeton, Option<String>)]) -> Vec<(String, usize)> {
    let mut v = Vec::new();
    for i in 0..j.len() {
        if !["par", "by"].contains(&mot(&j[i])) {
            continue;
        }
        let mut k = i + 1;
        while k < j.len() && k <= i + 3 && (ROLES_DE_NOM.contains(&mot(&j[k])) && j[k].1.is_none() || signe(&j[k]) == Some('\'') || signe(&j[k]) == Some('’')) {
            k += 1;
        }
        let mut parts: Vec<String> = Vec::new();
        while k < j.len() && parts.len() < 5 {
            match &j[k].1 {
                Some(w) => parts.push(w.clone()),
                None if !parts.is_empty() && PARTICULES.contains(&mot(&j[k])) && j.get(k + 1).is_some_and(|x| x.1.is_some()) => parts.push(mot(&j[k]).to_string()),
                None if !parts.is_empty() && signe(&j[k]) == Some('-') && j.get(k + 1).is_some_and(|x| x.1.is_some()) => {
                    // « Garnier-Laroche » : le trait d'union recolle.
                    let suite = j[k + 1].1.clone().unwrap_or_default();
                    if let Some(der) = parts.last_mut() {
                        der.push('-');
                        der.push_str(&suite);
                    }
                    k += 2;
                    continue;
                }
                _ => break,
            }
            k += 1;
        }
        // Un nom de personne : au moins deux mots (prénom et nom), pas un seul « Lyon ».
        if parts.len() >= 2 {
            v.push((parts.join(" "), i));
        }
    }
    v
}

// ---------------------------------------------------------------------------------------
// La question
// ---------------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
enum Genre {
    Heure(Role),
    Date,
    Annee,
    Montant,
    /// Un nombre suivi de cette unité (forme commune).
    Unite(String),
    Population,
    /// Un nom après « par / by », dans un morceau qui reprend un de ces mots.
    Nom(&'static [&'static str]),
    /// « Code postal : 59284 » : la valeur écrite après cette étiquette (mots normalisés).
    Etiquette(String),
}

/// Les unités qu'une question peut imposer (« in kilograms », « en mètres »).
const UNITES_IMPOSEES: &[&str] = &["gramm", "kilog", "kilom", "metre", "centi", "litre", "minut", "secon"];

const VERBES_DE_NOM: &[(&[&str], &[&str])] = &[
    (&["wrote", "writte", "ecrit", "auteu", "autho"], &["wrote", "writt", "ecrit", "auteu", "autho", "roman", "novel", "livre", "book", "recue", "poeme", "poem", "essai"]),
    (&["desig", "dessi", "conce", "archi", "plans"], &["desig", "dessi", "conce", "archi", "plans"]),
    (&["fonde", "found", "creat", "creee", "cree"], &["fonde", "found", "creat", "creee", "cree"]),
    (&["reali", "direc"], &["reali", "direc", "film"]),
    (&["peint", "paint"], &["peint", "paint", "toile", "tablea"]),
    (&["compo"], &["compo"]),
    (&["const", "built", "build", "bati"], &["const", "built", "bati"]),
];

/// Le genre de valeur demandé, et les mots de la question qui le disent (à ne pas exiger dans la page).
fn genre(q: &str) -> Option<(Genre, Vec<String>)> {
    let n = format!(" {} ", norm(q));
    let a = |m: &str| n.contains(&format!(" {m} "));
    let mut genre_mots: Vec<String> = Vec::new();
    // Heure
    if a("a quelle heure") || a("jusqu a quelle heure") || a("what time") || a("until what time") || a("quelle heure") {
        let role = if a("ferme") || a("ferment") || a("fermeture") || a("close") || a("closes") || a("closing") || a("jusqu a quelle heure") || a("until what time") {
            Role::Fin
        } else if a("ouvre") || a("ouvrent") || a("ouverture") || a("open") || a("opens") || a("opening") {
            Role::Debut
        } else {
            Role::Seule
        };
        return Some((Genre::Heure(role), genre_mots));
    }
    if a("en quelle annee") || a("quelle annee") || a("in what year") || a("what year") || a("in which year") || a("which year") {
        return Some((Genre::Annee, genre_mots));
    }
    if a("quelle date") || a("a quelle date") || a("what date") || a("on what date") || a("what is the date") || a("quelle est la date") || n.starts_with(" quand ") || n.starts_with(" when ") {
        return Some((Genre::Date, genre_mots));
    }
    // « …, in kilograms ? », « … en mètres ? » : un nombre suivi de cette unité.
    {
        let mots: Vec<&str> = n.split(' ').filter(|m| !m.is_empty()).collect();
        if mots.len() >= 2 && ["in", "en"].contains(&mots[mots.len() - 2]) {
            let u = mots[mots.len() - 1];
            if UNITES_IMPOSEES.contains(&unite_commune(u).as_str()) {
                genre_mots.push(u.to_string());
                return Some((Genre::Unite(unite_commune(u)), genre_mots));
            }
        }
    }
    if a("combien coute") || a("combien coutent") || a("quel est le prix") || a("quel prix") || a("combien faut il payer") || a("combien paie") || a("combien paiera") || a("combien payer") || a("how much is") || a("how much are") || a("how much does") || a("how much do") || a("how much will") || a("what is the price") || a("what does") && a("cost") || a("quel est le tarif") || a("what is the cost") {
        return Some((Genre::Montant, genre_mots));
    }
    if a("population") || a("combien d habitants") || a("how many people live") || a("how many inhabitants") || a("how many residents") || a("how many people lives") {
        genre_mots.extend(["population", "habitants", "inhabitants", "residents", "people", "live", "lives", "vivent", "habite", "habitent"].map(String::from));
        return Some((Genre::Population, genre_mots));
    }
    // « combien de places », « how many seats »
    for debut in [" combien de ", " combien d ", " how many "] {
        if let Some(i) = n.find(debut) {
            let u = n[i + debut.len()..].split(' ').next().unwrap_or("");
            if !u.is_empty() {
                genre_mots.push(u.to_string());
                return Some((Genre::Unite(unite_commune(u)), genre_mots));
            }
        }
    }
    if n.starts_with(" qui ") || n.starts_with(" who ") || n.starts_with(" by whom ") || n.starts_with(" par qui ") {
        let rq = racines(q);
        for (verbes, dans_la_page) in VERBES_DE_NOM {
            if verbes.iter().any(|v| rq.contains(*v)) {
                return Some((Genre::Nom(dans_la_page), genre_mots));
            }
        }
    }
    // « Quel est le code postal de X ? », « Who is the head coach of X? » : l'étiquette demandée.
    for debut in [" quel est le ", " quelle est la ", " quel est l ", " quelle est l ", " what is the ", " what s the ", " who is the "] {
        let Some(reste) = n.strip_prefix(debut) else { continue };
        let fin = [" de ", " du ", " des ", " d ", " of ", " for ", " at ", " in ", " on ", " a ", " au "].iter().filter_map(|m| reste.find(m)).min().unwrap_or(reste.trim_end().len());
        let etiquette = reste[..fin].trim();
        let nb = etiquette.split(' ').count();
        if !etiquette.is_empty() && nb <= 3 {
            genre_mots.extend(etiquette.split(' ').map(String::from));
            return Some((Genre::Etiquette(etiquette.to_string()), genre_mots));
        }
    }
    None
}

/// « Étiquette : valeur » dans un morceau, si l'étiquette est exactement celle demandée.
fn apres_etiquette(texte: &str, etiquette: &str) -> Option<String> {
    let i = texte.find(':')?;
    let tete = norm(&texte[..i]);
    let tete = tete.strip_prefix("le ").or_else(|| tete.strip_prefix("la ")).or_else(|| tete.strip_prefix("the ")).unwrap_or(&tete);
    if tete != etiquette {
        return None;
    }
    let v = texte[i + 1..].trim().trim_end_matches(['.', ';', ',']).trim();
    // Une valeur courte, sans autre étiquette ni phrase derrière.
    (!v.is_empty() && v.split_whitespace().count() <= 4 && !v.contains(':') && !v.contains('(')).then(|| v.to_string())
}

/// La question demande un calcul, une condition ou une comparaison : jamais une valeur lue telle quelle.
fn question_a_calcul(q: &str) -> bool {
    // « d'après » dit la source, pas « après ».
    let n = format!(" {} ", norm(q)).replace(" d apres ", " ");
    const M: &[&str] = &[
        "en tout", "au total", "total", "in total", "altogether", "combined", "de plus", "de moins", "more than", "less than", "fewer", "more", "plus que",
        "moins que", "difference", "ecart", "chacun", "chacune", "each", "par personne", "per person", "si", "if", "puis", "then", "age", "old", "apres",
        "after", "avant", "before", "double", "moitie", "half", "fois", "times", "reste", "left", "remaining", "reduction", "discount", "deux", "two",
        "trois", "three", "quatre", "four", "couple", "famille", "family", "ensemble", "together", "moyenne", "average", "pourcentage", "percent",
        "percentage", "duree", "how long", "combien de temps", "how far", "distance", "convert", "convertir", "plus tot", "plus tard", "earlier", "later", "first", "premier", "premiere", "dernier", "derniere",
        "last", "next", "prochain", "prochaine", "since", "depuis", "ago", "il y a", "entre", "between", "cheaper", "moins cher", "plus cher",
        "most", "least", "le plus", "le moins", "maximum", "minimum", "jusqu a quand", "until when", "longtemps", "par mois", "per month", "par an",
        "per year", "par jour", "per day", "par semaine", "per week",
    ];
    M.iter().any(|m| n.contains(&format!(" {m} "))) || q.contains('%') || q.contains('+')
}

/// La question demande un total de plusieurs pages (« combien coûte en tout … ») sans autre calcul.
fn question_total(q: &str) -> bool {
    let n = format!(" {} ", norm(q));
    let total = ["en tout", "au total", "in total", "altogether", "total"].iter().any(|m| n.contains(&format!(" {m} ")));
    // Le reste des contrôles de calcul, sauf ceux du total et des étapes (« puis », « then »).
    let autre = {
        let sans = n.replace(" en tout ", " ").replace(" au total ", " ").replace(" in total ", " ").replace(" altogether ", " ").replace(" total ", " ").replace(" puis ", " ").replace(" then ", " ").replace(" ensemble ", " ").replace(" together ", " ");
        question_a_calcul(&sans)
    };
    total && !autre && !q.chars().any(|c| c.is_ascii_digit())
}

/// Les noms propres de la question (mots à majuscule hors du premier, mots mêlant lettres et chiffres).
fn noms_propres(q: &str) -> Vec<String> {
    let mut v = Vec::new();
    let mots: Vec<&str> = q.split(|c: char| !(c.is_alphanumeric() || c == '-' || c == '\'' || c == '’')).filter(|m| !m.is_empty()).collect();
    for (i, m) in mots.iter().enumerate() {
        // « D'après », « L'entrée » : la partie avant l'apostrophe ne compte pas.
        let m = m.rsplit(['\'', '’']).next().unwrap_or(m);
        if m.is_empty() {
            continue;
        }
        let maj = m.chars().next().is_some_and(char::is_uppercase);
        let mixte = m.chars().any(|c| c.is_ascii_digit()) && m.chars().any(char::is_alphabetic);
        if (maj && i > 0) || mixte {
            for p in m.split('-') {
                let p = norm(p);
                if p.len() >= 2 && !PETITS_MOTS.contains(&p.as_str()) && mois(&p).is_none() && !JOURS.contains(&p.as_str()) {
                    v.push(p);
                }
            }
        }
    }
    v
}

const JOURS: &[&str] = &["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday", "mondays", "tuesdays", "wednesdays", "thursdays", "fridays", "saturdays", "sundays"];

// ---------------------------------------------------------------------------------------
// Les pages
// ---------------------------------------------------------------------------------------

/// Un morceau de phrase d'une page : son texte, et ce qui l'éclaire (début de phrase avant « : », titre).
struct Morceau {
    texte: String,
    contexte: std::collections::HashSet<String>,
}

fn morceaux(s: &Source) -> Vec<Morceau> {
    // Le titre sans le site entre parenthèses (« (ville.exemple, publié le 2 mars) »).
    let titre = s.titre.rfind('(').map_or(s.titre.as_str(), |i| &s.titre[..i]);
    let mut v = Vec::new();
    for phrase in phrases(&s.corps) {
        let tete = phrase.find(" : ").or_else(|| phrase.find(": ")).map(|i| &phrase[..i]).unwrap_or("");
        let mut contexte = racines(titre);
        contexte.extend(racines(tete));
        for m in clauses(&phrase) {
            v.push(Morceau { texte: m, contexte: contexte.clone() });
        }
    }
    v
}

fn phrases(t: &str) -> Vec<String> {
    let mut v = Vec::new();
    let c: Vec<char> = t.chars().collect();
    let mut cur = String::new();
    for i in 0..c.len() {
        let fin = (c[i] == '.' || c[i] == '!' || c[i] == '?') && c.get(i + 1).is_none_or(|x| x.is_whitespace()) && !(c[i] == '.' && i >= 1 && c[i - 1].is_alphabetic() && i >= 2 && !c[i - 2].is_alphabetic());
        if c[i] == '\n' || fin {
            if fin {
                cur.push(c[i]);
            }
            if !cur.trim().is_empty() {
                v.push(cur.trim().to_string());
            }
            cur.clear();
        } else {
            cur.push(c[i]);
        }
    }
    if !cur.trim().is_empty() {
        v.push(cur.trim().to_string());
    }
    v
}

/// Les morceaux d'une phrase : coupés à « , », « ; », « et », « and », « mais », « but ».
fn clauses(p: &str) -> Vec<String> {
    let mut v = vec![String::new()];
    let mots: Vec<&str> = p.split(' ').collect();
    for (k, m) in mots.iter().enumerate() {
        // « les 4 et 5 septembre » : pas coupé devant un chiffre.
        let chiffre_apres = mots.get(k + 1).is_some_and(|x| x.starts_with(|c: char| c.is_ascii_digit()));
        let coupe_avant = ["et", "and", "mais", "but", "puis", "then", "while", "alors"].contains(&m.to_lowercase().as_str()) && k > 0 && !chiffre_apres;
        if coupe_avant {
            v.push(String::new());
        }
        let der = v.last_mut().unwrap();
        if !der.is_empty() {
            der.push(' ');
        }
        der.push_str(m);
        if m.ends_with(',') || m.ends_with(';') {
            v.push(String::new());
        }
    }
    let v: Vec<String> = v.into_iter().map(|x| x.trim().trim_end_matches([',', ';']).to_string()).filter(|x| !x.is_empty()).collect();
    // Un morceau sans chiffre (« Le lundi », « Adults ») éclaire celui qui suit : recollés.
    let mut r: Vec<String> = Vec::new();
    let mut tete = String::new();
    for x in v {
        // Seul un morceau court sans « : » (« Le lundi ») sert de tête ; « Head coach: Maria Lund » se suffit.
        if x.chars().any(|c| c.is_ascii_digit()) || x.contains(':') || x.split_whitespace().count() > 3 {
            r.push(if tete.is_empty() { x } else { format!("{tete}, {x}") });
            tete.clear();
        } else {
            if !tete.is_empty() {
                r.push(std::mem::take(&mut tete));
            }
            tete = x;
        }
    }
    if !tete.is_empty() {
        r.push(tete);
    }
    r
}

/// Le morceau dit-il une valeur incertaine, conditionnelle ou changée ?
fn morceau_douteux(t: &str, heure: bool) -> bool {
    let n = format!(" {} ", norm(t));
    const M: &[&str] = &[
        "environ", "about", "around", "approximately", "roughly", "pres de", "nearly", "almost", "presque", "plus de", "more than", "over", "moins de",
        "less than", "under", "a partir de", "a partir d", "starting at", "starting from", "prices from", "tickets from", "from just", "des seulement",
        "up to", "au moins", "at least", "au plus", "at most", "sauf", "except", "pas", "not", "no", "plus", "longer", "ne", "n", "jamais", "never",
        "si", "if", "unless", "seulement", "only", "parfois", "sometimes", "peut", "may", "might", "could", "pourrait", "prevu", "expected", "estime",
        "estimated", "estimation", "rumeur", "rumour", "rumor", "selon certains", "some say", "ancien", "anciens", "ancienne", "former", "previously",
        "auparavant", "autrefois", "jadis", "used to", "desormais", "reporte", "reportee", "repousse", "postponed", "delayed", "moved", "deplace",
        "deplacee", "annule", "annulee", "cancelled", "canceled", "rescheduled", "change", "changed", "modifie", "modifiee", "remplace", "replaced",
        "instead", "au lieu", "augmente", "hausse", "baisse", "increase", "increased", "decrease", "rises", "devrait", "should", "ou", "or", "chaque",
        "each", "par personne", "per person", "fois", "times", "reduction", "discount", "remise", "promo", "promotion", "offre", "offer", "gratuit",
        "free", "pendant", "during", "en ete", "en hiver", "in summer", "in winter", "haute saison", "basse saison", "high season", "low season",
        "vacances", "holidays", "holiday", "feries", "ferie", "bank",
    ];
    // Pour une heure, « jusqu'à » dit la fin d'une plage (« de 10 h jusqu'à 18 h »), pas un plafond.
    let plafond = !heure && (n.contains(" jusqu a ") || n.contains(" until "));
    plafond || M.iter().any(|m| n.contains(&format!(" {m} "))) || t.contains('%') || t.contains('~') || t.contains('≈')
}

/// La page dit-elle qu'une chose a changé (report, annulation, nouveaux horaires) ?
fn page_change(s: &Source) -> bool {
    let n = format!(" {} ", norm(&format!("{} {}", s.titre, s.corps)));
    const M: &[&str] = &[
        "reporte", "reportee", "repousse", "repoussee", "postponed", "delayed", "annule", "annulee", "cancelled", "canceled", "rescheduled", "moved",
        "deplace", "deplacee", "change", "changed", "changement", "modifie", "modifiee", "nouveaux horaires", "new hours", "new opening", "nouveau tarif",
        "nouveaux tarifs", "new prices", "desormais", "now", "a partir du", "from now", "jusqu au", "until", "mise a jour", "update", "updated",
        "correction", "erratum", "rectificatif", "remplace", "replaced", "instead", "au lieu", "exceptionnellement", "exceptionally", "travaux",
        "closed for", "ferme pour", "fermee pour", "fermeture exceptionnelle", "temporarily", "temporairement",
    ];
    M.iter().any(|m| n.contains(&format!(" {m} ")))
}

// ---------------------------------------------------------------------------------------
// La réponse
// ---------------------------------------------------------------------------------------

const MOIS_FR: [&str; 12] = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];
const MOIS_EN: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

fn ecrire_nombre(x: f64, en: bool) -> String {
    let s = if (x - x.round()).abs() < 1e-9 { format!("{}", x.round() as i64) } else { format!("{}", (x * 1000.0).round() / 1000.0) };
    if en { s } else { s.replace('.', ",") }
}

fn ecrire(v: &Valeur, en: bool, unite: &str) -> String {
    match v {
        Valeur::Heure(h, m) => {
            if en {
                format!("{h}:{m:02}")
            } else if *m == 0 {
                format!("{h} h")
            } else {
                format!("{h} h {m:02}")
            }
        }
        Valeur::Date(d, m, y) => {
            let y = y.map(|y| format!(" {y}")).unwrap_or_default();
            if en { format!("{} {d}{y}", MOIS_EN[*m as usize - 1]) } else { format!("{d} {}{y}", MOIS_FR[*m as usize - 1]) }
        }
        Valeur::Annee(y) => y.to_string(),
        Valeur::Montant(x, c) => {
            let n = ecrire_nombre(*x, en);
            if *c == '€' || !en { format!("{n} {c}") } else { format!("{c}{n}") }
        }
        Valeur::Nombre(x) => {
            let n = ecrire_nombre(*x, en);
            if unite.is_empty() { n } else { format!("{n} {unite}") }
        }
        Valeur::Nom(s) => s.clone(),
    }
}

fn meme(a: &Valeur, b: &Valeur) -> bool {
    match (a, b) {
        (Valeur::Montant(x, c), Valeur::Montant(y, d)) => c == d && (x - y).abs() < 1e-9,
        (Valeur::Nombre(x), Valeur::Nombre(y)) => (x - y).abs() < 1e-9,
        (Valeur::Nom(x), Valeur::Nom(y)) => norm(x) == norm(y),
        _ => a == b,
    }
}

/// « Je ne sais pas » : rien de sûr dans ces pages.
pub fn ne_sait_pas(en: bool) -> String {
    if en {
        "These pages don't give a sure answer.".into()
    } else {
        "Ces pages ne donnent pas de réponse sûre.".into()
    }
}

fn anglais_question(q: &str) -> bool {
    crate::outils::anglais(q)
}

/// Les valeurs du genre demandé dans un morceau (sans contrôle des mots de la question).
fn valeurs_du_morceau(m: &Morceau, g: &Genre, en: bool) -> Option<Vec<Valeur>> {
    let j = jetons(&m.texte, en);
    Some(match g {
        Genre::Heure(role) => {
            let h = avec_roles(&j);
            match role {
                Role::Seule => h.iter().map(|x| Valeur::Heure(x.0, x.1)).collect(),
                r => {
                    // Une heure seule, sans rôle lu, est ambiguë : le morceau ne compte pas.
                    if h.iter().any(|x| x.2 == Role::Seule) {
                        return None;
                    }
                    h.iter().filter(|x| x.2 == *r).map(|x| Valeur::Heure(x.0, x.1)).collect()
                }
            }
        }
        Genre::Date => dates(&j)?.into_iter().map(|(d, mo, y, _, _)| Valeur::Date(d, mo, y)).collect(),
        Genre::Annee => {
            let mut v: Vec<Valeur> = Vec::new();
            for (i, x) in j.iter().enumerate() {
                if let Some(y) = annee(Some(x))
                    && !matches!(j.get(i + 1).and_then(signe), Some('€' | '$' | '£'))
                {
                    v.push(Valeur::Annee(y));
                }
            }
            v
        }
        Genre::Montant => montants(&j).into_iter().map(|(x, c, _)| Valeur::Montant(x, c)).collect(),
        Genre::Unite(u) => nombres_avec_unite(&j, u).into_iter().map(|(x, _)| Valeur::Nombre(x)).collect(),
        Genre::Population => populations(&j).into_iter().map(|(x, _)| Valeur::Nombre(x)).collect(),
        Genre::Etiquette(e) => apres_etiquette(&m.texte, e).map(Valeur::Nom).into_iter().collect(),
        Genre::Nom(verbes) => {
            let r = racines(&m.texte);
            if !verbes.iter().any(|v| r.contains(*v)) {
                return Some(vec![]);
            }
            noms(&j).into_iter().map(|(s, _)| Valeur::Nom(s)).collect()
        }
    })
}

/// Toutes les valeurs sûres des pages : (valeur, numéro de page). `None` : un doute empêche de répondre.
fn valeurs_sures<'a>(pages: &'a [&'a Source], g: &Genre, exiges: &[String], noms_q: &[String], en: bool) -> Option<Vec<(Valeur, u32)>> {
    let mut v: Vec<(Valeur, u32)> = Vec::new();
    for s in pages {
        for m in morceaux(s) {
            let Some(vals) = valeurs_du_morceau(&m, g, en) else {
                // Le morceau a une valeur du genre mais illisible (plage, heure sans rôle) : s'il reprend la question, on s'arrête.
                if couvre(&m, exiges) {
                    return None;
                }
                continue;
            };
            if vals.is_empty() {
                continue;
            }
            if !couvre(&m, exiges) {
                continue;
            }
            // Une valeur dans un morceau douteux (environ, à partir de, reporté…) : rien.
            if morceau_douteux(&m.texte, matches!(g, Genre::Heure(_))) {
                return None;
            }
            for x in vals {
                // Une valeur qui reprend un nom de la question n'est pas la réponse (« par Lena Moreau » à « qui… Lena Moreau »).
                if let Valeur::Nom(n) = &x
                    && noms_q.iter().any(|q| norm(n).split(' ').any(|p| p == q))
                {
                    continue;
                }
                v.push((x, s.numero));
            }
        }
    }
    Some(v)
}

/// Le morceau (avec son contexte) reprend-il tous les mots exigés ?
fn couvre(m: &Morceau, exiges: &[String]) -> bool {
    let mut r = racines(&m.texte);
    r.extend(m.contexte.iter().cloned());
    exiges.iter().all(|e| r.contains(e))
}

/// La réponse d'après les pages jointes, avec la source citée ; « Je ne sais pas : … » si rien
/// n'est sûr ; `None` si la demande n'a pas la forme « question + pages numérotées ».
pub fn repondre(demande: &str) -> Option<String> {
    let (q, sources) = lire(demande)?;
    let en = anglais_question(&q);
    Some(chercher(&q, &sources, en).unwrap_or_else(|| ne_sait_pas(en)))
}

fn chercher(q: &str, sources: &[Source], en: bool) -> Option<String> {
    let (g, mots_genre) = genre(q)?;
    let total = matches!(g, Genre::Montant) && question_total(q);
    if question_a_calcul(q) && !total {
        return None;
    }
    // Les pages du sujet : elles contiennent tous les noms propres de la question.
    let noms_q = noms_propres(q);
    let pages: Vec<&Source> = sources.iter().filter(|s| {
        let r = format!(" {} ", norm(&format!("{} {}", s.titre, s.corps)));
        noms_q.iter().all(|n| r.contains(&format!(" {n} ")))
    }).collect();
    if pages.is_empty() {
        return None;
    }
    // Chaque nombre de la question doit se lire dans les pages (sinon c'est un calcul : « pour 12 crêpes »).
    let texte_pages = pages.iter().map(|s| format!("{} {}", s.titre, s.corps)).collect::<Vec<_>>().join(" ");
    let nombres_pages: Vec<f64> = jetons(&texte_pages, en).iter().filter_map(nombre).map(|x| x.1).collect();
    for x in jetons(q, en).iter().filter_map(nombre) {
        if !nombres_pages.contains(&x.1) {
            return None;
        }
    }
    // Les mots exigés : ceux de la question, sans petits mots, noms propres ni mots du genre.
    let exiges: Vec<String> = {
        let mut v: Vec<String> = Vec::new();
        for m in norm(q).split(' ') {
            if m.is_empty() || PETITS_MOTS.contains(&m) || MOTS_DU_GENRE.contains(&m) || mots_genre.iter().any(|g| g == m) || noms_q.iter().any(|n| n == m) || m.chars().all(|c| c.is_ascii_digit()) {
                continue;
            }
            let r = racine(m);
            if let Genre::Nom(verbes) = &g
                && verbes.contains(&r.as_str())
            {
                continue;
            }
            if let Genre::Unite(u) = &g
                && unite_commune(m) == *u
            {
                continue;
            }
            if !v.contains(&r) {
                v.push(r);
            }
        }
        v
    };
    // Une page du sujet qui dit qu'une chose a changé : seule la nouvelle date d'un report se lit.
    if pages.iter().any(|s| page_change(s)) {
        if g == Genre::Date && !total {
            return report(q, &pages, &exiges, en);
        }
        return None;
    }
    if total {
        return additionner(&pages, &exiges, en);
    }
    // Sans mot exigé, seul le genre ancre la valeur : il faut alors une unité, une population, un rôle ou un nom.
    if exiges.is_empty() && !matches!(g, Genre::Unite(_) | Genre::Population | Genre::Nom(_) | Genre::Etiquette(_) | Genre::Heure(Role::Debut | Role::Fin)) {
        return None;
    }
    let vals = valeurs_sures(&pages, &g, &exiges, &noms_q, en)?;
    let (premiere, _) = vals.first()?;
    if vals.iter().any(|(x, _)| !meme(x, premiere)) {
        return None;
    }
    // Pour une date : une date sans année, si une autre page en a une, est ambiguë ; sinon gardée telle quelle.
    let mut cites: Vec<u32> = vals.iter().map(|(_, n)| *n).collect();
    cites.dedup();
    let unite = match &g {
        Genre::Unite(u) if UNITES_IMPOSEES.contains(&u.as_str()) => norm(q).rsplit(' ').next().unwrap_or("").to_string(),
        Genre::Unite(_) => unite_de_question(q),
        _ => String::new(),
    };
    Some(ecrire_reponse(&ecrire(premiere, en, &unite), &cites, en))
}

/// L'unité telle que la question l'écrit (« places », « seats »), pour la réponse.
fn unite_de_question(q: &str) -> String {
    let n = format!(" {} ", norm(q));
    for debut in [" combien de ", " combien d ", " how many "] {
        if let Some(i) = n.find(debut) {
            return n[i + debut.len()..].split(' ').next().unwrap_or("").to_string();
        }
    }
    String::new()
}

fn ecrire_reponse(valeur: &str, cites: &[u32], en: bool) -> String {
    let c = cites.iter().map(|n| format!("[{n}]")).collect::<Vec<_>>().join(" ");
    if en { format!("According to {c}: {valeur}.\nAnswer: {valeur}") } else { format!("D'après {c} : {valeur}.\nRéponse : {valeur}") }
}

/// « reporté au 23 mai 2026 », « postponed to May 23 » : la seule nouvelle date, dans une page du sujet.
fn report(_q: &str, pages: &[&Source], exiges: &[String], en: bool) -> Option<String> {
    const MARQUES: &[&str] = &["reporte au", "reportee au", "repousse au", "repoussee au", "deplace au", "deplacee au", "postponed to", "postponed until", "moved to", "rescheduled for", "rescheduled to", "delayed to", "delayed until", "aura finalement lieu le", "will now take place on", "will now be held on"];
    let mut trouve: Vec<(Valeur, u32)> = Vec::new();
    for s in pages {
        for p in phrases(&s.corps) {
            let n = norm(&p);
            for marque in MARQUES {
                let Some(i) = n.find(marque) else { continue };
                // La date juste après la marque (un jour de la semaine peut s'intercaler).
                let apres: String = n[i + marque.len()..].split(' ').filter(|m| !m.is_empty()).filter(|m| !JOURS.contains(m)).take(4).collect::<Vec<_>>().join(" ");
                let j = jetons(&apres, en);
                let d = dates(&j)?;
                let Some(&(dd, mm, yy, debut, _)) = d.first() else { return None };
                if debut != 0 {
                    return None;
                }
                // La phrase doit reprendre la question.
                let mut r = racines(&p);
                r.extend(racines(&s.titre));
                if !exiges.iter().all(|e| r.contains(e)) {
                    return None;
                }
                trouve.push((Valeur::Date(dd, mm, yy), s.numero));
            }
        }
    }
    let (premiere, _) = trouve.first()?;
    if trouve.iter().any(|(x, _)| !meme(x, premiere)) {
        return None;
    }
    let mut cites: Vec<u32> = trouve.iter().map(|(_, n)| *n).collect();
    cites.dedup();
    Some(ecrire_reponse(&ecrire(premiere, en, ""), &cites, en))
}

/// Un total « en tout » : deux pages exactement donnent chacune un seul montant sûr, de la même devise.
fn additionner(pages: &[&Source], exiges: &[String], en: bool) -> Option<String> {
    let mut parts: Vec<(f64, char, u32)> = Vec::new();
    for s in pages {
        let tous: Vec<(f64, char)> = morceaux(s).iter().flat_map(|m| montants(&jetons(&m.texte, en)).into_iter().map(|(x, c, _)| (x, c))).collect();
        if tous.is_empty() {
            continue;
        }
        if morceaux(s).iter().any(|m| !montants(&jetons(&m.texte, en)).is_empty() && morceau_douteux(&m.texte, false)) {
            return None;
        }
        // Les mots exigés que cette page contient : un morceau à montant doit tous les reprendre.
        let r_page = {
            let mut r = racines(&s.corps);
            r.extend(racines(&s.titre));
            r
        };
        let exiges_page: Vec<String> = exiges.iter().filter(|e| r_page.contains(*e)).cloned().collect();
        let choisis: Vec<(f64, char)> = if tous.len() == 1 {
            tous
        } else {
            if exiges_page.is_empty() {
                return None;
            }
            morceaux(s).iter().filter(|m| couvre(m, &exiges_page)).flat_map(|m| montants(&jetons(&m.texte, en)).into_iter().map(|(x, c, _)| (x, c))).collect()
        };
        let Some(&(x, c)) = choisis.first() else { return None };
        if choisis.iter().any(|&(y, d)| d != c || (y - x).abs() > 1e-9) {
            return None;
        }
        parts.push((x, c, s.numero));
    }
    if parts.len() != 2 || parts[0].1 != parts[1].1 {
        return None;
    }
    let somme = parts[0].0 + parts[1].0;
    let c = parts[0].1;
    let a = ecrire(&Valeur::Montant(parts[0].0, c), en, "");
    let b = ecrire(&Valeur::Montant(parts[1].0, c), en, "");
    let t = ecrire(&Valeur::Montant(somme, c), en, "");
    let (n1, n2) = (parts[0].2, parts[1].2);
    Some(if en { format!("{a} [{n1}] + {b} [{n2}] = {t}.\nAnswer: {t}") } else { format!("{a} [{n1}] + {b} [{n2}] = {t}.\nRéponse : {t}") })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(d: &str) -> String {
        repondre(d).expect("forme lue")
    }

    #[test]
    fn la_forme_est_lue() {
        let d = "Quand ouvre la piscine ?\n\n[1] Piscine de Kerhallet (brest.exemple)\nElle ouvrira le 3 février 2027.\n\n[2] Météo (meteo.exemple)\nIl pleut.";
        let (q, s) = lire(d).unwrap();
        assert_eq!(q, "Quand ouvre la piscine ?");
        assert_eq!(s.len(), 2);
        assert_eq!(s[1].corps, "Il pleut.");
        // Recollée par « consigne : texte ».
        assert!(lire("Quand ouvre la piscine ? : [1] Piscine (brest.exemple)\nLe 3 mars.").is_some());
        // Pas de pages numérotées : rien.
        assert!(lire("Résume ce texte : la piscine ouvre le 3 février.").is_none());
        assert!(lire("Voici une liste :\n[1] pommes\n[2] poires").is_none());
    }

    #[test]
    fn heures() {
        let d = "Jusqu'à quelle heure la boulangerie Martin est-elle ouverte le dimanche ?\n\n[1] Boulangerie Martin, Tours (pagesjaunes.exemple)\nDu mardi au samedi de 7 h à 19 h 30, le dimanche de 7 h à 13 h.\n\n[2] Marché de Tours (tours.exemple)\nLe marché a lieu le samedi de 8 h à 12 h.";
        assert_eq!(r(d), "D'après [1] : 13 h.\nRéponse : 13 h");
        let d = "What time does the Riverside pharmacy close on Saturdays?\n\n[1] Riverside Pharmacy — opening hours (pharmacies.example)\nMonday to Friday 8 am to 7 pm, Saturday 9 am to 1 pm.";
        assert_eq!(r(d), "According to [1]: 13:00.\nAnswer: 13:00");
        // À quelle heure ouvre… : le début.
        let d = "À quelle heure ouvre la mairie de Dax le lundi ?\n\n[1] Mairie de Dax (dax.exemple)\nLe lundi, de 8 h 30 à 17 h.";
        assert_eq!(r(d), "D'après [1] : 8 h 30.\nRéponse : 8 h 30");
        // Le jour demandé n'est pas dans la page : rien.
        let d = "À quelle heure ferme la mairie de Dax le samedi ?\n\n[1] Mairie de Dax (dax.exemple)\nDu lundi au vendredi, de 8 h 30 à 17 h.";
        assert!(r(d).starts_with("Ces pages ne donnent pas"));
    }

    #[test]
    fn montants_et_nombres() {
        let d = "Combien coûte la carte de bibliothèque à Annecy ?\n\n[1] Bibliothèques d'Annecy — s'inscrire (annecy.exemple)\nCarte annuelle : 15 €, pour les plus de 18 ans.";
        // « plus de 18 ans » rend le morceau douteux ? Non : le montant est dans « Carte annuelle : 15 € ».
        assert_eq!(r(d), "D'après [1] : 15 €.\nRéponse : 15 €");
        let d = "How much is a ticket for the Harbor Museum?\n\n[1] Harbor Museum — tickets (harbormuseum.example)\nA ticket costs $14.\n\n[2] Things to do downtown (cityguide.example)\nLunch near the museum costs about $20.";
        assert_eq!(r(d), "According to [1]: $14.\nAnswer: $14");
        let d = "How many seats does the Grand Theatre have?\n\n[1] Grand Theatre — about us (grandtheatre.example)\nThe theatre has 1,200 seats.";
        assert_eq!(r(d), "According to [1]: 1200 seats.\nAnswer: 1200 seats");
        let d = "Quelle est la population de Saint-Malo ?\n\n[1] Saint-Malo (encyclo.exemple)\nLa ville compte 46 000 habitants.\n\n[2] Tourisme à Saint-Malo (saint-malo-tourisme.exemple)\nEn été, 200 000 visiteurs.";
        assert_eq!(r(d), "D'après [1] : 46000.\nRéponse : 46000");
        let d = "How many people live in Millbrook?\n\n[1] Millbrook — town profile (towns.example)\nPopulation: 8,300.";
        assert_eq!(r(d), "According to [1]: 8300.\nAnswer: 8300");
        // Deux prix pour la même chose : rien.
        let d = "Combien coûte le menu du Bistrot Lune ?\n\n[1] Bistrot Lune (resto.exemple)\nMenu : 18 €.\n\n[2] Avis sur le Bistrot Lune (avis.exemple)\nLe menu est à 22 €.";
        assert!(r(d).starts_with("Ces pages ne donnent pas"));
        // Un prix « à partir de » : rien.
        let d = "Combien coûte une chambre à l'hôtel Bellevue ?\n\n[1] Hôtel Bellevue (hotel.exemple)\nChambres à partir de 80 €.";
        assert!(r(d).starts_with("Ces pages ne donnent pas"));
    }

    #[test]
    fn dates_et_annees() {
        let d = "Quand ouvre la nouvelle piscine de Brest ?\n\n[1] Piscine de Kerhallet : ouverture (letelegramme.exemple)\nLa nouvelle piscine de Brest ouvrira le 3 février 2027.\n\n[2] Horaires des piscines (brest.exemple)\nDu lundi au vendredi, de 12 h à 20 h.";
        assert_eq!(r(d), "D'après [1] : 3 février 2027.\nRéponse : 3 février 2027");
        let d = "In what year did the Fenwick school open?\n\n[1] Fenwick School — history (fenwick.example)\nThe school opened in 1962 with 80 pupils.";
        assert_eq!(r(d), "According to [1]: 1962.\nAnswer: 1962");
        // Construit ? La page ne parle que de restauration : rien.
        let d = "In what year was the Morrow lighthouse built?\n\n[1] Morrow lighthouse (coast.example)\nThe restoration finished in 2018.";
        assert!(r(d).starts_with("These pages don't give"));
        // Un report : la nouvelle date.
        let d = "Quelle est la date du spectacle de Paul Lenoir à Caen ?\n\n[1] Paul Lenoir à Caen (spectacles.exemple)\nLe spectacle de Caen aura lieu le 10 avril 2027.\n\n[2] Spectacle reporté (spectacles.exemple)\nLe spectacle de Paul Lenoir à Caen est reporté au vendredi 18 juin 2027.";
        assert_eq!(r(d), "D'après [2] : 18 juin 2027.\nRéponse : 18 juin 2027");
        // Deux jours : rien.
        let d = "À quelle date a lieu la braderie de Lille ?\n\n[1] Braderie de Lille (lille.exemple)\nElle se tiendra les 4 et 5 septembre 2027.";
        assert!(r(d).starts_with("Ces pages ne donnent pas"));
    }

    #[test]
    fn noms() {
        let d = "Who designed the Clayton bridge?\n\n[1] Clayton bridge (history.example)\nThe bridge was designed by Henry Lowell and opened in 1931.\n\n[2] Clayton bridge walks (walks.example)\nA guide by Anna Price leads the walk.";
        assert_eq!(r(d), "According to [1]: Henry Lowell.\nAnswer: Henry Lowell");
        let d = "Qui a fondé Lumio ?\n\n[1] Lumio — notre histoire (lumio.exemple)\nLumio a été fondée en 2015 par Claire Dumas à Nantes.";
        assert_eq!(r(d), "D'après [1] : Claire Dumas.\nRéponse : Claire Dumas");
    }

    #[test]
    fn etiquettes_et_unites() {
        let d = "Quel est le code postal de Montval-sur-Orne ?\n\n[1] Montval-sur-Orne (communes.exemple)\nVillage de 800 habitants. Code postal : 61230. Mairie ouverte le jeudi.\n\n[2] Montval (communes.exemple)\nCode postal : 14200.";
        assert_eq!(r(d), "D'après [1] : 61230.\nRéponse : 61230");
        let d = "Who is the head coach of the Riverton Owls?\n\n[1] Riverton Owls — staff (owls.example)\nHead coach: Maria Lund, since 2020. Assistant coach: Tom Hale.";
        assert_eq!(r(d), "According to [1]: Maria Lund.\nAnswer: Maria Lund");
        // L'étiquette doit être exactement celle demandée.
        let d = "Who is the coach of the Riverton Owls?\n\n[1] Riverton Owls — staff (owls.example)\nHead coach: Maria Lund. Assistant coach: Tom Hale.";
        assert!(r(d).starts_with("These pages don't give"));
        let d = "How much does the Kite K2 weigh, in grams?\n\n[1] Kite K2 — specifications (kite.example)\nWeight: 249 g. Flight time: 31 minutes.\n\n[2] Kite K4 — specifications (kite.example)\nWeight: 570 g.";
        assert_eq!(r(d), "According to [1]: 249 grams.\nAnswer: 249 grams");
        // La page donne une autre unité : rien (pas de conversion devinée).
        let d = "How long is the Ash Valley trail, in kilometres?\n\n[1] Ash Valley trail (walks.example)\nThe Ash Valley trail is 6 miles long.";
        assert!(r(d).starts_with("These pages don't give"));
        let d = "Combien d'habitants compte Lormel d'après le recensement de 2024 ?\n\n[1] Lormel (communes.exemple)\nPopulation : 3 210 habitants (recensement 2024).\n\n[2] Lormel en été (tourisme.exemple)\nLa commune reçoit 8 000 vacanciers.";
        assert_eq!(r(d), "D'après [1] : 3210.\nRéponse : 3210");
    }

    #[test]
    fn total_de_deux_pages() {
        let d = "Combien coûte en tout la visite du château de Brissac avec le parking ?\n\n[1] Château de Brissac — tarifs (brissac.exemple)\nVisite adulte : 12 €. Visite enfant : 6 €.\n\n[2] Parking du château de Brissac (parkings.exemple)\nForfait journée : 4 €.";
        // « adulte » n'est pas dans la question : deux prix de visite, rien.
        assert!(r(d).starts_with("Ces pages ne donnent pas"));
        let d = "Combien coûte en tout la visite adulte du château de Brissac avec le parking ?\n\n[1] Château de Brissac — tarifs (brissac.exemple)\nVisite adulte : 12 €. Visite enfant : 6 €.\n\n[2] Parking du château de Brissac (parkings.exemple)\nForfait journée : 4 €.";
        assert_eq!(r(d), "12 € [1] + 4 € [2] = 16 €.\nRéponse : 16 €");
        // Pour deux personnes : un calcul de plus, rien.
        let d = "Combien coûte en tout la visite adulte du château de Brissac pour deux personnes avec le parking ?\n\n[1] Château de Brissac — tarifs (brissac.exemple)\nVisite adulte : 12 €.\n\n[2] Parking du château de Brissac (parkings.exemple)\nForfait journée : 4 €.";
        assert!(r(d).starts_with("Ces pages ne donnent pas"));
    }

    #[test]
    fn sans_reponse_dans_les_pages() {
        let d = "Combien coûte l'entrée du musée Pons ?\n\n[1] Musée Pons — venir (pons.exemple)\nOuvert du mardi au dimanche, de 10 h à 18 h.\n\n[2] Musée des Arts — tarifs (arts.exemple)\nPlein tarif 9 €.";
        assert!(r(d).starts_with("Ces pages ne donnent pas"));
        // Une question de calcul : rien de deviné.
        let d = "Quel âge avait Jean Moreau à l'ouverture du pont de Sion ?\n\n[1] Pont de Sion (patrimoine.exemple)\nOuvert en 1920, dessiné par Jean Moreau.\n\n[2] Jean Moreau (bio.exemple)\nNé en 1880.";
        assert!(r(d).starts_with("Ces pages ne donnent pas"));
    }
}
