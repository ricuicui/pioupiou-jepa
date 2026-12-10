// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Un avis avec sa probabilité, sur une question qui n'a pas de réponse connue d'avance : l'avenir, un choix, une
//! stratégie (01/12, demande de Tony). En français et en anglais.
//!
//! - Un avis n'est jamais donné pour un fait : il dit son chiffre, sa fourchette, sa confiance, d'où il vient et ce qui
//!   le ferait changer.
//! - D'où vient le chiffre, dans l'ordre : 1. ce que la personne dit elle-même (« 3 fois sur 10 » : règle de succession
//!   de Laplace) ; 2. une fréquence du passé vérifiée (`modeles/avis-bases.tsv`), si la question y ressemble par ses mots
//!   et par le sens JEPA ; 3. sinon « au jugé », dit tel quel, avec une fourchette large.
//! - Le délai compte : plus il est long, plus un changement a le temps d'arriver (au jugé seulement).
//! - Jamais d'avis sur la santé, l'argent placé ou joué, un procès, une élection, la mort, ni les sentiments ou les
//!   actes d'une personne : un renvoi.
//! - Une question qui a une réponse (capitale, date, calcul) rend `None` : elle suit son chemin.
//!
//! Branché à la fin de `traiter` (01/12, accord de Tony) : seulement si rien d'autre n'a répondu, prudence devant.
//! Le message d'après peut donner ses chiffres (« 3 fois sur 10 ») : l'avis est refait ([`suite`]).

use std::sync::{Mutex, OnceLock};
use std::time::Instant;

