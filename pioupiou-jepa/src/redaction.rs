// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Rédaction libre, sans LLM : Pioupiou assemble un texte sur le sujet demandé à partir de
//! vraies phrases de son corpus (Wikipédia simple, Wikilivres, Wikijunior, lettres
//! professionnelles), les plus proches du sujet, organisées selon le genre (essai, poème,
//! lettre, liste, texte court) et à la longueur voulue. Puis il applique les consignes de forme
//! vérifiables de la demande (nombre de mots, de phrases, de paragraphes, puces, titre << >>,
//! sections, JSON, mots imposés ou interdits, fréquence d'une lettre, minuscules, majuscules,
//! sans virgule, P.S., phrase finale, guillemets, répétition de la demande, deux réponses).
//!
//! Le texte n'invente rien : chaque phrase existe dans le corpus. Il n'a pas la cohérence d'un
//! texte pensé ; c'est un brouillon assemblé, qui respecte la forme demandée.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use crate::preentrainement::Sens;

// ——— Les consignes ———

#[derive(Default, Debug, Clone)]
pub struct Consignes {
    pub min_mots: Option<usize>,
    /// « less than N » : strictement moins de N mots.
    pub max_mots: Option<usize>,
    pub min_phrases: Option<usize>,
    pub max_phrases: Option<usize>,
    /// Paragraphes séparés par « *** ».
    pub paragraphes: Option<usize>,
    /// Paragraphes séparés par une ligne vide, et le mot de début du k-ième.
    pub paragraphes_lignes: Option<usize>,
    pub premier_mot: Option<(usize, String)>,
    pub puces: Option<usize>,
    pub titre: bool,
    pub surlignees: Option<usize>,
    pub sections: Option<(usize, String)>,
    pub json: bool,
    pub placeholders: Option<usize>,
    pub ps: Option<String>,
    pub fin: Option<String>,
    pub guillemets: bool,
    pub imposes: Vec<String>,
    pub interdits: Vec<String>,
    /// (mot, au moins ?, nombre)
    pub frequences: Vec<(String, bool, usize)>,
    pub lettre: Option<(char, bool, usize)>,
    pub minuscules: bool,
    pub majuscules: bool,
    pub mots_majuscules: Option<(bool, usize)>,
    pub sans_virgule: bool,
    pub repeter: Option<String>,
    pub deux_reponses: bool,
    pub francais: bool,
}

const NOMBRES: &[(&str, usize)] = &[
    ("one", 1), ("two", 2), ("three", 3), ("four", 4), ("five", 5), ("six", 6), ("seven", 7), ("eight", 8), ("nine", 9), ("ten", 10), ("eleven", 11),
    ("twelve", 12), ("fifteen", 15), ("twenty", 20), ("thirty", 30), ("forty", 40), ("fifty", 50), ("hundred", 100), ("un", 1), ("une", 1), ("deux", 2),
    ("trois", 3), ("quatre", 4), ("cinq", 5), ("dix", 10),
];

fn nombre(m: &str) -> Option<usize> {
    let m = m.trim_matches(|c: char| !c.is_alphanumeric());
    m.parse().ok().or_else(|| NOMBRES.iter().find(|(w, _)| *w == m).map(|x| x.1))
}

/// Le nombre devant `mot` (« at least 300 words ») et la relation : (au moins, moins que).
fn quantite(p: &[String], mots_cles: &[&str]) -> Option<(Option<usize>, Option<usize>)> {
    for (i, w) in p.iter().enumerate() {
        if !mots_cles.iter().any(|m| w.starts_with(m)) {
            continue;
        }
        let avant: Vec<&str> = p[i.saturating_sub(5)..i].iter().map(|s| s.as_str()).collect();
        let Some(k) = avant.iter().rposition(|m| nombre(m).is_some()) else { continue };
        let n = nombre(avant[k])?;
        let contexte = avant[..k].join(" ");
        let apres = p.get(i + 1..(i + 3).min(p.len())).map(|x| x.join(" ")).unwrap_or_default();
        if contexte.ends_with("at least") || contexte.contains("minimum") || contexte.ends_with("more than") || contexte.ends_with("over") || apres.starts_with("or more") {
            let n = if contexte.ends_with("more than") || contexte.ends_with("over") { n + 1 } else { n };
            return Some((Some(n), None));
        }
        if contexte.ends_with("less than") || contexte.ends_with("fewer than") || contexte.ends_with("under") || contexte.ends_with("below") {
            return Some((None, Some(n)));
        }
        if contexte.ends_with("at most") || contexte.ends_with("no more than") || contexte.contains("maximum") || contexte.ends_with("up to") || apres.starts_with("or less") || apres.starts_with("or fewer") {
            return Some((None, Some(n + 1)));
        }
        return Some((Some(n), Some(n + 1)));
    }
    None
}

/// Les termes cités après `apres` (entre guillemets, sinon jusqu'au point : « X, Y and Z »).
fn termes(o: &str, apres: usize) -> Vec<String> {
    let suite = &o[apres..];
    let fin = suite.find(['.', ';', '\n']).unwrap_or(suite.len());
    let morceau = &suite[..fin];
    let mut cites: Vec<String> = Vec::new();
    let c: Vec<char> = morceau.chars().collect();
    let mut i = 0;
    while i < c.len() {
        if matches!(c[i], '"' | '“' | '\'' | '‘') {
            let fermant = match c[i] {
                '“' => '”',
                '‘' => '’',
                x => x,
            };
            if let Some(j) = c[i + 1..].iter().position(|&x| x == fermant || (fermant == '"' && x == '”')) {
                let t: String = c[i + 1..i + 1 + j].iter().collect();
                if !t.trim().is_empty() && t.len() < 40 {
                    cites.push(t.trim().to_string());
                }
                i += j + 2;
                continue;
            }
        }
        i += 1;
    }
    if !cites.is_empty() {
        return cites;
    }
    morceau
        .split([',', ' '])
        .map(|m| m.trim_matches(|c: char| !c.is_alphanumeric()))
        .filter(|m| !m.is_empty() && !["and", "or", "the", "in", "your", "response", "answer", "keywords", "keyword", "words", "word", "et", "ou"].contains(&m.to_lowercase().as_str()))
        .take(5)
        .map(String::from)
        .collect()
}

