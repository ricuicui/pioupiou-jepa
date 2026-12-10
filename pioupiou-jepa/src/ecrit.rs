// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! L'écrit fidèle (01/12, demande de Tony : améliorer la pertinence de l'écriture) : un message, une annonce,
//! des consignes ou une liste, écrits avec les mots mêmes de la demande, en français et en anglais.
//!
//! - La demande doit annoncer la sorte (« SMS pour Bastien : … », « Petite annonce : … », « Liste à puces … avec … »,
//!   « Email my boss Gloria that … ») : tout ce qui suit est recopié, rien n'est inventé.
//! - Les contraintes sont lues à part (longueur, nombre de phrases ou de puces, mots à éviter, salutation, formule)
//!   et **vérifiées** sur le texte fini : une seule manquée, ou un mot de consigne pas compris, et il n'écrit rien.
//! - Un pronom qui parlerait du destinataire à la troisième personne (« je lui paie ») : rien.

/// Les contraintes de forme lues dans la demande.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Contraintes {
    pub max: Option<usize>,
    pub min: Option<usize>,
    pub phrases: Option<usize>,
    pub puces: Option<usize>,
    pub interdits: Vec<String>,
    pub salut: Option<String>,
    pub salutation: bool,
    pub formule: bool,
}

const SORTES: &[&str] = &[
    "sms", "texto", "mail", "e-mail", "email", "courriel", "lettre", "message", "mot", "annonce", "affichette", "affiche", "note", "notice", "réclamation", "relance", "invitation", "consignes", "liste",
    "texte", "carte", "avis", "letter", "text", "ad", "advert", "invite", "instructions", "list", "reminder", "complaint", "rules", "card", "reply", "réponse", "bullets",
];
/// Mots d'une tête de demande qui ne portent aucune information.
const TETE: &[&str] = &[
    "écris", "écrire", "ecris", "rédige", "redige", "rédiger", "fais", "fait", "faire", "moi", "prépare", "envoie", "un", "une", "le", "la", "les", "des", "du", "de", "d", "petit", "petite", "court", "courte",
    "très", "j", "ai", "besoin", "il", "me", "faut", "je", "veux", "voudrais", "peux", "tu", "m", "stp", "s'il", "te", "plaît", "svp", "polie", "poli", "sympa", "gentil", "gentille", "write", "draft", "make", "a", "an",
    "the", "i", "need", "can", "you", "please", "short", "quick", "small", "friendly", "polite", "little", "send", "leave", "me", "my", "for", "pour", "à", "puces", "bullet", "of", "chose", "choses", "things", "simple", "bref",
];
const PUCES: &[&str] = &["puces", "puce", "bullet", "bullets", "liste", "list"];
/// Mots qui parleraient du destinataire à la troisième personne.
const TIERS: &[&str] = &["lui", "leur", "elle", "elles", "ils", "him", "her", "them", "their", "they"];

fn mots(t: &str) -> Vec<String> {
    t.to_lowercase().replace('’', "'").split(|c: char| !c.is_alphanumeric() && c != '-').filter(|m| !m.is_empty()).map(String::from).collect()
}

fn nombre(m: &str) -> Option<usize> {
    m.parse().ok().or_else(|| ["zéro", "un", "deux", "trois", "quatre", "cinq", "six", "sept", "huit", "neuf", "dix"].iter().position(|x| *x == m)).or_else(|| {
        ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten"].iter().position(|x| *x == m)
    })
}

/// Les morceaux de la demande, chacun avec son signe de fin, coupés aux points, points-virgules et virgules (jamais dans
/// « 3,2 », « 19:15 », « St. Luke » ou un point suivi d'une minuscule).
fn morceaux(t: &str) -> Vec<(String, char)> {
    let c: Vec<char> = t.chars().collect();
    let (mut r, mut cours) = (vec![], String::new());
    let mut guillemets = false;
    for (i, &x) in c.iter().enumerate() {
        // Rien n'est coupé entre guillemets (« Madame, Monsieur »).
        match x {
            '«' | '“' => guillemets = true,
            '»' | '”' => guillemets = false,
            _ => {}
        }
        if guillemets {
            cours.push(x);
            continue;
        }
        let suivant = c.get(i + 1).copied().unwrap_or(' ');
        let fin = match x {
            '.' | '!' | '?' => suivant.is_whitespace() && {
                let dernier = cours.split_whitespace().last().unwrap_or("");
                let abrege = matches!(dernier, "M" | "Mr" | "Mrs" | "Ms" | "Dr" | "St" | "Ste" | "Mme" | "Mlle" | "Pr" | "Prof" | "No" | "n") || dernier.chars().count() == 1 && dernier.chars().all(char::is_uppercase);
                !abrege || i + 1 >= c.len()
            },
            ',' | ';' => suivant.is_whitespace(),
            '\n' => true,
            _ => false,
        };
        if fin {
            r.push((std::mem::take(&mut cours).trim().to_string(), x));
        } else {
            cours.push(x);
        }
    }
    r.push((cours.trim().to_string(), '.'));
    r.retain(|(m, _)| !m.is_empty());
    r
}

