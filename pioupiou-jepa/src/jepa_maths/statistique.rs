// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Analyse et statistique exactes (session « analyse et statistique », 03/12) : moyenne, médiane, mode,
//! étendue, variance, écart-type, quartiles, plus grand et plus petit, total, moyenne pondérée, évolution
//! en %, taux de croissance annuel, tendance, corrélation, et colonnes d'un tableau ou d'un CSV collé.
//! En français et en anglais. Les calculs sont exacts ; la lecture ne répond que si la demande nomme un
//! calcul statistique et que ses nombres forment une liste (un nombre par élément) : un problème rédigé
//! où les nombres jouent des rôles différents (« 45 minutes à 80 km/h ») reste au comité du JEPA maths.

use crate::assistant::lecteur_texte::plat;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Calcul {
    Correlation,
    Quartiles,
    EcartType,
    Variance,
    Ponderee,
    Croissance,
    Evolution,
    Tendance,
    Mediane,
    Mode,
    Etendue,
    Moyenne,
    Max,
    Min,
    Total,
    Analyse,
}

#[derive(Clone, Debug)]
struct Nombre {
    v: f64,
    debut: usize,
    fin: usize,
    annee: bool,
}

/// Un nombre écrit dans la langue de la demande, `d` décimales au plus : « 1 350 », « 12,4 » / « 12.4 ».
fn ecrire(v: f64, en: bool, d: i32) -> String {
    let p = 10f64.powi(d);
    let r = (v * p).round() / p;
    let r = if r == 0.0 { 0.0 } else { r };
    let negatif = r < 0.0;
    let s = format!("{:.*}", d as usize, r.abs());
    let (entier, dec) = s.split_once('.').map_or((s.as_str(), ""), |(a, b)| (a, b));
    let dec = dec.trim_end_matches('0');
    let mut o = String::new();
    for (k, ch) in entier.chars().enumerate() {
        if k > 0 && (entier.len() - k) % 3 == 0 {
            o.push('\u{202f}');
        }
        o.push(ch);
    }
    if !dec.is_empty() {
        o.push(if en { '.' } else { ',' });
        o.push_str(dec);
    }
    if negatif { format!("{}{o}", if en { '-' } else { '−' }) } else { o }
}

/// Les nombres de la demande, avec leur place (en caractères). Français : « 2,5 » décimal, « 50 000 »
/// milliers ; anglais : « 1,500 » milliers, « 2.5 » décimal. « 12, 15 » reste deux nombres.
fn lire_nombres(c: &[char], en: bool) -> Vec<Nombre> {
    let mut v = Vec::new();
    let mut i = 0;
    let chiffre = |k: usize| k < c.len() && c[k].is_ascii_digit();
    while i < c.len() {
        if !c[i].is_ascii_digit() || (i > 0 && (c[i - 1].is_alphabetic() || c[i - 1] == '_')) {
            // Un chiffre collé à un mot (« A4 », « Q1 ») n'est pas une donnée.
            if c[i].is_ascii_digit() {
                while chiffre(i) {
                    i += 1;
                }
            } else {
                i += 1;
            }
            continue;
        }
        let mut debut = i;
        let mut s = String::new();
        while chiffre(i) {
            s.push(c[i]);
            i += 1;
        }
        let mut groupe_vu = false;
        loop {
            // Milliers : « 50 000 » (fr), « 1,500 » (en) : des groupes d'exactement trois chiffres.
            let groupe = |k: usize| chiffre(k) && chiffre(k + 1) && chiffre(k + 2) && !chiffre(k + 3);
            let sep = i < c.len() && if en { c[i] == ',' } else { matches!(c[i], ' ' | '\u{a0}' | '\u{202f}') };
            if sep && (s.len() <= 3 || groupe_vu) && groupe(i + 1) {
                s.extend(&c[i + 1..i + 4]);
                i += 4;
                groupe_vu = true;
                continue;
            }
            break;
        }
        // Décimales : « 2,5 » (fr), « 2.5 » (les deux).
        if i + 1 < c.len() && (c[i] == '.' || (c[i] == ',' && !en)) && chiffre(i + 1) {
            s.push('.');
            i += 1;
            while chiffre(i) {
                s.push(c[i]);
                i += 1;
            }
        }
        let Ok(mut x) = s.parse::<f64>() else { continue };
        if debut > 0 && matches!(c[debut - 1], '-' | '−') && (debut < 2 || matches!(c[debut - 2], ' ' | '(' | ':' | ';' | '\n')) {
            x = -x;
            debut -= 1;
        }
        let avant: String = c[..debut].iter().collect::<String>().to_lowercase();
        let mot_avant = avant.split(|ch: char| !ch.is_alphanumeric()).rfind(|m| !m.is_empty()).unwrap_or("");
        let suite: String = c[i..].iter().take(12).collect::<String>().to_lowercase();
        let suite = suite.trim_start();
        let monnaie = suite.starts_with(['€', '$', '£', '%']) || ["eur", "dollar", "pound", "livre", "k€", "personne", "people", "kg", "km", "m ", "l "].iter().any(|m| suite.starts_with(m));
        let annee = !monnaie && x.fract() == 0.0 && (1950.0..=2100.0).contains(&x) && !s.contains('.')
            && matches!(mot_avant, "en" | "in" | "année" | "annee" | "year" | "depuis" | "since" | "de" | "from" | "to" | "à" | "et" | "and");
        v.push(Nombre { v: x, debut, fin: i, annee });
    }
    v
}

/// Ce qui sépare deux éléments d'une liste.
fn separateur(ch: char) -> bool {
    matches!(ch, ',' | ';' | '\n' | '?' | '!' | ':' | '(' | ')' | '|' | '\t')
}

