// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Réponse en JSON : « Donne un objet JSON avec les clés nom, age et ville pour : « … » ».
//! Les clés sont remplies avec ce que relève l'extracteur dans le texte cité (un nom, une
//! ville) et avec des valeurs lues sûrement : un âge (« 34 ans »), une année, un montant, une
//! date (AAAA-MM-JJ), une heure (HH:MM), des adresses e-mail, un nombre suivi du nom de la clé
//! (« 412 pages » pour la clé pages). Pioupiou ne répond que si chaque valeur est sûre : la
//! forme de la demande est connue mot à mot, chaque clé a un sens connu, chaque valeur est
//! seule de sa sorte dans le texte, aucun nom propre ni aucun nombre du texte n'est laissé de
//! côté. Sinon : rien (`None`).

use std::collections::BTreeMap;

use crate::extracteur::Extracteur;

/// Ce que veut dire une clé.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Sens {
    /// Le nom d'une personne (personne, client ou destinataire pour l'extracteur).
    Personne,
    /// Une ville (ville ou lieu pour l'extracteur).
    Ville,
    /// Un âge en années, nombre.
    Age,
    /// Une année (quatre chiffres), nombre.
    Annee,
    /// Un montant en euros ou en dollars, nombre (seulement si la demande dit « nombre »).
    Montant,
    /// Une date, écrite AAAA-MM-JJ (seulement si la demande donne ce format).
    Date,
    /// Une heure, écrite HH:MM (seulement si la demande donne ce format).
    Heure,
    /// Une adresse e-mail (la seule du texte).
    Email,
    /// Toutes les adresses e-mail du texte, dans l'ordre.
    Emails,
    /// Un nombre suivi du nom de la clé (« 412 pages » pour « pages (nombre) »).
    NombreDe,
}

const CLES: &[(&str, Sens)] = &[
    ("nom", Sens::Personne),
    ("name", Sens::Personne),
    ("nom_complet", Sens::Personne),
    ("full_name", Sens::Personne),
    ("personne", Sens::Personne),
    ("person", Sens::Personne),
    ("client", Sens::Personne),
    ("customer", Sens::Personne),
    ("contact", Sens::Personne),
    ("ville", Sens::Ville),
    ("city", Sens::Ville),
    ("town", Sens::Ville),
    ("age", Sens::Age),
    ("âge", Sens::Age),
    ("annee", Sens::Annee),
    ("année", Sens::Annee),
    ("year", Sens::Annee),
    ("montant", Sens::Montant),
    ("prix", Sens::Montant),
    ("amount", Sens::Montant),
    ("price", Sens::Montant),
    ("email", Sens::Email),
    ("e_mail", Sens::Email),
    ("mail", Sens::Email),
    ("courriel", Sens::Email),
    ("adresse_mail", Sens::Email),
    ("adresse_email", Sens::Email),
    ("email_address", Sens::Email),
    ("emails", Sens::Emails),
    ("e_mails", Sens::Emails),
    ("mails", Sens::Emails),
    ("courriels", Sens::Emails),
    ("adresses_mail", Sens::Emails),
    ("adresses_email", Sens::Emails),
    ("email_addresses", Sens::Emails),
];

/// Clés de date et d'heure : le nom seul, sans complément (« date_retour » se calcule peut-être).
const CLES_DATE: &[&str] = &["date"];
const CLES_HEURE: &[&str] = &["heure", "time", "horaire"];

/// Clés qui changent le sens de « nom » (prénom et nom séparés) : rien.
const CLES_PIEGES: &[&str] = &["prenom", "prénom", "first_name", "firstname", "last_name", "lastname", "surname", "nom_de_famille"];

/// L'indication entre parenthèses après une clé.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Indication {
    Aucune,
    Nombre,
    Date,
    Heure,
}

/// Une clé demandée, avec son indication entre parenthèses (« nombre », « format AAAA-MM-JJ »).
#[derive(Debug, PartialEq)]
struct Cle {
    nom: String,
    indication: Indication,
}

/// La demande lue : les clés dans l'ordre, et le texte cité.
#[derive(Debug, PartialEq)]
struct Demande {
    cles: Vec<Cle>,
    texte: String,
}

/// Débuts de demande connus, en minuscules ; la liste des clés suit.
const DEBUTS: &[&str] = &[
    "donne un objet json avec les clés ",
    "donne un objet json avec la clé ",
    "donne-moi un objet json avec les clés ",
    "renvoie un objet json avec les clés ",
    "rends un objet json avec les clés ",
    "écris un objet json avec les clés ",
    "fais un objet json avec les clés ",
    "return a json object with keys ",
    "return a json object with the keys ",
    "return a json object with the key ",
    "give a json object with keys ",
    "give me a json object with keys ",
    "give a json object with the keys ",
    "output a json object with keys ",
    "write a json object with keys ",
];

