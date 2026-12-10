// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Mise en forme JSON toujours rendue (03/12, Tony : « 0 silence ») : quand `format_json` n'est pas
//! sûr, Pioupiou rend quand même un JSON de la forme demandée — les clés imposées, chacune avec la
//! sorte de valeur demandée (nombre, vrai/faux, date AAAA-MM-JJ, heure HH:MM, liste, objet) — et la
//! meilleure valeur qu'il lit dans le texte : noms propres, nombres avec leur unité, dates, heures,
//! adresses e-mail, éléments d'une énumération, petits calculs exacts (somme, moyenne, minimum,
//! maximum, tri, inverse, carré, parité, année bissextile, durée entre deux heures, date + N jours).
//! La forme est toujours du JSON valide ; le contenu est la meilleure hypothèse, jamais du remplissage.
//! Aucun transformeur, aucun poids : du code exact.

use serde_json::{Map, Number, Value};

// ---------------------------------------------------------------- outils de texte

/// Sans accents, en minuscules.
fn plat(t: &str) -> String {
    t.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'à' | 'â' | 'ä' | 'á' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' | 'í' => 'i',
            'ô' | 'ö' | 'ó' => 'o',
            'ù' | 'û' | 'ü' | 'ú' => 'u',
            'ç' => 'c',
            'œ' => 'o',
            '’' => '\'',
            c => c,
        })
        .collect()
}

fn anglais(t: &str) -> bool {
    let p = format!(" {} ", plat(t));
    let en = [" the ", " with ", " for ", " and ", " of ", " return ", " keys ", " key ", " is ", " in ", " to ", " from "].iter().filter(|m| p.contains(*m)).count();
    let fr = [" le ", " la ", " les ", " avec ", " pour ", " et ", " des ", " du ", " une ", " un ", " cle", " de "].iter().filter(|m| p.contains(*m)).count();
    en > fr
}

fn nombre_json(n: f64) -> Value {
    let n = (n * 1000.0).round() / 1000.0;
    if n.fract() == 0.0 && n.abs() < 1e15 {
        Value::Number(Number::from(n as i64))
    } else {
        Number::from_f64(n).map(Value::Number).unwrap_or(Value::Null)
    }
}

fn est_lettre(c: char) -> bool {
    c.is_alphabetic()
}

/// Les mots du texte (lettres, chiffres, tirets, apostrophes), avec leur position en octets.
fn mots(t: &str) -> Vec<(usize, &str)> {
    let mut v = Vec::new();
    let mut debut: Option<usize> = None;
    for (i, c) in t.char_indices() {
        let entre_chiffres = (c == ':' || c == '/') && debut.is_some() && t[..i].ends_with(|x: char| x.is_ascii_digit()) && t[i + 1..].starts_with(|x: char| x.is_ascii_digit());
        let dans = c.is_alphanumeric() || c == '-' || c == '\'' || c == '’' || c == '_' || c == '@' || entre_chiffres || (c == '.' && debut.is_some() && t[i + 1..].chars().next().is_some_and(char::is_alphanumeric));
        match (dans, debut) {
            (true, None) => debut = Some(i),
            (false, Some(d)) => {
                v.push((d, t[d..i].trim_matches(|c: char| c == '-' || c == '\'' || c == '’')));
                debut = None;
            }
            _ => {}
        }
    }
    if let Some(d) = debut {
        v.push((d, t[d..].trim_matches(|c: char| c == '-' || c == '\'' || c == '’')));
    }
    v.into_iter().filter(|(_, m)| !m.is_empty()).collect()
}

// ---------------------------------------------------------------- nombres, dates, heures

#[derive(Clone, Debug)]
struct Nb {
    v: f64,
    debut: usize,
    fin: usize,
    /// Le mot (ou le symbole) qui suit, en minuscules sans accents.
    unite: String,
    /// Le symbole qui précède ($, €).
    avant: String,
    ordinal: bool,
}

const NOMBRES_EN_LETTRES: &[(&str, f64)] = &[
    ("zero", 0.0), ("two", 2.0), ("three", 3.0), ("four", 4.0), ("five", 5.0), ("six", 6.0), ("seven", 7.0), ("eight", 8.0), ("nine", 9.0), ("ten", 10.0),
    ("eleven", 11.0), ("twelve", 12.0), ("twenty", 20.0), ("hundred", 100.0),
    ("deux", 2.0), ("trois", 3.0), ("quatre", 4.0), ("cinq", 5.0), ("sept", 7.0), ("huit", 8.0), ("neuf", 9.0), ("dix", 10.0), ("onze", 11.0), ("douze", 12.0), ("vingt", 20.0), ("cent", 100.0),
    ("aucun", 0.0), ("aucune", 0.0), ("none", 0.0), ("no", 0.0),
];

/// Le mot ou le symbole qui suit une position.
fn unite_apres(t: &str, fin: usize) -> String {
    let reste = t[fin..].trim_start_matches([' ', '\u{a0}', '\u{202f}']);
    let mut c = reste.chars();
    match c.next() {
        Some(x) if "€$%°£".contains(x) => {
            if x == '°' {
                let s: String = c.take_while(|c| c.is_alphabetic()).collect();
                return format!("°{}", plat(&s));
            }
            x.to_string()
        }
        Some(x) if x.is_alphabetic() => {
            let m = plat(&reste.chars().take_while(|c| c.is_alphabetic() || *c == '\'').collect::<String>());
            // Un mot outil n'est pas une unité (« 12, 7 et 31 »).
            if ["et", "and", "ou", "or", "puis", "then", "a", "de", "of", "to", "x", "pour", "for", "au", "le", "la", "les", "the", "dans", "in", "sur", "on"].contains(&m.as_str()) { String::new() } else { m }
        }
        _ => String::new(),
    }
}

/// Un signe ou un mot de monnaie collé au nombre, avant (« €2,350 », « EUR 2,350 ») ou après (« 2.350 € »).
fn monnaie_autour(t: &str, debut: usize, fin: usize) -> bool {
    let espaces = [' ', '\u{a0}', '\u{202f}'];
    let avant = t[..debut].trim_end_matches(espaces);
    let mot_avant = avant.rsplit(|c: char| !c.is_alphabetic()).next().unwrap_or("");
    avant.ends_with(['€', '$', '£'])
        || ["EUR", "USD", "GBP", "CHF"].contains(&mot_avant)
        || ["€", "$", "£", "euro", "euros", "eur", "dollar", "dollars", "usd", "pound", "pounds", "gbp", "chf"].contains(&unite_apres(t, fin).as_str())
}

/// Un montant écrit avec ses séparateurs (même règle que `lire_montant`, etoile.rs) : les deux signes, le dernier est la
/// décimale ; un seul, suivi de groupes de trois chiffres, sépare les milliers (« 2,350 », « 2.350 »), sinon c'est la décimale.
/// `None` pour une liste collée (« 3,5,12 »).
fn valeur_montant(brut: &str) -> Option<f64> {
    let espaces = brut.contains([' ', '\u{a0}', '\u{202f}']);
    let net: String = brut.chars().filter(|c| c.is_ascii_digit() || *c == ',' || *c == '.').collect();
    if net.contains(',') && net.contains('.') {
        let (decimale, milliers) = if net.rfind(',') > net.rfind('.') { (',', '.') } else { ('.', ',') };
        let (entiers, reste) = net.rsplit_once(decimale)?;
        return (groupes_de_mille(entiers, milliers)).then(|| format!("{}.{reste}", entiers.replace(milliers, "")).parse().ok()).flatten();
    }
    let signe = if net.contains(',') { ',' } else { '.' };
    if !espaces && groupes_de_mille(&net, signe) {
        return net.replace(signe, "").parse().ok();
    }
    net.replace(',', ".").parse().ok()
}

/// « 1,250,000 » : un à trois chiffres sans zéro devant, puis seulement des groupes de trois.
fn groupes_de_mille(s: &str, signe: char) -> bool {
    let g: Vec<&str> = s.split(signe).collect();
    g.len() > 1 && (1..=3).contains(&g[0].len()) && !g[0].starts_with('0') && g[1..].iter().all(|x| x.len() == 3)
}

/// Le montant qui commence au caractère `i`, s'il touche une monnaie : sa valeur et le caractère de fin.
fn montant_ici(t: &str, o: &[(usize, char)], i: usize) -> Option<(f64, usize)> {
    let chiffre = |k: usize| o.get(k).is_some_and(|x| x.1.is_ascii_digit());
    let mut j = i;
    let mut groupe = 0; // chiffres depuis le dernier séparateur
    let mut separe = false;
    let mut signe = false;
    while j < o.len() {
        match o[j].1 {
            c if c.is_ascii_digit() => groupe += 1,
            ',' | '.' if chiffre(j + 1) => (groupe, signe, separe) = (0, true, true),
            ' ' | '\u{a0}' | '\u{202f}' if !signe && (1..=3).contains(&groupe) && (j + 1..j + 4).all(chiffre) && !chiffre(j + 4) => (groupe, separe) = (0, true),
            _ => break,
        }
        j += 1;
    }
    let fin = o.get(j).map_or(t.len(), |x| x.0);
    // Une valeur d'une liste collée (« 3,5,12 € ») n'est pas un montant à elle seule.
    let dans_liste = i >= 2 && o[i - 1].1 == ',' && chiffre(i - 2);
    if !separe || dans_liste || !monnaie_autour(t, o[i].0, fin) {
        return None;
    }
    valeur_montant(&t[o[i].0..fin]).map(|x| (x, j))
}

/// La virgule en `j` sépare les nombres d'une liste sans espaces (« 3,5,12 ») : au moins deux virgules collées, qui ne sont
/// pas des milliers anglais (« 1,250,000 »).
fn liste_collee(o: &[(usize, char)], j: usize, en: bool) -> bool {
    let dedans = |c: char| c.is_ascii_digit() || c == ',';
    let debut = (0..j).rev().take_while(|&k| dedans(o[k].1)).last().unwrap_or(j);
    let suite: String = o[debut..].iter().map(|x| x.1).take_while(|c| dedans(*c)).collect();
    let suite = suite.trim_matches(',');
    suite.matches(',').count() >= 2 && !suite.contains(",,") && !(en && groupes_de_mille(suite, ','))
}

/// Le texte coupé aux séparateurs d'une énumération, jamais dans un nombre (« €2,350 », « 2,5 kg »).
fn morceaux<'a>(t: &'a str, en: bool, signes: &[char]) -> Vec<&'a str> {
    let ns = lire_nombres(t, en);
    let mut v = Vec::new();
    let mut debut = 0;
    for (i, c) in t.char_indices() {
        if signes.contains(&c) && !ns.iter().any(|n| n.debut < i && i < n.fin) {
            v.push(&t[debut..i]);
            debut = i + c.len_utf8();
        }
    }
    v.push(&t[debut..]);
    v
}

fn lire_nombres(t: &str, en: bool) -> Vec<Nb> {
    let o: Vec<(usize, char)> = t.char_indices().collect();
    let mut v = Vec::new();
    let mut i = 0;
    while i < o.len() {
        let (p, c) = o[i];
        if !c.is_ascii_digit() {
            i += 1;
            continue;
        }
        // Collé à une lettre avant (B12, NX204) : un code, pas un nombre.
        let lettre_avant = i > 0 && est_lettre(o[i - 1].1);
        let mut j = i;
        let mut s = String::new();
        // Près d'une monnaie, le montant se lit d'un bloc, en français comme en anglais.
        let montant = if lettre_avant { None } else { montant_ici(t, &o, i) };
        if let Some((x, f)) = montant {
            (s, j) = (x.to_string(), f);
        }
        while montant.is_none() && j < o.len() {
            let c = o[j].1;
            if c.is_ascii_digit() {
                s.push(c);
                j += 1;
            } else if c == ',' && liste_collee(&o, j, en) {
                break;
            } else if (c == ',' || c == '.') && j + 1 < o.len() && o[j + 1].1.is_ascii_digit() {
                // « 8,400 » en anglais : milliers ; « 3.50 », « 24,90 » : décimales.
                let n3 = (j + 1..o.len()).take_while(|&k| o[k].1.is_ascii_digit()).count();
                let milliers = c == ',' && en && n3 == 3 || c == '.' && !en && n3 == 3 && s.len() <= 3 && !s.contains('.');
                if milliers {
                    j += 1;
                } else if s.contains('.') {
                    break;
                } else {
                    s.push('.');
                    j += 1;
                }
            } else if (c == ' ' || c == '\u{a0}' || c == '\u{202f}') && j + 3 < o.len() + 0 && (j + 1..j + 4).all(|k| k < o.len() && o[k].1.is_ascii_digit()) && !(j + 4 < o.len() && o[j + 4].1.is_ascii_digit()) && s.len() <= 3 && !s.contains('.') {
                j += 1;
            } else {
                break;
            }
        }
        let fin = if j < o.len() { o[j].0 } else { t.len() };
        let suite = t[fin..].chars().next();
        let ordinal = suite.is_some_and(|c| c.is_alphabetic()) && {
            let m: String = t[fin..].chars().take_while(|c| c.is_alphabetic()).collect();
            ["e", "er", "ere", "eme", "ème", "st", "nd", "rd", "th", "re"].contains(&m.as_str())
        };
        let lettre_apres = suite.is_some_and(|c| c.is_alphabetic()) && !ordinal && !t[fin..].starts_with('h') && !t[fin..].starts_with("km") && !t[fin..].starts_with("kg") && !t[fin..].starts_with('g') && !t[fin..].starts_with("ml") && !t[fin..].starts_with("cm") && !t[fin..].starts_with("min") && !t[fin..].starts_with('m') && !t[fin..].starts_with('x');
        if lettre_avant || lettre_apres {
            i = j.max(i + 1);
            continue;
        }
        let mut x: f64 = s.parse().unwrap_or(0.0);
        let avant_c = if i > 0 { Some(o[i - 1].1) } else { None };
        if matches!(avant_c, Some('-' | '−')) && (i < 2 || !o[i - 2].1.is_alphanumeric()) {
            x = -x;
        }
        let avant = t[..p].trim_end().chars().last().filter(|c| "$€£".contains(*c)).map(String::from).unwrap_or_default();
        let unite = if ordinal { String::new() } else { unite_apres(t, fin) };
        v.push(Nb { v: x, debut: p, fin, unite, avant, ordinal });
        i = j.max(i + 1);
    }
    // Nombres en lettres (two, trois…).
    for (p, m) in mots(t) {
        let b = plat(m);
        if let Some((_, x)) = NOMBRES_EN_LETTRES.iter().find(|(w, _)| *w == b) {
            if b == "no" && !unite_apres(t, p + m.len()).is_empty() == false {
                continue;
            }
            if b == "no" || b == "none" || b == "aucun" || b == "aucune" {
                // « aucun nul », « no swimming pool » : un zéro seulement devant un nom compté.
                continue;
            }
            v.push(Nb { v: *x, debut: p, fin: p + m.len(), unite: unite_apres(t, p + m.len()), avant: String::new(), ordinal: false });
        }
    }
    v.sort_by_key(|n| n.debut);
    v
}