/// Le calcul demandé, d'après les mots de la demande (sans accents ni majuscules).
fn calcul_demande(p: &str) -> Option<Calcul> {
    let a = |l: &[&str]| l.iter().any(|m| p.contains(m));
    if a(&["correlation", "correle", "correlated"]) {
        return Some(Calcul::Correlation);
    }
    if a(&["quartile"]) {
        return Some(Calcul::Quartiles);
    }
    if a(&["ecart type", "standard deviation", " std ", "ecarttype"]) {
        return Some(Calcul::EcartType);
    }
    if a(&[" variance"]) {
        return Some(Calcul::Variance);
    }
    if a(&["pondere", "weighted", " coefficient", " coef ", " coeff "]) {
        return Some(Calcul::Ponderee);
    }
    if a(&["taux de croissance", "growth rate", " cagr", "croissance annuelle", "annual growth", "croissance moyenne", "croissance annuel"]) {
        return Some(Calcul::Croissance);
    }
    if a(&[
        "evolution", "variation", "percentage change", "percent change", "% change", "pourcentage d augmentation", "pourcentage de baisse",
        "pourcentage de hausse", "pourcentage de diminution", "de combien de pour", "by what percent", "by how many percent", "by what %",
        "what percent did", "what percentage did", "taux d evolution", "how much percent", "percentage increase", "percentage decrease",
        "percent increase", "percent decrease", "en pourcentage", "in percent", "as a percentage",
    ]) {
        return Some(Calcul::Evolution);
    }
    if a(&["tendance", "trend"]) {
        return Some(Calcul::Tendance);
    }
    if a(&["mediane", "median"]) {
        return Some(Calcul::Mediane);
    }
    if a(&[" le mode", " the mode", " mode of", " mode de", " mode des", "plus frequent", "most frequent", "most common", "plus courante", "plus courant"]) {
        return Some(Calcul::Mode);
    }
    if a(&["etendue", "range of", "the range", "l amplitude"]) {
        return Some(Calcul::Etendue);
    }
    if a(&["moyenne", "average", " mean ", " mean?", "mean of", "mean daily", "mean value", "moyen "]) {
        return Some(Calcul::Moyenne);
    }
    if a(&["plus grand", "plus grande", "maximum", " max ", "largest", "highest", "greatest", "biggest", "meilleur", " best", " most", "le plus eleve", "la plus elevee", "le plus haut", "la plus haute", "a le plus", "ont le plus"]) {
        return Some(Calcul::Max);
    }
    if a(&[
        "analyse", "analyze", "analysis", "analyser", "statistiques de", "statistiques des", "statistiques sur", "statistique de", "statistics of",
        "statistics for", "statistics on", "summary statistics", "descriptive statistics", "statistiques descriptives", "bilan chiffre", "bilan statistique",
        "describe these numbers", "describe this data", "decris ces", " les stats", " stats on", " stats for",
    ]) {
        return Some(Calcul::Analyse);
    }
    if a(&["plus jeune", "youngest", "younger"]) {
        return Some(Calcul::Min);
    }
    if a(&["plus age", "plus agee", "plus vieux", "plus vieille", "oldest", "older"]) {
        return Some(Calcul::Max);
    }
    if a(&["plus petit", "plus petite", "plus faible", "plus bas", "plus basse"]) {
        return Some(Calcul::Min);
    }
    if a(&[" le plus ", " la plus ", " le plus?", " les plus "]) {
        return Some(Calcul::Max);
    }
    if a(&["plus petit", "plus petite", "minimum", " min ", "smallest", "lowest", "least", "le moins", "la moins", "pire", "worst", "fewest", "plus faible", "plus bas", "plus basse", "a le moins"]) {
        return Some(Calcul::Min);
    }
    if a(&["total des", "total de ", "total of", "somme des", "somme de ", "sum of", "additionne", "add up", "en tout", "in total", "altogether", "au total", "the total", "le total", " totals", " totaux", " sum "]) {
        return Some(Calcul::Total);
    }
    None
}

/// La demande ressemble à un problème (une valeur à trouver pour atteindre une moyenne, une vitesse) :
/// pas une statistique sur une liste.
fn probleme_redige(p: &str) -> bool {
    [
        "pour avoir", "pour obtenir", "doit-il", "doit il", "doit-elle", "doit elle", "faut-il", "faut il", "faudra", "to get ", "to have ", "need to",
        "needs to", "must ", "in order", "vitesse", "speed", "km/h", "mph", "km h", "par heure", "per hour", "an hour", "de l heure",
    ]
    .iter()
    .any(|m| p.contains(m))
}

const VIDES: &[&str] = &[
    "le", "la", "les", "l", "de", "des", "du", "d", "a", "à", "au", "aux", "et", "en", "un", "une", "the", "of", "and", "in", "on", "for", "an", "to", "is",
    "are", "was", "were", "pour", "par", "per", "sur", "avec", "with", "euros", "euro", "€", "dollars", "dollar", "$", "eur", "usd", "pounds", "points", "voici",
    "here", "mes", "my", "ses", "his", "her", "their", "ventes", "sales", "puis", "then", "sold", "vendu", "vendus",
];

/// Les mots d'une étiquette, sans les mots vides.
fn mots_utiles(t: &str) -> Vec<String> {
    t.split(|ch: char| !(ch.is_alphanumeric() || ch == '-' || ch == '\''))
        .filter(|m| !m.is_empty() && m.chars().any(char::is_alphabetic) && (m.chars().all(|ch| ch.is_uppercase()) || !VIDES.contains(&m.to_lowercase().as_str())))
        .map(String::from)
        .collect()
}

/// Les étiquettes des nombres (« janvier 1200, février 1350 », « A: 340 », « 40 articles lundi ») :
/// une par nombre, toutes différentes, sinon rien.
fn etiquettes(c: &[char], n: &[Nombre]) -> Option<Vec<String>> {
    let avant: Vec<String> = (0..n.len())
        .map(|k| {
            let d = if k == 0 { 0 } else { n[k - 1].fin };
            let gap: String = c[d..n[k].debut].iter().collect();
            // « A: 340 » : l'étiquette peut finir par deux-points, juste avant le nombre.
            let g = gap.trim_end();
            let g = g.strip_suffix(':').unwrap_or(g);
            let apres_sep = g.rsplit(|ch: char| separateur(ch) || ch == '.').next().unwrap_or("");
            mots_utiles(apres_sep).last().cloned().unwrap_or_default()
        })
        .collect();
    let apres: Vec<String> = (0..n.len())
        .map(|k| {
            let f = if k + 1 < n.len() { n[k + 1].debut } else { c.len() };
            let gap: String = c[n[k].fin..f].iter().collect();
            let avant_sep = gap.split(|ch: char| separateur(ch) || ch == '.').next().unwrap_or("");
            let m = mots_utiles(avant_sep);
            // « 55 mardi et 25 mercredi » : « et » coupe aussi.
            let m: Vec<String> = m.into_iter().take_while(|x| !matches!(x.to_lowercase().as_str(), "et" | "and")).collect();
            m.last().cloned().unwrap_or_default()
        })
        .collect();
    let bonnes = |l: &Vec<String>| {
        l.iter().all(|x| !x.is_empty()) && {
            let mut t: Vec<String> = l.iter().map(|x| x.to_lowercase()).collect();
            t.sort();
            t.dedup();
            t.len() == l.len()
        }
    };
    if bonnes(&avant) {
        Some(avant)
    } else if bonnes(&apres) {
        Some(apres)
    } else {
        None
    }
}

/// Les nombres forment une liste : chaque élément (entre virgules, points-virgules, « et »…) porte au plus
/// `par_element` nombres, et au plus 3 mots séparent deux nombres (une étiquette, une unité).
fn en_liste(c: &[char], n: &[Nombre], par_element: usize) -> bool {
    if n.len() < 2 {
        return false;
    }
    for k in 1..n.len() {
        let gap: String = c[n[k - 1].fin..n[k].debut].iter().collect();
        let g = format!(" {} ", gap.to_lowercase());
        let coupe = gap.chars().any(|ch| separateur(ch) || ch == '.') || g.contains(" et ") || g.contains(" and ") || g.contains(" puis ") || g.contains(" then ");
        // Dans un même élément : seulement pour la moyenne pondérée (« 12 coefficient 2 »).
        if !coupe && par_element < 2 {
            return false;
        }
        if gap.split_whitespace().filter(|m| m.chars().any(char::is_alphabetic)).count() > 3 {
            return false;
        }
    }
    true
}