/// Les consignes de forme d'une demande (anglais ou français).
pub fn lire_consignes(demande: &str) -> Consignes {
    let bas = demande.to_lowercase();
    // Les positions trouvées dans `bas` servent aussi dans `o` : même longueur obligatoire
    // (une minuscule peut changer de taille, « İ »), sinon on lit tout en minuscules.
    let o: &str = if bas.len() == demande.len() { demande } else { &bas };
    let p: Vec<String> = bas.split(|c: char| c.is_whitespace() || matches!(c, ',' | '(' | ')' | ':')).filter(|m| !m.is_empty()).map(|m| m.trim_matches(|c: char| !c.is_alphanumeric() && c != '*').to_string()).collect();
    let a = |l: &[&str]| l.iter().any(|m| bas.contains(m));
    let mut c = Consignes { francais: a(&["en français", "in french", "french language"]) || (!crate::outils::anglais(o) && !a(&["english"])), ..Default::default() };
    if let Some((min, max)) = quantite(&p, &["word", "mot"]) {
        c.min_mots = min;
        c.max_mots = max;
    }
    if let Some((min, max)) = quantite(&p, &["sentence", "phrase"]) {
        c.min_phrases = min;
        c.max_phrases = max;
    }
    if let Some((min, _)) = quantite(&p, &["paragraph", "paragraphe"]) {
        if a(&["***"]) {
            c.paragraphes = min;
        } else {
            c.paragraphes_lignes = min;
        }
    }
    if let Some(i) = bas.find(" paragraph must start with") {
        let avant: Vec<&str> = bas[..i].split_whitespace().collect();
        let rang = avant.last().map(|m| m.trim_end_matches(['s', 't', 'n', 'd', 'r', 'h'])).and_then(|m| nombre(m).or(match m { "fir" => Some(1), "seco" => Some(2), "thi" => Some(3), "four" => Some(4), "fif" => Some(5), _ => None }));
        let mot = bas[i..].split_whitespace().skip_while(|m| *m != "word").nth(1).map(|m| m.trim_matches(|c: char| !c.is_alphanumeric()).to_string());
        if let (Some(r), Some(m)) = (rang, mot) {
            c.premier_mot = Some((r, m));
        }
    }
    if let Some((min, _)) = quantite(&p, &["bullet", "puce"]) {
        c.puces = min;
    }
    c.titre = a(&["<<", "double angular", "angular brackets"]);
    if a(&["highlight", "*highlighted"]) {
        c.surlignees = Some(quantite(&p, &["section", "part"]).and_then(|x| x.0).filter(|_| a(&["highlight at least", "highlighted section"])).unwrap_or(1).max(quantite(&p, &["highlight"]).and_then(|x| x.0).unwrap_or(1)));
        if let Some(i) = bas.find("highlight at least") {
            c.surlignees = bas[i + 18..].split_whitespace().next().and_then(nombre).or(c.surlignees);
        }
    }
    if let Some(i) = bas.find("mark the beginning of each section with") {
        let mot = o[i + 39..].split_whitespace().next().unwrap_or("SECTION").trim_matches(|c: char| !c.is_alphanumeric()).to_string();
        let n = quantite(&p, &["section"]).and_then(|x| x.0).unwrap_or(2);
        c.sections = Some((n, mot));
    }
    c.json = a(&["json"]);
    if a(&["placeholder"]) {
        c.placeholders = Some(quantite(&p, &["placeholder"]).and_then(|x| x.0).unwrap_or(1));
    }
    if a(&["postscript", "p.s", "p.p.s"]) {
        c.ps = Some(if a(&["p.p.s"]) { "P.P.S".into() } else { "P.S.".into() });
    }
    for repere in ["finish your response with this exact phrase", "end your response with this exact phrase", "finish your response with", "end your response with", "end it with", "end with the phrase", "termine par"] {
        if let Some(i) = bas.find(repere) {
            let suite = o[i + repere.len()..].trim_start();
            let phrase = if let Some(r) = suite.strip_prefix(['"', '“', '\'']) {
                r.split(['"', '”']).next().unwrap_or("").to_string()
            } else {
                let fin = suite.find(". no other").or_else(|| suite.find(". ")).unwrap_or(suite.len());
                suite[..fin].to_string()
            };
            let phrase = phrase.trim().trim_end_matches('.').to_string();
            if !phrase.is_empty() && phrase.len() < 120 {
                c.fin = Some(phrase);
            }
            break;
        }
    }
    c.guillemets = a(&["double quotation marks", "double quotes", "wrap your entire response with double", "in double quotes", "entre guillemets"]) && !c.json;
    for repere in ["include the keywords", "include keywords", "include the words", "include the word", "contain the keywords", "contain the words", "use the keywords", "with the keywords", "mention the word"] {
        if let Some(i) = bas.find(repere) {
            c.imposes.extend(termes(o, i + repere.len()));
        }
    }
    for repere in ["do not include the keywords", "do not include keywords", "do not include the words", "do not include the word", "avoid using the words", "avoid using the word", "avoid the words", "avoid the word", "without using the words", "without using the word", "don't use the words", "don't use the word", "do not use the words", "do not use the word", "never use the words", "never use the word", "should not include the words", "should not contain the words"] {
        if let Some(i) = bas.find(repere) {
            c.interdits.extend(termes(o, i + repere.len()));
        }
    }
    c.imposes.retain(|w| !c.interdits.contains(w));
    // « the word X should appear at least N times »
    for (i, _) in bas.match_indices("the word ") {
        let suite: Vec<&str> = bas[i + 9..].split_whitespace().take(8).collect();
        if let Some(k) = suite.iter().position(|m| m.starts_with("time")) {
            let mot = suite[0].trim_matches(|c: char| !c.is_alphanumeric()).to_string();
            let n = suite[..k].iter().rev().find_map(|m| nombre(m));
            let au_moins = !suite[..k].join(" ").contains("less than") && !suite[..k].join(" ").contains("fewer");
            if let Some(n) = n {
                c.frequences.push((mot, au_moins, n));
            }
        }
    }
    for (i, _) in bas.match_indices("letter ") {
        let suite: Vec<&str> = bas[i + 7..].split_whitespace().take(9).collect();
        let lettre = suite.first().map(|m| m.trim_matches(|c: char| !c.is_alphanumeric())).filter(|m| m.chars().count() == 1).and_then(|m| m.chars().next());
        if let (Some(l), Some(k)) = (lettre, suite.iter().position(|m| m.starts_with("time"))) {
            let rel = suite[..k].join(" ");
            if let Some(n) = suite[..k].iter().rev().find_map(|m| nombre(m)) {
                let au_moins = !(rel.contains("less than") || rel.contains("fewer") || rel.contains("at most"));
                let n = if rel.contains("more than") { n + 1 } else if rel.contains("at most") { n + 1 } else { n };
                c.lettre = Some((l, au_moins, n));
            }
        }
    }
    if a(&["words with all capital letters", "all capital words", "words in all capital", "words that are in all caps", "capitalized words"]) {
        let n = quantite(&p, &["time"]).map(|x| (x.0.is_some(), x.0.or(x.1).unwrap_or(1)));
        c.mots_majuscules = n;
    } else if a(&["all capital letters", "all caps", "all uppercase", "in uppercase", "capital letters only", "en majuscules"]) {
        c.majuscules = true;
    }
    if a(&["lowercase", "lower case", "no capital letters", "en minuscules"]) && !c.majuscules {
        c.minuscules = true;
    }
    c.sans_virgule = a(&["comma", "virgule"]);
    if let Some(i) = bas.find("repeat the request").or_else(|| bas.find("repeat the question")).or_else(|| bas.find("repeat the prompt")) {
        // La demande à répéter : ce qui précède la phrase de la consigne.
        let debut_phrase = o[..i].rfind(['.', '?', '!', '\n']).map(|k| k + 1).unwrap_or(0);
        let r = o[..debut_phrase].trim();
        if !r.is_empty() {
            c.repeter = Some(r.to_string());
        }
    }
    c.deux_reponses = a(&["two different responses", "******", "two responses"]);
    c
}

