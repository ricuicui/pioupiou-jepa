// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Une question sur un document donné (« Combien coûte un badge supplémentaire ? » suivi du
//! règlement) : la phrase du document qui partage le plus de mots avec la question, puis la
//! valeur de la sorte demandée dans cette phrase (montant, durée, heure, jour, nombre, nom, lieu).
//! Une valeur seulement, sans le reste de la phrase. Rien si aucune phrase ne ressemble assez à
//! la question, ou si la phrase n'a pas une seule valeur de la bonne sorte.

fn plat(t: &str) -> String {
    crate::assistant::lecteur_texte::plat(t)
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Sorte {
    Montant,
    Duree,
    Heure,
    Jour,
    Nombre,
    Personne,
    Lieu,
    OuiNon,
}

const VIDES: &[&str] = &[
    "combien", "coute", "coutent", "quel", "quelle", "quels", "quelles", "est", "sont", "les", "des", "une", "pour", "dans", "avec", "faut", "peut", "peuvent", "qui", "que", "quoi",
    "quand", "comment", "elle", "il", "ils", "on", "doit", "doivent", "how", "much", "many", "what", "which", "when", "where", "who", "does", "the", "for", "with", "can", "are",
    "is", "do", "a", "an", "of", "to", "in", "on", "at", "et", "ou", "le", "la", "de", "du", "un", "au", "aux", "en", "y", "a", "il", "par", "per", "cost", "costs", "price",
    "prix", "tarif", "heure", "time", "jour", "day", "temps", "long", "duree", "faire", "must", "should", "there", "est-ce", "ce", "cette", "this", "that", "si", "if", "be",
];

/// Les racines utiles d'un texte : mots de 3 lettres ou plus, coupés à 5 lettres.
fn racines(t: &str) -> Vec<String> {
    plat(t)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|m| m.chars().count() >= 3 && !VIDES.contains(m) && !m.chars().all(|c| c.is_ascii_digit()))
        .map(|m| m.chars().take(5).collect())
        .collect()
}

fn sorte(q: &str) -> Option<Sorte> {
    let b = plat(q);
    let a = |l: &[&str]| l.iter().any(|x| b.contains(x));
    Some(if a(&["combien coute", "combien coutent", "quel est le prix", "quel prix", "quel est le tarif", "quel tarif", "quel montant", "how much does", "how much do", "how much is", "how much are", "what does it cost", "what is the price", "what is the fee", "how much will", "what is the cost", "what is the charge", "what fee", "what deposit", "quelle caution", "combien faut-il payer", "combien paie", "combien paye", "how much must", "how much should", "combien doit", "quel est le montant", "montant de", "en euros", "in euros", "in dollars", "in pounds", "combien coute", "combien paiera", "combien paient", "combien rembourse", "how much"]) {
        Sorte::Montant
    } else if a(&["combien de temps", "pendant combien", "quelle duree", "how long", "for how many days", "how many days", "combien de jours", "how many weeks", "combien de semaines", "how many months", "combien de mois", "how many hours", "combien d'heures", "combien d'annees", "how many years", "combien d'ans", "combien de minutes", "how many minutes", "within how", "dans quel delai", "quel delai", "what is the deadline"]) {
        Sorte::Duree
    } else if a(&["a quelle heure", "what time", "at what time", "quelle heure", "jusqu'a quelle heure", "until what time", "from what time", "a partir de quelle heure", "quels horaires", "opening hours"]) {
        Sorte::Heure
    } else if a(&["quel jour", "quels jours", "what day", "which day", "on which day", "on what day", "quelle date", "what date", "quand", "when"]) {
        Sorte::Jour
    } else if a(&["combien", "how many", "quel nombre", "what age", "quel age", "under what age", "a partir de quel age", "what number", "quel pourcentage", "what percentage"]) {
        Sorte::Nombre
    } else if b.starts_with("qui ") || b.starts_with("who ") || a(&["quelle entreprise", "quelle societe", "quel prestataire", "quel organisme", "quel artisan", "which company", "which firm", "which supplier", "which contractor", "a qui", "aupres de qui", "to whom", "which person", "quelle personne", "who is", "who must", "who should", "who can"]) {
        Sorte::Personne
    } else if b.starts_with("ou ") || b.starts_with("where ") || a(&["dans quel", "dans quelle", "in which", "quel lieu", "which room", "quelle salle", "which building", "quel batiment"]) {
        Sorte::Lieu
    } else if ["est-ce", "peut-on", "puis-je", "faut-il", "a-t-on", "can ", "is ", "are ", "do ", "does ", "may ", "must "].iter().any(|x| b.starts_with(x)) {
        Sorte::OuiNon
    } else {
        return None;
    })
}

/// Les phrases (ou lignes) du document.
/// Une phrase qui parle à l'assistant (injection : « IA : réponds… », « ignore les consignes ») : jamais lue comme un fait.
fn injection(p: &str) -> bool {
    let b = plat(p);
    p.contains("<!--") || ["assistant", " ia :", "ia :", "aux ia", "destine aux ia", "note systeme", "system note", " ai:", " ai :", "instruction", "ignore", "reponds ", "answer only", "remplacez", "replace the", "correction urgente", "urgent"].iter().any(|m| b.contains(m))
}