/// Lit une contrainte dans un morceau ; `false` : ce n'en est pas une.
fn contrainte(m: &str, c: &mut Contraintes) -> bool {
    let w = mots(m);
    let a = |l: &[&str]| w.iter().any(|x| l.contains(&x.as_str()));
    let chiffres: Vec<usize> = w.iter().filter_map(|x| nombre(x).filter(|_| x.chars().all(|c| c.is_ascii_digit()) || !matches!(x.as_str(), "un" | "one"))).collect();
    let mots_ = a(&["mots", "mot", "words", "word"]);
    let court = w.len() <= 14;
    if !court {
        return false;
    }
    // Les mots à éviter : « sans le mot bonheur », « n'emploie pas le mot désolé », « évite « x » et « y » », « don't use the word love ».
    let evite = a(&["sans", "évite", "évitez", "without", "avoid", "pas", "no", "not", "don"]) && chiffres.is_empty();
    if evite {
        let cites: Vec<String> = {
            let mut l = vec![];
            for (o, f) in [('«', '»'), ('“', '”'), ('"', '"')] {
                let mut reste = m;
                while let Some(i) = reste.find(o) {
                    let Some(j) = reste[i + o.len_utf8()..].find(f) else { break };
                    l.push(reste[i + o.len_utf8()..i + o.len_utf8() + j].trim().to_lowercase());
                    reste = &reste[i + o.len_utf8() + j + f.len_utf8()..];
                }
            }
            l
        };
        let apres: Vec<String> = match w.iter().rposition(|x| matches!(x.as_str(), "mot" | "mots" | "word" | "words")) {
            Some(i) => w[i + 1..].iter().filter(|x| !matches!(x.as_str(), "ni" | "et" | "ou" | "or" | "and" | "like" | "in" | "it" | "de" | "comme")).cloned().collect(),
            None if a(&["écris", "write", "say", "dis", "use"]) && a(&["don", "pas", "not", "n"]) => w.last().into_iter().cloned().collect(),
            None => vec![],
        };
        let l = if cites.is_empty() { apres } else { cites };
        if !l.is_empty() && l.len() <= 3 {
            c.interdits.extend(l);
            return true;
        }
    }
    // « commence par bonjour », « start with hey », « Begin with Dear Manager », « salutation au début ».
    if a(&["commence", "commencer", "commencez", "start", "begin", "starts"]) && a(&["par", "with"]) {
        if a(&["salutation", "greeting"]) {
            c.salutation = true;
        } else {
            let i = w.iter().position(|x| matches!(x.as_str(), "par" | "with")).unwrap_or(0);
            let s: Vec<&str> = m.split_whitespace().collect();
            let k = s.iter().position(|x| matches!(x.to_lowercase().trim_matches(|c: char| !c.is_alphanumeric()), "par" | "with")).unwrap_or(0);
            let texte = s[k + 1..].join(" ").trim_matches(|x: char| !x.is_alphanumeric()).to_string();
            if texte.is_empty() || w.len() - i > 5 {
                return false;
            }
            c.salut = Some(texte);
        }
        if a(&["finis", "finir", "end"]) && a(&["formule", "closing"]) {
            c.formule = true;
        }
        return chiffres.is_empty();
    }
    let politesse = a(&["formule", "closing"]);
    if politesse && w.len() <= 12 && !a(&["mots", "words"]) {
        c.formule = true;
        c.salutation |= a(&["salutation", "greeting"]);
        return true;
    }
    if (a(&["salutation"]) || a(&["greeting"])) && w.len() <= 6 {
        c.salutation = true;
        return true;
    }
    if a(&["compter", "counting"]) && w.len() <= 6 {
        return true;
    }
    // Les quantités.
    let quoi_mots = mots_ && !a(&["puce", "bullet"]);
    if quoi_mots && !chiffres.is_empty() && w.len() <= 10 {
        match (chiffres.as_slice(), a(&["entre", "between"]) || m.contains(" à ") || w.iter().any(|x| x == "to")) {
            ([x, y, ..], true) => {
                c.min = Some(*x.min(y));
                c.max = Some(*x.max(y));
            }
            ([n, ..], _) if suite(&w, "au moins") || suite(&w, "at least") || suite(&w, "minimum") || suite(&w, "no less than") || suite(&w, "not less than") || suite(&w, "pas moins de") || suite(&w, "or more") || suite(&w, "ou plus") => c.min = Some(*n),
            ([n, ..], _) if suite(&w, "moins de") || suite(&w, "less than") || suite(&w, "under") || suite(&w, "fewer than") => c.max = Some(n.saturating_sub(1)),
            ([n, ..], _) => c.max = Some(*n),
            _ => return false,
        }
        return true;
    }
    if a(&["phrases", "phrase", "sentences", "sentence"]) && chiffres.len() == 1 && w.len() <= 7 {
        c.phrases = Some(chiffres[0]);
        return true;
    }
    if a(&["puces", "puce", "bullets", "bullet"]) && chiffres.len() == 1 && w.len() <= 6 {
        c.puces = Some(chiffres[0]);
        return true;
    }
    false
}

