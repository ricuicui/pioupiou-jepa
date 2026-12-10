// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! L'ancienne lecture des problèmes, adaptée en traits pour l'encodeur du JEPA maths (30/11, lettre `a`,
//! éteinte par défaut) :
//! - `programme_maths` : la fenêtre de mots abstraits autour d'un nombre (nombres → #, prénoms → N, la
//!   chose comptée → O) et la question abstraite ;
//! - `probleme` : les classes de mots (par, prix, temps, reste, plus, moins, fois) ;
//! - `lecteur` : les faits « Tim a 30 de moins que Martha » (à qui, par rapport à qui, pronoms résolus).
//! Rien ne calcule ici et aucune table apprise n'est lue (elles ont vu les réponses de l'apprentissage) :
//! le JEPA apprend seul ce que valent ces traits.

use super::lecture::{h, propre, singulier, valeur, SUR};

const PAS_DES_NOMS: &[&str] = &[
    "if", "when", "there", "the", "a", "an", "each", "every", "how", "what", "yesterday", "today", "last", "this", "in", "on", "at", "after", "before", "then", "now",
    "she", "he", "they", "his", "her", "their", "it", "its", "i", "we", "you", "one", "both", "all", "some", "while", "but", "and", "so", "together", "during", "monday",
    "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday", "january", "february", "march", "april", "may", "june", "july", "august", "september", "october",
    "november", "december", "christmas", "halloween", "easter", "for", "that", "another", "since", "as", "because", "mr", "mrs", "ms", "dr", "miss", "two", "three", "four", "five",
    "six", "seven", "eight", "nine", "ten", "half", "twice", "from", "to", "with", "by", "of", "once", "also", "first", "next", "later", "only", "out", "these", "those", "my", "our",
];
const COMPTENT: &[&str] = &["more", "less", "fewer", "times", "each", "per", "of", "and", "in", "at", "for", "to", "dollars", "dollar", "cents", "percent", "a", "an", "the", "than", "left", "hours", "hour", "minutes", "minute", "days", "day", "weeks", "week", "months", "month", "years", "year"];
const MAJORE: &[&str] = &["more", "older", "taller", "heavier", "longer", "bigger", "larger", "higher", "greater"];
const MINORE: &[&str] = &["less", "fewer", "younger", "shorter", "lighter", "smaller", "lower"];
const PERTES: &[&str] = &["gave", "gives", "give", "lost", "loses", "ate", "eats", "eat", "sold", "sells", "spent", "spends", "used", "uses", "broke", "breaks", "threw", "donated", "donates", "shared", "removed", "left", "returned", "paid", "pays", "died", "dropped"];
const GAINS: &[&str] = &["bought", "buys", "buy", "got", "gets", "found", "finds", "received", "receives", "earned", "earns", "made", "makes", "collected", "collects", "picked", "picks", "added", "adds", "won", "wins", "caught", "catches", "baked", "bakes", "planted", "plants", "saved", "saves"];
const ETATS: &[&str] = &["has", "had", "have", "is", "was", "are", "were", "owns", "weighs", "contains", "holds", "costs", "cost"];
const CLES_Q: &[&str] = &[
    "how", "many", "much", "left", "total", "more", "than", "less", "fewer", "each", "per", "all", "altogether", "together", "now", "remaining", "remain", "were", "did",
    "does", "will", "have", "had", "is", "are", "was", "money", "cost", "spend", "spent", "need", "times", "difference", "both", "in", "take", "it", "first", "start",
    "originally", "begin",
];
const TOTAL: &[&str] = &["both", "together", "combined", "total", "altogether", "all"];

struct Mot { m: String, maj: bool, nombre: bool, phrase: usize, dollar: bool, pct: bool }

fn decouper(q: &str) -> Vec<Mot> {
    let mut r = Vec::new();
    let mut phrase = 0;
    for brut in q.split_whitespace() {
        let m = propre(brut);
        let maj = brut.trim_start_matches(|c: char| !c.is_alphanumeric()).chars().next().is_some_and(char::is_uppercase);
        let nombre = valeur(&m).is_some();
        r.push(Mot { maj, nombre, phrase, dollar: brut.starts_with('$'), pct: brut.trim_end_matches(['.', ',', '?', '!']).ends_with('%'), m });
        if brut.ends_with(['.', '?', '!']) { phrase += 1; }
    }
    r
}

fn nu(m: &str) -> &str { m.trim_end_matches("'s").trim_end_matches("’s") }
fn est_nom(m: &Mot) -> bool { m.maj && !m.nombre && nu(&m.m).chars().all(char::is_alphabetic) && !nu(&m.m).is_empty() && !PAS_DES_NOMS.contains(&nu(&m.m)) }

/// Les mots abstraits : nombres → #, prénoms → N, la chose juste après un nombre ou « many » → O.
fn abstraire(mots: &[Mot]) -> Vec<String> {
    mots.iter().enumerate().map(|(k, w)| {
        if w.nombre { if w.dollar { "$#".into() } else if w.pct { "#%".into() } else { "#".into() } }
        else if est_nom(w) { "N".into() }
        else if k > 0 && (mots[k - 1].nombre || mots[k - 1].m == "many") && w.m.chars().all(char::is_alphabetic) && !COMPTENT.contains(&w.m.as_str()) { "O".into() }
        else { w.m.clone() }
    }).collect()
}

