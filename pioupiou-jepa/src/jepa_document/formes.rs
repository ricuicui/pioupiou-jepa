// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Les formes du JEPA document : des suites de mots et de cases typées (date, nom, montant…), et
//! toutes les façons de couvrir une demande entière avec elles.

use crate::assistant::lecteur_texte::{Jeton, Sorte as Nature};
use std::collections::HashSet;
use std::sync::OnceLock;

/// Un élément d'une forme.
#[derive(Clone, Debug)]
pub enum El {
    /// Un de ces mots (obligatoire ou non).
    Mot(Vec<String>, bool),
    /// Un choix de suites (obligatoire ou non).
    Groupe(Vec<Vec<El>>, bool),
    /// Une case : son rôle et le genre de valeur.
    Case(String, Genre),
    /// Un rôle sans valeur (« à titre gratuit »).
    Drapeau(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Genre {
    Date,
    /// Une date, un mois et une année, ou une année.
    Depuis,
    Heure,
    Montant,
    Ref,
    /// Une référence après « : » (« GP/2023/0915 »).
    RefLibre,
    Nom,
    /// Un nom, avec « ma cousine » ou « my son » devant.
    Proche,
    Noms,
    Org,
    Adresse,
    Ville,
    Lieu,
    /// Un groupe de mots, sans virgule.
    Objet,
    /// Un métier.
    Poste,
    /// Un numéro de téléphone.
    Tel,
    /// « un mois », « 15 jours ».
    Duree,
    /// Une personne ou une société.
    Qui,
    /// « mai 2026 ».
    Mois,
    /// « permis B ».
    Permis,
    Courriel,
    /// Une expérience (« 5 ans chez Métalis »).
    Experience,
    /// Un diplôme (« CAP soudure 2018 »).
    Diplome,
    /// Ce qui dit un problème (« en panne », « il fuit »).
    Probleme,
    /// Un lieu reconnu à son premier mot (« salle 3 »).
    LieuDit,
    /// « commande 88-1203 ».
    ObjetRef,
    /// Jusqu'à une virgule ou la fin de la phrase.
    Texte,
    /// Jusqu'à la fin de la phrase.
    Phrase,
    /// Jusqu'à la fin de la phrase, en plusieurs éléments.
    Liste,
}

fn genre(s: &str) -> Genre {
    match s {
        "date" => Genre::Date,
        "depuis" => Genre::Depuis,
        "heure" => Genre::Heure,
        "montant" => Genre::Montant,
        "ref" => Genre::Ref,
        "refl" => Genre::RefLibre,
        "nom" => Genre::Nom,
        "proche" => Genre::Proche,
        "noms" => Genre::Noms,
        "org" => Genre::Org,
        "adresse" => Genre::Adresse,
        "ville" => Genre::Ville,
        "lieu" => Genre::Lieu,
        "objet" => Genre::Objet,
        "poste" => Genre::Poste,
        "tel" => Genre::Tel,
        "duree" => Genre::Duree,
        "qui" => Genre::Qui,
        "mois" => Genre::Mois,
        "permis" => Genre::Permis,
        "courriel" => Genre::Courriel,
        "experience" => Genre::Experience,
        "diplome" => Genre::Diplome,
        "probleme" => Genre::Probleme,
        "lieudit" => Genre::LieuDit,
        "objetref" => Genre::ObjetRef,
        "texte" => Genre::Texte,
        "phrase" => Genre::Phrase,
        "liste" => Genre::Liste,
        _ => panic!("genre inconnu : {s}"),
    }
}

/// Lit une forme : « (a b|c d) » est un choix, « (a b)? » est facultatif ; les mots sont sans
/// accents, « x|y » est un choix de mots, « x? » est facultatif, « !role » lève un drapeau.
pub fn forme(s: &str) -> Vec<Vec<El>> {
    let c: Vec<char> = s.chars().collect();
    let mut i = 0;
    let v = choix(&c, &mut i);
    assert_eq!(i, c.len(), "parenthèse en trop : {s}");
    v.into_iter().filter(|x| !x.is_empty()).collect()
}

/// Les branches jusqu'à la parenthèse fermante (ou la fin).
fn choix(c: &[char], i: &mut usize) -> Vec<Vec<El>> {
    let mut v = vec![Vec::new()];
    let mut mot = String::new();
    let mut dans_case = false;
    fn poser(mot: &mut String, v: &mut Vec<Vec<El>>) {
        let m = std::mem::take(mot);
        if m.is_empty() {
            return;
        }
        let e = if let Some(x) = m.strip_prefix('{').and_then(|x| x.strip_suffix('}')) {
            let (r, g) = x.split_once(':').expect("case « {role:genre} »");
            El::Case(r.to_string(), genre(g))
        } else if let Some(r) = m.strip_prefix('!') {
            El::Drapeau(r.to_string())
        } else {
            let facultatif = m.len() > 1 && m.ends_with('?');
            let m = if facultatif { &m[..m.len() - 1] } else { &m[..] };
            El::Mot(m.split('|').map(String::from).collect(), facultatif)
        };
        v.last_mut().unwrap().push(e);
    }
    while *i < c.len() {
        let x = c[*i];
        match x {
            '{' => {
                dans_case = true;
                mot.push(x);
            }
            '}' => {
                dans_case = false;
                mot.push(x);
            }
            '(' if !dans_case => {
                poser(&mut mot, &mut v);
                *i += 1;
                let branches = choix(c, i);
                assert_eq!(c.get(*i), Some(&')'), "parenthèse ouverte");
                let facultatif = c.get(*i + 1) == Some(&'?');
                if facultatif {
                    *i += 1;
                }
                v.last_mut().unwrap().push(El::Groupe(branches, facultatif));
            }
            ')' => break,
            // Dans un groupe, « | » sépare des suites de mots.
            '|' if !dans_case && groupe_ouvert(c, *i) => {
                poser(&mut mot, &mut v);
                v.push(Vec::new());
            }
            _ if x.is_whitespace() => poser(&mut mot, &mut v),
            _ => mot.push(x),
        }
        *i += 1;
    }
    poser(&mut mot, &mut v);
    v
}

/// La place `i` est-elle entre parenthèses ?
fn groupe_ouvert(c: &[char], i: usize) -> bool {
    c[..i].iter().fold(0i32, |n, x| n + i32::from(*x == '(') - i32::from(*x == ')')) > 0
}

/// La forme sans ses cases ni ce qui les suit : sert à savoir où finit la tête.
pub fn sans_cases(p: &[El]) -> Vec<El> {
    p.iter().take_while(|e| matches!(e, El::Mot(..) | El::Groupe(..) | El::Drapeau(..))).cloned().collect()
}

/// La demande, prête à lire.
pub struct Texte<'a> {
    pub t: &'a str,
    pub j: &'a [Jeton],
    /// Le jeton finit une phrase (ou une ligne).
    fin: Vec<bool>,
}

impl<'a> Texte<'a> {
    pub fn nouveau(t: &'a str, j: &'a [Jeton]) -> Self {
        let fin = (0..j.len())
            .map(|i| {
                let saut = j.get(i + 1).is_some_and(|s| t[j[i].fin..s.debut].contains('\n'));
                saut || (matches!(j[i].plat.as_str(), "." | "!" | "?" | ";") && !abreviation(j, i))
            })
            .collect();
        Texte { t, j, fin }
    }
    pub fn p(&self, i: usize) -> &str {
        self.j.get(i).map_or("", |x| x.plat.as_str())
    }
    pub fn brut(&self, a: usize, b: usize) -> &str {
        if a >= b { "" } else { &self.t[self.j[a].debut..self.j[b - 1].fin] }
    }
    /// Après « Bonjour, ».
    pub fn apres_salut(&self) -> usize {
        let mut i = 0;
        if matches!(self.p(0), "bonjour" | "salut" | "bonsoir" | "coucou" | "hello" | "hi" | "hey") {
            i = 1;
            while matches!(self.p(i), "," | "." | "!" | "pioupiou") {
                i += 1;
            }
        }
        i
    }
    /// Le premier jeton après la phrase de `i` (le point n'en fait pas partie) et la place du point.
    fn fin_phrase(&self, i: usize) -> usize {
        let mut k = i;
        while k < self.j.len() {
            if self.fin[k] {
                return if self.j[k].sorte == Nature::Signe { k } else { k + 1 };
            }
            k += 1;
        }
        k
    }
    fn signe(&self, i: usize) -> bool {
        self.j.get(i).is_some_and(|x| x.sorte == Nature::Signe)
    }
    fn mot(&self, i: usize) -> bool {
        self.j.get(i).is_some_and(|x| x.sorte == Nature::Mot)
    }
    fn maj(&self, i: usize) -> bool {
        self.j.get(i).is_some_and(|x| x.sorte == Nature::Mot && x.majuscule)
    }
    fn nombre(&self, i: usize) -> Option<u32> {
        let x = self.j.get(i)?;
        if x.sorte != Nature::Nombre { return None }
        x.plat.parse().ok()
    }
}

fn abreviation(j: &[Jeton], i: usize) -> bool {
    i > 0 && j[i].plat == "." && j[i - 1].fin == j[i].debut && j[i].plat == "." && matches!(j[i - 1].plat.as_str(), "m" | "mr" | "mrs" | "ms" | "dr" | "no" | "mme" | "mlle" | "st")
}

const MOIS: &[&str] = &[
    "janvier", "fevrier", "mars", "avril", "mai", "juin", "juillet", "aout", "septembre", "octobre", "novembre", "decembre", "janv", "fevr", "juil", "sept", "january", "february", "march", "april", "may", "june", "july", "august", "september",
    "october", "november", "december", "jan", "feb", "apr", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
];
const JOURS: &[&str] = &["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];
const TITRES: &[&str] = &["m", "mme", "mlle", "mr", "mrs", "ms", "dr", "monsieur", "madame", "mademoiselle", "maitre"];
const PARTICULES: &[&str] = &["de", "du", "des", "d'", "la", "le", "l'", "van", "von", "der", "el", "al", "ben", "da", "dos"];
const VOIES: &[&str] = &[
    "rue", "avenue", "av", "boulevard", "bd", "impasse", "place", "chemin", "allee", "route", "quai", "square", "cours", "passage", "residence", "lotissement", "ruelle", "esplanade", "faubourg", "villa", "hameau", "sentier", "street", "road", "lane", "drive", "close", "way", "court",
    "crescent", "terrace", "hill", "gardens", "park", "row", "grove", "st", "rd", "ave", "mews", "walk", "parade", "view",
];
const PARENTE: &[&str] = &[
    "fils", "fille", "frere", "soeur", "mere", "pere", "cousin", "cousine", "neveu", "niece", "oncle", "tante", "ami", "amie", "compagnon", "compagne", "conjoint", "conjointe", "mari", "femme", "epouse", "epoux", "grand-mere", "grand-pere", "petit-fils", "petite-fille", "colocataire", "beau-frere", "belle-soeur", "son", "daughter", "brother", "sister", "mother", "father", "nephew", "uncle", "aunt", "friend", "partner", "husband", "wife",
    "grandson", "granddaughter", "grandmother", "grandfather", "flatmate", "roommate", "cousins",
];

/// Les mots des formes elles-mêmes : jamais un nom de personne.
fn mots_des_formes() -> &'static HashSet<String> {
    static M: OnceLock<HashSet<String>> = OnceLock::new();
    M.get_or_init(super::lectures::mots)
}

/// Le jour existe dans ce mois (« 31 février » n'est pas une date).
fn existe(jour: &str, mois: &str) -> bool {
    const ABREGES: [(&str, usize); 4] = [("janv", 1), ("fevr", 2), ("juil", 7), ("sept", 9)];
    const FR: [&str; 12] = ["janvier", "fevrier", "mars", "avril", "mai", "juin", "juillet", "aout", "septembre", "octobre", "novembre", "decembre"];
    const EN: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
    let n: u32 = jour.chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0);
    let m = FR.iter().position(|x| *x == mois).map(|i| i + 1).or_else(|| ABREGES.iter().find(|x| x.0 == mois).map(|x| x.1)).or_else(|| EN.iter().position(|x| mois.starts_with(x)).map(|i| i + 1));
    let max = match m {
        Some(2) => 29,
        Some(4 | 6 | 9 | 11) => 30,
        Some(_) => 31,
        None => 0,
    };
    (1..=max).contains(&n)
}

