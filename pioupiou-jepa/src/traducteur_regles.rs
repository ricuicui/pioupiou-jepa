// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Règles du traducteur pour ce que la statistique traduit de travers (décembre 2026) :
//! heures, expressions figées, faux amis, « depuis + présent », accords et négation en français.
//! Écrites de tête, jamais à partir des phrases d'un banc.

use super::{Vocab, jetons, recoller};

// ——— Heures ———

fn entier(m: &str) -> Option<u32> {
    if m.is_empty() || m.len() > 2 || !m.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    m.parse().ok()
}

/// Une heure française en anglais : 8, 15 → « 8:15 » ; 19, 0 → « 7 pm » ; 19, 30 → « 7:30 pm ».
pub fn heure_en(h: u32, m: Option<u32>) -> String {
    let (h12, pm) = if h > 12 { (h - 12, true) } else { (h, h == 12 && m.is_none()) };
    match (m, pm) {
        (Some(m), true) => format!("{h12}:{m:02} pm"),
        (Some(m), false) => format!("{h12}:{m:02}"),
        (None, true) => format!("{h12} pm"),
        (None, false) => format!("{h12} am"),
    }
}

/// Une heure anglaise en français : 8, 15, matin → « 8 h 15 » ; 7, 0, soir → « 19 h ».
pub fn heure_fr(h: u32, m: u32, pm: bool) -> String {
    let h = if pm && h < 12 { h + 12 } else if !pm && h == 12 { 12 } else { h };
    if m == 0 { format!("{h} h") } else { format!("{h} h {m:02}") }
}

/// Les heures réunies en un seul mot, déjà écrit dans la langue cible (recopié tel quel), et
/// « le train de 8 h 15 » ↔ « the 8:15 train ».
pub fn heures(mots: Vec<String>, fr_source: bool) -> Vec<String> {
    let bas: Vec<String> = mots.iter().map(|m| m.to_lowercase()).collect();
    let mut r: Vec<String> = Vec::with_capacity(mots.len());
    let mut est_heure: Vec<bool> = Vec::new();
    let mut i = 0;
    while i < mots.len() {
        let b = &bas[i];
        let mut pris = None;
        if fr_source {
            // « 8 h 15 », « 19 h », « 8h15 », « 19h »
            if let (Some(h), Some("h")) = (entier(b), bas.get(i + 1).map(String::as_str)) {
                if h <= 23 {
                    match bas.get(i + 2).and_then(|x| entier(x).filter(|_| x.len() == 2)) {
                        Some(m) if m < 60 => pris = Some((heure_en(h, Some(m)), 3)),
                        _ => pris = Some((heure_en(h, None), 2)),
                    }
                }
            } else if let Some((a, z)) = b.split_once('h')
                && let Some(h) = entier(a)
                && h <= 23
                && (z.is_empty() || (z.len() == 2 && entier(z).is_some_and(|m| m < 60)))
            {
                pris = Some((heure_en(h, entier(z)), 1));
            }
        } else {
            // « 8:15 », « 8:15 am », « 7 pm », « 7:30 p.m. »
            let suivant = |k: usize| bas.get(i + k).map(String::as_str);
            let meridien = |k: usize| -> Option<(bool, usize)> {
                match suivant(k) {
                    Some("am") | Some("a.m.") => Some((false, 1)),
                    Some("pm") | Some("p.m.") => Some((true, 1)),
                    Some("a") | Some("p") if suivant(k + 1) == Some(".") && suivant(k + 2) == Some("m") => Some((suivant(k) == Some("p"), 3 + usize::from(suivant(k + 3) == Some(".")))),
                    _ => None,
                }
            };
            if let Some(h) = entier(b).filter(|&h| h <= 23) {
                if suivant(1) == Some(":") && let Some(m) = suivant(2).and_then(|x| entier(x).filter(|_| x.len() == 2)).filter(|&m| m < 60) {
                    let (pm, n) = meridien(3).unwrap_or((false, 0));
                    pris = Some((heure_fr(h, m, pm), 3 + n));
                } else if let Some((pm, n)) = meridien(1).filter(|_| h <= 12) {
                    pris = Some((heure_fr(h, 0, pm), 1 + n));
                }
            } else if let Some((a, z)) = b.split_once(':')
                && let (Some(h), Some(m)) = (entier(a), entier(z))
                && h <= 23
                && m < 60
                && z.len() == 2
            {
                let (pm, n) = meridien(1).unwrap_or((false, 0));
                pris = Some((heure_fr(h, m, pm), 1 + n));
            }
        }
        match pris {
            Some((t, n)) => {
                r.push(t);
                est_heure.push(true);
                i += n;
            }
            None => {
                r.push(mots[i].clone());
                est_heure.push(false);
                i += 1;
            }
        }
    }
    // « le train de 8:15 » → « le 8:15 train » (le décodeur suit alors l'ordre anglais) ;
    // « the 8 h 15 train » → « the train of 8 h 15 ».
    let det = |m: &str| matches!(m.to_lowercase().as_str(), "le" | "la" | "l'" | "les" | "the");
    let mut k = 0;
    while k < r.len() {
        if fr_source && k + 3 < r.len() && det(&r[k]) && r[k + 2].to_lowercase() == "de" && est_heure[k + 3] && r[k + 1].chars().all(char::is_alphabetic) {
            let h = r.remove(k + 3);
            est_heure.remove(k + 3);
            r.remove(k + 2);
            est_heure.remove(k + 2);
            r.insert(k + 1, h);
            est_heure.insert(k + 1, true);
        } else if !fr_source && k + 2 < r.len() && det(&r[k]) && est_heure[k + 1] && r[k + 2].chars().all(char::is_alphabetic) {
            let h = r.remove(k + 1);
            est_heure.remove(k + 1);
            r.insert(k + 2, "of".into());
            r.insert(k + 3, h);
            est_heure.insert(k + 2, false);
            est_heure.insert(k + 3, true);
        }
        k += 1;
    }
    r
}

// ——— Expressions figées ———