/// Les groupes de nombres qui se suivent (« 1, 2, 3, 4 and scores 50, 60 » : deux groupes).
fn groupes(c: &[char], n: &[Nombre]) -> Vec<Vec<f64>> {
    let mut g: Vec<Vec<f64>> = Vec::new();
    for k in 0..n.len() {
        let meme = k > 0 && {
            let gap: String = c[n[k - 1].fin..n[k].debut].iter().collect();
            let t = gap.to_lowercase();
            let t = t.trim_matches(|ch: char| ch.is_whitespace() || matches!(ch, ',' | '€' | '$' | '%'));
            t.is_empty() || t == "et" || t == "and" || t == "," || t.trim_matches(|ch: char| ch == ',' || ch.is_whitespace()).is_empty()
        };
        if meme {
            g.last_mut().unwrap().push(n[k].v);
        } else {
            g.push(vec![n[k].v]);
        }
    }
    g
}

fn somme(v: &[f64]) -> f64 {
    v.iter().sum()
}
fn moyenne(v: &[f64]) -> f64 {
    somme(v) / v.len() as f64
}
fn rangees(v: &[f64]) -> Vec<f64> {
    let mut t = v.to_vec();
    t.sort_by(|a, b| a.total_cmp(b));
    t
}
fn mediane(v: &[f64]) -> f64 {
    let t = rangees(v);
    let n = t.len();
    if n % 2 == 1 { t[n / 2] } else { (t[n / 2 - 1] + t[n / 2]) / 2.0 }
}
fn variance(v: &[f64]) -> f64 {
    let m = moyenne(v);
    v.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / v.len() as f64
}

fn liste(v: &[f64], en: bool) -> String {
    v.iter().map(|x| ecrire(*x, en, 4)).collect::<Vec<_>>().join(if en { ", " } else { " ; " })
}

fn reponse(en: bool, r: &str) -> String {
    if en { format!("Answer: {r}") } else { format!("Réponse : {r}") }
}

/// La réponse d'un calcul sur une liste de valeurs (avec leurs étiquettes s'il y en a).
fn sur_liste(q: Calcul, v: &[f64], noms: Option<&[String]>, en: bool, temps: bool) -> Option<String> {
    let e = |x: f64| ecrire(x, en, 2);
    let n = v.len();
    let detail_somme = || if n <= 12 { v.iter().map(|x| ecrire(*x, en, 4)).collect::<Vec<_>>().join(" + ") } else { String::new() };
    Some(match q {
        Calcul::Moyenne => {
            if n < 2 {
                return None;
            }
            let s = somme(v);
            let d = detail_somme();
            let calc = if d.is_empty() { format!("{} ÷ {n}", e(s)) } else { format!("({d}) ÷ {n} = {} ÷ {n}", e(s)) };
            format!("{} : {calc} = {}\n{}", if en { "Mean" } else { "Moyenne" }, e(moyenne(v)), reponse(en, &e(moyenne(v))))
        }
        Calcul::Total => {
            if n < 3 {
                return None;
            }
            let d = detail_somme();
            let s = somme(v);
            if d.is_empty() { format!("Total = {}\n{}", e(s), reponse(en, &e(s))) } else { format!("{d} = {}\n{}", e(s), reponse(en, &e(s))) }
        }
        Calcul::Mediane => {
            if n < 2 {
                return None;
            }
            let m = mediane(v);
            let t = liste(&rangees(v), en);
            if en {
                format!("Sorted values: {t} → median = {}\n{}", e(m), reponse(en, &e(m)))
            } else {
                format!("Valeurs rangées : {t} → médiane = {}\n{}", e(m), reponse(en, &e(m)))
            }
        }
        Calcul::Mode => {
            if n < 3 {
                return None;
            }
            let t = rangees(v);
            let mut comptes: Vec<(f64, usize)> = Vec::new();
            for x in t {
                match comptes.last_mut() {
                    Some((y, k)) if *y == x => *k += 1,
                    _ => comptes.push((x, 1)),
                }
            }
            let max = comptes.iter().map(|x| x.1).max()?;
            if max == 1 {
                return Some(if en { "No value repeats: there is no mode.\nAnswer: no mode".into() } else { "Aucune valeur ne revient deux fois : il n'y a pas de mode.\nRéponse : pas de mode".into() });
            }
            let modes: Vec<String> = comptes.iter().filter(|x| x.1 == max).map(|x| e(x.0)).collect();
            let m = modes.join(if en { " and " } else { " et " });
            if en { format!("Mode: {m} (appears {max} times)\n{}", reponse(en, &m)) } else { format!("Mode : {m} (revient {max} fois)\n{}", reponse(en, &m)) }
        }
        Calcul::Etendue => {
            let t = rangees(v);
            let (a, b) = (t[0], t[n - 1]);
            format!("{} : {} − {} = {}\n{}", if en { "Range" } else { "Étendue" }, e(b), e(a), e(b - a), reponse(en, &e(b - a)))
        }
        Calcul::Variance | Calcul::EcartType => {
            let m = moyenne(v);
            let var = variance(v);
            let var_e = var * n as f64 / (n as f64 - 1.0);
            let (x, xe, nom) = if q == Calcul::Variance { (var, var_e, if en { "variance" } else { "variance" }) } else { (var.sqrt(), var_e.sqrt(), if en { "standard deviation" } else { "écart-type" }) };
            if en {
                format!("Mean = {} ; {nom} (population) = {} ; sample {nom} (n − 1) = {}\n{}", e(m), e(x), e(xe), reponse(en, &e(x)))
            } else {
                format!("Moyenne = {} ; {nom} (population) = {} ; {nom} d'un échantillon (n − 1) = {}\n{}", e(m), e(x), e(xe), reponse(en, &e(x)))
            }
        }
        Calcul::Quartiles => {
            if n < 4 {
                return None;
            }
            let t = rangees(v);
            let (bas, haut) = (&t[..n / 2], &t[n.div_ceil(2)..]);
            let (q1, q2, q3) = (mediane(bas), mediane(&t), mediane(haut));
            let r = format!("Q1 = {} ; Q2 = {} ; Q3 = {}", e(q1), e(q2), e(q3));
            if en {
                format!("Sorted values: {} → {r} (median of each half)\n{}", liste(&t, en), reponse(en, &r))
            } else {
                format!("Valeurs rangées : {} → {r} (médiane de chaque moitié)\n{}", liste(&t, en), reponse(en, &r))
            }
        }
        Calcul::Max | Calcul::Min => {
            let mut k = 0;
            for i in 1..n {
                if (q == Calcul::Max && v[i] > v[k]) || (q == Calcul::Min && v[i] < v[k]) {
                    k = i;
                }
            }
            // Deux fois la même valeur extrême : on les donne toutes.
            let egaux: Vec<usize> = (0..n).filter(|&i| v[i] == v[k]).collect();
            let mot = match (q, en) {
                (Calcul::Max, false) => "Le plus grand",
                (Calcul::Max, true) => "Largest",
                (_, false) => "Le plus petit",
                (_, true) => "Smallest",
            };
            match noms {
                Some(l) => {
                    let quoi: Vec<String> = egaux.iter().map(|&i| format!("{} ({})", l[i], e(v[i]))).collect();
                    let r: Vec<String> = egaux.iter().map(|&i| l[i].clone()).collect();
                    format!("{mot} : {}\n{}", quoi.join(", "), reponse(en, &r.join(if en { " and " } else { " et " })))
                }
                None => format!("{mot} : {}\n{}", e(v[k]), reponse(en, &e(v[k]))),
            }
        }
        Calcul::Tendance => {
            if n < 3 {
                return None;
            }
            let mx = (n as f64 - 1.0) / 2.0;
            let my = moyenne(v);
            let num: f64 = v.iter().enumerate().map(|(i, y)| (i as f64 - mx) * (y - my)).sum();
            let den: f64 = (0..n).map(|i| (i as f64 - mx).powi(2)).sum();
            let pente = num / den;
            let (a, b) = (v[0], v[n - 1]);
            let ev = if a != 0.0 { Some((b - a) / a.abs() * 100.0) } else { None };
            let stable = (pente * (n as f64 - 1.0)).abs() <= 0.02 * my.abs().max(1e-9);
            let sens = match (stable, pente > 0.0, en) {
                (true, _, false) => "stable",
                (true, _, true) => "flat",
                (false, true, false) => "hausse",
                (false, true, true) => "upward",
                (false, false, false) => "baisse",
                (false, false, true) => "downward",
            };
            let signe = |x: f64| if x > 0.0 { format!("+{}", e(x)) } else { e(x) };
            let ev = ev.map(|x| format!(" ({} %)", signe(x))).unwrap_or_default();
            if en {
                format!("Trend: {sens}. From {} to {}{ev}, about {} per period on average (least squares).\n{}", e(a), e(b), signe(pente), reponse(en, sens))
            } else {
                format!("Tendance : {sens}. De {} à {}{ev}, environ {} par période en moyenne (droite des moindres carrés).\n{}", e(a), e(b), signe(pente), reponse(en, sens))
            }
        }
        Calcul::Analyse => {
            if n < 3 {
                return None;
            }
            let t = rangees(v);
            let (s, m, md, et) = (somme(v), moyenne(v), mediane(v), variance(v).sqrt());
            let ou = |x: f64| noms.and_then(|l| v.iter().position(|y| *y == x).map(|i| format!(" ({})", l[i]))).unwrap_or_default();
            let (mn, mx) = (t[0], t[n - 1]);
            // Le coefficient de variation dit si les valeurs sont regroupées ou dispersées.
            let cv = if m != 0.0 { et / m.abs() * 100.0 } else { 0.0 };
            let disp = match (cv, en) {
                (c, false) if c < 10.0 => "valeurs très regroupées",
                (c, true) if c < 10.0 => "tightly grouped values",
                (c, false) if c < 30.0 => "dispersion moyenne",
                (c, true) if c < 30.0 => "moderate spread",
                (_, false) => "valeurs très dispersées",
                (_, true) => "widely spread values",
            };
            let mut r = if en {
                format!(
                    "Analysis of {n} values: total {}; mean {}; median {}; min {}{}; max {}{}; range {}; standard deviation {} (coefficient of variation {} %: {disp}).",
                    e(s), e(m), e(md), e(mn), ou(mn), e(mx), ou(mx), e(mx - mn), e(et), e(cv)
                )
            } else {
                format!(
                    "Analyse de {n} valeurs : total {} ; moyenne {} ; médiane {} ; min {}{} ; max {}{} ; étendue {} ; écart-type {} (coefficient de variation {} % : {disp}).",
                    e(s), e(m), e(md), e(mn), ou(mn), e(mx), ou(mx), e(mx - mn), e(et), e(cv)
                )
            };
            let court = if en { format!("mean {} ; median {} ; standard deviation {}", e(m), e(md), e(et)) } else { format!("moyenne {} ; médiane {} ; écart-type {}", e(m), e(md), e(et)) };
            let mut court = court;
            if temps
                && let Some(tr) = sur_liste(Calcul::Tendance, v, None, en, false)
            {
                let l = tr.lines().next().unwrap_or("");
                r.push('\n');
                r.push_str(l);
                let sens = tr.lines().last().and_then(|x| x.split_once(':')).map(|x| x.1.trim().to_string()).unwrap_or_default();
                court.push_str(&if en { format!(" ; trend {sens}") } else { format!(" ; tendance {sens}") });
            }
            r.push('\n');
            r.push_str(&reponse(en, &court));
            r
        }
        _ => return None,
    })
}

