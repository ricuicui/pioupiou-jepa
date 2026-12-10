// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! La valeur demandée, lue dans des résultats de recherche numérotés (« [1] titre (site) texte… [2] … »).
//!
//! 04/12 (session « Pioupiou JEPA : recherche ») : `preciser::meilleure_source` rendait le morceau de phrase qui
//! reprend le plus de mots de la question. Ici, pour une question qui attend un nombre, une date ou un numéro de
//! téléphone :
//! - la source se choisit d'abord par son titre (les noms propres, codes et titres cités de la question ; un titre qui
//!   nomme autre chose, « Z9 Max », « Lagon 80 », perd des points), puis, si la question veut la valeur actuelle, par
//!   sa date la plus récente ;
//! - la phrase garde ses nombres entiers (« 14.2 kg », « 4 700 mAh ») ;
//! - la valeur est celle qui suit l'unité demandée, ou la plus haute / la plus basse si la question le dit, sinon celle
//!   qui a le plus de mots de la question autour d'elle ;
//! - une date reportée (« reporté au », « moved to ») ou une fin (« jusqu'au », « until », « to ») donne la nouvelle
//!   date ou la dernière, avec l'année commune de la phrase ;
//! - un téléphone est un groupe d'au moins 8 chiffres.
//!
//! Rien n'est appris : ce sont des règles de lecture. Sans valeur trouvée, rien n'est rendu et l'ancien choix du
//! morceau répond (jamais de silence).

/// Une source : son numéro, son titre, ce qui suit le titre entre parenthèses (site, date) et son texte.
pub(crate) struct Source {
    pub n: usize,
    pub titre: String,
    pub meta: String,
    pub corps: String,
}

pub(crate) fn plat(t: &str) -> String {
    t.trim()
        .to_lowercase()
        .replace(['é', 'è', 'ê', 'ë'], "e")
        .replace(['à', 'â'], "a")
        .replace('ç', "c")
        .replace(['î', 'ï'], "i")
        .replace(['ô', 'ö'], "o")
        .replace(['û', 'ù', 'ü'], "u")
        .replace(['’', '\''], "'")
}

/// Les sources dans l'ordre. Une source commence par « [n] » en début de ligne (ou après une espace).
pub(crate) fn lire_sources(sources: &str) -> Vec<Source> {
    let mut v: Vec<Source> = Vec::new();
    let mut reste = sources;
    while let Some(i) = reste.find('[') {
        let apres = &reste[i + 1..];
        let Some(j) = apres.find(']') else { break };
        let Ok(n) = apres[..j].parse::<usize>() else {
            reste = apres;
            continue;
        };
        let entier = &apres[j + 1..];
        let fin = entier.find("\n[").or_else(|| entier.find(" [").filter(|&k| entier[k + 2..].starts_with(|c: char| c.is_ascii_digit()))).unwrap_or(entier.len());
        let bloc = entier[..fin].trim();
        let (tete, corps) = match bloc.split_once('\n') {
            Some((t, c)) => (t.trim(), c.trim().to_string()),
            None => (bloc, String::new()),
        };
        // « Titre (site, date) suite du texte » : le titre s'arrête à la parenthèse de fin de tête.
        let (titre, meta, corps) = match (tete.rfind(" ("), tete.rfind(')')) {
            (Some(a), Some(b)) if b > a => {
                let suite = tete[b + 1..].trim();
                let corps = if suite.is_empty() { corps } else if corps.is_empty() { suite.to_string() } else { format!("{suite}\n{corps}") };
                (tete[..a].trim().to_string(), tete[a + 2..b].to_string(), corps)
            }
            _ => (tete.to_string(), String::new(), corps),
        };
        v.push(Source { n, titre, meta, corps });
        reste = &entier[fin..];
    }
    v
}

/// Les phrases d'un texte : coupées aux fins de ligne, aux « ; » et aux points suivis d'une espace (jamais dans un
/// nombre : « 14.2 kg », « 4.3 »).
pub(crate) fn phrases(t: &str) -> Vec<String> {
    let c: Vec<char> = t.chars().collect();
    let mut v = Vec::new();
    let mut cur = String::new();
    for (i, &x) in c.iter().enumerate() {
        let fin_point = matches!(x, '.' | '!' | '?') && c.get(i + 1).is_none_or(|y| y.is_whitespace());
        if x == '\n' || x == ';' || fin_point {
            if !cur.trim().is_empty() {
                v.push(cur.trim().to_string());
            }
            cur.clear();
        } else {
            cur.push(x);
        }
    }
    if !cur.trim().is_empty() {
        v.push(cur.trim().to_string());
    }
    v
}

/// Les mots d'un texte, à plat (sans accents), coupés aux signes.
fn mots(t: &str) -> Vec<String> {
    plat(t).split(|c: char| !c.is_alphanumeric()).filter(|m| !m.is_empty()).map(String::from).collect()
}

/// Les mots qui comptent pour comparer : 4 lettres au moins (6 premières gardées) ou des chiffres.
fn mots_utiles(t: &str) -> Vec<String> {
    mots(t).into_iter().filter(|m| m.chars().count() >= 4 || m.chars().all(|c| c.is_ascii_digit())).map(|m| m.chars().take(6).collect()).collect()
}

const VIDES: &[&str] = &[
    "le", "la", "les", "de", "des", "du", "un", "une", "et", "en", "au", "aux", "the", "of", "a", "an", "and", "in", "on", "to", "for", "is", "what", "which", "who", "how", "quel", "quelle", "quels", "quelles", "qui", "combien", "when", "where", "does", "do", "did", "est", "a", "l", "d",
];

