// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Lecture d'un énoncé (anglais) : les nombres, leurs traits qui gardent l'ordre, l'état de la question,
//! les mots entre deux nombres, les nombres cachés dans les mots, et la solution d'un petit programme.

use super::predicteur::{BITS, CONSTANTES, OPS};
use super::{enc, reglage};

/// Un mot → sa valeur s'il est un nombre (chiffres, fraction, mot).
pub(super) fn valeur(w: &str) -> Option<f64> {
    let c0 = w.chars().next()?;
    if c0.is_ascii_digit() {
        let t = w.replace(',', "");
        if let Ok(v) = t.parse() { return Some(v); }
        if enc('l') { if let Some((a, b)) = t.split_once('/') { let (a, b): (f64, f64) = (a.parse().ok()?, b.parse().ok()?); if b != 0.0 { return Some(a / b); } } }
        return None;
    }
    if enc('l') {
        let t: &[(&str, f64)] = &[("thirteen", 13.), ("fourteen", 14.), ("sixteen", 16.), ("seventeen", 17.), ("eighteen", 18.), ("nineteen", 19.), ("sixty", 60.), ("seventy", 70.), ("eighty", 80.), ("ninety", 90.), ("thousand", 1000.), ("million", 1e6)];
        if let Some(x) = t.iter().find(|(a, _)| *a == w) { return Some(x.1); }
    }
    mot_nombre(w)
}
pub(super) fn mot_nombre(w: &str) -> Option<f64> {
    let t: &[(&str, f64)] = &[("one", 1.), ("two", 2.), ("three", 3.), ("four", 4.), ("five", 5.), ("six", 6.), ("seven", 7.), ("eight", 8.), ("nine", 9.), ("ten", 10.), ("eleven", 11.), ("twelve", 12.), ("fifteen", 15.), ("twenty", 20.), ("thirty", 30.), ("forty", 40.), ("fifty", 50.), ("hundred", 100.), ("half", 0.5), ("twice", 2.), ("double", 2.), ("triple", 3.), ("dozen", 12.)];
    t.iter().find(|(a, _)| *a == w).map(|x| x.1)
}
pub(super) fn h(s: &str) -> u32 {
    let mut x = 0xcbf2_9ce4_8422_2325u64;
    for b in s.bytes() { x = (x ^ b as u64).wrapping_mul(0x0100_0000_01b3); }
    (x % (1u64 << BITS)) as u32
}
/// « $.50 » ou « .5 » → « $0.50 », « 0.5 » (sinon le point est perdu et on lit 50).
pub(super) fn zero_devant(q: &str) -> String {
    let cs: Vec<char> = q.chars().collect();
    let mut r = String::with_capacity(q.len() + 4);
    for (i, &c) in cs.iter().enumerate() {
        if c == '.' && cs.get(i + 1).is_some_and(|x| x.is_ascii_digit()) && (i == 0 || !cs[i - 1].is_ascii_digit()) { r.push('0'); }
        r.push(c);
    }
    if enc('n') { nombres_lus(&r) } else { r }
}
/// Le mot mis entre le haut et le bas d'une fraction (lettre `n`) ; il n'existe nulle part ailleurs.
pub(super) const SUR: &str = "xsur";
/// v21 (n, éteinte par défaut) : les nombres que la lecture perdait ou déformait, réécrits dans le texte.
/// « 5-foot » → « 5 foot », « 200g » → « 200 g », « $25/hour » → « $25 per hour », « forty-five » → « 45 »,
/// « two hundred » → « 200 », « thrice » → « 3 times », « 2 1/2 » → « 2.5 », « 2/5 » et « two-fifths » → « 2 xsur 5 »
/// (les solutions se servent de 2 et de 5, pas de 0,4). Ni les rangs (« 2nd ») ni les heures (« 3:30 »).
fn nombres_lus(q: &str) -> String {
    const DIZAINES: [(&str, u32); 8] = [("twenty", 20), ("thirty", 30), ("forty", 40), ("fifty", 50), ("sixty", 60), ("seventy", 70), ("eighty", 80), ("ninety", 90)];
    const UNITES: [&str; 9] = ["one", "two", "three", "four", "five", "six", "seven", "eight", "nine"];
    const PARTS: [(&str, u32); 15] = [("half", 2), ("halves", 2), ("third", 3), ("thirds", 3), ("fourth", 4), ("fourths", 4), ("quarter", 4), ("quarters", 4), ("fifth", 5), ("fifths", 5), ("sixths", 6), ("sevenths", 7), ("eighths", 8), ("ninths", 9), ("tenths", 10)];
    let unite = |x: &str| UNITES.iter().position(|y| *y == x).map(|k| k as u32 + 1);
    let dizaine = |x: &str| DIZAINES.iter().find(|y| y.0 == x).map(|y| y.1);
    let part = |x: &str| PARTS.iter().find(|y| y.0 == x).map(|y| y.1);
    let entier = |x: &str| !x.is_empty() && x.chars().all(|c| c.is_ascii_digit());
    // Le mot avec son début et sa fin (« ($ », « ., »…) : avant, cœur, après.
    let trois = |b: &str| -> (String, String, String) {
        let Some(d) = b.find(|c: char| c.is_alphanumeric()) else { return (b.to_string(), String::new(), String::new()) };
        let f = b.rfind(|c: char| c.is_alphanumeric()).map_or(b.len(), |k| k + b[k..].chars().next().map_or(1, char::len_utf8));
        (b[..d].to_string(), b[d..f].to_string(), b[f..].to_string())
    };
    // 1. Mot par mot : ce qui est collé.
    let mut m: Vec<String> = Vec::new();
    for b in q.replace(['\u{2013}', '\u{2010}', '\u{2011}'], "-").split_whitespace() {
        let (av, c, ap) = trois(b);
        let bas = c.to_lowercase();
        let pousser = |m: &mut Vec<String>, t: String| m.extend(t.split(' ').map(String::from));
        if bas == "thrice" { pousser(&mut m, format!("{av}3 times{ap}")); continue; }
        if let Some((x, y)) = bas.split_once('-') {
            // « forty-five », « forty-five-minute » → 45 ; « two-fifths » → 2 xsur 5 (« one-third » garde son mot : les solutions divisent par 3).
            let (y0, suite) = y.split_once('-').map_or((y, None), |(a, b)| (a, Some(b)));
            if let (Some(d), Some(u)) = (dizaine(x), unite(y0)) {
                pousser(&mut m, match suite { Some(s) => format!("{av}{} {s}{ap}", d + u), None => format!("{av}{}{ap}", d + u) });
                continue;
            }
            if let (Some(h), Some(p), None) = (unite(x), part(y0), suite) && h > 1 { pousser(&mut m, format!("{av}{h} {SUR} {p}{ap}")); continue; }
        }
        if c.starts_with(|x: char| x.is_ascii_digit()) {
            let mut fin = c.find(|x: char| !(x.is_ascii_digit() || matches!(x, '.' | ',' | '/'))).unwrap_or(c.len());
            while fin > 0 && !c.as_bytes()[fin - 1].is_ascii_digit() { fin -= 1; }
            let (t, s) = c.split_at(fin);
            let rang = ["st", "nd", "rd", "th", "rds", "ths"].contains(&s.to_lowercase().as_str());
            let fraction = t.split_once('/').filter(|(h, p)| entier(h) && entier(p) && p.parse::<f64>().is_ok_and(|v| v > 0.0));
            let reste = s.trim_start_matches(['-', '/']);
            if s.is_empty() || reste.starts_with(char::is_alphabetic) && valeur(t).is_some() && (!rang || fraction.is_some()) && !s.starts_with(':') {
                let tete = match fraction { Some((h, p)) => format!("{h} {SUR} {p}"), None => t.to_string() };
                let fin = if s.is_empty() || rang { String::new() } else { format!("{}{reste}", if s.starts_with('/') { " per " } else { " " }) };
                if !s.is_empty() || fraction.is_some() { pousser(&mut m, format!("{av}{tete}{fin}{ap}")); continue; }
            }
        }
        m.push(b.to_string());
    }
    // 2. Nombres mêlés : « 2 1/2 » → « 2.5 ».
    let mut k: Vec<String> = Vec::new();
    let mut i = 0;
    while i < m.len() {
        if i + 3 < m.len() && m[i + 2] == SUR {
            let (av, e, ap) = trois(&m[i]);
            let (bv, h, _) = trois(&m[i + 1]);
            let (_, p, fin) = trois(&m[i + 3]);
            if entier(&e) && ap.is_empty() && entier(&h) && bv.is_empty() && let (Ok(e), Ok(h), Ok(p)) = (e.parse::<f64>(), h.parse::<f64>(), p.parse::<f64>()) && p > 0.0 && h < p {
                k.push(format!("{av}{}{fin}", (((e + h / p) * 1e6).round()) / 1e6));
                i += 4;
                continue;
            }
        }
        k.push(std::mem::take(&mut m[i]));
        i += 1;
    }
    // 3. « two hundred », « 3 thousand five hundred », « $32 million » → un seul nombre ; « twenty five » → 25.
    let fois = |x: &str| match x { "hundred" => Some(100.0), "thousand" => Some(1e3), "million" => Some(1e6), _ => None };
    let mut r: Vec<String> = Vec::new();
    let mut i = 0;
    while i < k.len() {
        let (av, c, ap) = trois(&k[i]);
        let bas = c.to_lowercase();
        if ap.is_empty() && r.last().is_none_or(|x| x != SUR) && let Some(v) = valeur(&bas).filter(|v| *v >= 1.0 && fois(&bas).is_none() && !matches!(bas.as_str(), "twice" | "double" | "triple" | "dozen")) {
            let mut total = 0.0;
            let mut groupe = v;
            let mut dernier = f64::INFINITY;
            let mut j = i + 1;
            let mut fin = String::new();
            let mut fait = false;
            if dizaine(&bas).is_some() && j < k.len() { let (x, y, z) = trois(&k[j]); if x.is_empty() && let Some(u) = unite(&y.to_lowercase()) { groupe += u as f64; fin = z; j += 1; fait = true; } }
            while fin.is_empty() && j < k.len() {
                let (x, y, z) = trois(&k[j]);
                let Some(f) = fois(&y.to_lowercase()).filter(|f| x.is_empty() && *f < dernier) else { break };
                total += groupe * f;
                groupe = 0.0;
                dernier = f;
                fin = z;
                j += 1;
                fait = true;
                // Le groupe suivant, s'il est suivi d'un rang plus petit (« three thousand five hundred »).
                if fin.is_empty() && j + 1 < k.len() && let (x, y, z) = trois(&k[j]) && x.is_empty() && z.is_empty() && let Some(g) = valeur(&y.to_lowercase()) && g < 100.0 && fois(&trois(&k[j + 1]).1.to_lowercase()).is_some_and(|f| f < dernier) { groupe = g; j += 1; }
            }
            if fait { r.push(format!("{av}{}{fin}", ((total + groupe) * 1e6).round() / 1e6)); i = j; continue; }
        }
        r.push(std::mem::take(&mut k[i]));
        i += 1;
    }
    r.join(" ")
}
pub(super) const OUTILS_L: &[&str] = &["of", "the", "a", "an", "more", "less", "fewer", "times", "per", "each", "and", "to", "in", "on", "for", "as", "than", "at", "from", "with", "by", "is", "are", "was", "were", "has", "have", "had", "his", "her", "their", "its", "it", "she", "he", "they", "every", "that", "this", "those", "these", "much", "many", "how", "what", "be", "will", "can", "if", "then", "dollars", "dollar", SUR];
pub(super) fn singulier(w: &str) -> String { let w = w.strip_suffix("ies").map(|x| format!("{x}y")).unwrap_or_else(|| w.to_string()); if w.len() > 3 && w.ends_with('s') && !w.ends_with("ss") { w[..w.len() - 1].to_string() } else { w } }
/// Pour chaque mot : (mot propre, phrase, mot brut). Pour chaque nombre : (position, unité, sujet de sa phrase).
pub(super) fn unites_sujets(q: &str) -> (Vec<(String, usize)>, Vec<(usize, String, String)>, Vec<String>) {
    let mut mots: Vec<(String, usize, String)> = Vec::new();
    let mut ph = 0;
    for brut in q.split_whitespace() { mots.push((propre(brut), ph, brut.to_string())); if brut.ends_with(['.', '?', '!']) { ph += 1; } }
    let val = |w: &str| valeur(w);
    // Sujet d'une phrase : premier mot à majuscule qui n'est pas le premier mot outil (sinon le premier nom).
    let nph = mots.last().map_or(0, |m| m.1 + 1);
    let sujets: Vec<String> = (0..nph).map(|p| {
        let l: Vec<&(String, usize, String)> = mots.iter().filter(|m| m.1 == p).collect();
        l.iter().find(|m| m.2.chars().next().is_some_and(|c| c.is_uppercase()) && !OUTILS_L.contains(&m.0.as_str()) && !["if", "how", "what", "after", "each", "she", "he", "they", "the", "in", "on", "there", "when", "then", "it"].contains(&m.0.as_str()) && val(&m.0).is_none())
            .map(|m| m.0.clone()).unwrap_or_else(|| "_".into())
    }).collect();
    let mut nb = Vec::new();
    for i in 0..mots.len() {
        if val(&mots[i].0).is_none() { continue; }
        let u = (i + 1..(i + 5).min(mots.len())).map(|j| &mots[j].0).find(|w| !OUTILS_L.contains(&w.as_str()) && val(w).is_none() && !w.is_empty()).map(|w| singulier(w)).unwrap_or_else(|| "_".into());
        nb.push((i, u, sujets[mots[i].1].clone()));
    }
    (mots.into_iter().map(|m| (m.0, m.1)).collect(), nb, sujets)
}
pub(super) fn propre(w: &str) -> String { w.to_lowercase().trim_matches(|c: char| !c.is_alphanumeric()).to_string() }