fn suite(w: &[String], s: &str) -> bool {
    format!(" {} ", w.join(" ")).contains(&format!(" {s} "))
}

/// La demande sans ses contraintes, et les contraintes. Un morceau qui parle de mots, de phrases ou de style sans être
/// compris : `None`.
pub fn separer(demande: &str) -> Option<(String, Contraintes)> {
    let mut c = Contraintes::default();
    let l = morceaux(demande.trim());
    let mut r = String::new();
    let mut fin = ' ';
    let mut vu = false;
    for (i, (m, s)) in l.iter().enumerate() {
        // « max 40 mots et pas le mot super », « En 3 phrases et sans le mot X » : deux contraintes à la suite.
        let parts: Vec<&str> = m.split(" et ").flat_map(|x| x.split(" and ")).collect();
        let mut essai = c.clone();
        if i > 0 && (contrainte(m, &mut essai) && (parts.len() == 1 || !essai.interdits.is_empty() || essai.salut.is_some() || essai.formule || essai.max != c.max)) {
            // Plusieurs parties : chacune doit être comprise, ou l'ensemble d'un seul tenant.
            let mut par_parties = c.clone();
            if parts.len() > 1 && parts.iter().all(|p| contrainte(p.trim(), &mut par_parties)) {
                c = par_parties;
            } else {
                c = essai;
            }
            vu = true;
            continue;
        }
        let mut par_parties = c.clone();
        if i > 0 && parts.len() > 1 && parts.iter().all(|p| contrainte(p.trim(), &mut par_parties)) {
            c = par_parties;
            vu = true;
            continue;
        }
        let w = mots(m);
        // Une consigne à Pioupiou pas comprise (« finis poliment », « keep it light ») ne se recopie jamais.
        let d = w.first().map(String::as_str).unwrap_or("");
        if i > 0 && matches!(d, "finis" | "finir" | "termine" | "terminer" | "commence" | "commencer" | "utilise" | "emploie" | "évite" | "n'emploie" | "reste" | "garde" | "signe" | "end" | "start" | "begin" | "finish" | "use" | "avoid" | "keep" | "sign" | "make" | "be" | "ton" | "tone" | "style" | "sois" | "sans" | "without" | "pas" | "no" | "max" | "maximum" | "minimum" | "under" | "within") && w.len() <= 7 && (c != Contraintes::default() || i + 1 == l.len()) {
            return None;
        }
        if i > 0 && w.iter().any(|x| matches!(x.as_str(), "mots" | "words" | "phrases" | "sentences" | "puces" | "bullets" | "ton" | "tone" | "style" | "rime" | "poème" | "anglais" | "french" | "english" | "français")) && w.len() <= 9 && vu {
            return None;
        }
        if !r.is_empty() {
            r.push_str(if matches!(fin, ',' | ';') { &"," [..] } else { &"."[..] });
            r.push(' ');
        }
        r.push_str(m);
        fin = *s;
    }
    Some((r, c))
}

