// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Le point d'actualité de Pioupiou : « quelles sont les nouvelles du jour ? », « les actus
//! sport », « que se passe-t-il à Lyon ? », « what's the news in tech? ».
//!
//! 1. [`lire`] : la demande comprise (langue, thème, lieu).
//! 2. [`flux_pour`] : les flux RSS / Atom publics de sources reconnues (presse, radio et
//!    télévision publiques) pour ce thème et ce lieu, en français ou en anglais selon la demande.
//! 3. L'appli les télécharge (son pare-feu, sa fonction `charger`), en même temps ; Pioupiou
//!    lit chaque flux ([`articles`]).
//! 4. [`point`] : les titres du moment, recopiés tels quels avec leur chapeau, leur source et
//!    leur lien. Rien n'est inventé ni reformulé.
//!
//! Contre les fausses informations : seulement des sources reconnues écrites ici, à la main ;
//! un article sans titre, sans lien ou sans date est écarté, comme un lien qui sort du site de
//! sa source ou mène à un site satirique ; rien de plus vieux que la fenêtre du thème (24 h à
//! 72 h). Une même information reprise par plusieurs sources est signalée ; si elles ne donnent
//! pas le même chiffre, Pioupiou le dit. Rien de récent : il le dit au lieu de deviner.

use super::PageTrouvee;
use std::time::{SystemTime, UNIX_EPOCH};

/// Le thème d'une demande d'actualité.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    General,
    Sport,
    Tech,
    Economie,
    Monde,
    Politique,
    Culture,
    Sciences,
}

/// Une demande d'actualité comprise.
#[derive(Clone, Debug, PartialEq)]
pub struct Demande {
    pub anglais: bool,
    pub theme: Theme,
    /// La ville ou la région demandée (« Lyon »), telle qu'écrite.
    pub lieu: Option<String>,
}

/// Un flux d'une source reconnue.
#[derive(Clone, Debug, PartialEq)]
pub struct Flux {
    /// Le nom de la source, affiché (« Le Monde », « franceinfo »).
    pub source: &'static str,
    pub url: String,
    /// Les sites où mènent ses liens (un lien ailleurs est écarté).
    pub sites: &'static [&'static str],
    /// Un flux d'une ville (20 Minutes Lyon) : ses articles sont de cette ville.
    pub local: bool,
}

/// Un article lu dans un flux.
#[derive(Clone, Debug, PartialEq)]
pub struct Article {
    pub titre: String,
    pub lien: String,
    pub chapeau: String,
    /// Secondes depuis 1970 (UTC).
    pub date: i64,
    pub source: String,
}

// ---------------------------------------------------------------------------------------
// Comprendre la demande
// ---------------------------------------------------------------------------------------

/// Les mots qui disent « actualité ».
const MOTS_ACTU_FR: &[&str] = &[
    "actu", "actus", "actualité", "actualités", "actualite", "actualites", "nouvelles du jour", "dernières nouvelles", "dernieres nouvelles", "les nouvelles", "infos du jour",
    "les infos", "les titres", "gros titres", "à la une", "a la une", "la une", "flash info", "journal du jour", "quoi de neuf", "que se passe-t-il", "que se passe t il",
    "qu'est-ce qui se passe", "qu'est ce qui se passe", "il se passe quoi", "ça se passe comment à", "dernières infos", "dernieres infos", "l'info du jour", "point sur l'actu",
];
const MOTS_ACTU_EN: &[&str] = &[
    "news", "headlines", "what's happening", "what is happening", "whats happening", "what's going on", "what is going on", "top stories", "latest stories", "current events",
];

/// Ce qui fait d'une demande « actu » autre chose qu'un point des titres : une recherche
/// (« les nouvelles fonctionnalités de… »), une veille dans le temps, un e-mail, une graine.
const PAS_UN_POINT: &[&str] = &[
    "nouvelles fonctionnalités", "nouvelles fonctions", "nouvelles règles", "nouvelles chaussures", "nouvelles recettes", "chaque jour", "tous les jours", "chaque matin",
    "tous les matins", "chaque semaine", "chaque lundi", "every day", "every morning", "each morning", "every week", "tiens-moi au courant", "tiens moi au courant",
    "keep me posted", "keep me updated", "abonne", "subscribe", "newsletter", "e-mail", "email", "mail", "courriel", "écris", "ecris", "write", "rédige", "redige",
    "que se passe-t-il si", "que se passe t il si", "qu'est-ce qui se passe si", "qu'est ce qui se passe si", "what happens if", "what happens when", "fake news",
    "good news", "bonne nouvelle", "mauvaise nouvelle", "bad news", "news to me", "nouvelles de toi", "nouvelles de vous", "de tes nouvelles", "de vos nouvelles",
    "dans le code", "in the code", "sur la page", "on this page", "ce texte", "this text", "résume", "resume", "summarize", "summarise", "traduis", "translate",
];

/// Les thèmes et leurs mots (français et anglais).
const THEMES: &[(Theme, &[&str])] = &[
    (Theme::Sport, &["sport", "sports", "foot", "football", "rugby", "tennis", "ligue 1", "ligue des champions", "basket", "cyclisme", "formule 1", "soccer", "nba", "nfl", "premier league", "f1"]),
    (Theme::Tech, &["tech", "techno", "technologie", "technologies", "high-tech", "high tech", "numérique", "numerique", "informatique", "internet", "intelligence artificielle", "ia", "technology", "gadgets", "ai", "jeux vidéo", "video games"]),
    (Theme::Economie, &["économie", "economie", "éco", "eco", "économique", "economique", "bourse", "finance", "entreprises", "business", "economy", "markets", "money"]),
    (Theme::Politique, &["politique", "politics", "political", "élections", "elections", "gouvernement", "government"]),
    (Theme::Monde, &["international", "internationale", "monde entier", "à l'étranger", "a l'etranger", "world", "worldwide", "étranger", "etranger"]),
    (Theme::Culture, &["culture", "culturelle", "cinéma", "cinema", "musique", "livres", "arts", "entertainment", "movies", "music", "films", "people"]),
    (Theme::Sciences, &["science", "sciences", "santé", "sante", "environnement", "climat", "health", "environment", "climate", "espace", "space"]),
];