/// La demande parle d'une suite dans le temps (mois, années, semaines…) : la tendance a un sens.
fn dans_le_temps(p: &str, noms: Option<&[String]>) -> bool {
    const T: &[&str] = &[
        "mois", "mensuel", "mensuelle", "mensuelles", "mensuels", "month", "monthly", "annee", "annees", "annuel", "annuelle", "year", "years", "yearly",
        "annual", "semaine", "semaines", "hebdomadaire", "week", "weekly", "weeks", "trimestre", "trimestres", "quarter", "quarters", "jour", "jours",
        "quotidien", "day", "days", "daily", "evolution", "historique", "history", "janvier", "january", "lundi", "monday", "q1", "t1",
    ];
    let mots: Vec<&str> = p.split(|ch: char| !ch.is_alphanumeric()).collect();
    T.iter().any(|t| mots.contains(t))
        || noms.is_some_and(|l| l.iter().any(|x| T.contains(&plat(x).as_str()) || ["fevrier", "mars", "avril", "february", "march", "april", "mardi", "tuesday"].contains(&plat(x).as_str())))
}

/// Un tableau collé (CSV, points-virgules, tabulations ou barres) : le calcul par colonne.
fn tableau(texte: &str, p: &str, en: bool) -> Option<String> {
    let mots_tableau = ["colonne", "column", "tableau", "table", "csv"];
    if !mots_tableau.iter().any(|m| p.contains(m)) && calcul_demande(p) != Some(Calcul::Analyse) {
        return None;
    }
    let lignes: Vec<&str> = texte.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let mut meilleur: Option<(char, Vec<Vec<String>>)> = None;
    for sep in [';', '\t', '|', ','] {
        // Les lignes du tableau : le plus long bloc de lignes qui ont le même nombre de séparateurs (≥ 1).
        let mut bloc: Vec<Vec<String>> = Vec::new();
        let mut cur: Vec<Vec<String>> = Vec::new();
        for l in &lignes {
            let k = l.matches(sep).count();
            if k >= 1 && cur.first().is_none_or(|f| f.len() == k + 1) {
                cur.push(l.split(sep).map(|x| x.trim().to_string()).collect());
            } else {
                if cur.len() > bloc.len() {
                    bloc = std::mem::take(&mut cur);
                }
                cur.clear();
                if k >= 1 {
                    cur.push(l.split(sep).map(|x| x.trim().to_string()).collect());
                }
            }
        }
        if cur.len() > bloc.len() {
            bloc = cur;
        }
        if bloc.len() >= 3 && meilleur.as_ref().is_none_or(|(_, b)| bloc.len() > b.len()) {
            meilleur = Some((sep, bloc));
        }
    }
    let (sep, bloc) = meilleur?;
    let nombre = |s: &str| -> Option<f64> {
        let s: String = s.chars().filter(|ch| !matches!(ch, ' ' | '\u{a0}' | '\u{202f}' | '€' | '$' | '£' | '%')).collect();
        let s = if sep != ',' && !en { s.replace(',', ".") } else if en { s.replace(',', "") } else { s };
        s.parse::<f64>().ok()
    };
    let entete = bloc[0].iter().any(|x| nombre(x).is_none());
    let rangs = if entete { &bloc[1..] } else { &bloc[..] };
    if rangs.len() < 2 {
        return None;
    }
    let largeur = bloc[0].len();
    let noms_col: Vec<String> = (0..largeur).map(|j| if entete { bloc[0][j].clone() } else { format!("{} {}", if en { "column" } else { "colonne" }, j + 1) }).collect();
    let cols: Vec<usize> = (0..largeur).filter(|&j| rangs.iter().all(|r| nombre(&r[j]).is_some())).collect();
    if cols.is_empty() {
        return None;
    }
    // La première colonne de texte donne le nom des lignes (« A », « nord »).
    let nom_ligne = (0..largeur).find(|j| !cols.contains(j));
    let q = calcul_demande(p);
    let mut lignes_rep = Vec::new();
    let mut courtes = Vec::new();
    for &j in &cols {
        let v: Vec<f64> = rangs.iter().map(|r| nombre(&r[j]).unwrap()).collect();
        let e = |x: f64| ecrire(x, en, 2);
        let (t, m) = (somme(&v), moyenne(&v));
        let ligne = match q {
            Some(Calcul::Total) => {
                courtes.push(e(t));
                format!("{} : total {}", noms_col[j], e(t))
            }
            Some(Calcul::Moyenne) => {
                courtes.push(e(m));
                format!("{} : {} {}", noms_col[j], if en { "mean" } else { "moyenne" }, e(m))
            }
            Some(Calcul::Mediane) => {
                courtes.push(e(mediane(&v)));
                format!("{} : {} {}", noms_col[j], if en { "median" } else { "médiane" }, e(mediane(&v)))
            }
            Some(Calcul::EcartType) => {
                courtes.push(e(variance(&v).sqrt()));
                format!("{} : {} {}", noms_col[j], if en { "standard deviation" } else { "écart-type" }, e(variance(&v).sqrt()))
            }
            Some(q @ (Calcul::Max | Calcul::Min)) => {
                let k = (0..v.len()).reduce(|a, b| if (q == Calcul::Max) == (v[b] > v[a]) && v[b] != v[a] { b } else { a })?;
                let qui = nom_ligne.map(|c| format!(" ({})", rangs[k][c])).unwrap_or_default();
                courtes.push(e(v[k]));
                format!("{} : {} {}{qui}", noms_col[j], if q == Calcul::Max { "max" } else { "min" }, e(v[k]))
            }
            _ => {
                let (mn, mx) = (rangees(&v)[0], rangees(&v)[v.len() - 1]);
                let qui = |x: f64| nom_ligne.and_then(|c| v.iter().position(|y| *y == x).map(|k| format!(" ({})", rangs[k][c]))).unwrap_or_default();
                let (md, et) = (mediane(&v), variance(&v).sqrt());
                if en {
                    format!("{} : total {}, mean {}, median {}, min {}{}, max {}{}, standard deviation {}", noms_col[j], e(t), e(m), e(md), e(mn), qui(mn), e(mx), qui(mx), e(et))
                } else {
                    format!("{} : total {}, moyenne {}, médiane {}, min {}{}, max {}{}, écart-type {}", noms_col[j], e(t), e(m), e(md), e(mn), qui(mn), e(mx), qui(mx), e(et))
                }
            }
        };
        lignes_rep.push(ligne);
    }
    // Une analyse : la corrélation entre chaque paire de colonnes de chiffres (au moins 3 lignes).
    if matches!(q, None | Some(Calcul::Analyse | Calcul::Correlation)) && rangs.len() >= 3 {
        for (a, &i) in cols.iter().enumerate() {
            for &j in &cols[a + 1..] {
                let x: Vec<f64> = rangs.iter().map(|r| nombre(&r[i]).unwrap()).collect();
                let y: Vec<f64> = rangs.iter().map(|r| nombre(&r[j]).unwrap()).collect();
                if let Some(r) = pearson(&x, &y) {
                    let mot = force_corr(r, en);
                    lignes_rep.push(if en {
                        format!("Correlation {} / {} : r = {} ({mot})", noms_col[i], noms_col[j], ecrire(r, en, 3))
                    } else {
                        format!("Corrélation {} / {} : r = {} ({mot})", noms_col[i], noms_col[j], ecrire(r, en, 3))
                    });
                    if q == Some(Calcul::Correlation) {
                        courtes.push(ecrire(r, en, 3));
                    }
                }
            }
        }
    }
    let mut r = lignes_rep.join("\n");
    if !courtes.is_empty() {
        r.push('\n');
        r.push_str(&reponse(en, &courtes.join(if en { ", " } else { " ; " })));
    }
    Some(r)
}