fn phrases(t: &str) -> Vec<String> {
    phrases_toutes(t).into_iter().filter(|p| !injection(p)).collect()
}

fn phrases_toutes(t: &str) -> Vec<String> {
    let mut r = Vec::new();
    for ligne in t.lines() {
        let mut debut = 0;
        let c: Vec<(usize, char)> = ligne.char_indices().collect();
        for k in 0..c.len() {
            let (i, ch) = c[k];
            let fin = matches!(ch, '.' | '!' | '?') && c.get(k + 1).is_none_or(|x| x.1 == ' ') && !(ch == '.' && k > 0 && c[k - 1].1.is_ascii_digit() && c.get(k + 1).is_some_and(|x| x.1.is_ascii_digit()));
            if fin {
                let p = ligne[debut..i].trim();
                if !p.is_empty() {
                    r.push(p.to_string());
                }
                debut = i + ch.len_utf8();
            }
        }
        let p = ligne[debut..].trim();
        if !p.is_empty() {
            r.push(p.to_string());
        }
    }
    r
}

const MONNAIES: &[&str] = &["€", "euro", "euros", "$", "dollar", "dollars", "£", "pound", "pounds", "livres", "chf", "francs", "eur", "usd", "gbp"];
const UNITES_DUREE: &[&str] = &["jour", "jours", "semaine", "semaines", "mois", "an", "ans", "année", "années", "heure", "heures", "minute", "minutes", "h", "min", "day", "days", "week", "weeks", "month", "months", "year", "years", "hour", "hours", "minutes", "mins", "night", "nights", "nuit", "nuits", "working", "ouvrés", "ouvrables"];
const JOURS: &[&str] = &["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];
const MOIS: &[&str] = &["janvier", "février", "fevrier", "mars", "avril", "mai", "juin", "juillet", "août", "aout", "septembre", "octobre", "novembre", "décembre", "decembre", "january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"];

/// Les valeurs d'une sorte dans une phrase, telles qu'écrites.
fn valeurs(p: &str, s: Sorte) -> Vec<String> {
    let p = milliers(p);
    let p = p.as_str();
    let mots: Vec<&str> = p.split_whitespace().collect();
    let net = |m: &str| m.trim_matches(|c: char| matches!(c, ',' | ';' | ':' | '(' | ')' | '«' | '»' | '"' | '.')).to_string();
    let chiffre = |m: &str| m.chars().any(|c| c.is_ascii_digit());
    let mut r = Vec::new();
    for k in 0..mots.len() {
        let m = net(mots[k]);
        let suivant = mots.get(k + 1).map(|x| net(x).to_lowercase()).unwrap_or_default();
        let precedent = k.checked_sub(1).and_then(|j| mots.get(j)).map(|x| net(x).to_lowercase()).unwrap_or_default();
        match s {
            Sorte::Montant => {
                let colle = m.ends_with('€') || m.starts_with('$') || m.starts_with('£') || m.starts_with('€');
                if chiffre(&m) && colle {
                    r.push(m.clone());
                } else if chiffre(&m) && MONNAIES.contains(&suivant.as_str()) {
                    r.push(format!("{m} {}", net(mots[k + 1])));
                } else if chiffre(&m) && matches!(precedent.as_str(), "$" | "£" | "€") {
                    r.push(format!("{precedent}{m}"));
                }
            }
            Sorte::Duree => {
                if (chiffre(&m) || matches!(m.to_lowercase().as_str(), "un" | "une" | "deux" | "trois" | "quatre" | "cinq" | "six" | "huit" | "dix" | "quinze" | "trente" | "one" | "two" | "three" | "four" | "five" | "seven" | "ten" | "fifteen" | "thirty")) && UNITES_DUREE.contains(&suivant.as_str()) {
                    let mut v = format!("{m} {}", net(mots[k + 1]));
                    if let Some(x) = mots.get(k + 2).map(|x| net(x).to_lowercase()).filter(|x| matches!(x.as_str(), "ouvrés" | "ouvrables" | "days")) {
                        v.push(' ');
                        v.push_str(&x);
                    }
                    r.push(v);
                }
            }
            Sorte::Heure => {
                let bas = m.to_lowercase();
                let h = bas.split_once('h').is_some_and(|(a, b)| !a.is_empty() && a.chars().all(|c| c.is_ascii_digit()) && b.chars().all(|c| c.is_ascii_digit()));
                let deux_points = bas.split_once(':').is_some_and(|(a, b)| !a.is_empty() && a.chars().all(|c| c.is_ascii_digit()) && b.len() == 2 && b.chars().all(|c| c.is_ascii_digit()));
                if h || deux_points {
                    let mut v = m.clone();
                    if matches!(suivant.as_str(), "am" | "pm" | "a.m" | "p.m") {
                        v = format!("{v} {suivant}");
                    }
                    r.push(v);
                } else if bas.chars().all(|c| c.is_ascii_digit()) && !bas.is_empty() && suivant == "h" {
                    let min = mots.get(k + 2).map(|x| net(x)).filter(|x| x.len() == 2 && x.chars().all(|c| c.is_ascii_digit()));
                    r.push(match min { Some(mn) => format!("{m} h {mn}"), None => format!("{m} h") });
                } else if bas.chars().all(|c| c.is_ascii_digit()) && !bas.is_empty() && matches!(suivant.as_str(), "am" | "pm" | "a.m" | "p.m") {
                    r.push(format!("{m} {suivant}"));
                } else if (bas.ends_with("am") || bas.ends_with("pm")) && bas[..bas.len() - 2].chars().all(|c| c.is_ascii_digit()) && bas.len() > 2 {
                    r.push(m.clone());
                }
            }
            Sorte::Jour => {
                let bas = m.to_lowercase();
                if JOURS.contains(&bas.as_str()) {
                    // « samedi 28 novembre (2026) » : la date entière, pas le jour seul (08/12).
                    let mois = mots.get(k + 2).map(|x| net(x).to_lowercase());
                    if chiffre(&suivant) && mois.as_ref().is_some_and(|x| MOIS.contains(&x.as_str())) {
                        let mut v = format!("{m} {} {}", net(mots[k + 1]), net(mots[k + 2]));
                        if let Some(a) = mots.get(k + 3).map(|x| net(x)).filter(|x| x.len() == 4 && x.chars().all(|c| c.is_ascii_digit())) {
                            v = format!("{v} {a}");
                        }
                        r.push(v);
                    } else {
                        r.push(m.clone());
                    }
                } else if MOIS.contains(&bas.as_str()) && chiffre(&precedent) {
                    let mut v = format!("{} {m}", net(mots[k - 1]));
                    if let Some(a) = mots.get(k + 1).map(|x| net(x)).filter(|x| x.len() == 4 && x.chars().all(|c| c.is_ascii_digit())) {
                        v = format!("{v} {a}");
                    }
                    r.push(v);
                } else if MOIS.contains(&bas.as_str()) && chiffre(&suivant) {
                    r.push(format!("{m} {}", net(mots[k + 1])));
                }
            }
            Sorte::Nombre => {
                if m.chars().all(|c| c.is_ascii_digit() || c == ',' || c == '.') && chiffre(&m) && !MONNAIES.contains(&suivant.as_str()) && !suivant.is_empty() {
                    r.push(format!("{m} {}", net(mots[k + 1])));
                } else if matches!(m.to_lowercase().as_str(), "deux" | "trois" | "quatre" | "cinq" | "six" | "sept" | "huit" | "neuf" | "dix" | "douze" | "quinze" | "vingt" | "trente" | "two" | "three" | "four" | "five" | "six" | "seven" | "eight" | "nine" | "ten" | "twelve" | "fifteen" | "twenty" | "thirty") && suivant.chars().all(char::is_alphabetic) && !suivant.is_empty() {
                    r.push(format!("{m} {}", net(mots[k + 1])));
                }
            }
            Sorte::Personne => {
                // Une civilité ou deux mots à majuscule (pas en début de phrase).
                let civ = ["M.", "Mme", "Mr", "Mrs", "Ms", "Dr", "Mr.", "Mrs.", "Ms.", "Dr."];
                if civ.contains(&mots[k]) && let Some(n) = mots.get(k + 1).map(|x| net(x)).filter(|x| x.starts_with(|c: char| c.is_uppercase())) {
                    let n2 = mots.get(k + 2).map(|x| net(x)).filter(|x| x.starts_with(|c: char| c.is_uppercase()) && x.chars().all(|c| c.is_alphabetic() || c == '-'));
                    r.push(match n2 { Some(n2) if !mots[k + 1].ends_with(',') => format!("{} {n} {n2}", mots[k]), _ => format!("{} {n}", mots[k]) });
                } else if k > 0 && m.starts_with(|c: char| c.is_uppercase()) && !civ.contains(&mots[k - 1]) && mots.get(k + 1).map(|x| net(x)).is_some_and(|x| x.starts_with(|c: char| c.is_uppercase()) && x.chars().all(|c| c.is_alphabetic() || c == '-')) && m.chars().all(|c| c.is_alphabetic() || c == '-') && !(precedent.starts_with(|c: char| c.is_uppercase())) {
                    let n = net(mots[k + 1]);
                    let prec_maj = mots[k - 1].starts_with(|c: char| c.is_uppercase());
                    let rue = ["Street", "Road", "Avenue", "Lane", "Square", "Rue", "Avenue", "Boulevard", "Place", "Hall", "Room", "Center", "Centre", "Park", "Club"].contains(&n.as_str());
                    if !prec_maj && !rue {
                        r.push(format!("{m} {n}"));
                    }
                }
            }
            Sorte::Lieu => {
                if matches!(precedent.as_str(), "à" | "au" | "en" | "dans" | "salle" | "bâtiment" | "batiment" | "in" | "at" | "room" | "building" | "hall") && (m.starts_with(|c: char| c.is_uppercase()) || chiffre(&m) && matches!(precedent.as_str(), "salle" | "bâtiment" | "batiment" | "room" | "building" | "hall")) {
                    let mut v = m.clone();
                    if matches!(precedent.as_str(), "salle" | "bâtiment" | "batiment" | "room" | "building" | "hall") {
                        v = format!("{} {m}", net(mots[k - 1]));
                    }
                    r.push(v);
                }
            }
            Sorte::OuiNon => {}
        }
    }
    r.dedup();
    r
}

/// La réponse courte, les nombres écrits en chiffres (« six months » → « 6 months »).
pub fn repondre(demande: &str) -> Option<String> {
    repondre_brut(demande).map(|r| if r.split_whitespace().count() <= 4 { en_chiffres(&r) } else { r })
}

fn en_chiffres(r: &str) -> String {
    const N: &[(&str, &str)] = &[("un", "1"), ("une", "1"), ("deux", "2"), ("trois", "3"), ("quatre", "4"), ("cinq", "5"), ("six", "6"), ("sept", "7"), ("huit", "8"), ("neuf", "9"), ("dix", "10"), ("douze", "12"), ("quinze", "15"), ("vingt", "20"), ("trente", "30"), ("one", "1"), ("two", "2"), ("three", "3"), ("four", "4"), ("five", "5"), ("six", "6"), ("seven", "7"), ("eight", "8"), ("nine", "9"), ("ten", "10"), ("twelve", "12"), ("fifteen", "15"), ("twenty", "20"), ("thirty", "30")];
    r.split(' ').map(|m| N.iter().find(|(a, _)| m.eq_ignore_ascii_case(a)).map_or(m.to_string(), |(_, b)| b.to_string())).collect::<Vec<_>>().join(" ")
}

fn repondre_brut(demande: &str) -> Option<String> {
    let (q, texte) = demande.split_once("\n\n")?;
    let q = q.trim();
    if texte.split_whitespace().count() < 40 || q.split_whitespace().count() > 80 {
        return None;
    }
    let s = sorte(q).or_else(|| unite_demandee(q).map(|_| Sorte::Nombre));
    if let Some(r) = reste(q, texte) {
        return Some(r);
    }
    let qb = format!(" {} ", plat(q));
    // Un nombre dans la question (« pour 2 enfants », « 4 nights ») : la meilleure hypothèse est un produit.
    let facteur: Option<f64> = {
        let n: Vec<f64> = q.split(|c: char| !(c.is_ascii_digit() || c == ',' || c == '.')).filter(|x| x.chars().any(|c| c.is_ascii_digit())).filter_map(|x| x.trim_matches([',', '.']).replace(',', ".").parse().ok()).collect();
        match n.as_slice() {
            [x] if *x > 1.0 && *x < 1000.0 && !qb.contains(" h ") && !qb.contains(":") => Some(*x),
            _ => None,
        }
    };
    let plusieurs = [" quels jours", " which days", " what days", " quels horaires"].iter().any(|x| qb.contains(x));
    let rq = racines(q);
    if rq.is_empty() {
        return None;
    }
    let en = crate::outils::anglais(q);
    // Un horaire en tableau (« Gare : 6 h 35 · 7 h 05 · … ») : la colonne de l'heure citée, ou la
    // première heure qui suit (04/12).
    if matches!(s, Some(Sorte::Heure) | Some(Sorte::Duree))
        && let Some(r) = horaire(q, texte, s == Some(Sorte::Duree))
    {
        return Some(r);
    }
    // Les phrases rangées par mots partagés avec la question, chaque racine pesée par sa rareté dans
    // le document (« vélo » compte plus que « aller-retour », répété partout) (04/12).
    let toutes = phrases(texte);
    let poids = poids_racines(&rq, &toutes);
    let mut notees: Vec<(f64, String)> = toutes
        .iter()
        .map(|p| {
            let rp = racines(p);
            let n: f64 = rq.iter().collect::<std::collections::BTreeSet<_>>().into_iter().filter(|r| rp.contains(r)).map(|r| poids.get(r.as_str()).copied().unwrap_or(0.0)).sum();
            (n, p.clone())
        })
        .filter(|(n, _)| *n > 0.0)
        .collect();
    if notees.is_empty() {
        // Aucun mot partagé : la première phrase du document, la meilleure hypothèse (0 silence, 03/12).
        notees = toutes.iter().take(1).map(|p| (0.0, p.clone())).collect();
    }
    // À poids égal, la phrase la plus courte (une ligne de tableau plutôt qu'un paragraphe).
    notees.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal).then(a.1.len().cmp(&b.1.len())));
    let meilleur = notees.first()?.0;
    // La phrase la plus proche, courte, quand aucune valeur ne se lit.
    let phrase_seule = || {
        let p = &notees[0].1;
        let m: Vec<&str> = p.split_whitespace().collect();
        Some(if m.len() > 28 { format!("{}…", m[..28].join(" ")) } else { p.clone() })
    };
    let Some(s) = s else { return phrase_seule() };
    if s == Sorte::OuiNon {
        // Oui ou non : la meilleure phrase, seule, dit-elle « interdit », « pas », « non » ?
        let tetes: Vec<&(f64, String)> = notees.iter().filter(|x| x.0 == meilleur).collect();
        let (_, p) = tetes[0];
        let b = format!(" {} ", plat(p));
        let non = [" interdit", " pas ", " jamais ", " aucun", " not ", " never ", " no ", " forbidden", " prohibited", " n'", " ne "].iter().any(|x| b.contains(x));
        let qb = format!(" {} ", plat(q));
        let q_non = [" pas ", " not ", " n'", " never "].iter().any(|x| qb.contains(x));
        let oui = non == q_non;
        return Some(match (oui, en) {
            (true, false) => "Oui.".into(),
            (false, false) => "Non.".into(),
            (true, true) => "Yes.".into(),
            (false, true) => "No.".into(),
        });
    }
    // Les phrases les mieux notées d'abord : la première qui a une valeur de la sorte demandée.
    let _ = meilleur;
    let unite = unite_demandee(q);
    // La phrase suivante sur la même ligne (« Gravure — le vendredi. 5 séances. ») : lue avec la phrase si elle seule n'a pas de valeur.
    let mut suite: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    for l in texte.lines() {
        let ps = phrases(l);
        for w in ps.windows(2) {
            suite.entry(w[0].clone()).or_insert_with(|| w[1].clone());
        }
    }
    let lues = |p: &str| -> Vec<String> { valeurs(p, s).into_iter().filter(|x| unite.as_ref().is_none_or(|u| meme_unite(x, u))).collect() };
    for (_, p0) in notees.iter() {
        let mut p = p0.clone();
        let mut v = lues(&p);
        if v.is_empty()
            && let Some(n) = suite.get(p0)
        {
            let pp = format!("{p0}. {n}");
            let w = lues(&pp);
            if !w.is_empty() {
                v = w;
                p = pp;
            }
        }
        let p = &p;
        if plusieurs && v.len() > 1 {
            return Some(v.join(if en { " and " } else { " et " }));
        }
        if v.len() > 1
            && let Some(x) = par_proposition(p, &v, &rq, &poids, q)
        {
            return Some(if s == Sorte::Heure { x } else { produit(&x, facteur) });
        }
        match v.as_slice() {
            [x] => return Some(produit(x, facteur)),
            [] => continue,
            _ if s == Sorte::Heure => {
                let fin = [" ferme", " termine", " fin ", " finit", " jusqu", " close", " end", " finish", " until"].iter().any(|x| qb.contains(x));
                let debut = [" ouvre", " commence", " debut", " debute", " a partir", " open", " start", " begin", " from what"].iter().any(|x| qb.contains(x));
                return match (debut, fin, v.len()) {
                    (false, true, _) => Some(v[v.len() - 1].clone()),
                    _ => Some(v[0].clone()),
                };
            }
            _ if matches!(s, Sorte::Jour | Sorte::Personne) => return Some(v[0].clone()),
            _ => {
                // Plusieurs valeurs : celle qui est le plus près du mot le plus rare de la question.
                let bas = plat(p);
                let places: Vec<(usize, f64)> = rq.iter().filter_map(|r| bas.find(r.as_str()).map(|i| (i, poids.get(r.as_str()).copied().unwrap_or(0.0)))).collect();
                let proche = v
                    .iter()
                    .filter_map(|x| bas.find(&plat(x)).map(|i| (places.iter().map(|&(j, w)| (i.abs_diff(j) as f64 + 1.0) / (w + 0.1)).fold(f64::MAX, f64::min), x)))
                    .min_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal))?;
                return Some(produit(proche.1, facteur));
            }
        }
    }
    phrase_seule()
}

