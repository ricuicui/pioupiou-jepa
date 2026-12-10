// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Le calendrier de Pioupiou, en français et en anglais, sans modèle de langage :
//! « quel jour sommes-nous ? », « quel jour tombe le 25 décembre ? », « quelle date dans
//! 10 jours ? », « combien de jours avant le 1er janvier ? », « what time is it? ».
//! Les calculs prennent l'heure locale en secondes depuis 1970 (`maintenant_local`).

use crate::jeu::{JOURS_EN, JOURS_FR, MOIS_EN, MOIS_FR};

const SEMAINE_FR: [&str; 7] = ["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"];
const SEMAINE_EN: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];

/// L'heure locale de l'ordinateur, en secondes depuis le 1er janvier 1970.
pub fn maintenant_local() -> i64 {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    t as i64 + decalage_local(t)
}

/// Décalage de l'heure locale par rapport à l'heure universelle, en secondes.
#[cfg(unix)]
pub fn decalage_local(t: u64) -> i64 {
    #[repr(C)]
    struct Tm {
        sec: i32,
        min: i32,
        heure: i32,
        jour: i32,
        mois: i32,
        annee: i32,
        jour_semaine: i32,
        jour_annee: i32,
        ete: i32,
        decalage: std::ffi::c_long,
        zone: *const std::ffi::c_char,
    }
    unsafe extern "C" {
        fn localtime_r(t: *const i64, tm: *mut Tm) -> *mut Tm;
    }
    let t = t as i64;
    let mut tm = std::mem::MaybeUninit::<Tm>::zeroed();
    // SAFETY : localtime_r remplit la structure fournie (même disposition sur macOS et Linux) et ne garde aucun pointeur.
    let r = unsafe { localtime_r(&t, tm.as_mut_ptr()) };
    if r.is_null() { 0 } else { unsafe { tm.assume_init() }.decalage as i64 }
}

#[cfg(not(unix))]
pub fn decalage_local(_t: u64) -> i64 {
    0
}

// ——— Jours du calendrier (algorithmes de H. Hinnant) ———

/// (année, mois 1-12, jour 1-31) d'un nombre de jours depuis le 1er janvier 1970.
fn date_du_jour(jours: i64) -> (i64, u32, u32) {
    let z = jours + 719_468;
    let ere = z.div_euclid(146_097);
    let jde = z - ere * 146_097;
    let ade = (jde - jde / 1460 + jde / 36_524 - jde / 146_096) / 365;
    let jda = jde - (365 * ade + ade / 4 - ade / 100);
    let mp = (5 * jda + 2) / 153;
    let jour = (jda - (153 * mp + 2) / 5 + 1) as u32;
    let mois = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (ade + ere * 400 + i64::from(mois <= 2), mois, jour)
}

/// Le nombre de jours depuis le 1er janvier 1970 d'une date ; `None` si elle n'existe pas.
fn jour_de(annee: i64, mois: u32, jour: u32) -> Option<i64> {
    if !(1..=12).contains(&mois) || jour == 0 {
        return None;
    }
    let a = annee - i64::from(mois <= 2);
    let ere = a.div_euclid(400);
    let ade = a - ere * 400;
    let mp = i64::from(if mois > 2 { mois - 3 } else { mois + 9 });
    let jda = (153 * mp + 2) / 5 + i64::from(jour) - 1;
    let jde = ade * 365 + ade / 4 - ade / 100 + jda;
    let j = ere * 146_097 + jde - 719_468;
    // Le 31 février n'existe pas : on vérifie en revenant à la date.
    (date_du_jour(j) == (annee, mois, jour)).then_some(j)
}

/// 0 = lundi.
fn jour_semaine(jours: i64) -> usize {
    (jours + 3).rem_euclid(7) as usize
}

/// « lundi 23 novembre 2026 » / « Monday 23 November 2026 ».
fn ecrire_date(jours: i64, en: bool) -> String {
    let (a, m, j) = date_du_jour(jours);
    let s = jour_semaine(jours);
    if en {
        format!("{} {j} {} {a}", SEMAINE_EN[s], MOIS_EN[(m - 1) as usize])
    } else {
        format!("{} {j}{} {} {a}", SEMAINE_FR[s], if j == 1 { "er" } else { "" }, MOIS_FR[(m - 1) as usize])
    }
}

/// « 25 décembre 2026 » / « 25 December 2026 », sans le jour de la semaine.
fn ecrire_date_courte(jours: i64, en: bool) -> String {
    let (a, m, j) = date_du_jour(jours);
    if en { format!("{j} {} {a}", MOIS_EN[(m - 1) as usize]) } else { format!("{j}{} {} {a}", if j == 1 { "er" } else { "" }, MOIS_FR[(m - 1) as usize]) }
}

// ——— Langue ———

/// La question est-elle en anglais ? (quelques mots courants des questions de date)
pub fn anglais(texte: &str) -> bool {
    const EN: &[&str] = &["what", "which", "when", "how", "day", "today", "tomorrow", "yesterday", "is", "it", "the", "time", "many", "until", "week", "in", "will", "be", "of", "s"];
    const FR: &[&str] = &["quel", "quelle", "jour", "aujourd", "hui", "demain", "hier", "est", "on", "sommes", "combien", "dans", "semaine", "heure", "il", "le", "la", "tombe", "serons", "nous", "c"];
    let mots: Vec<String> = texte.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|m| !m.is_empty()).map(String::from).collect();
    let compte = |l: &[&str]| mots.iter().filter(|m| l.contains(&m.as_str())).count();
    compte(EN) > compte(FR)
}

// ——— Heure ———

/// « Il est 14 h 05. » / « It is 2:05 pm. »
pub fn heure(local: i64, en: bool) -> String {
    let s = local.rem_euclid(86_400);
    let (h, m) = (s / 3600, s % 3600 / 60);
    if en {
        let (h12, ampm) = match h {
            0 => (12, "am"),
            1..=11 => (h, "am"),
            12 => (12, "pm"),
            _ => (h - 12, "pm"),
        };
        format!("It is {h12}:{m:02} {ampm}.")
    } else {
        format!("Il est {h} h {m:02}.")
    }
}

// ——— Lire une date dans une question ———

fn sans_accents(t: &str) -> String {
    t.to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'â' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' => 'o',
            'ù' | 'û' => 'u',
            'ç' => 'c',
            _ => c,
        })
        .collect()
}

fn numero_mois(mot: &str) -> Option<u32> {
    let m = sans_accents(mot);
    let court = |x: &str| sans_accents(x);
    MOIS_FR.iter().position(|x| court(x) == m).or_else(|| MOIS_EN.iter().position(|x| court(x) == m)).map(|i| i as u32 + 1)
}

fn numero_jour(mot: &str) -> Option<u32> {
    let m = mot.trim_end_matches("er").trim_end_matches("st").trim_end_matches("nd").trim_end_matches("rd").trim_end_matches("th");
    m.parse::<u32>().ok().filter(|d| (1..=31).contains(d))
}

/// Les fêtes à date fixe : (mots cherchés sans accents, mois, jour, nom FR, nom EN). Les plus
/// précises d'abord (« réveillon de Noël » avant « Noël »).
const FETES: &[(&[&str], u32, u32, &str, &str)] = &[
    (&["reveillon de noel", "veille de noel", "christmas eve"], 12, 24, "le réveillon de Noël", "Christmas Eve"),
    (&["noel", "christmas"], 12, 25, "Noël", "Christmas"),
    (&["reveillon du nouvel an", "saint-sylvestre", "saint sylvestre", "new year's eve", "new years eve"], 12, 31, "la Saint-Sylvestre", "New Year's Eve"),
    (&["jour de l'an", "nouvel an", "new year's day", "new year", "new years day"], 1, 1, "le jour de l'An", "New Year's Day"),
    (&["saint-valentin", "saint valentin", "valentine"], 2, 14, "la Saint-Valentin", "Valentine's Day"),
    (&["halloween"], 10, 31, "Halloween", "Halloween"),
    (&["fete nationale", "bastille day"], 7, 14, "la fête nationale", "Bastille Day"),
    (&["toussaint", "all saints"], 11, 1, "la Toussaint", "All Saints' Day"),
    (&["armistice"], 11, 11, "l'Armistice", "Armistice Day"),
    (&["fete du travail", "labour day in france"], 5, 1, "la fête du Travail", "Labour Day"),
    (&["fete de la musique"], 6, 21, "la fête de la Musique", "the Fête de la Musique"),
];

