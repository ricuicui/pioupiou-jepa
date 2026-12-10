// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Les fautes de frappe dans une demande, en français et en anglais (01/12, demande de Tony) :
//! « opne a new tab », « la favture », « thevolume ».
//!
//! - Le JEPA lit d'abord la demande telle quelle. La demande corrigée n'est lue qu'ensuite (`appels.rs`, `traiter`).
//! - Seuls les mots des tâches de Pioupiou ([`crate::jeu::ACTIONS`]) sont remis : un mot inconnu, à une faute d'un
//!   seul d'entre eux. Un mot qui existe, un nom propre, un nombre, une adresse ne changent jamais.
//! - Seulement la consigne : rien après « : », un retour à la ligne ou des guillemets.

use crate::assistant::orthographe::{Table, sans_accent, table};
use std::collections::HashMap;
use std::sync::OnceLock;

/// Un mot vu moins de fois que cela est peut-être une faute.
const CONNU: u32 = 12;
/// Deux mots collés se suivent souvent.
const PAIRE: u32 = 400;
/// Avance (log) du premier choix sur le deuxième.
const MARGE: f64 = 1.5;
/// Des mots justes, trop rares dans les tables.
const VRAIS: &[&str] = &["echu", "echue", "echus", "echues"];
const MOTS_MAX: usize = 60;

/// Les mots des tâches d'une langue : sans accents → les formes écrites et leur nombre.
struct Vocabulaire(HashMap<String, Vec<(String, u32)>>);

fn vocabulaire(en: bool) -> &'static Vocabulaire {
    static FR: OnceLock<Vocabulaire> = OnceLock::new();
    static EN: OnceLock<Vocabulaire> = OnceLock::new();
    (if en { &EN } else { &FR }).get_or_init(|| {
        let mut v: HashMap<String, Vec<(String, u32)>> = HashMap::new();
        for a in crate::jeu::ACTIONS {
            // Le dernier gabarit de chaque langue est réservé au test : ses mots sont connus, jamais remis.
            let gabarits = if en { a.en } else { a.fr };
            for (n, g) in gabarits.iter().enumerate() {
                let poids = u32::from(n + 1 < gabarits.len());
                let mut dans_case = false;
                let sans_cases: String = g.chars().map(|c| { if c == '{' { dans_case = true; } let r = if dans_case { ' ' } else { c }; if c == '}' { dans_case = false; } r }).collect();
                for m in sans_cases.to_lowercase().split(|c: char| !c.is_alphabetic()).filter(|m| m.chars().count() >= 2) {
                    let l = v.entry(sans_accent(m)).or_default();
                    match l.iter_mut().find(|x| x.0 == m) {
                        Some(x) => x.1 += poids,
                        None => l.push((m.to_string(), poids)),
                    }
                }
            }
        }
        Vocabulaire(v)
    })
}

impl Vocabulaire {
    fn connait(&self, plat: &str) -> bool {
        self.0.contains_key(plat)
    }
    /// La forme la plus fréquente de ce mot sans accents.
    fn forme(&self, plat: &str) -> Option<&str> {
        self.0.get(plat)?.iter().filter(|x| x.1 > 0).max_by_key(|x| x.1).map(|x| x.0.as_str())
    }
}

/// Deux touches voisines (claviers français et anglais).
fn voisines(a: char, b: char) -> bool {
    ["azertyuiop", "qsdfghjklm", "wxcvbn", "qwertyuiop", "asdfghjkl", "zxcvbnm"].iter().any(|l| match (l.find(a), l.find(b)) {
        (Some(i), Some(j)) => i.abs_diff(j) == 1,
        _ => false,
    })
}

/// Les deux mots diffèrent d'une seule faute : lettre oubliée, en trop, changée, ou deux voisines échangées.
fn une_faute(a: &[char], b: &[char]) -> bool {
    let debut = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let (a, b) = (&a[debut..], &b[debut..]);
    let fin = a.iter().rev().zip(b.iter().rev()).take_while(|(x, y)| x == y).count();
    let (a, b) = (&a[..a.len() - fin], &b[..b.len() - fin]);
    // Une lettre changée : seulement par sa voisine de clavier, jamais la première du mot.
    (a.len() == 1 && b.len() == 1 && debut > 0 && voisines(a[0], b[0])) || matches!((a.len(), b.len()), (1, 0) | (0, 1)) || a.len() == 2 && b.len() == 2 && a[0] == b[1] && a[1] == b[0]
}