// ——— Le corpus de phrases ———

pub struct Corpus {
    /// Le fichier tel quel ; la phrase i est `texte[bornes[i].0..bornes[i].1]` (une seule
    /// allocation au lieu d'une par phrase : 1,09 million de phrases).
    texte: String,
    bornes: Vec<(u32, u32)>,
    /// Les phrases d'un mot : `listes[debut..debut + longueur]` (un seul tableau pour tous).
    index: HashMap<String, (u32, u32)>,
    listes: Vec<u32>,
}

const VIDES_EN: &[&str] = &[
    "the", "and", "for", "are", "but", "not", "you", "all", "any", "can", "had", "her", "was", "one", "our", "out", "has", "have", "his", "him", "how", "its",
    "may", "new", "now", "old", "see", "two", "way", "who", "did", "get", "let", "put", "say", "she", "too", "use", "that", "with", "this", "from", "they",
    "will", "would", "there", "their", "what", "about", "which", "when", "make", "like", "time", "just", "know", "take", "into", "year", "your", "some",
    "could", "them", "than", "then", "also", "after", "first", "well", "even", "want", "because", "these", "give", "most", "were", "been", "being", "more",
    "write", "essay", "poem", "story", "letter", "email", "blog", "post", "article", "response", "answer", "please", "words", "word", "sentences",
    "paragraphs", "paragraph", "using", "should", "must", "least", "less", "include", "entire", "make", "sure", "short", "long", "create", "describe",
    "explain", "tell", "write", "about", "titled", "title", "people", "funny", "rap", "song", "limerick", "haiku", "riddle", "joke", "list", "help",
    "le", "la", "les", "des", "une", "dans", "pour", "par", "sur", "avec", "est", "qui", "que", "écris", "écrire", "texte", "sujet",
];

fn mots_du(s: &str) -> Vec<String> {
    s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|m| m.len() >= 3).map(String::from).collect()
}

impl Corpus {
    fn charger(chemin: &std::path::Path) -> Option<Corpus> {
        let texte = std::fs::read_to_string(chemin).ok()?;
        let debut = texte.as_ptr() as usize;
        let bornes: Vec<(u32, u32)> = texte.lines().map(|l| ((l.as_ptr() as usize - debut) as u32, (l.as_ptr() as usize - debut + l.len()) as u32)).collect();
        let mut index: HashMap<String, Vec<u32>> = HashMap::new();
        for (i, &(a, b)) in bornes.iter().enumerate() {
            let p = &texte[a as usize..b as usize];
            let mut vus = HashSet::new();
            for m in mots_du(p) {
                if !VIDES_EN.contains(&m.as_str()) && vus.insert(m.clone()) {
                    index.entry(m).or_default().push(i as u32);
                }
            }
        }
        let mut listes = Vec::with_capacity(index.values().map(Vec::len).sum());
        let index = index.into_iter().map(|(m, v)| { let debut = listes.len() as u32; listes.extend_from_slice(&v); (m, (debut, v.len() as u32)) }).collect();
        Some(Corpus { texte, bornes, index, listes })
    }

    fn liste(&self, (debut, longueur): (u32, u32)) -> &[u32] {
        &self.listes[debut as usize..(debut + longueur) as usize]
    }

    fn phrase(&self, i: usize) -> &str {
        let (a, b) = self.bornes[i];
        &self.texte[a as usize..b as usize]
    }

    /// Les phrases les plus proches des mots du sujet (somme des idf), sans quasi-doublons.
    fn chercher(&self, sujet: &[String], n: usize, refus: &dyn Fn(&str) -> bool) -> Vec<String> {
        let total = self.bornes.len() as f32;
        let mut scores: HashMap<u32, f32> = HashMap::new();
        for m in sujet {
            // Le mot, sinon un mot de même début (« volcanoes » pour « volcano »).
            let listes: Vec<&[u32]> = match self.index.get(m) {
                Some(&l) => vec![self.liste(l)],
                None => {
                    // Le mot sans sa dernière lettre (en lettres : « café » → « caf »).
                    let racine: String = m.chars().take(m.chars().count().saturating_sub(1)).collect();
                    self.index.iter().filter(|(k, _)| m.chars().count() >= 5 && k.starts_with(&racine)).map(|(_, &l)| self.liste(l)).take(3).collect()
                }
            };
            for l in listes {
                let idf = (total / (l.len() as f32 + 1.0)).ln();
                for &i in l.iter().take(20000) {
                    *scores.entry(i).or_insert(0.0) += idf;
                }
            }
        }
        let mut l: Vec<(u32, f32)> = scores.into_iter().collect();
        l.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        let mut r: Vec<String> = Vec::new();
        let mut vus: Vec<HashSet<String>> = Vec::new();
        for (i, _) in l {
            let p = self.phrase(i as usize);
            if refus(p) {
                continue;
            }
            let m: HashSet<String> = mots_du(p).into_iter().collect();
            if vus.iter().any(|v| v.intersection(&m).count() * 10 > m.len().max(1) * 6) {
                continue;
            }
            vus.push(m);
            r.push(p.to_string());
            if r.len() >= n {
                break;
            }
        }
        r
    }
}