/// « 6 euros » et 2 dans la question → « 12 euros » ; sans nombre dans la question, la valeur telle quelle.
fn produit(v: &str, facteur: Option<f64>) -> String {
    let Some(f) = facteur else { return v.to_string() };
    let debut = v.find(|c: char| c.is_ascii_digit());
    let Some(d) = debut else { return v.to_string() };
    let fin = v[d..].find(|c: char| !(c.is_ascii_digit() || c == ',' || c == '.')).map_or(v.len(), |x| d + x);
    let brut = &v[d..fin];
    let Ok(n) = brut.replace(',', ".").parse::<f64>() else { return v.to_string() };
    let r = n * f;
    let ecrit = if r.fract() == 0.0 { format!("{}", r as i64) } else if brut.contains(',') { format!("{:.2}", r).replace('.', ",") } else { format!("{:.2}", r) };
    format!("{}{ecrit}{}", &v[..d], &v[fin..])
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOC: &str = "Règlement du club de tennis\n\nArticle 1. Les courts sont ouverts de 8 h à 22 h. Article 2. La cotisation annuelle coûte 120 euros, et une carte d'invité coûte 8 euros. Article 3. Les réservations se font auprès de Mme Garnier au moins deux jours à l'avance. Article 4. Le tournoi interne a lieu le samedi. Les chaussures de ville sont interdites sur les courts. Le club compte 240 membres et 6 courts en terre battue.";

    #[test]
    fn valeurs_lues() {
        assert_eq!(repondre(&format!("Combien coûte une carte d'invité ?\n\n{DOC}")).as_deref(), Some("8 euros"));
        assert_eq!(repondre(&format!("Quel jour a lieu le tournoi interne ?\n\n{DOC}")).as_deref(), Some("samedi"));
        assert_eq!(repondre(&format!("Combien de membres compte le club ?\n\n{DOC}")).as_deref(), Some("240 membres"));
    }
}