/// Les nombres de l'énoncé, chacun avec ses traits (qui gardent l'ordre), et les traits de l'état.
pub(super) fn lire(q: &str) -> (Vec<(f64, Vec<u32>)>, Vec<u32>) {
    let q = &preparer(q);
    let mode = reglage().mode;
    // Mots, avec le numéro de leur phrase.
    let mut mots: Vec<(String, usize, bool, bool)> = Vec::new(); // (mot, phrase, $ devant, % après)
    let mut ph = 0;
    for brut in q.split_whitespace() {
        let dollar = brut.starts_with('$');
        let pct = brut.trim_end_matches(['.', ',', '?', '!']).ends_with('%');
        mots.push((propre(brut), ph, dollar, pct));
        if brut.ends_with(['.', '?', '!']) { ph += 1; }
    }
    let derniere = mots.last().map_or(0, |m| m.1);
    let val = |w: &str| valeur(w);
    let mot = |i: isize| -> String { if i < 0 || i as usize >= mots.len() { "_".into() } else { let w = &mots[i as usize].0; if val(w).is_some() { "N".into() } else { w.clone() } } };
    let mut r: Vec<(f64, Vec<u32>)> = Vec::new();
    let mut rang = 0;
    for i in 0..mots.len() {
        let Some(v) = val(&mots[i].0) else { continue };
        let ii = i as isize;
        let mut f: Vec<String> = vec![
            format!("-1:{}", mot(ii - 1)), format!("-2:{}", mot(ii - 2)), format!("+1:{}", mot(ii + 1)), format!("+2:{}", mot(ii + 2)), format!("+3:{}", mot(ii + 3)),
            format!("--:{}_{}", mot(ii - 2), mot(ii - 1)), format!("++:{}_{}", mot(ii + 1), mot(ii + 2)), format!("-+:{}_{}", mot(ii - 1), mot(ii + 1)),
            format!("rang:{}", rang.min(7)), format!("phrase:{}", mots[i].1.min(7)), format!("question:{}", mots[i].1 == derniere),
            format!("$:{}", mots[i].2), format!("%:{}", mots[i].3), format!("mot:{}", if mots[i].0.chars().next().unwrap().is_ascii_digit() { "chiffres" } else { mots[i].0.as_str() }),
        ];
        for (w, p, _, _) in &mots { if *p == mots[i].1 && val(w).is_none() { f.push(format!("s:{w}")); } }
        // E2 : positions plus loin, triplets, l'unité (premier mot après le nombre qui n'est pas un mot
        // outil), le verbe de la phrase (premier mot en -s/-ed avant le nombre).
        if mode == 2 || mode == 4 || mode == 5 {
            for d in [-6isize, -5, -4, 4, 5, 6] { f.push(format!("{d}:{}", mot(ii + d))); }
            f.push(format!("---:{}_{}_{}", mot(ii - 3), mot(ii - 2), mot(ii - 1)));
            f.push(format!("+++:{}_{}_{}", mot(ii + 1), mot(ii + 2), mot(ii + 3)));
            const OUTILS: &[&str] = &["of", "the", "a", "an", "more", "less", "fewer", "times", "per", "each", "and", "to", "in", "on", "for", "as", "than", "_", "N"];
            if let Some(u) = (1..5).map(|d| mot(ii + d)).find(|w| !OUTILS.contains(&w.as_str())) { f.push(format!("unite:{u}")); }
            if let Some(v) = (1..8).map(|d| mot(ii - d)).find(|w| (w.ends_with('s') || w.ends_with("ed")) && w.len() > 3 && mots.get(i.wrapping_sub(1)).map_or(false, |m| m.1 == mots[i].1)) { f.push(format!("verbe:{v}")); }
        }
        // E3 : chaque trait proche croisé avec les mots de la question.
        if mode == 3 || mode == 4 {
            let qmots: Vec<&String> = mots.iter().filter(|m| m.1 == derniere).map(|m| &m.0).filter(|w| w.len() > 2 && val(w).is_none()).collect();
            let proches = [format!("-1:{}", mot(ii - 1)), format!("+1:{}", mot(ii + 1)), format!("+2:{}", mot(ii + 2))];
            for qw in &qmots { for pr in &proches { f.push(format!("x:{qw}|{pr}")); } }
            // Le nombre est-il suivi d'un mot que la question reprend ?
            let suit = mot(ii + 1);
            f.push(format!("q_reprend_unite:{}", qmots.iter().any(|w| **w == suit || w.trim_end_matches('s') == suit.trim_end_matches('s'))));
        }
        rang += 1;
        r.push((v, f.iter().map(|x| h(x)).collect()));
    }
    if reglage().liens {
        let (lm, nb, sujets) = unites_sujets(q);
        if nb.len() == r.len() {
            let der = lm.last().map_or(0, |m| m.1);
            let qmots: Vec<String> = lm.iter().filter(|m| m.1 == der).map(|m| singulier(&m.0)).collect();
            let suj_q = sujets.last().cloned().unwrap_or_default();
            for (k, (pos, u, sj)) in nb.iter().enumerate() {
                let autres = nb.iter().filter(|x| x.1 == *u && *u != "_").count() - usize::from(*u != "_");
                let ph = lm[*pos].1;
                let reprise = lm.iter().filter(|m| m.1 > ph && m.1 != der).any(|m| singulier(&m.0) == *u);
                let fs = [format!("L_uq:{}", qmots.contains(u)), format!("L_un:{}", autres.min(3)), format!("L_sq:{}", *sj == suj_q && sj != "_"),
                          format!("L_u:{u}"), format!("L_ureprise:{reprise}"), format!("L_uq_u:{}_{u}", qmots.contains(u))];
                r[k].1.extend(fs.iter().map(|x| h(x)));
            }
        }
    }
    // v15 : traits de plus pour chaque nombre (voir l'en-tête).
    let (lm, nb, sujets_v) = unites_sujets(q);
    const TEMPS_U: &[&str] = &["second", "minute", "hour", "day", "week", "month", "year"];
    let qmots: Vec<String> = mots.iter().filter(|m| m.1 == derniere).map(|m| m.0.clone()).collect();
    // L'unité demandée : premier vrai mot après « how many » / « how much ».
    let qunite = qmots.windows(2).position(|w| w[0] == "how" && (w[1] == "many" || w[1] == "much")).and_then(|i| qmots[i + 2..].iter().find(|w| !OUTILS_L.contains(&w.as_str()) && w.len() > 1).map(|w| singulier(w))).unwrap_or_else(|| "_".into());
    if nb.len() == r.len() {
        for (k, (pos, u, _)) in nb.iter().enumerate() {
            let i = *pos;
            let ii = i as isize;
            let ph = mots[i].1;
            let phrase: Vec<&String> = mots.iter().filter(|m| m.1 == ph).map(|m| &m.0).collect();
            let mut f: Vec<String> = Vec::new();
            if enc('r') {
                let apres: Vec<String> = (1..5).map(|d| mot(ii + d)).collect();
                let avant: Vec<String> = (1..5).map(|d| mot(ii - d)).collect();
                let temps = TEMPS_U.contains(&u.as_str());
                let cadence = apres.windows(2).any(|w| (w[0] == "a" || w[0] == "an" || w[0] == "per" || w[0] == "each" || w[0] == "every") && TEMPS_U.contains(&singulier(&w[1]).as_str()));
                let prix = mots[i].2 && (apres.iter().any(|w| w == "each" || w == "per" || w == "a" || w == "an") || avant.iter().any(|w| w.starts_with("cost") || w == "each" || w == "per"));
                let role = if mots[i].3 { "pct" } else if mots[i].0.contains('/') || mot(ii + 1) == SUR || mot(ii - 1) == SUR || ["half", "third", "quarter"].contains(&mots[i].0.as_str()) { "fraction" } else if cadence { "cadence" } else if prix { "prix" } else if mots[i].2 { "argent" } else if temps { "duree" } else { "quantite" };
                f.push(format!("R:{role}"));
                f.push(format!("R:{role}|q:{}", derniere == ph));
            }
            // v21 (n) : le haut ou le bas d'une fraction.
            if enc('n') {
                if mot(ii + 1) == SUR { f.push("N:haut".into()); }
                if mot(ii - 1) == SUR { f.push("N:bas".into()); f.push(format!("N:bas|{}", mots[i].0)); }
            }
            if enc('m') {
                let a: Vec<String> = (1..5).map(|d| mot(ii + d)).collect();
                let b: Vec<String> = (1..4).map(|d| mot(ii - d)).collect();
                let s4 = a.join(" ");
                for (motif, nom) in [("times as", "fois"), ("times more", "fois"), ("times the", "fois"), ("more than", "plus"), ("less than", "moins"), ("fewer than", "moins"), ("as many", "autant"), ("as much", "autant"), ("% of", "pct_de"), ("percent of", "pct_de"), ("of the", "de"), ("of them", "de"), ("of her", "de"), ("of his", "de"), ("each", "chacun"), ("per", "par"), ("left", "reste"), ("more", "plus_"), ("less", "moins_")] {
                    if s4.contains(motif) { f.push(format!("M+:{nom}")); }
                }
                if b.iter().any(|w| w == "twice" || w == "double") { f.push("M-:double".into()); }
                if b[0] == "half" || (b[0] == "of" && b.get(1).is_some_and(|w| w == "half")) { f.push("M-:moitie".into()); }
                if b.iter().any(|w| w == "than") { f.push("M-:than".into()); }
            }
            if enc('q') {
                f.push(format!("Q:unite_demandee:{}", *u == qunite && *u != "_"));
                f.push(format!("Q:dans_question:{}", ph == derniere));
            }
            if enc('t') {
                for w in &phrase {
                    let t = match w.as_str() { "will" | "next" | "tomorrow" | "later" | "plans" | "wants" => Some("futur"), "already" | "yesterday" | "last" | "ago" | "before" | "had" => Some("passe"), "not" | "never" | "didn't" | "doesn't" | "don't" | "can't" | "won't" => Some("neg"), "still" | "remaining" | "rest" | "left" => Some("reste"), "lost" | "gave" | "spent" | "ate" | "sold" | "used" => Some("perte"), "found" | "got" | "received" | "bought" | "earned" | "adds" | "added" => Some("gain"), _ => None };
                    if let Some(t) = t { f.push(format!("T:{t}")); }
                }
            }
            if enc('d') {
                let ailleurs = *u != "_" && lm.iter().any(|m| m.1 != ph && singulier(&m.0) == *u);
                let annee = r[k].0 >= 1900.0 && r[k].0 <= 2100.0 && r[k].0.fract() == 0.0;
                f.push(format!("D:unite_ailleurs:{ailleurs}"));
                if annee { f.push("D:annee".into()); }
                f.push(format!("D:seul_dans_phrase:{}", nb.iter().filter(|x| mots[x.0].1 == ph).count() == 1));
            }
            // v19 (s) : le sens d'une comparaison. « David did 9 more push-ups than Zachary » : 9 compare David
            // (le sujet) à Zachary (la référence) ; si la question demande Zachary, le calcul va à l'envers.
            if enc('s') {
                let suite: Vec<usize> = (i + 1..(i + 12).min(mots.len())).filter(|&j| mots[j].1 == ph).collect();
                let a = |j: usize| mots[j].0.as_str();
                let sorte = if mots[i].0 == "twice" || mots[i].0 == "double" || mots[i].0 == "triple" || mots[i].0 == "half" || suite.first().is_some_and(|&j| a(j) == "times") { Some("fois") }
                    else if suite.iter().take(4).any(|&j| ["more", "longer", "older", "taller", "bigger", "larger", "extra"].contains(&a(j))) && suite.iter().any(|&j| a(j) == "than") { Some("plus") }
                    else if suite.iter().take(4).any(|&j| ["less", "fewer", "younger", "shorter", "smaller", "cheaper"].contains(&a(j))) && suite.iter().any(|&j| a(j) == "than") { Some("moins") }
                    else { None };
                if let Some(sorte) = sorte {
                    // La référence : le premier vrai mot après le dernier « than » ou « as » de la suite.
                    let apres_ref = suite.iter().rposition(|&j| a(j) == "than" || a(j) == "as");
                    let reference = apres_ref.and_then(|p| suite[p + 1..].iter().map(|&j| a(j)).find(|w| !OUTILS_L.contains(w) && valeur(w).is_none() && !w.is_empty())).unwrap_or("_");
                    let sujet = sujets_v.get(ph).map_or("_", |s| s.as_str());
                    let dans_q = |w: &str| w != "_" && qmots.iter().any(|x| x == w || singulier(x) == singulier(w));
                    let total = ["both", "together", "combined", "total", "altogether", "all"].iter().any(|w| qmots.iter().any(|x| x == w));
                    f.push(format!("S:{sorte}"));
                    f.push(format!("S:{sorte}|ref_demandee:{}", dans_q(reference)));
                    f.push(format!("S:{sorte}|sujet_demande:{}", dans_q(sujet)));
                    f.push(format!("S:{sorte}|total:{total}"));
                    f.push(format!("S:{sorte}|ref:{}_sujet:{}_total:{total}", dans_q(reference), dans_q(sujet)));
                }
            }
            r[k].1.extend(f.iter().map(|x| h(x)));
        }
    }
    // L'état : la question (mots et paires), et le nombre de nombres.
    let qm: Vec<&String> = mots.iter().filter(|m| m.1 == derniere).map(|m| &m.0).collect();
    let mut e: Vec<String> = qm.iter().map(|w| format!("q:{w}")).collect();
    if enc('q') {
        e.push(format!("Q:unite:{qunite}"));
        let qs = qmots.join(" ");
        for (motif, nom) in [("left", "reste"), ("remain", "reste"), ("total", "total"), ("altogether", "total"), ("in all", "total"), ("together", "total"), ("each", "chacun"), ("per", "par"), ("more", "plus"), ("difference", "diff"), ("longer", "plus"), ("average", "moyenne"), ("percent", "pct"), ("%", "pct"), ("how much money", "argent"), ("cost", "argent"), ("spend", "argent"), ("earn", "argent"), ("change", "monnaie"), ("profit", "profit")] {
            if qs.contains(motif) { e.push(format!("Q:type:{nom}")); }
        }
    }
    e.extend(qm.windows(2).map(|w| format!("qq:{}_{}", w[0], w[1])));
    e.push(format!("n:{}", r.len().min(9)));
    for (w, _, _, _) in &mots { if val(w).is_none() { e.push(format!("t:{w}")); } }
    // Vérification à l'envers : les mots autour du nombre caché (mot qui n'existe que là).
    if let Some(p) = mots.iter().position(|m| m.0 == super::retour::CACHE_MOT) {
        let p = p as isize;
        for d in [-4isize, -3, -2, -1, 1, 2, 3, 4] { e.push(format!("I{d}:{}", mot(p + d))); }
        e.push(format!("Ipr:{}_{}", mot(p - 1), mot(p + 1)));
        e.push(format!("Ipd:{}_{}", mot(p + 1), mot(p + 2)));
        e.push(format!("Iph:{}", mots[p as usize].1.min(7)));
        e.push(format!("Isigne:{}{}", mots[p as usize].2, mots[p as usize].3));
        for (w, ph, _, _) in &mots { if *ph == mots[p as usize].1 && val(w).is_none() { e.push(format!("Is:{w}")); } }
    }
    let mut e: Vec<u32> = e.iter().map(|x| h(x)).collect();
    // v20 (a) : l'ancienne lecture (formes, classes de mots, faits), en traits.
    if enc('a') {
        let t = super::ancien::traits(q);
        if t.nombres.len() == r.len() { for (x, f) in r.iter_mut().zip(t.nombres) { x.1.extend(f); } }
        e.extend(t.question);
    }
    (r, e)
}