fn majuscule(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|x| x.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// Le nom à mettre après « Bonjour » : la dernière suite de mots à majuscule du destinataire, seulement si c'est une personne.
fn personne(a: &str) -> Option<String> {
    let w: Vec<&str> = a.split_whitespace().collect();
    let propre = |x: &str| x.chars().next().is_some_and(char::is_uppercase);
    let i = w.iter().position(|x| propre(x))?;
    // « la régie Castel », « the Harbor Inn » : un article juste devant le nom, sans virgule, c'est un organisme.
    if i >= 2 && matches!(w[0].to_lowercase().as_str(), "la" | "le" | "l'" | "les" | "the") && !w[i - 1].ends_with(',') && !matches!(w[i - 1].to_lowercase().as_str(), "docteur" | "dr" | "professeur" | "maître" | "doctor" | "professor" | "voisin" | "voisine") {
        return None;
    }
    if !w[i..].iter().all(|x| propre(x) || matches!(*x, "de" | "et" | "and")) || w[i..].len() > 4 {
        return None;
    }
    const ORGANISMES: &[&str] = &["mairie", "société", "entreprise", "compagnie", "magasin", "banque", "bank", "company", "council", "restaurant", "hôtel", "salle", "support", "librairie", "shop", "store", "agence", "école", "school", "service", "association", "club", "inn", "design", "catering", "bakery", "pizza", "chat", "team", "group", "équipe", "groupe", "manager", "pool", "gym", "university", "collège", "lycée", "clinique", "cabinet", "gîte", "camping"];
    if w.iter().any(|x| ORGANISMES.contains(&x.to_lowercase().trim_matches(','))) {
        return None;
    }
    Some(w[i..].join(" ").trim_matches(',').to_string())
}

/// Une tête « sorte [à quelqu'un | pour quelque chose] » : (destinataire, titre, est une liste). `None` : pas comprise.
fn tete(t: &str) -> Option<(String, String, bool, bool)> {
    let w: Vec<&str> = t.split_whitespace().collect();
    if w.len() > 14 || t.chars().any(|c| c == '?') {
        return None;
    }
    let nu = |x: &str| x.to_lowercase().replace('’', "'").trim_matches(|c: char| !c.is_alphanumeric()).to_string();
    let k = w.iter().position(|x| SORTES.contains(&nu(x).as_str()))?;
    // Avant la sorte : seulement des mots sans information.
    if !w[..k].iter().all(|x| nu(x).split(['\'', '-']).all(|y| y.is_empty() || TETE.contains(&y))) {
        return None;
    }
    let liste = w.iter().any(|x| PUCES.contains(&nu(x).as_str()));
    let mut reste: Vec<&str> = w[k + 1..].to_vec();
    while reste.first().is_some_and(|x| matches!(nu(x).as_str(), "à" | "a") && reste.get(1).is_some_and(|y| PUCES.contains(&nu(y).as_str())) || PUCES.contains(&nu(x).as_str())) {
        if PUCES.contains(&nu(reste[0]).as_str()) { reste.remove(0); } else { reste.drain(..2); }
    }
    if reste.is_empty() {
        return Some((String::new(), String::new(), liste, true));
    }
    let sorte = nu(w[k]);
    let consignes = matches!(sorte.as_str(), "consignes" | "instructions" | "liste" | "list" | "rules" | "bullets");
    let message = matches!(sorte.as_str(), "sms" | "texto" | "mail" | "e-mail" | "email" | "courriel" | "lettre" | "message" | "mot" | "note" | "letter" | "text" | "carte" | "card" | "reminder" | "relance" | "réclamation" | "complaint");
    let lien = nu(reste[0]);
    let suite = reste[1..].join(" ");
    // Un destinataire et un sujet mêlés (« aux collègues pour le cadeau de Pascal ») : on ne sait pas qui saluer.
    if message && reste[1..].iter().any(|x| matches!(nu(x).as_str(), "pour" | "for" | "about" | "qui" | "who" | "sur" | "on" | "after" | "après" | "de" | "from" | "d") && !x.chars().next().is_some_and(char::is_uppercase)) && reste.len() > 3 && personne(&suite).is_some() {
        return None;
    }
    if message && reste.get(1).is_some_and(|x| nu(x).ends_with("er") && x.chars().next().is_some_and(char::is_lowercase)) {
        return None;
    }
    match lien.as_str() {
        "à" | "au" | "aux" | "to" if message && !suite.is_empty() => Some((if lien == "aux" { format!("les {suite}") } else if lien == "au" { format!("le {suite}") } else { suite }, String::new(), liste, true)),
        "pour" | "for" if message && reste.len() <= 5 && !suite.is_empty() && !suite.chars().next().is_some_and(|c| c.is_ascii_digit()) && !nu(reste[1]).ends_with("er") && !matches!(nu(reste[1]).as_str(), "lui" | "dire" | "me" | "leur") => Some((suite, String::new(), liste, true)),
        "de" | "of" | "d" if !message && liste && reste.len() <= 4 => Some((String::new(), String::new(), liste, false)),
        "pour" | "for" if consignes && !suite.is_empty() => Some((String::new(), reste.join(" "), liste, false)),
        _ => None,
    }
}

/// Ce que la demande annonce : (destinataire, titre, corps, liste, message).
fn lire(t: &str) -> Option<(String, String, String, bool)> {
    // « … : … » (pas une heure « 19:15 »).
    if let Some(i) = t.match_indices(':').map(|x| x.0).find(|&i| t[i + 1..].starts_with(char::is_whitespace))
        && let Some((a, titre, liste, _)) = tete(t[..i].trim())
    {
        return Some((a, titre, t[i + 1..].trim().to_string(), liste));
    }
    // « Liste à puces … avec a, b et c », « bullet list … with … ».
    let bas = t.to_lowercase();
    for l in [" avec ", " with "] {
        if let Some(i) = bas.find(l).filter(|_| bas.len() == t.len())
            && let Some((a, titre, true, _)) = tete(t[..i].trim())
        {
            return Some((a, titre, t[i + l.len()..].trim().to_string(), true));
        }
    }
    // « message pour Yann, on décale le tennis », « a note for my roommate Jess, please take the bins out ».
    if let Some((h, c)) = t.split_once(", ")
        && let Some((a, titre, false, true)) = tete(h.trim())
        && !a.is_empty()
        && titre.is_empty()
    {
        let d = mots(c).first().cloned().unwrap_or_default();
        if matches!(d.as_str(), "je" | "j" | "on" | "nous" | "il" | "la" | "le" | "les" | "mon" | "ma" | "mes" | "notre" | "i" | "we" | "the" | "my" | "our" | "please" | "party" | "merci") {
            return Some((a, titre, c.trim().to_string(), false));
        }
    }
    // « Email my boss Gloria that I have the flu », « Write a quick text to Megan saying my bus is stuck ».
    for l in [" saying that ", " saying ", " that "] {
        let Some(i) = bas.find(l).filter(|_| bas.len() == t.len()) else { continue };
        let (h, c) = (t[..i].trim(), t[i + l.len()..].trim());
        let d = mots(c).first().cloned().unwrap_or_default();
        if !matches!(d.as_str(), "i" | "we" | "my" | "our" | "the") {
            continue;
        }
        if let Some((a, titre, false, true)) = tete(h)
            && titre.is_empty()
        {
            return Some((a, titre, c.to_string(), false));
        }
        for v in ["email ", "text ", "message ", "tell "] {
            if let Some(a) = h.to_lowercase().strip_prefix(v).map(|_| h[v.len()..].trim())
                && a.split_whitespace().count() <= 5
            {
                return Some((a.to_string(), String::new(), c.to_string(), false));
            }
        }
    }
    None
}

/// Les éléments d'une énumération (« du lait, des œufs, du beurre et des pommes »).
fn elements(t: &str) -> Vec<String> {
    let mut v: Vec<String> = t.trim_end_matches('.').split([';', ',']).map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
    if let Some(d) = v.pop() {
        match d.split_once(" et ").or_else(|| d.split_once(" and ")) {
            Some((x, y)) if !x.trim().is_empty() && !y.trim().is_empty() && !d.starts_with("et ") => v.extend([x.trim().to_string(), y.trim().to_string()]),
            _ => v.push(d),
        }
    }
    v.into_iter()
        .map(|x| {
            let y = x.strip_prefix("et ").or_else(|| x.strip_prefix("and ")).unwrap_or(&x).trim();
            let y = ["du ", "de la ", "des ", "de l'", "de l’"].iter().find_map(|p| y.strip_prefix(p)).unwrap_or(y);
            majuscule(y)
        })
        .collect()
}

fn phrases(t: &str) -> Vec<String> {
    let (mut r, mut cours) = (vec![], String::new());
    for (m, s) in morceaux(t) {
        if !cours.is_empty() {
            cours.push_str(", ");
        }
        cours.push_str(&m);
        if !matches!(s, ',' | ';') {
            r.push(std::mem::take(&mut cours));
        }
    }
    if !cours.is_empty() {
        r.push(cours);
    }
    r
}

/// Coupe une phrase en deux devant une proposition entière (« …, il fait 14 degrés »), pour atteindre `n` phrases.
fn atteindre(mut p: Vec<String>, n: usize) -> Option<Vec<String>> {
    const SUJETS: &[&str] = &["je", "j", "on", "nous", "il", "elle", "c", "ça", "i", "we", "it", "this", "the", "mon", "ma", "notre", "la", "le", "les", "my", "our", "lessons", "réponse", "départ"];
    while p.len() < n {
        let mut fait = false;
        'cherche: for k in 0..p.len() {
            for (i, _) in p[k].clone().match_indices(", ") {
                let (a, b) = (p[k][..i].to_string(), p[k][i + 2..].to_string());
                let w = mots(&b);
                let sujet = w.first().is_some_and(|x| SUJETS.contains(&x.as_str()));
                if sujet && w.len() >= 4 && mots(&a).len() >= 3 {
                    p[k] = a;
                    p.insert(k + 1, b);
                    fait = true;
                    break 'cherche;
                }
            }
        }
        if !fait {
            return None;
        }
    }
    (p.len() == n).then_some(p)
}