/// « De 1 200 € à 1 500 € » : l'évolution en pourcentage.
fn evolution(v: &[f64], p: &str, en: bool) -> Option<String> {
    let [a, b] = v else { return None };
    if *a == 0.0 {
        return None;
    }
    let x = (b - a) / a.abs() * 100.0;
    let e = |x: f64| ecrire(x, en, 2);
    let baisse_demandee = ["baisse", "diminu", "decrease", "drop", "fall", "fell", "decline", "reduc", "perdu", "lost", "lose"].iter().any(|m| p.contains(m));
    let hausse_demandee = ["augment", "hausse", "increase", "rise", "rose", "grow", "grew", "gagne", "gain"].iter().any(|m| p.contains(m));
    let calc = format!("({} − {}) ÷ {} × 100 = {} %", e(*b), e(*a), e(*a), if x > 0.0 { format!("+{}", e(x)) } else { e(x) });
    // « De combien a-t-il baissé ? » : la baisse en positif ; sinon le signe.
    let r = if (baisse_demandee && x < 0.0 && !hausse_demandee) || (hausse_demandee && x > 0.0 && !baisse_demandee) {
        format!("{} %", e(x.abs()))
    } else if x > 0.0 {
        format!("+{} %", e(x))
    } else {
        format!("{} %", e(x))
    };
    let mot = match (x >= 0.0, en) {
        (true, false) => "hausse",
        (false, false) => "baisse",
        (true, true) => "increase",
        (false, true) => "decrease",
    };
    Some(format!("{calc} ({mot})\n{}", reponse(en, &r)))
}