/// La fête citée : (mois, jour, nom FR, nom EN).
fn fete_citee(texte: &str) -> Option<(u32, u32, &'static str, &'static str)> {
    let t = sans_accents(texte).replace('’', "'");
    // Le mot entier (« Noël », pas « Noëlle »).
    let cite = |m: &str| {
        t.match_indices(m).any(|(i, _)| {
            !t[..i].chars().next_back().is_some_and(char::is_alphanumeric) && !t[i + m.len()..].chars().next().is_some_and(char::is_alphanumeric)
        })
    };
    FETES.iter().find(|(mots, ..)| mots.iter().any(|m| cite(m))).map(|(_, m, j, fr, en)| (*m, *j, *fr, *en))
}

/// Le dimanche de Pâques d'une année (calendrier grégorien) : (mois, jour).
fn paques(a: i64) -> (u32, u32) {
    let (b, c) = (a % 19, a / 100);
    let (d, e) = (a % 100, c / 4);
    let (f, g) = (c % 4, (c + 8) / 25);
    let h = (19 * b + c - e - (c - g + 1) / 3 + 15) % 30;
    let (i, k) = (d / 4, d % 4);
    let l = (32 + 2 * f + 2 * i - h - k) % 7;
    let m = (b + 11 * h + 22 * l) / 451;
    let n = h + l - 7 * m + 114;
    ((n / 31) as u32, (n % 31 + 1) as u32)
}

/// Les fêtes mobiles, en jours après Pâques : (mots sans accents, écart, nom FR, nom EN).
const FETES_MOBILES: &[(&[&str], i64, &str, &str)] = &[
    (&["lundi de paques", "easter monday"], 1, "lundi de Pâques", "Easter Monday"),
    (&["vendredi saint", "good friday"], -2, "Vendredi saint", "Good Friday"),
    (&["mardi gras", "shrove tuesday", "pancake day"], -47, "Mardi gras", "Shrove Tuesday"),
    (&["lundi de pentecote", "whit monday"], 50, "lundi de Pentecôte", "Whit Monday"),
    (&["pentecote", "pentecost", "whitsun"], 49, "Pentecôte", "Pentecost"),
    (&["ascension"], 39, "Ascension", "Ascension Day"),
    (&["paques", "easter"], 0, "Pâques", "Easter"),
];

/// La fête mobile citée : (écart après Pâques, nom FR, nom EN).
fn fete_mobile(texte: &str) -> Option<(i64, &'static str, &'static str)> {
    let t = sans_accents(texte).replace('’', "'");
    FETES_MOBILES.iter().find(|(mots, ..)| mots.iter().any(|m| mot_cite(&t, m))).map(|(_, e, fr, en)| (*e, *fr, *en))
}

/// La date d'une fête mobile pour une année : (mois, jour).
fn date_mobile(annee: i64, ecart: i64) -> Option<(u32, u32)> {
    let (m, j) = paques(annee);
    let (_, m2, j2) = date_du_jour(jour_de(annee, m, j)? + ecart);
    Some((m2, j2))
}

/// Une date écrite dans le texte : (année si donnée, mois, jour). « 25 décembre »,
/// « 1er janvier 2027 », « December 25 », « 25/12/2026 », « 2026-12-25 », « Noël ».
fn date_citee(texte: &str) -> Option<(Option<i64>, u32, u32)> {
    date_ecrite(texte)
        .or_else(|| fete_citee(texte).map(|(m, j, ..)| (None, m, j)))
        // Fête mobile : la date d'une année quelconque suffit pour reconnaître la question
        // (`repondre` calcule la bonne année).
        .or_else(|| fete_mobile(texte).and_then(|(e, ..)| date_mobile(2026, e)).map(|(m, j)| (None, m, j)))
}

fn date_ecrite(texte: &str) -> Option<(Option<i64>, u32, u32)> {
    dates_ecrites(texte).into_iter().next()
}

/// Toutes les dates écrites dans le texte, dans l'ordre (« entre le 3 mars et le 15 avril »).
fn dates_ecrites(texte: &str) -> Vec<(Option<i64>, u32, u32)> {
    // « le quatre décembre mille neuf cent quatre-vingt-deux » → « le 4 décembre 1982 ».
    let texte = &crate::calcul::nombres_en_lettres(texte);
    let mots: Vec<String> = texte
        .split_whitespace()
        .map(|m| m.trim_matches(|c: char| !c.is_alphanumeric() && c != '/' && c != '-').to_string())
        .filter(|m| !m.is_empty())
        .collect();
    let annee = |m: Option<&String>| m.and_then(|x| x.parse::<i64>().ok()).filter(|a| (1000..=9999).contains(a));
    let mut r = Vec::new();
    let mut i = 0;
    while i < mots.len() {
        if let (Some(j), Some(m)) = (numero_jour(&mots[i]), mots.get(i + 1).and_then(|x| numero_mois(x))) {
            let a = annee(mots.get(i + 2));
            r.push((a, m, j));
            i += if a.is_some() { 3 } else { 2 };
            continue;
        }
        if let (Some(m), Some(j)) = (numero_mois(&mots[i]), mots.get(i + 1).and_then(|x| numero_jour(x))) {
            let a = annee(mots.get(i + 2));
            r.push((a, m, j));
            i += if a.is_some() { 3 } else { 2 };
            continue;
        }
        let p: Vec<&str> = mots[i].split(['/', '-']).collect();
        if (2..=3).contains(&p.len()) && p.iter().all(|x| !x.is_empty() && x.chars().all(|c| c.is_ascii_digit())) {
            let n: Vec<i64> = p.iter().filter_map(|x| x.parse().ok()).collect();
            // Jour/mois ou, si le mois dépasse 12, mois/jour à l'américaine (« 12/25/2026 »).
            let jm = |a: i64, b: i64| if b > 12 && a <= 12 { (b as u32, a as u32) } else { (a as u32, b as u32) };
            if p.len() == 3 && p[0].len() == 4 {
                r.push((Some(n[0]), n[1] as u32, n[2] as u32));
            } else if p.len() == 3 && p[2].len() == 4 {
                let (j, m) = jm(n[0], n[1]);
                r.push((Some(n[2]), m, j));
            } else if p.len() == 2 && p.iter().all(|x| x.len() <= 2) {
                // « le 25/12 » : sans année.
                let (j, m) = jm(n[0], n[1]);
                r.push((None, m, j));
            }
        }
        i += 1;
    }
    r
}

/// Un jour de la semaine cité avec « prochain », « dernier », « ce » (« lundi prochain », « next
/// Friday », « ce samedi »), ou « le 2 du mois prochain » : (jour visé, nom tel que dit).
/// `seul` : accepter aussi un jour sans mot autour (« quelle date sera vendredi ? »).
fn jour_relatif(texte: &str, aujourdhui: i64, seul: bool) -> Option<(i64, String)> {
    let t = sans_accents(&crate::calcul::nombres_en_lettres(texte)).replace('’', "'");
    let mots: Vec<&str> = t.split(|c: char| !c.is_alphanumeric() && c != '\'').filter(|m| !m.is_empty()).collect();
    let fr: Vec<String> = SEMAINE_FR.iter().map(|j| sans_accents(j)).collect();
    let en: Vec<String> = SEMAINE_EN.iter().map(|j| j.to_lowercase()).collect();
    let ajd = jour_semaine(aujourdhui) as i64;
    // « Quelle date sera lundi ? » un lundi : le lundi qui vient, pas aujourd'hui.
    let futur = mots.iter().any(|m| matches!(*m, "sera" | "serons" | "will"));
    for (i, m) in mots.iter().enumerate() {
        let Some(s) = fr.iter().position(|j| j == m).or_else(|| en.iter().position(|j| j == m)) else { continue };
        let avant = if i > 0 { mots[i - 1] } else { "" };
        let apres = mots.get(i + 1).copied().unwrap_or("");
        let ecart_futur = (s as i64 - ajd).rem_euclid(7);
        let (d, nom) = if matches!(apres, "prochain" | "prochaine") || avant == "next" {
            // Le prochain, jamais aujourd'hui.
            (if ecart_futur == 0 { 7 } else { ecart_futur }, if avant == "next" { format!("next {}", SEMAINE_EN[s]) } else { format!("{} prochain", SEMAINE_FR[s]) })
        } else if matches!(apres, "dernier" | "derniere") || avant == "last" {
            let ecart = (ajd - s as i64).rem_euclid(7);
            (-(if ecart == 0 { 7 } else { ecart }), if avant == "last" { format!("last {}", SEMAINE_EN[s]) } else { format!("{} dernier", SEMAINE_FR[s]) })
        } else if matches!(avant, "ce" | "this") || seul {
            (if ecart_futur == 0 && futur { 7 } else { ecart_futur }, if en.contains(&m.to_string()) { if avant == "this" { format!("this {}", SEMAINE_EN[s]) } else { SEMAINE_EN[s].to_string() } } else if avant == "ce" { format!("ce {}", SEMAINE_FR[s]) } else { SEMAINE_FR[s].to_string() })
        } else {
            continue;
        };
        return Some((aujourdhui + d, nom));
    }
    // « le 2 du mois prochain », « the 2nd of next month ».
    for (i, m) in mots.iter().enumerate() {
        let Some(j) = numero_jour(m) else { continue };
        let suite: Vec<&str> = mots[i + 1..].iter().take(3).copied().collect();
        if suite == ["du", "mois", "prochain"] || suite == ["of", "next", "month"] {
            let (a, mo, _) = date_du_jour(aujourdhui);
            let (a2, m2) = if mo == 12 { (a + 1, 1) } else { (a, mo + 1) };
            let nom = if suite[0] == "of" { format!("the {m} of next month") } else { format!("le {m} du mois prochain") };
            return jour_de(a2, m2, j).map(|c| (c, nom));
        }
    }
    None
}