/// Une date : où elle finit. Le 29 février n'existe que les années bissextiles (contrôle 14, 01/12).
fn date(t: &Texte, i: usize) -> Vec<usize> {
    date_ecrite(t, i)
        .into_iter()
        .filter(|&f| {
            let m: Vec<&str> = (i..f).map(|k| t.p(k)).collect();
            let fevrier = m.iter().any(|x| *x == "fevrier" || *x == "fevr" || x.starts_with("feb"));
            let vingt_neuf = m.iter().any(|x| x.starts_with("29") && x.len() <= 4);
            let annee = m.iter().find_map(|x| x.parse::<u32>().ok().filter(|n| *n >= 1900));
            !(fevrier && vingt_neuf && annee.is_some_and(|a| !(a % 4 == 0 && a % 100 != 0 || a % 400 == 0)))
        })
        .collect()
}

fn date_ecrite(t: &Texte, i: usize) -> Vec<usize> {
    let mut v = Vec::new();
    let mut k = i;
    if JOURS.contains(&t.p(k)) {
        k += 1;
        if t.p(k) == "," || t.p(k) == "the" || t.p(k) == "le" {
            k += 1;
        }
    }
    let jour = |i: usize| -> bool {
        let p = t.p(i);
        let n: String = p.chars().take_while(|c| c.is_ascii_digit()).collect();
        let suffixe = &p[n.len()..];
        n.parse::<u32>().is_ok_and(|x| (1..=31).contains(&x)) && matches!(suffixe, "" | "er" | "st" | "nd" | "rd" | "th") && n.len() <= 2
    };
    let annee = |i: usize| t.nombre(i).is_some_and(|n| (1900..=2100).contains(&n)) && t.p(i).len() == 4;
    // 14 mars 2026, 3rd (of) March 2026
    if jour(k) {
        let m = if t.p(k + 1) == "of" { k + 2 } else { k + 1 };
        if MOIS.contains(&t.p(m)) && existe(t.p(k), t.p(m)) {
            let mut f = m + 1;
            if t.p(f) == "." && t.j[f - 1].fin == t.j[f].debut && annee(f + 1) {
                f += 1;
            }
            if annee(f) {
                v.push(f + 1);
            } else {
                if t.p(f) == "," && annee(f + 1) {
                    v.push(f + 2);
                }
                v.push(f);
            }
        }
    }
    // March 3(rd)(,) 2026
    if MOIS.contains(&t.p(k)) && jour(k + 1) && existe(t.p(k + 1), t.p(k)) {
        let f = k + 2;
        if annee(f) {
            v.push(f + 1);
        } else if t.p(f) == "," && annee(f + 1) {
            v.push(f + 2);
        } else {
            v.push(f);
        }
    }
    // 14/03/2026, 2026-03-14, 14.03.2026
    let p = t.p(k);
    let morceaux: Vec<&str> = p.split(['/', '-', '.']).collect();
    // 14/03/2026 ou 03/14/2026 : l'un des deux est un mois.
    let n: Vec<u32> = morceaux.iter().filter_map(|m| m.parse().ok()).collect();
    let possible = n.len() == 3 && {
        let (a, b) = if morceaux[0].len() == 4 { (n[2], n[1]) } else { (n[0], n[1]) };
        let ok = |j: u32, m: u32| (1..=12).contains(&m) && existe(&j.to_string(), ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"][m as usize - 1]);
        ok(a, b) || ok(b, a)
    };
    if possible && morceaux.len() == 3 && morceaux.iter().all(|m| m.len() <= 4 && m.parse::<u32>().is_ok()) && (morceaux[2].len() == 4 || morceaux[0].len() == 4 || (p.contains('/') && morceaux[2].len() == 2)) {
        v.push(k + 1);
    }
    v
}

fn depuis(t: &Texte, i: usize) -> Vec<usize> {
    let annee = |i: usize| t.nombre(i).is_some_and(|n| (1900..=2100).contains(&n)) && t.p(i).len() == 4;
    let mut v = date(t, i);
    if v.is_empty() && MOIS.contains(&t.p(i)) && annee(i + 1) {
        v.push(i + 2);
    }
    if v.is_empty() && annee(i) {
        v.push(i + 1);
    }
    v
}

fn heure_seule(t: &Texte, i: usize) -> Option<usize> {
    let p = t.p(i);
    if matches!(p, "midi" | "noon" | "midday" | "minuit") {
        return Some(i + 1);
    }
    let matin = |f: usize| -> usize {
        // « am », « p.m. »
        if matches!(t.p(f), "am" | "pm") {
            return f + 1;
        }
        if matches!(t.p(f), "a" | "p") && t.p(f + 1) == "." && t.p(f + 2) == "m" && t.j[f].fin == t.j[f + 1].debut {
            return if t.p(f + 3) == "." && f + 4 < t.j.len() && !t.fin.get(f + 3).copied().unwrap_or(false) { f + 4 } else { f + 3 };
        }
        f
    };
    let chiffres: String = p.chars().take_while(|c| c.is_ascii_digit()).collect();
    let h: u32 = chiffres.parse().ok()?;
    let reste = &p[chiffres.len()..];
    if h > 24 || chiffres.len() > 2 {
        return None;
    }
    if reste.is_empty() {
        if matches!(t.p(i + 1), "h" | "heures" | "heure") {
            if t.nombre(i + 2).is_some_and(|m| m < 60) && t.p(i + 2).len() == 2 {
                return Some(i + 3);
            }
            return Some(i + 2);
        }
        let f = matin(i + 1);
        if f > i + 1 {
            return Some(f);
        }
        if matches!(t.p(i + 1), "o'" | "o'clock") {
            return Some(if t.p(i + 1) == "o'" { i + 3 } else { i + 2 });
        }
        return None;
    }
    if reste == "am" || reste == "pm" {
        return Some(i + 1);
    }
    if let Some(m) = reste.strip_prefix('h') && (m.is_empty() || m.len() == 2 && m.parse::<u32>().is_ok_and(|m| m < 60)) {
        return Some(i + 1);
    }
    if let Some(m) = reste.strip_prefix([':', '.']) {
        let d: String = m.chars().take_while(|c| c.is_ascii_digit()).collect();
        if d.len() == 2 && d.parse::<u32>().is_ok_and(|m| m < 60) {
            let s = &m[2..];
            if matches!(s, "am" | "pm") {
                return Some(i + 1);
            }
            if s.is_empty() {
                let f = matin(i + 1);
                if f > i + 1 || reste.starts_with(':') {
                    return Some(f);
                }
            }
        }
    }
    None
}

fn heure(t: &Texte, i: usize) -> Vec<usize> {
    let Some(f) = heure_seule(t, i) else { return vec![] };
    let mut v = vec![f];
    if matches!(t.p(f), "a" | "-" | "–" | "to" | "until" | "jusqu'") && let Some(g) = heure_seule(t, f + 1 + usize::from(t.p(f) == "jusqu'")) {
        v.push(g);
    }
    v
}

fn montant(t: &Texte, i: usize) -> Vec<usize> {
    let n = |i: usize| t.j.get(i).is_some_and(|x| x.sorte == Nature::Nombre && !x.plat.contains(['/', ':', '-']));
    if matches!(t.p(i), "$" | "£" | "€") && n(i + 1) {
        return vec![i + 2];
    }
    if n(i) && matches!(t.p(i + 1), "€" | "euros" | "euro" | "eur" | "$" | "£" | "dollars" | "dollar" | "pounds" | "usd" | "gbp") {
        let mut v = vec![i + 2];
        if matches!(t.p(i + 2), "ttc" | "ht") {
            v = vec![i + 3];
        }
        return v;
    }
    vec![]
}

fn reference(t: &Texte, i: usize) -> Vec<usize> {
    let mut k = i;
    if t.j.get(k).is_some_and(|x| matches!(x.sorte, Nature::Nombre | Nature::Mixte)) && date(t, i).is_empty() {
        k += 1;
        // Collé à la suite : « AB/12_7 ».
        while k < t.j.len() && t.j[k].debut == t.j[k - 1].fin && !matches!(t.p(k), "," | "." | ";" | ":" | "!" | "?" | ")") {
            k += 1;
        }
        // Une suite de majuscules et chiffres (« 12 345 A ») : trop ambigu.
        return vec![k];
    }
    // « FR-ABC » en majuscules, avec un tiret et un chiffre ailleurs : non.
    vec![]
}

/// Un mot d'urgence ou de politesse : jamais une valeur, quelle que soit sa casse.
const URGENCE: &[&str] = &["asap", "urgent", "urgente", "urgence", "vite", "rapidement", "stp", "svp", "please", "pls", "plz", "thanks", "thx", "merci", "quickly", "now", "immediatement", "immediately", "today", "tomorrow", "demain", "maintenant", "fyi", "rsvp", "tbd", "tbc", "ok", "bonjour", "hello", "cordialement", "regards", "cheers", "d'avance"];
/// Une société, jamais une personne.
const SOCIETES: &[&str] = &["sarl", "sas", "sasu", "sa", "eurl", "sci", "scop", "societe", "entreprise", "association", "mairie", "cabinet", "garage", "ets", "etablissements", "groupe", "ltd", "inc", "llc", "plc", "gmbh", "corp", "company", "limited", "group", "holdings", "consulting", "services", "solutions", "bank", "banque", "hotel", "restaurant", "clinique", "clinic", "university", "universite", "ecole", "school", "college", "lycee", "council", "conseil", "comite", "committee", "team", "equipe"];

fn nom(t: &Texte, i: usize) -> Vec<usize> {
    // Une société nommée : pas de personne, même en s'arrêtant avant (« Dupont SARL »).
    if (i..(i + 5).min(t.j.len())).take_while(|&k| k == i || t.maj(k)).any(|k| SOCIETES.contains(&t.p(k))) {
        return vec![];
    }
    let propre = |k: usize| t.maj(k) && !URGENCE.contains(&t.p(k)) && !MOIS.contains(&t.p(k)) && !JOURS.contains(&t.p(k)) && !mots_des_formes().contains(t.p(k)) && t.j[k].fin - t.j[k].debut > 1 || t.maj(k) && t.p(k).ends_with('\'');
    let mut k = i;
    if TITRES.contains(&t.p(k)) {
        k += 1;
        if t.p(k) == "." {
            k += 1;
        }
    }
    let mut v = Vec::new();
    let mut n = 0;
    while k < t.j.len() && n < 4 {
        if propre(k) {
            k += 1;
            n += 1;
            v.push(k);
        } else if n > 0 && PARTICULES.contains(&t.p(k)) && (propre(k + 1) || PARTICULES.contains(&t.p(k + 1)) && propre(k + 2)) {
            k += 1;
        } else {
            break;
        }
    }
    v
}

fn noms(t: &Texte, i: usize) -> Vec<usize> {
    let mut v = Vec::new();
    let mut file = vec![i];
    let mut vus = HashSet::new();
    while let Some(k) = file.pop() {
        for f in nom(t, k) {
            let mut f = f;
            // « Paul Tessier (trésorier) »
            if t.p(f) == "(" && let Some(b) = (f + 1..(f + 6).min(t.j.len())).find(|&x| t.p(x) == ")") && (f + 1..b).all(|x| t.mot(x)) {
                f = b + 1;
            }
            if !vus.insert(f) {
                continue;
            }
            v.push(f);
            if f < t.j.len() && (!t.fin[f - 1]) {
                let mut s = f;
                if matches!(t.p(s), "," | ";") {
                    s += 1;
                }
                if matches!(t.p(s), "et" | "and" | "&") {
                    s += 1;
                }
                if s > f {
                    file.push(s);
                }
            }
        }
    }
    v
}

fn organisme(t: &Texte, i: usize) -> Vec<usize> {
    let mut v = Vec::new();
    let mut k = i;
    if matches!(t.p(k), "la" | "le" | "l'" | "the" | "les") {
        k += 1;
        if matches!(t.p(k), "societe" | "entreprise" | "boutique" | "magasin" | "garage" | "banque" | "mairie" | "restaurant" | "hotel" | "clinique" | "company" | "shop" | "store" | "bank") {
            k += 1;
        }
    }
    let propre = |k: usize| t.maj(k) && !URGENCE.contains(&t.p(k)) && !MOIS.contains(&t.p(k)) && !JOURS.contains(&t.p(k)) && !t.p(k).starts_with("i'");
    if !propre(k) {
        return v;
    }
    while k < t.j.len() && k < i + 8 {
        if propre(k) {
            k += 1;
            v.push(k);
            if t.fin[k - 1] {
                break;
            }
        } else if (matches!(t.p(k), "&" | "et" | "and" | "de" | "du" | "des" | "d'" | "la" | "of" | "l'") || t.p(k) == "-") && (propre(k + 1) || matches!(t.p(k), "&") && t.mot(k + 1) || matches!(t.p(k + 1), "la" | "l'" | "les") && propre(k + 2)) && !v.is_empty() {
            k += 1;
        } else if matches!(t.p(k), "la" | "l'" | "les") && propre(k + 1) && !v.is_empty() {
            k += 1;
        } else {
            break;
        }
    }
    v
}

fn adresse(t: &Texte, i: usize) -> Vec<usize> {
    let ok = t.j.get(i).is_some_and(|x| matches!(x.sorte, Nature::Nombre | Nature::Mixte) && x.plat.len() <= 5);
    if !ok {
        return vec![];
    }
    let mut v = Vec::new();
    let mut k = i + 1;
    if matches!(t.p(k), "bis" | "ter" | "quater") {
        k += 1;
    }
    if t.p(k) == "," {
        k += 1;
    }
    let mut voie = false;
    let debut = k;
    while k < t.j.len() && k < debut + 8 && t.mot(k) && !MOIS.contains(&t.p(k)) && !matches!(t.p(k), "depuis" | "since" | "qui" | "que" | "who" | "and" | "a" | "in" | "for" | "car" | "pour" | "chez" | "my" | "mon" | "ma" | "from" | "with") {
        voie |= VOIES.contains(&t.p(k));
        k += 1;
        if voie {
            v.push(k);
        }
        if t.fin[k - 1] {
            return v;
        }
    }
    // La suite : « , Lyon », « , 69003 Lyon », « à Nantes », « in Bristol », « BS1 4TT ».
    let base = v.clone();
    let mut file = base;
    while let Some(f) = file.pop() {
        if f >= t.j.len() || t.fin[f - 1] {
            continue;
        }
        let mut s = f;
        if matches!(t.p(s), "," | "a" | "in" | "-") {
            s += 1;
        }
        let d = s;
        while t.j.get(s).is_some_and(|x| matches!(x.sorte, Nature::Nombre | Nature::Mixte) && x.plat.len() <= 5) && s < d + 2 && !t.fin[s - 1] {
            s += 1;
        }
        let postal = s > d;
        let mut dernier = None;
        if postal && t.p(s.saturating_sub(1)).len() >= 3 {
            dernier = Some(s);
        }
        while t.maj(s) && !URGENCE.contains(&t.p(s)) && !MOIS.contains(&t.p(s)) && !t.fin[s - 1] && s < d + 6 && !mots_des_formes().contains(t.p(s)) {
            s += 1;
            dernier = Some(s);
        }
        if let Some(s) = dernier && s > f && !v.contains(&s) {
            v.push(s);
            file.push(s);
        }
    }
    v
}

fn ville(t: &Texte, i: usize) -> Vec<usize> {
    let mut v = Vec::new();
    let mut k = i;
    while t.maj(k) && !URGENCE.contains(&t.p(k)) && !MOIS.contains(&t.p(k)) && k < i + 4 {
        k += 1;
        v.push(k);
        if t.fin[k - 1] {
            break;
        }
    }
    if let Some(&f) = v.last() && t.p(f) == "(" && t.p(f + 2) == ")" {
        v.push(f + 3);
    }
    v
}

/// Les mots qui ne vont pas dans un groupe de mots court : une phrase, une consigne, un autre document.
const PAS_OBJET: &[&str] = &[
    "ne", "n'", "pas", "sans", "mais", "que", "qu'", "qui", "car", "parce", "je", "j'", "tu", "il", "elle", "ils", "elles", "nous", "vous", "on", "ou", "si", "comme", "puis", "ensuite", "donc", "aussi", "lettre", "courrier", "mail", "e-mail", "email", "courriel", "attestation", "resiliation", "reclamation", "compte-rendu", "facture", "devis", "cv",
    "depuis", "chez", "afin", "est", "sont", "a-t-il", "dois-je", "client", "cliente", "voisin", "voisine", "fils", "fille", "mere", "pere", "ami", "amie", "patron", "collegue", "femme", "mari", "not", "without", "but", "that", "who", "which", "because", "i", "i'", "we", "you", "he", "she", "it", "they", "or", "if", "then", "also", "letter", "complaint", "cancellation", "minutes", "since", "neighbour", "neighbor",
    "boss", "colleague", "customer", "is", "are", "was", "were", "et", "and", "please", "stp", "svp", "merci", "contre", "against", "concernant", "regarding", "about", "motif", "reason",
    "jamais", "never", "arrive", "arrivee", "casse", "cassee", "annule", "annulee", "defectueux", "defectueuse", "broken", "faulty", "cancelled", "canceled", "fuit", "leaks", "has", "a--", "tomorrow'", "yesterday'", "today'", "demande", "envoyer", "send", "hier", "demain", "aujourd'", "yesterday", "tomorrow", "today", "prochain", "prochaine", "next", "dernier", "derniere", "last",
];
/// Ce qui n'est pas un métier.
const PAS_POSTE: &[&str] = &[
    "travaille", "travaillent", "occupe", "employe", "employee", "salarie", "salariee", "embauche", "embauchee", "works", "worked", "working", "work", "has", "have", "had", "been", "employed", "as", "since", "at", "with", "comme", "en", "dans", "hired", "joined", "full-time", "part-time", "cdi", "cdd", "temps", "nous", "notre", "entreprise", "company", "a", "for", "pour", "par", "le",
];
/// Un ordre donné à Pioupiou au milieu d'un texte.
const ORDRES: &[&str] = &[
    "fais", "mets", "ajoute", "ecris", "redige", "sois", "reste", "utilise", "envoie", "imprime", "traduis", "precise", "indique", "mentionne", "evite", "reponds", "commence", "termine", "finis", "adresse-le", "demande-leur", "remercie", "insiste", "rappelle", "explique", "dis", "resume", "calcule", "cherche", "tu", "toi", "te", "t'", "ecris-le", "envoie-le", "envoie-la", "make", "write", "keep", "translate",
    "mention", "specify", "explain", "thank", "you", "your", "please", "stp", "svp", "pioupiou", "lettre", "letter",
];

fn libre(t: &Texte, a: usize, b: usize, strict: bool) -> bool {
    // Un mot à Pioupiou glissé dans le texte : « remind me », « say hello », « de ma part ».
    const A_PIOUPIOU: &[&str] = &["remind", "tell", "say", "hello", "regards", "greet", "rappelle-moi", "rappelle", "rappelez", "dis-lui", "dis-leur", "dites-lui", "salue", "bonjour", "previens", "prevenez", "embrasse", "moi", "ping", "notify", "let", "call", "email", "send", "copy", "cc", "envoie", "envoyez", "pense", "pensez", "note"];
    // Un mot d'urgence à la fin du morceau, ou dans un groupe court.
    if b > a && URGENCE.contains(&t.p(b - 1)) || (a..b).any(|k| matches!(t.p(k), "asap" | "stp" | "svp" | "pls" | "plz" | "thx")) {
        return false;
    }
    let apres_lien = |k: usize| k == a || matches!(t.p(k - 1), "et" | "and" | "," | ";" | ":" | "(" | "." | "-" | "–" | "puis" | "then" | "also" | "aussi");
    // Un ordre à quelqu'un (« rappelle-moi », « dis-leur ») n'est jamais une information (contrôle 10, 01/12).
    let ordre = |k: usize| t.mot(k) && ["-moi", "-lui", "-leur", "-nous", "-toi", "-le", "-les", "-en"].iter().any(|f| t.p(k).ends_with(f)) && !t.maj(k);
    if (a..b).any(ordre) {
        return false;
    }
    if (a..b).any(|k| t.p(k) == "me" && !matches!(t.p(k + 1), "suis" | "semble") || A_PIOUPIOU.contains(&t.p(k)) && apres_lien(k) || t.p(k) == "part" && k > a && matches!(t.p(k - 1), "ma" | "notre")) {
        return false;
    }
    (a..b).all(|k| !(strict && PAS_OBJET.contains(&t.p(k)))) && (a..b).all(|k| !(ORDRES.contains(&t.p(k)) && (k == a || matches!(t.p(k), "tu" | "toi" | "te" | "t'" | "you" | "your" | "please" | "stp" | "svp" | "pioupiou") || matches!(t.p(k - 1), "," | "et" | "and" | ";" | "." | ":"))))
}

/// Le rang d'une date écrite en lettres (année, mois, jour ; année 0 si elle manque). Les dates en chiffres,
/// où le jour et le mois peuvent s'échanger : rien.
pub fn rang_date(s: &str) -> Option<(u32, usize, u32)> {
    const FR: [&str; 12] = ["janvier", "fevrier", "mars", "avril", "mai", "juin", "juillet", "aout", "septembre", "octobre", "novembre", "decembre"];
    const EN: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
    let p = crate::assistant::lecteur_texte::plat(s);
    let mots: Vec<&str> = p.split(|c: char| !c.is_alphanumeric()).filter(|m| !m.is_empty()).collect();
    let mois = mots.iter().find_map(|m| FR.iter().position(|x| x == m).or_else(|| (m.len() >= 3).then(|| EN.iter().position(|x| m.starts_with(x))).flatten()).filter(|_| MOIS.contains(m)))? + 1;
    let nombres: Vec<u32> = mots.iter().filter_map(|m| m.chars().take_while(char::is_ascii_digit).collect::<String>().parse().ok()).collect();
    let annee = nombres.iter().copied().find(|n| *n >= 1900).unwrap_or(0);
    let jour = nombres.iter().copied().find(|n| *n <= 31)?;
    Some((annee, mois, jour))
}

fn entier(s: &str, f: impl Fn(&Texte) -> Vec<usize>) -> bool {
    let j = crate::assistant::lecteur_texte::jetons(s);
    !j.is_empty() && f(&Texte::nouveau(s, &j)).contains(&j.len())
}

pub fn est_date(s: &str) -> bool {
    let s = s.strip_prefix("le ").unwrap_or(s);
    entier(s, |t| date(t, 0))
}

pub fn est_heure(s: &str) -> bool {
    entier(s, |t| heure(t, 0))
}

pub fn est_montant(s: &str) -> bool {
    entier(s, |t| montant(t, 0))
}

/// Tout le texte est une date, une heure, un montant, une référence ou une adresse.
pub fn valeur_seule(s: &str) -> bool {
    let j = crate::assistant::lecteur_texte::jetons(s);
    let t = Texte::nouveau(s, &j);
    let Some(d) = (0..j.len()).find(|&k| !matches!(t.p(k), "le" | "la" | "du" | "a" | "on" | "at" | "the" | "de" | "en" | "in")) else { return true };
    let seule = [date(&t, d), depuis(&t, d), heure(&t, d), montant(&t, d), reference(&t, d), adresse(&t, d)].into_iter().flatten().any(|f| f == j.len());
    seule || (JOURS.contains(&t.p(d)) && j.len() == d + 1) || date(&t, d).into_iter().any(|f| heure(&t, f).contains(&j.len()) || matches!(t.p(f), "a" | "at" | ",") && heure(&t, f + 1).contains(&j.len()))
}

/// Où peut finir une valeur de ce genre commencée en `i`, et ce que ça coûte.
pub fn fins(t: &Texte, g: Genre, i: usize) -> Vec<(usize, f32)> {
    let n = t.j.len();
    // Une valeur ne commence pas par un signe (« Je demande : un échange »).
    if i >= n || matches!(t.p(i), ":" | "," | "." | ";" | "-" | "–") {
        return vec![];
    }
    let sure = |v: Vec<usize>| v.into_iter().map(|f| (f, 0.0)).collect::<Vec<_>>();
    match g {
        Genre::Date => sure(date(t, i)),
        Genre::Depuis => sure(depuis(t, i)),
        Genre::Heure => sure(heure(t, i)),
        Genre::Montant => sure(montant(t, i)),
        Genre::Ref => sure(reference(t, i)),
        Genre::RefLibre => {
            // D'un seul tenant, avec un chiffre.
            let mut k = i + 1;
            while k < n && t.j[k].debut == t.j[k - 1].fin && !t.fin[k - 1] && !(matches!(t.p(k), "." | "," | ";" | "!" | "?" | ")") && (k + 1 >= n || t.j[k + 1].debut > t.j[k].fin)) {
                k += 1;
            }
            let b = t.brut(i, k);
            if b.chars().any(|c| c.is_ascii_digit()) && date(t, i).is_empty() && k - i <= 8 { vec![(k, 0.0)] } else { vec![] }
        }
        Genre::Nom => sure(nom(t, i)),
        Genre::Proche => {
            let mut v = nom(t, i);
            if matches!(t.p(i), "mon" | "ma" | "my" | "notre" | "our") && (PARENTE.contains(&t.p(i + 1))) {
                v.extend(nom(t, i + 2));
                if t.p(i + 2) == "," {
                    v.extend(nom(t, i + 3));
                }
            }
            sure(v)
        }
        Genre::Noms => sure(noms(t, i)),
        Genre::Org => sure(organisme(t, i)),
        Genre::Adresse => sure(adresse(t, i)),
        Genre::Ville => sure(ville(t, i)),
        Genre::ObjetRef => {
            let mut k = i + 1;
            if !["commande", "facture", "reservation", "billet", "colis", "dossier", "contrat", "order", "invoice", "booking", "parcel", "ticket"].contains(&t.p(i)) {
                return vec![];
            }
            if matches!(t.p(k), "n" | "no" | "numero" | "number") {
                k += 1;
            }
            if matches!(t.p(k), "°" | "." | "#") {
                k += 1;
            }
            sure(reference(t, k))
        }
        Genre::Qui => {
            let mut v = nom(t, i);
            v.extend(organisme(t, i));
            v.sort_unstable();
            v.dedup();
            sure(v)
        }
        Genre::Mois => if MOIS.contains(&t.p(i)) && t.nombre(i + 1).is_some_and(|n| (1900..=2100).contains(&n)) && t.p(i + 1).len() == 4 { vec![(i + 2, 0.0)] } else { vec![] },
        Genre::Duree => if (t.j[i].sorte == Nature::Nombre || matches!(t.p(i), "un" | "une" | "deux" | "trois" | "quatre" | "cinq" | "sept" | "dix" | "quinze" | "trente" | "five" | "seven" | "ten" | "fifteen" | "thirty" | "six" | "huit" | "one" | "two" | "three" | "four" | "eight")) && matches!(t.p(i + 1), "mois" | "semaine" | "semaines" | "jour" | "jours" | "month" | "months" | "week" | "weeks" | "day" | "days") { vec![(i + 2, 0.0)] } else { vec![] },
        Genre::Permis => if t.p(i) == "permis" && matches!(t.p(i + 1), "b" | "a" | "c" | "d" | "be" | "ce" | "am" | "a1" | "a2") { vec![(i + 2, 0.0)] } else { vec![] },
        Genre::Courriel => if t.j[i].sorte == Nature::Courriel { vec![(i + 1, 0.0)] } else { vec![] },
        Genre::Tel => {
            let mut k = i;
            while k < n && (t.j[k].sorte == Nature::Nombre || matches!(t.p(k), "+" | "." | "-") && k + 1 < n && t.j[k + 1].sorte == Nature::Nombre) {
                k += 1;
                if t.fin[k - 1] && t.p(k - 1) != "." {
                    break;
                }
            }
            let chiffres = t.brut(i, k).chars().filter(char::is_ascii_digit).count();
            if (9..=13).contains(&chiffres) { vec![(k, 0.0)] } else { vec![] }
        }
        Genre::Experience | Genre::Diplome => {
            // Jusqu'à la virgule, commencé par une durée ou par un diplôme connu.
            const DIPLOMES: &[&str] = &["cap", "bep", "bac", "baccalaureat", "bts", "dut", "but", "licence", "master", "doctorat", "bafa", "diplome", "certificat", "titre", "mba", "bachelor", "degree", "diploma", "gcse", "a-levels", "nvq", "phd", "bsc", "ba", "msc"];
            let duree = matches!(t.p(i + 1), "ans" | "an" | "annees" | "mois" | "years" | "year" | "months") && t.j[i].sorte == Nature::Nombre;
            let diplome = DIPLOMES.contains(&t.p(i).trim_end_matches('\''));
            if if g == Genre::Experience { duree } else { diplome } { fins(t, Genre::Texte, i).into_iter().take(1).map(|(f, c)| (f, c * 0.2)).collect() } else { vec![] }
        }
        Genre::Probleme => {
            let f = t.fin_phrase(i);
            let p = format!("{} ", crate::assistant::lecteur_texte::plat(t.brut(i, f)));
            if super::lectures::PROBLEME.iter().any(|x| p.starts_with(x)) { fins(t, Genre::Texte, i) } else { vec![] }
        }
        Genre::LieuDit => {
            let p = format!("{} ", crate::assistant::lecteur_texte::plat(t.brut(i, (i + 3).min(n))).replace(',', " "));
            if super::lectures::LIEUX.iter().any(|x| p.starts_with(&format!("{x} "))) { fins(t, Genre::Lieu, i) } else { vec![] }
        }
        Genre::Objet | Genre::Lieu | Genre::Poste => {
            let max = match g {
                Genre::Objet => 10,
                Genre::Poste => 6,
                _ => 7,
            };
            let mut v = Vec::new();
            let mut k = i;
            while k < n && k < i + max && !t.signe(k) && libre(t, k, k + 1, true) {
                // Un métier n'a pas de nom propre : « au cabinet Sourire Plus » est un employeur.
                if g == Genre::Poste && (PAS_POSTE.contains(&t.p(k)) || k > i && (t.maj(k) || matches!(t.p(k), "au" | "cabinet" | "societe" | "entreprise" | "company" | "firm"))) {
                    break;
                }
                // Un nombre dans un groupe de mots : seulement « salle 3 », « room 4 ».
                let nombre = !t.mot(k);
                if nombre && !(k > i && (matches!(t.p(k - 1), "salle" | "room" | "bureau" | "batiment" | "building" | "etage" | "floor" | "hall" | "quai"))) {
                    break;
                }
                if JOURS.contains(&t.p(k)) {
                    break;
                }
                if MOIS.contains(&t.p(k)) && (t.nombre(k + 1).is_some() || k > i && t.nombre(k - 1).is_some()) {
                    break;
                }
                k += 1;
                let dernier = t.p(k - 1);
                let article = matches!(dernier, "de" | "du" | "des" | "d'" | "la" | "le" | "les" | "l'" | "un" | "une" | "a" | "au" | "aux" | "en" | "mon" | "ma" | "mes" | "notre" | "the" | "of" | "for" | "my" | "our" | "an" | "in" | "at" | "to" | "with" | "pour" | "par" | "sur" | "avec" | "dans" | "from" | "on" | "by" | "this" | "ce" | "cette" | "votre" | "your");
                if !article {
                    v.push((k, 1.0 * (k - i) as f32));
                }
                if t.fin[k - 1] {
                    break;
                }
            }
            v
        }
        Genre::Texte => {
            let f = t.fin_phrase(i);
            let mut v = Vec::new();
            for k in i + 1..=f {
                let bord = k == f || (t.signe(k) && matches!(t.p(k), "," | "(" | ")" | ":" | "–" | "-"));
                if bord && libre(t, i, k, false) && t.mot(k - 1) | !t.signe(k - 1) | matches!(t.p(k - 1), "€" | "$" | "£" | "%" | ")") {
                    v.push((k, (k - i) as f32));
                    if v.len() > 2 {
                        break;
                    }
                }
                if k < f && t.p(k) == ":" {
                    break;
                }
            }
            // Une seule virgule au plus à l'intérieur : sinon trop ambigu.
            v.truncate(2);
            v
        }
        Genre::Phrase | Genre::Liste => {
            let f = t.fin_phrase(i);
            // « , s'il te plaît », « , merci » ne fait pas partie du texte.
            let f = (i + 1..f).find(|&k| t.p(k) == "," && (t.p(k + 1) == "s'" && t.p(k + 2) == "il" && matches!(t.p(k + 3), "te" | "vous") || matches!(t.p(k + 1), "merci" | "please" | "thanks" | "stp" | "svp"))).unwrap_or(f);
            let mut v = Vec::new();
            let mut f = f;
            loop {
                if f > i && libre(t, i, f, false) && (i..f).all(|k| t.p(k) != ":") && f - i <= 60 {
                    v.push((f, (f - i) as f32));
                } else {
                    break;
                }
                // Une liste peut être séparée par des « ; ».
                if g != Genre::Liste || t.p(f) != ";" {
                    break;
                }
                f = t.fin_phrase(f + 1);
            }
            v
        }
    }
}

/// Une lecture : jusqu'où elle va, son coût, et ses rôles (rôle, début, fin ; 0,0 pour un drapeau).
#[derive(Clone, Debug)]
pub struct Lecture {
    pub fin: usize,
    pub cout: f32,
    pub roles: Vec<(String, usize, usize)>,
}

/// La demande avec une tête à une place quelconque : les meilleures lectures entières, avec la tête
/// utilisée (début, fin).
pub fn avec_tete(t: &Texte, tetes: &[Vec<El>], suites: &[Vec<El>], debut: usize) -> Vec<(Lecture, usize, usize)> {
    let n = t.j.len();
    let sans = lectures(t, suites, debut);
    let mut m: Vec<Vec<(Lecture, usize, usize)>> = vec![Vec::new(); n + 1];
    for i in (debut..n).rev() {
        let mut v: Vec<(Lecture, usize, usize)> = Vec::new();
        let place = i == debut || t.fin[i - 1] || matches!(t.p(i - 1), "," | "-" | "–" | "alors" | "donc");
        if place {
            for p in tetes {
                for a in apparier(t, p, i) {
                    if a.fin <= i {
                        continue;
                    }
                    for s in &sans[a.fin] {
                        let mut roles = a.roles.clone();
                        roles.extend(s.roles.iter().cloned());
                        v.push((Lecture { fin: n, cout: a.cout + s.cout, roles }, i, a.fin));
                    }
                }
            }
        }
        if matches!(t.p(i), "," | "." | ";" | "!" | "(" | ")" | "-" | "–") {
            v.extend(m[i + 1].iter().map(|(l, a, b)| (Lecture { cout: l.cout + 0.05, ..l.clone() }, *a, *b)));
        }
        for p in suites {
            for a in apparier(t, p, i) {
                if a.fin <= i {
                    continue;
                }
                for (s, x, y) in &m[a.fin] {
                    let mut roles = a.roles.clone();
                    roles.extend(s.roles.iter().cloned());
                    v.push((Lecture { fin: n, cout: a.cout + s.cout + 1.0, roles }, *x, *y));
                }
            }
        }
        if i == debut {
            // Un rôle simple donné deux fois : une lecture sans ce doublon, s'il y en a une, est meilleure.
            for l in &mut v {
                let r = &l.0.roles;
                l.0.cout += 0.5 * (0..r.len()).filter(|&k| !super::lectures::EN_LISTE.contains(&r[k].0.as_str()) && r[..k].iter().any(|x| x.0 == r[k].0)).count() as f32;
            }
        }
        v.sort_by(|a, b| a.0.cout.total_cmp(&b.0.cout));
        let mut vus: Vec<Vec<(String, usize, usize)>> = Vec::new();
        v.retain(|l| vus.len() < 8 && !vus.contains(&l.0.roles) && { vus.push(l.0.roles.clone()); true });
        m[i] = v;
    }
    std::mem::take(&mut m[debut])
}

/// Toutes les façons de lire la forme à partir de `i`.
pub fn apparier(t: &Texte, p: &[El], i: usize) -> Vec<Lecture> {
    let Some(e) = p.first() else { return vec![Lecture { fin: i, cout: 0.0, roles: vec![] }] };
    let mut v = Vec::new();
    match e {
        El::Mot(mots, facultatif) => {
            if i < t.j.len() && mots.iter().any(|m| m == t.p(i) || m == "oparen" && t.p(i) == "(" || m == "cparen" && t.p(i) == ")") {
                v.extend(apparier(t, &p[1..], i + 1));
            }
            if *facultatif {
                v.extend(apparier(t, &p[1..], i));
            }
        }
        El::Groupe(branches, facultatif) => {
            for b in branches {
                for a in apparier(t, b, i) {
                    for mut l in apparier(t, &p[1..], a.fin) {
                        l.cout += a.cout;
                        let mut roles = a.roles.clone();
                        roles.append(&mut l.roles);
                        l.roles = roles;
                        v.push(l);
                    }
                }
            }
            if *facultatif {
                v.extend(apparier(t, &p[1..], i));
            }
            if v.len() > 1 {
                let mut vus: Vec<(usize, Vec<(String, usize, usize)>)> = Vec::new();
                v.retain(|l: &Lecture| {
                    let k = (l.fin, l.roles.clone());
                    !vus.contains(&k) && {
                        vus.push(k);
                        true
                    }
                });
            }
        }
        El::Drapeau(r) => {
            for mut l in apparier(t, &p[1..], i) {
                l.roles.insert(0, (r.clone(), 0, 0));
                v.push(l);
            }
        }
        El::Case(r, g) => {
            for (f, c) in fins(t, *g, i) {
                for mut l in apparier(t, &p[1..], f) {
                    l.cout += c;
                    l.roles.insert(0, (r.clone(), i, f));
                    v.push(l);
                }
            }
        }
    }
    v
}

pub fn trier(v: &mut Vec<Lecture>) {
    v.sort_by(|a, b| a.cout.total_cmp(&b.cout));
    let mut vus: Vec<Vec<(String, usize, usize)>> = Vec::new();
    v.retain(|l| {
        if vus.len() >= 8 || vus.contains(&l.roles) {
            return false;
        }
        vus.push(l.roles.clone());
        true
    });
}

/// Pour chaque place, les meilleures lectures de tout le reste de la demande.
pub fn lectures(t: &Texte, suites: &[Vec<El>], debut: usize) -> Vec<Vec<Lecture>> {
    let n = t.j.len();
    let mut m: Vec<Vec<Lecture>> = vec![Vec::new(); n + 1];
    m[n] = vec![Lecture { fin: n, cout: 0.0, roles: vec![] }];
    for i in (debut..n).rev() {
        let mut v: Vec<Lecture> = Vec::new();
        let lien = match t.p(i) {
            "," | "." | ";" | "!" | "?" | "(" | ")" | "-" | "–" | ":" => Some(0.05),
            "et" | "and" => Some(0.2),
            _ => None,
        };
        if let Some(c) = lien {
            v.extend(m[i + 1].iter().map(|l| Lecture { cout: l.cout + c, ..l.clone() }));
        }
        for p in suites {
            for a in apparier(t, p, i) {
                if a.fin <= i {
                    continue;
                }
                for s in &m[a.fin] {
                    let mut roles = a.roles.clone();
                    roles.extend(s.roles.iter().cloned());
                    v.push(Lecture { fin: s.fin, cout: a.cout + s.cout + 1.0, roles });
                }
            }
        }
        trier(&mut v);
        m[i] = v;
    }
    m
}

pub fn memes_roles(t: &Texte, a: &Lecture, b: &Lecture) -> bool {
    let cle = |l: &Lecture| {
        let mut v: Vec<(String, String)> = l.roles.iter().map(|(r, x, y)| (r.clone(), t.brut(*x, *y).to_string())).collect();
        v.sort();
        v
    };
    cle(a) == cle(b)
}