/// Le taux de croissance annuel moyen : (fin ÷ début)^(1/n) − 1.
fn croissance(n: &[Nombre], c: &[char], p: &str, en: bool) -> Option<String> {
    let annees: Vec<f64> = n.iter().filter(|x| x.annee).map(|x| x.v).collect();
    // La durée : « sur 3 ans », « over 3 years » (le nombre suivi de « an », « ans », « années », « year(s) »).
    let mut duree: Option<(usize, f64)> = None;
    for (k, x) in n.iter().enumerate() {
        let apres: String = c[x.fin..].iter().take(10).collect::<String>().to_lowercase();
        let apres = plat(apres.trim_start());
        if !x.annee && ["ans", "an ", "an.", "an?", "annee", "year"].iter().any(|m| apres.starts_with(m)) {
            duree = Some((k, x.v));
        }
    }
    let valeurs: Vec<f64> = n.iter().enumerate().filter(|(k, x)| !x.annee && duree.is_none_or(|d| d.0 != *k)).map(|(_, x)| x.v).collect();
    let periodes = match (duree, annees.as_slice()) {
        (Some((_, d)), _) => d,
        (None, [a, b]) => (b - a).abs(),
        _ => return evolution(&valeurs, p, en),
    };
    let [a, b] = valeurs.as_slice() else { return None };
    if *a <= 0.0 || *b <= 0.0 || periodes <= 0.0 {
        return None;
    }
    let t = ((b / a).powf(1.0 / periodes) - 1.0) * 100.0;
    let e = |x: f64| ecrire(x, en, 2);
    let r = format!("{} %", e(t));
    let calc = format!("({} ÷ {})^(1/{}) − 1 = {r}", e(*b), e(*a), e(periodes));
    if en {
        Some(format!("Average annual growth rate: {calc} per year\n{}", reponse(en, &r)))
    } else {
        Some(format!("Taux de croissance annuel moyen : {calc} par an\n{}", reponse(en, &r)))
    }
}

/// Le coefficient de Pearson, `None` si une série est constante.
fn pearson(x: &[f64], y: &[f64]) -> Option<f64> {
    let (mx, my) = (moyenne(x), moyenne(y));
    let sxy: f64 = x.iter().zip(y).map(|(a, b)| (a - mx) * (b - my)).sum();
    let sxx: f64 = x.iter().map(|a| (a - mx).powi(2)).sum();
    let syy: f64 = y.iter().map(|b| (b - my).powi(2)).sum();
    (sxx > 0.0 && syy > 0.0).then(|| sxy / (sxx * syy).sqrt())
}

/// « positive forte », « negative weak »…
fn force_corr(r: f64, en: bool) -> String {
    let f = match (r.abs(), en) {
        (a, false) if a >= 0.99 => "parfaite",
        (a, true) if a >= 0.99 => "perfect",
        (a, false) if a >= 0.7 => "forte",
        (a, true) if a >= 0.7 => "strong",
        (a, false) if a >= 0.3 => "moyenne",
        (a, true) if a >= 0.3 => "moderate",
        (_, false) => "faible",
        (_, true) => "weak",
    };
    match (r >= 0.0, en) {
        (true, false) => format!("positive {f}"),
        (false, false) => format!("négative {f}"),
        (true, true) => format!("{f} positive"),
        (false, true) => format!("{f} negative"),
    }
}

/// La corrélation (Pearson) entre deux séries de même longueur.
fn correlation(c: &[char], n: &[Nombre], en: bool) -> Option<String> {
    let g: Vec<Vec<f64>> = groupes(c, n).into_iter().filter(|g| g.len() >= 3).collect();
    let (x, y) = match g.as_slice() {
        [.., x, y] if x.len() == y.len() => (x.clone(), y.clone()),
        // Une seule série de longueur paire : « (1, 10), (2, 20)… » → pas sûr : rien.
        _ => return None,
    };
    let (mx, my) = (moyenne(&x), moyenne(&y));
    let sxy: f64 = x.iter().zip(&y).map(|(a, b)| (a - mx) * (b - my)).sum();
    let sxx: f64 = x.iter().map(|a| (a - mx).powi(2)).sum();
    let syy: f64 = y.iter().map(|b| (b - my).powi(2)).sum();
    if sxx == 0.0 || syy == 0.0 {
        return None;
    }
    let r = sxy / (sxx * syy).sqrt();
    let force = match (r.abs(), en) {
        (a, false) if a >= 0.99 => "parfaite",
        (a, true) if a >= 0.99 => "perfect",
        (a, false) if a >= 0.7 => "forte",
        (a, true) if a >= 0.7 => "strong",
        (a, false) if a >= 0.3 => "moyenne",
        (a, true) if a >= 0.3 => "moderate",
        (_, false) => "faible",
        (_, true) => "weak",
    };
    let sens = match (r >= 0.0, en) {
        (true, false) => "positive",
        (false, false) => "négative",
        (true, true) => "positive",
        (false, true) => "negative",
    };
    let pente = sxy / sxx;
    let r_s = ecrire(r, en, 3);
    let pe = ecrire(pente, en, 2);
    if en {
        Some(format!("Pearson correlation r = {r_s}: {force} {sens} correlation (r² = {}). Each +1 in the first series goes with about {pe} in the second.\n{}", ecrire(r * r, en, 3), reponse(en, &r_s)))
    } else {
        Some(format!("Corrélation de Pearson r = {r_s} : corrélation {sens} {force} (r² = {}). Chaque +1 de la première série va avec environ {pe} de la seconde.\n{}", ecrire(r * r, en, 3), reponse(en, &r_s)))
    }
}

/// La moyenne pondérée : des paires (valeur, poids) dans l'ordre.
fn ponderee(c: &[char], n: &[Nombre], en: bool) -> Option<String> {
    let v: Vec<&Nombre> = n.iter().filter(|x| !x.annee).collect();
    if v.len() < 4 || v.len() % 2 == 1 {
        return None;
    }
    // « coefficient 2 : 12 » : le poids d'abord si le mot du poids est juste avant le premier nombre.
    let avant: String = plat(&c[..v[0].debut].iter().collect::<String>());
    let poids_d_abord = ["coefficient", "coef", "coeff", "weight", "poids"].iter().any(|m| avant.trim_end().trim_end_matches(|ch: char| !ch.is_alphanumeric()).ends_with(m));
    let paires: Vec<(f64, f64)> = v.chunks(2).map(|p| if poids_d_abord { (p[1].v, p[0].v) } else { (p[0].v, p[1].v) }).collect();
    let sp: f64 = paires.iter().map(|p| p.1).sum();
    if sp <= 0.0 || paires.iter().any(|p| p.1 < 0.0) {
        return None;
    }
    let s: f64 = paires.iter().map(|p| p.0 * p.1).sum();
    let e = |x: f64| ecrire(x, en, 2);
    let haut = paires.iter().map(|p| format!("{} × {}", e(p.0), e(p.1))).collect::<Vec<_>>().join(" + ");
    let bas = paires.iter().map(|p| e(p.1)).collect::<Vec<_>>().join(" + ");
    let m = s / sp;
    Some(format!(
        "{} : ({haut}) ÷ ({bas}) = {} ÷ {} = {}\n{}",
        if en { "Weighted mean" } else { "Moyenne pondérée" },
        e(s),
        e(sp),
        e(m),
        reponse(en, &e(m))
    ))
}

/// La réponse exacte à une demande de statistique, ou `None` si ce n'en est pas une sûre. Une question
/// suivie d'un texte joint (« Quel est le total de la note de frais ?\n\nNote de frais : taxi 32,40 €… ») reçoit
/// la réponse seule, sans le détail du calcul : on lui demande une valeur lue dans le texte.
pub fn repondre(demande: &str) -> Option<String> {
    let r = repondre_detaille(demande)?;
    // Un texte joint (plusieurs lignes, la question avant ou après), hors tableau : la valeur seule.
    // (« Quel est le total ? Note de frais : taxi 32,40 €… » : des chiffres après le point d'interrogation.)
    let joint = demande.find('?').is_some_and(|k| demande[k..].chars().any(|ch| ch.is_ascii_digit()));
    if joint && r.lines().count() == 2 {
        let fin = r.lines().last()?.split_once(':').map(|x| x.1.trim().to_string())?;
        return Some(fin);
    }
    Some(r)
}