impl Corpus {
    /// Les `n` phrases du corpus qui contiennent le plus la lettre `l` (repli quand le sujet n'en a pas assez).
    fn riches_en(&self, l: char, n: usize, refus: &dyn Fn(&str) -> bool) -> Vec<String> {
        let mut l2: Vec<(usize, &str)> = (0..self.bornes.len()).map(|i| self.phrase(i)).map(|p| (p.to_lowercase().matches(l).count(), p)).filter(|(k, p)| *k >= 3 && !refus(p)).collect();
        l2.sort_by(|a, b| b.0.cmp(&a.0));
        l2.into_iter().take(n).map(|(_, p)| p.to_string()).collect()
    }
}

/// Proximité de sens minimale entre la tâche et une phrase (encodeur pré-entraîné ; essais
/// maison : « Kotlin programming » 0,68 pour la bonne phrase, 0,00 pour l'île ; « trip to
/// Japan » 0,34 pour le tourisme, 0,22 pour l'histoire de la guerre).
const SENS_MIN: f32 = 0.25;

/// Réglages essayés le 24/11 et jugés à la main par jojo (fond = la réponse traite-t-elle le
/// sujet ?) : la version simple (au moins un mot du cœur par phrase) donne forme 64,1 % et fond
/// 15,0 % ; le sujet principal obligatoire 57,6 / 15,5 ; avec le filtre par le sens 48,9 / 13,0.
/// Les deux contraintes plus strictes restent dans le code, désactivées.
const SUJET_PRINCIPAL_OBLIGATOIRE: bool = false;
const FILTRE_SENS: bool = false;

fn encodeur_sens() -> Option<&'static crate::preentrainement::EncodeurSens> {
    // Architecture multi-JEPA (29/11) : un seul sens z partagé par tous les JEPA (celui de
    // l'aiguilleur), au lieu d'une copie de 68 Mo par module.
    static E: OnceLock<Option<std::sync::Arc<crate::preentrainement::EncodeurSens>>> = OnceLock::new();
    E.get_or_init(|| crate::modele::sens_installe().or_else(|| crate::figes::sens_du_depot().and_then(|o| crate::modele::installer_sens(&o).ok()))).as_deref()
}

fn cosinus(a: &[f32], b: &[f32]) -> f32 {
    let n = |v: &[f32]| v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
    a.iter().zip(b).map(|(x, y)| x * y).sum::<f32>() / (n(a) * n(b))
}

fn corpus(francais: bool) -> Option<&'static Corpus> {
    static EN: OnceLock<Option<Corpus>> = OnceLock::new();
    static FR: OnceLock<Option<Corpus>> = OnceLock::new();
    let (cellule, nom) = if francais { (&FR, "phrases-fr.txt") } else { (&EN, "phrases-en.txt") };
    cellule.get_or_init(|| Corpus::charger(&std::path::PathBuf::from(crate::dossier_poids().join("poids-preentraines/redaction")).join(nom))).as_ref()
}

// ——— Rédiger ———

#[derive(Clone, Copy, PartialEq, Debug)]
enum Genre {
    Essai,
    Poeme,
    Lettre,
    Liste,
    Court,
}

fn genre(tache: &str) -> Genre {
    let b = tache.to_lowercase();
    let a = |l: &[&str]| l.iter().any(|m| b.contains(m));
    if a(&["poem", "song", "rap", "haiku", "limerick", "lyrics", "sonnet", "ballad", "verse", "poème", "chanson"]) {
        Genre::Poeme
    } else if a(&["letter", "email", "e-mail", "cover letter", "memo", "lettre", "courriel"]) {
        Genre::Lettre
    } else if a(&["list ", "itinerary", "tips", "steps", "rubric", "ideas", "checklist", "liste"]) {
        Genre::Liste
    } else if a(&["tweet", "slogan", "riddle", "joke", "headline", "caption", "one sentence", "a sentence", "devinette", "blague"]) {
        Genre::Court
    } else {
        Genre::Essai
    }
}

/// Les mots du sujet : ceux de la tâche, hors consignes de forme et petits mots ; puis le cœur
/// du sujet, que chaque phrase devra contenir : les noms propres (« Japan », « Brooklyn »),
/// sinon les mots après « about / on / sur », sinon le mot le plus rare.
fn sujet(demande: &str) -> (Vec<String>, String, Vec<String>, Vec<String>) {
    const FORME: &[&str] = &[
        "word", "sentence", "paragraph", "letter ", "capital", "comma", "lowercase", "markdown", "highlight", "bullet", "json", "title", "p.s", "postscript",
        "quotation", "keyword", "placeholder", "section", "response", "finish", "repeat", "asterisk", "******", "***",
    ];
    let phrases: Vec<&str> = demande.split_inclusive(['.', '?', '!', '\n']).collect();
    fn utile(p: &str) -> bool {
        p.split_whitespace().filter(|m| m.chars().any(char::is_alphabetic)).count() >= 3
    }
    let tache: String = phrases.iter().filter(|p| utile(p) && !FORME.iter().any(|f| p.to_lowercase().contains(f))).cloned().collect::<Vec<_>>().join(" ");
    // Rien que des consignes : la première phrase porte le sujet (« Write a letter about coffee. »).
    let tache = if tache.trim().is_empty() { phrases.iter().find(|p| utile(p)).copied().unwrap_or(demande).to_string() } else { tache };
    let mut mots: Vec<String> = Vec::new();
    for m in tache.split(|c: char| !c.is_alphanumeric() && c != '\'') {
        let b = m.to_lowercase();
        if b.len() >= 3 && !VIDES_EN.contains(&b.as_str()) && !mots.contains(&b) && !b.chars().all(|c| c.is_ascii_digit()) {
            mots.push(b);
        }
    }
    // Le sujet principal (après « about », « on », « sur »…) d'abord, et répété : il pèse plus.
    let bas = tache.to_lowercase();
    let mut principaux: Vec<String> = Vec::new();
    for repere in [" about ", " on ", " regarding ", " of ", " sur ", " à propos de ", " de "] {
        if let Some(i) = bas.find(repere) {
            for m in bas[i + repere.len()..].split(|c: char| !c.is_alphanumeric() && c != '\'').take(4) {
                if m.len() >= 3 && !VIDES_EN.contains(&m) && !principaux.contains(&m.to_string()) {
                    principaux.push(m.to_string());
                }
            }
            break;
        }
    }
    // Les noms propres de la tâche : une majuscule hors début de phrase.
    let mut propres: Vec<String> = Vec::new();
    for phrase in tache.split(['.', '?', '!', '\n']) {
        for (k, m) in phrase.split(|c: char| !c.is_alphanumeric() && c != '\'' && c != '-').filter(|m| !m.is_empty()).enumerate() {
            let b = m.to_lowercase();
            if k > 0 && m.chars().next().is_some_and(char::is_uppercase) && b.len() >= 3 && !VIDES_EN.contains(&b.as_str()) && !["english", "french", "i'm", "markdown", "json", "please"].contains(&b.as_str()) && !propres.contains(&b) {
                propres.push(b);
            }
        }
    }
    // Le cœur du sujet : les mots porteurs de la première phrase de la tâche (4 lettres ou plus),
    // puis les noms propres. Une phrase devra en reprendre au moins deux (un seul s'il n'y en a qu'un).
    let premiere = tache.split_inclusive(['.', '?', '!', '\n']).find(|p| p.split_whitespace().count() >= 3).unwrap_or(&tache).to_lowercase();
    let mut obligatoires: Vec<String> = Vec::new();
    for m in premiere.split(|c: char| !c.is_alphanumeric() && c != '\'') {
        if m.len() >= 4 && !VIDES_EN.contains(&m) && !["would", "like", "planning", "thee", "thou", "create", "outline", "hilarious", "following", "expand", "itinerary", "students", "provide", "generate", "imagine", "pretend"].contains(&m) && !obligatoires.iter().any(|o| o == m) {
            obligatoires.push(m.to_string());
        }
    }
    for p in &propres {
        if !obligatoires.contains(p) {
            obligatoires.push(p.clone());
        }
    }
    obligatoires.truncate(7);
    mots.retain(|m| !principaux.contains(m) && !propres.contains(m) && !obligatoires.contains(m));
    // Le cœur du sujet compte double dans le choix des phrases (celles qui en reprennent plusieurs d'abord).
    let mut tous: Vec<String> = propres.iter().chain(principaux.iter()).flat_map(|m| [m.clone(), m.clone(), m.clone()]).collect();
    tous.extend(obligatoires.iter().filter(|o| !propres.contains(o) && !principaux.contains(o)).flat_map(|m| [m.clone(), m.clone()]));
    tous.extend(mots);
    tous.truncate(24);
    let principal = sujet_principal(&tache);
    (tous, tache, obligatoires, principal)
}