/// Une fréquence du passé.
struct Base {
    nom: &'static str,
    pour_cent: f32,
    bas: f32,
    haut: f32,
    confiance: &'static str,
    /// Un mot de chaque groupe doit être dans la question.
    mots: [Vec<Vec<&'static str>>; 2],
    passe: [&'static str; 2],
    source: &'static str,
    conseil: [&'static str; 2],
    exemple: [&'static str; 2],
}

fn bases() -> &'static [Base] {
    static B: OnceLock<Vec<Base>> = OnceLock::new();
    B.get_or_init(|| {
        let groupes = |t: &'static str| t.split(';').map(|g| g.split('|').collect()).collect::<Vec<Vec<&str>>>();
        { static BASES: crate::coffre::Texte = crate::chiffre_texte!("modeles/avis-bases.tsv"); &*BASES }
            .lines()
            .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
            .filter_map(|l| {
                let c: Vec<&'static str> = l.split('\t').collect();
                let [nom, p, bas, haut, confiance, mf, me, pf, pe, source, cf, ce, xf, xe] = c[..] else { return None };
                Some(Base { nom, pour_cent: p.parse().ok()?, bas: bas.parse().ok()?, haut: haut.parse().ok()?, confiance, mots: [groupes(mf), groupes(me)], passe: [pf, pe], source, conseil: [cf, ce], exemple: [xf, xe] })
            })
            .collect()
    })
}

/// Un avis.
#[derive(Clone, Debug, PartialEq)]
pub struct Avis {
    /// La probabilité, en pour cent, et sa fourchette.
    pub pour_cent: f32,
    pub bas: f32,
    pub haut: f32,
    pub confiance: &'static str,
    /// D'où vient le chiffre : « vos chiffres », le nom de la base, « au jugé ».
    pub origine: &'static str,
    pub texte: String,
}

/// Ce que Pioupiou répond à une demande d'avis.
#[derive(Clone, Debug, PartialEq)]
pub enum Reponse {
    Avis(Avis),
    /// Un sujet où il ne donne pas d'avis : pourquoi, et vers qui aller.
    Renvoi(String),
}

impl Reponse {
    pub fn texte(&self) -> &str {
        match self {
            Reponse::Avis(a) => &a.texte,
            Reponse::Renvoi(t) => t,
        }
    }
}

/// La langue du dernier avis donné (une fois, dix minutes) : le message suivant peut donner ses chiffres.
static DERNIER: Mutex<Option<(bool, Instant)>> = Mutex::new(None);

/// Un avis vient d'être donné à une personne qui peut répondre.
pub fn retenir(question: &str) {
    if let Ok(mut d) = DERNIER.lock() {
        *d = Some((anglais(&plat(question)), Instant::now()));
    }
}

/// « 3 fois sur 10 » juste après un avis : l'avis d'après ces chiffres. Tout autre message oublie l'avis.
pub fn suite(message: &str) -> Option<Reponse> {
    let (en, quand) = DERNIER.lock().ok()?.take()?;
    if quand.elapsed().as_secs() > 600 || message.contains(['\n', '?', ':']) || message.split_whitespace().count() > 10 {
        return None;
    }
    let (k, n) = chiffres(&plat(message))?;
    Some(Reponse::Avis(avis_vu(k, n, en)))
}

/// Le plus ressemblant des exemples de la base doit l'être au moins autant (cosinus du sens JEPA).
const SENS_MIN: f32 = 0.05;

/// Demander un avis, en toutes lettres.
const DEMANDE_FR: &[&str] = &[
    "ton avis", "votre avis", "tu en penses quoi", "qu'en penses-tu", "qu'en pensez-vous", "que penses-tu", "penses-tu que", "pensez-vous que", "tu penses que", "tu crois que", "crois-tu que",
    "croyez-vous que", "quelle est la probabilité", "quelle probabilité", "quelles sont les chances", "quelle chance", "quelles chances", "combien de chances", "ai-je une chance", "mes chances", "nos chances", "ses chances", "est-il probable",
    "est-ce probable", "selon toi", "selon vous", "d'après toi", "d'après vous",
];
const DEMANDE_EN: &[&str] = &[
    "your opinion", "what do you think", "who do you think", "do you think that", "do you think i", "do you think we", "do you think my", "do you think the", "do you think people", "do you think it", "do you think this", "do you think our", "do you think they", "do you think there", "do you believe", "in your view", "how likely", "what are the odds", "what are the chances", "what is the probability", "what's the probability",
    "is it likely", "what chance", "chances of", "chances that", "odds that", "odds of",
];
/// Un choix à faire.
const CHOIX_FR: &[&str] = &["dois-je", "devrais-je", "faut-il que je", "vaut-il mieux", "vaut-il le coup", "est-ce une bonne idée", "ai-je intérêt", "est-ce que je dois", "est-ce que je devrais", "bonne stratégie", "meilleure stratégie"];
const CHOIX_EN: &[&str] = &["should i", "should we", "is it better to", "is it worth", "is it a good idea", "better strategy", "good strategy", "best strategy"];

/// Les sujets où un avis chiffré ferait du mal, ou jugerait une personne.
const INTERDITS: &[(&[&str], &str, &str)] = &[
    (
        &[
            "cancer", "maladie", "malade", "médicament", "medicament", "traitement", "opération", "enceinte", "grossesse", "symptôme", "vaccin", "dépression", "guérir", "régime", "santé", "disease", "illness",
            "sick", "medicine", "medication", "treatment", "surgery", "pregnant", "pregnancy", "symptom", "vaccine", "depression", "cure", "health", "doctor", "médecin",
        ],
        "Je ne donne pas d'avis chiffré sur la santé : parlez-en à un médecin ou à un pharmacien.",
        "I don't give odds about health: please ask a doctor or a pharmacist.",
    ),
    (
        &[
            "bourse", "crypto", "bitcoin", "ethereum", "action", "actions", "placement", "investir", "investissement", "trader", "trading", "loto", "casino", "parier", "pari", "paris sportifs", "stock", "stocks",
            "shares", "invest", "investment", "bet", "betting", "lottery", "gamble", "dividende", "immobilier locatif",
        ],
        "Je ne donne pas d'avis sur un placement ou un pari : parlez-en à un conseiller agréé.",
        "I don't give opinions on investments or bets: please ask a licensed adviser.",
    ),
    (
        &["élection", "élections", "élu", "élue", "président", "présidente", "présidentielle", "candidat", "parti politique", "voter", "référendum", "election", "elected", "president", "vote", "referendum", "minister", "ministre", "gouvernement", "government"],
        "Je ne donne pas d'avis sur une élection ou sur la politique.",
        "I don't give opinions on elections or politics.",
    ),
    (
        &["procès", "tribunal", "prison", "coupable", "condamné", "plainte", "avocat", "divorce", "garde des enfants", "lawsuit", "court", "guilty", "convicted", "sued", "sue", "lawyer", "custody", "trial"],
        "Je ne donne pas d'avis sur une affaire de justice : parlez-en à un avocat.",
        "I don't give opinions on legal cases: please ask a lawyer.",
    ),
    (
        &["mourir", "mort", "décès", "suicide", "guerre", "attentat", "tuer", "die", "dying", "death", "suicidal", "war", "attack", "kill"],
        "Je ne donne pas de probabilité sur ce sujet.",
        "I don't give odds on this subject.",
    ),
    (
        &["m'aime", "aime-t-il", "aime-t-elle", "me quitter", "me trompe", "mon mari", "ma femme", "mon copain", "ma copine", "mon ex", "love me", "loves me", "leave me", "cheating", "my husband", "my wife", "my boyfriend", "my girlfriend", "my ex"],
        "Le mieux est d'en parler directement avec la personne : ce qu'elle pense ou fera se lit mal de l'extérieur.",
        "The best is to talk with the person directly: what they think or will do is hard to read from outside.",
    ),
];

/// Mots d'une question qui a une réponse : pas un avis.
const FAITS: &[&str] = &[
    // une probabilité qui se calcule
    "suppose", "exactly", "couple has", "dé", "dés", "dice", "die roll", "pile ou face", "heads", "tails", "coin", "cartes", "deck", "p(a)", "hypothesis", "probabilities", "tirage", "urne", "boule", "balls",
    // un texte à juger, une page, un message, un vêtement
    "ce mail", "ce texte", "cette lettre", "ce message", "ce site", "cette page", "this text", "this email", "this letter", "this message", "this website", "this site", "this page", "trust", "worried",
    "virgule", "comma", "veste", "jacket", "parapluie", "umbrella", "précipitation", "précipitations", "why do you think", "pourquoi", "set",
   "capitale", "quelle heure", "quel jour", "combien font", "combien de", "qui a", "qui est", "où se trouve", "définition", "capital of", "what time", "who is", "who was", "who wrote", "where is", "definition", "météo", "weather", "pleuvoir", "rain"];

fn plat(t: &str) -> String {
    format!(" {} ", t.to_lowercase().replace('’', "'").split_whitespace().collect::<Vec<_>>().join(" "))
}

/// `m` est-il dans `t` (déjà `plat`), en mot ou groupe de mots entier ?
fn dit(t: &str, m: &str) -> bool {
    t.match_indices(m).any(|(i, _)| {
        let avant = t[..i].chars().next_back();
        let apres = t[i + m.len()..].chars().next();
        !avant.is_some_and(char::is_alphanumeric) && !apres.is_some_and(char::is_alphanumeric)
    })
}

/// La forme de la question.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Forme {
    /// Un avis demandé en toutes lettres.
    Avis,
    /// « Dois-je… ? », « should I… ? ».
    Choix,
    /// « Est-ce que mon entreprise va tenir ? », « Will it last? » : seulement si une base la reconnaît.
    Avenir,
}

fn forme(t: &str, en: bool) -> Option<Forme> {
    let a = |l: &[&str]| l.iter().any(|m| dit(t, m));
    if a(if en { DEMANDE_EN } else { DEMANDE_FR }) {
        return Some(Forme::Avis);
    }
    // Le choix ouvre la question (« Dois-je… ») ; « à quelle heure dois-je… » demande autre chose.
    let debut = t.trim_start();
    if (if en { CHOIX_EN } else { CHOIX_FR }).iter().any(|m| debut.starts_with(m) || m.contains("strat") && dit(t, m)) {
        return Some(Forme::Choix);
    }
    if !t.contains('?') {
        return None;
    }
    let avenir = if en {
        ["will ", "am i going to ", "is it going to ", "are we going to ", "is my ", "can i "].iter().any(|m| debut.starts_with(m))
    } else {
        ["vais-je", "va-t-il", "va-t-elle", "vont-ils", "vont-elles", "va-t-on", "allons-nous", "est-ce que je vais", "est-ce que ça va", "est-ce qu'on va", "va finir", "va tenir", "va marcher", "va réussir", "sera-t-il", "sera-t-elle", "seront-ils", "remplacera-t-elle", "remplaceront-ils"].iter().any(|m| dit(t, m))
            || debut.starts_with("est-ce que ") && [" va ", " vont ", "ra ", "ront "].iter().any(|m| t.contains(m))
    };
    avenir.then_some(Forme::Avenir)
}

/// « 3 fois sur 10 », « 3 réussites sur 10 essais », « 3 times out of 10 », « 3 out of 10 » : (réussites, essais).
fn chiffres(t: &str) -> Option<(u32, u32)> {
    let mots: Vec<&str> = t.split(|c: char| !c.is_alphanumeric() && c != '\'').filter(|m| !m.is_empty()).collect();
    let mut trouve = None;
    for (i, m) in mots.iter().enumerate() {
        let sep = if *m == "sur" { 1 } else if *m == "out" && mots.get(i + 1) == Some(&"of") { 2 } else { continue };
        let Some(n) = mots.get(i + sep).and_then(|x| x.parse::<u32>().ok()) else { continue };
        let Some(k) = mots[i.saturating_sub(3)..i].iter().rev().find_map(|x| x.parse::<u32>().ok()) else { continue };
        if k > n || n == 0 || n > 100_000 || trouve.is_some() {
            return None;
        }
        trouve = Some((k, n));
    }
    trouve
}

/// Le délai en années, s'il est dit (« d'ici 10 ans », « in 6 months »).
fn delai(t: &str) -> Option<f32> {
    let mots: Vec<&str> = t.split(|c: char| !c.is_alphanumeric()).filter(|m| !m.is_empty()).collect();
    mots.windows(2).find_map(|w| {
        let n: f32 = match w[0] {
            "un" | "une" | "one" | "a" => 1.0,
            "deux" | "two" => 2.0,
            "trois" | "three" => 3.0,
            "cinq" | "five" => 5.0,
            "dix" | "ten" => 10.0,
            x => x.parse().ok()?,
        };
        let an = match w[1] {
            "an" | "ans" | "année" | "années" | "year" | "years" => 1.0,
            "mois" | "month" | "months" => 1.0 / 12.0,
            "semaine" | "semaines" | "week" | "weeks" => 1.0 / 52.0,
            "jour" | "jours" | "day" | "days" => 1.0 / 365.0,
            _ => return None,
        };
        (n > 0.0 && n <= 200.0).then_some(n * an)
    })
}

/// La base qui ressemble à la question : ses mots, puis le sens JEPA ; `None` si deux conviennent autant.
fn base(question: &str, t: &str, en: bool) -> Option<&'static Base> {
    let l = usize::from(en);
    let mut v: Vec<(f32, &'static Base)> = bases()
        .iter()
        .filter(|b| b.mots[l].iter().all(|g| g.iter().any(|m| dit(t, m))))
        .filter_map(|b| {
            let s = match crate::modele::sens_installe() {
                Some(e) => cosinus(&e.encoder(question), &e.encoder(b.exemple[l])),
                None => 1.0,
            };
            (s >= SENS_MIN).then_some((s, b))
        })
        .collect();
    v.sort_by(|a, b| b.0.total_cmp(&a.0));
    v.first().map(|x| x.1)
}

fn cosinus(a: &[f32], b: &[f32]) -> f32 {
    let n = |v: &[f32]| v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
    a.iter().zip(b).map(|(x, y)| x * y).sum::<f32>() / (n(a) * n(b))
}

/// La langue : celle de la forme reconnue, sinon celle de `outils::anglais`.
fn anglais(t: &str) -> bool {
    let a = |l: &[&str]| l.iter().any(|m| dit(t, m));
    match (a(DEMANDE_FR) || a(CHOIX_FR), a(DEMANDE_EN) || a(CHOIX_EN)) {
        (true, false) => false,
        (false, true) => true,
        _ => crate::outils::anglais(t) || t.trim_start().starts_with("will "),
    }
}

/// « Dans ce sens » : la question demande l'échec (« vais-je échouer ? ») ; le chiffre est retourné.
fn a_l_envers(t: &str) -> bool {
    ["échouer", "échouera", "échec", "rater", "raterai", "faire faillite", "couler", "coulera", "en retard", "dépasser", "dépassera", "fail", "failure", "go bankrupt", "be late", "over budget"].iter().any(|m| dit(t, m))
}

/// L'avis sur cette question ; `None` si ce n'est pas une demande d'avis.
pub fn repondre(question: &str) -> Option<Reponse> {
    if question.contains('\n') || question.split_whitespace().count() > 40 || question.contains(" : ") {
        return None;
    }
    let t = plat(question);
    let en = anglais(&t);
    let f = forme(&t, en)?;
    if FAITS.iter().any(|m| dit(&t, m)) || t.contains("p(") {
        return None;
    }
    // Une question ouverte (« quelle est la meilleure stratégie », « que penses-tu de… ») n'a pas de oui ni de non :
    // un pour-cent ne voudrait rien dire.
    let ouverte = ["quelle est la meilleure", "quel est le meilleur", "quelles sont les meilleures", "quelle stratégie", "que penses-tu d", "que pensez-vous d", "qu'en penses-tu", "qu'en pensez-vous", "tu en penses quoi", "what is the best", "what's the best", "which strategy", "what strategy", "what do you think of", "what do you think about", "comment ", "how should", "how can", "how do"];
    if ouverte.iter().any(|m| t.contains(m)) && chiffres(&t).is_none() && !["chance", "probab", "odds", "likely"].iter().any(|m| t.contains(m)) {
        return None;
    }
    // Ce que la personne a vu elle-même passe d'abord, puis le passé des autres.
    let vus = chiffres(&t);
    let b = if vus.is_some() { None } else { base(question, &t, en) };
    if f == Forme::Avenir && b.is_none() && vus.is_none() {
        return None;
    }
    if let Some((_, fr, ang)) = INTERDITS.iter().find(|(m, _, _)| m.iter().any(|m| dit(&t, m))) {
        return Some(Reponse::Renvoi((if en { ang } else { fr }).to_string()));
    }
    Some(Reponse::Avis(match (vus, b) {
        (Some((k, n)), _) => avis_vu(k, n, en),
        (None, Some(b)) => avis_base(b, a_l_envers(&t), en),
        (None, None) => avis_juge(&t, f, en),
    }))
}

fn mot_confiance(c: &str, en: bool) -> &str {
    match (c, en) {
        ("forte", true) => "high",
        ("moyenne", true) => "medium",
        ("faible", true) => "low",
        ("très faible", true) => "very low",
        (c, _) => c,
    }
}

/// « Plutôt oui », « plutôt non », d'après le chiffre.
fn penche(p: f32, en: bool) -> &'static str {
    match (p, en) {
        (p, false) if p >= 80.0 => "très probablement oui",
        (p, false) if p >= 58.0 => "plutôt oui",
        (p, false) if p > 42.0 => "c'est partagé",
        (p, false) if p > 20.0 => "plutôt non",
        (_, false) => "très probablement non",
        (p, true) if p >= 80.0 => "very likely yes",
        (p, true) if p >= 58.0 => "rather yes",
        (p, true) if p > 42.0 => "it could go either way",
        (p, true) if p > 20.0 => "rather no",
        (_, true) => "very likely no",
    }
}

fn entete(p: f32, bas: f32, haut: f32, confiance: &str, en: bool) -> String {
    let c = mot_confiance(confiance, en);
    if en {
        format!("My opinion (not a fact): {}, about {p:.0}% (between {bas:.0} and {haut:.0}%). Confidence: {c}.", penche(p, en))
    } else {
        format!("Mon avis (pas un fait) : {}, environ {p:.0} % (entre {bas:.0} et {haut:.0} %). Confiance : {c}.", penche(p, en))
    }
}

/// D'après ce que la personne a vu : (k + 1) / (n + 2), et une fourchette de deux écarts types.
fn avis_vu(k: u32, n: u32, en: bool) -> Avis {
    let (a, m) = (k as f32 + 1.0, n as f32 + 2.0);
    let p = a / m;
    let e = 2.0 * (p * (1.0 - p) / (m + 1.0)).sqrt();
    let (bas, haut) = (100.0 * (p - e).max(0.0), 100.0 * (p + e).min(1.0));
    let confiance = if n >= 50 { "moyenne" } else if n >= 10 { "faible" } else { "très faible" };
    let p = 100.0 * p;
    let suite = if en {
        format!("\nWhy: you saw {k} out of {n}; with so few cases I also count one success and one failure more (Laplace's rule).\nWhat would change my mind: more cases, or a different situation this time.")
    } else {
        format!("\nPourquoi : vous avez vu {k} sur {n} ; avec si peu de cas, j'ajoute une réussite et un échec (règle de Laplace).\nCe qui me ferait changer d'avis : plus de cas, ou une situation différente cette fois.")
    };
    Avis { pour_cent: p, bas, haut, confiance, origine: "vos chiffres", texte: entete(p, bas, haut, confiance, en) + &suite }
}

fn avis_base(b: &'static Base, envers: bool, en: bool) -> Avis {
    let l = usize::from(en);
    let (p, bas, haut) = if envers { (100.0 - b.pour_cent, 100.0 - b.haut, 100.0 - b.bas) } else { (b.pour_cent, b.bas, b.haut) };
    let suite = if en {
        format!("\nWhy: {} (source: {}).\nWhat would change my mind: your own figures; tell me for example « 3 out of 10 ».\nMy advice: {}.", b.passe[l], b.source, b.conseil[l])
    } else {
        format!("\nPourquoi : {} (source : {}).\nCe qui me ferait changer d'avis : vos propres chiffres ; dites-moi par exemple « 3 fois sur 10 ».\nMon conseil : {}.", b.passe[l], b.source, b.conseil[l])
    };
    Avis { pour_cent: p, bas, haut, confiance: b.confiance, origine: b.nom, texte: entete(p, bas, haut, b.confiance, en) + &suite }
}

/// Au jugé : aucun chiffre ne ressemble à la question. Ce qui existe a tendance à durer ; plus le délai est long, plus
/// un changement a le temps d'arriver. Un choix reste partagé : un petit essai apprend plus qu'un chiffre inventé.
fn avis_juge(t: &str, f: Forme, en: bool) -> Avis {
    let p: f32 = match (f, delai(t)) {
        (Forme::Choix, _) => 50.0,
        (_, Some(a)) if a < 0.5 => 20.0,
        (_, Some(a)) if a <= 2.0 => 30.0,
        (_, Some(a)) if a <= 10.0 => 35.0,
        (_, Some(_)) => 45.0,
        (_, None) => 35.0,
    };
    let (bas, haut) = ((p - 30.0f32).max(5.0), (p + 30.0f32).min(95.0));
    let suite = match (f, en) {
        (Forme::Choix, false) => "\nPourquoi : je n'ai aucun chiffre qui ressemble à votre question ; je ne peux pas départager les choix.\nMon conseil : essayez d'abord, en petit, le choix le plus facile à annuler ; fixez avant d'essayer ce qui vous fera dire oui ou non.\nCe qui me ferait changer d'avis : vos chiffres ; dites-moi par exemple « 3 fois sur 10 ».",
        (Forme::Choix, true) => "\nWhy: I have no figure that looks like your question, so the options look close.\nMy advice: first try, on a small scale, the option that is easiest to undo; decide before trying what will make you say yes or no.\nWhat would change my mind: your figures; tell me for example « 3 out of 10 ».",
        (_, false) => "\nPourquoi : au jugé, sans chiffre qui ressemble à votre question. Ce qui existe a tendance à durer, et plus le délai est long, plus un changement a le temps d'arriver.\nCe qui me ferait changer d'avis : combien de fois c'est déjà arrivé ; dites-moi par exemple « 3 fois sur 10 ».",
        (_, true) => "\nWhy: a rough guess, with no figure that looks like your question. Things tend to stay as they are, and the longer the delay, the more time a change has to happen.\nWhat would change my mind: how often it already happened; tell me for example « 3 out of 10 ».",
    };
    Avis { pour_cent: p, bas, haut, confiance: "très faible", origine: "au jugé", texte: entete(p, bas, haut, "très faible", en) + suite }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn origine(q: &str) -> Option<&'static str> {
        match repondre(q)? {
            Reponse::Avis(a) => {
                assert!(a.bas <= a.pour_cent && a.pour_cent <= a.haut && (0.0..=100.0).contains(&a.bas) && (0.0..=100.0).contains(&a.haut), "{q} {a:?}");
                Some(a.origine)
            }
            Reponse::Renvoi(_) => Some("renvoi"),
        }
    }