/// Les noms marquants d'un texte : mots à majuscule (hors premier mot), mots avec chiffres, mots entre guillemets.
fn marquants(t: &str, premier_aussi: bool) -> Vec<String> {
    let mut v = Vec::new();
    // Entre guillemets : tous les mots.
    for (o, f) in [('«', '»'), ('“', '”'), ('"', '"')] {
        let mut r = t;
        while let Some(a) = r.find(o) {
            let apres = &r[a + o.len_utf8()..];
            let Some(b) = apres.find(f) else { break };
            v.extend(mots(&apres[..b]).into_iter().filter(|m| !VIDES.contains(&m.as_str())));
            r = &apres[b + f.len_utf8()..];
        }
    }
    for (i, brut) in t.split(|c: char| c.is_whitespace() || matches!(c, ',' | '?' | ':' | '—' | '–' | '(' | ')' | '«' | '»' | '"')).filter(|m| !m.is_empty()).enumerate() {
        let m = brut.trim_matches(|c: char| !c.is_alphanumeric());
        if m.is_empty() {
            continue;
        }
        let maj = m.chars().next().is_some_and(char::is_uppercase) && (i > 0 || premier_aussi);
        let chiffre = m.chars().any(|c| c.is_ascii_digit()) && m.chars().any(char::is_alphabetic) || (m.chars().all(|c| c.is_ascii_digit()) && m.len() <= 4 && !(m.len() == 4 && (m.starts_with("19") || m.starts_with("20"))));
        if maj || chiffre {
            for x in mots(m) {
                if !VIDES.contains(&x.as_str()) {
                    v.push(x);
                }
            }
        }
    }
    v.sort();
    v.dedup();
    v
}

/// Ce que la question attend.
#[derive(Debug, Default, Clone)]
pub(crate) struct Attente {
    pub nombre: bool,
    pub date: bool,
    pub telephone: bool,
    pub recent: bool,
    pub max: bool,
    pub min: bool,
    pub annee: bool,
    /// L'unité demandée, sous ses écritures possibles (« kg », « kilogram »…).
    pub unite: Vec<String>,
    pub minutes: bool,
    pub fin: bool,
}

const UNITES: &[(&[&str], &[&str])] = &[
    (&["kilogram", "kilogramme", "kilos", "weigh", "poids", "pese"], &["kg", "kilo"]),
    (&["kilomet", "km "], &["km", "kilomet"]),
    (&["mah"], &["mah"]),
    (&["minute"], &["min", "minute"]),
    (&["litre", "liter"], &["l", "litre", "liter"]),
    (&["page"], &["page"]),
    (&["hauteur", "height", "how tall", "haut "], &["m", "metre", "meter"]),
    (&["calori"], &["kcal", "calori"]),
    (&["habitant", "inhabitant", "population"], &["habitant", "inhabitant", "people", "residents"]),
    (&["places", "seats", "seated"], &["places", "seats", "seated", "sieges"]),
    (&["points"], &["points", "pts"]),
    (&["temperature"], &["°c", "°", "degre"]),
    (&["go de", "gb of", " gb", " go"], &["go", "gb"]),
    (&["pouces", "inches"], &["pouces", "inch"]),
];

pub(crate) fn attente(question: &str) -> Attente {
    // Les mots séparés par une espace, sans ponctuation (« end? » → « end »).
    let b = format!(" {} ", plat(question).chars().map(|c| if c.is_alphanumeric() || matches!(c, '\'' | '/' | '-') { c } else { ' ' }).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" "));
    let a = |l: &[&str]| l.iter().any(|m| b.contains(m));
    let mut x = Attente {
        telephone: a(&["numero de telephone", "numero de tel", "phone number", "telephone number", "numero a appeler", "quel numero", "what number", "which number", " appeler ", " joindre ", " call ", " ring ", "hotline", "standard telephonique"]) && !a(&["combien", "how many", "how much"]),
        date: a(&["quelle date", "a quelle date", "what date", "which date", "quel jour", "what day", " quand ", " when ", "jusqu'a quand", "until when", "by what date", "date "]),
        recent: a(&["actuel", "maintenant", " now", "current", "latest", "plus recent", "most recent", "aujourd'hui", "today", "desormais", "nouveau tarif", "dernier", "derniere", "en ce moment"]),
        max: a(&["maximal", "maximum", " max ", "highest", "plus haut", "plus elevee", "plus eleve"]),
        min: a(&["minimal", "minimum", " min ", "lowest", "plus bas"]),
        annee: a(&["annee", "year", "en quel an"]),
        minutes: a(&["minute"]),
        fin: a(&[" fin ", "finit", "termine", "s'acheve", "jusqu", " end ", " ends", "until", "last day", "dernier jour", "ferme ses portes", "close"]),
        ..Default::default()
    };
    x.nombre = a(&["combien", "quel prix", "how many", "how much", "quel age", "how old", "quelle vitesse", "version", "quelle hauteur", "quelle distance", "how far", "how long", "what is the population", "quelle temperature", "quelle capacite", "quel est le prix", "what is the price", "price of", "prix d", "quel numero", "which floor", "quel etage", "quel score", "how tall", "how heavy", "what temperature"])
        || x.annee;
    for (q, u) in UNITES {
        if q.iter().any(|m| b.contains(m)) {
            x.unite = u.iter().map(|s| s.to_string()).collect();
            x.nombre = true;
            break;
        }
    }
    // Le nom compté : « how many (more) hours », « combien de (plus de) jours », « combien d'habitants ».
    let w: Vec<&str> = b.split_whitespace().collect();
    for i in 0..w.len() {
        let apres = match (w[i], w.get(i + 1).copied()) {
            ("how", Some("many")) => i + 2,
            ("combien", Some("de")) => i + 2,
            ("combien", _) if w.get(i + 1).is_some_and(|m| m.starts_with("d'")) => i + 1,
            _ => continue,
        };
        let mut k = apres;
        while w.get(k).is_some_and(|m| ["more", "fewer", "less", "plus", "moins", "de", "d'", "extra"].contains(m)) {
            k += 1;
        }
        if let Some(m) = w.get(k) {
            let m = m.trim_start_matches("d'");
            if m.chars().count() >= 3 && !["les", "the", "times", "fois"].contains(&m) {
                x.unite.push(m.chars().take(5).collect());
                x.nombre = true;
            }
        }
        break;
    }
    if x.telephone {
        x.nombre = false;
        x.date = false;
    }
    if x.date && x.nombre && !a(&["date", " quand ", " when "]) {
        x.date = false;
    }
    if x.nombre && x.date && !a(&["date", "jour"]) {
        // « combien de jours … quand » reste un nombre.
        x.date = false;
    }
    x
}