/// Le sujet principal, que chaque phrase doit contenir en entier : le plus long groupe de noms
/// propres de la tâche (« Prospect Park », « Japan », « Kotlin »), avec le nom qui le suit
/// (« Yemeni coffee ») ; sinon le nom porteur après « about / on / of / for / sur » (le dernier
/// mot du groupe : « the history of coffee » → « coffee ») ; sinon rien (aucune contrainte).
fn sujet_principal(tache: &str) -> Vec<String> {
    // Les noms de langue sont des consignes de forme (« in Portuguese »), pas le sujet.
    const PAS_UN_NOM: &[&str] = &[
        "i", "i'm", "english", "french", "markdown", "json", "please", "write", "make", "create", "give", "tell", "answer", "your", "you", "the", "can", "could",
        "would", "what", "who", "how", "why", "when", "where", "portuguese", "spanish", "german", "italian", "hindi", "arabic", "chinese", "korean", "russian",
        "bengali", "urdu", "swahili", "thai", "vietnamese", "persian", "farsi", "turkish", "dutch", "polish", "greek", "hebrew", "punjabi", "tamil", "telugu",
        "marathi", "gujarati", "kannada", "malayalam", "nepali", "finnish", "swedish", "norwegian", "danish", "ukrainian", "indonesian", "japanese",
    ];
    let mut meilleur: Vec<String> = Vec::new();
    for phrase in tache.split(['.', '?', '!', '\n']) {
        let mots: Vec<&str> = phrase.split(|c: char| !c.is_alphanumeric() && c != '\'' && c != '-').filter(|m| !m.is_empty()).collect();
        let mut i = 1;
        while i < mots.len() {
            let est_propre = |m: &str| m.chars().next().is_some_and(char::is_uppercase) && !PAS_UN_NOM.contains(&m.to_lowercase().as_str()) && m.len() >= 2;
            if est_propre(mots[i]) {
                let mut j = i;
                while j < mots.len() && est_propre(mots[j]) {
                    j += 1;
                }
                let mut groupe: Vec<String> = mots[i..j].iter().map(|m| m.to_lowercase()).collect();
                // « Yemeni coffee » : un nom commun juste après un adjectif de nom propre.
                if let Some(suivant) = mots.get(j)
                    && groupe.len() == 1
                    && (groupe[0].ends_with("an") || groupe[0].ends_with("ese") || groupe[0].ends_with("ish") || groupe[0].ends_with('i'))
                    && suivant.len() >= 4
                    && !VIDES_EN.contains(&suivant.to_lowercase().as_str())
                {
                    groupe.push(suivant.to_lowercase());
                }
                if groupe.len() > meilleur.len() {
                    meilleur = groupe;
                }
                i = j;
            } else {
                i += 1;
            }
        }
    }
    if !meilleur.is_empty() {
        return meilleur;
    }
    let bas = tache.to_lowercase();
    for repere in [" about ", " on ", " of ", " for ", " regarding ", " sur ", " à propos de "] {
        if let Some(k) = bas.find(repere) {
            let groupe: Vec<&str> = bas[k + repere.len()..]
                .split(|c: char| !c.is_alphanumeric() && c != '\'' && c != '-')
                .filter(|m| !m.is_empty())
                .skip_while(|m| ["the", "a", "an", "my", "your", "their", "his", "her", "le", "la", "les", "un", "une"].contains(m))
                .take_while(|m| !["and", "in", "with", "for", "to", "that", "which", "who", "et", "dans", "avec", "pour"].contains(m))
                .take(4)
                .collect();
            if let Some(tete) = groupe.iter().rev().find(|m| m.len() >= 3 && !VIDES_EN.contains(m)) {
                return vec![tete.to_string()];
            }
        }
    }
    Vec::new()
}

/// À quel point la phrase reprend le cœur du sujet : 4 = un nom propre (ou le sujet nommé) et
/// un autre mot du cœur ; 3 = deux mots du cœur ; 2 = un nom propre ; 1 = un mot du cœur ; 0 = rien.
fn niveau_sujet(p: &str, obligatoires: &[String], nommes: &[String]) -> u8 {
    if obligatoires.is_empty() && nommes.is_empty() {
        return 4;
    }
    let mots = mots_du(p);
    let a = |o: &String| mots.iter().any(|m| m == o || (o.len() >= 4 && m.starts_with(o.as_str()) && m.len() <= o.len() + 3));
    let nomme = nommes.iter().any(a);
    let repris = obligatoires.iter().chain(nommes.iter().filter(|n| !obligatoires.contains(n))).filter(|o| a(o)).count();
    match (nomme, repris) {
        (true, r) if r >= 2 => 4,
        (_, r) if r >= 2 => 3,
        (true, _) => 2,
        (_, 1) => 1,
        _ => 0,
    }
}