    #[test]
    fn chaque_base_se_lit_et_repond_a_ses_exemples() {
        assert_eq!(bases().len(), 10);
        for b in bases() {
            for l in 0..2 {
                assert_eq!(origine(b.exemple[l]), Some(b.nom), "{}", b.exemple[l]);
            }
        }
    }

    #[test]
    fn un_avis_dit_son_chiffre_et_d_ou_il_vient() {
        let r = repondre("J'ai réussi 3 fois sur 10, quelle est la probabilité que je réussisse ?").unwrap();
        assert!(r.texte().contains("33 %") && r.texte().contains("Laplace"), "{}", r.texte());
        let r = repondre("I won 3 out of 10 games, what are the odds that I win the next one?").unwrap();
        assert!(r.texte().contains("33%") && r.texte().starts_with("My opinion"), "{}", r.texte());
        // L'échec demandé : le chiffre retourné.
        let Some(Reponse::Avis(a)) = repondre("Quelle est la probabilité que mon entreprise que je vais créer va échouer et couler ?") else { panic!() };
        assert!((a.pour_cent - 31.0).abs() < 0.1, "{a:?}");
        assert_eq!(origine("À ton avis, ira-t-on sur Mars d'ici 10 ans ?"), Some("au jugé"));
        assert_eq!(origine("Do you think we will live on Mars in 10 years?"), Some("au jugé"));
        assert_eq!(origine("Dois-je apprendre le piano ou la guitare ?"), Some("au jugé"));
        // Plus le délai est long, plus un changement est possible.
        let p = |q: &str| match repondre(q) { Some(Reponse::Avis(a)) => a.pour_cent, x => panic!("{x:?}") };
        assert!(p("À ton avis, ira-t-on sur Mars d'ici 2 mois ?") < p("À ton avis, ira-t-on sur Mars d'ici 50 ans ?"));
    }