/// Un fait lu autour d'un nombre : sa sorte, à qui, par rapport à qui, et le genre du verbe.
struct Fait { sorte: &'static str, qui: String, de: String, verbe: &'static str }

/// Les traits de plus : par nombre, pour la question, et entre deux nombres (i × n + j).
pub(super) struct Traits { pub(super) nombres: Vec<Vec<u32>>, pub(super) question: Vec<u32>, pub(super) entre: Vec<Vec<String>> }

/// `q` est le texte déjà préparé (le même que l'encodeur).
pub(super) fn traits(q: &str) -> Traits {
    let mots = decouper(q);
    let ab = abstraire(&mots);
    let der = mots.last().map_or(0, |m| m.phrase);
    let pos: Vec<usize> = (0..mots.len()).filter(|&i| mots[i].nombre).collect();
    // La personne de chaque mot : le dernier nom (ou pronom résolu) lu avant lui ; le sujet de la phrase d'abord.
    let mut personne: Vec<String> = Vec::with_capacity(mots.len());
    let mut dernier = String::from("_");
    for m in &mots {
        if est_nom(m) { dernier = nu(&m.m).to_string(); }
        personne.push(dernier.clone());
    }
    let qui_est = |j: usize| -> Option<String> {
        if est_nom(&mots[j]) { Some(nu(&mots[j].m).to_string()) }
        else if matches!(mots[j].m.as_str(), "he" | "she" | "his" | "her" | "him") { Some(if j > 0 { personne[j - 1].clone() } else { "_".into() }) }
        else { None }
    };
    let qui_q: Vec<String> = (0..mots.len()).filter(|&j| mots[j].phrase == der).filter_map(qui_est).collect();
    let total = mots.iter().any(|m| m.phrase == der && TOTAL.contains(&m.m.as_str()));
    let faits: Vec<Fait> = pos.iter().map(|&i| {
        let ph = mots[i].phrase;
        let suite: Vec<usize> = (i + 1..(i + 12).min(mots.len())).take_while(|&j| mots[j].phrase == ph).collect();
        let a = |j: usize| mots[j].m.as_str();
        let comp = suite.iter().take(4).copied().find(|&j| MAJORE.contains(&a(j)) || MINORE.contains(&a(j)));
        let than = suite.iter().copied().find(|&j| a(j) == "than");
        let fois = ["twice", "double", "triple", "thrice"].contains(&a(i)) || suite.first().is_some_and(|&j| a(j) == "times");
        let part = a(i) == "half" || a(i).contains('/') || suite.first().is_some_and(|&j| a(j) == SUR) || i > 0 && a(i - 1) == SUR || mots[i].pct;
        let sorte = if fois { "fois" } else if part { "part" }
            else if let (Some(c), Some(_)) = (comp, than) { if MAJORE.contains(&a(c)) { "plus" } else { "moins" } }
            else if let Some(c) = comp { if MAJORE.contains(&a(c)) { "encore" } else { "deja" } }
            else { "valeur" };
        // Par rapport à qui : la personne après « than », « as » ou « of ».
        let de = if sorte == "valeur" { "_".to_string() } else {
            suite.iter().rposition(|&j| matches!(a(j), "than" | "as" | "of")).and_then(|p| suite[p + 1..].iter().take(4).find_map(|&j| qui_est(j))).unwrap_or_else(|| "_".into())
        };
        // À qui : le premier nom ou pronom de la proposition, avant le nombre ; sinon le dernier nom lu.
        let debut = (0..i).rev().take_while(|&j| mots[j].phrase == ph).last().unwrap_or(i);
        let qui = (debut..i).rev().find_map(qui_est).unwrap_or_else(|| personne[i].clone());
        let verbe = (debut..i).rev().find_map(|j| if PERTES.contains(&a(j)) { Some("perte") } else if GAINS.contains(&a(j)) { Some("gain") } else if ETATS.contains(&a(j)) { Some("etat") } else { None }).unwrap_or("_");
        Fait { sorte, qui, de, verbe }
    }).collect();
    let nombres = pos.iter().enumerate().map(|(k, &i)| {
        let mut f: Vec<String> = Vec::new();
        let m = |d: isize| -> &str { let j = i as isize + d; if j < 0 || j as usize >= ab.len() { "_" } else { &ab[j as usize] } };
        for d in [-3isize, -2, -1, 1, 2, 3] { f.push(format!("A{d}:{}", m(d))); }
        f.push(format!("Ac:{} {} @ {}", m(-2), m(-1), m(1)));
        f.push(format!("Al:{} {} {} @ {} {}", m(-3), m(-2), m(-1), m(1), m(2)));
        f.push(format!("Ad:{} {} {}", m(1), m(2), m(3)));
        for d in -5isize..=5 {
            let j = i as isize + d;
            if d == 0 || j < 0 || j as usize >= mots.len() || mots[j as usize].phrase != mots[i].phrase { continue; }
            if let Some(c) = crate::probleme::indice_du_mot(&mots[j as usize].m) {
                f.push(format!("Ai:{c}:{}", if d < 0 { "av" } else { "ap" }));
                if d.abs() <= 2 { f.push(format!("Ai:{c}:{d}")); }
            }
        }
        let x = &faits[k];
        let qui = if x.qui == "_" { "_" } else if qui_q.contains(&x.qui) { "demande" } else { "autre" };
        let de = if x.de == "_" { "_" } else if qui_q.contains(&x.de) { "demande" } else { "autre" };
        // Le nombre de la référence est-il connu, avant ou après ?
        let lien = if x.de == "_" { "_" } else if faits[..k].iter().any(|y| y.qui == x.de) { "avant" } else if faits[k + 1..].iter().any(|y| y.qui == x.de) { "apres" } else { "inconnu" };
        f.push(format!("F:{}", x.sorte));
        f.push(format!("F:{}|{qui}|{de}|{total}", x.sorte));
        f.push(format!("F:{}|lien:{lien}|{de}", x.sorte));
        f.push(format!("F:v:{}", x.verbe));
        f.push(format!("F:v:{}|{}|{qui}", x.verbe, x.sorte));
        f.push(format!("F:seul:{}", faits.iter().filter(|y| y.qui == x.qui).count().min(4)));
        f.iter().map(|x| h(x)).collect()
    }).collect();
    let aq: Vec<&str> = (0..mots.len()).filter(|&j| mots[j].phrase == der).map(|j| ab[j].as_str()).collect();
    let mut q_f: Vec<String> = aq.windows(2).map(|w| format!("Aq:{}_{}", w[0], w[1])).collect();
    q_f.push(format!("Aqc:{}", aq.iter().filter(|w| CLES_Q.contains(w)).copied().collect::<Vec<_>>().join(" ")));
    for m in mots.iter().filter(|m| m.phrase == der) { if let Some(c) = crate::probleme::indice_du_mot(&m.m) { q_f.push(format!("Aqi:{c}")); } }
    let compte = |s: &str| faits.iter().filter(|x| x.sorte == s).count().min(3);
    for s in ["fois", "part", "plus", "moins", "encore"] { q_f.push(format!("Aqf:{s}:{}", compte(s))); }
    q_f.push(format!("Aqp:{}|{total}", qui_q.len().min(3)));
    let n = pos.len();
    let mut entre = vec![Vec::new(); n * n];
    for i in 0..n { for j in 0..n {
        if i == j { continue; }
        let (x, y) = (&faits[i], &faits[j]);
        let sens = if i < j { "av" } else { "ap" };
        let f = &mut entre[i * n + j];
        f.push(format!("Fm:{}:{}:{sens}", x.sorte, y.sorte));
        f.push(format!("Fq:{}:{sens}", x.qui != "_" && x.qui == y.qui));
        f.push(format!("Fr:{}:{}:{}{sens}", x.de != "_" && x.de == y.qui, x.sorte, y.sorte));
        f.push(format!("Fr2:{}:{}:{}", y.de != "_" && y.de == x.qui, x.sorte, y.sorte));
        f.push(format!("Fv:{}:{}:{sens}", x.verbe, y.verbe));
        f.push(format!("Fo:{}", singulier(mots.get(pos[i] + 1).map_or("_", |m| m.m.as_str())) == singulier(mots.get(pos[j] + 1).map_or("_", |m| m.m.as_str()))));
        f.push(format!("Ft:{total}:{}:{}", x.sorte, y.sorte));
    } }
    Traits { nombres, question: q_f.iter().map(|x| h(x)).collect(), entre }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fait(q: &str, k: usize) -> (String, String, String, String) {
        // On relit les faits par les traits : la clé complète dit la sorte, à qui et par rapport à qui.
        let t = traits(q);
        for s in ["valeur", "fois", "part", "plus", "moins", "encore", "deja"] { for a in ["_", "demande", "autre"] { for b in ["_", "demande", "autre"] { for c in [true, false] {
            if t.nombres[k].contains(&h(&format!("F:{s}|{a}|{b}|{c}"))) { return (s.into(), a.into(), b.into(), c.to_string()); }
        } } } }
        Default::default()
    }

    #[test]
    fn l_ancienne_lecture_dit_qui_a_quoi() {
        let q = "David did 44 push-ups. David did 9 more push-ups than Zachary. How many push-ups did Zachary do?";
        assert_eq!(fait(q, 0), ("valeur".into(), "autre".into(), "_".into(), "false".into()));
        assert_eq!(fait(q, 1), ("plus".into(), "autre".into(), "demande".into(), "false".into()));
        let q = "Amir eats 5 cookies. Cody eats three times as many cookies as Amir. How many cookies do they eat together?";
        let x = fait(q, 1);
        assert_eq!((x.0.as_str(), x.3.as_str()), ("fois", "true"));
    }

    #[test]
    fn deux_prenoms_donnent_les_memes_formes() {
        assert_eq!(traits("Tom has 3 apples. How many apples does Tom have?").nombres, traits("Ann has 3 apples. How many apples does Ann have?").nombres);
    }
}