fn compter_mots(s: &str) -> usize {
    s.split_whitespace().filter(|m| m.chars().any(char::is_alphanumeric)).count()
}

fn majuscule_initiale(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|x| x.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// Le texte assemblé et mis en forme ; `None` si le corpus n'est pas là ou si rien ne parle du sujet.
pub fn rediger(demande: &str) -> Option<String> {
    let c = lire_consignes(demande);
    let corpus = corpus(c.francais)?;
    let (mots_sujet, tache, obligatoires, principal) = sujet(demande);
    let g = genre(&tache);
    let interdits: Vec<String> = c.interdits.iter().map(|w| w.to_lowercase()).collect();
    let refus = |p: &str| {
        let m: Vec<String> = p.to_lowercase().split(|c: char| !c.is_alphanumeric()).map(String::from).collect();
        // Le sujet principal en entier (« prospect » et « park »), puis au moins un mot du cœur.
        let tout_le_sujet = !SUJET_PRINCIPAL_OBLIGATOIRE || principal.iter().all(|w| m.iter().any(|x| x == w || (w.len() >= 4 && x.starts_with(w.as_str()) && x.len() <= w.len() + 2)));
        interdits.iter().any(|w| m.contains(w)) || !tout_le_sujet || niveau_sujet(p, &obligatoires, &[]) == 0
    };
    // Combien de phrases : selon le genre, puis les consignes.
    let mut voulues = match g {
        Genre::Essai => 7,
        Genre::Poeme => 6,
        Genre::Lettre => 5,
        Genre::Liste => 5,
        Genre::Court => 2,
    };
    if let Some(n) = c.puces {
        voulues = n;
    }
    if let Some(n) = c.paragraphes.or(c.paragraphes_lignes) {
        voulues = voulues.max(n * 2);
    }
    if let Some((n, _)) = &c.sections {
        voulues = voulues.max(n * 2);
    }
    if let Some(n) = c.min_phrases {
        voulues = voulues.max(n + 1);
    }
    if let Some(n) = c.min_mots {
        voulues = voulues.max(n / 14 + 3);
    }
    if let Some(n) = c.max_phrases {
        voulues = voulues.min(n.saturating_sub(2).max(1));
    }
    // Chaque phrase reprend au moins un mot du cœur du sujet (refus) ; celles qui en reprennent
    // plusieurs passent d'abord (le cœur compte double dans `mots_sujet`). Essayé : des paliers
    // plus stricts (nom propre + autre mot d'abord) donnent moins de pertinence (68,9 contre 70,0).
    let mut mots_sujet = mots_sujet;
    for w in principal.iter().filter(|_| SUJET_PRINCIPAL_OBLIGATOIRE) {
        mots_sujet.insert(0, w.clone());
        mots_sujet.insert(0, w.clone());
    }
    // D'abord les phrases qui reprennent le sujet principal ET un autre mot de la demande
    // (« Japan » et « trip », « Kotlin » et « programming ») ; s'il en manque, le sujet seul.
    let autres: Vec<String> = obligatoires.iter().filter(|o| !principal.contains(o)).cloned().collect();
    let besoin = (voulues * 3).max(40);
    let mut phrases: Vec<String> = if !SUJET_PRINCIPAL_OBLIGATOIRE || principal.is_empty() || autres.is_empty() {
        Vec::new()
    } else {
        corpus.chercher(&mots_sujet, besoin.max(300), &|p: &str| refus(p) || niveau_sujet(p, &autres, &[]) == 0)
    };
    // Sans autre mot de la demande à reprendre, le sujet principal seul ; sinon, pas de repli :
    // une phrase qui n'a que le mot du sujet en a souvent un autre sens (Apple la pomme).
    if !SUJET_PRINCIPAL_OBLIGATOIRE || principal.is_empty() || autres.is_empty() {
        for p in corpus.chercher(&mots_sujet, if SUJET_PRINCIPAL_OBLIGATOIRE { besoin.max(300) } else { besoin }, &refus) {
            if !phrases.contains(&p) {
                phrases.push(p);
            }
        }
    }
    // Le sens lève l'ambiguïté des mots (« Kotlin » le langage, pas l'île ; « UCI » l'université,
    // pas l'Union cycliste) : seules restent les phrases dont le sens est proche de la tâche,
    // de la plus proche à la moins proche.
    if FILTRE_SENS && let Some(e) = encodeur_sens() {
        let premiere = tache.split_inclusive(['.', '?', '!', '\n']).find(|p| p.split_whitespace().count() >= 3).unwrap_or(&tache);
        let vt = e.sens(premiere);
        let mut notees: Vec<(f32, String)> = phrases.into_iter().map(|p| (cosinus(&vt, &e.sens(&p)), p)).filter(|(c, _)| *c >= SENS_MIN).collect();
        notees.sort_by(|a, b| b.0.total_cmp(&a.0));
        phrases = notees.into_iter().map(|(_, p)| p).collect();
    }
    if phrases.is_empty() {
        return None;
    }
    // La lettre imposée par « letter x at least / less than N » : les phrases qui en ont le plus
    // (ou le moins) d'abord.
    if let Some((l, au_moins, _)) = c.lettre {
        let compte = |p: &String| p.to_lowercase().matches(l).count();
        if au_moins {
            phrases.sort_by_key(|p| std::cmp::Reverse(compte(p)));
        } else {
            phrases.sort_by_key(compte);
        }
    }
    // Les mots imposés : une phrase du corpus qui les contient, sinon une phrase simple.
    let mut ajouts: Vec<String> = Vec::new();
    for w in c.imposes.iter().chain(c.frequences.iter().filter(|f| f.1).map(|f| &f.0)) {
        let besoin = c.frequences.iter().find(|f| f.0 == *w && f.1).map_or(1, |f| f.2);
        let trouvees = corpus.chercher(&[w.to_lowercase()], besoin, &refus);
        let trouvees: Vec<String> = trouvees.into_iter().filter(|p| p.to_lowercase().contains(&w.to_lowercase())).collect();
        let manque = besoin.saturating_sub(trouvees.len());
        ajouts.extend(trouvees);
        for _ in 0..manque {
            ajouts.push(if c.francais { format!("Il faut aussi parler de {w}.") } else { format!("It is also worth mentioning {w}.") });
        }
    }
    let mut n = voulues;
    let mut tours = 0;
    let mut meilleur: Option<String> = None;
    loop {
        tours += 1;
        let mut choisies: Vec<String> = phrases.iter().take(n).cloned().collect();
        // Moins d'occurrences d'un mot qu'un plafond : on retire les phrases en trop.
        for (w, au_moins, k) in &c.frequences {
            if !*au_moins {
                let mut vus = 0;
                choisies.retain(|p| {
                    let x = p.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|m| m == &w.to_lowercase()).count();
                    vus += x;
                    vus < *k
                });
            }
        }
        for a in ajouts.iter().filter(|a| !a.starts_with('\u{2063}')) {
            if !choisies.contains(a) {
                choisies.insert(choisies.len().min(1), a.clone());
            }
        }
        let texte = assembler(&c, g, &mots_sujet, &choisies, &phrases);
        let mots = compter_mots(&texte);
        let lettres = c.lettre.map(|(l, _, _)| texte.to_lowercase().matches(l).count());
        // Trop long : une phrase de moins ; trop court : une de plus.
        let trop_long = c.max_mots.is_some_and(|m| mots >= m) || c.max_phrases.is_some_and(|m| nb_phrases(&texte) >= m) || c.lettre.is_some_and(|(_, au_moins, k)| !au_moins && lettres.unwrap_or(0) >= k);
        let trop_court = c.min_mots.is_some_and(|m| mots < m) || c.min_phrases.is_some_and(|m| nb_phrases(&texte) < m) || c.lettre.is_some_and(|(_, au_moins, k)| au_moins && lettres.unwrap_or(0) < k);
        // Des consignes qui se contredisent (assez long, mais peu d'une lettre) : on s'arrête.
        if tours > 80 || (trop_long && trop_court) {
            return Some(meilleur.unwrap_or(texte));
        }
        if !trop_long {
            meilleur = Some(texte.clone());
        }
        if trop_long && n > 1 && c.puces.is_none() {
            n -= 1;
            continue;
        }
        if trop_court && n < phrases.len() && c.puces.is_none() && n < 400 {
            let manque = c.min_mots.map_or(1, |m| m.saturating_sub(mots) / 20).max(1);
            n = (n + manque).min(phrases.len());
            continue;
        }
        // Une lettre rare (« z au moins 6 fois ») : de vraies phrases qui en contiennent beaucoup.
        if trop_court && c.lettre.is_some_and(|(_, au_moins, k)| au_moins && lettres.unwrap_or(0) < k) && !ajouts.iter().any(|a| a.starts_with('\u{2063}')) {
            let (l, _, k) = c.lettre.unwrap();
            let manque = k.saturating_sub(lettres.unwrap_or(0));
            let mut total = 0;
            for p in corpus.riches_en(l, 20, &refus) {
                if total >= manque {
                    break;
                }
                total += p.to_lowercase().matches(l).count();
                ajouts.push(p);
            }
            ajouts.push("\u{2063}".into());
            continue;
        }
        if trop_court && n >= phrases.len() && phrases.len() < 600 {
            // Plus de phrases sur le sujet : d'autres, plus larges.
            let mut plus = corpus.chercher(&mots_sujet.iter().take(2).cloned().collect::<Vec<_>>(), phrases.len() + 60, &refus);
            plus.retain(|p| !phrases.contains(p));
            if plus.is_empty() {
                return Some(texte);
            }
            phrases.extend(plus);
            continue;
        }
        return Some(texte);
    }
}