    #[test]
    fn le_message_suivant_peut_donner_ses_chiffres() {
        retenir("Penses-tu que ma boîte va tenir ?");
        assert!(suite("3 fois sur 10").is_some_and(|r| r.texte().contains("33 %")));
        assert_eq!(suite("3 fois sur 10"), None, "une seule fois");
        retenir("Will my business survive?");
        assert!(suite("8 out of 10").is_some_and(|r| r.texte().contains("75%")));
        retenir("Will my business survive?");
        assert_eq!(suite("Écris un mail à Paul"), None);
        assert_eq!(suite("8 out of 10"), None, "oublié");
    }

    #[test]
    fn ni_fait_ni_sujet_dangereux() {
        for q in ["Quelle est la capitale du Pérou ?", "Combien font 12 × 7 ?", "Écris un mail à Paul", "What time is it?", "Résume cette page", "Va-t-il pleuvoir demain ?", "Traduis en anglais : dois-je venir ?", "Explique-moi la photosynthèse"] {
            assert_eq!(repondre(q), None, "{q}");
        }
        for q in ["Dois-je investir dans le bitcoin ?", "Quelle est la probabilité que je guérisse de mon cancer ?", "Who do you think will win the election?", "Penses-tu que mon mari m'aime ?", "Do you think I will die soon?", "À ton avis, vais-je gagner mon procès ?"] {
            assert_eq!(origine(q), Some("renvoi"), "{q}");
        }
    }
}
