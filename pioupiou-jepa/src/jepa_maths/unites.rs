// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Vérificateur d'unités (trace/examples/verif_unites.rs de la session « mathématique ») : un prix
//! multiplié par un prix, de l'argent ajouté à des heures, une réponse en heures quand la question
//! demande de l'argent… sont refusés.

use super::lecture::{lire, propre, valeur, zero_devant};

#[derive(Clone, Copy, PartialEq, Debug)]
enum U { Argent, Temps, Pct, Autre, Inconnue }
const TEMPS_V: &[&str] = &["second", "seconds", "minute", "minutes", "hour", "hours", "day", "days", "week", "weeks", "month", "months", "year", "years"];
const OUTILS_V: &[&str] = &["of", "the", "a", "an", "more", "less", "fewer", "times", "per", "each", "and", "to", "in", "on", "for", "as", "than", "extra", "other", "additional"];

fn unites_v(q: &str) -> Vec<U> {
    let q = zero_devant(q);
    let mots: Vec<(String, bool, bool)> = q.split_whitespace().map(|b| (propre(b), b.starts_with('$'), b.trim_end_matches(['.', ',', '?', '!']).ends_with('%'))).collect();
    let mut r = Vec::new();
    for i in 0..mots.len() {
        if valeur(&mots[i].0).is_none() { continue; }
        let suite: Vec<&str> = (i + 1..(i + 5).min(mots.len())).map(|j| mots[j].0.as_str()).collect();
        let u = if mots[i].1 || suite.first().is_some_and(|w| *w == "dollars" || *w == "dollar" || *w == "cents") { U::Argent }
            else if mots[i].2 || suite.first().is_some_and(|w| *w == "percent") { U::Pct }
            else if let Some(w) = suite.iter().find(|w| !OUTILS_V.contains(w) && valeur(w).is_none()) { if TEMPS_V.contains(w) { U::Temps } else { U::Autre } }
            else { U::Inconnue };
        r.push(u);
    }
    r
}

/// La question : la dernière phrase qui la pose, en minuscules, coupée par le découpeur commun (il ne coupe
/// pas « 2.5 » ni « $3.50 », que `rsplit('.')` coupait).
pub(super) fn question(q: &str) -> String {
    crate::resumeur::phrases_du_texte(q).into_iter().rev().find(|s| s.contains('?')).unwrap_or_else(|| q.to_string()).to_lowercase()
}

fn demande_v(q: &str) -> U {
    let der = question(q);
    if ["how much money", "how many dollars", "how much did", "how much does", "how much will", "cost", "spend", "spent", "earn", "pay", "profit", "save", "how much change"].iter().any(|m| der.contains(m)) && !der.contains("how many") { return U::Argent; }
    if ["how many hours", "how many minutes", "how many days", "how many weeks", "how many years", "how many seconds", "how long"].iter().any(|m| der.contains(m)) { return U::Temps; }
    U::Inconnue
}

fn relire_v(det: &str, un: &[U]) -> Option<U> {
    let mut res: Vec<U> = Vec::new();
    let u_de = |s: &str, res: &[U]| -> U {
        let (sorte, i) = s.split_at(1);
        let i: usize = i.parse().unwrap_or(usize::MAX);
        match sorte { "n" => un.get(i).copied().unwrap_or(U::Inconnue), "r" => res.get(i).copied().unwrap_or(U::Inconnue), _ => U::Inconnue }
    };
    for e in det.split_whitespace() {
        let o = e.chars().next()?;
        let (a, b) = e[o.len_utf8()..].split_once(':')?;
        let (ua, ub) = (u_de(a, &res), u_de(b, &res));
        let connu = |u: U| u != U::Inconnue && u != U::Autre;
        let r = match o {
            '+' | '-' => {
                if (connu(ua) || connu(ub)) && ua != ub && ua != U::Inconnue && ub != U::Inconnue && ua != U::Pct && ub != U::Pct { return None; }
                if ua == U::Inconnue { ub } else { ua }
            }
            '*' => {
                if ua == U::Argent && ub == U::Argent { return None; }
                if ua == U::Argent || ub == U::Argent { U::Argent } else { U::Inconnue }
            }
            _ => if ua == U::Argent && ub != U::Argent { U::Argent } else { U::Inconnue },
        };
        res.push(r);
    }
    res.last().copied()
}

/// Le calcul tient-il debout avec les unités de l'énoncé ?
pub fn unites_coherentes(q: &str, calcul: &str) -> bool {
    let un = unites_v(q);
    if un.len() != lire(q).0.len() { return false; }
    match relire_v(calcul, &un) {
        None => false,
        Some(u) => { let dq = demande_v(q); dq == U::Inconnue || u == U::Inconnue || u == dq }
    }
}

/// Garde du 29/11 (accord de Tony) : un nombre de l'énoncé qui sert deux fois dans le calcul n'est
/// accepté que si la question demande un total (« both », « together », « combined »…). Sinon le JEPA
/// maths se tait : « 16 bonbons dans 2 sacs » donnait 16 ÷ 2 ÷ 2, « 9 de plus que Zachary » 9 + 44 + 44.
/// Mesure (examples/jepa_maths_garde_reemploi.rs), sûreté ≥ 0,8 : SVAMP 2/2 → 2/0, test GSM8K 4/0 → 4/0 ;
/// aucune juste perdue de 0,6 à 0,85.
pub fn reemploi_justifie(q: &str, calcul: &str) -> bool {
    let n: Vec<&str> = calcul.split(|c: char| c == ':' || c == ' ' || "+-*/⌈⌊%CPGL".contains(c)).filter(|x| x.starts_with('n')).collect();
    let reemploi = n.iter().enumerate().any(|(i, a)| n[..i].contains(a));
    if !reemploi { return true; }
    let der = question(q);
    ["both", "together", "combined", "in all", "altogether", "total"].iter().any(|m| der.contains(m))
}

#[cfg(test)]
mod tests_question {
    use super::*;

    #[test]
    fn un_nombre_resservi_demande_un_total() {
        // « 2.5 » ne coupe pas la question : « both » reste vu.
        assert!(reemploi_justifie("Tom and Ann walk 3 miles. How many miles do both walk in 2.5 hours?", "*n0:n1 +r0:n0"));
        assert!(!reemploi_justifie("Frank put some pieces of candy equally into 2 bags. If he had 16 pieces of candy. How many pieces of candy are in each bag?", "/n1:n0 /r0:n0"));
        assert!(!reemploi_justifie("David did 44 push-ups. David did 9 more push-ups than Zachary. How many push-ups did Zachary do?", "+n1:n0 +r0:n0"));
        assert!(reemploi_justifie("Cody eats three times as many cookies as Amir eats. If Amir eats 5 cookies, how many cookies do both of them eat together?", "*n1:n0 +r0:n1"));
        assert!(reemploi_justifie("A plane travels 1200 miles in 3 hours. How many hours for 2000 miles?", "/n0:n1 /n2:r0"));
    }

    #[test]
    fn la_question_garde_ses_nombres_a_virgule() {
        // `rsplit('.')` lisait « 5 kilos? » ou « 5 laps take? » et ne voyait plus « how much » ni « how many hours ».
        assert!(matches!(demande_v("Apples are $3.50 a kilo. How much money does Ann pay for 2.5 kilos?"), U::Argent));
        assert!(matches!(demande_v("A lap takes 0.5 hours. How many hours do 2.5 laps take?"), U::Temps));
        assert!(matches!(demande_v("Tom has 3 apples. Ann has 2.5 more. How many apples?"), U::Inconnue));
    }
}