/// « dans 3 heures », « dans une demi-heure », « in 45 minutes » : le décalage en minutes.
fn minutes_citees(texte: &str) -> Option<i64> {
    let t = sans_accents(&crate::calcul::nombres_en_lettres(texte)).replace('’', "'");
    if t.contains("dans une demi-heure") || t.contains("dans une demi heure") || t.contains("in half an hour") {
        return Some(30);
    }
    if t.contains("dans un quart d'heure") || t.contains("in a quarter of an hour") || t.contains("in quarter of an hour") {
        return Some(15);
    }
    let mots: Vec<&str> = t.split(|c: char| !c.is_alphanumeric()).filter(|m| !m.is_empty()).collect();
    for (i, w) in mots.iter().enumerate() {
        if !matches!(*w, "dans" | "in") {
            continue;
        }
        let n = match mots.get(i + 1).copied() {
            Some("une" | "un" | "an" | "a" | "one") => 1,
            Some(x) => match x.parse::<i64>() {
                Ok(n) => n,
                Err(_) => continue,
            },
            None => continue,
        };
        match mots.get(i + 2).copied() {
            Some("heure" | "heures" | "hour" | "hours" | "h") => return Some(n * 60),
            Some("minute" | "minutes" | "min") => return Some(n),
            _ => {}
        }
    }
    None
}

/// Le numéro de semaine ISO (lundi → dimanche ; la semaine 1 contient le premier jeudi).
fn numero_semaine(jours: i64) -> i64 {
    let jeudi = jours - jour_semaine(jours) as i64 + 3;
    let (a, _, _) = date_du_jour(jeudi);
    (jeudi - jour_de(a, 1, 1).unwrap_or(jeudi)) / 7 + 1
}

/// La question demande-t-elle le numéro de la semaine ?
fn demande_semaine(t: &str) -> bool {
    ["quelle semaine", "numero de semaine", "numero de la semaine", "en semaine combien", "which week", "what week", "week number"].iter().any(|m| t.contains(m))
}

/// « dans 10 jours », « in 3 weeks », « demain », « yesterday » : le décalage en jours.
fn decalage_cite(texte: &str) -> Option<i64> {
    decalage_et_unite(texte).map(|(d, _)| d)
}

/// Le décalage en jours, et le nombre de semaines s'il a été dit en semaines.
fn decalage_et_unite(texte: &str) -> Option<(i64, Option<i64>)> {
    let t = sans_accents(&crate::calcul::nombres_en_lettres(texte)).replace('’', "'");
    for (mots, d) in [
        (&["apres-demain", "apres demain", "day after tomorrow"][..], 2),
        (&["avant-hier", "avant hier", "day before yesterday"][..], -2),
        (&["demain", "tomorrow", "tomorrow's"][..], 1),
        (&["hier", "yesterday", "yesterday's"][..], -1),
    ] {
        // Le mot entier : « hier », pas « cahier ».
        if mots.iter().any(|m| mot_cite(&t, m)) {
            return Some((d, None));
        }
    }
    let mots: Vec<&str> = t.split(|c: char| !c.is_alphanumeric()).filter(|m| !m.is_empty()).collect();
    let nombre = |m: &str| {
        m.parse::<i64>().ok().or(match m {
            "un" | "une" | "a" | "one" => Some(1),
            "deux" | "two" => Some(2),
            "trois" | "three" => Some(3),
            "quatre" | "four" => Some(4),
            _ => None,
        })
    };
    let par = |m: &str| match m {
        "jour" | "jours" | "day" | "days" => Some(1),
        "semaine" | "semaines" | "week" | "weeks" => Some(7),
        _ => None,
    };
    for (i, w) in mots.iter().enumerate() {
        // « dans 10 jours », « in 3 weeks » ; « il y a 3 jours » ; « 3 days ago ».
        let (n, unite, signe) = match *w {
            "dans" | "in" => (mots.get(i + 1), mots.get(i + 2), 1),
            "a" if i >= 2 && mots[i - 1] == "y" && mots[i - 2] == "il" => (mots.get(i + 1), mots.get(i + 2), -1),
            "ago" if i >= 2 => (mots.get(i - 2), mots.get(i - 1), -1),
            _ => continue,
        };
        let (Some(n), Some(p)) = (n.and_then(|x| nombre(x)), unite.and_then(|x| par(x))) else { continue };
        // « dans -3 jours » : 3 jours plus tôt.
        let signe = if signe == 1 && (t.contains(&format!("dans -{n}")) || t.contains(&format!("in -{n}"))) { -1 } else { signe };
        return Some((signe * n * p, (p == 7).then_some(n)));
    }
    None
}

/// `m` cité dans `t` comme mot entier (ou groupe de mots), sans lettre collée avant ou après.
fn mot_cite(t: &str, m: &str) -> bool {
    t.match_indices(m).any(|(i, _)| !t[..i].chars().next_back().is_some_and(char::is_alphanumeric) && !t[i + m.len()..].chars().next().is_some_and(char::is_alphanumeric))
}

/// Une question qui pose sa propre date ou sa propre heure (« Si demain est vendredi… »,
/// « Il est 23 h 30… », « if today is Monday ») ou qui compte les jours « inclus » : l'horloge
/// de l'ordinateur n'y répond pas juste, Pioupiou s'abstient.
pub fn hors_horloge(texte: &str) -> bool {
    let t = sans_accents(texte).replace('’', "'");
    let t: String = t.chars().map(|c| if c.is_alphanumeric() || c == '\'' { c } else { ' ' }).collect();
    let t = format!(" {} ", t.split_whitespace().collect::<Vec<_>>().join(" "));
    const HYPOTHESES: &[&str] = &[
        " si aujourd'hui ", " si demain ", " si hier ", " si apres demain ", " si avant hier ", " si on est ", " si nous sommes ", " si c'est ",
        " si c etait ", " si le ", " supposons ", " suppose ", " imaginons ", " admettons ", " if today ", " if tomorrow ", " if yesterday ",
        " if it is ", " if it's ", " if it was ", " if the ", " assume ", " assuming ", " supposing ", " inclus ", " incluse ", " inclusivement ",
        " y compris ", " inclusive ", " inclusively ", " including ",
    ];
    if HYPOTHESES.iter().any(|h| t.contains(h)) {
        return true;
    }
    // Une heure donnée dans la question : « il est 23 h 30 », « it is 11:30 », « it's 9 pm ».
    let mots: Vec<&str> = t.split_whitespace().collect();
    mots.windows(3).any(|w| matches!((w[0], w[1]), ("il", "est") | ("it", "is") | ("nous", "sommes")) && w[2].starts_with(|c: char| c.is_ascii_digit()))
        || mots.windows(2).any(|w| w[0] == "it's" && w[1].starts_with(|c: char| c.is_ascii_digit()))
}