#[derive(Clone)]
pub(super) enum Val { N(usize), C(usize), R(usize) }

pub(super) fn etapes(prog: &str, nq: &[(f64, Vec<u32>)]) -> Option<Vec<(usize, Val, Val)>> {
    let mut lettres: Vec<(String, usize)> = Vec::new();
    let mut pris = vec![false; nq.len()];
    let mut res: Vec<(String, usize)> = Vec::new();
    let mut sortie = Vec::new();
    for l in prog.lines() {
        let (n, e) = l.split_once(" = ")?;
        if n == "reponse" { return (!sortie.is_empty()).then_some(sortie); }
        if !n.starts_with('r') {
            let v: f64 = e.parse().ok()?;
            let i = (0..nq.len()).find(|&i| !pris[i] && (nq[i].0 - v).abs() < 1e-9)?;
            pris[i] = true;
            lettres.push((n.to_string(), i));
            continue;
        }
        let t: Vec<String> = e.split_whitespace().map(String::from).collect();
        if t.iter().any(|x| x == "(" || x == ")") { return None; }
        let feuille = |x: &str| -> Option<Val> {
            if let Some((_, i)) = lettres.iter().find(|(a, _)| a == x) { return Some(Val::N(*i)); }
            if let Some((_, i)) = res.iter().find(|(a, _)| a == x) { return Some(Val::R(*i)); }
            let v: f64 = x.parse().ok()?;
            CONSTANTES.iter().position(|c| (c - v).abs() < 1e-9).map(Val::C)
        };
        let mut termes: Vec<Val> = Vec::new();
        let mut ops: Vec<char> = Vec::new();
        for (k, x) in t.iter().enumerate() { if k % 2 == 0 { termes.push(feuille(x)?); } else { ops.push(x.chars().next()?); } }
        let mut i = 0;
        while i < ops.len() {
            if ops[i] == '*' || ops[i] == '/' {
                let o = OPS.iter().position(|c| *c == ops[i])?;
                sortie.push((o, termes[i].clone(), termes[i + 1].clone()));
                let r = sortie.len() - 1;
                termes.splice(i..i + 2, [Val::R(r)]);
                ops.remove(i);
            } else { i += 1; }
        }
        while !ops.is_empty() {
            let o = OPS.iter().position(|c| *c == ops[0])?;
            sortie.push((o, termes[0].clone(), termes[1].clone()));
            let r = sortie.len() - 1;
            termes.splice(0..2, [Val::R(r)]);
            ops.remove(0);
        }
        let Val::R(r) = termes[0] else { return None };
        res.push((n.to_string(), r));
    }
    None
}