/// Le même mot au pluriel ou au singulier : pas une faute (« socials »).
fn nombre(a: &str, b: &str) -> bool {
    a.strip_suffix(['s', 'x', 'e']) == Some(b) && !a.ends_with("ss") || b.strip_suffix(['s', 'x', 'e']) == Some(a)
}

/// Un mot de la consigne et sa place.
struct Mot<'a> {
    debut: usize,
    texte: &'a str,
    bas: String,
    plat: String,
}

fn mots(consigne: &str) -> Vec<Mot<'_>> {
    let mut v = Vec::new();
    let mut debut = None;
    for (i, c) in consigne.char_indices().chain([(consigne.len(), ' ')]) {
        match (c.is_alphabetic(), debut) {
            (true, None) => debut = Some(i),
            (false, Some(d)) => {
                let t = &consigne[d..i];
                let bas = t.to_lowercase();
                v.push(Mot { debut: d, texte: t, plat: sans_accent(&bas), bas });
                debut = None;
            }
            _ => {}
        }
    }
    v
}

/// Ce mot peut-il être une faute de frappe ? Ni nom propre, ni sigle, ni morceau d'adresse ou de référence.
fn a_voir(consigne: &str, m: &Mot, i: usize, tout_majuscule: bool) -> bool {
    let n = m.texte.chars().count();
    if n < 4 || n > 18 {
        return false;
    }
    let majuscule = m.texte.chars().next().is_some_and(char::is_uppercase);
    if !tout_majuscule && (majuscule && i > 0 || m.texte.chars().skip(1).any(char::is_uppercase)) {
        return false;
    }
    let avant = consigne[..m.debut].chars().next_back();
    let apres: Vec<char> = consigne[m.debut + m.texte.len()..].chars().take(2).collect();
    let colle = |c: Option<char>| c.is_some_and(|c| c.is_ascii_digit() || matches!(c, '@' | '/' | '_' | '#' | '.' | '\\' | '-'));
    !colle(avant) && !(apres.first() == Some(&'.') && apres.get(1).is_some_and(|c| c.is_alphanumeric())) && !apres.first().is_some_and(|c| c.is_ascii_digit() || matches!(c, '@' | '/' | '_' | '\\' | '-' | '\'' | '’'))
}

/// La demande corrigée ; `None` si rien n'est à corriger, ou au moindre doute sur un mot.
pub fn corriger(demande: &str) -> Option<String> {
    let fin = demande.find([':', '\n', '«', '"', '“', '`']).unwrap_or(demande.len());
    let consigne = &demande[..fin];
    let ms = mots(consigne);
    if ms.is_empty() || ms.len() > MOTS_MAX {
        return None;
    }
    let (vf, ve) = (vocabulaire(false), vocabulaire(true));
    // La langue : celle des mots reconnus (une demande mal tapée en a encore).
    let (nf, ne) = ms.iter().fold((0, 0), |(f, e), m| (f + usize::from(vf.connait(&m.plat)), e + usize::from(ve.connait(&m.plat))));
    let en = ne > nf;
    let v = if en { ve } else { vf };
    let tout_majuscule = consigne.chars().filter(|c| c.is_alphabetic()).count() >= 6 && !consigne.chars().any(char::is_lowercase);
    // Sans les tables : y a-t-il seulement un mot à revoir ?
    let suspects: Vec<(usize, Vec<String>)> = ms
        .iter()
        .enumerate()
        .filter(|(i, m)| a_voir(consigne, m, *i, tout_majuscule) && !VRAIS.contains(&m.plat.as_str()) && !vf.connait(&m.plat) && !ve.connait(&m.plat))
        .filter_map(|(i, m)| {
            let c = candidats(&m.plat, v);
            (!c.is_empty()).then_some((i, c))
        })
        .collect();
    if suspects.is_empty() {
        return None;
    }
    let (t, autre) = (table(en)?, table(!en)?);
    let mut sortie = String::new();
    let mut vu = 0;
    for (i, c) in suspects {
        let m = &ms[i];
        let Some(bon) = choisir(&ms, i, &c, t, autre) else { continue };
        sortie.push_str(&demande[vu..m.debut]);
        let mut lettres = bon.chars();
        match lettres.next() {
            Some(p) if m.texte.starts_with(char::is_uppercase) => sortie.extend(p.to_uppercase().chain(lettres)),
            _ => sortie.push_str(&bon),
        }
        vu = m.debut + m.texte.len();
    }
    if vu == 0 {
        return None;
    }
    sortie.push_str(&demande[vu..]);
    Some(sortie)
}