/// La réponse à une question de date, ou `None` si la question ne cite ni date, ni décalage,
/// ni aujourd'hui (« la date de naissance de Victor Hugo » n'est pas la date du jour).
pub fn reponse_de_date(texte: &str, local: i64) -> Option<String> {
    if hors_horloge(texte) || conversion_de_duree(texte) {
        return None;
    }
    let t = sans_accents(texte).replace('’', "'");
    // En mois, en années ou en heures : pas de réponse en jours (l'IA).
    if ["combien de mois", "how many months", "combien d'annees", "combien d'ans", "how many years", "combien d'heures", "how many hours", "combien de minutes", "how many minutes"]
        .iter()
        .any(|m| t.contains(m))
    {
        return None;
    }
    let propre: String = t.chars().map(|c| if c.is_alphanumeric() || c == '\'' { c } else { ' ' }).collect();
    let propre = propre.split_whitespace().collect::<Vec<_>>().join(" ");
    const AUJOURDHUI: &[&str] = &["aujourd'hui", "aujourd hui", "today", "today's", "sommes nous", "sommes-nous", "nous sommes", "date du jour", "c'est le combien", "on est le combien", "on est quel jour", "est-on"];
    const COURTES: &[&str] = &[
        "quel jour", "quel jour on est", "on est quel jour", "quel jour est on", "quel jour est il", "quelle date", "quelle est la date", "quelle date est on",
        "c'est quel jour", "what day is it", "what's the date", "what is the date", "what date is it", "which day is it", "what day",
    ];
    let du_jour = AUJOURDHUI.iter().any(|m| mot_cite(&propre, m)) || COURTES.contains(&propre.as_str());
    let nouveau = demande_semaine(&propre) || jour_relatif(texte, 0, propre.starts_with("quelle date") || propre.starts_with("what date")).is_some() || minutes_citees(texte).is_some() && propre.contains("heure sera") || propre.contains("time will it be");
    (date_citee(texte).is_some() || decalage_cite(texte).is_some() || du_jour || nouveau).then(|| repondre(texte, local))
}

/// Une question « à quelle heure… » sur autre chose que l'heure qu'il est (« À quelle heure
/// ouvre la poste ? », « What time does the shop open? ») : pas pour l'horloge.
pub fn heure_d_autre_chose(texte: &str) -> bool {
    let t = sans_accents(texte).replace('’', "'");
    let debuts = ["a quelle heure", "at what time", "what time does", "what time do", "what time is the", "what time will", "what time are", "what time did"];
    let mots = [
        "ouvre", "ouvrent", "ouverture", "ferme", "ferment", "fermeture", "depart", "part", "arrive", "commence", "finit", "open", "opens", "close",
        "closes", "leave", "leaves", "arrive", "arrives", "start", "starts", "begin", "end", "ends", "train", "bus", "vol", "flight", "film", "match",
        "rendez-vous", "meeting", "reunion",
    ];
    // L'heure d'un autre lieu (« quelle heure est-il en Australie », « heure actuelle au
    // Japon », « what time is it in Tokyo ») : l'horloge de l'ordinateur ne la donne pas.
    let lieu = ["heure", "time", "hour"].iter().any(|h| {
        t.match_indices(h).any(|(i, _)| {
            let apres: Vec<&str> = t[i + h.len()..].split(|c: char| !c.is_alphanumeric() && c != '\'').filter(|m| !m.is_empty()).collect();
            apres.iter().take(4).any(|m| matches!(*m, "en" | "au" | "aux" | "a" | "in" | "at" | "dans"))
                && !apres.iter().take(5).any(|m| matches!(*m, "moment" | "ce" | "now" | "here" | "ici" | "maison" | "home"))
        })
    });
    let autres = ["fuseau", "decalage", "timezone", "time zone", "local time", "heure locale", "du train", "of the train"];
    hors_horloge(texte) || lieu || autres.iter().any(|m| t.contains(m)) || debuts.iter().any(|d| t.trim_start().starts_with(d)) || mots.iter().any(|m| mot_cite(&t, m))
}

/// Une question de date que Pioupiou sait lire sans l'aiguilleur (« quel jour tombe le… »,
/// « dans combien de jours… », « what day is… »).
pub fn est_question_de_date(texte: &str) -> bool {
    if hors_horloge(texte) || conversion_de_duree(texte) {
        return false;
    }
    let t = sans_accents(texte).replace('’', "'");
    let debut = [
        "quel jour", "quelle date", "on est quel jour", "on sera quel jour", "c'est quel jour", "dans combien de jours", "combien de jours",
        "what day", "what date", "what's the date", "which day", "how many days", "combien de semaines", "dans combien de semaines", "how many weeks",
    ];
    // Des tournures qui peuvent être n'importe où, dans une question courte (« Le 25 décembre,
    // c'est quel jour ? », « What's tomorrow's date? »).
    let partout = [
        "c'est quel jour", "quel jour tombe", "quel jour sera", "quel jour etait", "la date de demain", "la date d'aujourd'hui", "date d'hier",
        "tomorrow's date", "today's date", "yesterday's date", "what day of the week", "how many days until", "how many days since",
        "combien de jours avant", "combien de jours jusqu", "combien de jours depuis", "combien de jours entre", "how many days between",
        "on sera quel jour", "on sera le combien", "ce sera quel jour", "quelle date sera", "what date will", "what date is", "quelle semaine",
        "numero de semaine", "which week", "what week", "week number", "quelle heure sera", "quelle heure il sera", "what time will it be",
    ];
    let courte = t.split_whitespace().count() <= 12;
    let forme = debut.iter().any(|d| t.trim_start().starts_with(d)) || (courte && partout.iter().any(|d| t.contains(d)));
    let heure_future = ["quelle heure sera", "quelle heure il sera", "what time will it be"].iter().any(|m| t.contains(m)) && minutes_citees(texte).is_some();
    let seul = t.trim_start().starts_with("quelle date") || t.trim_start().starts_with("what date");
    forme
        && (date_citee(texte).is_some()
            || decalage_cite(texte).is_some()
            || jour_relatif(texte, 0, seul).is_some()
            || demande_semaine(&t)
            || heure_future
            || t.contains("aujourd")
            || t.contains("today")
            // « Quelle date sommes-nous ? », « Quel jour sommes-nous ? », « On est quel jour ? » : aujourd'hui.
            || ["sommes nous", "sommes-nous", "on est quel jour", "on est le combien", "est-on", "date du jour"].iter().any(|m| t.contains(m)))
}