/// Un nombre lu dans une phrase : sa place (en mots), son écriture et sa valeur.
#[derive(Debug, Clone)]
struct Nombre {
    place: usize,
    ecrit: String,
    valeur: f64,
}

/// Les mots d'une phrase (coupés aux espaces) et ses nombres, milliers recollés (« 4 700 », « 1 450 »).
fn nombres(p: &str) -> (Vec<String>, Vec<Nombre>) {
    let jetons: Vec<String> = p.split_whitespace().map(String::from).collect();
    let mut v: Vec<Nombre> = Vec::new();
    let mut i = 0;
    while i < jetons.len() {
        let j = jetons[i].trim_start_matches(['£', '$', '€', '(', '+']).trim_end_matches([',', ')', ':', '.', '%', '€', '£']);
        let j = j.trim_end_matches(|c: char| c.is_alphabetic());
        let neg = j.starts_with('-') || j.starts_with('−');
        let corps = j.trim_start_matches(['-', '−']);
        if corps.is_empty() || !corps.starts_with(|c: char| c.is_ascii_digit()) || !corps.chars().all(|c| c.is_ascii_digit() || c == ',' || c == '.') {
            i += 1;
            continue;
        }
        let mut ecrit = j.to_string();
        let mut k = i + 1;
        // Milliers séparés par une espace : « 4 700 », « 1 250 000 ».
        while corps.len() <= 3 && !corps.contains([',', '.']) && k < jetons.len() {
            let s = jetons[k].trim_end_matches([',', ')', ':', '.', '%', '€', '£']);
            if s.len() == 3 && s.chars().all(|c| c.is_ascii_digit()) {
                ecrit.push(' ');
                ecrit.push_str(s);
                k += 1;
            } else {
                break;
            }
        }
        let propre = {
            let sans = ecrit.replace(' ', "").replace('−', "-");
            let (virg, pts) = (sans.matches(',').count(), sans.matches('.').count());
            if virg > 0 && pts > 0 {
                sans.replace(',', "")
            } else if virg == 1 && sans.rsplit(',').next().is_some_and(|f| f.len() == 3) {
                sans.replace(',', "")
            } else {
                sans.replace(',', ".")
            }
        };
        if let Ok(x) = propre.parse::<f64>() {
            v.push(Nombre { place: i, ecrit, valeur: if neg && x > 0.0 { -x } else { x } });
        }
        i = k;
    }
    (jetons, v)
}

/// Une phrase candidate, avec sa source.
struct Candidate<'a> {
    s: &'a Source,
    p: String,
    note: f32,
}

/// La note d'une source pour la question : ses noms marquants dans le titre, moins ceux qui nomment autre chose.
fn note_source(s: &Source, q_marq: &[String], q_mots: &[String]) -> f32 {
    let t_mots = mots(&s.titre);
    let t_marq = marquants(&s.titre, true);
    let pris = q_marq.iter().filter(|m| t_mots.contains(m)).count() as f32;
    let autres = t_marq.iter().filter(|m| !q_marq.contains(m) && !q_mots.iter().any(|q| m.starts_with(q.as_str()) || q.starts_with(m.as_str()))).count() as f32;
    let utiles = mots_utiles(&s.titre);
    let communs = q_mots.iter().filter(|m| utiles.contains(m)).count() as f32;
    1.5 * pris - 0.7 * autres + 0.4 * communs
}

/// La date la plus récente que montre une source (année × 100 + mois), pour « actuel », « now »…
fn recence(s: &Source) -> u32 {
    let mut best = 0;
    for t in [&s.meta, &s.titre, &s.corps] {
        for (i, m) in mots(t).iter().enumerate() {
            if m.len() == 4 && (m.starts_with("19") || m.starts_with("20")) && let Ok(a) = m.parse::<u32>() {
                let tous = mots(t);
                let mois = tous.get(i.wrapping_sub(1)).and_then(|x| mois(x)).unwrap_or(0);
                best = best.max(a * 100 + mois);
            }
        }
    }
    best
}

const MOIS_FR: [&str; 12] = ["janvier", "fevrier", "mars", "avril", "mai", "juin", "juillet", "aout", "septembre", "octobre", "novembre", "decembre"];
const MOIS_EN: [&str; 12] = ["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"];