/// Une ville ou région connue : son nom (sans accents, en minuscules), le flux de la ville
/// chez 20 Minutes (s'il y en a un) et la région de France 3.
const LIEUX: &[(&str, Option<&str>, &str)] = &[
    ("paris", Some("paris"), "paris-ile-de-france"),
    ("ile-de-france", None, "paris-ile-de-france"),
    ("lyon", Some("lyon"), "auvergne-rhone-alpes"),
    ("villeurbanne", None, "auvergne-rhone-alpes"),
    ("grenoble", None, "auvergne-rhone-alpes"),
    ("saint-etienne", None, "auvergne-rhone-alpes"),
    ("clermont-ferrand", None, "auvergne-rhone-alpes"),
    ("annecy", None, "auvergne-rhone-alpes"),
    ("auvergne-rhone-alpes", None, "auvergne-rhone-alpes"),
    ("marseille", Some("marseille"), "provence-alpes-cote-d-azur"),
    ("nice", Some("nice"), "provence-alpes-cote-d-azur"),
    ("toulon", None, "provence-alpes-cote-d-azur"),
    ("avignon", None, "provence-alpes-cote-d-azur"),
    ("aix-en-provence", None, "provence-alpes-cote-d-azur"),
    ("provence", None, "provence-alpes-cote-d-azur"),
    ("toulouse", Some("toulouse"), "occitanie"),
    ("montpellier", Some("montpellier"), "occitanie"),
    ("nimes", None, "occitanie"),
    ("perpignan", None, "occitanie"),
    ("occitanie", None, "occitanie"),
    ("bordeaux", Some("bordeaux"), "nouvelle-aquitaine"),
    ("limoges", None, "nouvelle-aquitaine"),
    ("poitiers", None, "nouvelle-aquitaine"),
    ("la rochelle", None, "nouvelle-aquitaine"),
    ("nouvelle-aquitaine", None, "nouvelle-aquitaine"),
    ("lille", Some("lille"), "hauts-de-france"),
    ("amiens", None, "hauts-de-france"),
    ("hauts-de-france", None, "hauts-de-france"),
    ("nantes", Some("nantes"), "pays-de-la-loire"),
    ("angers", None, "pays-de-la-loire"),
    ("le mans", None, "pays-de-la-loire"),
    ("strasbourg", Some("strasbourg"), "grand-est"),
    ("reims", None, "grand-est"),
    ("metz", None, "grand-est"),
    ("nancy", None, "grand-est"),
    ("mulhouse", None, "grand-est"),
    ("alsace", None, "grand-est"),
    ("rennes", Some("rennes"), "bretagne"),
    ("brest", None, "bretagne"),
    ("bretagne", None, "bretagne"),
    ("rouen", None, "normandie"),
    ("caen", None, "normandie"),
    ("le havre", None, "normandie"),
    ("normandie", None, "normandie"),
    ("dijon", None, "bourgogne-franche-comte"),
    ("besancon", None, "bourgogne-franche-comte"),
    ("tours", None, "centre-val-de-loire"),
    ("orleans", None, "centre-val-de-loire"),
    ("ajaccio", None, "corse"),
    ("bastia", None, "corse"),
    ("corse", None, "corse"),
];

fn sans_accents(t: &str) -> String {
    t.to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            '’' => '\'',
            c => c,
        })
        .collect()
}

/// Le mot ou l'expression `m` est-il dans `t` (mots entiers) ?
fn contient(t: &str, m: &str) -> bool {
    let t = format!(" {} ", t);
    let mut depart = 0;
    while let Some(i) = t[depart..].find(m) {
        let i = depart + i;
        let avant = t[..i].chars().next_back().is_some_and(|c| !c.is_alphanumeric());
        let apres = t[i + m.len()..].chars().next().is_some_and(|c| !c.is_alphanumeric() || m.ends_with('\''));
        if avant && apres {
            return true;
        }
        depart = i + m.len().max(1);
        while !t.is_char_boundary(depart) {
            depart += 1;
        }
    }
    false
}

/// Le lieu après « à », « en », « sur », « in », « around » (« que se passe-t-il à Lyon ? ») :
/// les mots qui suivent, avec une majuscule (ou un lieu connu).
fn lieu_de(demande: &str) -> Option<String> {
    let mots: Vec<&str> = demande.split(|c: char| c.is_whitespace() || c == ',' || c == '?' || c == '!' || c == '.').filter(|m| !m.is_empty()).collect();
    for (i, m) in mots.iter().enumerate() {
        let b = sans_accents(m);
        let (prep, debut) = match b.as_str() {
            "a" | "en" | "sur" | "in" | "around" | "near" | "pres" | "autour" | "vers" | "du" | "de" | "from" => (true, i + 1),
            _ if b.starts_with("d'") || b.starts_with("l'") => (true, i),
            _ => (false, 0),
        };
        if !prep || debut >= mots.len() {
            continue;
        }
        let premier = if debut == i { &m[2..] } else { mots[debut] };
        let pris: Vec<&str> = std::iter::once(premier).chain(mots[debut + 1..].iter().copied().take_while(|x| x.chars().next().is_some_and(char::is_uppercase) || matches!(*x, "de" | "la" | "le" | "sur" | "en"))).collect();
        let nom = pris.join(" ").trim_end_matches([' ']).to_string();
        let nom = nom.trim_end_matches(" de").trim_end_matches(" la").trim_end_matches(" le").trim_end_matches(" sur").trim_end_matches(" en").to_string();
        let cle = sans_accents(&nom).replace(' ', "-");
        let connu = LIEUX.iter().any(|(l, _, _)| l.replace(' ', "-") == cle);
        let majuscule = nom.chars().next().is_some_and(char::is_uppercase);
        // « en France », « in the world », « in tech » : pas un lieu à filtrer.
        let general = ["france", "monde", "world", "the", "tech", "sport", "sports", "ce", "cette", "politique", "economie", "europe", "uk", "us", "usa", "america", "britain", "england"];
        if (connu || majuscule) && !general.contains(&cle.as_str()) && nom.chars().count() >= 3 && !THEMES.iter().any(|(_, mots)| mots.contains(&sans_accents(&nom).as_str())) {
            return Some(nom);
        }
    }
    None
}