/// Lit « <début> k1, k2 et k3 pour : « texte » » ; toute autre forme : `None`.
fn lire(demande: &str) -> Option<Demande> {
    let d = demande.trim();
    let bas = d.to_lowercase();
    let debut = DEBUTS.iter().find(|p| bas.starts_with(*p))?;
    // On coupe l'original après autant de caractères que le début reconnu.
    let n = debut.chars().count();
    let original = &d[d.char_indices().nth(n)?.0..];
    // La liste des clés s'arrête à « pour : » / « for: ».
    let (liste, texte) = ["pour :", "pour:", "for:", "for :"].iter().find_map(|s| original.find(s).map(|i| (&original[..i], &original[i + s.len()..])))?;
    let texte = cite(texte.trim())?;
    let cles = lire_cles(liste.trim())?;
    Some(Demande { cles, texte })
}

/// Le texte entre guillemets, seul (un point final toléré après).
fn cite(t: &str) -> Option<String> {
    let t = t.strip_suffix('.').unwrap_or(t).trim_end();
    let (ouvre, ferme) = [("«", "»"), ("\"", "\""), ("“", "”")].into_iter().find(|(o, _)| t.starts_with(o))?;
    let dedans = t.strip_prefix(ouvre)?.strip_suffix(ferme)?.trim();
    // Pas un deuxième texte cité, pas de guillemet à l'intérieur.
    if dedans.is_empty() || dedans.contains(ouvre) || dedans.contains(ferme) {
        return None;
    }
    Some(dedans.to_string())
}

/// Coupe la liste des clés sur « , », « et », « and », jamais dans une parenthèse.
fn couper_cles(liste: &str) -> Option<Vec<String>> {
    let mut morceaux = Vec::new();
    let mut courant = String::new();
    let mut profondeur = 0i32;
    let c: Vec<char> = liste.chars().collect();
    let mut i = 0;
    while i < c.len() {
        let reste: String = c[i..].iter().take(5).collect();
        if profondeur == 0 && (c[i] == ',' || reste.starts_with(" et ") || reste.starts_with(" and ")) {
            morceaux.push(std::mem::take(&mut courant));
            i += if c[i] == ',' { 1 } else if reste.starts_with(" et ") { 4 } else { 5 };
            continue;
        }
        match c[i] {
            '(' => profondeur += 1,
            ')' => profondeur -= 1,
            _ => {}
        }
        if profondeur < 0 || profondeur > 1 {
            return None;
        }
        courant.push(c[i]);
        i += 1;
    }
    morceaux.push(courant);
    (profondeur == 0).then_some(morceaux.into_iter().map(|m| m.trim().to_string()).filter(|m| !m.is_empty()).collect())
}

/// L'indication entre parenthèses, si elle est connue.
fn indication(i: &str) -> Option<Indication> {
    let i = i.trim().to_lowercase();
    let i = i.strip_prefix("format ").unwrap_or(&i).trim();
    Some(match i {
        "texte" | "text" => Indication::Aucune,
        "nombre" | "number" => Indication::Nombre,
        "aaaa-mm-jj" | "yyyy-mm-dd" => Indication::Date,
        "hh:mm" | "hh:mm, 24 h" | "hh:mm, sur 24 h" | "hh:mm, 24-hour clock" | "hh:mm, 24h" => Indication::Heure,
        _ => return None,
    })
}

/// « nom, age (nombre) et ville » → les clés. Une indication inconnue entre parenthèses : `None`.
fn lire_cles(liste: &str) -> Option<Vec<Cle>> {
    let morceaux = couper_cles(liste)?;
    if morceaux.is_empty() {
        return None;
    }
    let mut cles = Vec::new();
    for m in morceaux {
        let (nom, ind) = match m.split_once('(') {
            Some((n, i)) => (n.trim().to_string(), indication(i.strip_suffix(')')?)?),
            None => (m.clone(), Indication::Aucune),
        };
        let nom = nom.trim_matches(['"', '«', '»', ' ']).to_string();
        if nom.is_empty() || !nom.chars().all(|c| c.is_alphanumeric() || c == '_') {
            return None;
        }
        if cles.iter().any(|c: &Cle| c.nom == nom) {
            return None;
        }
        cles.push(Cle { nom, indication: ind });
    }
    Some(cles)
}

/// Le sens d'une clé, d'après son nom et son indication.
fn sens(cle: &Cle) -> Option<Sens> {
    let bas = cle.nom.to_lowercase();
    match cle.indication {
        Indication::Date => return CLES_DATE.contains(&bas.as_str()).then_some(Sens::Date),
        Indication::Heure => return CLES_HEURE.contains(&bas.as_str()).then_some(Sens::Heure),
        _ => {}
    }
    if let Some((_, s)) = CLES.iter().find(|(k, _)| *k == bas) {
        return Some(*s);
    }
    // « pages (nombre) » : un nombre suivi du mot de la clé, si la clé est un seul mot.
    (cle.indication == Indication::Nombre && bas.chars().count() >= 3 && bas.chars().all(char::is_alphabetic)).then_some(Sens::NombreDe)
}

/// Les mots du texte avec leur position en octets, sans la ponctuation collée.
fn mots_positions(t: &str) -> Vec<(usize, usize, &str)> {
    let mut r = Vec::new();
    let mut debut = None;
    for (i, c) in t.char_indices().chain(std::iter::once((t.len(), ' '))) {
        let dans = c.is_alphanumeric() || c == '-' || c == '\'' || c == '’' || c == '.';
        match (dans, debut) {
            (true, None) => debut = Some(i),
            (false, Some(d)) => {
                let m = t[d..i].trim_end_matches('.');
                if !m.is_empty() {
                    r.push((d, d + m.len(), m));
                }
                debut = None;
            }
            _ => {}
        }
    }
    r
}