fn mois(m: &str) -> Option<u32> {
    let m = plat(m);
    let m = m.trim_end_matches('.');
    MOIS_FR.iter().position(|x| *x == m).or_else(|| MOIS_EN.iter().position(|x| *x == m || (m.len() == 3 && x.starts_with(m) && m != "mar" && m != "mai"))).or_else(|| (m == "sept").then_some(8)).map(|i| i as u32 + 1)
}

/// Une date lue : jour, mois, année (0 si absente), place dans la phrase.
#[derive(Debug, Clone, Copy)]
struct Date {
    j: u32,
    m: u32,
    a: u32,
    place: usize,
}

fn dates(p: &str) -> Vec<Date> {
    let w: Vec<String> = p.split_whitespace().map(|x| plat(x).trim_matches(|c: char| !c.is_alphanumeric()).to_string()).collect();
    let jour = |x: &str| -> Option<u32> {
        let x = x.trim_end_matches("st").trim_end_matches("nd").trim_end_matches("rd").trim_end_matches("th").trim_end_matches("er");
        x.parse::<u32>().ok().filter(|d| (1..=31).contains(d))
    };
    let annee = |x: Option<&String>| -> u32 { x.and_then(|y| y.parse::<u32>().ok()).filter(|y| (1800..=2200).contains(y)).unwrap_or(0) };
    let mut v = Vec::new();
    for i in 0..w.len() {
        let Some(m) = mois(&w[i]) else { continue };
        // « mai » au sens du mois, mais « may » en anglais peut être un verbe : il faut un jour à côté.
        if i > 0 && let Some(d) = jour(&w[i - 1]) {
            v.push(Date { j: d, m, a: annee(w.get(i + 1)), place: i });
        } else if i > 1 && w[i - 1] == "of" && let Some(d) = jour(&w[i - 2]) {
            v.push(Date { j: d, m, a: annee(w.get(i + 1)), place: i });
        } else if let Some(d) = w.get(i + 1).and_then(|x| jour(x)) {
            v.push(Date { j: d, m, a: annee(w.get(i + 2)), place: i });
        }
    }
    v
}

fn ecrire_date(d: Date, en: bool) -> String {
    let nom = if en { MOIS_EN[d.m as usize - 1] } else { MOIS_FR[d.m as usize - 1] };
    let nom = if en { format!("{}{}", nom[..1].to_uppercase(), &nom[1..]) } else { nom.replace("fevrier", "février").replace("aout", "août").replace("decembre", "décembre") };
    if d.a > 0 { format!("{} {nom} {}", d.j, d.a) } else { format!("{} {nom}", d.j) }
}

const REPORT: &[&str] = &["reporte", "repousse", "decale", "postponed", "moved to", "has moved", "delayed", "pushed back", "rescheduled", "prolonge", "extended", "desormais", " now ", "changement de date", "nouvelle date", "nouveaux tarifs", "new price", "nouveau trace"];

/// La valeur demandée et sa source, ou rien.
/// Les interrupteurs, lus une fois : `PIOUPIOU_COUPER_RECHERCHE=dates,telephone,source,nombre,calculs` (ou `tous`).
/// dates, telephone : piste 1 ; source : choix de la source par son titre et sa date (piste 2) ; nombre : lecture du
/// nombre et de son unité (piste 3) ; calculs : calculs confiés au JEPA par la porte de l'étoile (piste 4).
pub(crate) fn coupe(nom: &str) -> bool {
    static LU: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let l = LU.get_or_init(|| std::env::var("PIOUPIOU_COUPER_RECHERCHE").unwrap_or_default().to_lowercase());
    l.split([',', ' ']).any(|x| x == nom || x == "tous")
}

/// La valeur demandée : (valeur, justification, sources citées). `porte` confie un calcul au JEPA (sans elle, pas de calcul).
pub(crate) fn lire(question: &str, sources: &str, en: bool, porte: Option<&dyn Fn(&str) -> Option<String>>) -> Option<(String, String, String)> {
    let simple = |r: Option<(String, String, usize)>| r.map(|(v, p, n)| (v, format!("{p} [{n}]"), n.to_string()));
    let att = attente(question);
    let op = calcul(question);
    if !(att.nombre || att.date || att.telephone || op.is_some()) {
        return None;
    }
    let srcs = lire_sources(sources);
    if srcs.is_empty() {
        return None;
    }
    let q_mots = mots_utiles(question);
    let q_marq = marquants(question, false);
    // Les nombres écrits dans la question (« Lagon 120 », « 4e étape ») ne sont jamais la réponse.
    let q_nombres: Vec<f64> = nombres(question).1.into_iter().map(|n| n.valeur).collect();
    let plus_recente = srcs.iter().map(recence).max().unwrap_or(0);
    let toutes_pareilles = srcs.iter().all(|x| recence(x) == plus_recente);
    let mut cands: Vec<Candidate> = Vec::new();
    for s in &srcs {
        let source = !coupe("source");
        let mut ns = if source { note_source(s, &q_marq, &q_mots) } else { 0.0 };
        // Une valeur actuelle, ou une date (qui change : reports, prolongations) : la source la plus récente passe devant.
        if source && (att.recent || att.date) && plus_recente > 0 && recence(s) == plus_recente && !toutes_pareilles {
            ns += if att.recent { 2.5 } else { 1.5 };
        }
        let bt = format!(" {} ", plat(&s.titre));
        if source && (att.recent || att.date) && REPORT.iter().any(|r| bt.contains(r)) {
            ns += 1.0;
        }
        let mut ps = phrases(&s.corps);
        ps.push(s.titre.clone());
        let nt = ps.len() - 1;
        for (k, p) in ps.into_iter().enumerate() {
            let pm = mots_utiles(&p);
            let communs = q_mots.iter().filter(|m| pm.contains(m)).count() as f32;
            let titre = if k == nt { -2.0 } else { 0.0 };
            let bp = format!(" {} ", plat(&p));
            let report = if REPORT.iter().any(|r| bp.contains(r)) { 1.0 } else { 0.0 };
            // La valeur actuelle : dans une source, la phrase de l'année la plus récente (« Recensement 2024 » plutôt que 2019).
            let an_max = mots(&p).iter().filter_map(|m| m.parse::<u32>().ok()).filter(|a| (1800..=2200).contains(a)).max().unwrap_or(0);
            let recente = if att.recent && an_max > 0 && an_max == recence(s) / 100 { 0.5 } else { 0.0 };
            cands.push(Candidate { s, note: ns + communs + titre + recente + report * if att.date { 2.0 } else { 0.3 }, p });
        }
    }
    if att.telephone {
        if coupe("telephone") {
            return None;
        }
        return simple(meilleur(&cands, telephone));
    }
    if let Some(op) = op
        && let Some(porte) = porte
        && !coupe("calculs")
        && let Some(r) = calculer(op, &cands, &att, &q_mots, &q_nombres, en, porte)
    {
        return Some(r);
    }
    if !(att.nombre || att.date) {
        return None;
    }
    if att.date && !coupe("dates") {
        if let Some(r) = meilleur(&cands, |p| choisir_date(p, &att, en)) {
            return simple(Some(r));
        }
        if !att.nombre {
            return None;
        }
    }
    if coupe("nombre") {
        return None;
    }
    simple(meilleur(&cands, |p| choisir_nombre(p, &att, &q_mots, &q_nombres)))
}