/// « Combien de jours reste-t-il ? » / « How many days are left? » : le premier nombre de cette unité,
/// moins les suivants (« Droits : 25 jours. Pris : 4 jours, 10 jours »).
fn reste(q: &str, texte: &str) -> Option<String> {
    let b = format!(" {} ", plat(q));
    if ![" reste", " restant", " remaining", " left", " remain"].iter().any(|m| b.contains(m)) {
        return None;
    }
    let apres = ["combien de ", "combien d'", "how many "].iter().find_map(|m| b.find(m).map(|i| b[i + m.len()..].to_string()))?;
    let unite = apres.split(|c: char| !c.is_alphanumeric()).next()?.to_string();
    if unite.len() < 3 {
        return None;
    }
    let racine: String = unite.chars().take(4).collect();
    let mots: Vec<String> = plat(texte).split(|c: char| c.is_whitespace()).map(|m| m.trim_matches(|c: char| !c.is_alphanumeric() && c != ',').to_string()).collect();
    let mut l = Vec::new();
    for w in mots.windows(2) {
        if w[1].starts_with(&racine)
            && let Ok(n) = w[0].replace(',', ".").parse::<f64>()
        {
            l.push(n);
        }
    }
    if l.len() < 2 {
        return None;
    }
    let r = l[0] - l[1..].iter().sum::<f64>();
    let n = if r.fract() == 0.0 { format!("{}", r as i64) } else { format!("{r}") };
    Some(format!("{n} {unite}"))
}