/// Les morceaux sans espace du texte (« 14:30 », « 09/10/2026 », « ana@x.fr »), positions en octets,
/// sans la ponctuation autour.
fn morceaux(t: &str) -> Vec<(usize, usize, &str)> {
    let mut r = Vec::new();
    let mut debut = None;
    for (i, c) in t.char_indices().chain(std::iter::once((t.len(), ' '))) {
        let coupe = c.is_whitespace() || matches!(c, ',' | ';' | '(' | ')' | '«' | '»' | '"' | '<' | '>' | '!' | '?');
        match (coupe, debut) {
            (false, None) => debut = Some(i),
            (true, Some(d)) => {
                let m = t[d..i].trim_end_matches(['.', ':']);
                if !m.is_empty() {
                    r.push((d, d + m.len(), m));
                }
                debut = None;
            }
            _ => {}
        }
    }
    r
}

fn majuscule(m: &str) -> bool {
    m.chars().next().is_some_and(char::is_uppercase)
}

/// Un nom propre : 1 à 3 mots à majuscule, sans chiffre ni civilité.
fn nom_propre(v: &str) -> bool {
    const CIVILITES: &[&str] = &["M.", "Mme", "Mlle", "Mr", "Mr.", "Mrs", "Mrs.", "Ms", "Ms.", "Dr", "Dr.", "Me", "Pr"];
    let mots: Vec<&str> = v.split_whitespace().collect();
    (1..=3).contains(&mots.len())
        && mots.iter().all(|m| majuscule(m) && m.chars().all(|c| c.is_alphabetic() || c == '-' || c == '\''))
        && !CIVILITES.contains(&mots[0])
}

/// Mots de début de phrase qui ne sont pas des noms (« Le client … », « Contact : … »).
const DEBUTS_DE_PHRASE: &[&str] = &[
    "Le", "La", "Les", "L'", "Un", "Une", "Des", "Ce", "Cette", "Mon", "Ma", "Mes", "Notre", "Nos", "Il", "Elle", "On", "Nous", "Message", "Contact", "Client",
    "Fiche", "Inscription", "The", "A", "An", "This", "My", "Our", "He", "She", "We", "They", "Contact", "Customer", "Record", "Signed",
];

/// Un nombre entier seul, sans signe ni décimales.
fn entier(m: &str) -> Option<u32> {
    (!m.is_empty() && m.len() <= 4 && m.chars().all(|c| c.is_ascii_digit())).then(|| m.parse().ok()).flatten()
}

/// Tous les nombres écrits en chiffres dans le texte (mots contenant un chiffre).
fn mots_chiffres(t: &str) -> Vec<String> {
    t.split(|c: char| !(c.is_ascii_digit() || c == ',' || c == '.'))
        .map(|m| m.trim_matches([',', '.']))
        .filter(|m| m.chars().any(|c| c.is_ascii_digit()))
        .map(String::from)
        .collect()
}

/// Les suites de chiffres du texte, positions en octets.
fn suites_de_chiffres(t: &str) -> Vec<(usize, usize)> {
    let mut r = Vec::new();
    let mut debut = None;
    for (i, c) in t.char_indices().chain(std::iter::once((t.len(), ' '))) {
        match (c.is_ascii_digit(), debut) {
            (true, None) => debut = Some(i),
            (false, Some(d)) => {
                r.push((d, i));
                debut = None;
            }
            _ => {}
        }
    }
    r
}

/// L'âge : un seul « N ans » / « N years old », et c'est le seul nombre de ce genre.
fn age(t: &str) -> Option<u32> {
    age_place(t).map(|(n, _)| n)
}

fn age_place(t: &str) -> Option<(u32, (usize, usize))> {
    let mots = mots_positions(t);
    let bas: Vec<String> = mots.iter().map(|m| m.2.to_lowercase()).collect();
    let mut trouves = Vec::new();
    for i in 0..bas.len() {
        // « 29-year-old » se lit « 29 year old ».
        let parts: Vec<&str> = bas[i].split('-').collect();
        let (n, suite): (Option<u32>, Vec<&str>) = if parts.len() > 1 { (entier(parts[0]), parts[1..].to_vec()) } else { (entier(&bas[i]), bas[i + 1..].iter().take(2).map(String::as_str).collect()) };
        let Some(n) = n else { continue };
        let ans = suite.first().is_some_and(|w| *w == "ans" || *w == "an");
        let years = suite.first().is_some_and(|w| *w == "years" || *w == "year") && suite.get(1) == Some(&"old");
        if ans || years {
            let fin = if parts.len() > 1 { mots[i].1 } else { mots[(i + suite.len().min(if ans { 1 } else { 2 })).min(mots.len() - 1)].1 };
            trouves.push((n, (mots[i].0, fin)));
        }
    }
    // « 3 ans de contrat » n'est pas un âge : un seul âge possible, et plausible.
    match trouves.as_slice() {
        [(n, p)] if (1..=120).contains(n) => Some((*n, *p)),
        _ => None,
    }
}