/// La demande est-elle un point d'actualité ? Si oui : sa langue, son thème, son lieu.
pub fn lire(demande: &str) -> Option<Demande> {
    let d = demande.trim();
    if d.is_empty() || d.contains('\n') || d.split_whitespace().count() > 16 {
        return None;
    }
    let bas = sans_accents(d);
    let anglais = crate::outils::anglais(d);
    let fr = MOTS_ACTU_FR.iter().any(|m| contient(&bas, &sans_accents(m)));
    let en = MOTS_ACTU_EN.iter().any(|m| contient(&bas, m));
    if !(fr || en) || PAS_UN_POINT.iter().any(|m| contient(&bas, &sans_accents(m))) {
        return None;
    }
    // « que se passe-t-il » / « what's happening » sans lieu ni « aujourd'hui / dans le monde » :
    // une question sur autre chose (« que se passe-t-il quand l'eau gèle ? »).
    let lieu = lieu_de(d);
    let passe = ["que se passe-t-il", "que se passe t il", "qu'est-ce qui se passe", "qu'est ce qui se passe", "il se passe quoi", "what's happening", "what is happening", "whats happening", "what's going on", "what is going on"];
    let seulement_passe = !MOTS_ACTU_FR.iter().chain(MOTS_ACTU_EN).filter(|m| !passe.contains(m)).any(|m| contient(&bas, &sans_accents(m)));
    let theme = THEMES.iter().find(|(_, mots)| mots.iter().any(|m| contient(&bas, &sans_accents(m)))).map_or(Theme::General, |(t, _)| *t);
    if seulement_passe {
        let quand = ["aujourd'hui", "aujourdhui", "en ce moment", "dans le monde", "en france", "ce matin", "ce soir", "today", "right now", "in the world", "this morning", "tonight", "actuellement", "currently"];
        if lieu.is_none() && theme == Theme::General && !quand.iter().any(|q| contient(&bas, q)) {
            return None;
        }
        // « que se passe-t-il quand… / si… » ou une question longue : pas un point.
        if [" quand ", " lorsque ", " si ", " when ", " if ", " with my ", " avec mon ", " avec ma "].iter().any(|m| format!(" {bas} ").contains(m)) {
            return None;
        }
    }
    // Ce que la demande dit d'autre : il ne doit rester presque rien (« les actus sport à Lyon
    // aujourd'hui » oui ; « les infos sur la tour Eiffel » non, c'est une recherche).
    let mut reste = format!(" {bas} ");
    let mut vides: Vec<String> = MOTS_ACTU_FR.iter().chain(MOTS_ACTU_EN).map(|m| sans_accents(m)).collect();
    vides.extend(THEMES.iter().flat_map(|(_, m)| m.iter().map(|x| sans_accents(x))));
    if let Some(l) = &lieu {
        vides.push(sans_accents(l));
    }
    vides.sort_by_key(|m| std::cmp::Reverse(m.len()));
    for v in &vides {
        while contient(reste.trim(), v) {
            let r = reste.clone();
            let i = r.find(v.as_str()).unwrap_or(0);
            reste = format!("{} {}", &r[..i], &r[i + v.len()..]);
        }
    }
    const PETITS: &[&str] = &[
        "quelles", "quelle", "quels", "quel", "sont", "est", "les", "le", "la", "l'", "des", "de", "du", "d'", "a", "au", "aux", "en", "et", "sur", "dans", "pour", "moi", "me", "donne",
        "donne-moi", "dis-moi", "montre-moi", "fais-moi", "fais", "un", "une", "point", "resume", "aujourd'hui", "aujourdhui", "ce", "matin", "soir", "jour", "du", "moment",
        "en ce moment", "dernieres", "derniere", "recentes", "principales", "grandes", "important", "importantes", "s'il", "te", "plait", "stp", "svp", "vous", "tu", "peux",
        "pouvez", "quoi", "y", "il", "neuf", "monde", "france", "c'est", "qu'il", "se", "passe", "what's", "what", "is", "are", "the", "in", "on", "of", "for", "me", "give",
        "tell", "show", "latest", "today", "today's", "todays", "please", "any", "some", "top", "main", "big", "a", "an", "and", "world", "this", "morning", "evening", "right",
        "now", "currently", "actuellement", "ici", "here", "can", "you", "could", "whats", "what're", "about", "at", "brief", "quick", "rapide", "rapidement", "petit", "news",
        "with", "there", "happening", "going", "uk", "us", "?", "!", ".", ",", ":", "-", "titres", "breve", "breves", "voir", "lire", "savoir", "veux", "voudrais", "aimerais",
        "j'aimerais", "je", "connaitre",
    ];
    let restants: Vec<&str> = reste
        .split(|c: char| c.is_whitespace() || c == '?' || c == '!' || c == ',' || c == '.')
        .filter(|m| !m.is_empty() && !PETITS.contains(m) && !PETITS.contains(&m.trim_end_matches('\'')) && m.chars().any(char::is_alphanumeric))
        .collect();
    if restants.len() > 1 {
        return None;
    }
    Some(Demande { anglais: anglais || (en && !fr), theme, lieu })
}

// ---------------------------------------------------------------------------------------
// Les sources
// ---------------------------------------------------------------------------------------

const S_FTV: &[&str] = &["franceinfo.fr", "francetvinfo.fr"];
const S_LM: &[&str] = &["lemonde.fr"];
const S_FIG: &[&str] = &["lefigaro.fr"];
const S_RFI: &[&str] = &["rfi.fr"];
const S_BBC: &[&str] = &["bbc.co.uk", "bbc.com"];
const S_NPR: &[&str] = &["npr.org"];
const S_SKY: &[&str] = &["sky.com"];
const S_ARS: &[&str] = &["arstechnica.com"];
const S_20M: &[&str] = &["20minutes.fr"];
const S_F3: &[&str] = &["franceinfo.fr", "francetvinfo.fr"];