/// Les mots des tâches à une faute de celui-ci, ou les deux mots collés (« thevolume »).
fn candidats(plat: &str, v: &Vocabulaire) -> Vec<String> {
    let a: Vec<char> = plat.chars().collect();
    let mut r: Vec<String> = v
        .0
        .keys()
        .filter(|k| k.len().abs_diff(plat.len()) <= 1 && k.len() >= 4)
        .filter(|k| !nombre(plat, k) && une_faute(&a, &k.chars().collect::<Vec<_>>()))
        .filter_map(|k| v.forme(k).map(String::from))
        .collect();
    if r.is_empty() && a.len() >= 6 {
        for i in 2..a.len() - 1 {
            let (x, y): (String, String) = (a[..i].iter().collect(), a[i..].iter().collect());
            if let (Some(x), Some(y)) = (v.forme(&x), v.forme(&y)) {
                r.push(format!("{x} {y}"));
            }
        }
    }
    r
}

/// Le bon mot, d'après les mots d'avant et d'après ; `None` si le mot existe ou si deux choix se valent.
fn choisir(ms: &[Mot], i: usize, candidats: &[String], t: &Table, autre: &Table) -> Option<String> {
    let m = &ms[i].bas;
    let avant = if i > 0 { ms[i - 1].bas.as_str() } else { "</s>" };
    let apres = ms.get(i + 1).map_or("</s>", |x| x.bas.as_str());
    let vu = t.compte(m).max(autre.compte(m));
    // Un mot qui existe n'est pas une faute.
    if vu >= CONNU {
        return None;
    }
    let mut notes: Vec<(f64, &String)> = candidats
        .iter()
        .filter_map(|c| {
            let (x, y) = c.split_once(' ').unwrap_or((c, c));
            if x != y && t.paire(x, y) < PAIRE {
                return None;
            }
            let dedans = if x == y { 0.0 } else { t.log_suite(x, y) + 6.0 };
            Some((t.log_suite(avant, x) + t.log_suite(y, apres) + dedans, c))
        })
        .collect();
    notes.sort_by(|a, b| b.0.total_cmp(&a.0));
    match notes.as_slice() {
        [] => None,
        [x] => Some(x.1.clone()),
        [x, y, ..] => (x.0 - y.0 >= MARGE).then(|| x.1.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corrige_la_frappe_seulement() {
        for (d, j) in [
            ("Retrouve la ficeh de Lucas Fontaine", "Retrouve la fiche de Lucas Fontaine"),
            ("Établis la favture pour Inès Haddad", "Établis la facture pour Inès Haddad"),
            ("Take a npte: the paper supplier", "Take a note: the paper supplier"),
            ("New cudtomer: Noah Evans", "New customer: Noah Evans"),
        ] {
            assert_eq!(corriger(d).as_deref(), Some(j), "{d}");
        }
        for d in [
            "Écris un mail à Paul Girard pour le devis", "Write an email to John about the invoice", "va sur lemonde.fr", "Relance M. Debis pour la facture F-118",
            "Résume ce texte : la fichee est perdue", "Traduis « debis »", "Write a Python function that reverses a list", "recette du kouign-amann", "c'est quoi le kéfir",
        ] {
            assert_eq!(corriger(d), None, "{d}");
        }
    }
}