/// L'année : le seul nombre du texte, de quatre chiffres entre 1000 et 2999.
fn annee(t: &str) -> Option<u32> {
    match mots_chiffres(t).as_slice() {
        [m] => entier(m).filter(|n| (1000..=2999).contains(n) && m.len() == 4),
        _ => None,
    }
}

/// Le montant : le seul nombre du texte, collé à « € », « euros » ou précédé de « $ ».
fn montant(t: &str, valeur_extracteur: Option<&String>) -> Option<u32> {
    let chiffres = mots_chiffres(t);
    let [m] = chiffres.as_slice() else { return None };
    let n = entier(m)?;
    let v = valeur_extracteur?;
    let bas = v.to_lowercase();
    let devise = bas.ends_with('€') || bas.ends_with("euros") || bas.ends_with("euro") || bas.starts_with('$') || bas.ends_with("dollars");
    (devise && bas.contains(m.as_str())).then_some(n)
}

/// Une adresse e-mail bien formée : une seule « @ », un domaine avec un point, rien d'autre.
fn est_email(m: &str) -> bool {
    let Some((local, domaine)) = m.split_once('@') else { return false };
    let ok_local = !local.is_empty() && local.chars().all(|c| c.is_ascii_alphanumeric() || "._+-".contains(c)) && !local.starts_with('.') && !local.ends_with('.');
    let parts: Vec<&str> = domaine.split('.').collect();
    let ok_domaine = parts.len() >= 2
        && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
        && parts.last().is_some_and(|p| p.len() >= 2 && p.chars().all(|c| c.is_ascii_alphabetic()));
    ok_local && ok_domaine
}

/// Les adresses e-mail du texte, dans l'ordre, avec leur place. Un morceau avec « @ » mal formé : `None`
/// (on ne sait pas si c'en est une).
fn emails(t: &str) -> Option<Vec<(String, (usize, usize))>> {
    let mut r = Vec::new();
    for (a, b, m) in morceaux(t) {
        if m.contains('@') {
            if !est_email(m) {
                return None;
            }
            r.push((m.to_string(), (a, b)));
        }
    }
    Some(r)
}