fn flux(source: &'static str, url: &str, sites: &'static [&'static str]) -> Flux {
    Flux { source, url: url.to_string(), sites, local: false }
}

/// Les flux à lire pour une demande : 3 à 4 sources reconnues, de sites différents.
pub fn flux_pour(d: &Demande) -> Vec<Flux> {
    if let Some(lieu) = &d.lieu {
        let cle = sans_accents(lieu).replace(' ', "-");
        if let Some((_, ville, region)) = LIEUX.iter().find(|(l, _, _)| l.replace(' ', "-") == cle) {
            let mut v = Vec::new();
            if let Some(ville) = ville {
                v.push(Flux { source: "20 Minutes", url: format!("https://www.20minutes.fr/feeds/rss-{ville}.xml"), sites: S_20M, local: true });
            }
            v.push(flux("France 3 Régions", &format!("https://france3-regions.francetvinfo.fr/{region}/rss"), S_F3));
            if *ville == Some("lyon") {
                v.push(flux("Le Progrès", "https://www.leprogres.fr/edition-lyon-villeurbanne/rss", &["leprogres.fr"]));
            }
            return v;
        }
        if lieu.eq_ignore_ascii_case("london") || lieu.eq_ignore_ascii_case("londres") {
            return vec![Flux { source: "BBC News", url: "https://feeds.bbci.co.uk/news/england/london/rss.xml".into(), sites: S_BBC, local: true }];
        }
        // Un autre lieu : les flux généraux, filtrés sur son nom.
    }
    use Theme::*;
    let t = d.theme;
    if d.anglais {
        let bbc = match t {
            General => "https://feeds.bbci.co.uk/news/rss.xml",
            Sport => "https://feeds.bbci.co.uk/sport/rss.xml",
            Tech => "https://feeds.bbci.co.uk/news/technology/rss.xml",
            Economie => "https://feeds.bbci.co.uk/news/business/rss.xml",
            Monde => "https://feeds.bbci.co.uk/news/world/rss.xml",
            Politique => "https://feeds.bbci.co.uk/news/politics/rss.xml",
            Culture => "https://feeds.bbci.co.uk/news/entertainment_and_arts/rss.xml",
            Sciences => "https://feeds.bbci.co.uk/news/science_and_environment/rss.xml",
        };
        let npr = match t {
            General => "1001",
            Sport => "1055",
            Tech => "1019",
            Economie => "1006",
            Monde => "1004",
            Politique => "1014",
            Culture => "1008",
            Sciences => "1007",
        };
        let sky = match t {
            General | Culture => "home",
            Sport => "sports",
            Tech => "technology",
            Economie => "business",
            Monde => "world",
            Politique => "politics",
            Sciences => "technology",
        };
        let mut v = vec![flux("BBC News", bbc, S_BBC), flux("NPR", &format!("https://feeds.npr.org/{npr}/rss.xml"), S_NPR), flux("Sky News", &format!("https://feeds.skynews.com/feeds/rss/{sky}.xml"), S_SKY)];
        if t == Tech {
            v.push(flux("Ars Technica", "https://feeds.arstechnica.com/arstechnica/index", S_ARS));
        }
        return v;
    }
    let ftv = match t {
        General => "titres",
        Sport => "sports",
        Tech => "internet",
        Economie => "economie",
        Monde => "monde",
        Politique => "politique",
        Culture => "culture",
        Sciences => "sciences",
    };
    let lm = match t {
        General => "https://www.lemonde.fr/rss/une.xml".to_string(),
        Tech => "https://www.lemonde.fr/pixels/rss_full.xml".into(),
        _ => format!(
            "https://www.lemonde.fr/{}/rss_full.xml",
            match t {
                Sport => "sport",
                Economie => "economie",
                Monde => "international",
                Politique => "politique",
                Culture => "culture",
                _ => "sciences",
            }
        ),
    };
    let fig = match t {
        General => "actualites",
        Sport => "sport",
        Tech => "secteur_high-tech",
        Economie => "economie",
        Monde => "international",
        Politique => "politique",
        Culture => "culture",
        Sciences => "sciences",
    };
    let mut v = vec![flux("franceinfo", &format!("https://www.francetvinfo.fr/{ftv}.rss"), S_FTV), flux("Le Monde", &lm, S_LM), flux("Le Figaro", &format!("https://www.lefigaro.fr/rss/figaro_{fig}.xml"), S_FIG)];
    let rfi = match t {
        General => Some("https://www.rfi.fr/fr/rss"),
        Sport => Some("https://www.rfi.fr/fr/sports/rss"),
        Monde => Some("https://www.rfi.fr/fr/monde/rss"),
        Economie => Some("https://www.rfi.fr/fr/economie/rss"),
        Culture => Some("https://www.rfi.fr/fr/culture/rss"),
        Sciences => Some("https://www.rfi.fr/fr/science/rss"),
        _ => None,
    };
    if let Some(r) = rfi {
        v.push(flux("RFI", r, S_RFI));
    }
    v
}

/// Depuis combien de temps un titre reste « du moment » (secondes).
pub fn fenetre(d: &Demande) -> i64 {
    match (d.lieu.is_some(), d.theme) {
        (true, _) => 72 * 3600,
        (false, Theme::General) => 24 * 3600,
        _ => 48 * 3600,
    }
}

// ---------------------------------------------------------------------------------------
// Lire un flux (RSS 2.0, Atom)
// ---------------------------------------------------------------------------------------

/// Les entités XML et HTML courantes, numériques comprises.
fn entites(t: &str) -> String {
    let mut s = String::with_capacity(t.len());
    let mut reste = t;
    while let Some(i) = reste.find('&') {
        s.push_str(&reste[..i]);
        let apres = &reste[i..];
        let Some(fin) = apres.char_indices().take_while(|(i, _)| *i < 12).find(|(_, c)| *c == ';').map(|(i, _)| i) else {
            s.push('&');
            reste = &apres[1..];
            continue;
        };
        let nom = &apres[1..fin];
        let c = match nom {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            "laquo" => Some('«'),
            "raquo" => Some('»'),
            "rsquo" | "lsquo" => Some('’'),
            "hellip" => Some('…'),
            "eacute" => Some('é'),
            "egrave" => Some('è'),
            "agrave" => Some('à'),
            "ccedil" => Some('ç'),
            "ecirc" => Some('ê'),
            "ndash" => Some('–'),
            "mdash" => Some('—'),
            n if n.starts_with("#x") || n.starts_with("#X") => u32::from_str_radix(&n[2..], 16).ok().and_then(char::from_u32),
            n if n.starts_with('#') => n[1..].parse().ok().and_then(char::from_u32),
            _ => None,
        };
        match c {
            Some(c) => {
                s.push(if c == '\u{a0}' || c == '\u{202f}' { ' ' } else { c });
                reste = &apres[fin + 1..];
            }
            None => {
                s.push('&');
                reste = &apres[1..];
            }
        }
    }
    s.push_str(reste);
    s
}

/// Le texte d'un bout de flux : sans CDATA ni balises, entités décodées, espaces ramenées.
fn texte(brut: &str) -> String {
    let t = brut.trim();
    let t = t.strip_prefix("<![CDATA[").and_then(|x| x.strip_suffix("]]>")).unwrap_or(t);
    // Les entités d'abord (« &lt;p&gt; » dans une description), puis les balises.
    let t = entites(t);
    let mut s = String::with_capacity(t.len());
    let mut dans = false;
    for c in t.chars() {
        match c {
            '<' => dans = true,
            '>' if dans => {
                dans = false;
                s.push(' ');
            }
            c if !dans => s.push(c),
            _ => {}
        }
    }
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Le contenu de la première balise `nom` de `bloc` (« title », « dc:date »).
fn balise<'a>(bloc: &'a str, nom: &str) -> Option<&'a str> {
    let mut depart = 0;
    loop {
        let i = depart + bloc[depart..].find(&format!("<{nom}"))?;
        let apres = &bloc[i + nom.len() + 1..];
        // « <title> » ou « <title type="html"> », pas « <titleX> ».
        if apres.starts_with('>') || apres.starts_with(' ') || apres.starts_with('\t') || apres.starts_with('\n') {
            let ouv = apres.find('>')?;
            if apres[..ouv].ends_with('/') {
                return Some("");
            }
            let corps = &apres[ouv + 1..];
            let fin = corps.find(&format!("</{nom}>"))?;
            return Some(&corps[..fin]);
        }
        depart = i + 1;
    }
}