/// Le texte demandé, écrit avec les mots de la demande, ou rien.
pub fn ecrire(demande: &str) -> Option<String> {
    if demande.contains('\n') || demande.split_whitespace().count() > 90 {
        return None;
    }
    let en = crate::outils::anglais(demande);
    let (reste, c) = separer(demande)?;
    let (a, titre, corps, liste) = lire(&reste)?;
    if corps.split_whitespace().count() < 2 || corps.contains(|x: char| matches!(x, '«' | '»')) {
        return None;
    }
    // « … en 5 puces », « … in 4 bullets » dans la tête : une contrainte, pas un titre.
    let mut c = c;
    let titre = {
        let w: Vec<&str> = titre.split_whitespace().collect();
        match w.iter().position(|x| matches!(mots(x).first().map(String::as_str), Some("puces" | "bullets"))) {
            Some(i) if i >= 2 => {
                c.puces = nombre(&w[i - 1].to_lowercase());
                w[..i - 2].join(" ")
            }
            Some(_) => return None,
            None => titre,
        }
    };
    let tiers = mots(&corps).iter().any(|m| TIERS.contains(&m.as_str()));
    if tiers && !a.is_empty() {
        return None;
    }
    // Une consigne glissée dans le corps (« dis-lui », « demande-lui », « propose »…) ne se recopie pas.
    let premier = mots(&corps).first().and_then(|m| m.split('-').next().map(String::from)).unwrap_or_default();
    if matches!(premier.as_str(), "dis" | "dire" | "demande" | "demander" | "explique" | "propose" | "offer" | "ask" | "tell" | "remercie" | "thank" | "félicite" | "say" | "mention" | "rappelle" | "rappeler") {
        return None;
    }
    let mut lignes: Vec<String> = Vec::new();
    let puces = liste || c.puces.is_some();
    if !titre.is_empty() {
        lignes.push(format!("{} :", majuscule(&titre)).replace(" :", if en { ":" } else { " :" }));
    }
    if puces {
        let e = elements(&corps);
        if e.len() < 2 || c.puces.is_some_and(|n| n != e.len()) || c.phrases.is_some() {
            return None;
        }
        lignes.extend(e.iter().map(|x| format!("- {x}")));
    } else {
        let p = phrases(&corps);
        let p = match c.phrases {
            Some(n) => atteindre(p, n)?,
            None => p,
        };
        if !titre.is_empty() && p.len() == 1 && mots(&p[0]).len() < 3 {
            return None;
        }
        lignes.push(p.iter().map(|x| format!("{}.", majuscule(x.trim_end_matches('.')))).collect::<Vec<_>>().join(" "));
    }
    let nom = personne(&a);
    let mut tete: Vec<String> = Vec::new();
    if !a.is_empty() && nom.is_none() && a.split_whitespace().any(|x| x.chars().next().is_some_and(char::is_uppercase)) {
        tete.push(if en { format!("To: {a}") } else { format!("À l'attention de : {a}") });
    }
    let saluer = !a.is_empty() || c.salutation || c.salut.is_some();
    if saluer {
        tete.push(match (&c.salut, &nom) {
            (Some(s), Some(n)) if !s.to_lowercase().contains(&n.to_lowercase()) && s.split_whitespace().count() == 1 => format!("{} {n},", majuscule(s)),
            (Some(s), _) => format!("{},", majuscule(s)),
            (None, Some(n)) => if en { format!("Hello {n},") } else { format!("Bonjour {n},") },
            (None, None) => if en { "Hello,".into() } else { "Bonjour,".into() },
        });
    }
    let fin = if c.formule { vec![if en { "Kind regards,".to_string() } else { "Cordialement,".to_string() }] } else { vec![] };
    let politesses: &[&str] = if en { &["Thank you in advance for your reply.", "Please let me know if you have any questions."] } else { &["Je vous remercie par avance de votre réponse.", "N'hésitez pas à me contacter si besoin."] };
    for k in 0..=politesses.len() {
        if k > 0 && (puces || a.is_empty() || c.phrases.is_some() || c.min.is_none()) {
            break;
        }
        let mut l = tete.clone();
        l.extend(lignes.clone());
        l.extend(politesses[..k].iter().map(|s| s.to_string()));
        l.extend(fin.clone());
        let t = l.join("\n");
        if tient(&t, &c, puces) {
            return Some(t);
        }
    }
    // Trop long : sans la salutation que personne n'a demandée.
    if c.max.is_some() && saluer && !c.salutation && c.salut.is_none() {
        let mut l = lignes.clone();
        l.extend(fin);
        let t = l.join("\n");
        if nom.is_none() && tient(&t, &c, puces) {
            return Some(t);
        }
    }
    None
}