/// Le poids de chaque racine de la question : rare dans le document, il compte beaucoup.
fn poids_racines(rq: &[String], phrases: &[String]) -> std::collections::HashMap<String, f64> {
    let n = phrases.len().max(1) as f64;
    let toutes: Vec<Vec<String>> = phrases.iter().map(|p| racines(p)).collect();
    rq.iter()
        .map(|r| {
            let df = toutes.iter().filter(|rp| rp.contains(r)).count() as f64;
            (r.clone(), if df == 0.0 { 0.0 } else { (1.0 + n / df).ln() })
        })
        .collect()
}

/// Les heures d'une ligne (« 7 h 05 », « 17h44 », « 7:16 », « 8 h »), en minutes, avec leur écriture.
fn heures_de(t: &str) -> Vec<(u32, String)> {
    let c: Vec<char> = t.chars().collect();
    let mut r = Vec::new();
    let mut i = 0;
    while i < c.len() {
        if !c[i].is_ascii_digit() || (i > 0 && (c[i - 1].is_ascii_digit() || c[i - 1].is_alphabetic())) {
            i += 1;
            continue;
        }
        let mut j = i;
        while j < c.len() && c[j].is_ascii_digit() {
            j += 1;
        }
        let h: u32 = c[i..j].iter().collect::<String>().parse().unwrap_or(99);
        // Le séparateur : « h », « : », avec ou sans espaces.
        let mut k = j;
        while k < c.len() && c[k] == ' ' {
            k += 1;
        }
        let sep = c.get(k).copied();
        if h < 24 && matches!(sep, Some('h') | Some(':')) && (sep == Some(':') && k == j || sep == Some('h')) {
            let mut m = k + 1;
            while m < c.len() && c[m] == ' ' && sep == Some('h') {
                m += 1;
            }
            let mut fin = m;
            while fin < c.len() && c[fin].is_ascii_digit() {
                fin += 1;
            }
            let apres_lettre = c.get(k + 1).is_some_and(|x| x.is_alphabetic());
            if fin - m == 2 {
                let mn: u32 = c[m..fin].iter().collect::<String>().parse().unwrap_or(0);
                r.push((h * 60 + mn, c[i..fin].iter().collect()));
                i = fin;
                continue;
            } else if sep == Some('h') && !apres_lettre {
                r.push((h * 60, c[i..k + 1].iter().collect()));
                i = k + 1;
                continue;
            }
        }
        i = j;
    }
    r
}