const MOIS_FR: &[&str] = &["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];
const MOIS_EN: &[&str] = &["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"];

fn mois(m: &str) -> Option<u32> {
    let m = m.to_lowercase();
    MOIS_FR.iter().position(|x| *x == m).or_else(|| MOIS_EN.iter().position(|x| *x == m)).map(|i| i as u32 + 1)
}

fn jours_du_mois(a: u32, m: u32) -> u32 {
    match m {
        2 if (a % 4 == 0 && a % 100 != 0) || a % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn date_valide(a: u32, m: u32, j: u32) -> Option<String> {
    ((1000..=2999).contains(&a) && (1..=12).contains(&m) && j >= 1 && j <= jours_du_mois(a, m)).then(|| format!("{a:04}-{m:02}-{j:02}"))
}

/// Le jour écrit en chiffres (« 9 », « 1er », « 3rd »).
fn jour(m: &str) -> Option<u32> {
    let m = m.to_lowercase();
    let n = ["er", "st", "nd", "rd", "th"].iter().find_map(|s| m.strip_suffix(s)).unwrap_or(&m);
    entier(n).filter(|n| (1..=31).contains(n))
}

/// Toutes les dates complètes du texte (jour, mois, année), écrites AAAA-MM-JJ, avec leur place ;
/// `None` s'il y a un mois sans date complète (« le 3 mai », « en mars 2027 ») : on ne sait pas.
fn dates(t: &str, en: bool) -> Option<Vec<(String, (usize, usize))>> {
    let mots = mots_positions(t);
    let mut r = Vec::new();
    let mut mois_pris = Vec::new();
    for i in 0..mots.len() {
        let Some(m) = mois(mots[i].2) else { continue };
        // « mai » ou « may » sans chiffre autour : un mot (« il se peut ») ou un mois seul.
        let avant = i.checked_sub(1).and_then(|k| jour(mots[k].2).map(|j| (j, k)));
        let apres_jour = mots.get(i + 1).and_then(|x| jour(x.2));
        if let (Some((j, k)), Some(a)) = (avant, mots.get(i + 1).and_then(|x| entier(x.2).filter(|_| x.2.len() == 4))) {
            r.push((date_valide(a, m, j)?, (mots[k].0, mots[i + 1].1)));
            mois_pris.push(i);
        } else if let (Some(j), Some(a)) = (apres_jour, mots.get(i + 2).and_then(|x| entier(x.2).filter(|_| x.2.len() == 4))) {
            r.push((date_valide(a, m, j)?, (mots[i].0, mots[i + 2].1)));
            mois_pris.push(i);
        } else if avant.is_some() || apres_jour.is_some() || mots.get(i + 1).is_some_and(|x| entier(x.2).is_some()) {
            // Un mois avec un chiffre, mais sans date complète : rien.
            return None;
        } else if !(en && mots[i].2 == "may") && !(mots[i].2 == "mars" && i > 0) {
            // Un mois seul (« en octobre ») : la date n'est pas complète. « may » minuscule en anglais
            // est le verbe, « mars » en cours de phrase peut être la planète : on les laisse.
            return None;
        }
    }
    // Les dates en chiffres : « 09/10/2026 » (jour/mois en français seulement), « 2026-10-09 ».
    for (a, b, m) in morceaux(t) {
        let par_barres: Vec<&str> = m.split('/').collect();
        let par_tirets: Vec<&str> = m.split('-').collect();
        if par_barres.len() == 3 && par_barres.iter().all(|x| !x.is_empty() && x.chars().all(|c| c.is_ascii_digit())) {
            if en || par_barres[2].len() != 4 {
                return None;
            }
            r.push((date_valide(entier(par_barres[2])?, entier(par_barres[1])?, entier(par_barres[0])?)?, (a, b)));
        } else if par_tirets.len() == 3 && par_tirets.iter().all(|x| !x.is_empty() && x.chars().all(|c| c.is_ascii_digit())) {
            if par_tirets[0].len() != 4 {
                return None;
            }
            r.push((date_valide(entier(par_tirets[0])?, entier(par_tirets[1])?, entier(par_tirets[2])?)?, (a, b)));
        } else if par_barres.len() == 2 && par_barres.iter().all(|x| !x.is_empty() && x.chars().all(|c| c.is_ascii_digit())) {
            return None;
        }
    }
    Some(r)
}

/// Toutes les heures du texte, écrites HH:MM, avec leur place : « 14 h 30 », « 14h30 », « 9 h »,
/// « 14:30 », « 2:30 pm », « 9 am ». `None` sur une heure mal formée.
fn heures(t: &str) -> Option<Vec<(String, (usize, usize))>> {
    let ms = morceaux(t);
    let bas: Vec<String> = ms.iter().map(|m| m.2.to_lowercase()).collect();
    let mut r = Vec::new();
    let hm = |h: u32, m: u32| (h <= 23 && m <= 59).then(|| format!("{h:02}:{m:02}"));
    let mut i = 0;
    while i < bas.len() {
        let w = bas[i].as_str();
        let suivant = bas.get(i + 1).map(String::as_str);
        let ampm = |s: Option<&str>| matches!(s, Some("am" | "a.m" | "a.m." | "pm" | "p.m" | "p.m."));
        let vers_24 = |h: u32, s: &str| -> Option<u32> {
            if !(1..=12).contains(&h) {
                return None;
            }
            Some(if s.starts_with('p') { if h == 12 { 12 } else { h + 12 } } else if h == 12 { 0 } else { h })
        };
        // « 14h30 », « 14h »
        if let Some((h, m)) = w.split_once('h')
            && let Some(h) = entier(h)
            && (m.is_empty() || (m.len() == 2 && entier(m).is_some()))
            && !w.starts_with('h')
        {
            let m = if m.is_empty() {
                // « 14 h 30 » écrit « 14h 30 » : la minute suit.
                if let Some(x) = suivant.and_then(|s| entier(s).filter(|_| s.len() == 2)) {
                    r.push((hm(h, x)?, (ms[i].0, ms[i + 1].1)));
                    i += 2;
                    continue;
                }
                0
            } else {
                entier(m)?
            };
            r.push((hm(h, m)?, (ms[i].0, ms[i].1)));
        } else if let Some(h) = entier(w)
            && suivant == Some("h")
        {
            // « 14 h 30 », « 14 h »
            if let Some(m) = bas.get(i + 2).and_then(|s| entier(s).filter(|_| s.len() == 2)) {
                r.push((hm(h, m)?, (ms[i].0, ms[i + 2].1)));
                i += 3;
                continue;
            }
            r.push((hm(h, 0)?, (ms[i].0, ms[i + 1].1)));
            i += 2;
            continue;
        } else if let Some((h, m)) = w.split_once(':')
            && let (Some(h), Some(m)) = (entier(h), entier(m).filter(|_| m.len() == 2))
        {
            // « 14:30 », « 2:30 pm »
            if ampm(suivant) {
                r.push((hm(vers_24(h, suivant?)?, m)?, (ms[i].0, ms[i + 1].1)));
                i += 2;
                continue;
            }
            r.push((hm(h, m)?, (ms[i].0, ms[i].1)));
        } else if let Some(h) = entier(w)
            && ampm(suivant)
        {
            r.push((hm(vers_24(h, suivant?)?, 0)?, (ms[i].0, ms[i + 1].1)));
            i += 2;
            continue;
        } else if let Some(p) = ["am", "pm"].iter().find(|p| w.ends_with(*p))
            && let Some(h) = entier(&w[..w.len() - 2])
        {
            r.push((hm(vers_24(h, p)?, 0)?, (ms[i].0, ms[i].1)));
        } else if w.contains(':') && w.chars().any(|c| c.is_ascii_digit()) && !w.contains('@') {
            return None;
        }
        i += 1;
    }
    Some(r)
}

/// Mots qui déplacent une date ou une heure (« trois semaines plus tard », « décalé ») : la valeur
/// demandée n'est peut-être pas celle écrite, rien.
const MOTS_DE_DECALAGE: &[&str] = &[
    "plus tard", "plus tôt", "après", "avant", "lendemain", "veille", "suivant", "suivante", "prochain", "prochaine", "précédent", "précédente", "décalé",
    "décalée", "reporté", "reportée", "avancé", "avancée", "repoussé", "repoussée", "jours", "semaine", "semaines", "durée", "pendant", "jusqu", "later", "earlier",
    "after", "before", "next", "previous", "following", "postponed", "moved", "delayed", "rescheduled", "brought forward", "days", "week", "weeks", "until",
    "lasts", "duration", "minutes", "heures", "hours",
];

/// « 412 pages » pour la clé « pages » : le seul nombre suivi de ce mot (au singulier ou au pluriel).
fn nombre_de(t: &str, cle: &str) -> Option<(u32, (usize, usize))> {
    let mots = mots_positions(t);
    let cle = cle.to_lowercase();
    let singulier = cle.strip_suffix('s').unwrap_or(&cle).to_string();
    let mut trouves = Vec::new();
    for w in mots.windows(2) {
        let suivant = w[1].2.to_lowercase();
        if let Some(n) = entier(w[0].2)
            && (suivant == cle || suivant == singulier || suivant == format!("{singulier}s"))
        {
            trouves.push((n, (w[0].0, w[1].1)));
        }
    }
    // Le mot de la clé ne revient pas ailleurs (« 3 tomes de 200 pages » : non).
    let mentions = mots.iter().filter(|m| {
        let b = m.2.to_lowercase();
        b == cle || b == singulier || b == format!("{singulier}s")
    });
    match trouves.as_slice() {
        [x] if mentions.count() == 1 => Some(*x),
        _ => None,
    }
}

/// Une valeur prête à écrire en JSON.
enum Valeur {
    Texte(String),
    Nombre(u32),
    Textes(Vec<String>),
}

/// Mise en forme toujours rendue (session format, 03/12 : « 0 silence ») : la forme demandée,
/// avec la meilleure valeur lue, quand la lecture sûre ci-dessous ne répond pas.
#[path = "format_toujours.rs"]
mod toujours;

/// La réponse JSON : la lecture sûre d'abord, sinon la mise en forme toujours rendue.
pub fn repondre(extracteur: &Extracteur, demande: &str) -> Option<String> {
    repondre_sur(extracteur, demande).or_else(|| toujours::repondre(demande))
}

/// La réponse JSON si chaque clé a une valeur sûre, sinon `None`.
pub fn repondre_sur(extracteur: &Extracteur, demande: &str) -> Option<String> {
    let d = lire(demande)?;
    if d.cles.iter().any(|c| CLES_PIEGES.contains(&c.nom.to_lowercase().as_str())) {
        return None;
    }
    let sens_cles: Vec<Sens> = d.cles.iter().map(sens).collect::<Option<_>>()?;
    // Deux clés du même sens (« client » et « contact ») : laquelle est laquelle ? rien.
    for (i, s) in sens_cles.iter().enumerate() {
        if *s != Sens::NombreDe && sens_cles[..i].contains(s) {
            return None;
        }
    }
    // Deux lectures : le texte seul, puis le texte dans une demande que l'extracteur connaît
    // (« Ajoute le contact Paul Girard, 41 ans… ») ; la première où tout est sûr répond.
    // Sans nom ni ville à chercher, l'extracteur ne sert pas : une seule lecture.
    let en = crate::outils::anglais(&d.texte) || crate::outils::anglais(demande);
    let avec_noms = sens_cles.iter().any(|s| matches!(s, Sens::Personne | Sens::Ville));
    if !avec_noms {
        return remplir(&d, &sens_cles, &BTreeMap::new(), en);
    }
    let cadre = if en { "Add the contact " } else { "Ajoute le contact " };
    [d.texte.clone(), format!("{cadre}{}", d.texte)].iter().find_map(|lu| remplir(&d, &sens_cles, &extracteur.extraire_brut(lu), en))
}

/// Les clés remplies d'après les champs d'une lecture, si chaque valeur est sûre.
fn remplir(d: &Demande, sens_cles: &[Sens], champs: &BTreeMap<String, String>, en: bool) -> Option<String> {
    let texte = d.texte.as_str();
    let bas = texte.to_lowercase();
    let mut valeurs = Vec::new();
    // Les morceaux du texte repris (positions en octets), pour vérifier qu'aucun nom ni nombre n'est oublié.
    let mut pris: Vec<(usize, usize)> = Vec::new();
    for (cle, s) in d.cles.iter().zip(sens_cles) {
        let v = match s {
            Sens::Personne | Sens::Ville => {
                if cle.indication != Indication::Aucune {
                    return None;
                }
                let noms: &[&str] = if *s == Sens::Personne { &["personne", "client", "destinataire"] } else { &["ville", "lieu"] };
                let mut trouves: Vec<&String> = noms.iter().filter_map(|n| champs.get(*n)).collect();
                trouves.dedup();
                let [v] = trouves.as_slice() else { return None };
                if !nom_propre(v) || texte.matches(v.as_str()).count() != 1 {
                    return None;
                }
                let i = texte.find(v.as_str())?;
                pris.push((i, i + v.len()));
                Valeur::Texte((*v).clone())
            }
            Sens::Age => {
                let (n, p) = age_place(texte)?;
                pris.push(p);
                Valeur::Nombre(n)
            }
            Sens::Annee => {
                let n = annee(texte)?;
                pris.extend(suites_de_chiffres(texte));
                Valeur::Nombre(n)
            }
            Sens::Montant => {
                if cle.indication != Indication::Nombre {
                    return None;
                }
                let n = montant(texte, champs.get("montant"))?;
                pris.extend(suites_de_chiffres(texte));
                Valeur::Nombre(n)
            }
            Sens::Date | Sens::Heure => {
                if MOTS_DE_DECALAGE.iter().any(|m| bas.contains(m)) {
                    return None;
                }
                let trouvees = if *s == Sens::Date { dates(texte, en)? } else { heures(texte)? };
                let [(v, p)] = trouvees.as_slice() else { return None };
                pris.push(*p);
                Valeur::Texte(v.clone())
            }
            Sens::Email | Sens::Emails => {
                if ["ancien", "plus valide", "invalide", "obsolète", "old ", "no longer", "invalid", "outdated", "former"].iter().any(|m| bas.contains(m)) {
                    return None;
                }
                let trouvees = emails(texte)?;
                pris.extend(trouvees.iter().map(|(_, p)| *p));
                match (s, trouvees.as_slice()) {
                    (Sens::Email, [(v, _)]) => Valeur::Texte(v.clone()),
                    (Sens::Emails, [_, ..]) => Valeur::Textes(trouvees.into_iter().map(|(v, _)| v).collect()),
                    _ => return None,
                }
            }
            Sens::NombreDe => {
                let (n, p) = nombre_de(texte, &cle.nom)?;
                pris.push(p);
                Valeur::Nombre(n)
            }
        };
        valeurs.push(v);
    }
    // Un champ relevé par l'extracteur qui chevauche une valeur prise sans être elle (« Girard, 41 »
    // lu comme un jour) : l'extracteur hésite sur ce morceau, rien.
    for v in champs.values() {
        for (i, _) in texte.match_indices(v.as_str()) {
            let (a, b) = (i, i + v.len());
            if pris.iter().any(|&(p, q)| a < q && p < b && (a, b) != (p, q) && !(a <= p && q <= b)) {
                return None;
            }
        }
    }
    // Deux valeurs collées sans séparateur (« Bernard Lefèvre » coupé en nom + ville) : rien.
    let mut tries = pris.clone();
    tries.sort();
    tries.dedup();
    for w in tries.windows(2) {
        if w[1].0 < w[0].1 {
            continue;
        }
        let entre = &texte[w[0].1..w[1].0];
        if entre.trim().is_empty() {
            return None;
        }
    }
    let dedans = |a: usize, b: usize| pris.iter().any(|&(p, q)| a >= p && b <= q);
    // Chaque mot à majuscule du texte est dans une valeur prise, ou un mot de début de phrase connu
    // (quand une clé est un nom ou une ville : un nom oublié serait peut-être le bon).
    if sens_cles.iter().any(|s| matches!(s, Sens::Personne | Sens::Ville)) {
        let mots = mots_positions(texte);
        for (k, &(a, b, m)) in mots.iter().enumerate() {
            if !majuscule(m) || dedans(a, b) {
                continue;
            }
            let debut_phrase = k == 0 || texte[..a].trim_end().ends_with(['.', '!', '?', ':', '—', '-', '«', '"']);
            if !(debut_phrase && DEBUTS_DE_PHRASE.contains(&m)) {
                return None;
            }
        }
    }
    // Chaque nombre du texte est dans une valeur prise (quand une clé est lue dans les nombres :
    // un autre nombre serait peut-être le bon).
    if sens_cles.iter().any(|s| !matches!(s, Sens::Personne | Sens::Ville | Sens::Email | Sens::Emails)) && suites_de_chiffres(texte).iter().any(|&(a, b)| !dedans(a, b)) {
        return None;
    }
    let chaine = |t: &str| serde_json::Value::String(t.to_string()).to_string();
    let paires: Vec<String> = d
        .cles
        .iter()
        .zip(&valeurs)
        .map(|(c, v)| {
            let v = match v {
                Valeur::Texte(t) => chaine(t),
                Valeur::Nombre(n) => n.to_string(),
                Valeur::Textes(l) => format!("[{}]", l.iter().map(|t| chaine(t)).collect::<Vec<_>>().join(", ")),
            };
            format!("{}: {v}", chaine(&c.nom))
        })
        .collect();
    Some(format!("{{{}}}", paires.join(", ")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_demande_se_lit_mot_a_mot() {
        let d = lire("Donne un objet JSON avec les clés nom, age (nombre) et ville pour : « Paul Girard, 41 ans, habite à Lille. »").unwrap();
        assert_eq!(d.texte, "Paul Girard, 41 ans, habite à Lille.");
        let vu: Vec<(&str, Indication)> = d.cles.iter().map(|c| (c.nom.as_str(), c.indication)).collect();
        assert_eq!(vu, [("nom", Indication::Aucune), ("age", Indication::Nombre), ("ville", Indication::Aucune)]);
        let d = lire("Return a JSON object with keys name and city for: \"Message from Ava in Leeds.\"").unwrap();
        assert_eq!(d.cles.len(), 2);
        let d = lire("Return a JSON object with keys date (YYYY-MM-DD) and time (HH:MM, 24-hour clock) for: \"Kick-off on 4 June 2027 at 3 pm.\"").unwrap();
        assert_eq!(d.cles.iter().map(|c| c.indication).collect::<Vec<_>>(), [Indication::Date, Indication::Heure]);
        // Une indication inconnue, une autre forme, deux textes : rien.
        assert!(lire("Donne un objet JSON avec les clés date (en lettres) et heure pour : « demain »").is_none());
        assert!(lire("Donne un objet JSON avec la clé total, égale à 3 + 4.").is_none());
        assert!(lire("Transforme ceci en JSON avec les clés nom et ville : « Paul à Lille »").is_none());
    }

    #[test]
    fn les_nombres_surs() {
        assert_eq!(age("Inès Roche a 27 ans et vit à Brest."), Some(27));
        assert_eq!(age("Sarah Cohen, 29 years old, lives in Leeds."), Some(29));
        assert_eq!(age("A 29-year-old nurse."), Some(29));
        assert_eq!(age("Il a 30 ans et son fils 4 ans."), None);
        assert_eq!(annee("Sorti en 2021."), Some(2021));
        assert_eq!(annee("Sorti le 3 mai 2021."), None);
        assert!(nom_propre("Marc Delmas") && !nom_propre("M. Delmas") && !nom_propre("Girard, 41"));
        assert_eq!(nombre_de("Le guide fait 236 pages.", "pages").map(|x| x.0), Some(236));
        assert_eq!(nombre_de("Deux tomes : 120 pages et 98 pages.", "pages"), None);
    }

    #[test]
    fn dates_et_heures() {
        let d = |t: &str, en| dates(t, en).map(|v| v.into_iter().map(|x| x.0).collect::<Vec<_>>());
        assert_eq!(d("Visite le 1er juillet 2027 à 10 h.", false), Some(vec!["2027-07-01".into()]));
        assert_eq!(d("Meeting on March 3, 2028.", true), Some(vec!["2028-03-03".into()]));
        assert_eq!(d("Échéance : 14/02/2027.", false), Some(vec!["2027-02-14".into()]));
        assert_eq!(d("Livraison le 31 avril 2027.", false), None);
        assert_eq!(d("Livraison le 3 mai.", false), None);
        assert_eq!(d("Due 02/03/2027.", true), None);
        let h = |t: &str| heures(t).map(|v| v.into_iter().map(|x| x.0).collect::<Vec<_>>());
        assert_eq!(h("Départ à 7 h 05."), Some(vec!["07:05".into()]));
        assert_eq!(h("Départ à 18h45."), Some(vec!["18:45".into()]));
        assert_eq!(h("Starts at 2:30 pm."), Some(vec!["14:30".into()]));
        assert_eq!(h("Opens at 9am, closes at 6 pm."), Some(vec!["09:00".into(), "18:00".into()]));
        assert_eq!(h("Réunion à 25 h."), None);
    }

    #[test]
    fn adresses() {
        let e = |t: &str| emails(t).map(|v| v.into_iter().map(|x| x.0).collect::<Vec<_>>());
        assert_eq!(e("Écrire à lea.moreau@atelier.example ou à info@atelier.example."), Some(vec!["lea.moreau@atelier.example".into(), "info@atelier.example".into()]));
        assert_eq!(e("Contact : jean@@exemple"), None);
        assert!(!est_email("paul@localhost"));
    }

    #[test]
    fn sans_extracteur_les_valeurs_sures() {
        let x = |d: &str| {
            let d = lire(d).unwrap();
            let s: Vec<Sens> = d.cles.iter().map(sens).collect::<Option<_>>().unwrap();
            remplir(&d, &s, &BTreeMap::new(), false)
        };
        assert_eq!(
            x("Donne un objet JSON avec les clés date (format AAAA-MM-JJ) et heure (format HH:MM) pour : « Visite du chantier le 1er juillet 2027 à 10 h. »").as_deref(),
            Some(r#"{"date": "2027-07-01", "heure": "10:00"}"#)
        );
        // Une autre heure, un décalage, un nombre de trop : rien.
        assert_eq!(x("Donne un objet JSON avec les clés date (format AAAA-MM-JJ) pour : « Visite le 1er juillet 2027 de 10 h à 12 h. »"), None);
        assert_eq!(x("Donne un objet JSON avec les clés date (format AAAA-MM-JJ) pour : « Signé le 2 mai 2027, réponse deux semaines plus tard. »"), None);
        assert_eq!(x("Donne un objet JSON avec les clés pages (nombre) pour : « Un guide de 236 pages, 3 cartes. »"), None);
        assert_eq!(x("Donne un objet JSON avec la clé emails pour : « Écrire à a.b@c.example ou à d@e.example. »").as_deref(), Some(r#"{"emails": ["a.b@c.example", "d@e.example"]}"#));
        assert_eq!(x("Donne un objet JSON avec la clé email pour : « Écrire à a.b@c.example ou à d@e.example. »"), None);
    }
}