/// La valeur d'un attribut dans le début d'une balise.
fn attribut(balise: &str, nom: &str) -> Option<String> {
    let i = balise.find(&format!("{nom}=\""))?;
    let v = &balise[i + nom.len() + 2..];
    Some(entites(&v[..v.find('"')?]))
}

/// Le lien d'un article : `<link>` en RSS, `<link rel="alternate" href>` en Atom, sinon le
/// `<guid>` quand c'est une adresse.
fn lien_de(bloc: &str) -> Option<String> {
    let mut depart = 0;
    while let Some(i) = bloc[depart..].find("<link") {
        let i = depart + i;
        let apres = &bloc[i + 5..];
        let fin = apres.find('>')?;
        let tete = &apres[..fin];
        if apres.starts_with('>') {
            let corps = &apres[1..];
            let f = corps.find("</link>")?;
            let u = texte(&corps[..f]);
            if u.starts_with("http") {
                return Some(u);
            }
        } else if apres.starts_with(' ') {
            let rel = attribut(tete, "rel");
            if (rel.is_none() || rel.as_deref() == Some("alternate")) && let Some(h) = attribut(tete, "href") {
                return Some(h);
            }
        }
        depart = i + 5;
    }
    let g = balise(bloc, "guid").map(texte)?;
    g.starts_with("http").then_some(g)
}

/// Les secondes depuis 1970 du jour civil (algorithme de Howard Hinnant).
fn jours_depuis_1970(a: i64, m: i64, j: i64) -> i64 {
    let a = if m <= 2 { a - 1 } else { a };
    let ere = a.div_euclid(400);
    let ade = a - ere * 400;
    let mp = (m + 9) % 12;
    let jda = (153 * mp + 2) / 5 + j - 1;
    let jde = ade * 365 + ade / 4 - ade / 100 + jda;
    ere * 146_097 + jde - 719_468
}

/// Un décalage « +0100 », « -05:00 », « Z », « GMT », « EST »… en secondes.
fn decalage(z: &str) -> Option<i64> {
    let z = z.trim();
    match z {
        "" | "Z" | "GMT" | "UT" | "UTC" => return Some(0),
        "EST" => return Some(-5 * 3600),
        "EDT" => return Some(-4 * 3600),
        "CST" => return Some(-6 * 3600),
        "CDT" => return Some(-5 * 3600),
        "PST" => return Some(-8 * 3600),
        "PDT" => return Some(-7 * 3600),
        "CET" => return Some(3600),
        "CEST" => return Some(7200),
        _ => {}
    }
    let signe = match z.chars().next()? {
        '+' => 1,
        '-' => -1,
        _ => return None,
    };
    let c: String = z[1..].chars().filter(|c| c.is_ascii_digit()).collect();
    if c.len() != 4 {
        return None;
    }
    Some(signe * (c[..2].parse::<i64>().ok()? * 3600 + c[2..].parse::<i64>().ok()? * 60))
}

/// Une date de flux en secondes depuis 1970 (UTC) : RFC 822 (« Sat, 28 Nov 2026 13:36:36 GMT »)
/// ou ISO 8601 (« 2026-11-28T09:02:52-05:00 »). `None` si illisible.
pub fn date(t: &str) -> Option<i64> {
    let t = t.trim();
    let hms = |h: &str| -> Option<i64> {
        let p: Vec<i64> = h.split(':').map(|x| x.parse().ok()).collect::<Option<_>>()?;
        (p.len() >= 2 && p[0] < 24 && p[1] < 60).then(|| p[0] * 3600 + p[1] * 60 + p.get(2).copied().unwrap_or(0))
    };
    if t.len() >= 10 && t.as_bytes()[4] == b'-' && t.as_bytes()[7] == b'-' {
        let (a, m, j): (i64, i64, i64) = (t[..4].parse().ok()?, t[5..7].parse().ok()?, t[8..10].parse().ok()?);
        if !(1..=12).contains(&m) || !(1..=31).contains(&j) {
            return None;
        }
        let reste = &t[10..];
        let (h, z) = match reste.strip_prefix('T').or_else(|| reste.strip_prefix(' ')) {
            Some(r) => {
                let fin = r.find(['Z', '+', '-']).unwrap_or(r.len());
                let h = r[..fin].split('.').next().unwrap_or("");
                (hms(h)?, &r[fin..])
            }
            None => (0, ""),
        };
        return Some(jours_depuis_1970(a, m, j) * 86_400 + h - decalage(z)?);
    }
    let t = t.split_once(',').map_or(t, |(_, r)| r).trim();
    let p: Vec<&str> = t.split_whitespace().collect();
    if p.len() < 4 {
        return None;
    }
    const MOIS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
    let j: i64 = p[0].parse().ok()?;
    let m = MOIS.iter().position(|x| p[1].to_lowercase().starts_with(x))? as i64 + 1;
    let mut a: i64 = p[2].parse().ok()?;
    if a < 100 {
        a += 2000;
    }
    Some(jours_depuis_1970(a, m, j) * 86_400 + hms(p[3])? - decalage(p.get(4).copied().unwrap_or("GMT"))?)
}

/// Le site d'une adresse (« www.lemonde.fr » → « lemonde.fr »).
fn site(url: &str) -> String {
    crate::page_outils::hote(url).map(|h| crate::page_outils::domaine(&h)).unwrap_or_default()
}

/// Les articles d'un flux, dans son ordre. Un article sans titre, sans lien, sans date lisible,
/// ou dont le lien sort des sites de sa source (ou mène à un site satirique), est écarté.
pub fn articles(xml: &str, f: &Flux) -> Vec<Article> {
    let mut v = Vec::new();
    let mut reste = xml;
    loop {
        let (Some(i), ouvrante) = (["<item>", "<item ", "<entry>", "<entry "].iter().filter_map(|m| reste.find(m).map(|i| (i, *m))).min_by_key(|x| x.0).map(|x| x.0), ()) else { break };
        let _ = ouvrante;
        let bloc = &reste[i..];
        let fin = ["</item>", "</entry>"].iter().filter_map(|m| bloc.find(m)).min().unwrap_or(bloc.len());
        let b = &bloc[..fin];
        reste = &bloc[fin.min(bloc.len())..];
        if reste.len() == bloc.len() {
            reste = &reste[1..];
        }
        let titre = balise(b, "title").map(texte).unwrap_or_default();
        let Some(lien) = lien_de(b) else { continue };
        let quand = ["pubDate", "published", "updated", "dc:date"].iter().find_map(|n| balise(b, n).map(texte).and_then(|t| date(&t)));
        let chapeau = ["description", "summary", "content"].iter().find_map(|n| balise(b, n).map(texte).filter(|t| !t.is_empty())).unwrap_or_default();
        let s = site(&lien);
        let du_site = f.sites.iter().any(|x| s == *x);
        let sur = super::recherche_web::fiabilite(&lien).is_some_and(|x| x >= 0);
        if titre.is_empty() || !lien.starts_with("http") || !du_site || !sur {
            continue;
        }
        let Some(date) = quand else { continue };
        v.push(Article { titre, lien, chapeau, date, source: f.source.to_string() });
        if v.len() >= 60 {
            break;
        }
    }
    v
}