/// « Combien de jours dans 3 semaines ? », « How many hours are in 2 days? » : une conversion
/// de durées, pas une date (sinon : « Dans 3 semaines, nous serons le… »). Il faut « combien
/// de <durée> » au début, puis « dans / en / in » suivi d'un nombre et d'une durée, et aucun
/// mot qui fixe un jour (« avant », « jusqu'à », « depuis », « entre », « le »…).
fn conversion_de_duree(texte: &str) -> bool {
    const DUREES: &[&str] = &[
        "seconde", "secondes", "minute", "minutes", "heure", "heures", "jour", "jours", "semaine", "semaines", "mois", "an", "ans", "annee",
        "annees", "second", "seconds", "hour", "hours", "day", "days", "week", "weeks", "month", "months", "year", "years",
    ];
    const NOMBRES: &[&str] = &["un", "une", "deux", "trois", "quatre", "cinq", "six", "sept", "huit", "neuf", "dix", "a", "an", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten"];
    const ANCRES: &[&str] = &[
        "avant", "apres", "jusqu", "jusque", "depuis", "entre", "le", "la", "noel", "until", "till", "since", "between", "before", "after", "from",
        "today", "aujourd", "demain", "tomorrow", "on", "sera", "serons", "will",
    ];
    let t = sans_accents(texte).replace('’', "'");
    let m: Vec<&str> = t.split(|c: char| !c.is_alphanumeric()).filter(|x| !x.is_empty()).collect();
    let debut = match m.as_slice() {
        ["combien", "de" | "d", u, ..] | ["how", "many", u, ..] => DUREES.contains(u),
        _ => false,
    };
    let nombre = |x: &str| x.chars().all(|c| c.is_ascii_digit()) || NOMBRES.contains(&x);
    let duree_citee = m.windows(3).any(|w| matches!(w[0], "dans" | "en" | "in") && nombre(w[1]) && DUREES.contains(&w[2]));
    debut && duree_citee && !m.iter().any(|x| ANCRES.contains(x))
}

/// Une question d'heure, quelle que soit la tournure (« Tu as l'heure ? », « Do you have the
/// time? »), et rien d'autre (pas « à quelle heure ouvre la poste ? »).
pub fn est_question_d_heure(texte: &str) -> bool {
    let t = sans_accents(texte).replace('’', "'");
    let t: String = t.chars().map(|c| if c.is_alphanumeric() || c == '\'' { c } else { ' ' }).collect();
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    const FORMES: &[&str] = &[
        "quelle heure est il", "quelle heure il est", "il est quelle heure", "tu as l'heure", "vous avez l'heure", "tu peux me donner l'heure",
        "donne moi l'heure", "quelle heure", "l'heure qu'il est", "what time is it", "what's the time", "whats the time", "what is the time",
        "do you have the time", "have you got the time", "what time is it now", "tell me the time", "the time please", "l'heure s'il te plait",
    ];
    let sans_politesse = t.trim_end_matches(" stp").trim_end_matches(" svp").trim_end_matches(" please").trim_end_matches(" merci").trim_start_matches("dis moi ").trim_start_matches("hey ");
    FORMES.contains(&sans_politesse)
}

/// La question parle-t-elle du passé ? (« était », « depuis », « was », « since », « ago »)
fn au_passe(texte: &str) -> bool {
    let t = sans_accents(texte);
    let mots: Vec<&str> = t.split(|c: char| !c.is_alphanumeric()).filter(|m| !m.is_empty()).collect();
    ["etait", "tombait", "depuis", "was", "did", "since", "ago", "ecoules"].iter().any(|m| mots.contains(m)) || t.contains("il y a") || t.contains("a ete")
}

fn capitale(t: &str) -> String {
    let mut c = t.chars();
    c.next().map(|p| p.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// « 1 jour » / « 3 jours », « 1 day » / « 3 days ».
fn jours(n: i64, en: bool) -> String {
    match (en, n.abs() == 1) {
        (true, true) => format!("{n} day"),
        (true, false) => format!("{n} days"),
        (false, true) => format!("{n} jour"),
        (false, false) => format!("{n} jours"),
    }
}

/// La réponse à une question de date, dans sa langue. Sans date ni décalage cités : la date
/// du jour. `local` : maintenant, heure locale, en secondes depuis 1970.
pub fn repondre(texte: &str, local: i64) -> String {
    let en = anglais(texte);
    let aujourdhui = local.div_euclid(86_400);
    let t = sans_accents(texte).replace('’', "'");
    let passe = au_passe(texte);
    let combien = t.contains("combien de jours") || t.contains("how many days");
    // « Quelle heure sera-t-il dans 3 heures ? »
    if ["quelle heure sera", "quelle heure il sera", "what time will it be"].iter().any(|m| t.contains(m))
        && let Some(n) = minutes_citees(texte)
    {
        let plus_tard = local + n * 60;
        let lendemain = plus_tard.div_euclid(86_400) > aujourdhui;
        let duree = match (en, n % 60 == 0, n / 60) {
            (true, true, 1) => "1 hour".to_string(),
            (true, true, h) => format!("{h} hours"),
            (false, true, 1) => "1 heure".to_string(),
            (false, true, h) => format!("{h} heures"),
            (true, false, _) => format!("{n} minutes"),
            (false, false, _) => format!("{n} minutes"),
        };
        let h = heure(plus_tard, en);
        let h = h.trim_start_matches("Il est ").trim_start_matches("It is ").trim_end_matches('.');
        return match (en, lendemain) {
            (true, false) => format!("In {duree} it will be {h}."),
            (true, true) => format!("In {duree} it will be {h} tomorrow."),
            (false, false) => format!("Dans {duree}, il sera {h}."),
            (false, true) => format!("Dans {duree}, il sera {h} demain."),
        };
    }
    // « Quelle semaine sommes-nous ? » : le numéro ISO et ses jours.
    if demande_semaine(&t) {
        let lundi = aujourdhui - jour_semaine(aujourdhui) as i64;
        let (n, fin) = (numero_semaine(aujourdhui), ecrire_date_courte(lundi + 6, en));
        let (a1, m1, j1) = date_du_jour(lundi);
        let (a2, m2, _) = date_du_jour(lundi + 6);
        let debut = match (en, m1 == m2, a1 == a2) {
            (_, true, _) => format!("{j1}{}", if !en && j1 == 1 { "er" } else { "" }),
            (_, false, true) => {
                let c = ecrire_date_courte(lundi, en);
                c.rsplit_once(' ').map(|x| x.0.to_string()).unwrap_or(c)
            }
            (_, false, false) => ecrire_date_courte(lundi, en),
        };
        return if en { format!("It is week {n} (Monday {debut} to Sunday {fin}).") } else { format!("Nous sommes en semaine {n}, du lundi {debut} au dimanche {fin}.") };
    }
    // « Combien de jours entre le 3 mars et le 15 avril ? »
    let citees = dates_ecrites(texte);
    if citees.len() >= 2 && (combien || t.contains("entre") || t.contains("between") || t.contains("ecart")) {
        let (a0, _, _) = date_du_jour(aujourdhui);
        let (y1, m1, j1) = citees[0];
        let (y2, m2, j2) = citees[1];
        let (Some(d1), Some(mut d2)) = (jour_de(y1.or(y2).unwrap_or(a0), m1, j1), jour_de(y2.or(y1).unwrap_or(a0), m2, j2)) else {
            return if en { "That date does not exist.".into() } else { "Cette date n'existe pas.".into() };
        };
        // Sans année, la seconde date vient après la première (« du 20 décembre au 5 janvier »).
        if y2.is_none() && y1.is_none() && d2 < d1 {
            d2 = jour_de(a0 + 1, m2, j2).unwrap_or(d2);
        }
        let n = (d2 - d1).abs();
        let (x, y) = (ecrire_date_courte(d1, en), ecrire_date_courte(d2, en));
        return match (en, n) {
            (true, 1) => format!("There is 1 day between {x} and {y}."),
            (true, n) => format!("There are {n} days between {x} and {y}."),
            (false, 1) => format!("Il y a 1 jour entre le {x} et le {y}."),
            (false, n) => format!("Il y a {n} jours entre le {x} et le {y}."),
        };
    }
    // « Quelle date sera lundi prochain ? », « le 2 du mois prochain ».
    let seul = t.trim_start().starts_with("quelle date") || t.trim_start().starts_with("what date");
    if date_citee(texte).is_none() && decalage_cite(texte).is_none()
        && let Some((cible, nom)) = jour_relatif(texte, aujourdhui, seul)
    {
        // Le jour de la semaine est déjà dit (« lundi prochain ») : la date seule ; sinon
        // (« le 2 du mois prochain ») avec le jour.
        let date = if nom.contains(" du mois") || nom.contains(" of next") { ecrire_date(cible, en) } else { ecrire_date_courte(cible, en) };
        let nom_maj = capitale(&nom);
        return match (en, cible.cmp(&aujourdhui)) {
            (true, std::cmp::Ordering::Less) => format!("{nom_maj} was {date}."),
            (true, std::cmp::Ordering::Equal) => format!("{nom_maj} is today, {date}."),
            (true, _) => format!("{nom_maj} will be {date}."),
            (false, std::cmp::Ordering::Less) => format!("{nom_maj}, c'était le {date}."),
            (false, std::cmp::Ordering::Equal) => format!("{nom_maj}, c'est aujourd'hui : le {date}."),
            (false, _) => format!("{nom_maj}, ce sera le {date}."),
        };
    }
    // Une fête mobile (Pâques, Ascension…) : sa date l'année citée, sinon la prochaine (la
    // dernière au passé).
    let mobile = fete_mobile(texte).filter(|_| date_ecrite(texte).is_none()).and_then(|(e, ..)| {
        let (a0, _, _) = date_du_jour(aujourdhui);
        let annee_dite = texte.split(|c: char| !c.is_ascii_digit()).filter_map(|x| x.parse::<i64>().ok()).find(|a| (1583..=9999).contains(a));
        let annee_dite = annee_dite.or_else(|| crate::calcul::nombres_en_lettres(texte).split(|c: char| !c.is_ascii_digit()).filter_map(|x| x.parse::<i64>().ok()).find(|a| (1583..=9999).contains(a)));
        let quand = |a: i64| date_mobile(a, e).and_then(|(m, j)| jour_de(a, m, j));
        let a = match annee_dite {
            Some(a) => a,
            None if !passe && quand(a0)? < aujourdhui => a0 + 1,
            None if passe && quand(a0)? > aujourdhui => a0 - 1,
            None => a0,
        };
        date_mobile(a, e).map(|(m, j)| (Some(a), m, j))
    });
    if let Some((annee, mois, jour)) = mobile.or_else(|| date_citee(texte)) {
        let (a0, _, _) = date_du_jour(aujourdhui);
        // Sans année : la prochaine fois que la date revient (« quel jour tombe le 1er janvier ? »
        // en novembre → l'an prochain), ou la dernière si la question parle du passé.
        let mut cible = jour_de(annee.unwrap_or(a0), mois, jour);
        // Le 29 février sans année : la prochaine année bissextile (la dernière, au passé).
        if annee.is_none() && cible.is_none() && (mois, jour) == (2, 29) {
            let pas = if passe { -1 } else { 1 };
            cible = (1..=8).find_map(|k| jour_de(a0 + pas * k, 2, 29));
        }
        if annee.is_none() {
            if !passe && cible.is_some_and(|c| c < aujourdhui) {
                cible = jour_de(a0 + 1, mois, jour);
            } else if passe && cible.is_some_and(|c| c > aujourdhui) {
                cible = jour_de(a0 - 1, mois, jour);
            }
        }
        let Some(cible) = cible else {
            return if en { "That date does not exist.".into() } else { "Cette date n'existe pas.".into() };
        };
        let ecart = cible - aujourdhui;
        // La fête nommée dans la question, rappelée après la date : « 25 décembre 2026 (Noël) ».
        let fete = if date_ecrite(texte).is_none() {
            fete_citee(texte).map(|(.., fr, en_)| if en { en_ } else { fr }).or_else(|| fete_mobile(texte).map(|(_, fr, en_)| if en { en_ } else { fr }))
        } else {
            None
        };
        let date = match fete {
            Some(f) => format!("{} ({})", ecrire_date_courte(cible, en), f.trim_start_matches("le ").trim_start_matches("la ").trim_start_matches("l'")),
            None => ecrire_date_courte(cible, en),
        };
        // « Combien de semaines avant Noël ? » : en semaines (et jours).
        if t.contains("combien de semaines") || t.contains("how many weeks") {
            let (s, j) = (ecart.abs() / 7, ecart.abs() % 7);
            let duree = match (en, s, j) {
                (true, s, 0) => format!("{s} week{}", if s == 1 { "" } else { "s" }),
                (true, s, j) => format!("{s} week{} and {}", if s == 1 { "" } else { "s" }, jours(j, true)),
                (false, s, 0) => format!("{s} semaine{}", if s > 1 { "s" } else { "" }),
                (false, s, j) => format!("{s} semaine{} et {}", if s > 1 { "s" } else { "" }, jours(j, false)),
            };
            return match (en, ecart >= 0) {
                (true, true) => format!("{duree} to go until {date}."),
                (true, false) => format!("{date} was {duree} ago."),
                (false, true) => format!("Il reste {duree} avant le {date}."),
                (false, false) => format!("Le {date}, c'était il y a {duree}."),
            };
        }
        if combien {
            return match (en, ecart) {
                (true, 0) => format!("{date} is today."),
                (true, 1) => format!("{date} is tomorrow: 1 day to go."),
                (true, e) if e > 0 => format!("{} to go until {date}.", jours(e, true)),
                (true, e) => format!("{date} was {} ago.", jours(-e, true)),
                (false, 0) => format!("Le {date}, c'est aujourd'hui."),
                (false, 1) => format!("Le {date}, c'est demain : il reste 1 jour."),
                (false, e) if e > 0 => format!("Il reste {} avant le {date}.", jours(e, false)),
                (false, e) => format!("Le {date}, c'était il y a {}.", jours(-e, false)),
            };
        }
        let s = jour_semaine(cible);
        return match (en, ecart.signum()) {
            (true, -1) => format!("{date} was a {}.", SEMAINE_EN[s]),
            (true, _) => format!("{date} is a {}.", SEMAINE_EN[s]),
            (false, -1) => format!("Le {date} était un {}.", SEMAINE_FR[s]),
            (false, _) => format!("Le {date} tombe un {}.", SEMAINE_FR[s]),
        };
    }
    if let Some((d, semaines)) = decalage_et_unite(texte) {
        let date = ecrire_date(aujourdhui + d, en);
        // « dans 2 semaines » se redit en semaines.
        let duree = match (semaines, en) {
            (Some(1), true) => "1 week".to_string(),
            (Some(n), true) => format!("{n} weeks"),
            (Some(1), false) => "1 semaine".to_string(),
            (Some(n), false) => format!("{n} semaines"),
            (None, _) => jours(d.abs(), en),
        };
        return match (en, d) {
            (true, 0) => format!("Today is {date}."),
            (true, 1) if semaines.is_none() => format!("Tomorrow is {date}."),
            (true, -1) => format!("Yesterday was {date}."),
            (true, d) if d > 0 => format!("In {duree} it will be {date}."),
            (true, _) => format!("{duree} ago it was {date}."),
            (false, 0) => format!("Nous sommes le {date}."),
            (false, 1) if semaines.is_none() => format!("Demain, nous serons le {date}."),
            (false, -1) => format!("Hier, nous étions le {date}."),
            (false, d) if d > 0 => format!("Dans {duree}, nous serons le {date}."),
            (false, _) => format!("Il y a {duree}, nous étions le {date}."),
        };
    }
    if en { format!("Today is {}.", ecrire_date(aujourdhui, true)) } else { format!("Nous sommes le {}.", ecrire_date(aujourdhui, false)) }
}

/// Les jours de la semaine cités (pour « relever les dates ») : « lundi », « mardi matin »,
/// « next Monday ». Renvoie (position du mot, texte).
pub(crate) fn jours_cites(mots: &[&str]) -> Vec<(usize, String)> {
    const APRES: &[&str] = &["matin", "midi", "après-midi", "apres-midi", "soir", "prochain", "prochaine", "morning", "afternoon", "evening", "night"];
    let propre = |m: &str| m.trim_matches(|c: char| !c.is_alphanumeric() && c != '-').to_string();
    let mut r = Vec::new();
    for (i, brut) in mots.iter().enumerate() {
        let m = propre(brut);
        let bas = m.to_lowercase();
        let jour = JOURS_FR.iter().chain(["samedi", "dimanche"].iter()).any(|j| *j == bas)
            || JOURS_EN.iter().chain(["Saturday", "Sunday"].iter()).any(|j| j.to_lowercase() == bas);
        if !jour {
            continue;
        }
        let mut texte = m.clone();
        if i > 0 && propre(mots[i - 1]).eq_ignore_ascii_case("next") {
            texte = format!("next {texte}");
        }
        if let Some(s) = mots.get(i + 1).map(|x| propre(x)).filter(|s| APRES.contains(&s.to_lowercase().as_str())) {
            texte = format!("{texte} {s}");
        }
        r.push((i, texte));
    }
    r
}

#[cfg(test)]
mod tests {

    #[test]
    fn date_du_jour_sans_mot_aujourdhui() {
        for q in ["Quelle date sommes-nous ?", "Quel jour sommes-nous ?", "On est quel jour ?"] {
            assert!(est_question_de_date(q), "« {q} »");
        }
    }

    use super::*;

    /// Lundi 23 novembre 2026, 14 h 05, heure locale.
    fn ici() -> i64 {
        jour_de(2026, 11, 23).unwrap() * 86_400 + 14 * 3600 + 5 * 60
    }

    #[test]
    fn conversion_de_durees_pas_une_date() {
        for t in ["Combien de jours dans 3 semaines ?", "Combien de jours y a-t-il dans 2 semaines ?", "How many days are in 3 weeks?", "how many hours in 2 days"] {
            assert!(!est_question_de_date(t), "{t}");
            assert_eq!(reponse_de_date(t, ici()), None, "{t}");
        }
        for t in ["Combien de jours avant Noël ?", "Combien de jours entre le 4 mars et le 10 août ?", "Dans combien de jours sera le 3 mars ?", "How many days until 25 December?"] {
            assert!(!conversion_de_duree(t), "{t}");
        }
    }

    #[test]
    fn calendrier() {
        assert_eq!(date_du_jour(0), (1970, 1, 1));
        assert_eq!(jour_semaine(0), 3, "le 1er janvier 1970 était un jeudi");
        assert_eq!(jour_de(2026, 2, 29), None);
        assert_eq!(jour_de(2028, 2, 29).map(date_du_jour), Some((2028, 2, 29)));
    }

    #[test]
    fn aujourdhui_et_heure() {
        assert_eq!(repondre("Quel jour sommes-nous ?", ici()), "Nous sommes le lundi 23 novembre 2026.");
        assert_eq!(repondre("What day is it today?", ici()), "Today is Monday 23 November 2026.");
        assert_eq!(heure(ici(), false), "Il est 14 h 05.");
        assert_eq!(heure(ici(), true), "It is 2:05 pm.");
        assert!(anglais("What time is it?") && !anglais("Quelle heure est-il ?"));
    }

    #[test]
    fn dates_citees() {
        assert_eq!(repondre("Quel jour tombe le 25 décembre ?", ici()), "Le 25 décembre 2026 tombe un vendredi.");
        assert_eq!(repondre("What day of the week is December 25, 2027?", ici()), "25 December 2027 is a Saturday.");
        assert_eq!(repondre("Quel jour était le 14/07/1789 ?", ici()), "Le 14 juillet 1789 était un mardi.");
        assert_eq!(repondre("Dans combien de jours est le 1er janvier ?", ici()), "Il reste 39 jours avant le 1er janvier 2027.");
        assert_eq!(repondre("How many days until 25 December?", ici()), "32 days to go until 25 December 2026.");
        assert_eq!(repondre("Quel jour tombe le 31 février ?", ici()), "Cette date n'existe pas.");
    }

    #[test]
    fn decalages() {
        assert_eq!(repondre("On sera quel jour demain ?", ici()), "Demain, nous serons le mardi 24 novembre 2026.");
        assert_eq!(repondre("Quelle date dans 10 jours ?", ici()), "Dans 10 jours, nous serons le jeudi 3 décembre 2026.");
        assert_eq!(repondre("What day was yesterday?", ici()), "Yesterday was Sunday 22 November 2026.");
        assert!(est_question_de_date("Quel jour tombe le 25 décembre ?"));
        assert!(est_question_de_date("how many days until 1 January?"));
        assert!(!est_question_de_date("Quel jour on va au cinéma avec Paul ?"));
    }

    /// Cohérence : les tournures d'une même question de date sont toutes reconnues, et
    /// donnent la même date en français et en anglais.
    #[test]
    fn tournures_de_date() {
        for q in ["Le 25 décembre, c'est quel jour ?", "Quel jour tombe le 25 décembre ?", "What day of the week is December 25?", "What day is 25 December?"] {
            assert!(est_question_de_date(q), "{q}");
            let r = repondre(q, ici());
            assert!(r.contains("25 décembre 2026") || r.contains("25 December 2026"), "{q} → {r}");
            assert!(r.contains("vendredi") || r.contains("Friday"), "{q} → {r}");
        }
        for q in ["What's tomorrow's date?", "Quelle est la date de demain ?", "What date is tomorrow?", "On sera quel jour demain ?"] {
            assert!(est_question_de_date(q), "{q}");
            assert!(repondre(q, ici()).contains("24"), "{q} → {}", repondre(q, ici()));
        }
        for q in ["Combien de jours jusqu'au 25 décembre ?", "How many days to 25 December?", "How many days until Christmas?"] {
            assert!(repondre(q, ici()).contains("32"), "{q} → {}", repondre(q, ici()));
        }
        assert!(!est_question_de_date("Rédige un mail à Paul pour lui dire que la réunion, c'est quel jour tombe le 3 mars selon le planning du service"));
    }

    /// Défaut corrigé : « Quelle date il y a 3 jours ? », « What day was it 3 days ago? »
    /// répondaient la date du jour ; « cahier » était lu « hier ».
    #[test]
    fn il_y_a_et_ago() {
        assert_eq!(repondre("Quelle date il y a 3 jours ?", ici()), "Il y a 3 jours, nous étions le vendredi 20 novembre 2026.");
        assert_eq!(repondre("What was the date 3 days ago?", ici()), "3 days ago it was Friday 20 November 2026.");
        assert_eq!(repondre("What day was it 2 weeks ago?", ici()), "2 weeks ago it was Monday 9 November 2026.");
        assert_eq!(repondre("Quelle date dans une semaine ?", ici()), "Dans 1 semaine, nous serons le lundi 30 novembre 2026.");
        assert_eq!(decalage_cite("Quel jour pour rendre le cahier ?"), None);
    }

    /// Défaut corrigé : une question de date sans date ni « aujourd'hui » (« la date de
    /// naissance de Victor Hugo ») recevait la date du jour.
    #[test]
    fn pas_la_date_du_jour_par_defaut() {
        assert_eq!(reponse_de_date("Quelle est la date de naissance de Victor Hugo ?", ici()), None);
        assert_eq!(reponse_de_date("Quelle est la date du prochain salon ?", ici()), None);
        for q in ["Quel jour sommes-nous ?", "On est quel jour ?", "Quelle est la date ?", "C'est le combien aujourd'hui ?", "What day is it?", "What's the date today?", "Quelle date dans 10 jours ?"] {
            assert!(reponse_de_date(q, ici()).is_some(), "{q}");
        }
    }

    /// Défaut corrigé : « What time does the shop open? » recevait l'heure qu'il est.
    #[test]
    fn heure_d_autre_chose_pas_l_horloge() {
        for q in ["What time does the shop open?", "À quelle heure ouvre la poste ?", "À quelle heure part le train ?", "What time is the meeting?"] {
            assert!(heure_d_autre_chose(q), "{q}");
        }
        for q in ["Quelle heure est-il ?", "What time is it?", "Tu as l'heure ?"] {
            assert!(!heure_d_autre_chose(q), "{q}");
        }
    }

    /// Défauts corrigés (banc MASSIVE) : l'heure d'un autre lieu recevait l'heure locale ; les
    /// dates en lettres n'étaient pas lues.
    #[test]
    fn massive_heure_et_dates() {
        for q in ["quelle heure est-il en australie", "heure actuelle au japon", "olly quelle heure est-il dans cette ville", "donne-moi l'heure du train", "What time is it in Tokyo?", "quel est le décalage horaire entre la californie et paris"] {
            assert!(heure_d_autre_chose(q), "{q}");
        }
        for q in ["hey olly quelle heure est il", "quelle heure est-il en ce moment", "Quelle heure est-il ?", "what time is it now"] {
            assert!(!heure_d_autre_chose(q), "{q}");
        }
        assert_eq!(repondre("quel jour de la semaine était le quatre décembre mille neuf cent quatre-vingt-deux", ici()), "Le 4 décembre 1982 était un samedi.");
        assert_eq!(reponse_de_date("quel jour est le treize décembre", ici()).as_deref(), Some("Le 13 décembre 2026 tombe un dimanche."));
        assert_eq!(repondre("Quelle date dans quinze jours ?", ici()), "Dans 15 jours, nous serons le mardi 8 décembre 2026.");
    }

    /// Une question qui pose sa propre date ou heure, ou compte les jours « inclus » : ni la date
    /// ni l'heure de l'ordinateur (questions inventées pour ce test, pas tirées d'un banc).
    #[test]
    fn question_qui_pose_sa_date() {
        for q in [
            "Si aujourd'hui est jeudi, quel jour serons-nous dans 4 jours ?",
            "Si hier était lundi, quel jour sera demain ?",
            "If today is Sunday, what day was it 2 days ago?",
            "Il est 22 h 10. Quelle heure sera-t-il dans 3 heures ?",
            "It is 11:50. What time will it be in 20 minutes?",
            "Combien de jours du 2 avril au 9 avril inclus ?",
            "How many days from June 1 to June 10 inclusive?",
        ] {
            assert!(hors_horloge(q), "{q}");
            assert!(!est_question_de_date(q), "{q}");
            assert_eq!(reponse_de_date(q, ici()), None, "{q}");
            assert!(heure_d_autre_chose(q), "{q}");
        }
        // Les questions sur aujourd'hui restent à l'horloge.
        for q in ["Quel jour serons-nous dans 4 jours ?", "Quelle heure sera-t-il dans 3 heures ?", "Combien de jours entre le 2 avril et le 9 avril ?"] {
            assert!(!hors_horloge(q) && est_question_de_date(q), "{q}");
        }
    }

    /// Ajouts : jours entre deux dates, jour de la semaine relatif, « le 2 du mois prochain »,
    /// numéro de semaine, heure dans N heures / minutes.
    #[test]
    fn nouvelles_questions() {
        let q = "Combien de jours entre le 3 mars et le 15 avril ?";
        assert!(est_question_de_date(q));
        assert_eq!(repondre(q, ici()), "Il y a 43 jours entre le 3 mars 2026 et le 15 avril 2026.");
        assert_eq!(repondre("How many days between 20 December and 5 January?", ici()), "There are 16 days between 20 December 2026 and 5 January 2027.");
        for (q, r) in [
            ("Quelle date sera lundi prochain ?", "Lundi prochain, ce sera le 30 novembre 2026."),
            ("What date is next Friday?", "Next Friday will be 27 November 2026."),
            ("Quelle date sera vendredi ?", "Vendredi, ce sera le 27 novembre 2026."),
            ("On sera le combien samedi prochain ?", "Samedi prochain, ce sera le 28 novembre 2026."),
            ("Quelle date était lundi dernier ?", "Lundi dernier, c'était le 16 novembre 2026."),
            ("Quel jour sera le 2 du mois prochain ?", "Le 2 du mois prochain, ce sera le mercredi 2 décembre 2026."),
            ("Quelle semaine sommes-nous ?", "Nous sommes en semaine 48, du lundi 23 au dimanche 29 novembre 2026."),
            ("What week is it?", "It is week 48 (Monday 23 to Sunday 29 November 2026)."),
            ("Quelle heure sera-t-il dans 3 heures ?", "Dans 3 heures, il sera 17 h 05."),
            ("Quelle heure sera-t-il dans une demi-heure ?", "Dans 30 minutes, il sera 14 h 35."),
            ("What time will it be in 10 hours?", "In 10 hours it will be 12:05 am tomorrow."),
        ] {
            assert!(est_question_de_date(q), "{q}");
            assert_eq!(repondre(q, ici()), r, "{q}");
            assert!(reponse_de_date(q, ici()).is_some(), "{q}");
        }
        assert_eq!(numero_semaine(jour_de(2027, 1, 1).unwrap()), 53, "le 1er janvier 2027 est en semaine 53 de 2026");
        assert!(!est_question_de_date("Quel jour on va au cinéma avec Paul ?"));
        assert!(!est_question_de_date("Rappelle-moi lundi prochain d'appeler Paul"));
    }

    /// Défauts corrigés (chasse aux erreurs) : « 12/25/2026 » déclarée inexistante, « 25/12 »
    /// ignoré, « dans -3 jours » lu « dans 3 jours », « combien de semaines » répondu par un jour
    /// de la semaine, « quelle date sera lundi ? » un lundi → aujourd'hui ; ajout des fêtes mobiles.
    #[test]
    fn chasse_calendrier() {
        assert_eq!(repondre("What day is 12/25/2026?", ici()), "25 December 2026 is a Friday.");
        assert_eq!(reponse_de_date("Quel jour tombe le 25/12 ?", ici()).as_deref(), Some("Le 25 décembre 2026 tombe un vendredi."));
        assert_eq!(repondre("Quelle date dans -3 jours ?", ici()), "Il y a 3 jours, nous étions le vendredi 20 novembre 2026.");
        assert_eq!(repondre("Combien de semaines avant Noël ?", ici()), "Il reste 4 semaines et 4 jours avant le 25 décembre 2026 (Noël).");
        assert_eq!(repondre("How many weeks until 21 December?", ici()), "4 weeks to go until 21 December 2026.");
        assert_eq!(reponse_de_date("Combien de mois avant Noël ?", ici()), None);
        assert_eq!(repondre("Quelle date sera lundi ?", ici()), "Lundi, ce sera le 30 novembre 2026.");
        assert_eq!(paques(2026), (4, 5));
        assert_eq!(paques(2027), (3, 28));
        assert_eq!(paques(2000), (4, 23));
        assert!(est_question_de_date("Quel jour sera Pâques ?"));
        assert_eq!(repondre("Quel jour sera Pâques ?", ici()), "Le 28 mars 2027 (Pâques) tombe un dimanche.");
        assert_eq!(repondre("When is Easter 2030? What date is Easter 2030?", ici()), "21 April 2030 (Easter) is a Sunday.");
        assert_eq!(repondre("Quel jour tombe l'Ascension en 2026 ?", ici()), "Le 14 mai 2026 (Ascension) était un jeudi.");
        assert_eq!(repondre("Combien de jours avant le lundi de Pâques ?", ici()), "Il reste 126 jours avant le 29 mars 2027 (lundi de Pâques).");
        assert_eq!(repondre("Quel jour était Pâques en deux mille dix-huit ?", ici()), "Le 1er avril 2018 (Pâques) était un dimanche.");
    }

    /// Cohérence : l'heure se reconnaît quelle que soit la tournure, et seulement elle.
    #[test]
    fn tournures_d_heure() {
        for q in ["Quelle heure est-il ?", "Il est quelle heure ?", "Tu as l'heure ?", "What time is it?", "Do you have the time?", "What's the time?", "Dis-moi l'heure qu'il est stp"] {
            assert!(est_question_d_heure(q), "{q}");
        }
        for q in ["À quelle heure ouvre la poste ?", "Lance un minuteur", "What time does the shop open?"] {
            assert!(!est_question_d_heure(q), "{q}");
        }
    }

    /// Défaut corrigé : « quel jour tombe le 29 février ? » répondait « cette date n'existe
    /// pas » (2026 n'est pas bissextile) : c'est le prochain 29 février.
    #[test]
    fn vingt_neuf_fevrier() {
        assert_eq!(repondre("Quel jour tombe le 29 février ?", ici()), "Le 29 février 2028 tombe un mardi.");
        assert_eq!(repondre("What day was 29 February?", ici()), "29 February 2024 was a Thursday.");
        assert_eq!(repondre("Quel jour tombe le 29 février 2027 ?", ici()), "Cette date n'existe pas.");
    }

    /// Défaut corrigé : « il y a 1 jours » / « 1 days ago ».
    #[test]
    fn un_jour_au_singulier() {
        assert_eq!(repondre("Combien de jours depuis le 22 novembre ?", ici()), "Le 22 novembre 2026, c'était il y a 1 jour.");
        assert_eq!(repondre("How many days since 22 November?", ici()), "22 November 2026 was 1 day ago.");
        assert_eq!(jours(1, false), "1 jour");
        assert_eq!(jours(2, true), "2 days");
    }

    /// Défaut corrigé : « combien de jours depuis le 22 novembre » comptait jusqu'au 22 novembre
    /// de l'an prochain ; une date à venir avec « depuis » est celle de l'an dernier.
    #[test]
    fn depuis_une_date() {
        assert_eq!(repondre("Combien de jours depuis le 25 décembre ?", ici()), "Le 25 décembre 2025, c'était il y a 333 jours.");
        assert_eq!(repondre("How many days since 1 January 2026?", ici()), "1 January 2026 was 326 days ago.");
    }

    /// Défaut corrigé : sans année, une date déjà passée cette année est la prochaine
    /// (« quel jour tombe le 1er janvier ? » en novembre → 2027), sauf au passé.
    #[test]
    fn prochaine_occurrence() {
        assert_eq!(repondre("Quel jour tombe le 1er janvier ?", ici()), "Le 1er janvier 2027 tombe un vendredi.");
        assert_eq!(repondre("What day is 4 July?", ici()), "4 July 2027 is a Sunday.");
        assert_eq!(repondre("Quel jour était le 1er novembre ?", ici()), "Le 1er novembre 2026 était un dimanche.");
    }

    /// Ajout : les fêtes à date fixe (« combien de jours avant Noël ? »).
    #[test]
    fn fetes() {
        assert!(est_question_de_date("Combien de jours avant Noël ?"));
        assert_eq!(repondre("Combien de jours avant Noël ?", ici()), "Il reste 32 jours avant le 25 décembre 2026 (Noël).");
        assert_eq!(repondre("How many days until Christmas?", ici()), "32 days to go until 25 December 2026 (Christmas).");
        assert_eq!(repondre("Quel jour tombe le jour de l'an ?", ici()), "Le 1er janvier 2027 (jour de l'An) tombe un vendredi.");
        assert_eq!(repondre("What day is Halloween next year?", ici()), "31 October 2027 (Halloween) is a Sunday.");
        assert!(!est_question_de_date("Quel jour Noëlle passe-t-elle ?"));
    }

    /// Défaut corrigé : « dans 2 semaines » était redit « dans 14 jours ».
    #[test]
    fn en_semaines() {
        assert_eq!(repondre("Quelle date dans 1 semaine ?", ici()), "Dans 1 semaine, nous serons le lundi 30 novembre 2026.");
        assert_eq!(repondre("What's the date in 2 weeks?", ici()), "In 2 weeks it will be Monday 7 December 2026.");
    }

    #[test]
    fn jours_de_la_semaine() {
        let t: Vec<&str> = "La réunion de lundi est décalée à mardi matin, et next Friday afternoon.".split_whitespace().collect();
        let j: Vec<String> = jours_cites(&t).into_iter().map(|x| x.1).collect();
        assert_eq!(j, ["lundi", "mardi matin", "next Friday afternoon"]);
    }
}