/// La demande est en anglais : la détection commune, ou des mots anglais de statistique sans mot français.
fn en_anglais(demande: &str) -> bool {
    if crate::outils::anglais(demande) {
        return true;
    }
    let p = plat(demande);
    let mots: Vec<&str> = p.split(|ch: char| !ch.is_alphanumeric()).collect();
    let a = |l: &[&str]| l.iter().filter(|m| mots.contains(m)).count();
    let en = a(&["analyze", "analyse", "these", "this", "sales", "monthly", "average", "mean", "median", "range", "values", "numbers", "data", "trend", "weekly", "yearly", "scores", "costs", "revenue", "growth", "rate", "between", "correlation", "statistics", "summary", "give", "show"]);
    let fr = a(&["les", "des", "ces", "ce", "cette", "de", "du", "la", "le", "quel", "quelle", "moyenne", "ventes", "mensuelles", "donne", "fais", "voici", "mes", "nos", "entre", "et", "valeurs", "chiffres"]);
    en >= 2 && fr == 0
}

fn repondre_detaille(demande: &str) -> Option<String> {
    // Une autre tâche sur un texte (résumer, traduire, rédiger, corriger) : pas un calcul.
    let consigne = plat(demande.trim_start().lines().next().unwrap_or(""));
    if [
        "resume", "resumer", "summar", "tradui", "translat", "redige", "rediger", "ecris", "ecrire", "write", "draft", "corrige", "correct", "reformul",
        "rephrase", "rewrite", "extrai", "extract", "classify",
    ]
    .iter()
    .any(|m| consigne.split(|ch: char| !ch.is_alphanumeric()).any(|w| w.starts_with(m)))
    {
        return None;
    }
    let en = en_anglais(demande);
    let p = format!(" {} ", plat(demande).replace(['-', '\'', '’'], " ").split_whitespace().collect::<Vec<_>>().join(" "));
    // Un tableau collé : les colonnes (« Compute column totals: » suffit).
    if demande.lines().filter(|l| !l.trim().is_empty()).count() >= 3
        && (calcul_demande(&p).is_some() || [" stat", "resume", "summar", "analyse", "analyze", "analyse"].iter().any(|m| p.contains(m)))
        && let Some(r) = tableau(demande, &p, en)
    {
        return Some(r);
    }
    let q = calcul_demande(&p)?;
    if probleme_redige(&p) {
        return None;
    }
    // Un objet JSON demandé : c'est au format JSON de répondre, avec toutes ses clés.
    if p.contains("json") {
        return None;
    }
    // Des heures (« 14:20 ») : pas une liste de valeurs.
    let cs: Vec<char> = demande.chars().collect();
    if (1..cs.len().saturating_sub(2)).any(|i| cs[i] == ':' && cs[i - 1].is_ascii_digit() && cs[i + 1].is_ascii_digit() && cs[i + 2].is_ascii_digit()) {
        return None;
    }
    // Un long texte joint (document, ticket) : pas une liste à calculer.
    if demande.chars().count() > 600 {
        return None;
    }
    let c: Vec<char> = demande.chars().collect();
    let n = lire_nombres(&c, en);
    // Un total déjà écrit dans les données (« Total 2,15 » d'un ticket) : ce n'est pas à nous.
    if p.contains(" total ") && n.len() >= 2 && etiquettes(&c, &n).is_some_and(|l| l.iter().any(|x| matches!(plat(x).as_str(), "total" | "ttc" | "sous"))) {
        return None;
    }
    match q {
        Calcul::Correlation => correlation(&c, &n, en),
        Calcul::Ponderee => {
            if !en_liste(&c, &n, 2) {
                return None;
            }
            ponderee(&c, &n, en)
        }
        Calcul::Croissance => croissance(&n, &c, &p, en),
        Calcul::Evolution => {
            // « augmente de 20 %, puis baisse de 20 % » : des taux, pas deux valeurs à comparer.
            // Des degrés Celsius ou Fahrenheit n'ont pas de zéro vrai : un pourcentage d'écart n'y a pas de sens.
            if n.iter().any(|x| c[x.fin..].iter().find(|ch| !ch.is_whitespace()).is_some_and(|ch| matches!(ch, '%' | '°'))) || p.contains(" degre") || p.contains(" degree") {
                return None;
            }
            let v: Vec<f64> = n.iter().filter(|x| !x.annee).map(|x| x.v).collect();
            evolution(&v, &p, en)
        }
        _ => {
            let mut d: Vec<Nombre> = n.into_iter().filter(|x| !x.annee).collect();
            // « Les ventes de nos 4 magasins sont 12 000, 15 500, 9 800 et 14 200 » : le premier nombre compte les autres.
            if d.len() >= 3 && d[0].v == (d.len() - 1) as f64 && !en_liste(&c, &d, 1) && en_liste(&c, &d[1..], 1) {
                d.remove(0);
            }
            if !en_liste(&c, &d, 1) {
                return None;
            }
            let v: Vec<f64> = d.iter().map(|x| x.v).collect();
            // Le total n'a de sens qu'avec au moins deux valeurs ; le plus grand et le plus petit, avec des étiquettes si elles existent.
            let noms = if matches!(q, Calcul::Max | Calcul::Min | Calcul::Analyse) { etiquettes(&c, &d) } else { None };
            let temps = dans_le_temps(&p, noms.as_deref());
            sur_liste(q, &v, noms.as_deref(), en, temps)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::repondre;

    fn derniere(d: &str) -> String {
        let r = repondre(d).unwrap_or_else(|| panic!("silence : {d}"));
        let l = r.lines().last().unwrap();
        l.split_once(':').map_or(l, |x| x.1).trim().replace('\u{202f}', " ")
    }

    #[test]
    fn listes_fr_en() {
        assert_eq!(derniere("Quelle est la moyenne de 12, 15, 9 et 20 ?"), "14");
        assert_eq!(derniere("What is the average of 4, 8, 15 and 23?"), "12.5");
        assert_eq!(derniere("Calcule la médiane de 3, 9, 4, 7, 1."), "4");
        assert_eq!(derniere("What is the median of 10, 2, 8, 6?"), "7");
        assert_eq!(derniere("Quel est le mode de 2, 3, 3, 5, 7, 3, 2 ?"), "3");
        assert_eq!(derniere("Quelle est l'étendue de 18, 4, 11, 25 ?"), "21");
        assert_eq!(derniere("What is the range of 7, 19, 3, 12?"), "16");
        assert_eq!(derniere("Calcule la variance de 2, 4, 4, 4, 5, 5, 7, 9."), "4");
        assert_eq!(derniere("What is the standard deviation of 2, 4, 4, 4, 5, 5, 7, 9?"), "2");
        assert_eq!(derniere("Donne l'écart-type de 10, 12, 14."), "1,63");
        assert_eq!(derniere("Quels sont les quartiles de 1, 3, 5, 7, 9, 11, 13 ?"), "Q1 = 3 ; Q2 = 7 ; Q3 = 11");
        assert_eq!(derniere("Moyenne de 2,5 ; 3,5 et 4"), "3,33");
        assert_eq!(derniere("Mean of 1.5, 2.5, 3.5"), "2.5");
        assert_eq!(derniere("Quel est le plus grand nombre parmi 45, 82, 17, 66 ?"), "82");
        assert_eq!(derniere("What is the smallest of 34, 12, 56, 9, 21?"), "9");
    }

    #[test]
    fn evolutions_et_ponderees() {
        assert_eq!(derniere("Mes ventes sont passées de 1200 € à 1500 €. Quelle est l'évolution en pourcentage ?"), "+25 %");
        assert_eq!(derniere("Sales went from 800 to 680. What is the percentage change?"), "-15 %");
        assert_eq!(derniere("Le chiffre d'affaires était de 50 000 € en 2022 et 60 500 € en 2024. Quel est le taux de croissance annuel moyen ?"), "10 %");
        assert_eq!(derniere("Revenue grew from 100,000 to 133,100 over 3 years. What is the annual growth rate?"), "10 %");
        assert_eq!(derniere("Le prix est passé de 80 € à 100 €. De combien de pourcent a-t-il augmenté ?"), "25 %");
        assert_eq!(derniere("The price dropped from 250 to 200. By what percent did it decrease?"), "20 %");
        assert_eq!(derniere("Calcule la moyenne pondérée : 12 coefficient 2, 15 coefficient 3, 8 coefficient 1."), "12,83");
        assert_eq!(derniere("Weighted average of 80 (weight 3), 90 (weight 2) and 70 (weight 5)?"), "77");
    }

    #[test]
    fn donnees_etiquetees_et_tableaux() {
        assert_eq!(derniere("Quel est le total des ventes : janvier 1200, février 1350, mars 980 ?"), "3 530");
        assert_eq!(derniere("Total of these expenses: rent 900, food 350, transport 120, internet 40."), "1 410");
        assert_eq!(derniere("Quel mois a les meilleures ventes ? janvier 1200, février 1350, mars 980"), "février");
        assert_eq!(derniere("Which product sold the least? A: 340, B: 125, C: 410"), "B");
        assert_eq!(derniere("Voici mes ventes par mois : 120, 135, 150, 170, 190. Quelle est la tendance ?"), "hausse");
        assert_eq!(derniere("Here are monthly costs: 500, 480, 455, 430. What is the trend?"), "downward");
        assert_eq!(derniere("Moyenne par colonne de ce tableau :\nproduit;prix;quantité\nA;10;5\nB;20;3\nC;30;1"), "20 ; 3");
        assert_eq!(derniere("Compute column totals:\nregion,q1,q2\nnord,100,120\nsud,80,90"), "180, 210");
        assert_eq!(derniere("Quelle est la corrélation entre la pub et les ventes ? pub : 1, 2, 3, 4, 5 ; ventes : 10, 20, 30, 40, 50"), "1");
        assert_eq!(derniere("Correlation between hours studied 1, 2, 3, 4 and scores 50, 60, 70, 90?"), "0.983");
    }

    #[test]
    fn problemes_rediges() {
        assert_eq!(derniere("Une classe a eu 12, 14, 9, 16 et 11 au contrôle. Quelle est la moyenne de la classe ?"), "12,4");
        assert_eq!(derniere("Tom scored 85, 90 and 78 on three tests. What is his average score?"), "84.33");
        assert_eq!(derniere("Un magasin a vendu 40 articles lundi, 55 mardi et 25 mercredi. Combien en moyenne par jour ?"), "40");
        assert_eq!(derniere("A worker earns 120, 150, 130, 160 and 140 dollars per day. What is the mean daily pay?"), "140");
        assert_eq!(derniere("Les ventes de nos 4 magasins sont 12 000, 15 500, 9 800 et 14 200 €. Quel est l'écart-type ?"), "2 171,84");
        assert_eq!(derniere("Léo a 10 ans, Jade 7 ans et Sacha 4 ans. Qui est le plus jeune ?"), "Sacha");
        assert_eq!(repondre("Quel est le total de la note de frais ?\n\nNote de frais : taxi 32,40 €, déjeuner 18,90 €, train 64,00 €.").as_deref(), Some("115,3"));
        assert_eq!(derniere("Quel jour a-t-il vendu le plus ? Il a vendu 40 articles lundi, 55 mardi et 25 mercredi."), "mardi");
    }

    #[test]
    fn analyses() {
        let r = repondre("Analyse ces ventes mensuelles : 120, 135, 150, 170, 190.").unwrap();
        assert!(r.contains("moyenne 153") && r.contains("Tendance : hausse"), "{r}");
        let r = repondre("Analyze these monthly sales: 120, 135, 150, 170, 190.").unwrap();
        assert!(r.contains("mean 153") && r.contains("Trend: upward"), "{r}");
        let r = repondre("Fais une analyse statistique de 12, 15, 9, 16, 11.").unwrap();
        assert!(r.contains("moyenne 12,6") && r.contains("médiane 12") && !r.contains("Tendance"), "{r}");
        let r = repondre("Analyse ce tableau :\nmois;ventes;couts\njanvier;1200;800\nfévrier;1350;900\nmars;980;850").unwrap();
        assert!(r.contains("max 1\u{202f}350 (février)") && r.contains("Corrélation ventes / couts"), "{r}");
        let r = repondre("Analyse : janvier 1200, février 1350, mars 980, avril 1500").unwrap();
        assert!(r.contains("max 1\u{202f}500 (avril)") && r.contains("Tendance"), "{r}");
    }

    #[test]
    fn se_tait_hors_statistique() {
        for d in [
            "Combien font 12 × 7 ?",
            "Une voiture roule 45 minutes à 80 km/h, puis 30 minutes à 100 km/h. Quelle distance totale a-t-elle parcourue, en km ?",
            "Léo a eu 12, 14 et 9 à ses trois premiers contrôles. Quelle note doit-il obtenir au quatrième pour avoir 12 de moyenne ?",
            "Un cycliste parcourt 42 km en 1 h 45. Quelle est sa vitesse moyenne ?",
            "Quel est le total du ticket ?\nPain 1,20\nLait 0,95\nTotal 2,15",
            "Peter bought 20 popsicles at $0.25 each and 4 bars at $0.50 each. How much did he spend in total?",
            "Bonjour, comment vas-tu ?",
            "Analyse ce contrat de location et dis-moi s'il est équilibré.",
            "Analyze this sentence: the cat sat on the mat.",
            "Summarize this email: the most boxes arrive on April 16, 3 on Monday and 5 on Friday.",
            "Combien de pattes ont, au total, 3 poules et 2 lapins ?",
            "Return a JSON object with keys mean and max for 4, 8, 15.",
            "I start at 14:20 and stop at 16:05. What is the largest gap?",
            "Un prix augmente de 10 %, puis baisse de 10 %. Quelle est l'évolution en pourcentage ?",
            "Une chambre coûte 85 € la nuit. Combien paie-t-on pour 4 nuits, avec une remise de 10 € sur le total ?",
        ] {
            assert!(repondre(d).is_none(), "{d} → {:?}", repondre(d));
        }
    }
}