/// Le calcul que demande la question, sur deux sources (ou plus).
#[derive(Debug, Clone, Copy, PartialEq)]
enum Calcul {
    Age,
    Pourcent,
    Annees,
    Jours,
    Ecart,
    Somme,
}

fn calcul(question: &str) -> Option<Calcul> {
    let b = format!(" {} ", plat(question).chars().map(|c| if c.is_alphanumeric() || c == '\'' { c } else { ' ' }).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" "));
    let a = |l: &[&str]| l.iter().any(|m| b.contains(m));
    if a(&[" quel age ", " how old "]) {
        return Some(Calcul::Age);
    }
    if a(&["pour cent", "pourcent", "percent", "pourcentage", "percentage"]) && a(&["augment", "hausse", "baisse", "diminu", "increase", "decrease", "grow", "rise", "rose", "fall", "fell", "drop", "progress", "recul"]) {
        return Some(Calcul::Pourcent);
    }
    if a(&["combien d'annees", "combien d'ans", "how many years"]) {
        return Some(Calcul::Annees);
    }
    if a(&["combien de jours", "how many days"]) && a(&[" apres ", " after ", " entre ", " between ", " inclus", " visible", " avant ", " before ", " from ", " du premier"]) {
        return Some(Calcul::Jours);
    }
    if a(&[" de plus que ", " de moins que ", " more than ", " fewer than ", " less than ", " than the ", " than ", " difference ", " ecart ", " d'ecart "]) && a(&["combien", "how many", "how much", "quelle difference", "what is the difference"]) {
        return Some(Calcul::Ecart);
    }
    if a(&[" en tout ", " au total ", " in total ", " total ", " altogether ", " combined ", " cumule", " over the two ", " sur les deux ", " together ", " enchainant ", " additionn"]) {
        return Some(Calcul::Somme);
    }
    None
}

/// La meilleure phrase de chaque source qui donne une valeur, de la mieux notée à la moins bien notée.
fn par_source<F, T>(cands: &[Candidate], lire: F) -> Vec<(f32, T, String, usize)>
where
    F: Fn(&str) -> Option<(T, f32)>,
{
    let mut v: Vec<(f32, T, String, usize)> = Vec::new();
    for c in cands {
        let Some((x, bonus)) = lire(&c.p) else { continue };
        let note = c.note + bonus;
        match v.iter_mut().find(|e| e.3 == c.s.n) {
            Some(e) if e.0 >= note => {}
            Some(e) => *e = (note, x, c.p.clone(), c.s.n),
            None => v.push((note, x, c.p.clone(), c.s.n)),
        }
    }
    v.sort_by(|a, b| b.0.total_cmp(&a.0));
    v
}

fn dates_completes(p: &str) -> Option<(Vec<Date>, f32)> {
    let mut ds = dates(p);
    if let Some(a) = ds.iter().map(|d| d.a).find(|&a| a > 0) {
        for d in &mut ds {
            if d.a == 0 {
                d.a = a;
            }
        }
    }
    ds.retain(|d| d.a > 0);
    (!ds.is_empty()).then_some((ds, 0.5))
}

fn annees(p: &str, q_mots: &[String]) -> Option<(f64, f32)> {
    let (jetons, ns) = nombres(p);
    let mut best: Option<(f32, f64)> = None;
    for n in ns.iter().filter(|n| n.valeur.fract() == 0.0 && (1000.0..=2100.0).contains(&n.valeur) && !n.ecrit.contains([' ', ',', '.'])) {
        let mut s = 0.0;
        for d in 1..=4usize {
            for k in [n.place.wrapping_sub(d), n.place + d] {
                if let Some(j) = jetons.get(k) {
                    s += mots_utiles(j).iter().filter(|m| q_mots.contains(m)).count() as f32 / d as f32;
                }
            }
        }
        if best.is_none_or(|b| s > b.0) {
            best = Some((s, n.valeur));
        }
    }
    best.map(|(s, v)| (v, 0.3 * s))
}