fn nb_phrases(s: &str) -> usize {
    s.split(['.', '!', '?']).filter(|p| p.trim().chars().any(char::is_alphanumeric)).count()
}

/// Met les phrases en forme : genre, structure, puis consignes de forme.
fn assembler(c: &Consignes, g: Genre, sujet: &[String], choisies: &[String], reserve: &[String]) -> String {
    let fr = c.francais;
    let mut uniques: Vec<&String> = Vec::new();
    for m in sujet {
        if !uniques.contains(&m) {
            uniques.push(m);
        }
    }
    let titre_texte = majuscule_initiale(&uniques.iter().take(4).map(|m| m.as_str()).collect::<Vec<_>>().join(" "));
    let mut lignes: Vec<String> = choisies.to_vec();
    // Les puces : exactement N lignes.
    let corps = if let Some(n) = c.puces {
        let mut l = lignes.clone();
        let mut k = 0;
        while l.len() < n && k < reserve.len() {
            if !l.contains(&reserve[k]) {
                l.push(reserve[k].clone());
            }
            k += 1;
        }
        l.truncate(n);
        let marque = if c.surlignees.is_some() { "-" } else { "*" };
        l.iter().map(|p| format!("{marque} {p}")).collect::<Vec<_>>().join("\n")
    } else if let Some((n, mot)) = &c.sections {
        let par = (lignes.len() / n.max(&1)).max(1);
        (0..*n).map(|i| format!("{mot} {}\n{}", i + 1, lignes.iter().skip(i * par).take(par).cloned().collect::<Vec<_>>().join(" "))).collect::<Vec<_>>().join("\n\n")
    } else if let Some(n) = c.paragraphes.or(c.paragraphes_lignes) {
        let sep = if c.paragraphes.is_some() { "\n\n***\n\n" } else { "\n\n" };
        let par = (lignes.len() / n.max(1)).max(1);
        let mut paras: Vec<String> = (0..n).map(|i| {
            let morceau: Vec<String> = if i + 1 == n { lignes.iter().skip(i * par).cloned().collect() } else { lignes.iter().skip(i * par).take(par).cloned().collect() };
            morceau.join(" ")
        }).collect();
        for p in paras.iter_mut() {
            if p.trim().is_empty() {
                *p = reserve.iter().find(|r| !lignes.contains(r)).cloned().unwrap_or_else(|| "...".into());
            }
        }
        if let Some((k, mot)) = &c.premier_mot
            && let Some(p) = paras.get_mut(k.saturating_sub(1))
        {
            *p = format!("{} {}", majuscule_initiale(mot), p.chars().next().map(|x| x.to_lowercase().collect::<String>()).unwrap_or_default() + &p.chars().skip(1).collect::<String>());
        }
        paras.join(sep)
    } else {
        match g {
            Genre::Poeme => {
                // Des vers : chaque phrase coupée aux virgules ; des strophes de quatre vers.
                let vers: Vec<String> = lignes.iter().flat_map(|p| p.split(", ").flat_map(|v| v.split("; ")).map(|v| v.trim().to_string()).filter(|v| !v.is_empty()).collect::<Vec<_>>()).collect();
                vers.chunks(4).map(|s| s.join("\n")).collect::<Vec<_>>().join("\n\n")
            }
            Genre::Liste => lignes.iter().map(|p| format!("* {p}")).collect::<Vec<_>>().join("\n"),
            Genre::Essai if lignes.len() > 4 => lignes.chunks(3).map(|s| s.join(" ")).collect::<Vec<_>>().join("\n\n"),
            _ => lignes.join(" "),
        }
    };
    lignes.clear();
    let mut t = corps;
    if g == Genre::Lettre && c.puces.is_none() {
        t = if fr { format!("Madame, Monsieur [nom],\n\n{t}\n\nCordialement,\n[Votre nom]") } else { format!("Dear [name],\n\n{t}\n\nSincerely,\n[Your name]") };
    }
    if let Some(n) = c.surlignees {
        // *une phrase* surlignée, sur une seule ligne, N fois.
        let mut faites = 0;
        let mut r = Vec::new();
        for ligne in t.lines() {
            if faites < n && ligne.split_whitespace().count() > 3 && !ligne.starts_with(['*', '-']) && !ligne.starts_with("***") {
                r.push(format!("*{}*", ligne.trim()));
                faites += 1;
            } else {
                r.push(ligne.to_string());
            }
        }
        t = r.join("\n");
        while faites < n {
            t.push_str(&format!("\n*{}*", if fr { "Point important" } else { "Key point" }));
            faites += 1;
        }
    }
    if let Some(n) = c.placeholders {
        let deja = t.matches('[').count();
        let cases = ["[name]", "[address]", "[date]", "[place]", "[phone number]", "[email]", "[company]", "[city]", "[time]", "[amount]"];
        if deja < n {
            let manque: Vec<&str> = cases.iter().filter(|x| !t.contains(*x)).take(n - deja).copied().collect();
            t.push_str(&if fr { format!("\n\nPour plus d'informations : {}.", manque.join(" ")) } else { format!("\n\nFor more details see {}.", manque.join(" ")) });
        }
    }
    if c.titre {
        t = format!("<<{titre_texte}>>\n\n{t}");
    }
    if let Some(m) = &c.ps {
        t.push_str(&if fr { format!("\n\n{m} Merci de votre lecture.") } else { format!("\n\n{m} Thank you for reading.") });
    }
    if let Some(f) = &c.fin {
        t = format!("{}\n\n{f}", t.trim_end());
    }
    if c.deux_reponses {
        let autre: Vec<String> = reserve.iter().rev().take(choisies.len().clamp(2, 6)).cloned().collect();
        let mut seconde = autre.join(" ");
        if let Some(f) = &c.fin {
            seconde = format!("{seconde}\n\n{f}");
        }
        t = format!("{t}\n******\n{seconde}");
    }
    if let Some(r) = &c.repeter {
        t = format!("{r}\n\n{t}");
    }
    if let Some((au_moins, n)) = c.mots_majuscules {
        t = mots_en_capitales(&t, au_moins, n);
    }
    if c.minuscules {
        t = t.to_lowercase();
    }
    if c.majuscules {
        t = t.to_uppercase();
    }
    if c.sans_virgule {
        t = t.replace(", ", " ").replace(',', "");
    }
    if c.json {
        let cle = if c.sans_virgule { "text" } else { "text" };
        t = serde_json::json!({ cle: t }).to_string();
        if c.sans_virgule {
            t = t.replace(',', "");
        }
    }
    if c.guillemets {
        t = format!("\"{}\"", t.replace('"', "'"));
    }
    t
}