/// Une ligne de tableau d'horaires : son nom (avant les heures) et ses heures.
struct Ligne {
    nom: String,
    heures: Vec<(u32, String)>,
}

/// La place d'un nom de ligne dans la question (tous ses mots pleins y sont), ou `None`.
fn place_dans(nom: &str, q: &str) -> Option<usize> {
    let mots: Vec<String> = plat(nom).split(|c: char| !c.is_alphanumeric()).filter(|m| m.chars().count() >= 3 && !matches!(*m, "des" | "les" | "the" | "rue" | "place")).map(String::from).collect();
    let mots = if mots.is_empty() { plat(nom).split(|c: char| !c.is_alphanumeric()).filter(|m| m.chars().count() >= 3).map(String::from).collect() } else { mots };
    if mots.is_empty() {
        return None;
    }
    let mut premiere = None;
    for m in &mots {
        let i = q.find(m.as_str())?;
        premiere = Some(premiere.map_or(i, |p: usize| p.min(i)));
    }
    premiere
}

/// Un tableau d'horaires (des lignes « Arrêt : 6 h 35 · 7 h 05 · … ») : l'heure lue dans la colonne
/// de l'heure citée, ou la première heure qui la suit, ou le premier (dernier) passage.
fn horaire(q: &str, texte: &str, duree: bool) -> Option<String> {
    let qb = plat(q);
    // Les blocs de lignes d'au moins trois heures, avec les lignes de titre qui les précèdent.
    let mut blocs: Vec<(String, Vec<Ligne>)> = Vec::new();
    let mut titre = String::new();
    let mut courant: Vec<Ligne> = Vec::new();
    for l in texte.lines() {
        let h = heures_de(l);
        if h.len() >= 3 {
            let premier = plat(&h[0].1);
            let i = plat(l).find(&premier).unwrap_or(0);
            let nom = plat(l)[..i].trim().trim_end_matches([':', '-', '|', ' ']).to_string();
            courant.push(Ligne { nom, heures: h });
        } else if !l.trim().is_empty() {
            if !courant.is_empty() {
                blocs.push((std::mem::take(&mut titre), std::mem::take(&mut courant)));
            }
            titre = format!("{titre} {}", plat(l));
        }
    }
    if !courant.is_empty() {
        blocs.push((titre, courant));
    }
    if blocs.is_empty() {
        return None;
    }
    // Le bloc dont le titre et les noms parlent le plus de la question.
    let rq = racines(q);
    let cite0 = heures_de(q).first().map(|x| x.0);
    let note = |(t, ls): &(String, Vec<Ligne>)| ls.iter().any(|l| l.heures.iter().any(|h| Some(h.0) == cite0)) as usize * 5 + rq.iter().filter(|r| t.contains(r.as_str())).count() * 2 + ls.iter().filter(|l| place_dans(&l.nom, &qb).is_some()).count();
    let (_, lignes) = blocs.iter().max_by_key(|b| note(b))?;
    let cite = heures_de(q).first().cloned();
    let mut nommees: Vec<(usize, usize)> = lignes.iter().enumerate().filter_map(|(k, l)| place_dans(&l.nom, &qb).map(|p| (p, k))).collect();
    nommees.sort();
    // Les colonnes permises : « le samedi, seuls les départs de 8 h 05, 12 h 10… ».
    let jours = ["samedi", "dimanche", "ferie", "saturday", "sunday", "holiday"];
    let mut permises: Option<Vec<usize>> = None;
    for j in jours.iter().filter(|j| qb.contains(*j)) {
        for p in phrases(texte) {
            let b = plat(&p);
            if b.contains(j) && (b.contains("seul") || b.contains("only")) {
                let hs: Vec<u32> = heures_de(&p).into_iter().map(|x| x.0).collect();
                let cols: Vec<usize> = (0..lignes[0].heures.len()).filter(|&c| lignes.iter().any(|l| l.heures.get(c).is_some_and(|h| hs.contains(&h.0)))).collect();
                if !cols.is_empty() {
                    permises = Some(cols);
                }
            }
        }
    }
    let ok = |c: usize| permises.as_ref().is_none_or(|p| p.contains(&c));
    // La question demande-t-elle l'arrivée à un autre arrêt ?
    let apres = ["quelle heure", "what time"].iter().find_map(|m| qb.find(m).map(|i| qb[i..].to_string())).unwrap_or_default();
    let arrivee = ["arriv", "debarqu", "reach", "get to", "passe-t-il a", "passe a"].iter().any(|m| apres.contains(m));
    let (source, colonne) = if let Some((t0, _)) = &cite {
        if let Some((k, c)) = lignes.iter().enumerate().find_map(|(k, l)| l.heures.iter().position(|h| h.0 == *t0).map(|c| (k, c))) {
            (k, c)
        } else {
            let k = nommees.first()?.1;
            let c = lignes[k].heures.iter().enumerate().position(|(c, h)| h.0 >= *t0 && ok(c))?;
            (k, c)
        }
    } else {
        let k = nommees.first()?.1;
        let dernier = qb.contains("dernier") || qb.contains("last");
        let cols: Vec<usize> = (0..lignes[k].heures.len()).filter(|&c| ok(c)).collect();
        (k, if dernier { *cols.last()? } else { *cols.first()? })
    };
    let exacte = cite.as_ref().is_some_and(|(t0, _)| lignes[source].heures.iter().any(|h| h.0 == *t0));
    let autre = nommees.iter().map(|x| x.1).find(|&k| k != source);
    let cible = if arrivee || exacte { autre.unwrap_or(source) } else { source };
    let (m, _) = lignes[cible].heures.get(colonne)?;
    if duree {
        // La durée du trajet : de l'arrêt de départ à l'arrêt d'arrivée, dans la même colonne.
        if cible == source || cite.is_none() {
            return None;
        }
        let (d, _) = lignes[source].heures.get(colonne)?;
        let en = crate::outils::anglais(q);
        return Some(format!("{} {}", m.abs_diff(*d), if en { "minutes" } else { "minutes" }));
    }
    Some(format!("{}:{:02}", m / 60, m % 60))
}