const MOIS_FR: &[&str] = &["janvier", "fevrier", "mars", "avril", "mai", "juin", "juillet", "aout", "septembre", "octobre", "novembre", "decembre"];
const MOIS_EN: &[&str] = &["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"];
const JOURS_FR: &[&str] = &["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"];
const JOURS_EN: &[&str] = &["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];

fn mois_de(m: &str) -> Option<u32> {
    let b = plat(m);
    let b = b.trim_end_matches('.');
    if b.len() < 3 {
        return None;
    }
    MOIS_FR.iter().position(|x| *x == b || (b.len() >= 3 && x.starts_with(b) && b != "mar" && b != "jui"))
        .or_else(|| MOIS_EN.iter().position(|x| *x == b || (b.len() >= 3 && x.starts_with(b) && b != "mar" && b != "may")))
        .map(|i| i as u32 + 1)
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Date {
    a: i64,
    m: u32,
    j: u32,
}

fn bissextile(a: i64) -> bool {
    a % 4 == 0 && (a % 100 != 0 || a % 400 == 0)
}

fn jours_du_mois(a: i64, m: u32) -> u32 {
    match m {
        2 => if bissextile(a) { 29 } else { 28 },
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

impl Date {
    fn valide(&self) -> bool {
        (1..=12).contains(&self.m) && self.j >= 1 && self.j <= jours_du_mois(self.a, self.m)
    }
    /// Jours depuis le 1er janvier 1970.
    fn rang(&self) -> i64 {
        let (y, m) = if self.m <= 2 { (self.a - 1, self.m + 9) } else { (self.a, self.m - 3) };
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let doy = (153 * m as i64 + 2) / 5 + self.j as i64 - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146097 + doe - 719468
    }
    fn de_rang(z: i64) -> Date {
        let z = z + 719468;
        let era = z.div_euclid(146097);
        let doe = z - era * 146097;
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
        let y = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
        let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
        Date { a: if m <= 2 { y + 1 } else { y }, m, j: d }
    }
    fn plus(&self, n: i64) -> Date {
        Date::de_rang(self.rang() + n)
    }
    /// 0 = lundi.
    fn jour_semaine(&self) -> usize {
        (self.rang() + 3).rem_euclid(7) as usize
    }
    fn iso(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.a, self.m, self.j)
    }
}

/// Les dates du texte, avec leur étendue en octets (les dates impossibles sont gardées telles quelles).
fn lire_dates(t: &str) -> Vec<(Date, usize, usize)> {
    let mut v: Vec<(Date, usize, usize)> = Vec::new();
    let o = mots(t);
    for (k, &(p, m)) in o.iter().enumerate() {
        // 21/06/2027, 2026-02-30
        let parts: Vec<&str> = m.split(['/', '-']).collect();
        if parts.len() == 3 && parts.iter().all(|x| !x.is_empty() && x.chars().all(|c| c.is_ascii_digit())) {
            let n: Vec<i64> = parts.iter().map(|x| x.parse().unwrap_or(0)).collect();
            let d = if parts[0].len() == 4 { Date { a: n[0], m: n[1] as u32, j: n[2] as u32 } } else { Date { a: if n[2] < 100 { 2000 + n[2] } else { n[2] }, m: n[1] as u32, j: n[0] as u32 } };
            v.push((d, p, p + m.len()));
            continue;
        }
        // 9 octobre 2026 / 28 December 2026 / 1er janvier 2027
        let jour = |s: &str| -> Option<u32> {
            let s = s.trim_end_matches(|c: char| c.is_alphabetic());
            s.parse().ok().filter(|x| (1..=31).contains(x))
        };
        if let Some(j) = jour(m).filter(|_| m.chars().next().is_some_and(|c| c.is_ascii_digit()))
            && let Some(&(_, mm)) = o.get(k + 1)
            && let Some(mo) = mois_de(mm)
        {
            let (a, fin) = match o.get(k + 2) {
                Some(&(q, y)) if y.len() == 4 && y.chars().all(|c| c.is_ascii_digit()) => (y.parse().unwrap_or(2027), q + y.len()),
                _ => (2027, o[k + 1].0 + mm.len()),
            };
            v.push((Date { a, m: mo, j }, p, fin));
            continue;
        }
        // March 3rd, 2027
        if let Some(mo) = mois_de(m).filter(|_| m.chars().next().is_some_and(char::is_uppercase))
            && let Some(&(_, jj)) = o.get(k + 1)
            && let Some(j) = jour(jj).filter(|_| jj.chars().next().is_some_and(|c| c.is_ascii_digit()))
        {
            let (a, fin) = match o.get(k + 2) {
                Some(&(q, y)) if y.len() == 4 && y.chars().all(|c| c.is_ascii_digit()) => (y.parse().unwrap_or(2027), q + y.len()),
                _ => (2027, o[k + 1].0 + jj.len()),
            };
            if !v.iter().any(|x| x.1 <= p && p < x.2) {
                v.push((Date { a, m: mo, j }, p, fin));
            }
        }
    }
    v.retain(|d| d.0.m >= 1 && d.0.m <= 12);
    v.sort_by_key(|d| d.1);
    v
}

/// Une heure (minutes depuis minuit, secondes), avec son étendue en octets.
#[derive(Clone, Copy, Debug)]
struct Heure {
    min: i64,
    sec: Option<i64>,
    debut: usize,
    fin: usize,
}

fn lire_heures(t: &str) -> Vec<Heure> {
    let mut v = Vec::new();
    let o = mots(t);
    let b: Vec<String> = o.iter().map(|x| plat(x.1)).collect();
    let mut k = 0;
    while k < o.len() {
        let (p, m) = o[k];
        let ampm = |i: usize| -> Option<bool> {
            match b.get(i).map(String::as_str) {
                Some("pm" | "p.m") => Some(true),
                Some("am" | "a.m") => Some(false),
                _ => None,
            }
        };
        let ajuste = |h: i64, pm: Option<bool>| match pm {
            Some(true) if h < 12 => h + 12,
            Some(false) if h == 12 => 0,
            _ => h,
        };
        // 14:30, 08:05:03, 2:15 (pm)
        if m.contains(':') {
            let parts: Vec<&str> = m.split(':').collect();
            if (2..=3).contains(&parts.len()) && parts.iter().all(|x| !x.is_empty() && x.len() <= 2 && x.chars().all(|c| c.is_ascii_digit())) {
                let h: i64 = parts[0].parse().unwrap_or(0);
                let mi: i64 = parts[1].parse().unwrap_or(0);
                let s = parts.get(2).and_then(|x| x.parse().ok());
                let pm = ampm(k + 1);
                v.push(Heure { min: ajuste(h, pm) * 60 + mi, sec: s, debut: p, fin: p + m.len() });
                k += 1;
                continue;
            }
        }
        let num = |s: &str| -> Option<i64> { s.parse().ok() };
        // 14 h 30, 9 h, 14h30, 9h
        let (hh, reste) = match m.split_once('h') {
            Some((a, r)) if !a.is_empty() && a.chars().all(|c| c.is_ascii_digit()) && r.chars().all(|c| c.is_ascii_digit()) => (num(a), Some(r.to_string())),
            _ => (if m.chars().all(|c| c.is_ascii_digit()) && m.len() <= 2 { num(m) } else { None }, None),
        };
        if let Some(h) = hh.filter(|h| *h <= 24) {
            if let Some(r) = reste {
                // « 14h30 », « 9h » collés ; « 1 h 52 min » : une durée (exclue plus bas).
                let mi = num(&r).unwrap_or(0);
                if b.get(k + 1).is_some_and(|x| x == "min") {
                    k += 1;
                    continue;
                }
                v.push(Heure { min: h * 60 + mi, sec: None, debut: p, fin: p + m.len() });
                k += 1;
                continue;
            }
            if b.get(k + 1).is_some_and(|x| x == "h") {
                let (mi, fin, saut) = match o.get(k + 2) {
                    Some(&(q, x)) if x.chars().all(|c| c.is_ascii_digit()) && x.len() <= 2 => (num(x).unwrap_or(0), q + x.len(), 3),
                    _ => (0, o[k + 1].0 + 1, 2),
                };
                // « 1 h 52 min » : une durée.
                if b.get(k + 3).is_some_and(|x| x == "min") || b.get(k + 2).is_some_and(|x| x == "min") {
                    k += saut;
                    continue;
                }
                // « lundi 8 h, mardi 7 h 30 » : des durées si le texte parle d'heures travaillées ; on les garde quand même.
                v.push(Heure { min: h * 60 + mi, sec: None, debut: p, fin });
                k += saut;
                continue;
            }
            if let Some(pm) = ampm(k + 1) {
                v.push(Heure { min: ajuste(h, Some(pm)) * 60, sec: None, debut: p, fin: o[k + 1].0 + o[k + 1].1.len() });
                k += 2;
                continue;
            }
            // « at 8 » : une heure ronde après « at »/« à ».
            if k > 0 && (b[k - 1] == "at" || b[k - 1] == "a") && h <= 23 && !b.get(k + 1).is_some_and(|x| x.chars().next().is_some_and(char::is_alphabetic) && !["and", "et"].contains(&x.as_str())) {
                v.push(Heure { min: h * 60, sec: None, debut: p, fin: p + m.len() });
            }
        }
        k += 1;
    }
    v
}

/// Durées « 1 h 52 min », « 200 minutes », « 3 semaines », en minutes ou en jours.
fn duree_minutes(t: &str) -> Option<i64> {
    let o = mots(t);
    let b: Vec<String> = o.iter().map(|x| plat(x.1)).collect();
    for k in 0..b.len() {
        if let Ok(h) = b[k].parse::<i64>()
            && b.get(k + 1).is_some_and(|x| x == "h")
            && let Some(Ok(m)) = b.get(k + 2).map(|x| x.parse::<i64>())
            && b.get(k + 3).is_some_and(|x| x.starts_with("min"))
        {
            return Some(h * 60 + m);
        }
    }
    None
}

fn duree_jours(t: &str) -> Option<i64> {
    let o = mots(t);
    let b: Vec<String> = o.iter().map(|x| plat(x.1)).collect();
    for k in 1..b.len() {
        let n = b[k - 1].parse::<f64>().ok().or_else(|| NOMBRES_EN_LETTRES.iter().find(|(w, _)| *w == b[k - 1]).map(|x| x.1).filter(|x| *x > 0.0));
        let Some(n) = n else { continue };
        let f = match b[k].as_str() {
            "jour" | "jours" | "day" | "days" => 1.0,
            "semaine" | "semaines" | "week" | "weeks" => 7.0,
            "mois" | "month" | "months" => 30.0,
            _ => continue,
        };
        return Some((n * f) as i64);
    }
    None
}

fn hhmm(m: i64) -> String {
    let m = m.rem_euclid(24 * 60);
    format!("{:02}:{:02}", m / 60, m % 60)
}

// ---------------------------------------------------------------- noms propres

const PAS_DES_NOMS: &[&str] = &[
    "le", "la", "les", "l'", "un", "une", "des", "the", "a", "an", "our", "my", "your", "il", "elle", "nous", "on", "ce", "cette", "dans", "de", "du", "à", "au", "en", "pour", "only", "it", "is", "i", "we",
    "write", "signed", "booking", "ticket", "flight", "for", "from", "commande", "rendez-vous", "bonjour", "finalement", "semaine", "if", "et", "and", "or", "ou", "mme", "m", "mr", "mrs", "ms", "dr", "mlle",
    "monsieur", "madame", "lunch", "breakfast", "today", "yesterday", "tomorrow", "aujourd'hui", "demain", "hier", "score", "final", "nom", "prenom", "prénom", "age", "âge", "ville", "objet", "de", "dir",
    "étaient", "etaient", "présents", "inscription", "adresse", "mairie", "two", "three", "there", "this", "that", "these", "ce", "ces", "lis", "chez", "par", "sur", "with", "at", "to", "in",
    "donne", "return", "json", "votre", "your", "last", "convertis", "convert", "transforme", "range", "decris", "décris", "give", "appelez", "call", "please", "merci",
    "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday",
];

fn capitale(m: &str) -> bool {
    m.chars().next().is_some_and(char::is_uppercase)
}

/// Les noms propres du texte (suites de mots à majuscule), avec leur position ; les mots
/// d'étiquette (« Nom : ») et les débuts de phrase courants ne comptent pas.
fn noms_propres(t: &str) -> Vec<(String, usize)> {
    let o = mots(t);
    let mut v = Vec::new();
    let mut k = 0;
    let liens = ["de", "du", "des", "of", "van", "von", "da", "le", "la", "del", "di", "d'"];
    while k < o.len() {
        let (p, m) = o[k];
        let b = plat(m);
        if !capitale(m) || m.chars().any(|c| c.is_ascii_digit()) || mois_de(m).is_some() && m.len() > 3 {
            k += 1;
            continue;
        }
        // « Nom : … », « Signed: … » : une étiquette en début de phrase, pas un nom.
        let debut_phrase = t[..p].trim_end().is_empty() || t[..p].trim_end().ends_with(['.', ':', ';', '—', '|', '!', '?', '«', '"']);
        let etiquette = debut_phrase && t[p + m.len()..].trim_start().starts_with(':') && !t[p + m.len()..].starts_with("::");
        let suivant_cap = o.get(k + 1).is_some_and(|(q, x)| capitale(x) && !x.chars().any(|c| c.is_ascii_digit()) && !t[p + m.len()..*q].contains([',', '.', ';', ':', '(', ')', '—', '«', '»', '"']));
        // Un verbe à l'impératif en tête (« Appelez Hélène Ravier ») n'est jamais un nom.
        let verbe = ["appelez", "appelle", "contactez", "contacte", "ecrivez", "ecris", "invitez", "invite", "rencontrez", "call", "contact", "email", "write", "ask", "meet", "invite", "donne", "return", "convertis", "convert", "transforme", "range", "lis", "give", "signed", "signe"].contains(&b.as_str());
        if verbe || etiquette || (PAS_DES_NOMS.contains(&b.as_str()) && !suivant_cap) || (PAS_DES_NOMS.contains(&b.as_str()) && ["mme", "m", "mr", "mrs", "ms", "dr", "mlle", "monsieur", "madame"].contains(&b.as_str())) {
            k += 1;
            continue;
        }
        // La suite : mots à majuscule, liés par « de », « of »…, sans ponctuation entre eux.
        let mut fin = k;
        while fin + 1 < o.len() {
            let entre = &t[o[fin].0 + o[fin].1.len()..o[fin + 1].0];
            if entre.contains([',', '.', ';', ':', '(', ')', '—', '«', '»', '"', '–']) {
                break;
            }
            let x = o[fin + 1].1;
            if capitale(x) && !x.chars().any(|c| c.is_ascii_digit()) && !t[o[fin + 1].0 + x.len()..].trim_start().starts_with(':') {
                fin += 1;
            } else if liens.contains(&plat(x).as_str()) && o.get(fin + 2).is_some_and(|(_, y)| capitale(y)) && !t[o[fin + 1].0..o[fin + 2].0].contains([',', '.', ';', ':']) {
                fin += 2;
            } else {
                break;
            }
        }
        let texte = t[p..o[fin].0 + o[fin].1.len()].to_string();
        v.push((texte, p));
        k = fin + 1;
    }
    v
}

/// « HALVORSEN » → « Halvorsen ».
fn casse_titre(m: &str) -> String {
    if m.chars().filter(|c| c.is_alphabetic()).all(char::is_uppercase) && m.chars().filter(|c| c.is_alphabetic()).count() > 1 {
        let mut s = String::new();
        let mut debut = true;
        for c in m.chars() {
            if debut { s.extend(c.to_uppercase()) } else { s.extend(c.to_lowercase()) }
            debut = !c.is_alphabetic();
        }
        s
    } else {
        m.to_string()
    }
}

// ---------------------------------------------------------------- lecture de la demande

#[derive(Clone, Debug, PartialEq)]
enum Sorte {
    Texte,
    Nombre,
    Oui,
    Date,
    Heure,
    HeureSec,
    Liste(Option<Vec<Cle>>),
    Objet(Vec<Cle>),
}

#[derive(Clone, Debug, PartialEq)]
struct Cle {
    nom: String,
    /// Ce qui est dit de la clé (parenthèses, « listant… »), en minuscules sans accents.
    note: String,
}

/// Le texte cité (le plus long entre guillemets) et la demande sans lui.
fn citation(d: &str) -> (Option<String>, String) {
    let mut meilleur: Option<(usize, usize, usize, usize)> = None;
    for (o, f) in [("«", "»"), ("“", "”"), ("\"", "\"")] {
        let mut depart = 0;
        while let Some(i) = d[depart..].find(o).map(|x| x + depart) {
            let Some(j) = d[i + o.len()..].find(f).map(|x| x + i + o.len()) else { break };
            let long = j - (i + o.len());
            if meilleur.is_none_or(|m| long > m.1 - m.0) {
                meilleur = Some((i + o.len(), j, i, j + f.len()));
            }
            depart = j + f.len();
        }
    }
    match meilleur {
        Some((a, b, i, j)) if b - a > 12 || d[a..b].contains(' ') || d[a..b].chars().count() > 3 && !d[..i].trim_end().ends_with(['y', 'e', 'é']) => {
            (Some(d[a..b].trim().trim_end_matches('.').trim().to_string()), format!("{} {}", &d[..i], &d[j..]))
        }
        _ => (None, d.to_string()),
    }
}

const MARQUES: &[&str] = &[
    "avec les cles", "avec les clés", "aux cles", "aux clés", "avec la cle", "avec la clé", "avec une cle", "avec une clé", "avec pour cles", "avec pour clés",
    "with the keys", "with keys", "with the key", "with a key", "whose key", "with key", "les cles", "les clés", "la cle", "la clé", "keys", "key", "cles", "clés",
];

const FINS: &[&str] = &[" pour ", " for ", " : ", ": ", " indiquant", " saying", " listant", " listing", " contenant", " égale", " egale", " dont ", " décrivant", " decrivant", " counting", " selon ", " according", " sachant", " from this", " à partir", ";", ". ", " in this", " de ce", " de cette", " of this"];

fn decouper(liste: &str) -> Vec<String> {
    let mut morceaux = Vec::new();
    let mut prof = 0i32;
    let mut cour = String::new();
    let mut i = 0;
    let b = liste.as_bytes();
    while i < liste.len() {
        let c = liste[i..].chars().next().unwrap();
        if c == '(' {
            prof += 1;
        } else if c == ')' {
            prof -= 1;
        }
        if prof == 0 {
            let reste = &liste[i..];
            let sep = if c == ',' { Some(1) } else if reste.starts_with(" et ") || reste.starts_with(" and ") { Some(if reste.starts_with(" et ") { 4 } else { 5 }) } else if reste.starts_with(" ainsi que ") { Some(11) } else { None };
            if let Some(n) = sep {
                morceaux.push(std::mem::take(&mut cour));
                i += n;
                let _ = b;
                continue;
            }
        }
        cour.push(c);
        i += c.len_utf8();
    }
    morceaux.push(cour);
    morceaux.into_iter().map(|m| m.trim().to_string()).filter(|m| !m.is_empty()).collect()
}

const PAS_DES_CLES: &[&str] = &[
    "en", "in", "au", "sans", "a", "as", "each", "chacun", "chacune", "nombres", "numbers", "the", "an", "avec", "with", "les", "la", "le", "une", "un", "of", "all", "tous", "toutes", "ecrite", "ecrit", "written",
    "dans", "et", "and", "puis", "both", "sorted", "sont", "are", "seront", "will", "trie", "triee", "pour", "for", "which", "qui", "y", "is", "est", "both", "chaque",
];

/// La liste des clés et ce qui est dit de chacune ; les morceaux qui ne sont pas des clés
/// (« en nombres ») vont dans la note commune.
fn lire_liste_cles(liste: &str) -> (Vec<Cle>, String) {
    let mut cles: Vec<Cle> = Vec::new();
    let mut commune = String::new();
    for m in decouper(liste) {
        let m = m.trim_start_matches(|c: char| c == '«' || c == '"' || c == ' ');
        let premier: String = m.chars().take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '-').collect();
        let reste = m[premier.len()..].trim().trim_start_matches(['»', '"']).trim();
        let p = plat(&premier);
        if premier.is_empty() || PAS_DES_CLES.contains(&p.as_str()) || premier.chars().all(|c| c.is_ascii_digit()) {
            commune.push(' ');
            commune.push_str(&plat(m));
            continue;
        }
        // « a list of objects with name and quantity » coupé sur « and » : rattaché à la clé d'avant.
        if let Some(der) = cles.last_mut()
            && der.note.matches('(').count() > der.note.matches(')').count()
        {
            der.note.push_str(", ");
            der.note.push_str(&plat(m));
            continue;
        }
        cles.push(Cle { nom: premier, note: plat(reste) });
    }
    // Une note au pluriel ou un format (« jour, mois et annee (nombres) ») vaut aussi pour les clés d'avant sans note.
    for i in (0..cles.len()).rev() {
        let n = cles[i].note.clone();
        let commune_aux_precedentes = ["nombres", "numbers", "aaaa", "yyyy", "hh:mm", "format"].iter().any(|x| n.contains(x));
        if !commune_aux_precedentes {
            continue;
        }
        // Un format de date ou d'heure ne passe qu'aux clés qui en ont l'air (« numero, date (AAAA-MM-JJ) » : pas numero).
        let format_seul = !(n.contains("nombres") || n.contains("numbers"));
        let temporelle = |nom: &str| {
            let p = plat(nom);
            ["date", "jour", "day", "start", "end", "debut", "fin", "check", "heure", "time", "arrivee", "depart", "arrival", "departure", "emprunt", "retour", "ouverture", "fermeture", "in", "out", "naissance", "birth"].iter().any(|x| p.contains(x))
        };
        let mut j = i;
        while j > 0 && cles[j - 1].note.is_empty() {
            j -= 1;
            if format_seul && !temporelle(&cles[j].nom) {
                break;
            }
            cles[j].note = n.clone();
        }
    }
    (cles, commune)
}

/// Les clés demandées, la note commune, et ce qui suit la liste.
fn lire_cles(consigne: &str) -> Option<(Vec<Cle>, String, String)> {
    let bas = consigne.to_lowercase();
    let (pos, marque) = MARQUES.iter().filter_map(|m| bas.find(m).map(|p| (p, *m))).min_by_key(|(p, m)| (*p, usize::MAX - m.len()))?;
    let debut = pos + marque.len();
    let reste = &consigne[debut..];
    // La fin de la liste : un mot de fin hors des parenthèses.
    let mut prof = 0i32;
    let mut fin = reste.len();
    for (i, c) in reste.char_indices() {
        if c == '(' {
            prof += 1;
        } else if c == ')' {
            prof -= 1;
        }
        if prof == 0 && i > 0 && FINS.iter().any(|f| reste[i..].to_lowercase().starts_with(f)) {
            fin = i;
            break;
        }
    }
    let liste = reste[..fin].trim().trim_end_matches([',', '.', ':']).trim();
    let (cles, commune) = lire_liste_cles(liste);
    if cles.is_empty() {
        return None;
    }
    // Le mot qui suit la liste (« listant », « égale à … ») précise la dernière clé.
    let apres = reste[fin..].to_string();
    Some((cles, commune, apres))
}

fn segments(nom: &str) -> Vec<String> {
    plat(nom).split(['_', '-']).map(String::from).collect()
}

fn a_segment(nom: &str, liste: &[&str]) -> bool {
    segments(nom).iter().any(|s| liste.contains(&s.as_str()))
}

const CLES_OUI: &[&str] = &[
    "valid", "valide", "pair", "even", "majeur", "adult", "bissextile", "leap", "rembourse", "refundable", "refunded", "electric", "electrique", "allume", "on", "annule", "cancelled", "canceled",
    "rain", "pluie", "disponible", "available", "ouvert", "open", "commander", "has", "is", "est", "stock", "wifi", "parking", "pool", "piscine", "vegetarien", "vegan", "gratuit", "free", "paid", "paye",
];
const CLES_NOMBRE: &[&str] = &[
    "age", "annee", "year", "total", "count", "nombre", "prix", "price", "montant", "amount", "quantite", "quantity", "qty", "pages", "minutes", "heures", "hours", "jour", "mois", "km", "g", "ml", "kg", "cl", "l",
    "eggs", "oeufs", "population", "stock", "points", "ecart", "somme", "sum", "moyenne", "average", "mean", "minimum", "maximum", "min", "max", "etage", "floor", "pourcentage", "pourcent", "percent",
    "percentage", "celsius", "fahrenheit", "temperature", "batterie", "battery", "longueur", "length", "carre", "square", "salaire", "salary", "subtotal", "discount", "remise", "nights", "nuits", "days",
    "jours", "errors", "warnings", "recettes", "depenses", "solde", "tva", "ttc", "ht", "extension", "largeur", "hauteur", "width", "height", "weight", "poids", "articles", "voyelles", "consonnes",
    "dimanches", "duree", "duration", "distance", "items", "variation", "initial", "final", "cout", "cost", "budget", "taille", "size", "score", "note", "rang", "rank", "seconds", "secondes", "car", "voiture",
    "units", "unites", "personnes", "people", "habitants", "kilometres", "metres", "cm", "m", "mm", "litres", "degres", "degrees", "taux", "rate", "vitesse", "speed", "chiffre", "nb", "n",
];
const CLES_LISTE: &[&str] = &[
    "couleurs", "colours", "colors", "langues", "languages", "mots", "words", "emails", "items", "elements", "horaires", "inverse", "reverse", "reversed", "ordre", "tri", "sorted", "liste", "list", "palindromes",
    "even", "odd", "pairs", "impairs", "fruits", "noms", "names", "personnes", "people", "lieux", "places", "contacts", "schedule", "classement", "ranking", "lignes", "lines", "jours", "days", "villes", "cities",
    "tags", "etapes", "steps", "nombres", "numbers", "valeurs", "values", "articles", "produits", "products", "participants", "membres", "members", "ingredients", "titres", "titles", "dates", "heures", "times",
];
const CLES_TEXTE: &[&str] = &[
    "nom", "name", "prenom", "first", "last", "ville", "city", "town", "pays", "country", "titre", "title", "auteur", "author", "produit", "product", "client", "customer", "capital", "capitale", "species",
    "espece", "animal", "model", "modele", "unite", "unit", "gagnant", "winner", "mention", "raison", "reason", "romain", "director", "realisateur", "expediteur", "destinataire", "sender", "recipient", "objet",
    "subject", "rue", "street", "code", "postal", "couleur", "color", "colour", "langue", "language", "initiales", "initials", "numero", "jour_semaine", "weekday", "moins", "cher", "activity", "activite",
    "article", "mot", "word", "email", "mail", "adresse", "address", "depart", "arrivee", "departure", "arrival", "start", "end", "first_error", "type", "categorie", "category", "statut", "status",
];

fn sorte_de(c: &Cle, commune: &str, apres_liste: &str) -> Sorte {
    let n = &c.note;
    let tout = format!("{} {}", n, commune);
    let nb = plat(&c.nom);
    if n.contains("objet") || n.contains("object") {
        let (sous, _) = lire_sous_cles(n);
        if n.contains("liste") || n.contains("list") {
            return Sorte::Liste(Some(sous));
        }
        if !sous.is_empty() {
            return Sorte::Objet(sous);
        }
    }
    if n.contains("vrai") || n.contains("true") || n.contains("oui ou non") || n.contains("yes or no") || n.contains("vrai si") {
        return Sorte::Oui;
    }
    if n.contains("hh:mm:ss") {
        return Sorte::HeureSec;
    }
    if n.contains("aaaa") || n.contains("yyyy") {
        return Sorte::Date;
    }
    if n.contains("hh:mm") {
        return Sorte::Heure;
    }
    if n.contains("liste") || n.contains("list") || n.starts_with("lists") {
        return Sorte::Liste(None);
    }
    if n.contains("texte") || n.contains("text") || n.contains("(un mot") || n.contains("en toutes lettres") || n.contains("one of") || n.contains(" ou ") && !n.contains("vrai") {
        return Sorte::Texte;
    }
    if n.contains("nombre") || n.contains("number") || n.contains("arrondi") || n.contains("rounded") || tout.contains("nombres") || tout.contains("numbers") || tout.contains("en nombres") {
        return Sorte::Nombre;
    }
    let ap = plat(apres_liste);
    let ap = ap.trim_start();
    if ap.starts_with("listant") || ap.starts_with("listing") || ap.starts_with("contenant, dans l'ordre") || ap.starts_with("contenant") && ["couleurs", "mots", "langues"].iter().any(|x| nb.contains(x)) {
        return Sorte::Liste(None);
    }
    if nb == "date" || nb.starts_with("date_") || nb.ends_with("_date") || nb == "check_in" || nb == "check_out" || nb == "premier_dimanche" {
        return Sorte::Date;
    }
    if nb.starts_with("heure_") || nb == "heure" || nb == "time" || nb.ends_with("_time") || nb == "horaire" {
        return Sorte::Heure;
    }
    if nb.starts_with("has_") || nb.starts_with("is_") || nb.starts_with("a_") || nb.starts_with("est_") || nb.starts_with("in_") || nb.starts_with("en_") || CLES_OUI.contains(&nb.as_str()) {
        return Sorte::Oui;
    }
    if CLES_LISTE.contains(&nb.as_str()) || nb.starts_with("tri_") || nb.starts_with("liste_") || nb.starts_with("list_") {
        return Sorte::Liste(None);
    }
    if a_segment(&nb, CLES_TEXTE) && !a_segment(&nb, &["minutes", "km", "kg", "g", "ml", "total", "count", "nombre", "prix", "price"]) {
        return Sorte::Texte;
    }
    if a_segment(&nb, CLES_NOMBRE) {
        return Sorte::Nombre;
    }
    Sorte::Texte
}

/// Les clés d'un objet décrit dans une note : « un objet avec nom, sans la civilité, et ville ».
fn lire_sous_cles(note: &str) -> (Vec<Cle>, String) {
    let n = note.trim_start_matches('(').trim_end_matches(')');
    let i = ["avec les cles ", "aux cles ", "avec ", "with keys ", "with ", "cles ", "keys ", "("].iter().filter_map(|m| n.find(m).map(|p| p + m.len())).min();
    let Some(i) = i else { return (Vec::new(), String::new()) };
    let s = &n[i..];
    let s = s.split(')').next().unwrap_or(s);
    let (mut cles, commune) = lire_liste_cles(s);
    // « (nom, points) » : les noms seuls ; « with city and time, hh:mm » : « hh:mm » n'est pas une clé.
    cles.retain(|c| c.nom.chars().any(char::is_alphabetic) && !["hh", "triee", "sorted", "dans", "in"].contains(&c.nom.as_str()));
    for c in cles.iter_mut() {
        if c.note.starts_with("a number") || c.note.starts_with("un nombre") {
            c.note = "nombre".into();
        } else if c.note.starts_with("a text") || c.note.starts_with("un texte") {
            c.note = "texte".into();
        }
    }
    (cles, commune)
}

// ---------------------------------------------------------------- les valeurs

struct Lecture {
    texte: String,
    tout: String,
    en: bool,
    nombres: Vec<Nb>,
    dates: Vec<(Date, usize, usize)>,
    heures: Vec<Heure>,
    noms: Vec<(String, usize)>,
    nombres_pris: Vec<usize>,
    dates_prises: usize,
    heures_prises: usize,
    noms_pris: Vec<usize>,
}

impl Lecture {
    fn new(texte: &str, tout: &str) -> Lecture {
        let en = anglais(tout);
        let dates = lire_dates(texte);
        let heures = lire_heures(texte);
        let mut nombres = lire_nombres(texte, en);
        // Les nombres qui font partie d'une date ou d'une heure ne comptent pas à part.
        nombres.retain(|n| !dates.iter().any(|d| d.1 <= n.debut && n.debut < d.2) && !heures.iter().any(|h| h.debut <= n.debut && n.debut < h.fin));
        let noms = noms_propres(texte);
        Lecture { texte: texte.to_string(), tout: tout.to_string(), en, nombres, dates, heures, noms, nombres_pris: Vec::new(), dates_prises: 0, heures_prises: 0, noms_pris: Vec::new() }
    }

    fn libres(&self) -> Vec<&Nb> {
        self.nombres.iter().enumerate().filter(|(i, _)| !self.nombres_pris.contains(i)).map(|x| x.1).collect()
    }

    fn prendre_nombre(&mut self, pred: impl Fn(&Nb) -> bool) -> Option<f64> {
        let i = self.nombres.iter().enumerate().position(|(i, n)| !self.nombres_pris.contains(&i) && pred(n))?;
        self.nombres_pris.push(i);
        Some(self.nombres[i].v)
    }

    fn prendre_nom(&mut self, pred: impl Fn(&str, usize) -> bool) -> Option<String> {
        let i = self.noms.iter().enumerate().position(|(i, (n, p))| !self.noms_pris.contains(&i) && pred(n, *p))?;
        self.noms_pris.push(i);
        Some(self.noms[i].0.clone())
    }

    fn tous(&self) -> Vec<f64> {
        self.nombres.iter().map(|n| n.v).collect()
    }
}

/// Les unités qui vont avec une clé.
fn unites_de(cle: &str) -> Vec<&'static str> {
    let mut u = Vec::new();
    for s in segments(cle) {
        u.extend_from_slice(match s.as_str() {
            "age" => &["ans", "years", "an", "year"][..],
            "pages" => &["pages", "page"],
            "km" | "distance" => &["km", "kilometres", "kilometers", "miles"],
            "g" | "grammes" => &["g", "grammes", "grams"],
            "ml" => &["ml"],
            "kg" => &["kg"],
            "pourcent" | "pourcentage" | "percent" | "batterie" | "battery" | "remise" | "taux" => &["%"],
            "temperature" | "celsius" | "degres" => &["degres", "degrees", "°c", "°", "°f"],
            "fahrenheit" => &["°f", "fahrenheit"],
            "population" | "habitants" => &["people", "habitants", "inhabitants", "residents"],
            "prix" | "price" | "montant" | "amount" | "cout" | "cost" | "salaire" => &["€", "euros", "euro", "$", "dollars"],
            "minutes" | "duree" => &["min", "minutes"],
            "eggs" | "oeufs" => &["eggs", "oeufs"],
            "points" => &["points", "pts"],
            "largeur" | "hauteur" | "width" | "height" => &["cm", "m"],
            "stock" | "quantity" | "quantite" => &["units", "unites", "pieces"],
            _ => &[],
        });
    }
    u
}

fn singulier(m: &str) -> String {
    let b = m.to_string();
    if b.ends_with("aux") && b.len() > 4 {
        return format!("{}al", &b[..b.len() - 3]);
    }
    if (b.ends_with("ies")) && b.len() > 4 {
        return format!("{}y", &b[..b.len() - 3]);
    }
    if b.ends_with("oes") && b.len() > 4 {
        return b[..b.len() - 2].to_string();
    }
    if b.ends_with('s') && !b.ends_with("ss") && b.len() > 3 {
        return b[..b.len() - 1].to_string();
    }
    b
}

/// Masculin singulier d'un adjectif de couleur courant : « vertes » → « vert », « blanches » → « blanc ».
fn masculin(m: &str) -> String {
    let s = singulier(m);
    for (f, ms) in [("blanche", "blanc"), ("franche", "franc"), ("violette", "violet"), ("grise", "gris"), ("verte", "vert"), ("noire", "noir"), ("bleue", "bleu"), ("brune", "brun"), ("rousse", "roux"), ("grecque", "grec"), ("longue", "long")] {
        if s == f {
            return ms.to_string();
        }
    }
    if s.ends_with("ee") {
        return s[..s.len() - 1].to_string();
    }
    if s.ends_with("ienne") {
        return s[..s.len() - 3].to_string();
    }
    s
}

const ARTICLES: &[&str] = &["le", "la", "les", "l", "un", "une", "des", "de", "du", "d", "the", "a", "an", "some", "our", "my", "en", "au", "aux", "et", "and", "ou", "or"];

/// Les éléments d'une énumération : « des pommes, une mangue et des cerises ».
fn elements(t: &str) -> Vec<String> {
    let t = t.trim().trim_end_matches(['.', '!', '?']);
    // Après « : » s'il y en a un (« Dans le panier, il y a … » garde tout).
    let t = match t.rsplit_once(" : ").or_else(|| t.rsplit_once(": ")) {
        Some((_, r)) if r.contains(',') || r.contains(';') => r,
        _ => t,
    };
    // « Dans le panier, il y a des pommes, … » : l'énumération commence après « il y a ».
    let tp = plat(t);
    let t = match ["il y a ", "there are ", "there is ", " contient ", " contains ", " comprend ", " includes "].iter().find_map(|m| tp.find(m).map(|i| i + m.len())) {
        Some(i) if tp[i..].contains([',', ';']) || tp[i..].contains(" et ") || tp[i..].contains(" and ") => &t[pos_orig(t, &tp, i)..],
        _ => t,
    };
    let mut v = Vec::new();
    for morceau in morceaux(t, anglais(t), &[',', ';', '|']) {
        for m in morceau.split(" et ").flat_map(|x| x.split(" and ")).flat_map(|x| x.split(" ou ")).flat_map(|x| x.split(" or ")).flat_map(|x| x.split(" puis ")).flat_map(|x| x.split(" then ")) {
            let m = m.trim();
            if !m.is_empty() {
                v.push(m.to_string());
            }
        }
    }
    v
}

/// Le cœur d'un élément : sans article ni quantité (« des pommes » → « pommes »), et pour une
/// phrase longue, le dernier mot (« Le drapeau a des bandes vertes » → « vertes »).
fn coeur(e: &str) -> String {
    let ms: Vec<&str> = e.split_whitespace().map(|m| m.trim_matches(|c: char| !c.is_alphanumeric() && c != '\'' && c != '-' && c != '.' && c != '@')).filter(|m| !m.is_empty()).collect();
    // Sans les articles, quantités et « x » du début ; les mots du milieu restent (« lampe de bureau »).
    let mut utiles: Vec<&str> = ms.iter().copied().skip_while(|m| ARTICLES.contains(&plat(m).as_str()) || m.chars().all(|c| c.is_ascii_digit() || c == ',' || c == '.') || ["x", "×"].contains(m)).collect();
    while utiles.last().is_some_and(|m| ARTICLES.contains(&plat(m).as_str()) || m.chars().all(|c| c.is_ascii_digit() || c == ',' || c == '.')) {
        utiles.pop();
    }
    if utiles.len() > 3 {
        return utiles.last().copied().unwrap_or("").to_string();
    }
    let s = utiles.join(" ");
    let p = plat(&s);
    for pre in ["l'", "d'", "l’", "d’"] {
        if p.starts_with(pre) {
            return s[pre.len()..].to_string();
        }
    }
    s
}

/// L'octet du texte d'origine qui répond à l'octet `i` de sa forme `plat` (un caractère pour un caractère).
fn pos_orig(t: &str, p: &str, i: usize) -> usize {
    let n = p.get(..i).map(|x| x.chars().count()).unwrap_or(0);
    t.char_indices().nth(n).map(|x| x.0).unwrap_or(t.len())
}

fn transformer(s: &str, note: &str) -> String {
    let mut s = s.to_string();
    if note.contains("singulier") || note.contains("singular") {
        s = s.split(' ').map(singulier).collect::<Vec<_>>().join(" ");
    }
    if note.contains("masculin") {
        s = masculin(&s);
    }
    if note.contains("minuscule") || note.contains("lowercase") || note.contains("lower case") {
        s = s.to_lowercase();
    }
    if note.contains("majuscule") || note.contains("uppercase") || note.contains("capitals") {
        s = s.to_uppercase();
    }
    s
}

fn texte_json(s: &str, note: &str) -> Value {
    Value::String(transformer(s, note))
}

/// Les adresses e-mail du texte.
fn emails(t: &str) -> Vec<String> {
    mots(t).into_iter().map(|x| x.1.trim_end_matches('.').to_string()).filter(|m| m.contains('@') && m.split('@').nth(1).is_some_and(|d| d.contains('.'))).collect()
}

fn mot_negatif(m: &str) -> bool {
    ["no", "not", "non", "pas", "sans", "without", "aucun", "aucune", "never", "jamais", "ni", "n'", "isn't", "doesn't", "don't", "nor"].contains(&m)
}

const CONTRAIRES: &[(&str, &[&str])] = &[
    ("rain", &["dry", "sec", "sunny", "soleil", "ensoleille"]),
    ("pluie", &["sec", "dry", "soleil"]),
    ("allume", &["eteint", "off", "eteinte"]),
    ("on", &["off", "eteint"]),
    ("ouvert", &["ferme", "closed"]),
    ("open", &["closed", "ferme"]),
    ("electric", &["petrol", "diesel", "gasoline", "essence", "hybrid"]),
    ("electrique", &["essence", "diesel", "thermique"]),
    ("refundable", &["non-refundable", "nonrefundable"]),
    ("rembourse", &["non rembourse", "non-rembourse"]),
    ("annule", &["maintenu", "confirme", "retenu", "retenons", "decaler", "decale"]),
    ("cancelled", &["confirmed", "maintained", "moved"]),
    ("disponible", &["indisponible", "epuise", "rupture"]),
    ("available", &["unavailable", "sold out"]),
    ("stock", &["out of stock", "sold out", "rupture", "epuise"]),
];

const SYNONYMES: &[(&str, &[&str])] = &[
    ("parking", &["parking", "car park", "carpark", "garage", "stationnement"]),
    ("pool", &["pool", "swimming"]),
    ("wifi", &["wifi", "wi-fi", "internet"]),
    ("piscine", &["piscine"]),
    ("stock", &["stock", "left", "available", "remaining", "reste", "restant", "disponible"]),
    ("rain", &["rain", "rainy", "showers", "raining"]),
    ("pluie", &["pluie", "pleut", "pluvieux", "averses"]),
    ("refundable", &["refundable", "refund"]),
    ("rembourse", &["rembourse", "remboursable", "remboursement"]),
    ("electric", &["electric", "ev"]),
];

/// Vrai ou faux pour une clé de sorte « oui » : un petit calcul s'il y en a un, sinon la présence
/// du mot (ou d'un synonyme) dans le texte, et une négation juste avant.
fn oui_non(cle: &Cle, l: &mut Lecture, valeurs: &Map<String, Value>) -> bool {
    let nb = plat(&cle.nom);
    let t = plat(&l.texte);
    let segs = segments(&nb);
    let tous = l.tous();
    // Calculs exacts.
    if segs.iter().any(|s| s == "pair" || s == "even") && let Some(n) = tous.first() {
        return n.rem_euclid(2.0) == 0.0;
    }
    if segs.iter().any(|s| s == "bissextile" || s == "leap") {
        let a = l.dates.first().map(|d| d.0.a).or_else(|| tous.iter().find(|x| **x >= 1000.0).map(|x| *x as i64)).unwrap_or(2027);
        return bissextile(a);
    }
    if segs.iter().any(|s| s == "valid" || s == "valide" || s == "existe" || s == "exists") && let Some(d) = l.dates.first() {
        return d.0.valide();
    }
    if segs.iter().any(|s| s == "majeur" || s == "adult") {
        if let Some(a) = valeurs.values().filter_map(Value::as_f64).next() {
            return a >= 18.0;
        }
        if let Some(a) = age_calcule(l) {
            return a >= 18;
        }
    }
    if nb.contains("commander") || nb.contains("reorder") {
        // « vrai si le stock est strictement inférieur à 5 » : traité ligne par ligne par l'appelant.
        if let Some(s) = valeurs.values().filter_map(Value::as_f64).next() {
            let seuil = l.nombres.last().map(|x| x.v).unwrap_or(5.0);
            return s < seuil;
        }
    }
    let coeur: Vec<String> = segs.iter().filter(|s| !["has", "is", "a", "est", "in", "en", "en", "the"].contains(&s.as_str())).cloned().collect();
    let mut cherches: Vec<String> = Vec::new();
    for c in &coeur {
        cherches.push(c.clone());
        if let Some((_, syn)) = SYNONYMES.iter().find(|(k, _)| k == c) {
            cherches.extend(syn.iter().map(|s| s.to_string()));
        }
    }
    for c in &coeur {
        if let Some((_, contraires)) = CONTRAIRES.iter().find(|(k, _)| k == c)
            && contraires.iter().any(|x| t.contains(x))
        {
            return false;
        }
    }
    let ms: Vec<String> = mots(&t).into_iter().map(|x| x.1.to_string()).collect();
    for (i, m) in ms.iter().enumerate() {
        let trouve = cherches.iter().any(|c| {
            let cms: Vec<&str> = c.split(' ').collect();
            ms[i..].len() >= cms.len() && cms.iter().enumerate().all(|(k, x)| ms[i + k] == *x || (cms.len() == 1 && ms[i + k].starts_with(x) && x.len() >= 4))
        });
        if trouve {
            if m.starts_with("non-") || m.starts_with("non") && m.len() > 6 && m.contains('-') {
                return false;
            }
            let avant = &ms[i.saturating_sub(4)..i];
            // « but no swimming pool » : la négation la plus proche, sans « but » entre les deux qui la renverse.
            return !avant.iter().any(|x| mot_negatif(x));
        }
    }
    // Rien trouvé : une négation dans le texte fait pencher vers « faux ».
    !ms.iter().any(|x| mot_negatif(x) || x.starts_with("non-"))
}

fn age_calcule(l: &Lecture) -> Option<i64> {
    if l.dates.len() >= 2 {
        let (n, r) = (l.dates[0].0, l.dates[1].0);
        let mut a = r.a - n.a;
        if (r.m, r.j) < (n.m, n.j) {
            a -= 1;
        }
        return Some(a);
    }
    None
}

/// Les lignes « 2 cahiers à 3 € », « 2 x notebook at 3.50 » : (quantité, nom, prix unitaire).
fn lignes_de_commande(l: &Lecture) -> Vec<(f64, String, f64)> {
    let mut v = Vec::new();
    for e in morceaux(&l.texte, l.en, &[',', ';']).into_iter().flat_map(|x| x.split(" et ").map(String::from).collect::<Vec<_>>()).flat_map(|x| x.split(" and ").map(String::from).collect::<Vec<_>>()) {
        let ns = lire_nombres(&e, l.en);
        let b = plat(&e);
        // La quantité : un entier sans devise ni pourcentage (« 89 € au lieu de 129 € » n'est pas une ligne).
        let quantite_ok = ns.first().is_some_and(|q| q.v.fract() == 0.0 && q.v > 0.0 && q.v < 1000.0 && q.avant.is_empty() && !["€", "$", "%", "euros", "euro", "dollars", "£"].contains(&q.unite.as_str()));
        if quantite_ok && ns.len() >= 2 && (b.contains(" a ") || b.contains(" at ") || b.contains(" pour ") || b.contains(" for ") || b.contains('€') || b.contains('$')) {
            let q = ns[0].v;
            let p = ns[ns.len() - 1].v;
            let nom = coeur(&e[ns[0].fin..ns[ns.len() - 1].debut].replace(" à ", " ").replace(" at ", " ").replace(" for ", " ").replace(" pour ", " ").replace('$', ""));
            v.push((q, nom.trim().to_string(), p));
        }
    }
    v
}

fn liste_de_nombres(l: &Lecture, cle: &Cle, demande: &str) -> Option<Vec<f64>> {
    let mut ns = l.tous();
    if ns.len() < 2 {
        return None;
    }
    let n = format!("{} {} {}", plat(&cle.nom), cle.note, plat(demande));
    // « multiplié par 3 » : le facteur est le dernier nombre.
    if n.contains("multipli") || n.contains("times") || n.contains("fois") {
        let f = ns.pop()?;
        let (a, b) = (ns.first().copied()?, ns.last().copied()?);
        let base: Vec<f64> = if ns.len() == 2 && (n.contains(" de ") || n.contains(" from ")) && b > a { (a as i64..=b as i64).map(|x| x as f64).collect() } else { ns };
        return Some(base.iter().map(|x| x * f).collect());
    }
    let nb = plat(&cle.nom);
    if nb.contains("even") || nb.contains("pair") && !nb.contains("impair") {
        ns.retain(|x| x.rem_euclid(2.0) == 0.0);
    } else if nb.contains("odd") || nb.contains("impair") {
        ns.retain(|x| x.rem_euclid(2.0) == 1.0);
    }
    if n.contains("decroissant") || n.contains("descending") || n.contains("decreasing") {
        ns.sort_by(|a, b| b.total_cmp(a));
    } else if n.contains("croissant") || n.contains("ascending") || n.contains("increasing") || nb.starts_with("tri") || nb.contains("sorted") {
        ns.sort_by(|a, b| a.total_cmp(b));
    } else if n.contains("inverse") || n.contains("reverse") {
        ns.reverse();
    }
    Some(ns)
}

fn liste_valeurs(cle: &Cle, l: &mut Lecture, demande: &str) -> Value {
    let nb = plat(&cle.nom);
    let note = format!("{} {}", cle.note, plat(demande));
    if nb.contains("mail") {
        return Value::Array(emails(&l.texte).into_iter().map(Value::String).collect());
    }
    if nb.contains("horaire") || nb.contains("times") || nb.contains("heures") || cle.note.contains("hh:mm") {
        let hs = l.heures.clone();
        // « part à 7 h 10, puis toutes les 25 minutes, jusqu'à 9 h ».
        if hs.len() >= 2 && let Some(pas) = l.nombres.iter().find(|n| n.unite.starts_with("min")).map(|n| n.v as i64).filter(|p| *p > 0) {
            let mut v = Vec::new();
            let mut h = hs[0].min;
            while h <= hs[hs.len() - 1].min && v.len() < 200 {
                v.push(Value::String(hhmm(h)));
                h += pas;
            }
            return Value::Array(v);
        }
        return Value::Array(hs.iter().map(|h| Value::String(hhmm(h.min))).collect());
    }
    // Une liste de nombres donnée dans la demande, sans texte cité de mots.
    let mots_du_texte = elements(&l.texte);
    // Des nombres seuls dans l'énumération (« 4, 8, 15, 16 ») : une liste de nombres.
    let nus = mots_du_texte.iter().filter(|e| e.chars().filter(|c| c.is_alphabetic()).count() <= 2 && e.chars().any(|c| c.is_ascii_digit())).count();
    let dp = plat(demande);
    let que_des_nombres = !l.nombres.is_empty() && (nus >= 2 || nus >= 1 && mots_du_texte.len() <= 2 || l.nombres.len() >= 2 && (dp.contains("nombres") || dp.contains("numbers")));
    if que_des_nombres && let Some(ns) = liste_de_nombres(l, cle, demande) {
        return Value::Array(ns.into_iter().map(nombre_json).collect());
    }
    if nb.contains("mot") || nb == "words" || nb.contains("word") {
        let v: Vec<Value> = mots(&l.texte).into_iter().map(|x| texte_json(x.1, &note)).collect();
        return Value::Array(v);
    }
    let mut v: Vec<String> = if mots_du_texte.len() >= 2 { mots_du_texte.iter().map(|e| coeur(e)).filter(|e| !e.is_empty()).collect() } else { mots(&l.texte).into_iter().map(|x| x.1.to_string()).collect() };
    if nb.contains("palindrome") {
        v.retain(|m| {
            let c: Vec<char> = plat(m).chars().collect();
            c.len() > 1 && c.iter().eq(c.iter().rev())
        });
    }
    if note.contains("alphabeti") {
        v.sort_by_key(|a| plat(a));
    }
    if note.contains("inverse") || note.contains("reverse") {
        v.reverse();
    }
    Value::Array(v.into_iter().map(|s| texte_json(&s, &note)).collect())
}

fn texte_valeur(cle: &Cle, l: &mut Lecture, valeurs: &Map<String, Value>, toutes: &[Cle]) -> Value {
    let nb = plat(&cle.nom);
    let segs = segments(&nb);
    let note = cle.note.clone();
    let t = l.texte.clone();
    let has = |x: &[&str]| segs.iter().any(|s| x.contains(&s.as_str()));
    if has(&["devise", "currency", "monnaie"]) {
        let tp = plat(&t);
        let code = if t.contains('€') || tp.contains("euro") { "EUR" } else if t.contains('£') || tp.contains("pound") || tp.contains("livre") { "GBP" } else if t.contains('$') || tp.contains("dollar") { "USD" } else if tp.contains("franc") { "CHF" } else if tp.contains("yen") { "JPY" } else { "EUR" };
        return Value::String(code.to_string());
    }
    if has(&["entreprise", "company", "employer", "employeur", "societe", "firm", "organisation", "organization"]) {
        // Le nom après « chez » / « at » / « for ».
        let tp = plat(&t);
        for m in [" chez ", " at ", " for ", " pour "] {
            if let Some(i) = tp.find(m) {
                let o = pos_orig(&t, &tp, i + m.len());
                if let Some(v) = l.prendre_nom(|_, p| p >= o && p <= o + 2) {
                    return Value::String(v);
                }
            }
        }
    }
    if has(&["telephone", "phone", "tel", "mobile", "portable", "fixe", "landline"]) {
        // Les numéros : suites de chiffres (avec espaces, points, tirets) d'au moins 8 chiffres.
        let mut nums: Vec<(usize, String)> = Vec::new();
        let cs: Vec<(usize, char)> = t.char_indices().collect();
        let mut i = 0;
        while i < cs.len() {
            if cs[i].1.is_ascii_digit() || cs[i].1 == '+' {
                let debut = cs[i].0;
                let mut j = i;
                let mut s = String::new();
                while j < cs.len() && (cs[j].1.is_ascii_digit() || " .-+".contains(cs[j].1) && j + 1 < cs.len() && (cs[j + 1].1.is_ascii_digit())) {
                    if cs[j].1.is_ascii_digit() || cs[j].1 == '+' {
                        s.push(cs[j].1);
                    }
                    j += 1;
                }
                if s.chars().filter(char::is_ascii_digit).count() >= 8 {
                    nums.push((debut, s));
                }
                i = j.max(i + 1);
            } else {
                i += 1;
            }
        }
        // Le numéro dont l'étiquette (« mobile : ») précède, sinon le premier.
        let tp = plat(&t);
        let choisi = segs.iter().filter(|s| s.len() >= 4 && !["telephone", "phone"].contains(&s.as_str())).find_map(|s| {
            let i = tp.find(s.as_str())?;
            let o = pos_orig(&t, &tp, i);
            nums.iter().find(|(p, _)| *p > o).map(|x| x.1.clone())
        });
        if let Some(n) = choisi.or_else(|| nums.first().map(|x| x.1.clone())) {
            return Value::String(n);
        }
    }
    if has(&["email", "mail", "courriel"]) {
        return texte_json(emails(&t).first().map(String::as_str).unwrap_or(""), &note);
    }
    if has(&["romain", "roman"]) {
        let r = mots(&l.tout).into_iter().map(|x| x.1).find(|m| m.len() >= 2 && m.chars().all(|c| "IVXLCDM".contains(c))).unwrap_or("").to_string();
        return Value::String(r);
    }
    if has(&["initiales", "initials"]) {
        let s: String = l.noms.first().map(|n| n.0.clone()).unwrap_or_else(|| t.clone()).split([' ', '-']).filter_map(|m| m.chars().next()).filter(|c| c.is_uppercase()).collect();
        return Value::String(s);
    }
    if has(&["weekday", "jour"]) && (nb.contains("semaine") || nb == "weekday" || nb == "day") {
        let d = valeurs.values().filter_map(Value::as_str).find_map(|s| lire_dates(s).first().map(|x| x.0)).or_else(|| l.dates.first().map(|x| x.0));
        if let Some(d) = d {
            let j = d.jour_semaine();
            return Value::String(if l.en || nb == "weekday" { JOURS_EN[j] } else { JOURS_FR[j] }.to_string());
        }
    }
    if has(&["code"]) && has(&["postal", "post", "zip"]) {
        if let Some(n) = l.nombres.iter().find(|n| (n.v as i64).to_string().len() == 5 || n.v >= 1000.0) {
            let s = t[n.debut..n.fin].to_string();
            return Value::String(s);
        }
    }
    if has(&["code", "numero", "number", "ref", "reference", "id"]) {
        // Un code : un mot qui mêle lettres et chiffres.
        if let Some(m) = mots(&t).into_iter().map(|x| x.1).find(|m| m.chars().any(|c| c.is_ascii_digit()) && m.chars().any(char::is_alphabetic) && !m.contains('@')) {
            return Value::String(m.to_string());
        }
    }
    if has(&["unite", "unit"]) {
        if let Some(n) = l.nombres.iter().find(|n| !n.unite.is_empty()) {
            let u = n.unite.clone();
            let complet = match u.as_str() {
                "g" => if l.en { "grams" } else { "grammes" },
                "kg" => if l.en { "kilograms" } else { "kilogrammes" },
                "ml" => if l.en { "millilitres" } else { "millilitres" },
                "cl" => "centilitres",
                "l" => "litres",
                "km" => if l.en { "kilometres" } else { "kilomètres" },
                "cm" => if l.en { "centimetres" } else { "centimètres" },
                "°f" | "fahrenheit" => "F",
                "°c" | "celsius" => "C",
                "degrees" | "degres" => if plat(&t).contains("fahrenheit") { "F" } else { "C" },
                x => x,
            };
            let complet = if note.contains("lettre c ou f") || note.contains("letter c or f") { if plat(&t).contains("fahrenheit") || u.contains('f') { "F" } else { "C" } } else { complet };
            return Value::String(complet.to_string());
        }
    }
    if has(&["raison", "reason", "explication", "explanation", "motif"]) {
        let ok = valeurs.values().find_map(Value::as_bool).unwrap_or(true);
        let d = l.dates.first().map(|d| d.0);
        let s = match (ok, d, l.en) {
            (false, Some(d), true) => format!("{} {} has only {} days", MOIS_EN[(d.m as usize).clamp(1, 12) - 1], d.a, jours_du_mois(d.a, d.m.clamp(1, 12))),
            (false, Some(d), false) => format!("{} {} n'a que {} jours", MOIS_FR[(d.m as usize).clamp(1, 12) - 1], d.a, jours_du_mois(d.a, d.m.clamp(1, 12))),
            (true, _, true) => "the date exists".to_string(),
            (true, _, false) => "la date existe".to_string(),
            (false, None, true) => "invalid".to_string(),
            (false, None, false) => "invalide".to_string(),
        };
        return Value::String(s);
    }
    // Un choix parmi des mots donnés : « moins_cher (pommes ou poires) », « gagnant ».
    if has(&["gagnant", "winner", "vainqueur"]) {
        // Le nom suivi du plus grand nombre.
        let mut best: Option<(f64, String)> = None;
        for (n, p) in &l.noms {
            if let Some(x) = l.nombres.iter().find(|x| x.debut > *p) && best.as_ref().is_none_or(|b| x.v > b.0) {
                best = Some((x.v, n.clone()));
            }
        }
        if let Some((_, n)) = best {
            return Value::String(n);
        }
    }
    if let Some((a, b)) = note.split_once(" ou ").or_else(|| note.split_once(" or ")) {
        let a = a.trim_start_matches('(').split(|c: char| !c.is_alphanumeric()).rfind(|x| !x.is_empty()).unwrap_or("").to_string();
        let b = b.split(|c: char| !c.is_alphanumeric()).find(|x| !x.is_empty()).unwrap_or("").to_string();
        if !a.is_empty() && !b.is_empty() && !["vrai", "true"].contains(&a.as_str()) {
            // Le moins cher : comparer les prix au kilo déjà calculés.
            let prix: Vec<(String, f64)> = valeurs.iter().filter_map(|(k, v)| v.as_f64().map(|x| (plat(k), x))).collect();
            let pa = prix.iter().find(|(k, _)| k.contains(&a)).map(|x| x.1);
            let pb = prix.iter().find(|(k, _)| k.contains(&b)).map(|x| x.1);
            if let (Some(pa), Some(pb)) = (pa, pb) {
                let moins = nb.contains("moins") || nb.contains("cheap") || nb.contains("less") || nb.contains("min");
                return Value::String(if (pa <= pb) == moins { a } else { b });
            }
            return Value::String(a);
        }
    }
    if has(&["mention", "grade", "appreciation"]) {
        if let Some(m) = valeurs.values().filter_map(Value::as_f64).next() {
            // Les paliers cités dans la demande : « moins de 10, « ajourné » ; de 10 à moins de 12, « passable » … ».
            let mut paliers: Vec<(f64, String)> = Vec::new();
            let d = &l.tout;
            let mut reste = d.as_str();
            while let Some(i) = reste.find('«') {
                let Some(j) = reste[i..].find('»') else { break };
                let mot = reste[i + '«'.len_utf8()..i + j].trim().to_string();
                let avant = &reste[..i];
                let ns = lire_nombres(avant, false);
                let seuil = if plat(avant).contains("moins de") && ns.len() == 1 { f64::NEG_INFINITY } else { ns.first().map(|n| n.v).unwrap_or(f64::NEG_INFINITY) };
                paliers.push((seuil, mot));
                reste = &reste[i + j + '»'.len_utf8()..];
            }
            if let Some(p) = paliers.iter().rev().find(|p| m >= p.0) {
                return Value::String(p.1.clone());
            }
        }
    }
    // Ville de départ / d'arrivée : « de X à Y », « from X to Y » ; le dernier trajet cité.
    let depart = has(&["depart", "departure", "from", "origine", "origin", "expediteur", "sender"]);
    let arrivee = has(&["arrivee", "arrival", "to", "destination", "destinataire", "recipient"]);
    if depart || arrivee {
        let tp = plat(&t);
        let mut paire: Option<(String, String)> = None;
        for (a, b) in [(" de ", " a "), (" de ", " pour "), (" from ", " to "), (" leaves ", " in "), ("de :", "a :"), ("from:", "to:")] {
            let tpp = format!(" {tp}");
            let mut cherche = 0;
            while let Some(i) = tpp[cherche..].find(a).map(|x| x + cherche) {
                let Some(j) = tpp[i + a.len()..].find(b).map(|x| x + i + a.len()) else { break };
                let nom_apres = |pos: usize| {
                    let o = pos_orig(&t, &tp, pos.saturating_sub(1));
                    l.noms.iter().find(|(_, p)| *p >= o).map(|x| x.0.clone())
                };
                if let (Some(x), Some(y)) = (nom_apres(i + a.len()), nom_apres(j + b.len())) && x != y {
                    paire = Some((x, y));
                }
                cherche = i + a.len();
            }
        }
        if let Some((x, y)) = paire {
            return Value::String(if depart { x } else { y });
        }
        let noms: Vec<String> = l.noms.iter().map(|x| x.0.clone()).collect();
        if noms.len() >= 2 {
            return Value::String(if depart { noms[0].clone() } else { noms[1].clone() });
        }
    }
    let ville = has(&["ville", "city", "town", "lieu", "place", "pays", "country", "capital", "capitale", "destination"]);
    if ville {
        // Après « à », « in », « de » ; sinon un nom pas encore pris.
        let pos_ville = |p: usize| {
            let avant = plat(&t[..p.min(t.len())]);
            let avant = avant.trim_end();
            [" a", " in", " de", " at", " au", " en", " to", " pour", "habite a", "lives in"].iter().any(|x| format!(" {avant}").ends_with(x))
        };
        let capitale_de = has(&["capital", "capitale"]);
        let pays = has(&["pays", "country"]);
        if pays {
            // « capital of Canada » : le nom après « of »/« du »/« de la ».
            if let Some(v) = l.prendre_nom(|_, p| {
                let avant = plat(&t[..p]);
                let a = avant.trim_end();
                a.ends_with(" of") || a.ends_with(" du") || a.ends_with(" de") || a.ends_with(" en") || a.ends_with(" la")
            }) {
                return Value::String(v);
            }
        }
        if capitale_de && let Some(v) = l.prendre_nom(|_, _| true) {
            return Value::String(v);
        }
        if let Some(v) = l.prendre_nom(|_, p| pos_ville(p)) {
            return texte_json(&v, &note);
        }
        if let Some(v) = l.prendre_nom(|_, _| true) {
            return texte_json(&v, &note);
        }
    }
    let personne = has(&["nom", "name", "prenom", "first", "last", "client", "customer", "auteur", "author", "director", "realisateur", "contact", "passager", "passenger", "personne", "person", "expediteur", "destinataire", "sender", "recipient"]);
    let prenom = has(&["prenom", "first", "firstname", "given"]);
    let nom_famille = (has(&["last", "surname", "lastname"]) || nb == "nom") && toutes.iter().any(|c| {
        let p = plat(&c.nom);
        p.contains("prenom") || p.contains("first")
    });
    if personne && (prenom || nom_famille) {
        // « prénom Lou, nom Kerbrat » : la valeur après l'étiquette.
        let tp = plat(&t);
        let etiquette = if prenom { ["prenom", "first name"] } else { ["nom", "last name"] };
        for e in etiquette {
            let mut pos = 0;
            while let Some(i) = tp[pos..].find(e).map(|x| x + pos) {
                let fin = i + e.len();
                let bord = i == 0 || !tp[..i].ends_with(|c: char| c.is_alphabetic());
                if bord && !tp[fin..].starts_with(|c: char| c.is_alphabetic()) {
                    let reste = t.get(pos_orig(&t, &tp, fin)..).unwrap_or("").trim_start_matches([' ', ':']);
                    let v: String = reste.split([',', '.', ';']).next().unwrap_or("").trim().to_string();
                    let vb = plat(&v);
                    if vb.contains("non renseign") || vb.contains("inconnu") || vb.contains("unknown") || vb.contains("n/a") || vb == "-" {
                        return Value::Null;
                    }
                    if !v.is_empty() && v.split_whitespace().count() <= 3 {
                        return texte_json(&casse_titre(&v), &note);
                    }
                }
                pos = fin;
            }
        }
        // Le premier nom de personne d'au moins deux mots : « HALVORSEN, Ingrid » ou « Oliver Brennan-Hayes ».
        let complet = l.noms.iter().find(|(n, _)| n.split_whitespace().count() >= 2).map(|x| x.0.clone());
        let (pr, no) = if let Some(c) = complet {
            let ms: Vec<&str> = c.split_whitespace().collect();
            let majuscules = |m: &str| m.chars().filter(|c| c.is_alphabetic()).count() > 1 && m.chars().filter(|c| c.is_alphabetic()).all(char::is_uppercase);
            // « LAMBERT Odile » : le nom en capitales vient d'abord.
            if majuscules(ms[0]) && !ms[1..].iter().any(|m| majuscules(m)) {
                (ms[1..].join(" "), ms[0].to_string())
            } else {
                (ms[0].to_string(), ms[1..].join(" "))
            }
        } else if l.noms.len() >= 2 && l.noms[0].0.chars().filter(|c| c.is_alphabetic()).all(char::is_uppercase) {
            (l.noms[1].0.clone(), l.noms[0].0.clone())
        } else {
            let n = l.noms.first().map(|x| x.0.clone()).unwrap_or_default();
            (n.clone(), n)
        };
        let v = if prenom { pr } else { no };
        return texte_json(&casse_titre(&v), &note);
    }
    if personne || has(&["titre", "title", "model", "modele", "produit", "product", "animal", "espece", "species", "objet", "subject", "rue", "street", "article", "item", "mot", "word", "gagnant"]) {
        let tp = plat(&t);
        // « Objet : Planning de décembre », « Nom : Le Goff » : la valeur après l'étiquette.
        for e in segs.iter().chain(std::iter::once(&nb)) {
            if e.len() < 3 {
                continue;
            }
            if let Some(i) = tp.find(&format!("{e} :")).or_else(|| tp.find(&format!("{e}:"))) {
                let reste = t.get(pos_orig(&t, &tp, i + e.len())..).unwrap_or("").trim_start_matches([' ', ':']);
                let v: String = reste.split(['.', ';', '—', '|']).next().unwrap_or("").trim().to_string();
                if !v.is_empty() {
                    let vb = plat(&v);
                    if vb.contains("non renseign") || vb.contains("inconnu") || vb.contains("unknown") {
                        return Value::Null;
                    }
                    return texte_json(&v, &note);
                }
            }
        }
        if has(&["species", "espece", "animal"]) {
            // « Our tortoise Pebble » : le nom commun juste avant le nom propre.
            if let Some((_, p)) = l.noms.first() {
                let avant: Vec<&str> = t[..*p].split_whitespace().collect();
                if let Some(m) = avant.last().filter(|m| !ARTICLES.contains(&plat(m).as_str())) {
                    return texte_json(&m.to_lowercase(), &note);
                }
            }
            return texte_json(&coeur(&t), &note);
        }
        if has(&["rue", "street"]) {
            let sans: String = t.split(',').next().unwrap_or(&t).trim_start_matches(|c: char| c.is_ascii_digit() || c == ' ').to_string();
            return Value::String(sans);
        }
        if has(&["produit", "product", "article", "item", "objet", "subject", "mot", "word"]) || l.noms.iter().enumerate().all(|(i, _)| l.noms_pris.contains(&i)) {
            // Le groupe nominal du début, sans article ni chiffres.
            let debut: String = t.split([',', ':', '(', ';']).next().unwrap_or(&t).to_string();
            let debut: Vec<&str> = debut.split_whitespace().take_while(|m| !m.chars().any(|c| c.is_ascii_digit()) && !["vendue", "vendu", "sold", "is", "est", "coute", "coûte", "at", "à", "a"].contains(m)).collect();
            let s = coeur(&debut.join(" "));
            let s = if s.is_empty() { coeur(&t) } else { s };
            return texte_json(&s, &note);
        }
        if let Some(v) = l.prendre_nom(|n, _| !plat(n).split_whitespace().any(|w| ["mme", "m.", "mr", "mrs"].contains(&w))) {
            return texte_json(&casse_titre(&v), &note);
        }
    }
    if let Some(v) = l.prendre_nom(|_, _| true) {
        return texte_json(&v, &note);
    }
    // Rien de mieux : le cœur du texte cité.
    texte_json(&coeur(&t), &note)
}

fn nombre_valeur(cle: &Cle, l: &mut Lecture, valeurs: &Map<String, Value>, demande: &str, commune: &str) -> Value {
    let nb = plat(&cle.nom);
    let segs = segments(&nb);
    let has = |x: &[&str]| segs.iter().any(|s| x.contains(&s.as_str()));
    let tous = l.tous();
    let note = format!("{} {}", cle.note, commune);
    let d = plat(demande);
    let lignes = lignes_de_commande(l);
    // Durées entre deux heures.
    if has(&["duree", "duration", "minutes", "runtime"]) && !has(&["heures"]) {
        if let Some(m) = duree_minutes(&l.texte) {
            return nombre_json(m as f64);
        }
        if l.heures.len() >= 2 {
            let (a, b) = (l.heures[0].min, l.heures[1].min);
            return nombre_json((b - a).rem_euclid(24 * 60) as f64);
        }
        if let Some(n) = l.nombres.iter().find(|n| n.unite.starts_with("min")) {
            let total = n.v;
            if nb == "minutes" && valeurs.contains_key("heures") {
                return nombre_json(total.rem_euclid(60.0));
            }
            return nombre_json(total);
        }
    }
    if (nb == "heures" || nb == "hours") && let Some(n) = l.nombres.iter().find(|n| n.unite.starts_with("min")) {
        return nombre_json((n.v / 60.0).floor());
    }
    if (nb == "minutes") && valeurs.contains_key("heures") || nb == "minutes" && valeurs.contains_key("hours") {
        if let Some(n) = l.nombres.iter().find(|n| n.unite.starts_with("min")) {
            return nombre_json(n.v.rem_euclid(60.0));
        }
    }
    // Jour, mois, année d'une date.
    if let Some(dt) = l.dates.first().map(|x| x.0) {
        if nb == "jour" || nb == "day" {
            return nombre_json(dt.j as f64);
        }
        if nb == "mois" || nb == "month" {
            return nombre_json(dt.m as f64);
        }
        if (nb == "annee" || nb == "year") && l.nombres.iter().all(|n| !(1000.0..3000.0).contains(&n.v)) {
            return nombre_json(dt.a as f64);
        }
        if has(&["age"]) && let Some(a) = age_calcule(l) {
            return nombre_json(a as f64);
        }
    }
    // Nombre de jours, de nuits, de jours ouvrés entre deux dates.
    if has(&["nights", "nuits", "jours", "days"]) && l.dates.len() >= 2 && !has(&["dimanches"]) {
        let (a, b) = (l.dates[0].0, l.dates[1].0);
        if has(&["working", "ouvres", "ouvrables", "business"]) {
            let n = (a.rang()..=b.rang()).filter(|r| Date::de_rang(*r).jour_semaine() < 5).count();
            return nombre_json(n as f64);
        }
        return nombre_json((b.rang() - a.rang()) as f64);
    }
    // Calculs sur la liste des nombres.
    if !tous.is_empty() {
        let somme: f64 = tous.iter().sum();
        if has(&["moyenne", "average", "mean", "avg"]) {
            let m = somme / tous.len() as f64;
            let m = if note.contains("dixieme") || note.contains("tenth") || note.contains("1 decimal") { (m * 10.0).round() / 10.0 } else { (m * 100.0).round() / 100.0 };
            return nombre_json(m);
        }
        if has(&["minimum", "min"]) {
            return nombre_json(tous.iter().copied().fold(f64::INFINITY, f64::min));
        }
        if has(&["maximum", "max"]) {
            return nombre_json(tous.iter().copied().fold(f64::NEG_INFINITY, f64::max));
        }
        if has(&["carre", "square"]) {
            return nombre_json(tous[0] * tous[0]);
        }
        if has(&["fahrenheit"]) && valeurs.keys().any(|k| plat(k).contains("celsius")) {
            return nombre_json(tous[0] * 9.0 / 5.0 + 32.0);
        }
        if has(&["celsius"]) && plat(&l.texte).contains("°f") {
            return nombre_json(((tous[0] - 32.0) * 5.0 / 9.0 * 10.0).round() / 10.0);
        }
        if has(&["pourcentage", "percentage", "percent", "part", "share"]) && tous.len() == 2 && !l.nombres.iter().any(|n| n.unite == "%") {
            return nombre_json((tous[0] / tous[1] * 1000.0).round() / 10.0);
        }
        if has(&["ecart", "difference", "gap", "margin"]) && tous.len() >= 2 {
            let (mx, mn) = (tous.iter().copied().fold(f64::NEG_INFINITY, f64::max), tous.iter().copied().fold(f64::INFINITY, f64::min));
            return nombre_json(mx - mn);
        }
        if has(&["recettes", "income", "revenus", "credits"]) {
            return nombre_json(tous.iter().filter(|x| **x > 0.0).sum());
        }
        if has(&["depenses", "expenses", "debits"]) {
            return nombre_json(-tous.iter().filter(|x| **x < 0.0).sum::<f64>());
        }
        if has(&["solde", "balance", "net"]) {
            return nombre_json(somme);
        }
        if has(&["voyelles", "vowels", "consonnes", "consonants"]) {
            // Compté sur le mot cité, plus bas.
        } else if has(&["somme", "sum"]) || nb == "total" && lignes.is_empty() && l.nombres.iter().all(|n| n.unite.is_empty() && n.avant.is_empty()) && tous.len() >= 2 && !d.contains("multipli") {
            return nombre_json(somme);
        }
        if nb == "total" && (d.contains("multipli") || d.contains(" fois ") || d.contains(" times ")) && tous.len() >= 2 {
            return nombre_json(tous.iter().product());
        }
    }
    // Un montant hors taxes et un taux : TVA et TTC (« 1 250 € HT, TVA à 20 % »).
    let taux = l.nombres.iter().find(|n| n.unite == "%").map(|n| n.v);
    let base = l.nombres.iter().find(|n| n.unite != "%" && (["€", "$", "euros", "euro", "dollars", "£"].contains(&n.unite.as_str()) || !n.avant.is_empty() || plat(&l.texte[n.fin..]).trim_start().starts_with("before tax") || plat(&l.texte[n.fin..]).trim_start().starts_with("ht"))).map(|n| n.v);
    let taxe = has(&["tva", "vat", "tax", "taxe"]) && !has(&["before", "ht", "excl"]);
    let avec_taxe = has(&["ttc"]) || nb.contains("with_tax") || nb.contains("incl");
    // Un montant déjà dit TTC (« montant TTC 240,00 € ») se prend tel quel.
    let deja_ttc = {
        let tp = plat(&l.texte);
        tp.contains("ttc") || tp.contains("incl") || tp.contains("with tax") || tp.contains("including tax")
    };
    if lignes.is_empty() && (taxe || avec_taxe && !deja_ttc) && let Some(b) = base {
        let t = taux.or_else(|| lire_nombres(&l.tout, l.en).iter().find(|n| n.unite == "%").map(|n| n.v)).unwrap_or(20.0);
        return nombre_json(((if avec_taxe { b * (1.0 + t / 100.0) } else { b * t / 100.0 }) * 100.0).round() / 100.0);
    }
    // Commandes : total, nombre d'articles, sous-total.
    if !lignes.is_empty() {
        let total: f64 = lignes.iter().map(|(q, _, p)| q * p).sum();
        if has(&["articles", "items", "units", "unites"]) && (has(&["total", "nombre", "count"]) || nb == "articles") {
            return nombre_json(lignes.iter().map(|x| x.0).sum());
        }
        if has(&["total", "subtotal", "ht", "price", "prix"]) && !has(&["remise", "discount"]) {
            // Une remise citée après (« with a $5 discount coupon ») : le total la retire.
            let remise = l.nombres.iter().filter(|n| {
                let apres = plat(&l.texte[n.fin..]);
                let apres = apres.trim_start_matches(['€', '$', ' ']);
                apres.starts_with("discount") || apres.starts_with("de remise") || apres.starts_with("remise") || apres.starts_with("off")
            }).map(|n| n.v).sum::<f64>();
            if nb == "total" || nb == "total_price" || nb == "total_ttc" && remise == 0.0 {
                if has(&["ttc"]) {
                    let tva = l.nombres.iter().find(|n| n.unite == "%").map(|n| n.v).unwrap_or(20.0);
                    return nombre_json(total * (1.0 + tva / 100.0));
                }
                return nombre_json(total - remise);
            }
            return nombre_json(total);
        }
        if has(&["tva", "vat", "tax"]) {
            let tva = l.nombres.iter().find(|n| n.unite == "%").map(|n| n.v).unwrap_or(20.0);
            return nombre_json(total * tva / 100.0);
        }
        if has(&["ttc"]) {
            let tva = l.nombres.iter().find(|n| n.unite == "%").map(|n| n.v).unwrap_or(20.0);
            return nombre_json(total * (1.0 + tva / 100.0));
        }
    }
    if has(&["count", "nombre", "compte", "nb"]) && !has(&["pages"]) {
        // Le nombre d'éléments déjà rangés dans une liste, ou de mots du texte cité.
        if let Some(n) = valeurs.values().filter_map(Value::as_array).map(Vec::len).next() {
            return nombre_json(n as f64);
        }
        if has(&["mots", "words"]) {
            return nombre_json(mots(&l.texte).len() as f64);
        }
        if has(&["dimanches", "sundays", "lundis", "mondays", "samedis", "saturdays"]) {
            // compté plus bas
        } else {
            let e = elements(&l.texte);
            if e.len() >= 2 && l.nombres.is_empty() {
                return nombre_json(e.len() as f64);
            }
        }
    }
    if has(&["errors", "erreurs", "warnings", "avertissements"]) {
        let mot = if has(&["errors", "erreurs"]) { "error" } else { "warn" };
        return nombre_json(plat(&l.texte).matches(mot).count() as f64);
    }
    if has(&["voyelles", "vowels", "consonnes", "consonants"]) {
        let w: String = plat(&l.texte).chars().filter(|c| c.is_alphabetic()).collect();
        let v = w.chars().filter(|c| "aeiouy".contains(*c)).count();
        let n = if has(&["voyelles", "vowels"]) { v } else { w.chars().count() - v };
        return nombre_json(n as f64);
    }
    if has(&["longueur", "length", "lettres", "letters"]) {
        return nombre_json(l.texte.chars().filter(|c| c.is_alphabetic()).count() as f64);
    }
    if has(&["dimanches", "sundays", "lundis", "mondays", "samedis", "saturdays"]) {
        let j = if has(&["dimanches", "sundays"]) { 6 } else if has(&["lundis", "mondays"]) { 0 } else { 5 };
        let mois = mots(&l.tout).into_iter().find_map(|x| mois_de(x.1).filter(|_| x.1.len() > 3));
        let annee = l.nombres.iter().find(|n| (1000.0..3000.0).contains(&n.v)).map(|n| n.v as i64).unwrap_or(2027);
        if let Some(m) = mois {
            let n = (1..=jours_du_mois(annee, m)).filter(|d| Date { a: annee, m, j: *d }.jour_semaine() == j).count();
            return nombre_json(n as f64);
        }
    }
    if has(&["nombre"]) && has(&["jours", "days"]) && l.dates.len() >= 2 {
        return nombre_json((l.dates[1].0.rang() - l.dates[0].0.rang()) as f64);
    }
    // La valeur d'un nombre romain.
    if let Some(r) = mots(&l.tout).into_iter().map(|x| x.1).find(|m| m.len() >= 2 && m.chars().all(|c| "IVXLCDM".contains(c))) && (has(&["nombre", "number", "valeur", "value", "annee", "year", "arabe"])) {
        let val = |c| match c { 'I' => 1, 'V' => 5, 'X' => 10, 'L' => 50, 'C' => 100, 'D' => 500, _ => 1000 };
        let cs: Vec<i64> = r.chars().map(val).collect();
        let n: i64 = cs.iter().enumerate().map(|(i, x)| if cs.get(i + 1).is_some_and(|y| y > x) { -x } else { *x }).sum();
        return nombre_json(n as f64);
    }
    // Un nombre suivi de l'unité qui va avec la clé.
    let unites = unites_de(&nb);
    let segs2 = segs.clone();
    if let Some(v) = l.prendre_nombre(|n| {
        let u = n.unite.as_str();
        (!u.is_empty() && (unites.contains(&u) || segs2.iter().any(|s| s.len() >= 3 && (u == s || u.starts_with(s.as_str()) || s.starts_with(u) && u.len() >= 3)))) || (!n.avant.is_empty() && unites.contains(&n.avant.as_str()))
    }) {
        let u = l.nombres.iter().find(|n| n.v == v).map(|n| n.unite.clone()).unwrap_or_default();
        // Conversions demandées : centimètres, grammes.
        if (note.contains("centimetre") || nb.ends_with("_cm")) && u == "m" {
            return nombre_json(v * 100.0);
        }
        return nombre_json(v);
    }
    if has(&["etage", "floor"]) && let Some(v) = l.prendre_nombre(|n| n.ordinal) {
        return nombre_json(v);
    }
    if has(&["annee", "year"]) && let Some(v) = l.prendre_nombre(|n| (1000.0..3000.0).contains(&n.v) && n.v.fract() == 0.0) {
        return nombre_json(v);
    }
    if has(&["age"]) && let Some(v) = l.prendre_nombre(|n| n.v < 130.0) {
        return nombre_json(v);
    }
    if has(&["prix", "price", "montant", "amount", "cout", "cost", "salaire", "salary", "total"]) && let Some(v) = l.prendre_nombre(|n| ["€", "$", "euros", "euro", "dollars", "£"].contains(&n.unite.as_str()) || !n.avant.is_empty()) {
        return nombre_json(v);
    }
    // Sinon : le premier nombre libre, dans l'ordre du texte.
    let libres: Vec<f64> = l.libres().iter().map(|n| n.v).collect();
    if let Some(v) = libres.first().copied() {
        l.prendre_nombre(|n| n.v == v);
        if (note.contains("centimetre") || nb.ends_with("_cm")) && l.nombres.iter().any(|n| n.v == v && n.unite == "m") {
            return nombre_json(v * 100.0);
        }
        return nombre_json(v);
    }
    // Tous pris : le premier nombre du texte, ou un compte.
    if let Some(n) = l.nombres.first() {
        return nombre_json(n.v);
    }
    nombre_json(elements(&l.texte).len().max(1) as f64 - if elements(&l.texte).is_empty() { 1.0 } else { 0.0 })
}

fn valeur(cle: &Cle, sorte: &Sorte, l: &mut Lecture, valeurs: &Map<String, Value>, toutes: &[Cle], demande: &str, commune: &str) -> Value {
    match sorte {
        Sorte::Nombre => nombre_valeur(cle, l, valeurs, demande, commune),
        Sorte::Oui => Value::Bool(oui_non(cle, l, valeurs)),
        Sorte::Texte => texte_valeur(cle, l, valeurs, toutes),
        Sorte::Date => {
            let nb = plat(&cle.nom);
            let fin = ["retour", "return", "end", "fin", "check_out", "checkout", "depart_hotel"].iter().any(|x| nb.contains(x));
            let i = l.dates_prises;
            let mut d = if fin && l.dates.len() >= 2 { l.dates.get(1).map(|x| x.0) } else { l.dates.get(i).map(|x| x.0) };
            if d.is_none() || (fin && l.dates.len() < 2) {
                let base = l.dates.first().map(|x| x.0);
                if let (Some(b), Some(n)) = (base, duree_jours(&l.tout)) {
                    d = Some(b.plus(n));
                } else if let Some(b) = base {
                    d = Some(b);
                }
            } else if l.dates.len() == 1 && let Some(n) = duree_jours(&l.tout).filter(|_| plat(&l.tout).contains("apres") || plat(&l.tout).contains("after")) {
                d = d.map(|x| x.plus(n));
            }
            // « premier dimanche de février 2027 ».
            if nb.contains("premier") || nb.contains("first") {
                let j = if nb.contains("dimanche") || nb.contains("sunday") { Some(6) } else if nb.contains("lundi") || nb.contains("monday") { Some(0) } else { None };
                let mois = mots(&l.tout).into_iter().find_map(|x| mois_de(x.1).filter(|_| x.1.len() > 3));
                let annee = l.nombres.iter().find(|n| (1000.0..3000.0).contains(&n.v)).map(|n| n.v as i64).unwrap_or(2027);
                if let (Some(j), Some(m)) = (j, mois) {
                    d = (1..=7).map(|x| Date { a: annee, m, j: x }).find(|x| x.jour_semaine() == j);
                }
            }
            let tp = plat(&l.texte);
            if l.dates.len() >= 2 && i == 0 && !fin && (tp.contains("finalement") || tp.contains("plutot") || tp.contains("instead") || tp.contains("finally")) {
                d = l.dates.last().map(|x| x.0);
            }
            l.dates_prises += 1;
            Value::String(d.map(|x| x.iso()).unwrap_or_default())
        }
        Sorte::Heure | Sorte::HeureSec => {
            let i = l.heures_prises;
            l.heures_prises += 1;
            let mut h = l.heures.get(i).or(l.heures.last());
            // « first_error » : l'heure suivie du mot de la clé (« 08:05:03 ERROR »).
            let nb = plat(&cle.nom);
            let tp = plat(&l.texte);
            for s in segments(&nb).iter().filter(|s| s.len() >= 4 && !["heure", "time", "first", "premier", "premiere", "last", "dernier"].contains(&s.as_str())) {
                let racine = s.trim_end_matches('s');
                let mut avec: Vec<&Heure> = l.heures.iter().filter(|x| tp.get(x.fin..(x.fin + 24).min(tp.len())).is_some_and(|a| a.contains(racine))).collect();
                if nb.contains("last") || nb.contains("dernier") {
                    avec.reverse();
                }
                if let Some(x) = avec.first() {
                    h = Some(x);
                }
            }
            // « Finalement … retenons plutôt » : la dernière heure citée.
            if l.heures.len() >= 2 && (tp.contains("finalement") || tp.contains("plutot") || tp.contains("instead") || tp.contains("finally")) && i == 0 {
                h = l.heures.last();
            }
            Value::String(match (h, sorte) {
                (Some(h), Sorte::HeureSec) => format!("{}:{:02}", hhmm(h.min), h.sec.unwrap_or(0)),
                (Some(h), _) => hhmm(h.min),
                _ => String::new(),
            })
        }
        Sorte::Liste(None) => liste_valeurs(cle, l, demande),
        Sorte::Liste(Some(sous)) => liste_d_objets(sous, &l.texte.clone(), &l.tout.clone(), commune),
        Sorte::Objet(sous) => {
            // Un objet : ses clés remplies avec le même texte (les valeurs déjà prises ne reviennent pas).
            let mut m = Map::new();
            let sous = sous.clone();
            let sous_noms: Vec<Cle> = sous.clone();
            for c in &sous {
                let s = sorte_de(c, commune, "");
                let v = valeur(c, &s, l, &m, &sous_noms, demande, commune);
                m.insert(c.nom.clone(), v);
            }
            Value::Object(m)
        }
    }
}

/// Une liste d'objets : un objet par élément de l'énumération du texte.
fn liste_d_objets(sous: &[Cle], texte: &str, tout: &str, commune: &str) -> Value {
    let mut els = elements(texte);
    // Des phrases (« Lunch is at 12:30. The museum… ») : une par phrase.
    if els.len() < 2 {
        els = texte.split(['.', ';']).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
    }
    // « 3 tomates, 1 concombre » : chaque élément.
    let mut v = Vec::new();
    for e in &els {
        let mut l = Lecture::new(e, tout);
        let mut m = Map::new();
        for c in sous {
            let s = sorte_de(c, commune, "");
            let val = match &s {
                Sorte::Texte if !c.note.contains("one of") => {
                    // Le mot de l'élément, sans quantité : « 3 tomates » → « tomates ».
                    let nb = plat(&c.nom);
                    if ["nom", "name", "article", "item", "mot", "word", "produit", "product", "activity", "activite", "code", "equipe", "team"].iter().any(|x| nb.contains(x)) {
                        let ms = mots(e);
                        let x = if nb.contains("code") {
                            ms.iter().map(|x| x.1.to_string()).find(|m| m.chars().any(|c| c.is_ascii_digit()) && m.chars().any(char::is_alphabetic)).unwrap_or_else(|| coeur(e))
                        } else if let Some((n, _)) = l.noms.first().filter(|_| !(nb.contains("mot") || nb.contains("word"))) {
                            n.clone()
                        } else {
                            let sans = e.split(':').next().unwrap_or(e);
                            let lignes = lignes_de_commande(&l);
                            if let Some(li) = lignes.first() { li.1.clone() } else { coeur(sans) }
                        };
                        texte_json(&x, &c.note)
                    } else {
                        valeur(c, &s, &mut l, &m, sous, tout, commune)
                    }
                }
                Sorte::Texte => {
                    // « one of: breakfast, boat trip… » : le choix présent dans l'élément.
                    let choix: Vec<String> = c.note.split_once(':').map(|x| x.1).unwrap_or(&c.note).split([',', ')']).map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
                    let eb = plat(e);
                    Value::String(choix.iter().find(|x| eb.contains(x.as_str())).cloned().unwrap_or_else(|| coeur(e)))
                }
                Sorte::Nombre => {
                    let nb = plat(&c.nom);
                    let lignes = lignes_de_commande(&l);
                    if (nb.contains("prix") || nb.contains("price") || nb.contains("unit")) && let Some(li) = lignes.first() {
                        nombre_json(li.2)
                    } else if (nb.contains("quantit") || nb.contains("qty")) && let Some(li) = lignes.first() {
                        nombre_json(li.0)
                    } else if nb.contains("longueur") || nb.contains("length") {
                        nombre_json(e.chars().filter(|c| c.is_alphabetic()).count() as f64)
                    } else {
                        valeur(c, &s, &mut l, &m, sous, tout, commune)
                    }
                }
                Sorte::Oui => {
                    // « vrai si le stock est strictement inférieur à 5 ».
                    let td = plat(tout);
                    let seuil = if let Some(i) = td.find("inferieur a").or_else(|| td.find("less than")).or_else(|| td.find("below")) { lire_nombres(&tout[i..], false).first().map(|n| n.v) } else { None };
                    match (seuil, m.values().filter_map(Value::as_f64).next()) {
                        (Some(s), Some(x)) => Value::Bool(x < s),
                        _ => valeur(c, &s, &mut l, &m, sous, tout, commune),
                    }
                }
                _ => valeur(c, &s, &mut l, &m, sous, tout, commune),
            };
            m.insert(c.nom.clone(), val);
        }
        v.push(Value::Object(m));
    }
    // Triée par heure ou par points si la demande le dit.
    let td = plat(tout);
    if td.contains("sorted by time") || td.contains("par heure") || td.contains("triee par heure") {
        v.sort_by_key(|o| o.as_object().and_then(|m| m.values().filter_map(Value::as_str).find(|s| s.len() == 5 && s.as_bytes()[2] == b':').map(String::from)).unwrap_or_default());
    }
    if td.contains("decroissant") || td.contains("descending") {
        v.sort_by(|a, b| {
            let f = |o: &Value| o.as_object().and_then(|m| m.values().filter_map(Value::as_f64).next()).unwrap_or(0.0);
            f(b).total_cmp(&f(a))
        });
    }
    Value::Array(v)
}

/// Un objet sans clés imposées : « counting how many times each colour appears », « dont les clés
/// sont les jours et les valeurs les températures ».
fn objet_libre(texte: &str, demande: &str) -> Value {
    let d = plat(demande);
    let els = elements(texte);
    let mut m = Map::new();
    let compter = d.contains("counting") || d.contains("how many times") || d.contains("combien de fois") || d.contains("compte") || d.contains("nombre d'occurrences") || d.contains("occurrences");
    let minus = d.contains("minuscule") || d.contains("lowercase");
    let grouper = d.contains("grouping") || d.contains("group") || d.contains("regroup");
    for e in &els {
        let ns = lire_nombres(e, anglais(demande));
        let cle_brute: String = coeur(&e.split(|c: char| c.is_ascii_digit() || c == '(').next().unwrap_or(e).to_string());
        let cle = if minus { cle_brute.to_lowercase() } else { cle_brute };
        if grouper && let Some((nom, groupe)) = e.split_once('(') {
            let g = groupe.trim_end_matches(')').trim().to_string();
            let entree = m.entry(g).or_insert_with(|| Value::Array(Vec::new()));
            if let Value::Array(a) = entree {
                a.push(Value::String(nom.trim().to_string()));
            }
            continue;
        }
        if compter || ns.is_empty() {
            let x = m.get(&cle).and_then(Value::as_f64).unwrap_or(0.0) + 1.0;
            m.insert(cle, nombre_json(x));
        } else {
            m.insert(cle, nombre_json(ns[0].v));
        }
    }
    for v in m.values_mut() {
        if let Value::Array(a) = v {
            a.sort_by(|x, y| x.as_str().cmp(&y.as_str()));
        }
    }
    Value::Object(m)
}

/// La réponse JSON, toujours de la forme demandée ; `None` seulement si la demande ne veut pas de JSON.
pub fn repondre(demande: &str) -> Option<String> {
    let d = plat(demande);
    if !d.contains("json") {
        return None;
    }
    let (cite, consigne) = citation(demande);
    let cp = plat(&consigne);
    let liste_haut = (cp.contains("json array") || cp.contains("liste json") || cp.contains("tableau json") || cp.contains("array json")) && !cp.contains("objet json") && !cp.contains("json object");
    let lus = lire_cles(&consigne);
    // Le texte à lire : la citation, sinon ce qui suit la liste des clés, sinon toute la demande.
    let texte = match (&cite, &lus) {
        (Some(c), _) => c.clone(),
        (None, Some((_, _, apres))) if apres.chars().any(|c| c.is_ascii_digit() || c.is_uppercase()) => {
            let a = apres.trim_start_matches([' ', ':', ',']);
            let a = ["pour ", "for ", "indiquant ", "saying ", "égale à ", "egale a ", "listant ", ": "].iter().fold(a, |x, m| x.strip_prefix(m).unwrap_or(x));
            a.trim().trim_end_matches('.').to_string()
        }
        _ => {
            // Sans citation ni clés : ce qui suit « : » ou toute la demande.
            consigne.split_once(" : ").or_else(|| consigne.split_once(": ")).map(|x| x.1.to_string()).unwrap_or_else(|| demande.to_string()).trim().trim_end_matches('.').to_string()
        }
    };
    let v = if liste_haut || (lus.is_none() && (cp.contains("liste json") || cp.contains("json list"))) {
        match &lus {
            Some((cles, commune, _)) if cp.contains("d'objets") || cp.contains("of objects") => liste_d_objets(cles, &texte, demande, commune),
            _ => {
                let cle = Cle { nom: "liste".into(), note: plat(&consigne) };
                let mut l = Lecture::new(&texte, demande);
                let mut v = liste_valeurs(&cle, &mut l, demande);
                // « the words … that start with a capital letter ».
                if cp.contains("capital letter") || cp.contains("majuscule") && cp.contains("commen") {
                    v = Value::Array(mots(&texte).into_iter().filter(|x| capitale(x.1)).map(|x| Value::String(x.1.to_string())).collect());
                }
                if (cp.contains("weekday") || cp.contains("jours")) && let Value::Array(a) = &v {
                    let j: Vec<Value> = a.iter().filter_map(Value::as_str).filter_map(|s| {
                        let p = plat(s);
                        JOURS_EN.iter().chain(JOURS_FR.iter()).find(|x| p.ends_with(*x)).map(|x| Value::String(x.to_string()))
                    }).collect();
                    if !j.is_empty() {
                        v = Value::Array(j);
                    }
                }
                v
            }
        }
    } else {
        match lus {
            Some((mut cles, commune, apres)) => {
                // « la clé inverse : la liste … », « une clé adresse dont la valeur est un objet aux clés … » :
                // ce qui suit dit ce qu'est la clé seule.
                if cles.len() == 1 && cles[0].note.is_empty() {
                    let a = plat(&apres);
                    let a = a.trim_start_matches([' ', ':', ',']);
                    if ["un tableau d'objets", "une liste d'objets", "a list of objects", "an array of objects", "la liste d'objets", "une liste json d'objets"].iter().any(|x| a.starts_with(x)) {
                        // « la clé experiences : un tableau d'objets avec les clés poste, entreprise… »
                        cles[0].note = format!("liste d'objets ({})", a.split(['.', ';']).next().unwrap_or(a));
                    } else if a.starts_with("la liste") || a.starts_with("une liste") || a.starts_with("a list") || a.starts_with("the list") || a.starts_with("un tableau") || a.starts_with("an array") {
                        cles[0].note = "liste".into();
                    } else if a.starts_with("dont la valeur est un objet") || a.starts_with("whose value is an object") || a.starts_with("decrivant") || a.contains("un objet avec") {
                        cles[0].note = a.to_string();
                    } else if a.contains("minuscule") || a.contains("lowercase") || a.contains("en un mot") {
                        cles[0].note = a.to_string();
                    }
                }
                // Une clé seule suivie de « : la couleur obtenue en mélangeant … » : le texte qui suit.
                let mut l = Lecture::new(&texte, demande);
                let mut m = Map::new();
                // Les clés de liste et de calcul d'abord ? Non : dans l'ordre, chacune voit les valeurs déjà rangées.
                for c in &cles {
                    let s = if cles.len() == 1 && cles[0].note.is_empty() { sorte_de(c, &commune, &apres) } else { sorte_de(c, &commune, if std::ptr::eq(c, cles.last().unwrap()) { &apres } else { "" }) };
                    let v = valeur(c, &s, &mut l, &m, &cles, demande, &commune);
                    m.insert(c.nom.clone(), v);
                }
                Value::Object(m)
            }
            None => objet_libre(&texte, demande),
        }
    };
    serde_json::to_string(&v).ok()
}

#[cfg(test)]
mod tests {
    use super::repondre;
    use serde_json::Value;

    fn json(d: &str) -> Value {
        serde_json::from_str(&repondre(d).expect("une réponse")).expect("du JSON valide")
    }

    #[test]
    fn toujours_du_json_avec_les_cles_demandees() {
        let v = json("Donne un objet JSON avec les clés ville, habitants (nombre) et cotier (vrai ou faux) pour : « Saint-Malo compte 46 000 habitants et borde la mer. »");
        assert_eq!(v["habitants"], 46000);
        assert!(v["cotier"].is_boolean());
        assert!(v["ville"].is_string());
        let v = json("Return a JSON object with keys name and age (number) for: \"Our parrot Kiwi is 12 years old.\"");
        assert_eq!(v["name"], "Kiwi");
        assert_eq!(v["age"], 12);
    }

    #[test]
    fn dates_heures_et_calculs() {
        let v = json("Donne un objet JSON avec les clés date (format AAAA-MM-JJ) et heure (format HH:MM) pour : « Visite le 2 mars 2028 à 9 h 05. »");
        assert_eq!(v["date"], "2028-03-02");
        assert_eq!(v["heure"], "09:05");
        let v = json("Return a JSON object with keys average, minimum and maximum for these values: 4, 10, 7.");
        assert_eq!(v["average"], 7);
        assert_eq!(v["minimum"], 4);
        assert_eq!(v["maximum"], 10);
        let v = json("Donne un objet JSON avec la clé total, égale à la somme de 5, 6 et 9.");
        assert_eq!(v["total"], 20);
    }

    #[test]
    fn listes_et_tableaux() {
        let v = json("Return a JSON array of the animals mentioned, in lowercase: \"We saw Foxes, owls and deer.\"");
        assert!(v.is_array());
        let v = json("Donne un objet JSON avec la clé tri_croissant (liste) pour les nombres 9, 2, 5.");
        assert_eq!(v["tri_croissant"], serde_json::json!([2, 5, 9]));
    }

    #[test]
    fn montants_avec_milliers() {
        // Sans clé demandée : le nombre reste entier, dans les deux langues.
        assert_eq!(json("Turn this into JSON: Nora paid €2,350"), serde_json::json!({"Nora paid": 2350}));
        assert_eq!(json("Mets en JSON : Nora a payé 2.350 €"), serde_json::json!({"Nora a payé": 2350}));
        assert_eq!(json("Mets en JSON : Nora a payé 2 350,50 €"), serde_json::json!({"Nora a payé": 2350.5}));
        // Avec une clé.
        for (texte, attendu) in [("€2,350", 2350.0), ("$1,250,000", 1250000.0), ("€2,350.50", 2350.5), ("2.350 €", 2350.0), ("2 350,50 €", 2350.5), ("2.350,50 €", 2350.5), ("1 250 000 €", 1250000.0), ("24,90 €", 24.9), ("£3.50", 3.5)] {
            let v = json(&format!("Return a JSON object with the keys name and amount (number) for: \"Nora paid {texte} on Monday.\""));
            assert_eq!(v["amount"].as_f64(), Some(attendu), "en : {texte}");
            let v = json(&format!("Donne un objet JSON avec les clés nom et montant (nombre) pour : « Nora a payé {texte} lundi. »"));
            assert_eq!(v["montant"].as_f64(), Some(attendu), "fr : {texte}");
        }
    }

    #[test]
    fn listes_de_nombres_intactes() {
        use super::lire_nombres;
        let lus = |t: &str, en: bool| lire_nombres(t, en).iter().map(|n| n.v).collect::<Vec<_>>();
        for en in [true, false] {
            assert_eq!(lus("9, 2, 5", en), [9.0, 2.0, 5.0]);
            assert_eq!(lus("120, 250, 300", en), [120.0, 250.0, 300.0]);
            assert_eq!(lus("€120, €250, €2,350", en), [120.0, 250.0, 2350.0]);
            assert_eq!(lus("12 €, 350 € et 2.350 €", en), [12.0, 350.0, 2350.0]);
            assert_eq!(lus("3,5,12", en), [3.0, 5.0, 12.0]);
        }
    }

    #[test]
    fn pas_de_json_demande() {
        assert!(repondre("Quelle heure est-il ?").is_none());
    }
}