/// Expressions figées (français, anglais) : reconnues telles quelles et rendues par leur
/// équivalent, dans les deux sens. Les formes conjuguées courantes sont écrites à part.
pub const EXPRESSIONS: &[(&str, &str)] = &[
    ("il pleut des cordes", "it's raining cats and dogs"),
    ("il pleuvait des cordes", "it was raining cats and dogs"),
    ("pleut des cordes", "is raining cats and dogs"),
    ("ce n'est pas la mer à boire", "it's not the end of the world"),
    ("c'est pas la mer à boire", "it's not the end of the world"),
    ("vendre la peau de l'ours avant de l'avoir tué", "count your chickens before they hatch"),
    ("vendre la peau de l'ours", "count your chickens before they hatch"),
    ("tourner autour du pot", "beat around the bush"),
    ("tourne autour du pot", "is beating around the bush"),
    ("tournez autour du pot", "are beating around the bush"),
    ("tourne pas autour du pot", "don't beat around the bush"),
    ("tournez pas autour du pot", "don't beat around the bush"),
    ("vendre la mèche", "let the cat out of the bag"),
    ("a vendu la mèche", "let the cat out of the bag"),
    ("ont vendu la mèche", "let the cat out of the bag"),
    ("vend la mèche", "lets the cat out of the bag"),
    ("coûter les yeux de la tête", "cost an arm and a leg"),
    ("coûte les yeux de la tête", "costs an arm and a leg"),
    ("a coûté les yeux de la tête", "cost an arm and a leg"),
    ("casser sa pipe", "kick the bucket"),
    ("a cassé sa pipe", "kicked the bucket"),
    ("poser un lapin", "stand someone up"),
    ("m'a posé un lapin", "stood me up"),
    ("nous a posé un lapin", "stood us up"),
    ("avoir le cafard", "feel blue"),
    ("j'ai le cafard", "I feel blue"),
    ("il a le cafard", "he feels blue"),
    ("elle a le cafard", "she feels blue"),
    ("avoir un poil dans la main", "be bone idle"),
    ("a un poil dans la main", "is bone idle"),
    ("mettre les pieds dans le plat", "put your foot in it"),
    ("a mis les pieds dans le plat", "put his foot in it"),
    ("donner sa langue au chat", "give up guessing"),
    ("je donne ma langue au chat", "I give up"),
    ("tomber dans les pommes", "faint"),
    ("est tombé dans les pommes", "fainted"),
    ("est tombée dans les pommes", "fainted"),
    ("avoir d'autres chats à fouetter", "have bigger fish to fry"),
    ("j'ai d'autres chats à fouetter", "I have bigger fish to fry"),
    ("quand les poules auront des dents", "when pigs fly"),
    ("en un clin d'oeil", "in the blink of an eye"),
    ("en un clin d'œil", "in the blink of an eye"),
    ("faire la grasse matinée", "sleep in"),
    ("fait la grasse matinée", "slept in"),
    ("a fait la grasse matinée", "slept in"),
    ("avoir la grosse tête", "be big-headed"),
    ("prendre ses jambes à son cou", "take to one's heels"),
    ("a pris ses jambes à son cou", "took to his heels"),
    ("se mettre sur son trente et un", "dress to the nines"),
    ("les doigts dans le nez", "with one hand tied behind my back"),
    ("c'est du gâteau", "it's a piece of cake"),
    ("c'est simple comme bonjour", "it's as easy as pie"),
    ("simple comme bonjour", "as easy as pie"),
    ("à la bonne franquette", "without any fuss"),
    ("ça ne casse pas trois pattes à un canard", "it's nothing to write home about"),
    ("il n'y a pas de quoi fouetter un chat", "it's no big deal"),
    ("chercher midi à quatorze heures", "overcomplicate things"),
    ("cherche midi à quatorze heures", "is overcomplicating things"),
    ("cherchez pas midi à quatorze heures", "don't overcomplicate things"),
    ("avoir le coup de foudre", "fall in love at first sight"),
    ("un coup de foudre", "love at first sight"),
    ("mettre la charrue avant les bœufs", "put the cart before the horse"),
    ("mettre la charrue avant les boeufs", "put the cart before the horse"),
    ("appeler un chat un chat", "call a spade a spade"),
    ("raconter des salades", "tell tall tales"),
    ("avoir le trac", "have stage fright"),
    ("a le trac", "has stage fright"),
    ("j'ai le trac", "I have stage fright"),
    ("coûter la peau des fesses", "cost an arm and a leg"),
    ("coûte la peau des fesses", "costs an arm and a leg"),
    ("être dans la lune", "have your head in the clouds"),
    ("est dans la lune", "has his head in the clouds"),
    ("avoir le bras long", "have friends in high places"),
    ("faire d'une pierre deux coups", "kill two birds with one stone"),
    ("faire la sourde oreille", "turn a deaf ear"),
    ("fait la sourde oreille", "turns a deaf ear"),
    ("se serrer la ceinture", "tighten our belts"),
    ("tirer les vers du nez", "worm it out of"),
    ("revenons à nos moutons", "let's get back to the point"),
    ("à vos souhaits", "bless you"),
    ("bon appétit", "enjoy your meal"),
    ("n'hésitez pas à", "do not hesitate to"),
    ("n'hésite pas à", "don't hesitate to"),
    ("veuillez agréer", "yours sincerely"),
    ("je vous prie d'agréer", "yours sincerely"),
    ("dans l'attente de votre réponse", "I look forward to hearing from you"),
    ("je reste à votre disposition", "I remain at your disposal"),
    ("ça marche", "sounds good"),
    ("ça vaut le coup", "it's worth it"),
    ("au fur et à mesure", "as we go along"),
    ("ras le bol", "fed up"),
    ("j'en ai marre", "I'm fed up"),
    ("on verra bien", "we'll see"),
    ("tant pis", "never mind"),
    ("tant mieux", "so much the better"),
    ("à tout à l'heure", "see you later"),
    ("à plus tard", "see you later"),
    ("il fait un froid de canard", "it's freezing cold"),
    ("un froid de canard", "freezing cold"),
    ("avoir une faim de loup", "be starving"),
    ("j'ai une faim de loup", "I'm starving"),
    ("dormir comme une souche", "sleep like a log"),
    ("a dormi comme une souche", "slept like a log"),
    ("parler français comme une vache espagnole", "speak broken French"),
    ("les carottes sont cuites", "the game is up"),
    ("pédaler dans la semoule", "spin your wheels"),
    ("avoir un chat dans la gorge", "have a frog in your throat"),
    ("j'ai un chat dans la gorge", "I have a frog in my throat"),
];

/// Expressions anglaises (anglais, français) sans équivalent mot à mot.
pub const EXPRESSIONS_EN: &[(&str, &str)] = &[
    ("let the cat out of the bag", "vendre la mèche"),
    ("he let the cat out of the bag", "il a vendu la mèche"),
    ("she let the cat out of the bag", "elle a vendu la mèche"),
    ("they let the cat out of the bag", "ils ont vendu la mèche"),
    ("i let the cat out of the bag", "j'ai vendu la mèche"),
    ("we let the cat out of the bag", "nous avons vendu la mèche"),
    ("you let the cat out of the bag", "tu as vendu la mèche"),
    ("he spilled the beans", "il a vendu la mèche"),
    ("she spilled the beans", "elle a vendu la mèche"),
    ("raining cats and dogs", "il pleut des cordes"),
    ("it's raining cats and dogs", "il pleut des cordes"),
    ("it is raining cats and dogs", "il pleut des cordes"),
    ("a piece of cake", "du gâteau"),
    ("break a leg", "merde"),
    ("beat around the bush", "tourner autour du pot"),
    ("let's not beat around the bush", "ne tournons pas autour du pot"),
    ("let us not beat around the bush", "ne tournons pas autour du pot"),
    ("don't beat around the bush", "ne tourne pas autour du pot"),
    ("do not beat around the bush", "ne tournez pas autour du pot"),
    ("stop beating around the bush", "arrête de tourner autour du pot"),
    ("beating around the bush", "tourner autour du pot"),
    ("costs an arm and a leg", "coûte les yeux de la tête"),
    ("cost an arm and a leg", "coûter les yeux de la tête"),
    ("kick the bucket", "casser sa pipe"),
    ("kicked the bucket", "a cassé sa pipe"),
    ("under the weather", "patraque"),
    ("once in a blue moon", "tous les trente-six du mois"),
    ("when pigs fly", "quand les poules auront des dents"),
    ("hit the nail on the head", "mettre le doigt dessus"),
    ("hit the sack", "aller se coucher"),
    ("spill the beans", "vendre la mèche"),
    ("break the ice", "briser la glace"),
    ("call it a day", "s'arrêter là pour aujourd'hui"),
    ("let's call it a day", "arrêtons-nous là pour aujourd'hui"),
    ("the ball is in your court", "la balle est dans ton camp"),
    ("cut corners", "bâcler le travail"),
    ("get out of hand", "devenir incontrôlable"),
    ("no pain, no gain", "on n'a rien sans rien"),
    ("better late than never", "mieux vaut tard que jamais"),
    ("feel free to", "n'hésitez pas à"),
    ("do not hesitate to", "n'hésitez pas à"),
    ("don't hesitate to", "n'hésitez pas à"),
    ("i look forward to hearing from you", "dans l'attente de votre réponse"),
    ("look forward to hearing from you", "dans l'attente de votre réponse"),
    ("kill two birds with one stone", "faire d'une pierre deux coups"),
    ("on the same page", "sur la même longueur d'onde"),
    ("bite the bullet", "prendre son courage à deux mains"),
    ("it's not rocket science", "ce n'est pas sorcier"),
    ("sleep like a log", "dormir comme une souche"),
    ("in the blink of an eye", "en un clin d'œil"),
    ("put the cart before the horse", "mettre la charrue avant les bœufs"),
    ("a frog in my throat", "un chat dans la gorge"),
    ("bless you", "à vos souhaits"),
];

/// Les mots d'une expression, comparables à ceux d'une phrase (minuscules, apostrophes droites).
fn mots_de(t: &str, fr: bool) -> Vec<String> {
    jetons(t, fr).into_iter().map(|m| m.to_lowercase().replace('’', "'")).collect()
}

/// L'expression figée la plus longue trouvée dans la phrase : (début, fin, équivalent).
pub fn expression(mots: &[String], fr_source: bool) -> Option<(usize, usize, &'static str)> {
    let bas: Vec<String> = mots.iter().map(|m| m.to_lowercase().replace('’', "'")).collect();
    let mut meilleure: Option<(usize, usize, &'static str)> = None;
    let mut essayer = |src: &str, cible: &'static str| {
        let e = mots_de(src, fr_source);
        if e.is_empty() || e.len() > bas.len() {
            return;
        }
        for i in 0..=bas.len() - e.len() {
            if bas[i..i + e.len()] == e[..] && meilleure.is_none_or(|m| e.len() > m.1 - m.0) {
                meilleure = Some((i, i + e.len(), cible));
            }
        }
    };
    if fr_source {
        for &(f, e) in EXPRESSIONS {
            essayer(f, e);
        }
    } else {
        for &(e, f) in EXPRESSIONS_EN {
            essayer(e, f);
        }
        for &(f, e) in EXPRESSIONS {
            // Dans l'autre sens, seulement les formes à l'infinitif ou sans verbe conjugué.
            if !e.starts_with("it's") && !e.starts_with("is ") && !e.starts_with("are ") && !e.contains(" his ") {
                essayer(e, f);
            }
        }
    }
    meilleure
}