/// v15 (c) : pour chaque constante, les traits du texte qui la font apparaître (week → 7, dozen → 12…).
pub(super) fn constantes_texte(q: &str) -> Vec<Vec<u32>> {
    let mut r = vec![Vec::new(); CONSTANTES.len()];
    if !enc('c') { return r; }
    let q = zero_devant(q);
    let mots: Vec<String> = q.split_whitespace().map(propre).collect();
    let lien: &[(&str, f64)] = &[("week", 7.), ("weeks", 7.), ("weekly", 7.), ("dozen", 12.), ("dozens", 12.), ("hour", 60.), ("hours", 60.), ("minute", 60.), ("minutes", 60.), ("day", 24.), ("days", 7.), ("daily", 7.), ("year", 12.), ("years", 12.), ("month", 12.), ("months", 12.), ("year", 52.), ("weeks", 52.), ("percent", 100.), ("%", 100.), ("half", 2.), ("half", 0.5), ("twice", 2.), ("double", 2.), ("triple", 3.), ("quarter", 4.), ("quarters", 4.), ("pair", 2.), ("pairs", 2.), ("cents", 100.), ("cent", 100.), ("dime", 10.), ("dimes", 10.), ("nickel", 5.), ("nickels", 5.), ("feet", 12.), ("foot", 12.), ("inches", 12.), ("hundred", 100.)];
    let brut: Vec<&str> = q.split_whitespace().collect();
    for (i, w) in mots.iter().enumerate() {
        let pct = brut[i].contains('%');
        for (m, c) in lien {
            if w != m && !(pct && *m == "%") { continue; }
            let Some(ci) = CONSTANTES.iter().position(|x| x == c) else { continue };
            let avant = if i > 0 { mots[i - 1].as_str() } else { "_" };
            let apres = mots.get(i + 1).map_or("_", |x| x.as_str());
            for t in [format!("C{ci}:present"), format!("C{ci}:mot:{m}"), format!("C{ci}:-1:{avant}"), format!("C{ci}:+1:{apres}"), format!("C{ci}:-1:{avant}:{m}")] { r[ci].push(h(&t)); }
        }
    }
    for f in r.iter_mut() { f.sort(); f.dedup(); }
    r
}
pub(super) const BITS_E: u32 = 17;
/// Pour chaque paire (i, j) de nombres de l'énoncé : les traits des mots entre eux, vus de x = i vers y = j.
pub(super) fn entre(q: &str, nq: usize) -> Vec<Vec<u32>> {
    let q = &preparer(q);
    let mut mots: Vec<(String, usize)> = Vec::new();
    let mut ph = 0;
    for brut in q.split_whitespace() { mots.push((propre(brut), ph)); if brut.ends_with(['.', '?', '!']) { ph += 1; } }
    let val = |w: &str| valeur(w);
    let pos: Vec<usize> = (0..mots.len()).filter(|&i| val(&mots[i].0).is_some()).collect();
    let liens = if reglage().liens { let (_, nb, _) = unites_sujets(q); (nb.len() == nq).then_some(nb) } else { None };
    let hh = |s: &str| h(s) & ((1 << BITS_E) - 1);
    let mut r = vec![Vec::new(); nq * nq];
    if pos.len() != nq { return r; }
    let anciens = if enc('a') { Some(super::ancien::traits(q).entre).filter(|e| e.len() == nq * nq) } else { None };
    for i in 0..nq { for j in 0..nq {
        if i == j { continue; }
        let (a, b) = (pos[i].min(pos[j]), pos[i].max(pos[j]));
        let sens = if pos[i] < pos[j] { "av" } else { "ap" };
        let d = b - a;
        let meme = mots[a].1 == mots[b].1;
        let mut f = vec![format!("d:{}{sens}", d.min(12)), format!("ph:{meme}{sens}"), format!("ecart:{}", (mots[b].1 - mots[a].1).min(4))];
        if d <= 10 {
            let milieu: Vec<String> = mots[a + 1..b].iter().map(|m| if val(&m.0).is_some() { "N".to_string() } else { m.0.clone() }).collect();
            for w in &milieu { f.push(format!("m:{w}{sens}")); }
            for w in milieu.windows(2) { f.push(format!("mm:{}_{}{sens}", w[0], w[1])); }
            if let Some(w) = milieu.first() { f.push(format!("m1:{w}{sens}")); }
            if let Some(w) = milieu.last() { f.push(format!("mz:{w}{sens}")); }
        }
        if let Some(nb) = &liens {
            let (ui, si, pi) = (&nb[i].1, &nb[i].2, mots[nb[i].0].1);
            let (uj, sj, pj) = (&nb[j].1, &nb[j].2, mots[nb[j].0].1);
            let dans = |u: &String, p: usize| *u != "_" && mots.iter().filter(|m| m.1 == p).any(|m| singulier(&m.0) == *u);
            f.push(format!("Lmu:{}{sens}", ui == uj && *ui != "_"));
            f.push(format!("Lux_py:{}", dans(ui, pj)));
            f.push(format!("Luy_px:{}", dans(uj, pi)));
            f.push(format!("Lms:{}", si == sj && *si != "_"));
            f.push(format!("Lmu_ms:{}_{}", ui == uj && *ui != "_", si == sj && *si != "_"));
        }
        if let Some(x) = &anciens { f.extend(x[i * nq + j].iter().cloned()); }
        r[i * nq + j] = f.iter().map(|x| hh(x)).collect();
    } }
    r
}