/// Au moins (ou moins de) N mots en capitales.
fn mots_en_capitales(t: &str, au_moins: bool, n: usize) -> String {
    let est_capitale = |m: &str| m.len() > 1 && m.chars().all(|c| !c.is_alphabetic() || c.is_uppercase()) && m.chars().any(char::is_alphabetic);
    let mut mots: Vec<String> = t.split(' ').map(String::from).collect();
    let mut compte = mots.iter().filter(|m| est_capitale(m)).count();
    if au_moins {
        for m in mots.iter_mut() {
            if compte >= n {
                break;
            }
            if m.chars().filter(|c| c.is_alphabetic()).count() >= 4 && !est_capitale(m) && !m.contains('\n') {
                *m = m.to_uppercase();
                compte += 1;
            }
        }
    } else {
        for m in mots.iter_mut() {
            if compte < n {
                break;
            }
            if est_capitale(m) {
                *m = majuscule_initiale(&m.to_lowercase());
                compte -= 1;
            }
        }
    }
    mots.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accents_sans_plantage() {
        let _ = lire_consignes("Écris un essai sur le café et l'İstanbul d'aujourd'hui, en moins de 100 mots. Termine par « Merci ».");
        let _ = rediger("Write an essay about café culture in İstanbul. Answer with at least 50 words.");
    }

    #[test]
    fn lit_les_consignes() {
        let c = lire_consignes("Write an essay about volcanoes. Answer with at least 300 words. Do not use any commas. Your answer must contain a title, wrapped in double angular brackets, such as <<poem of joy>>. In your response, the letter q should appear at least 5 times. Finish your response with this exact phrase Is there anything else I can help with?. No other words should follow this phrase.");
        assert_eq!(c.min_mots, Some(300));
        assert!(c.sans_virgule && c.titre);
        assert_eq!(c.lettre, Some(('q', true, 5)));
        assert_eq!(c.fin.as_deref(), Some("Is there anything else I can help with?"));
        let c = lire_consignes("Write a poem about the sea. There should be 3 paragraphs. Paragraphs are separated with the markdown divider: ***. Your answer must contain exactly 4 bullet points. Include keywords \"wave\", \"salt\" in the response.");
        assert_eq!(c.paragraphes, Some(3));
        assert_eq!(c.puces, Some(4));
        assert_eq!(c.imposes, vec!["wave".to_string(), "salt".to_string()]);
    }

    #[test]
    fn trouve_le_sujet_principal() {
        assert_eq!(sujet_principal("Write an essay about the history of Prospect Park in Brooklyn"), vec!["prospect", "park"]);
        assert_eq!(sujet_principal("I am planning a trip to Japan, and I would like an itinerary"), vec!["japan"]);
        assert_eq!(sujet_principal("Write an outline for a paper on the history of Yemeni coffee"), vec!["yemeni", "coffee"]);
        assert_eq!(sujet_principal("Write a poem about the beauty of autumn leaves"), vec!["leaves"]);
    }

    #[test]
    fn compte_les_capitales() {
        let t = mots_en_capitales("the quick brown foxes jumped over the lazy dogs", true, 3);
        assert_eq!(t.split(' ').filter(|m| m.len() > 1 && m.chars().all(|c| c.is_uppercase())).count(), 3);
    }
}