/// Le résultat lu dans la réponse du JEPA : après « Réponse : » / « Answer: », sinon après le dernier « = », sinon le
/// premier nombre (« Il y a 119 jours entre… »).
fn resultat(t: &str) -> Option<String> {
    let bas = t.to_lowercase();
    let seg = ["réponse", "answer"].iter().filter_map(|m| bas.rfind(m).map(|i| &t[i..])).next().or_else(|| t.rfind('=').map(|i| &t[i + 1..])).unwrap_or(t);
    let n = nombres(seg.lines().next().unwrap_or(seg)).1.into_iter().next()?;
    Some(n.ecrit.replace('−', "-"))
}

/// Le calcul demandé, confié au JEPA par `porte` (la porte de l'étoile) avec les nombres lus dans les sources :
/// (valeur, justification, sources citées). Aucune opération n'est faite ici.
fn calculer(op: Calcul, cands: &[Candidate], att: &Attente, q_mots: &[String], q_nombres: &[f64], en: bool, porte: &dyn Fn(&str) -> Option<String>) -> Option<(String, String, String)> {
    let deux = |v: &[(String, usize)]| -> String { v.iter().map(|x| format!("{} [{}]", x.0, x.1)).collect::<Vec<_>>().join("\n") };
    let d = |x: &Date| ecrire_date(*x, en);
    let (demande, cites): (String, Vec<(String, usize)>) = match op {
        Calcul::Age => {
            let nes = par_source(cands, |p| {
                let b = format!(" {} ", plat(p));
                if [" ne ", " nee ", " born ", "naissance"].iter().any(|m| b.contains(m)) { dates_completes(p).map(|(d, s)| (d[0], s + 2.0)) } else { None }
            });
            let (_, ne, pn, nn) = nes.into_iter().next()?;
            let evts = par_source(cands, |p| dates_completes(p).map(|(d, s)| (d[d.len() - 1], s)));
            let (_, ev, pe, ns) = evts.into_iter().find(|e| e.3 != nn)?;
            let q = if en { format!("How old is someone born in {} in {}?", ne.a, ev.a) } else { format!("Quel âge a une personne née en {} en {} ?", ne.a, ev.a) };
            (q, vec![(pn, nn), (pe, ns)])
        }
        Calcul::Annees => {
            let v = par_source(cands, |p| annees(p, q_mots));
            let (a, b) = (v.first()?, v.get(1)?);
            let (hi, lo) = if a.1 >= b.1 { (a.1, b.1) } else { (b.1, a.1) };
            (format!("Combien font {hi} - {lo} ?"), vec![(a.2.clone(), a.3), (b.2.clone(), b.3)])
        }
        Calcul::Jours => {
            let v = par_source(cands, dates_completes);
            let a = v.first()?;
            let mut ds: Vec<Date> = a.1.clone();
            let mut cites = vec![(a.2.clone(), a.3)];
            if let Some(b) = v.get(1) {
                ds.extend(b.1.iter().copied());
                cites.push((b.2.clone(), b.3));
            }
            let lo = *ds.iter().min_by_key(|x| (x.a, x.m, x.j))?;
            let hi = *ds.iter().max_by_key(|x| (x.a, x.m, x.j))?;
            if (lo.a, lo.m, lo.j) == (hi.a, hi.m, hi.j) {
                return None;
            }
            let q = if en { format!("How many days between {} and {}?", d(&lo), d(&hi)) } else { format!("Combien de jours entre le {} et le {} ?", d(&lo), d(&hi)) };
            (q, cites)
        }
        Calcul::Pourcent | Calcul::Ecart | Calcul::Somme => {
            let v = par_source(cands, |p| choisir_nombre(p, att, q_mots, q_nombres));
            let (a, b) = (v.first()?, v.get(1)?);
            let (x, y) = (valeur_de(&a.1)?, valeur_de(&b.1)?);
            let e = |z: f64| format!("{z}");
            let (hi, lo) = if x >= y { (x, y) } else { (y, x) };
            let q = match op {
                Calcul::Somme => format!("Combien font {} + {} ?", e(x), e(y)),
                Calcul::Ecart => format!("Combien font {} - {} ?", e(hi), e(lo)),
                _ => {
                    let baisse = q_mots.iter().any(|m| ["baisse", "diminu", "decrea", "fall", "fell", "drop", "recul"].iter().any(|b| m.starts_with(b)));
                    if baisse { format!("De combien de pour cent baisse {} pour passer à {} ?", e(hi), e(lo)) } else { format!("De combien de pour cent augmente {} pour passer à {} ?", e(lo), e(hi)) }
                }
            };
            (q, vec![(a.2.clone(), a.3), (b.2.clone(), b.3)])
        }
    };
    let texte = porte(&demande)?;
    let mut r = resultat(&texte)?;
    // Un nombre de jours « du premier au dernier jour inclus » compte les deux bouts : le JEPA le dit en ajoutant 1.
    if op == Calcul::Jours && q_mots.iter().any(|m| m.starts_with("inclu")) {
        let t = porte(&format!("Combien font {} + 1 ?", r.replace(' ', "")))?;
        r = resultat(&t)?;
    }
    let n = cites.iter().map(|c| c.1.to_string()).collect::<Vec<_>>().join(", ");
    Some((r, format!("{}\n{}", deux(&cites), texte.trim()), n))
}