// ——— Faux amis : sens forcés ———

/// (mots source, traduction imposée si la table n'a rien de permis, mots dont l'un doit se
/// trouver dans la traduction). Une traduction qui couvre ces mots sans aucun des mots permis
/// est écartée ; un groupe qui n'en prend qu'une partie aussi. Sans mots permis : seule la
/// traduction imposée.
pub const SENS_FR: &[(&str, &str, &[&str])] = &[
    ("salle", "room", &["room", "hall", "rooms", "halls", "theatre", "theater", "gym", "ward"]),
    ("compte rendu", "minutes", &["minutes", "summary"]),
    ("comptes rendus", "minutes", &["minutes", "summaries"]),
    ("dossier", "file", &["file", "folder", "case", "application", "record", "issue", "matter"]),
    ("dossiers", "files", &["files", "folders", "cases", "applications", "records", "issues"]),
    ("panne", "breakdown", &["breakdown", "failure", "outage", "fault", "breakdowns", "failures", "outages"]),
    ("en panne", "out of order", &["broken", "down", "order", "working", "breakdown", "failed"]),
    ("ferme à", "closes at", &[]),
    ("ouvre à", "opens at", &[]),
    ("actuellement", "currently", &["currently", "now", "present", "moment"]),
    ("éventuellement", "possibly", &["possibly", "perhaps", "may", "might", "potentially", "if"]),
    ("librairie", "bookshop", &["bookshop", "bookstore", "bookseller"]),
    ("location", "rental", &["rental", "rent", "hire", "renting", "leasing"]),
    ("formation", "training", &["training", "course", "education", "formation"]),
    ("assister à", "attend", &["attend", "attended", "attending", "witness", "watch"]),
    ("monnaie", "change", &["change", "currency", "coins", "money"]),
    ("sensible", "sensitive", &["sensitive", "sensible"]),
    ("réunion", "meeting", &["meeting", "meetings", "reunion", "gathering"]),
    ("rendez-vous", "appointment", &["appointment", "meeting", "date"]),
    ("délai", "deadline", &["deadline", "time", "period", "delay", "notice", "timeframe"]),
    ("délais", "deadlines", &["deadlines", "times", "periods", "delays", "time"]),
    // « livrer » : jamais « se livrer à » (« nous livrerons » donnait « we are going to throw
    // ourselves into »).
    ("livrer", "deliver", &["deliver", "delivers", "delivered", "delivering", "delivery", "ship", "shipped", "ships"]),
    ("livrons", "deliver", &["deliver", "delivers", "delivered", "delivering", "delivery", "ship", "shipped", "ships"]),
    ("livrez", "deliver", &["deliver", "delivers", "delivered", "delivering", "delivery", "ship", "shipped", "ships"]),
    ("livrent", "deliver", &["deliver", "delivers", "delivered", "delivering", "delivery", "ship", "shipped", "ships"]),
    ("livrerai", "will deliver", &["deliver", "delivers", "delivered", "delivering", "delivery", "ship", "shipped", "ships"]),
    ("livreras", "will deliver", &["deliver", "delivers", "delivered", "delivering", "delivery", "ship", "shipped", "ships"]),
    ("livrera", "will deliver", &["deliver", "delivers", "delivered", "delivering", "delivery", "ship", "shipped", "ships"]),
    ("livrerons", "will deliver", &["deliver", "delivers", "delivered", "delivering", "delivery", "ship", "shipped", "ships"]),
    ("livrerez", "will deliver", &["deliver", "delivers", "delivered", "delivering", "delivery", "ship", "shipped", "ships"]),
    ("livreront", "will deliver", &["deliver", "delivers", "delivered", "delivering", "delivery", "ship", "shipped", "ships"]),
    ("livrerait", "would deliver", &["deliver", "delivers", "delivered", "delivering", "delivery", "ship", "shipped", "ships"]),
    ("livreraient", "would deliver", &["deliver", "delivers", "delivered", "delivering", "delivery", "ship", "shipped", "ships"]),
    ("livrerions", "would deliver", &["deliver", "delivers", "delivered", "delivering", "delivery", "ship", "shipped", "ships"]),
    ("livreriez", "would deliver", &["deliver", "delivers", "delivered", "delivering", "delivery", "ship", "shipped", "ships"]),
    ("livré", "delivered", &["deliver", "delivers", "delivered", "delivering", "delivery", "ship", "shipped", "ships"]),
    ("livrée", "delivered", &["deliver", "delivers", "delivered", "delivering", "delivery", "ship", "shipped", "ships"]),
    ("livrés", "delivered", &["deliver", "delivers", "delivered", "delivering", "delivery", "ship", "shipped", "ships"]),
    ("livrées", "delivered", &["deliver", "delivers", "delivered", "delivering", "delivery", "ship", "shipped", "ships"]),
];

pub const SENS_EN: &[(&str, &str, &[&str])] = &[
    ("actually", "en fait", &["fait", "réalité", "vraiment", "réellement", "effectivement"]),
    ("eventually", "finalement", &["finalement", "fin", "compte", "fini", "définitive"]),
    ("library", "bibliothèque", &["bibliothèque"]),
    ("attend", "assister à", &["assister", "participer", "suivre", "assiste", "participe"]),
    ("sensible", "raisonnable", &["raisonnable", "sensé", "sensée", "judicieux", "judicieuse"]),
    ("minutes", "minutes", &["minutes", "compte", "procès-verbal"]),
    ("file", "fichier", &["fichier", "dossier", "déposer"]),
    ("files", "fichiers", &["fichiers", "dossiers"]),
    ("room", "salle", &["salle", "pièce", "chambre", "place", "local"]),
    ("meeting", "réunion", &["réunion", "rencontre", "séance", "assemblée"]),
    ("deadline", "délai", &["délai", "date", "échéance", "limite"]),
    ("training", "formation", &["formation", "entraînement", "stage"]),
    ("appointment", "rendez-vous", &["rendez-vous", "rdv"]),
    ("appointments", "rendez-vous", &["rendez-vous", "rdv"]),
    // « quote » d'affaires : un devis (seulement si la phrase parle d'envoi, de prix… : voir
    // QUOTE_AFFAIRES), jamais « citation » ni « signe cite ».
    ("signed quote", "devis signé", &["devis"]),
    ("signed quotes", "devis signés", &["devis"]),
    ("quote", "devis", &["devis"]),
    ("quotes", "devis", &["devis"]),
    // « deliver » : livrer (pas « donner », « tenir parole »), le temps choisi par le modèle de langue.
    ("deliver", "livrer", LIVRER),
    ("delivered", "livré", LIVRER),
    // « ship » verbe (après un sujet ou un auxiliaire : voir AVANT_VERBE_EN) : expédier, pas « navire ».
    ("ship", "expédier", &["expédier", "expédions", "expédierons", "expédiera", "expédieront", "expédierai", "expédiez", "expédient", "expédie", "envoyer", "enverrons", "enverra"]),
    ("shipped", "expédié", &["expédié", "expédiée", "expédiés", "expédiées", "envoyé", "envoyée"]),
];

/// Les mots qui font d'un nom anglais un verbe (« we will ship », « to ship », « they shipped »).
const AVANT_VERBE_EN: &[&str] = &["i", "we", "you", "he", "she", "they", "will", "'ll", "would", "can", "could", "should", "must", "to", "please", "not", "have", "has", "had", "was", "were", "is", "are", "be", "been"];

const LIVRER: &[&str] = &["livrer", "livre", "livres", "livrons", "livrez", "livrent", "livrerai", "livreras", "livrera", "livrerons", "livrerez", "livreront", "livré", "livrée", "livrés", "livrées", "livrait", "livraient", "livrais", "livrerait", "livreraient", "livraison"];

/// Les mots qui font de « quote » un devis (« send me the quote », « the quote for 300 euros »).
const QUOTE_AFFAIRES: &[&str] = &[
    "send", "sent", "sending", "sign", "signed", "accept", "accepted", "attached", "attach", "price", "prices", "euros", "euro", "dollars", "pounds", "€", "$", "£",
    "invoice", "approve", "approved", "request", "requested", "validate", "validated", "cost", "costs", "order", "customer", "client", "supplier", "work", "works",
    "repair", "job", "estimate", "your", "our",
];

/// « appointment » suivi de « as », « of » ou « to » est une nomination (« his appointment as
/// director ») : là, aucun sens n'est imposé.
const NOMINATION_APRES: &[&str] = &["as", "of", "to"];