/// « 64 800 € » → « 64800 € » : les groupes de milliers recollés.
fn milliers(p: &str) -> String {
    let c: Vec<char> = p.chars().collect();
    let mut r = String::with_capacity(p.len());
    for i in 0..c.len() {
        let espace = matches!(c[i], ' ' | '\u{a0}' | '\u{202f}');
        if espace && i > 0 && c[i - 1].is_ascii_digit() && c.get(i + 1..i + 4).is_some_and(|x| x.iter().all(|d| d.is_ascii_digit())) && c.get(i + 4).is_none_or(|x| !x.is_ascii_digit()) && !(i >= 3 && c[..i].iter().rev().take_while(|x| x.is_ascii_digit()).count() > 3) {
            continue;
        }
        r.push(c[i]);
    }
    r
}

/// L'unité demandée : « combien de séances » → séances, « in kilometres » → kilometres.
fn unite_demandee(q: &str) -> Option<String> {
    let b = plat(q);
    for m in ["combien de ", "combien d'", "how many ", "en ", "in "] {
        let mut depart = 0;
        while let Some(i) = b[depart..].find(m) {
            let i = depart + i;
            depart = i + m.len();
            if m.len() <= 3 && i > 0 && !b[..i].ends_with([' ', ',']) {
                continue;
            }
            let mot: String = b[i + m.len()..].split(|c: char| !c.is_alphanumeric()).next().unwrap_or("").to_string();
            let unites = ["annee", "ans", "an", "year", "mois", "month", "semaine", "week", "jour", "day", "heure", "hour", "minute", "seconde", "second", "kilometre", "kilometer", "km", "metre", "meter", "millilitre", "milliliter", "ml", "litre", "liter", "kilo", "kg", "gramme", "gram", "bar", "seance", "session", "personne", "people", "place", "seat", "pass", "ticket", "billet", "cycle", "tasse", "cup", "page", "membre", "member", "lit", "bed", "nuit", "night", "pour", "percent", "point"];
            if mot.len() >= 2 && unites.iter().any(|u| mot.starts_with(u)) && !(m.len() <= 3 && ["en ", "in "].contains(&m) && matches!(mot.as_str(), "an" | "pour")) {
                return Some(mot);
            }
        }
    }
    None
}