// ---------------------------------------------------------------------------------------
// Passer par l'appli : les articles voyagent comme des « pages trouvées »
// ---------------------------------------------------------------------------------------

/// Un article en [`PageTrouvee`] : titre, lien, et un texte « source \n date \n chapeau ».
pub fn en_page(a: &Article) -> PageTrouvee {
    PageTrouvee { titre: a.titre.clone(), url: a.lien.clone(), texte: format!("{}\n{}\n{}", a.source, a.date, a.chapeau) }
}

/// L'article d'une [`PageTrouvee`] faite par [`en_page`] (`None` pour une autre page).
pub fn depuis_page(p: &PageTrouvee) -> Option<Article> {
    let mut l = p.texte.splitn(3, '\n');
    let source = l.next()?.to_string();
    let date: i64 = l.next()?.parse().ok()?;
    let chapeau = l.next().unwrap_or("").to_string();
    Some(Article { titre: p.titre.clone(), lien: p.url.clone(), chapeau, date, source })
}

/// Les articles de tous les flux de la demande, téléchargés en même temps par `charger`
/// (la fonction de l'appli, à travers son pare-feu). Le second élément : les sources lues.
pub fn lire_flux(d: &Demande, charger: &(dyn Fn(&str) -> Option<String> + Sync)) -> (Vec<Article>, Vec<&'static str>) {
    let fl = flux_pour(d);
    let lus: Vec<Option<Vec<Article>>> = std::thread::scope(|s| {
        let fils: Vec<_> = fl.iter().map(|f| s.spawn(move || charger(&f.url).map(|x| articles(&x, f)))).collect();
        fils.into_iter().map(|f| f.join().ok().flatten()).collect()
    });
    let mut tout = Vec::new();
    let mut sources = Vec::new();
    for (f, a) in fl.iter().zip(lus) {
        if let Some(mut a) = a {
            sources.push(f.source);
            // Un flux de ville : ses articles parlent de la ville (le nom n'est pas toujours écrit).
            if f.local {
                for x in &mut a {
                    x.chapeau = format!("\u{1}{}", x.chapeau);
                }
            }
            tout.extend(a);
        }
    }
    (tout, sources)
}

// ---------------------------------------------------------------------------------------
// Le point
// ---------------------------------------------------------------------------------------

fn maintenant() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// Les mots pleins d'un titre (sans accents, plus de 3 lettres) : pour reconnaître la même
/// information chez deux sources.
fn mots(t: &str) -> std::collections::HashSet<String> {
    const VIDES: &[&str] = &["dans", "pour", "avec", "sans", "selon", "après", "apres", "avant", "contre", "entre", "plus", "cette", "leur", "leurs", "sont", "être", "etre", "avoir", "fait", "comme", "from", "with", "that", "this", "after", "over", "into", "their", "have", "will", "says", "said", "what", "about", "more", "than", "they", "been", "were", "when"];
    sans_accents(t)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|m| m.chars().count() > 3 && !VIDES.contains(m))
        .map(|m| m.trim_end_matches('s').to_string())
        .collect()
}

/// Les nombres d'un titre (« 12 morts », « 3,5 % »), années exclues.
fn nombres(t: &str) -> Vec<String> {
    let mut v = Vec::new();
    let mut cur = String::new();
    let cs: Vec<char> = t.chars().chain(std::iter::once(' ')).collect();
    for (k, &c) in cs.iter().enumerate() {
        // « 12 000 » : l'espace des milliers reste dans le nombre.
        let milliers = c == ' ' && !cur.is_empty() && cs.get(k + 1..k + 4).is_some_and(|x| x.iter().all(char::is_ascii_digit)) && cs.get(k + 4).is_none_or(|x| !x.is_ascii_digit());
        if milliers {
            continue;
        }
        if c.is_ascii_digit() || (!cur.is_empty() && (c == ',' || c == '.')) {
            cur.push(c);
        } else if !cur.is_empty() {
            let n = cur.trim_end_matches([',', '.']).to_string();
            let annee = n.len() == 4 && n.parse::<u32>().is_ok_and(|a| (1900..2100).contains(&a));
            if !annee && !v.contains(&n) {
                v.push(n);
            }
            cur.clear();
        }
    }
    v
}

/// Deux titres parlent-ils du même sujet ? 4 mots pleins en commun, ou 3 qui font les deux
/// tiers du plus court.
fn meme_info(a: &std::collections::HashSet<String>, b: &std::collections::HashSet<String>) -> bool {
    let c = a.intersection(b).count();
    c >= 4 || (c >= 3 && 3 * c >= 2 * a.len().min(b.len()))
}

/// Le chapeau, recopié, coupé proprement après ~220 caractères.
fn chapeau_court(t: &str) -> String {
    let t = t.trim_start_matches('\u{1}').trim();
    if t.chars().count() <= 240 {
        return t.to_string();
    }
    let coupe: String = t.chars().take(220).collect();
    let fin = coupe.rfind(['.', '!', '?']).filter(|&i| i > 80).map(|i| i + 1);
    match fin {
        Some(i) => coupe[..i].to_string(),
        None => format!("{}…", coupe[..coupe.rfind(' ').unwrap_or(coupe.len())].trim_end_matches([',', ';', ':'])),
    }
}

/// Le nombre de titres du point.
pub const TITRES: usize = 6;