/// Les sens forcés présents dans la phrase : (début, fin, traduction imposée, mots permis).
pub fn sens_forces(bas: &[String], fr_source: bool) -> Vec<(usize, usize, &'static str, &'static [&'static str])> {
    let table = if fr_source { SENS_FR } else { SENS_EN };
    let mut r = Vec::new();
    for &(s, impose, permis) in table {
        let e = mots_de(s, fr_source);
        if e.is_empty() || e.len() > bas.len() {
            continue;
        }
        for i in 0..=bas.len() - e.len() {
            if bas[i..i + e.len()] == e[..] {
                if s.starts_with("appointment") && bas.get(i + e.len()).is_some_and(|m| NOMINATION_APRES.contains(&m.as_str())) {
                    continue;
                }
                if !fr_source && s.contains("quote") && !bas.iter().any(|m| QUOTE_AFFAIRES.contains(&m.as_str())) {
                    continue;
                }
                if !fr_source && s.starts_with("ship") && !(i > 0 && AVANT_VERBE_EN.contains(&bas[i - 1].as_str())) {
                    continue;
                }
                r.push((i, i + e.len(), impose, permis));
            }
        }
    }
    // Un sens contenu dans un plus long (« panne » dans « en panne ») laisse place au plus long.
    let tout = r.clone();
    r.retain(|x| !tout.iter().any(|y| (y.0, y.1) != (x.0, x.1) && y.0 <= x.0 && y.1 >= x.1));
    r
}

// ——— Pronom complément devant le verbe ———

const SUJETS_FR: &[(&str, &[&str])] = &[
    ("je", &["i"]),
    ("j'", &["i"]),
    ("tu", &["you"]),
    ("il", &["he", "it"]),
    ("elle", &["she", "it"]),
    ("on", &["we", "you", "one", "they"]),
    ("nous", &["we"]),
    ("vous", &["you"]),
    ("ils", &["they"]),
    ("elles", &["they"]),
];

/// « Nous la livrerons lundi » : le pronom complément (le, la, l', les) placé entre le sujet et
/// le verbe. Rend sa place, le sujet français et le pronom anglais (« it », « them »).
pub fn pronom_complement(fr: &[String]) -> Option<(usize, &'static str, &'static str)> {
    let bas: Vec<String> = fr.iter().map(|m| m.to_lowercase()).collect();
    let mut trouve = None;
    for i in 1..bas.len().saturating_sub(1) {
        let en = match bas[i].as_str() {
            "le" | "la" | "l'" => "it",
            "les" => "them",
            _ => continue,
        };
        // Le sujet juste avant, ou « ne » entre les deux (« nous ne la livrerons pas »).
        let s = if matches!(bas[i - 1].as_str(), "ne" | "n'") && i >= 2 { i - 2 } else { i - 1 };
        let Some(&(sujet, _)) = SUJETS_FR.iter().find(|(f, _)| *f == bas[s]) else { continue };
        // Ensuite un verbe : un mot, pas une ponctuation ni un nombre.
        if !bas[i + 1].chars().all(char::is_alphabetic) {
            continue;
        }
        if trouve.is_some() {
            return None;
        }
        trouve = Some((i, sujet, en));
    }
    trouve
}

/// La traduction anglaise a-t-elle déjà un pronom complément (« I see her », « I'll do it ») ?
pub fn a_pronom_complement(en: &str) -> bool {
    en.to_lowercase().split(|c: char| !c.is_alphabetic() && c != '\'').any(|m| matches!(m, "it" | "her" | "him" | "them"))
}

const AUXILIAIRES_EN: &[&str] = &[
    "will", "'ll", "would", "'d", "shall", "can", "could", "should", "must", "may", "might", "do", "does", "did", "not", "don't", "doesn't", "didn't", "won't", "can't",
    "cannot", "wouldn't", "shouldn't", "have", "has", "had", "'ve", "'s", "am", "is", "are", "was", "were", "be", "been", "also", "never", "always", "often",
    "already", "still", "then", "just", "going", "to",
];

/// Remet le pronom après le verbe anglais (« We will deliver on Monday » → « We will deliver
/// it on Monday ») : le verbe est le premier mot après le sujet et ses auxiliaires. `None` si
/// le sujet n'est pas trouvé une seule fois.
pub fn avec_pronom_complement(en: &str, sujet_fr: &str, pronom: &str) -> Option<String> {
    let (_, sujets) = SUJETS_FR.iter().find(|(f, _)| *f == sujet_fr)?;
    let mots: Vec<&str> = en.split(' ').collect();
    let nu = |m: &str| m.trim_matches(|c: char| !c.is_alphabetic() && c != '\'').to_lowercase();
    // « We'll » : le sujet et l'auxiliaire collés.
    let sujet_de = |m: &str| {
        let b = nu(m);
        let tete = b.split('\'').next().unwrap_or("").to_string();
        sujets.contains(&tete.as_str())
    };
    let places: Vec<usize> = (0..mots.len()).filter(|&i| sujet_de(mots[i])).collect();
    let [s] = places[..] else { return None };
    let mut v = s + 1;
    while v < mots.len() && AUXILIAIRES_EN.contains(&nu(mots[v]).as_str()) && !mots[v].ends_with([',', '.', '!', '?', ';', ':']) {
        v += 1;
    }
    let verbe = *mots.get(v)?;
    if !verbe.chars().next().is_some_and(char::is_alphabetic) || mots[s].ends_with([',', '.', '!', '?', ';', ':']) {
        return None;
    }
    // La ponctuation collée au verbe passe après le pronom (« deliver. » → « deliver it. »).
    let coupe = verbe.find(|c: char| !c.is_alphabetic() && c != '\'' && c != '-').unwrap_or(verbe.len());
    let mut r: Vec<String> = mots.iter().map(|m| m.to_string()).collect();
    r[v] = format!("{} {pronom}{}", &verbe[..coupe], &verbe[coupe..]);
    Some(r.join(" "))
}

// ——— « it », « them » après le verbe anglais ———

const SUJETS_EN: &[(&str, &[&str])] = &[
    ("i", &["je", "j'"]),
    ("we", &["nous", "on"]),
    ("you", &["vous", "tu"]),
    ("he", &["il"]),
    ("she", &["elle"]),
    ("they", &["ils", "elles"]),
];

/// « We will deliver it on Monday » : le pronom complément (« it », « them ») juste après le
/// verbe qui suit le sujet et ses auxiliaires. Rend sa place, le sujet anglais et « it » ou
/// « them ».
pub fn pronom_complement_en(en: &[String]) -> Option<(usize, &'static str, bool)> {
    let bas: Vec<String> = en.iter().map(|m| m.to_lowercase()).collect();
    let mut trouve = None;
    for s in 0..bas.len() {
        let Some(&(sujet, _)) = SUJETS_EN.iter().find(|(e, _)| *e == bas[s]) else { continue };
        let mut v = s + 1;
        while v < bas.len() && AUXILIAIRES_EN.contains(&bas[v].as_str()) {
            v += 1;
        }
        let p = v + 1;
        if v >= bas.len() || !bas[v].chars().all(char::is_alphabetic) || p >= bas.len() {
            continue;
        }
        let pluriel = match bas[p].as_str() {
            "it" => false,
            "them" => true,
            _ => continue,
        };
        // Pas « give it to me », « make it clear » : après le pronom, la fin, un moment ou un lieu.
        if bas.get(p + 1).is_some_and(|m| !matches!(m.as_str(), "." | "!" | "?" | "," | ";" | "on" | "at" | "in" | "tomorrow" | "today" | "tonight" | "now" | "soon" | "later" | "next" | "this" | "by" | "before" | "after" | "as" | "again" | "yesterday" | "every" | "monday" | "tuesday" | "wednesday" | "thursday" | "friday" | "saturday" | "sunday")) {
            continue;
        }
        if trouve.is_some() {
            return None;
        }
        trouve = Some((p, sujet, pluriel));
    }
    trouve
}

const SEMI_AUXILIAIRES_FR: &[&str] = &[
    "vais", "vas", "va", "allons", "allez", "vont", "peux", "peut", "pouvons", "pouvez", "peuvent", "dois", "doit", "devons", "devez", "doivent", "veux", "veut",
    "voulons", "voulez", "veulent", "pourrons", "pourrez", "pourrai", "pourra", "pourront",
];

/// Remet le pronom devant le verbe français (« Nous livrerons lundi » → « Nous la livrerons
/// lundi », « Nous allons livrer » → « Nous allons la livrer »). Le genre vient du dernier nom
/// placé avant le sujet (« votre commande, nous… » → « la »), sinon « le ». `None` si le sujet
/// n'est pas trouvé une seule fois ou s'il a déjà son pronom.
pub fn avec_pronom_complement_fr(fr: &str, sujet_en: &str, pluriel: bool, feminin: &dyn Fn(&str) -> Option<bool>) -> Option<String> {
    let (_, sujets) = SUJETS_EN.iter().find(|(e, _)| *e == sujet_en)?;
    let mots: Vec<&str> = fr.split(' ').collect();
    let nu = |m: &str| m.trim_matches(|c: char| !c.is_alphabetic() && c != '\'').to_lowercase();
    let places: Vec<usize> = (0..mots.len()).filter(|&i| sujets.contains(&nu(mots[i]).as_str())).collect();
    let [s] = places[..] else { return None };
    if mots[s].ends_with([',', '.', '!', '?', ';', ':']) {
        return None;
    }
    let mut v = s + 1;
    if v < mots.len() && matches!(nu(mots[v]).as_str(), "ne" | "n'") {
        v += 1;
    }
    if mots.get(v).is_some_and(|m| matches!(nu(m).as_str(), "le" | "la" | "les" | "l'" | "lui" | "leur")) {
        return None;
    }
    if mots.get(v).is_some_and(|m| SEMI_AUXILIAIRES_FR.contains(&nu(m).as_str())) && mots.get(v + 1).is_some_and(|m| m.ends_with("er") || m.ends_with("ir") || m.ends_with("re")) {
        v += 1;
    }
    let verbe = *mots.get(v)?;
    if !verbe.chars().next().is_some_and(char::is_alphabetic) {
        return None;
    }
    let pronom = if pluriel {
        "les ".to_string()
    } else if verbe.chars().next().is_some_and(|c| "aeiouyhéèêàâîôûAEIOUYHÉ".contains(c)) {
        "l'".to_string()
    } else {
        const DET: &[&str] = &["le", "la", "l'", "un", "une", "votre", "notre", "mon", "ma", "ton", "ta", "son", "sa", "ce", "cette", "cet"];
        let nom = (1..s).rev().find(|&i| DET.contains(&nu(mots[i - 1]).as_str())).map(|i| nu(mots[i]));
        match nom.as_deref().and_then(feminin) {
            Some(true) => "la ".to_string(),
            _ => "le ".to_string(),
        }
    };
    let mut r: Vec<String> = mots.iter().map(|m| m.to_string()).collect();
    r[v] = format!("{pronom}{verbe}");
    Some(r.join(" "))
}

// ——— Depuis + présent ———

const PRONOMS_EN: &[&str] = &["i", "you", "we", "they", "he", "she", "it"];
const UNITES: &[&str] = &["an", "ans", "année", "années", "mois", "semaine", "semaines", "jour", "jours", "heure", "heures", "minute", "minutes", "seconde", "secondes", "longtemps", "siècle", "siècles", "décennie", "décennies", "h", "min"];
const UNITES_EN: &[&str] = &["year", "years", "month", "months", "week", "weeks", "day", "days", "hour", "hours", "minute", "minutes", "second", "seconds", "decade", "decades", "century", "centuries", "while", "ages", "long"];

/// « depuis » suivi d'une durée (« depuis trois ans ») : « for » ; d'un moment : « since ».
fn depuis_duree(fr: &[String]) -> Option<bool> {
    let d = fr.iter().position(|m| m == "depuis")?;
    if fr.get(d + 1).is_some_and(|m| m == "que" || m == "qu'") {
        return None;
    }
    let apres: Vec<&str> = fr[d + 1..].iter().take(4).map(String::as_str).collect();
    // Seulement un « depuis » de temps (pas « depuis Paris », « depuis/vers l'aéroport »).
    const MOMENTS: &[&str] = &[
        "ce", "cette", "hier", "avant-hier", "toujours", "longtemps", "peu", "quelques", "plusieurs", "midi", "minuit", "lundi", "mardi", "mercredi", "jeudi",
        "vendredi", "samedi", "dimanche", "janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre",
        "décembre", "enfance", "adolescence", "naissance", "arrivée", "départ", "retour", "création", "ouverture", "début", "deux", "trois", "quatre",
        "cinq", "six", "dix", "vingt", "cent", "matin", "soir", "semaine", "an", "année", "mois",
    ];
    let temps = apres.iter().take(3).any(|m| UNITES.contains(m) || MOMENTS.contains(m) || m.chars().all(|c| c.is_ascii_digit()) && !m.is_empty());
    if !temps {
        return None;
    }
    Some(apres.iter().take(3).any(|m| UNITES.contains(m)) && !apres.first().is_some_and(|m| matches!(*m, "le" | "la" | "l'" | "ce" | "cette" | "hier" | "lundi" | "mardi" | "mercredi" | "jeudi" | "vendredi" | "samedi" | "dimanche")))
}

/// La phrase française est-elle au présent avec « depuis » (et sans autre temps) ?
pub fn depuis_present(fr: &[String]) -> Option<bool> {
    let duree = depuis_duree(fr)?;
    let passe = fr.iter().any(|m| matches!(m.as_str(), "été" | "était" | "étais" | "étaient" | "avait" | "avais" | "avaient" | "ai" | "as" | "avons" | "avez" | "ont" | "sera" | "seront" | "fut" | "a"));
    if passe {
        return None;
    }
    Some(duree)
}

/// La forme en « -ing » d'un verbe anglais (« work » → « working », « make » → « making »).
pub fn en_ing(v: &str) -> String {
    let c: Vec<char> = v.chars().collect();
    let n = c.len();
    let voyelle = |x: char| "aeiou".contains(x);
    if v.ends_with("ie") {
        return format!("{}ying", &v[..v.len() - 2]);
    }
    if v.ends_with('e') && !v.ends_with("ee") && n > 2 {
        return format!("{}ing", &v[..v.len() - 1]);
    }
    if n >= 3 && c.iter().filter(|&&x| voyelle(x)).count() == 1 && !voyelle(c[n - 3]) && voyelle(c[n - 2]) && "bdgmnprt".contains(c[n - 1]) {
        return format!("{v}{}ing", c[n - 1]);
    }
    format!("{v}ing")
}

/// Un verbe au présent après un sujet nominal : « is », « are », « has », « have », ou un mot
/// en « -s » / sans « -s » suivi de ce qui ressemble à un complément (pas un nom de plus).
fn est_verbe_present(x: &str) -> bool {
    matches!(x, "is" | "are" | "has" | "have" | "lives" | "live" | "works" | "work" | "plays" | "play" | "waits" | "wait" | "runs" | "run" | "studies" | "study" | "rains" | "knows" | "know" | "stays" | "stay" | "lasts" | "last" | "exists" | "exist" | "sleeps" | "sleep" | "teaches" | "teach" | "learns" | "learn" | "uses" | "use" | "owns" | "own" | "sells" | "sell" | "travels" | "travel")
}

/// La base d'un verbe anglais au présent (« works » → « work », « watches » → « watch »).
fn base_presente(v: &str) -> String {
    if v == "has" {
        return "have".into();
    }
    if let Some(r) = v.strip_suffix("ies") {
        return format!("{r}y");
    }
    if ["shes", "ches", "xes", "zes", "sses", "oes"].iter().any(|f| v.ends_with(f)) {
        return v[..v.len() - 2].to_string();
    }
    v.strip_suffix('s').filter(|r| !r.ends_with('s')).map(str::to_string).unwrap_or_else(|| v.to_string())
}

/// « I work here for three years » → « I have been working here for three years » (d'après la
/// phrase française « depuis + présent ») ; `None` si la forme n'est pas sûre (alors silence).
pub fn depuis_en_anglais(en: &str, duree: bool) -> Option<String> {
    let mut m = jetons(en, false);
    let bas: Vec<String> = m.iter().map(|x| x.to_lowercase()).collect();
    // Le sujet : pronom, ou nom propre, ou déterminant + nom ; puis le verbe.
    // Le sujet : un pronom, ou un déterminant et un ou deux noms (« the children », « my
    // brother », « our new neighbours »), ou un nom propre en tête de phrase.
    let (v, pluriel) = if let Some(s) = (0..bas.len().min(6)).find(|&i| PRONOMS_EN.contains(&bas[i].as_str())) {
        (s + 1, matches!(bas[s].as_str(), "i" | "you" | "we" | "they"))
    } else if matches!(bas.first().map(String::as_str), Some("the" | "my" | "your" | "his" | "her" | "our" | "their" | "this" | "these" | "those")) {
        // Le nom : le dernier mot avant un verbe connu au présent (au plus 3 mots).
        let n = (1..bas.len().min(4)).rev().find(|&i| bas.get(i + 1).is_some_and(|x| est_verbe_present(x)))?;
        let nom = &bas[n];
        let pluriel = matches!(bas[0].as_str(), "these" | "those") || (nom.ends_with('s') && !nom.ends_with("ss")) || matches!(nom.as_str(), "children" | "people" | "men" | "women" | "police");
        (n + 1, pluriel)
    } else if m.first().is_some_and(|x| x.chars().next().is_some_and(char::is_uppercase)) && bas.get(1).is_some_and(|x| est_verbe_present(x)) {
        (1, false)
    } else {
        return None;
    };
    let verbe = bas.get(v)?.clone();
    let avoir = if pluriel { "have" } else { "has" };
    let suivant = bas.get(v + 1).map(String::as_str).unwrap_or("");
    let participe_passe = suivant.ends_with("ed") || matches!(suivant, "been" | "known" | "had" | "lived" | "seen" | "done" | "gone" | "made" | "taken" | "worked" | "kept" | "held" | "felt" | "found" | "got");
    if matches!(verbe.as_str(), "has" | "have" | "'ve" | "'s") && participe_passe {
        // déjà au bon temps (« I've been working », « she has lived »)
    } else if verbe == "has" || verbe == "have" {
        if matches!(suivant, "a" | "an" | "the" | "my" | "his" | "her" | "our" | "their" | "your" | "no" | "some") || suivant.chars().all(|c| c.is_ascii_digit()) {
            // « I have a car since… » → « I have had a car since… »
            m[v] = avoir.into();
            m.insert(v + 1, "had".into());
        } else {
            return None;
        }
    } else if matches!(verbe.as_str(), "am" | "is" | "are" | "'m" | "'s" | "'re") {
        m[v] = avoir.into();
        m.insert(v + 1, "been".into());
    } else if verbe.chars().all(|c| c.is_ascii_lowercase()) && !matches!(verbe.as_str(), "can" | "will" | "would" | "should" | "must" | "may" | "might" | "could" | "do" | "does" | "did" | "not") {
        let base = base_presente(&verbe);
        // Les verbes d'état restent sans « -ing » : « I have known him for years ».
        let etat = matches!(base.as_str(), "know" | "own" | "like" | "love" | "hate" | "believe" | "understand" | "belong" | "need" | "want" | "be");
        m[v] = avoir.into();
        if etat {
            m.insert(v + 1, super::questions::participe(&base));
        } else {
            m.insert(v + 1, "been".into());
            m.insert(v + 2, en_ing(&base));
        }
    } else {
        return None;
    }
    // « for » ou « since » devant le moment ou la durée.
    let bas: Vec<String> = m.iter().map(|x| x.to_lowercase()).collect();
    let mot = if duree { "for" } else { "since" };
    if let Some(i) = bas.iter().position(|x| matches!(x.as_str(), "since" | "for" | "from" | "during")) {
        m[i] = mot.into();
    } else if duree {
        // « It has been waiting an hour » → « … for an hour »
        let i = (v..bas.len()).find(|&i| bas.get(i + 1).is_some_and(|u| UNITES_EN.contains(&u.as_str())) && (matches!(bas[i].as_str(), "a" | "an" | "one" | "two" | "three" | "four" | "five" | "six" | "ten" | "several" | "many" | "few") || bas[i].chars().all(|c| c.is_ascii_digit())))?;
        m.insert(i, "for".into());
    } else {
        return None;
    }
    Some(recoller(&m, false))
}

// ——— Accords et négation en français ———

const DET_FEM: &[&str] = &["la", "une", "cette", "ma", "ta", "sa"];
const DET_MASC: &[&str] = &["le", "un", "ce", "cet", "du"];
const DET_PLURIEL: &[&str] = &["les", "des", "ces", "mes", "tes", "ses", "nos", "vos", "leurs"];
const DET_NEUTRE: &[&str] = &["l'", "notre", "votre", "leur", "mon", "ton", "son"];

/// Le participe accordé : « déplacé » + féminin → « déplacée », + pluriel → « déplacés ».
fn accorder(pp: &str, fem: bool, pluriel: bool) -> Option<String> {
    let base = ["ées", "és", "ée"].iter().find_map(|f| pp.strip_suffix(f).map(|r| format!("{r}é"))).unwrap_or_else(|| pp.to_string());
    if !base.ends_with('é') {
        return None;
    }
    Some(format!("{base}{}{}", if fem { "e" } else { "" }, if pluriel { "s" } else { "" }))
}

/// Accorde les participes après « être » avec leur sujet (« la réunion a été déplacé » →
/// « déplacée »). `genre(nom)` : le nom est-il féminin ? (d'après le modèle de langue).
pub fn accords(fr: &str, vocab: &Vocab, genre: &dyn Fn(&str) -> Option<bool>) -> String {
    let mut m = jetons(fr, true);
    let bas: Vec<String> = m.iter().map(|x| x.to_lowercase()).collect();
    for k in 0..bas.len() {
        let etre = matches!(bas[k].as_str(), "est" | "sont" | "était" | "étaient" | "sera" | "seront" | "serait" | "seraient" | "soit" | "soient")
            || (bas[k] == "été" && k > 0 && matches!(bas[k - 1].as_str(), "a" | "ont" | "avait" | "avaient" | "aura" | "auront" | "aurait" | "auraient"));
        if !etre || k + 1 >= bas.len() {
            continue;
        }
        let p = k + 1;
        if !bas[p].ends_with('é') && !bas[p].ends_with("ée") && !bas[p].ends_with("és") && !bas[p].ends_with("ées") {
            continue;
        }
        // Le sujet : le déterminant le plus proche avant le verbe (5 mots au plus), ou un pronom.
        let debut = if bas[k] == "été" { k - 1 } else { k };
        let mut sujet: Option<(bool, bool)> = None;
        for j in (debut.saturating_sub(6)..debut).rev() {
            let d = bas[j].as_str();
            let nom = bas.get(j + 1).map(String::as_str).unwrap_or("");
            sujet = match d {
                "elle" => Some((true, false)),
                "elles" => Some((true, true)),
                "il" => Some((false, false)),
                "ils" => Some((false, true)),
                _ if DET_FEM.contains(&d) => Some((true, false)),
                _ if DET_MASC.contains(&d) => Some((false, false)),
                _ if DET_PLURIEL.contains(&d) => genre(nom).map(|f| (f, true)),
                _ if DET_NEUTRE.contains(&d) => genre(nom).map(|f| (f, false)),
                _ => None,
            };
            if sujet.is_some() || matches!(d, "," | "." | "que" | "qui" | "et") {
                break;
            }
        }
        let Some((fem, pluriel)) = sujet else { continue };
        if let Some(a) = accorder(&bas[p], fem, pluriel)
            && a != bas[p]
            && vocab.connu(&a).is_some()
        {
            m[p] = a;
        }
    }
    recoller(&m, true)
}

/// La négation complète : si l'anglais nie (« not », « n't », « never ») et que le français a
/// « ne » sans second mot, « pas » après le verbe ; sans aucun des deux, rien.
pub fn negation(en_source: &[String], fr: &str) -> String {
    let nie = en_source.iter().any(|m| matches!(m.to_lowercase().as_str(), "not" | "n't" | "never" | "cannot"));
    if !nie {
        return fr.to_string();
    }
    let mut m = jetons(fr, true);
    let bas: Vec<String> = m.iter().map(|x| x.to_lowercase()).collect();
    let seconds = ["pas", "plus", "jamais", "rien", "personne", "aucun", "aucune", "guère", "point", "que", "qu'", "ni"];
    let Some(n) = bas.iter().position(|x| x == "ne" || x == "n'") else { return fr.to_string() };
    if bas[n + 1..].iter().any(|x| seconds.contains(&x.as_str())) {
        return fr.to_string();
    }
    // Le verbe : après les pronoms (« ne le lui donne »).
    let mut v = n + 1;
    while bas.get(v).is_some_and(|x| matches!(x.as_str(), "le" | "la" | "les" | "l'" | "lui" | "leur" | "me" | "m'" | "te" | "t'" | "se" | "s'" | "nous" | "vous" | "y" | "en")) {
        v += 1;
    }
    if v >= m.len() || !bas[v].chars().all(char::is_alphabetic) {
        return fr.to_string();
    }
    m.insert(v + 1, "pas".into());
    recoller(&m, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mots(t: &str, fr: bool) -> Vec<String> {
        jetons(t, fr)
    }

    #[test]
    fn heures_dans_les_deux_sens() {
        assert_eq!(heure_en(8, Some(15)), "8:15");
        assert_eq!(heure_en(19, None), "7 pm");
        assert_eq!(heure_en(19, Some(30)), "7:30 pm");
        assert_eq!(heure_fr(7, 0, true), "19 h");
        assert_eq!(heure_fr(8, 15, false), "8 h 15");
        assert_eq!(heures(mots("Je prends le train de 8 h 15.", true), true).join(" "), "Je prends le 8:15 train .");
        assert_eq!(heures(mots("Le magasin ferme à 19h.", true), true).join(" "), "Le magasin ferme à 7 pm .");
        assert_eq!(heures(mots("The 8:15 train is late.", false), false).join(" "), "The train of 8 h 15 is late .");
        assert_eq!(heures(mots("It opens at 7 pm.", false), false).join(" "), "It opens at 19 h .");
        // Pas des heures : « 15 h » seul reste une heure, « 3 hommes » non.
        assert_eq!(heures(mots("Il y a 3 hommes.", true), true).join(" "), "Il y a 3 hommes .");
    }

    #[test]
    fn pronom_remis_apres_le_verbe() {
        let j = |t: &str| crate::traducteur::jetons(t, true);
        assert_eq!(pronom_complement(&j("Nous la livrerons demain.")), Some((1, "nous", "it")));
        assert_eq!(pronom_complement(&j("Merci, nous ne les enverrons pas.")), Some((4, "nous", "them")));
        assert_eq!(pronom_complement(&j("Nous livrerons la table demain.")), None);
        assert_eq!(avec_pronom_complement("We will deliver tomorrow.", "nous", "it").as_deref(), Some("We will deliver it tomorrow."));
        assert_eq!(avec_pronom_complement("She repairs.", "elle", "it").as_deref(), Some("She repairs it."));
        assert_eq!(avec_pronom_complement("Thanks, we'll send on Friday.", "nous", "them").as_deref(), Some("Thanks, we'll send them on Friday."));
        assert!(a_pronom_complement("I see her every day."));
        assert!(!a_pronom_complement("We will send tomorrow."));
        assert!(!a_pronom_complement("He will call this evening."));
    }

    #[test]
    fn pronom_remis_devant_le_verbe_francais() {
        let j = |t: &str| crate::traducteur::jetons(t, false);
        assert_eq!(pronom_complement_en(&j("We will deliver it tomorrow.")), Some((3, "we", false)));
        assert_eq!(pronom_complement_en(&j("They sent them on Friday.")), Some((2, "they", true)));
        assert_eq!(pronom_complement_en(&j("Please give it to me.")), None);
        let f = |n: &str| Some(n == "commande");
        assert_eq!(avec_pronom_complement_fr("Merci pour votre commande, nous livrerons lundi.", "we", false, &f).as_deref(), Some("Merci pour votre commande, nous la livrerons lundi."));
        assert_eq!(avec_pronom_complement_fr("Nous allons livrer demain.", "we", false, &f).as_deref(), Some("Nous allons le livrer demain."));
        assert_eq!(avec_pronom_complement_fr("Nous enverrons vendredi.", "we", false, &f).as_deref(), Some("Nous l'enverrons vendredi."));
        assert_eq!(avec_pronom_complement_fr("Ils ont envoyé vendredi.", "they", true, &f).as_deref(), Some("Ils les ont envoyé vendredi."));
    }

    #[test]
    fn expressions_reconnues() {
        let e = expression(&mots("Il tourne autour du pot depuis une heure.", true), true).unwrap();
        assert_eq!((e.0, e.1, e.2), (1, 5, "is beating around the bush"));
        assert!(expression(&mots("He let the cat out of the bag yesterday.", false), false).is_some_and(|e| e.2 == "il a vendu la mèche"));
        assert!(expression(&mots("Please do not let the cat out of the bag.", false), false).is_some_and(|e| e.2 == "vendre la mèche"));
        assert!(expression(&mots("Le pot est sur la table.", true), true).is_none());
    }

    #[test]
    fn depuis_et_present() {
        let fr = |t: &str| mots(&t.to_lowercase(), true);
        assert_eq!(depuis_present(&fr("Je travaille ici depuis trois ans.")), Some(true));
        assert_eq!(depuis_present(&fr("Il pleut depuis ce matin.")), Some(false));
        assert_eq!(depuis_present(&fr("J'ai travaillé ici depuis trois ans.")), None);
        assert_eq!(depuis_en_anglais("I work here for three years.", true).as_deref(), Some("I have been working here for three years."));
        assert_eq!(depuis_en_anglais("She waits an hour.", true).as_deref(), Some("She has been waiting for an hour."));
        assert_eq!(depuis_en_anglais("It rains since this morning.", false).as_deref(), Some("It has been raining since this morning."));
        assert_eq!(depuis_en_anglais("I know him since 2019.", false).as_deref(), Some("I have known him since 2019."));
        assert_eq!(depuis_en_anglais("The children play in the garden since an hour.", true).as_deref(), Some("The children have been playing in the garden for an hour."));
        assert_eq!(depuis_en_anglais("My brother lives in Lyon since 2020.", false).as_deref(), Some("My brother has been living in Lyon since 2020."));
        assert_eq!(en_ing("make"), "making");
        assert_eq!(en_ing("run"), "running");
        assert_eq!(en_ing("lie"), "lying");
    }

    #[test]
    fn negation_complete() {
        let en = mots("I do not know.", false);
        assert_eq!(negation(&en, "Je ne sais."), "Je ne sais pas.");
        assert_eq!(negation(&en, "Je ne sais pas."), "Je ne sais pas.");
        assert_eq!(negation(&mots("I know.", false), "Je ne sais."), "Je ne sais.");
    }

    #[test]
    fn participes_accordes() {
        let comptes: std::collections::HashMap<String, u32> = ["déplacé", "déplacée", "déplacés", "déplacées", "expédié", "expédiée"].iter().map(|m| (m.to_string(), 1)).collect();
        let v = Vocab::depuis_comptes(comptes, 1);
        let jamais = |_: &str| None;
        assert_eq!(accords("La réunion a été déplacé au lundi.", &v, &jamais), "La réunion a été déplacée au lundi.");
        assert_eq!(accords("Votre commande sera expédié demain.", &v, &|n| Some(n == "commande")), "Votre commande sera expédiée demain.");
        assert_eq!(accords("Les rendez-vous ont été déplacé.", &v, &|_| Some(false)), "Les rendez-vous ont été déplacés.");
        assert_eq!(accords("Le colis a été expédié.", &v, &jamais), "Le colis a été expédié.");
    }
}

// ——— Lexique métier espagnol, allemand, italien → anglais (08/12) ———
//
// Les tables es/de/it ont été apprises surtout sur les débats du Parlement européen : « cliente » y devient
// « customer », « gasto » « spending », « Rechnungen » « bills ». Les mots des outils de Pioupiou (client, facture,
// dépense, e-mail, prêt, remise, rendez-vous…) prennent ici leur sens d'affaires, comme les faux amis fr/en.

const SENS_ES: &[(&str, &str, &[&str])] = &[
    ("tengo dolor en el pecho", "I have chest pain", &["chest"]),
    ("dolor en el pecho", "chest pain", &["chest"]),
    ("qué tengo", "what do I have", &["what"]),
    ("desde esta mañana", "since this morning", &["since"]),
    ("urgente", "urgent", &["urgent"]),
    ("es urgente", "it's urgent", &["urgent"]),
    ("cuando puedas", "when you can", &["when"]),
    ("gracias", "thanks", &["thanks", "thank"]),
    ("redacta un email a", "write an email to", &["email", "e-mail"]),
    ("redacta un correo a", "write an email to", &["email", "e-mail"]),
    ("aplica un descuento del", "apply a discount of", &["discount"]),
    ("añade", "add", &["add"]),
    ("añadir", "add", &["add"]),
    ("agrega", "add", &["add"]),
    ("crea", "create", &["create"]),
    ("cliente", "client", &["client"]),
    ("clientes", "clients", &["clients"]),
    ("escribe un correo", "write an email", &["email", "e-mail"]),
    ("escribe un correo a", "write an email to", &["email", "e-mail"]),
    ("escribe un correo electrónico", "write an email", &["email", "e-mail"]),
    ("factura", "invoice", &["invoice"]),
    ("facturas", "invoices", &["invoices"]),
    ("sin pagar", "unpaid", &["unpaid"]),
    ("impagadas", "unpaid", &["unpaid"]),
    ("pendientes de pago", "unpaid", &["unpaid"]),
    ("siguen", "are still", &["still"]),
    ("gasto", "expense", &["expense"]),
    ("gastos", "expenses", &["expenses"]),
    ("correo", "email", &["email", "e-mail"]),
    ("correo electrónico", "email", &["email", "e-mail"]),
    ("escribe", "write", &["write"]),
    ("redacta", "write", &["write", "draft"]),
    ("entrega", "delivery", &["delivery"]),
    ("pedido", "order", &["order"]),
    ("presupuesto", "quote", &["quote", "estimate"]),
    ("recordatorio", "reminder", &["reminder"]),
    ("cita", "appointment", &["appointment"]),
    ("calcula", "calculate", &["calculate"]),
    ("convierte", "convert", &["convert"]),
    ("préstamo", "loan", &["loan"]),
    ("cuota mensual", "monthly payment", &["monthly"]),
    ("mensualidad", "monthly payment", &["monthly"]),
    ("descuento", "discount", &["discount"]),
    ("aplica", "apply", &["apply"]),
    ("comida", "meal", &["meal", "lunch"]),
    ("cena", "dinner", &["dinner"]),
    ("agradecer", "thank", &["thank"]),
    ("confirmar", "confirm", &["confirm"]),
    ("dólares", "dollars", &["dollars"]),
    ("euros", "euros", &["euros"]),
    ("libras", "pounds", &["pounds"]),
];

const SENS_DE: &[(&str, &str, &[&str])] = &[
    ("ich habe brustschmerzen", "I have chest pain", &["chest"]),
    ("brustschmerzen", "chest pain", &["chest"]),
    ("was habe ich", "what do I have", &["what"]),
    ("seit heute morgen", "since this morning", &["since"]),
    ("dringend", "urgent", &["urgent"]),
    ("es ist dringend", "it's urgent", &["urgent"]),
    ("wenn du zeit hast", "when you have time", &["time"]),
    ("danke", "thanks", &["thanks", "thank"]),
    ("verfasse eine mail an", "write an email to", &["email", "e-mail"]),
    ("verfasse eine e-mail an", "write an email to", &["email", "e-mail"]),
    ("verfasse", "write", &["write"]),
    ("schreib eine rechnung an", "make an invoice for", &["invoice"]),
    ("schreibe eine rechnung an", "make an invoice for", &["invoice"]),
    ("erstelle eine rechnung an", "make an invoice for", &["invoice"]),
    ("erstelle eine rechnung für", "make an invoice for", &["invoice"]),
    ("danken", "thank", &["thank"]),
    ("euro", "euros", &["euros"]),
    ("dollar", "dollars", &["dollars"]),
    ("welche monatsrate", "what monthly payment", &["monthly"]),
    ("füge", "add", &["add"]),
    ("berechne", "calculate", &["calculate"]),
    ("rechne", "convert", &["convert"]),
    ("wende", "apply", &["apply"]),
    ("erstelle", "create", &["create"]),
    ("kunde", "client", &["client"]),
    ("kunden", "client", &["client"]),
    ("schreib eine e-mail an", "write an email to", &["email", "e-mail"]),
    ("schreibe eine e-mail an", "write an email to", &["email", "e-mail"]),
    ("rechnung", "invoice", &["invoice"]),
    ("rechnungen", "invoices", &["invoices"]),
    ("noch offen", "still unpaid", &["unpaid"]),
    ("unbezahlt", "unpaid", &["unpaid"]),
    ("schreib", "write", &["write"]),
    ("schreibe", "write", &["write"]),
    ("e-mail", "email", &["email", "e-mail"]),
    ("lieferung", "delivery", &["delivery"]),
    ("bestätigen", "confirm", &["confirm"]),
    ("bestellung", "order", &["order"]),
    ("angebot", "quote", &["quote", "offer"]),
    ("erinnerung", "reminder", &["reminder"]),
    ("termin", "appointment", &["appointment"]),
    ("rabatt", "discount", &["discount"]),
    ("kredit", "loan", &["loan"]),
    ("darlehen", "loan", &["loan"]),
    ("monatsrate", "monthly payment", &["monthly"]),
    ("ausgabe", "expense", &["expense"]),
    ("spesen", "expenses", &["expenses"]),
    ("abendessen", "dinner", &["dinner"]),
    ("mittagessen", "lunch", &["lunch"]),
    ("wie viel sind", "how much is", &["much"]),
];

const SENS_IT: &[(&str, &str, &[&str])] = &[
    ("ho dolore al petto", "I have chest pain", &["chest"]),
    ("dolore al petto", "chest pain", &["chest"]),
    ("cosa ho", "what do I have", &["what"]),
    ("da stamattina", "since this morning", &["since"]),
    ("urgente", "urgent", &["urgent"]),
    ("è urgente", "it's urgent", &["urgent"]),
    ("quando puoi", "when you can", &["when"]),
    ("grazie", "thanks", &["thanks", "thank"]),
    ("nota spese", "expense report", &["expense"]),
    ("una nota spese", "an expense report", &["expense"]),
    ("applica uno sconto del", "apply a discount of", &["discount"]),
    ("aggiungi", "add", &["add"]),
    ("aggiungere", "add", &["add"]),
    ("crea", "create", &["create"]),
    ("cliente", "client", &["client"]),
    ("clienti", "clients", &["clients"]),
    ("fattura", "invoice", &["invoice"]),
    ("fatture", "invoices", &["invoices"]),
    ("non pagate", "unpaid", &["unpaid"]),
    ("da pagare", "unpaid", &["unpaid"]),
    ("scrivi", "write", &["write"]),
    ("scrivi una mail a", "write an email to", &["email", "e-mail"]),
    ("scrivi un'email a", "write an email to", &["email", "e-mail"]),
    ("che rata mensile", "what monthly payment", &["monthly"]),
    ("mail", "email", &["email", "e-mail"]),
    ("e-mail", "email", &["email", "e-mail"]),
    ("ringraziare", "thank", &["thank"]),
    ("ordine", "order", &["order"]),
    ("consegna", "delivery", &["delivery"]),
    ("confermare", "confirm", &["confirm"]),
    ("rata mensile", "monthly payment", &["monthly"]),
    ("prestito", "loan", &["loan"]),
    ("sconto", "discount", &["discount"]),
    ("applica", "apply", &["apply"]),
    ("calcola", "calculate", &["calculate"]),
    ("converti", "convert", &["convert"]),
    ("spesa", "expense", &["expense"]),
    ("pranzo", "lunch", &["lunch"]),
    ("cena", "dinner", &["dinner"]),
    ("appuntamento", "appointment", &["appointment"]),
    ("promemoria", "reminder", &["reminder"]),
    ("preventivo", "quote", &["quote", "estimate"]),
    ("dollari", "dollars", &["dollars"]),
    ("euro", "euros", &["euros"]),
    ("sterline", "pounds", &["pounds"]),
];

/// Un mot du lexique d'affaires de `langue` (jamais le début d'un nom propre : « den Kunden Pharmacie Roux »).
pub fn du_lexique(mot: &str, langue: &str) -> bool {
    let table = match langue {
        "es" => SENS_ES,
        "de" => SENS_DE,
        "it" => SENS_IT,
        _ => return false,
    };
    table.iter().any(|(s, _, _)| *s == mot)
}

/// Les sens d'affaires imposés d'une phrase espagnole, allemande ou italienne (`langue`) traduite en anglais.
pub fn sens_lexique(bas: &[String], langue: &str) -> Vec<(usize, usize, &'static str, &'static [&'static str])> {
    let table = match langue {
        "es" => SENS_ES,
        "de" => SENS_DE,
        "it" => SENS_IT,
        _ => return Vec::new(),
    };
    let mut r = Vec::new();
    for &(s, impose, permis) in table {
        let e = mots_de(s, true);
        if e.is_empty() || e.len() > bas.len() {
            continue;
        }
        for i in 0..=bas.len() - e.len() {
            if bas[i..i + e.len()] == e[..] {
                r.push((i, i + e.len(), impose, permis));
            }
        }
    }
    let tout = r.clone();
    r.retain(|x| !tout.iter().any(|y| (y.0, y.1) != (x.0, x.1) && y.0 <= x.0 && y.1 >= x.1));
    r
}

/// Les verbes allemands à particule séparée (« Füge den Kunden X hinzu », « Wende 30 % Rabatt auf 8040 Euro an ») :
/// la particule en fin de phrase est retirée, le verbe porte le sens (`SENS_DE`).
pub fn sans_particule_allemande(mut mots: Vec<String>) -> Vec<String> {
    const PAIRES: &[(&[&str], &str)] = &[(&["füge", "fügen"], "hinzu"), (&["wende", "wenden"], "an"), (&["rechne", "rechnen"], "um"), (&["schicke", "schick"], "ab")];
    let bas: Vec<String> = mots.iter().map(|m| m.to_lowercase()).collect();
    let Some(fin) = bas.iter().rposition(|m| m.chars().any(char::is_alphabetic)) else { return mots };
    for (verbes, particule) in PAIRES {
        if bas[fin] == *particule && bas[..fin].iter().any(|m| verbes.contains(&m.as_str())) {
            mots.remove(fin);
            break;
        }
    }
    mots
}