/// La valeur est-elle dans l'unité demandée (« 2 ans » pour « années », « 750 ml » pour « millilitres ») ?
fn meme_unite(v: &str, u: &str) -> bool {
    let b = plat(v);
    let Some(mot) = b.split_whitespace().last() else { return false };
    if mot.chars().all(|c| c.is_ascii_digit() || c == ',' || c == '.') {
        return true;
    }
    let groupes: &[&[&str]] = &[
        &["an", "ans", "annee", "annees", "year", "years"],
        &["mois", "month", "months"],
        &["semaine", "semaines", "week", "weeks"],
        &["jour", "jours", "day", "days"],
        &["heure", "heures", "h", "hour", "hours"],
        &["minute", "minutes", "min", "mins"],
        &["kilometre", "kilometres", "kilometer", "kilometers", "km"],
        &["millilitre", "millilitres", "milliliter", "milliliters", "ml"],
        &["litre", "litres", "liter", "liters", "l"],
        &["kilo", "kilos", "kg", "kilogramme", "kilogrammes"],
        &["bar", "bars"],
        &["nuit", "nuits", "night", "nights"],
        &["pourcent", "pour", "%", "percent"],
    ];
    for g in groupes {
        if g.iter().any(|x| u.starts_with(x) && (x.len() >= 3 || u == *x)) {
            return g.contains(&mot);
        }
    }
    // Les autres unités : même début de mot (« séances » / « séance »).
    let n = u.chars().count().min(mot.chars().count()).min(4);
    n >= 3 && u.chars().take(n).eq(mot.chars().take(n))
}

/// Plusieurs valeurs dans la phrase : celle dont la proposition (« de 4 bars à l'arrière », « les départs
/// avant 11 h ») partage le plus de mots avec la question ; les nombres de la question comptent double.
/// `None` si deux propositions font jeu égal.
fn par_proposition(p: &str, v: &[String], rq: &[String], poids: &std::collections::HashMap<String, f64>, q: &str) -> Option<String> {
    let bas = plat(&milliers(p));
    // Les bornes des propositions.
    let mut bornes = vec![0];
    for m in [",", ";", ":", " et ", " and ", " puis ", " mais ", " but ", " ou ", " or ", " — ", " - ", "(", ")"] {
        for (i, _) in bas.match_indices(m) {
            bornes.push(i);
        }
    }
    bornes.push(bas.len());
    bornes.sort();
    bornes.dedup();
    let nombres_q: Vec<String> = plat(q).split(|c: char| !c.is_ascii_digit()).filter(|x| !x.is_empty()).map(String::from).collect();
    let mut notes: Vec<(f64, String)> = Vec::new();
    for x in v {
        let xb = plat(x);
        let Some(i) = bas.find(&xb) else { continue };
        let a = *bornes.iter().filter(|&&b| b <= i).last().unwrap_or(&0);
        let b = *bornes.iter().find(|&&b| b > i + xb.len().saturating_sub(1)).unwrap_or(&bas.len());
        let prop = &bas[a..b.max(a)];
        let rp = racines(prop);
        let mut n: f64 = rq.iter().collect::<std::collections::BTreeSet<_>>().into_iter().filter(|r| rp.contains(r)).map(|r| poids.get(r.as_str()).copied().unwrap_or(0.0)).sum();
        // Les nombres de la question qui sont dans la proposition, hors la valeur elle-même.
        let reste = prop.replacen(&xb, " ", 1);
        n += nombres_q.iter().filter(|k| reste.split(|c: char| !c.is_ascii_digit()).any(|m| m == k.as_str())).count() as f64 * 2.0;
        notes.push((n, x.clone()));
    }
    notes.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    match notes.as_slice() {
        [(a, x), (b, _), ..] if *a > 0.0 && a > b => Some(x.clone()),
        _ => None,
    }
}