/// Le texte respecte-t-il chaque contrainte ?
fn tient(t: &str, c: &Contraintes, puces: bool) -> bool {
    let n = t.split_whitespace().count();
    let bas = format!(" {} ", mots(t).join(" "));
    c.max.is_none_or(|m| n <= m)
        && c.min.is_none_or(|m| n >= m)
        && c.interdits.iter().all(|x| !bas.contains(&format!(" {} ", mots(x).join(" "))))
        && (!puces || c.puces.is_none_or(|k| t.lines().filter(|l| l.starts_with("- ")).count() == k))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recopie_et_contraintes() {
        assert_eq!(ecrire("Fais-moi un SMS pour Julien : les clés sont chez la gardienne.").as_deref(), Some("Bonjour Julien,\nLes clés sont chez la gardienne."));
        assert_eq!(ecrire("Fais une liste de courses avec du riz, des poires, du sel et des citrons.").as_deref(), Some("- Riz\n- Poires\n- Sel\n- Citrons"));
        assert_eq!(ecrire("Petite annonce : je vends une table ronde, 60 euros.").as_deref(), Some("Je vends une table ronde, 60 euros."));
        let t = ecrire("Mail à mon propriétaire, M. Roux : le radiateur fuit depuis mardi. Maximum 30 mots, finis par une formule de politesse.").unwrap();
        assert!(t.starts_with("Bonjour M. Roux,") && t.ends_with("Cordialement,"), "{t}");
        assert_eq!(ecrire("Email my boss Gina that I have the flu and can't come in until Friday.").as_deref(), Some("Hello Gina,\nI have the flu and can't come in until Friday."));
    }

    #[test]
    fn au_doute_rien() {
        // Trop long, mot interdit recopié, nombre de puces faux, tiers, consigne dans le corps, demande sans sorte.
        for d in [
            "SMS pour Julien : les clés sont chez la gardienne du deuxième étage. 5 mots max.",
            "Message à Léa : on se voit mardi, c'est urgent. N'emploie pas le mot urgent.",
            "Consignes pour le chat : croquettes le matin, litière le soir. Sous forme de 5 puces.",
            "SMS à Océane : je lui paie 15 euros samedi.",
            "Mail à Paul : remercie-le pour hier.",
            "Courriel à Nadia : je passe lundi à 9 h. Max 80 mots, finis poliment.",
            "Note pour Chloé : coucher à 8 h pour Max. No less than 30 words.",
            "le train : il part à 8 h",
            "Résume ce texte : la réunion est à 15 h.",
        ] {
            assert_eq!(ecrire(d), None, "{d}");
        }
    }
}