fn valeur_de(ecrit: &str) -> Option<f64> {
    nombres(ecrit).1.first().map(|n| n.valeur)
}

/// La meilleure phrase qui donne une valeur : note de la phrase plus le bonus de la valeur.
fn meilleur<F, T>(cands: &[Candidate], lire: F) -> Option<(String, String, usize)>
where
    F: Fn(&str) -> Option<T>,
    T: Into<(String, f32)>,
{
    let mut best: Option<(f32, String, String, usize)> = None;
    for c in cands {
        let Some(x) = lire(&c.p) else { continue };
        let (v, bonus) = x.into();
        let note = c.note + bonus;
        if best.as_ref().is_none_or(|b| note > b.0) {
            best = Some((note, v, c.p.clone(), c.s.n));
        }
    }
    best.map(|(_, v, p, n)| (v, p, n))
}

fn telephone(p: &str) -> Option<(String, f32)> {
    let c: Vec<char> = p.chars().collect();
    let mut i = 0;
    while i < c.len() {
        if c[i].is_ascii_digit() || (c[i] == '+' && c.get(i + 1).is_some_and(char::is_ascii_digit)) {
            let mut j = i;
            let mut chiffres = 0;
            while j < c.len() && (c[j].is_ascii_digit() || matches!(c[j], ' ' | '.' | '-' | '+' | '(' | ')') && c.get(j + 1).is_some_and(|x| x.is_ascii_digit() || *x == '(')) {
                if c[j].is_ascii_digit() {
                    chiffres += 1;
                }
                j += 1;
            }
            if chiffres >= 8 {
                return Some((c[i..j].iter().collect::<String>().trim().to_string(), 2.0));
            }
            i = j.max(i + 1);
        } else {
            i += 1;
        }
    }
    None
}

fn choisir_date(p: &str, att: &Attente, en: bool) -> Option<(String, f32)> {
    let mut ds = dates(p);
    if ds.is_empty() {
        return None;
    }
    // L'année commune : une date sans année prend celle de la phrase.
    if let Some(a) = ds.iter().map(|d| d.a).find(|&a| a > 0) {
        for d in &mut ds {
            if d.a == 0 {
                d.a = a;
            }
        }
    }
    let w: Vec<String> = p.split_whitespace().map(plat).collect();
    let avant = |d: &Date, l: &[&str]| -> bool {
        let debut = d.place.saturating_sub(4);
        let fenetre = format!(" {} ", w[debut..d.place.min(w.len())].iter().map(|x| x.trim_matches(|c: char| !c.is_alphanumeric() && c != '\'')).collect::<Vec<_>>().join(" "));
        l.iter().any(|x| fenetre.contains(x))
    };
    let nouvelle = ds.iter().find(|d| avant(d, &["reporte", "repousse", "decale", "postponed", "moved to", "delayed to", "pushed back", "rescheduled", "prolonge", "extended", "desormais", " now ", "has moved"]));
    let d = if let Some(d) = nouvelle {
        *d
    } else if att.fin {
        *ds.iter().find(|d| avant(d, &["jusqu", " until ", " till ", " to ", " au ", " through ", " thru "])).unwrap_or(ds.last().unwrap())
    } else {
        ds[0]
    };
    let bonus = if nouvelle.is_some() { 1.0 } else { 0.5 };
    Some((ecrire_date(d, en), bonus))
}