/// Le point d'actualité, à partir des articles reçus (`maintenant` : secondes depuis 1970).
/// Les titres et chapeaux sont recopiés, chacun avec sa source et son lien ; les plus récents
/// d'abord, en alternant les sources. Toujours une réponse : sans rien de récent, Pioupiou le dit.
pub fn point(d: &Demande, articles: &[Article], sources_lues: &[&str], maintenant: i64) -> String {
    let en = d.anglais;
    if articles.is_empty() && sources_lues.is_empty() {
        return if en {
            "I couldn't read any news feed right now (no connection, or the sources didn't answer). I'd rather not guess: try again in a moment.".into()
        } else {
            "Je n'ai pu lire aucun flux d'actualité pour l'instant (pas de connexion, ou les sources n'ont pas répondu). Je préfère ne rien deviner : réessayez dans un moment.".into()
        };
    }
    let fen = fenetre(d);
    // Le lieu : seuls les articles qui le nomment (ou ceux d'un flux de cette ville).
    let lieu = d.lieu.as_ref().map(|l| sans_accents(l));
    let du_lieu = |a: &Article| match &lieu {
        None => true,
        Some(l) => a.chapeau.starts_with('\u{1}') || contient(&sans_accents(&format!("{} {} {}", a.titre, a.chapeau, a.lien.replace(['/', '-', '_'], " "))), l),
    };
    let mut recents: Vec<&Article> = articles.iter().filter(|a| a.date <= maintenant + 3600 && maintenant - a.date <= fen && du_lieu(a)).collect();
    recents.sort_by_key(|a| std::cmp::Reverse(a.date));
    let heures = fen / 3600;
    if recents.is_empty() {
        let ou = d.lieu.as_ref().map(|l| if en { format!(" about {l}") } else { format!(" sur {l}") }).unwrap_or_default();
        return if en {
            format!("I found no headline{ou} from the last {heures} hours in my sources ({}). I'd rather say so than guess.", sources_lues.join(", "))
        } else {
            format!("Je n'ai trouvé aucun titre{ou} de moins de {heures} h dans mes sources ({}). Je préfère vous le dire plutôt que de deviner.", sources_lues.join(", "))
        };
    }
    // Regrouper la même information chez plusieurs sources.
    struct Info<'a> {
        tete: &'a Article,
        aussi: Vec<&'a Article>,
        mots: std::collections::HashSet<String>,
    }
    let mut infos: Vec<Info> = Vec::new();
    for a in &recents {
        let m = mots(&a.titre);
        if let Some(i) = infos.iter_mut().find(|i| meme_info(&i.mots, &m)) {
            if i.tete.source != a.source && !i.aussi.iter().any(|x| x.source == a.source) {
                i.aussi.push(a);
            }
            continue;
        }
        // Le même titre deux fois dans un flux (rubriques) : une seule fois.
        if infos.iter().any(|i| i.tete.lien == a.lien || i.tete.titre == a.titre) {
            continue;
        }
        infos.push(Info { tete: a, aussi: Vec::new(), mots: m });
    }
    // Les informations reprises par plusieurs sources d'abord, puis les plus récentes en
    // alternant les sources (pas 6 titres du même journal).
    let mut ordre: Vec<&Info> = Vec::new();
    for i in infos.iter().filter(|i| !i.aussi.is_empty()) {
        if ordre.len() < TITRES / 2 {
            ordre.push(i);
        }
    }
    let mut par_source: Vec<(&str, Vec<&Info>)> = Vec::new();
    for i in infos.iter().filter(|i| !ordre.iter().any(|o| std::ptr::eq(*o, *i))) {
        match par_source.iter_mut().find(|(s, _)| *s == i.tete.source) {
            Some((_, v)) => v.push(i),
            None => par_source.push((&i.tete.source, vec![i])),
        }
    }
    let mut k = 0;
    while ordre.len() < TITRES && par_source.iter().any(|(_, v)| k < v.len()) {
        for (_, v) in &par_source {
            if ordre.len() < TITRES && k < v.len() {
                ordre.push(v[k]);
            }
        }
        k += 1;
    }
    let mut s = String::new();
    let ou = d.lieu.as_ref().map(|l| if en { format!(" in {l}") } else { format!(" à {l}") }).unwrap_or_default();
    let quoi = match (d.theme, en) {
        (Theme::General, false) => String::new(),
        (Theme::General, true) => String::new(),
        (t, false) => format!(
            " — {}",
            match t {
                Theme::Sport => "sport",
                Theme::Tech => "tech",
                Theme::Economie => "économie",
                Theme::Monde => "international",
                Theme::Politique => "politique",
                Theme::Culture => "culture",
                _ => "sciences et santé",
            }
        ),
        (t, true) => format!(
            " — {}",
            match t {
                Theme::Sport => "sport",
                Theme::Tech => "tech",
                Theme::Economie => "business",
                Theme::Monde => "world",
                Theme::Politique => "politics",
                Theme::Culture => "culture",
                _ => "science and health",
            }
        ),
    };
    s.push_str(&if en { format!("The headlines right now{ou}{quoi}:\n") } else { format!("Les titres du moment{ou}{quoi} :\n") });
    for i in &ordre {
        let a = i.tete;
        let age = ((maintenant - a.date).max(0) + 1799) / 3600;
        let quand = if en {
            if age <= 1 { "less than an hour ago".to_string() } else { format!("{age} h ago") }
        } else if age <= 1 {
            "il y a moins d'une heure".to_string()
        } else {
            format!("il y a {age} h")
        };
        // Le titre en gras (markdown de Ricuicui) ; un titre qui contient lui-même « * » reste
        // tel quel : le markdown de l'appli n'a pas d'échappement, et le titre n'est jamais retouché.
        let titre = if a.titre.contains('*') { a.titre.clone() } else { format!("**{}**", a.titre) };
        s.push_str(&format!("\n• {titre} — {} ({quand})\n", a.source));
        let c = chapeau_court(&a.chapeau);
        if !c.is_empty() && c != a.titre {
            s.push_str(&format!("  {c}\n"));
        }
        s.push_str(&format!("  {}\n", a.lien));
        if !i.aussi.is_empty() {
            let noms: Vec<&str> = i.aussi.iter().map(|x| x.source.as_str()).collect();
            s.push_str(&if en { format!("  Same story also covered by {}.\n", noms.join(", ")) } else { format!("  Même sujet chez {}.\n", noms.join(", ")) });
            // Les chiffres de la même information diffèrent-ils d'une source à l'autre ?
            let n0 = nombres(&a.titre);
            for x in &i.aussi {
                let nx = nombres(&x.titre);
                // Le premier chiffre de chaque titre (« 10 morts » / « 7 morts ») : le fait principal.
                if !n0.is_empty() && !nx.is_empty() && n0[0] != nx[0] && !nx.contains(&n0[0]) {
                    s.push_str(&if en {
                        format!("  Careful: the figures differ ({} says {}, {} says {}); check before relying on them.\n", a.source, n0.join(", "), x.source, nx.join(", "))
                    } else {
                        format!("  Attention : les chiffres diffèrent ({} : {} ; {} : {}) ; à vérifier avant de s'y fier.\n", a.source, n0.join(", "), x.source, nx.join(", "))
                    });
                }
            }
        }
    }
    s.push_str(&if en {
        format!("\nTitles and summaries copied as published by: {}.", sources_lues.join(", "))
    } else {
        format!("\nTitres et chapeaux recopiés tels que publiés par : {}.", sources_lues.join(", "))
    });
    s
}