// ——— v20 (essais du 30/11, éteints par défaut) ———

/// `p` : les prénoms deviennent P1, P2… dans l'ordre où ils apparaissent (« Natalia's » → « P1's »).
pub(super) fn neutre(q: &str) -> String {
    const DEBUT: &[&str] = &["the", "a", "an", "he", "she", "they", "it", "we", "i", "you", "if", "each", "every", "there", "this", "that", "these", "those", "how", "what", "when", "then", "after", "before", "in", "on", "at", "for", "from", "to", "with", "his", "her", "their", "its", "my", "our", "some", "all", "both", "another", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "half", "twice", "and", "but", "so", "since", "while", "because", "as", "of", "by", "during", "over", "also", "now", "today", "yesterday", "last", "next", "first", "second", "third", "later", "only", "many", "most", "no", "not", "who", "which", "where", "out", "by", "once", "by", "per", "mr", "mrs", "ms", "dr", "miss", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday", "january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december", "christmas", "english", "math", "o'clock"];
    const SUITE: &[&str] = &["is", "was", "has", "had", "and", "will", "wants", "can", "does", "did", "also", "have", "are", "were", "would", "then"];
    let brut: Vec<&str> = q.split_whitespace().collect();
    let nu = |w: &str| w.trim_matches(|c: char| !c.is_alphanumeric()).trim_end_matches("'s").trim_end_matches("’s").to_string();
    let possible: Vec<Option<String>> = brut.iter().map(|w| {
        let n = nu(w);
        let maj = n.chars().next().is_some_and(char::is_uppercase) && n.chars().skip(1).any(char::is_lowercase) && n.chars().all(char::is_alphabetic);
        (maj && !DEBUT.contains(&n.to_lowercase().as_str())).then_some(n)
    }).collect();
    let debut = |i: usize| i == 0 || brut[i - 1].ends_with(['.', '?', '!', '"', ':']) && !matches!(brut[i - 1], "Mr." | "Mrs." | "Ms." | "Dr.");
    // Un mot à majuscule en milieu de phrase est un prénom ; en début de phrase, s'il l'est ailleurs, s'il
    // porte « 's », ou si le mot suivant a l'air d'un verbe.
    let surs: Vec<String> = (0..brut.len()).filter(|&i| !debut(i)).filter_map(|i| possible[i].clone()).collect();
    let mut noms: Vec<String> = Vec::new();
    let mut r: Vec<String> = Vec::with_capacity(brut.len());
    for (i, w) in brut.iter().enumerate() {
        let Some(n) = &possible[i] else { r.push(w.to_string()); continue };
        let verbe = brut.get(i + 1).is_some_and(|s| { let s = nu(s); SUITE.contains(&s.as_str()) || s.len() > 3 && s.chars().all(char::is_lowercase) && (s.ends_with("ed") || s.ends_with('s') && !s.ends_with("ss")) });
        let possessif = w.contains("'s") || w.contains("’s");
        if debut(i) && !surs.contains(n) && !possessif && !verbe { r.push(w.to_string()); continue; }
        let k = noms.iter().position(|x| x == n).unwrap_or_else(|| { noms.push(n.clone()); noms.len() - 1 });
        r.push(w.replacen(n.as_str(), &format!("P{}", k.min(5) + 1), 1));
    }
    r.join(" ")
}

/// Le texte lu par l'encodeur : les points avant un chiffre, puis les prénoms si la lettre `p` est allumée.
pub(super) fn preparer(q: &str) -> String { let q = zero_devant(q); if enc('p') { neutre(&q) } else { q } }

/// `u` : ce qu'est une quantité (unité, à qui, sorte, nombres de l'énoncé qu'elle couvre).
#[derive(Clone, Debug)]
pub(super) struct Quantite { pub(super) unite: String, pub(super) sujet: String, pub(super) sorte: char, pub(super) couverts: u32 }

/// Ce que la lecture sait des nombres et de la question, pour décrire les résultats.
#[derive(Default)]
pub(super) struct Description { pub(super) nombres: Vec<Quantite>, unite_q: String, sujet_q: String, total_q: bool }

pub(super) fn descriptions(q: &str, n: usize) -> Description {
    if !enc('u') { return Description::default(); }
    let q = &preparer(q);
    let (mots, nb, sujets) = unites_sujets(q);
    if nb.len() != n { return Description::default(); }
    let bruts: Vec<&str> = q.split_whitespace().collect();
    let der = mots.last().map_or(0, |m| m.1);
    let qm: Vec<&str> = mots.iter().filter(|m| m.1 == der).map(|m| m.0.as_str()).collect();
    let argent = qm.iter().any(|w| matches!(*w, "money" | "cost" | "costs" | "pay" | "paid" | "earn" | "earned" | "spend" | "spent" | "dollars" | "price" | "profit" | "save" | "saved"));
    let unite_q = if argent { "$".into() } else {
        qm.windows(2).position(|w| w[0] == "how" && (w[1] == "many" || w[1] == "much")).and_then(|i| qm[i + 2..].iter().find(|w| !OUTILS_L.contains(w) && w.len() > 1).map(|w| singulier(w))).unwrap_or_else(|| "_".into())
    };
    let nombres = nb.iter().enumerate().map(|(k, (i, u, s))| {
        let b = bruts[*i];
        let (unite, sorte) = if b.starts_with('$') || u == "dollar" { ("$".to_string(), '$') }
            else if b.trim_end_matches(['.', ',', '?', '!']).ends_with('%') || u == "percent" { ("%".to_string(), '%') }
            else if b.contains('/') || mots.get(i + 1).is_some_and(|m| m.0 == SUR) || *i > 0 && mots[i - 1].0 == SUR || matches!(mots[*i].0.as_str(), "half" | "twice" | "double" | "triple") || mots.get(i + 1).is_some_and(|m| m.0 == "times") { ("x".to_string(), 'f') }
            else if matches!(u.as_str(), "second" | "minute" | "hour" | "day" | "week" | "month" | "year") { (u.clone(), 't') }
            else { (u.clone(), 'u') };
        Quantite { unite, sujet: s.clone(), sorte, couverts: 1 << k.min(31) }
    }).collect();
    Description { nombres, unite_q, sujet_q: sujets.last().cloned().unwrap_or_default(), total_q: qm.iter().any(|w| ["both", "together", "combined", "total", "altogether", "all"].contains(w)) }
}

/// Les traits de chaque résultat déjà calculé : `paires` = (x, y) par étape, `ops` = les opérations.
pub(super) fn decrire(d: &Description, paires: &[usize], ops: &[usize]) -> Vec<Vec<u32>> {
    let nq = d.nombres.len();
    if nq == 0 { return vec![Vec::new(); ops.len()]; }
    let tous = if nq >= 32 { u32::MAX } else { (1u32 << nq) - 1 };
    let mut faits: Vec<Quantite> = Vec::new();
    let mut sortie = Vec::new();
    for (&o, xy) in ops.iter().zip(paires.chunks(2)) {
        let prendre = |i: usize| -> Quantite {
            if i < nq { d.nombres[i].clone() }
            else if i < nq + super::predicteur::nb_c() { Quantite { unite: "#".into(), sujet: "_".into(), sorte: '#', couverts: 0 } }
            else { faits[i - nq - super::predicteur::nb_c()].clone() }
        };
        let (a, b) = (prendre(xy[0]), prendre(xy[1]));
        let facteur = |q: &Quantite| matches!(q.sorte, '#' | '%' | 'f');
        let sujet = if a.sujet == b.sujet || b.sujet == "_" { a.sujet.clone() } else if a.sujet == "_" { b.sujet.clone() } else { "plusieurs".into() };
        let (unite, sorte) = match o {
            0 | 1 => if a.unite == b.unite || facteur(&b) { (a.unite.clone(), a.sorte) } else if facteur(&a) { (b.unite.clone(), b.sorte) } else { ("mixte".into(), 'm') },
            2 => if a.sorte == '$' || b.sorte == '$' { ("$".into(), '$') } else if facteur(&b) || b.sorte == 't' && a.sorte != 't' { (a.unite.clone(), a.sorte) } else if facteur(&a) || a.sorte == 't' { (b.unite.clone(), b.sorte) }
                else if a.unite == d.unite_q { (a.unite.clone(), a.sorte) } else if b.unite == d.unite_q { (b.unite.clone(), b.sorte) } else { ("produit".into(), 'p') },
            _ => if facteur(&b) { (a.unite.clone(), a.sorte) } else if a.unite == b.unite { ("rapport".into(), '#') } else { (a.unite.clone(), a.sorte) },
        };
        let r = Quantite { unite, sujet, sorte, couverts: a.couverts | b.couverts };
        let uq = r.unite == d.unite_q && r.unite != "_";
        let sq = if r.sujet == d.sujet_q && r.sujet != "_" { "meme" } else if r.sujet == "plusieurs" { "plusieurs" } else if r.sujet == "_" { "_" } else { "autre" };
        let tout = r.couverts & tous == tous;
        let op = OPS[o];
        let f = [format!("DR:o:{op}"), format!("DR:s:{}", r.sorte), format!("DR:u:{}", r.unite), format!("DR:uq:{uq}"), format!("DR:sq:{sq}"), format!("DR:tout:{tout}"),
                 format!("DR:tout:{tout}|uq:{uq}"), format!("DR:tout:{tout}|uq:{uq}|sq:{sq}|{op}"), format!("DR:u:{}|{op}", r.unite), format!("DR:total:{}|sq:{sq}|{op}", d.total_q), format!("DR:s:{}|uq:{uq}|{op}", r.sorte)];
        sortie.push(f.iter().map(|x| h(x)).collect());
        faits.push(r);
    }
    sortie
}

#[cfg(test)]
mod tests_nombres_lus {
    use super::*;

    #[test]
    fn les_nombres_colles_ou_en_lettres_sont_lus() {
        for (a, b) in [
            ("a 5-foot rope and a 30-minute, 20-dollar trip.", "a 5 foot rope and a 30 minute, 20 dollar trip."), ("200g of flour, 10ml of oil (2kg).", "200 g of flour, 10 ml of oil (2 kg)."),
            ("She earns $25/hour.", "She earns $25 per hour."), ("Forty-five frogs, a forty-five-minute show.", "45 frogs, a 45 minute show."), ("He ate 2/5 of it, then (3/4).", "He ate 2 xsur 5 of it, then (3 xsur 4)."),
            ("1/6th and 2/3rds and two-fifths and one-third.", "1 xsur 6 and 2 xsur 3 and 2 xsur 5 and one-third."), ("Two hundred people, $32 million, 3 thousand five hundred.", "200 people, $32000000, 3500."),
            ("He walks 2 1/2 miles.", "He walks 2.5 miles."), ("twenty five birds", "25 birds"), ("Thrice as many.", "3 times as many."), ("five hundred fifty", "500 fifty"),
            // Ni les rangs, ni les heures, ni les rapports, ni ce qui était déjà bien lu.
            ("On the 2nd day at 3:30, ratio 2:3, 5-10 of 1,200 at $3.50 for twenty.", "On the 2nd day at 3:30, ratio 2:3, 5-10 of 1,200 at $3.50 for twenty."), ("one dozen, half a hundred, 80 km/h", "one dozen, half a hundred, 80 km/h"),
        ] {
            assert_eq!(nombres_lus(a), b);
            assert_eq!(nombres_lus(b), b, "relire ne change plus rien");
        }
    }
}