fn choisir_nombre(p: &str, att: &Attente, q_mots: &[String], q_nombres: &[f64]) -> Option<(String, f32)> {
    let (jetons, ns) = nombres(p);
    if ns.is_empty() {
        return None;
    }
    let bas: Vec<String> = jetons.iter().map(|j| plat(j).trim_matches(|c: char| !c.is_alphanumeric() && c != '°').to_string()).collect();
    // Des litres demandés et des dimensions en centimètres (« 100 cm × 40 cm × 50 cm ») : le volume.
    if att.unite.iter().any(|u| u.starts_with("litre") || u.starts_with("liter")) && p.contains(['×', 'x']) && bas.iter().any(|b| b == "cm") {
        let dims: Vec<f64> = ns.iter().filter(|n| bas.get(n.place + 1).is_some_and(|b| b == "cm") || (jetons.get(n.place + 1).is_some_and(|b| b == "×" || b == "x") && bas.iter().skip(n.place).take(6).any(|b| b == "cm"))).map(|n| n.valeur).take(3).collect();
        if dims.len() == 3 {
            let v = dims.iter().product::<f64>() / 1000.0;
            return Some((format!("{}", (v * 100.0).round() / 100.0), 1.5));
        }
    }
    // « 1 h 52 » quand la question veut des minutes.
    if att.minutes {
        for w in 0..bas.len().saturating_sub(2) {
            if bas[w + 1] == "h"
                && let (Ok(h), Ok(m)) = (bas[w].parse::<u32>(), bas[w + 2].parse::<u32>())
                && h < 24
                && m < 60
            {
                return Some(((h * 60 + m).to_string(), 1.5));
            }
        }
    }
    let places: Vec<usize> = ns.iter().map(|n| n.place).collect();
    let annee = |n: &Nombre| n.valeur.fract() == 0.0 && (1800.0..=2100.0).contains(&n.valeur) && !n.ecrit.contains([' ', ',', '.']);
    let unite = |n: &Nombre| -> bool {
        if att.unite.is_empty() {
            return false;
        }
        let colle = plat(jetons[n.place].trim_start_matches(|c: char| c.is_ascii_digit() || matches!(c, ',' | '.' | '-' | '−')));
        let colle = colle.trim_matches(|c: char| !c.is_alphanumeric()).to_string();
        let fin = n.place + n.ecrit.split(' ').count();
        // L'unité collée (« 14kg »), ou dans les trois mots qui suivent sans passer une virgule (« 64 of them seated »).
        let mut suite: Vec<String> = Vec::new();
        for k in fin..(fin + 3).min(jetons.len()) {
            suite.push(bas[k].clone());
            if jetons[k].ends_with([',', '.', ';', ':']) || places.contains(&k) {
                break;
            }
        }
        att.unite.iter().any(|u| {
            let ok = |s: &str| !s.is_empty() && (s == u.as_str() || (u.chars().count() >= 3 && s.starts_with(u.as_str())));
            ok(&colle) || suite.first().is_some_and(|s| ok(s)) || suite.iter().skip(1).any(|s| u.chars().count() >= 4 && ok(s))
        })
    };
    // Les mots de la question autour du nombre, plus forts tout près (1 / distance), sans passer un autre nombre.
    let pres = |n: &Nombre| -> f32 {
        let mut s = 0.0;
        for (sens, borne) in [(-1i64, 3i64), (1, 3)] {
            for d in 1..=borne {
                let k = n.place as i64 + sens * d;
                if k < 0 || k as usize >= jetons.len() || (k as usize != n.place && places.contains(&(k as usize))) {
                    break;
                }
                if sens < 0 && jetons[k as usize].ends_with(',') {
                    break;
                }
                for m in mots_utiles(&jetons[k as usize]) {
                    if q_mots.contains(&m) {
                        s += 1.0 / d as f32;
                    }
                }
                if sens > 0 && jetons[k as usize].ends_with(',') {
                    break;
                }
            }
        }
        s
    };
    let ns: Vec<Nombre> = ns.iter().filter(|n| !q_nombres.contains(&n.valeur)).cloned().collect();
    if ns.is_empty() {
        return None;
    }
    let gardes: Vec<&Nombre> = ns.iter().filter(|n| att.annee || !annee(n)).collect();
    let gardes: Vec<&Nombre> = if gardes.is_empty() { ns.iter().collect() } else { gardes };
    let avec_unite: Vec<&Nombre> = gardes.iter().copied().filter(|n| unite(n)).collect();
    let pool = if avec_unite.is_empty() { gardes } else { avec_unite.clone() };
    let bonus_unite = if avec_unite.is_empty() { if att.unite.is_empty() { 0.0 } else { -1.0 } } else { 1.5 };
    let choisi = if att.max {
        pool.iter().max_by(|a, b| a.valeur.total_cmp(&b.valeur)).copied()
    } else if att.min {
        pool.iter().min_by(|a, b| a.valeur.total_cmp(&b.valeur)).copied()
    } else {
        let mut best: Option<(f32, &Nombre)> = None;
        for n in &pool {
            let s = pres(n);
            if best.is_none_or(|b| s > b.0) {
                best = Some((s, n));
            }
        }
        best.map(|b| b.1)
    }?;
    let ecrit = choisi.ecrit.replace('−', "-");
    Some((ecrit, bonus_unite + 0.5))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nombres_entiers() {
        let (_, n) = nombres("Weight: 14.2 kg. Range: 35 km");
        assert_eq!(n[0].ecrit, "14.2");
        let (_, n) = nombres("batterie de 4 700 mAh, 256 Go");
        assert_eq!(n[0].ecrit, "4 700");
        assert_eq!(n[1].valeur, 256.0);
        assert_eq!(phrases("Weight: 14.2 kg. Range: 35 km.").len(), 2);
    }

    #[test]
    fn source_par_le_titre() {
        let s = "[1] Zéphyr Z9 — fiche technique (zephyr-mobile.exemple)\nÉcran de 6,4 pouces, batterie de 4 700 mAh, 256 Go de stockage.\n\n[2] Zéphyr Z9 Max — fiche technique (zephyr-mobile.exemple)\nÉcran de 6,9 pouces, batterie de 5 500 mAh.";
        let (v, _, n) = lire("Quelle est la capacité de la batterie du téléphone Zéphyr Z9, en mAh ?", s, false, None).unwrap();
        assert_eq!((v.as_str(), n.as_str()), ("4 700", "1"));
    }

    #[test]
    fn date_reportee_et_fin() {
        let s = "[1] Bridge nearly finished (news.example, 4 May 2026)\nThe council expects the bridge to open to traffic on 1 September 2026.\n\n[2] Bridge: opening delayed (news.example, 21 August 2026)\nThe opening has been moved to 15 November 2026.";
        let (v, _, n) = lire("When does the new Clearwater bridge open to traffic?", s, true, None).unwrap();
        assert_eq!((v.as_str(), n.as_str()), ("15 November 2026", "2"));
        let s = "[1] Summer reading challenge (library.example)\nThe challenge runs from June 20 to August 31, 2027.";
        let (v, _, _) = lire("On what date does the summer reading challenge end?", s, true, None).unwrap();
        assert_eq!(v, "31 August 2027");
    }

    #[test]
    fn telephone_huit_chiffres() {
        let s = "[1] Mairie (mairie.exemple)\nOuverte de 9 h à 17 h. Téléphone : 02 98 45 12 30.";
        let (v, _, _) = lire("Quel est le numéro de téléphone de la mairie ?", s, false, None).unwrap();
        assert_eq!(v, "02 98 45 12 30");
    }
}