/// Le point à partir des pages renvoyées par l'appli ([`en_page`]).
pub fn point_des_pages(demande: &str, pages: &[PageTrouvee]) -> Option<String> {
    let d = lire(demande)?;
    let arts: Vec<Article> = pages.iter().filter_map(depuis_page).collect();
    let mut sources: Vec<&str> = Vec::new();
    for a in &arts {
        if !sources.contains(&a.source.as_str()) {
            sources.push(&a.source);
        }
    }
    // Un flux lu sans article récent compte comme lu : son nom voyage dans une page vide.
    for p in pages.iter().filter(|p| p.url.is_empty()) {
        if !sources.contains(&p.titre.as_str()) {
            sources.push(&p.titre);
        }
    }
    Some(point(&d, &arts, &sources, maintenant()))
}

/// Les pages à rendre à l'appli pour une demande d'actualité : les articles, et pour chaque
/// source lue une page vide à son nom (pour dire « rien de récent chez X, Y »).
pub fn pages(d: &Demande, charger: &(dyn Fn(&str) -> Option<String> + Sync)) -> Vec<PageTrouvee> {
    let (arts, sources) = lire_flux(d, charger);
    let mut v: Vec<PageTrouvee> = arts.iter().map(en_page).collect();
    v.extend(sources.iter().map(|s| PageTrouvee { titre: s.to_string(), url: String::new(), texte: String::new() }));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demandes_comprises() {
        let d = lire("quelles sont les nouvelles du jour ?").unwrap();
        assert_eq!((d.anglais, d.theme, d.lieu), (false, Theme::General, None));
        assert_eq!(lire("les actus sport").unwrap().theme, Theme::Sport);
        let l = lire("que se passe-t-il à Lyon ?").unwrap();
        assert_eq!(l.lieu.as_deref(), Some("Lyon"));
        let e = lire("what's the news in tech?").unwrap();
        assert_eq!((e.anglais, e.theme), (true, Theme::Tech));
        // Pas des points d'actualité.
        for x in [
            "que se passe-t-il si je mélange de l'eau et de l'huile ?",
            "quelles sont les nouvelles fonctionnalités de Rust 1.90 ?",
            "les infos sur la tour Eiffel et son histoire",
            "Tiens-moi au courant de l'actu sur l'IA chaque matin",
            "écris un mail pour annoncer la bonne nouvelle",
            "what happens if I unplug the router?",
            "Qui a peint la Joconde ?",
            "fake news about vaccines",
        ] {
            assert_eq!(lire(x), None, "{x}");
        }
    }

    #[test]
    fn dates_des_flux() {
        assert_eq!(date("Sat, 28 Nov 2026 13:36:36 GMT"), Some(1_795_872_996));
        assert_eq!(date("Sat, 28 Nov 2026 14:36:36 +0100"), Some(1_795_872_996));
        assert_eq!(date("2026-11-28T08:36:36-05:00"), Some(1_795_872_996));
        assert_eq!(date("2026-11-28T13:36:36.000Z"), Some(1_795_872_996));
        assert_eq!(date("pas une date"), None);
    }

    #[test]
    fn flux_rss_et_atom() {
        let f = Flux { source: "Le Monde", url: String::new(), sites: &["lemonde.fr"], local: false };
        let rss = r#"<rss><channel><title>Le Monde</title><item><title><![CDATA[Un titre &amp; demi]]></title><pubDate>Sat, 28 Nov 2026 06:00:20 +0100</pubDate>
            <description><![CDATA[<p>Le chapeau.</p>]]></description><guid isPermaLink="true">https://www.lemonde.fr/a.html</guid></item>
            <item><title>Ailleurs</title><link>https://www.legorafi.fr/x</link><pubDate>Sat, 28 Nov 2026 06:00:20 +0100</pubDate></item>
            <item><title>Sans date</title><link>https://www.lemonde.fr/b.html</link></item></channel></rss>"#;
        let a = articles(rss, &f);
        assert_eq!(a.len(), 1);
        assert_eq!((a[0].titre.as_str(), a[0].lien.as_str(), a[0].chapeau.as_str()), ("Un titre & demi", "https://www.lemonde.fr/a.html", "Le chapeau."));
        let g = Flux { source: "The Verge", url: String::new(), sites: &["theverge.com"], local: false };
        let atom = r#"<feed><entry><title type="html"><![CDATA[Gadget]]></title><link rel="alternate" type="text/html" href="https://www.theverge.com/x" />
            <updated>2026-11-28T09:02:52-05:00</updated><summary>Résumé</summary></entry></feed>"#;
        let b = articles(atom, &g);
        assert_eq!((b.len(), b[0].lien.as_str()), (1, "https://www.theverge.com/x"));
    }

    #[test]
    fn point_honnete() {
        let d = lire("les actus sport").unwrap();
        let t = 1_795_872_996;
        let art = |titre: &str, source: &str, h: i64| Article { titre: titre.into(), lien: format!("https://{source}.fr/{h}"), chapeau: "Chapeau.".into(), date: t - h * 3600, source: source.into() };
        // Rien de récent : il le dit.
        let vieux = [art("Vieux match", "lemonde", 100)];
        assert!(point(&d, &vieux, &["Le Monde"], t).contains("aucun titre de moins de 48 h"));
        // La même information chez deux sources, avec des chiffres différents.
        let a = [art("Marathon de Lyon : 12 000 coureurs au départ dimanche matin", "lemonde", 2), art("Marathon de Lyon : 15 000 coureurs au départ dimanche", "lefigaro", 3), art("Le PSG battu à domicile", "lemonde", 1)];
        let p = point(&d, &a, &["Le Monde", "Le Figaro"], t);
        assert!(p.contains("Même sujet chez lefigaro"), "{p}");
        assert!(p.contains("les chiffres diffèrent"), "{p}");
        assert!(p.contains("https://lemonde.fr/1"), "{p}");
        assert!(p.contains("• **Le PSG battu à domicile** — lemonde"), "{p}");
        let etoile = [art("Le *vrai* score du match", "lemonde", 1)];
        assert!(point(&d, &etoile, &["Le Monde"], t).contains("• Le *vrai* score du match — lemonde"));
    }

    #[test]
    fn aller_retour_par_page() {
        let a = Article { titre: "T".into(), lien: "https://bbc.co.uk/x".into(), chapeau: "C\nsuite".into(), date: 42, source: "BBC News".into() };
        assert_eq!(depuis_page(&en_page(&a)), Some(a));
    }
}
