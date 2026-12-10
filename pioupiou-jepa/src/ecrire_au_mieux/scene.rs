// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Écrivain de scène (08/12, Tony : « Oui, les deux ») : une courte fiction (« Pour mon roman, écris deux phrases où… »,
//! « For my thriller novel, write a dialogue in which… »), écrite **avec les éléments de la demande**, jamais du remplissage.
//!
//! 1. La demande est lue : préfixe de fiction ôté, nombre de phrases ou de répliques, dialogue ou récit, et surtout
//!    la scène demandée (« où … », « comment … », « in which … ») avec son personnage principal.
//! 2. Un classeur appris (`poids/ecrivain_scene.bin`, appris sur le Mac par `examples/apprendre_scenes.rs` à partir des
//!    scènes écrites à la main de `modeles/scenes.tsv`, jamais d'une question d'un banc) reconnaît la famille de la
//!    scène : enquête, vol, médecine légale, piratage, romance, aventure…
//! 3. Les phrases de cette famille les plus proches de la demande donnent les détails concrets (caméra, foule,
//!    rigidité, mots de passe en clair…), mises au nom du personnage ; la dernière phrase est la scène demandée.
//!
//! Interrupteur : `SCENE_ACTIVE` ; `PIOUPIOU_SANS_SCENE=1` le coupe pour mesurer.

use super::{jetons, lire_consignes, mot_nu, nu, VERBES};
use std::sync::atomic::{AtomicBool, Ordering};

/// Allumé ; `PIOUPIOU_SANS_SCENE=1` le coupe.
pub static SCENE_ACTIVE: AtomicBool = AtomicBool::new(true);

static SCENES: crate::coffre::Texte = crate::chiffre_texte!("modeles/scenes.tsv");
static POIDS: crate::coffre::Octets = crate::chiffre_octets!("poids/ecrivain_scene.bin");

fn active() -> bool {
    SCENE_ACTIVE.load(Ordering::Relaxed) && std::env::var_os("PIOUPIOU_SANS_SCENE").is_none()
}

// ------------------------------------------------------------------------------------------------ corpus

/// Une ligne du corpus de scènes.
#[derive(Clone, Debug)]
pub struct Ligne {
    pub famille: String,
    pub en: bool,
    /// D (demande), P (phrase de récit), R (réplique du personnage), Q (question de l'autre), V (vocabulaire).
    pub sorte: char,
    pub texte: String,
}

pub fn lire_corpus(t: &str) -> Vec<Ligne> {
    t.lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .filter_map(|l| {
            let c: Vec<&str> = l.split('\t').collect();
            (c.len() == 4).then(|| Ligne { famille: c[0].into(), en: c[1] == "en", sorte: c[2].chars().next().unwrap_or('?'), texte: c[3].into() })
        })
        .collect()
}

fn corpus() -> &'static [Ligne] {
    static C: std::sync::OnceLock<Vec<Ligne>> = std::sync::OnceLock::new();
    C.get_or_init(|| lire_corpus(&SCENES))
}

// ------------------------------------------------------------------------------------------------ classeur appris

pub const DIM: usize = 16384;

const VIDES: &[&str] = &[
    "le", "la", "les", "un", "une", "des", "de", "du", "et", "a", "au", "aux", "en", "dans", "sur", "pour", "par", "que", "qui", "ou", "son", "sa", "ses", "il", "elle", "se", "ne", "pas",
    "the", "an", "of", "and", "to", "in", "on", "for", "by", "that", "who", "where", "which", "his", "her", "their", "is", "was", "it", "with", "at", "from",
    "ecris", "ecrire", "write", "raconte", "decris", "describe", "tell", "phrases", "phrase", "sentences", "sentence", "deux", "trois", "two", "three", "pour", "mon", "ma", "my", "roman", "novel",
    "nouvelle", "story", "scene", "histoire", "a",
];

fn hacher(s: &str) -> usize {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    (h % DIM as u64) as usize
}

/// Racine grossière : les fins de mot qui varient (pluriel, féminin, conjugaison).
fn racine(m: &str) -> String {
    let c: Vec<char> = m.chars().collect();
    let n = c.len().min(6);
    c[..n].iter().collect()
}

/// Les traits d'un texte : racines des mots pleins et paires de racines voisines.
pub fn traits(texte: &str) -> Vec<usize> {
    let mots: Vec<String> = jetons(&texte.replace("{A}", " ").replace("{P}", " ").replace("{e}", ""))
        .into_iter()
        .filter(|m| m.chars().count() > 2 && !VIDES.contains(&m.as_str()) && !m.chars().all(|c| c.is_ascii_digit()))
        .map(|m| racine(&m))
        .collect();
    let mut t: Vec<usize> = mots.iter().map(|m| hacher(m)).collect();
    t.extend(mots.windows(2).map(|w| hacher(&format!("{} {}", w[0], w[1]))));
    t.sort_unstable();
    t.dedup();
    t
}

/// Un classeur linéaire (une couche, softmax) sur les traits hachés.
pub struct Classeur {
    pub familles: Vec<String>,
    pub w: Vec<f32>,
    pub b: Vec<f32>,
}

impl Classeur {
    pub fn probabilites(&self, t: &[usize]) -> Vec<f32> {
        let mut z: Vec<f32> = (0..self.familles.len()).map(|k| self.b[k] + t.iter().map(|&i| self.w[k * DIM + i]).sum::<f32>()).collect();
        let m = z.iter().cloned().fold(f32::MIN, f32::max);
        let s: f32 = z.iter_mut().map(|x| { *x = (*x - m).exp(); *x }).sum();
        z.iter_mut().for_each(|x| *x /= s);
        z
    }

    /// Descente de gradient (entropie croisée), exemples dans l'ordre donné, pas décroissant.
    pub fn apprendre(familles: Vec<String>, exemples: &[(Vec<usize>, usize)], epoques: usize) -> Classeur {
        let k = familles.len();
        let mut c = Classeur { familles, w: vec![0.0; k * DIM], b: vec![0.0; k] };
        for e in 0..epoques {
            let pas = 0.2 / (1.0 + e as f32 * 0.05);
            for (t, y) in exemples {
                let p = c.probabilites(t);
                for j in 0..k {
                    let g = p[j] - if j == *y { 1.0 } else { 0.0 };
                    c.b[j] -= pas * g * 0.1;
                    for &i in t {
                        c.w[j * DIM + i] -= pas * g;
                    }
                }
            }
            // Un peu d'oubli : des poids plus calmes.
            c.w.iter_mut().for_each(|x| *x *= 0.999);
        }
        c
    }

    pub fn en_octets(&self) -> Vec<u8> {
        let mut o = b"ESC1".to_vec();
        o.extend((self.familles.len() as u32).to_le_bytes());
        o.extend((DIM as u32).to_le_bytes());
        for f in &self.familles {
            o.extend((f.len() as u16).to_le_bytes());
            o.extend(f.as_bytes());
        }
        for x in self.w.iter().chain(&self.b) {
            o.extend(x.to_le_bytes());
        }
        o
    }

    pub fn depuis_octets(o: &[u8]) -> Option<Classeur> {
        if o.len() < 12 || &o[..4] != b"ESC1" {
            return None;
        }
        let u32_a = |i: usize| o.get(i..i + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]) as usize);
        let (k, dim) = (u32_a(4)?, u32_a(8)?);
        if dim != DIM {
            return None;
        }
        let mut i = 12;
        let mut familles = Vec::with_capacity(k);
        for _ in 0..k {
            let n = u16::from_le_bytes([*o.get(i)?, *o.get(i + 1)?]) as usize;
            familles.push(String::from_utf8(o.get(i + 2..i + 2 + n)?.to_vec()).ok()?);
            i += 2 + n;
        }
        let f: Vec<f32> = o.get(i..)?.chunks_exact(4).map(|x| f32::from_le_bytes([x[0], x[1], x[2], x[3]])).collect();
        (f.len() == k * DIM + k).then(|| Classeur { familles, w: f[..k * DIM].to_vec(), b: f[k * DIM..].to_vec() })
    }
}

fn classeur() -> Option<&'static Classeur> {
    static C: std::sync::OnceLock<Option<Classeur>> = std::sync::OnceLock::new();
    C.get_or_init(|| Classeur::depuis_octets(&POIDS)).as_ref()
}

/// Les exemples d'apprentissage tirés du corpus : chaque demande, chaque phrase et chaque réplique, avec sa famille.
pub fn exemples(lignes: &[Ligne]) -> (Vec<String>, Vec<(Vec<usize>, usize)>) {
    let mut familles: Vec<String> = Vec::new();
    for l in lignes {
        if !familles.contains(&l.famille) {
            familles.push(l.famille.clone());
        }
    }
    let mut ex: Vec<(Vec<usize>, usize)> = Vec::new();
    for l in lignes {
        let k = familles.iter().position(|f| *f == l.famille).unwrap();
        ex.push((traits(&l.texte), k));
        // Le vocabulaire : chaque mot seul est aussi un exemple.
        if l.sorte == 'V' {
            ex.extend(l.texte.split_whitespace().map(traits).filter(|t| !t.is_empty()).map(|t| (t, k)));
        }
    }
    (familles, ex)
}

// ------------------------------------------------------------------------------------------------ lecture de la demande

const MOTS_SCENE: &[&str] = &[
    "histoire", "conte", "recit", "nouvelle", "scene", "dialogue", "fable", "story", "tale", "scene", "dialogue", "fable", "anecdote", "conversation",
];

/// Une fiction annoncée en tête (« Pour mon roman, », « For my thriller novel, ») : ce qui suit la virgule.
fn apres_prefixe(d: &str) -> &str {
    let t = d.trim_start();
    if let Some(v) = t.find(',') {
        let tete = nu(&t[..v]);
        let premier = tete.split_whitespace().next().unwrap_or("");
        const OEUVRES: &[&str] = &[
            "roman", "nouvelle", "polar", "thriller", "histoire", "conte", "recit", "scenario", "piece", "bd", "bande", "serie", "film", "livre", "fiction", "saga", "feuilleton",
            "novel", "story", "screenplay", "script", "play", "book", "comic", "movie", "tale", "novella", "series", "mystery",
        ];
        if matches!(premier, "pour" | "dans" | "for" | "in") && tete.split_whitespace().count() <= 7 && (crate::prudence::fiction_annoncee(&t[..v]) || jetons(&t[..v]).iter().any(|m| OEUVRES.contains(&m.as_str()))) {
            return t[v + 1..].trim_start();
        }
    }
    t
}

/// Une demande de scène que cet écrivain sait prendre.
pub fn est_scene(demande: &str) -> bool {
    if !active() || demande.contains('\n') || demande.split_whitespace().count() > 70 {
        return false;
    }
    let reste = apres_prefixe(demande);
    let Some(v) = reste.split_whitespace().next().map(mot_nu) else { return false };
    if !VERBES.contains(&v.as_str()) {
        return false;
    }
    let tete: Vec<String> = jetons(reste).into_iter().take(9).collect();
    let fiction = reste.len() < demande.trim_start().len() || tete.iter().any(|m| MOTS_SCENE.contains(&m.as_str()));
    fiction && lire(demande).is_some()
}

/// Ce que la demande dit de la scène.
#[derive(Debug, Clone)]
struct Demande {
    en: bool,
    phrases: Option<usize>,
    repliques: Option<usize>,
    dialogue: bool,
    /// La scène elle-même, en une proposition (« l'inspectrice découvre que le coupable a menti »).
    scene: String,
    /// Le nombre de mots du sujet, quand la demande le marque (« une petite fille qui apprivoise… » → 3).
    sujet: Option<usize>,
}

const NOMBRES: &[(&str, usize)] = &[
    ("une", 1), ("un", 1), ("one", 1), ("deux", 2), ("two", 2), ("trois", 3), ("three", 3), ("quatre", 4), ("four", 4), ("cinq", 5), ("five", 5), ("six", 6), ("sept", 7), ("seven", 7),
    ("huit", 8), ("eight", 8),
];

fn lire_nombre(m: &str) -> Option<usize> {
    m.parse::<usize>().ok().filter(|&n| n > 0 && n < 30).or_else(|| NOMBRES.iter().find(|(x, _)| *x == m).map(|(_, n)| *n))
}

fn lire(demande: &str) -> Option<Demande> {
    let en = crate::outils::anglais(demande) || super::anglais_simple(demande);
    let reste = apres_prefixe(demande);
    let t = jetons(reste);
    let repliques = t.windows(2).find_map(|w| {
        matches!(w[1].as_str(), "repliques" | "replique" | "lines" | "exchanges" | "echanges" | "tirades" | "replies").then(|| lire_nombre(&w[0])).flatten()
    });
    // « échange » seul est souvent un verbe de la scène (« un faussaire échange un tableau ») : pas un dialogue.
    let dialogue = repliques.is_some() || t.iter().take(10).any(|m| matches!(m.as_str(), "dialogue" | "conversation" | "repliques" | "dialog"));
    let c = lire_consignes(reste);
    // Des mots interdits ou imposés : le rédacteur général les respecte, pas cet écrivain.
    if !c.interdits.is_empty() || !c.imposes.is_empty() || reste.trim_end().ends_with(':') {
        return None;
    }
    let phrases = c.phrases;
    // La scène : après « où », « comment », « in which »… (la plus tôt), sinon après « sur » / « about ».
    let bas = reste.to_lowercase();
    const MARQUES: &[&str] = &[
        " où ", " dans laquelle ", " dans lesquelles ", " dans lequel ", " dans lesquels ", " comment ", " qui raconte que ", " qui montre que ", " pendant lequel ", " pendant laquelle ",
        " in which ", " where ", " how ", " showing that ", " showing how ", " during which ", " when ", " lorsque ", " quand ",
    ];
    const SUJETS: &[&str] = &[" sur ", " about ", " avec ", " featuring ", " of "];
    let trouver = |ms: &[&str]| ms.iter().filter_map(|m| bas.find(m).map(|i| (i, m.len()))).min();
    let (i, l) = trouver(MARQUES).or_else(|| trouver(SUJETS))?;
    // La première phrase seulement : la suite (« Do not use… ») n'est pas la scène.
    let apres = &reste[i + l..];
    let apres = apres.find(". ").map_or(apres, |k| &apres[..k]);
    let mut scene = apres.trim().trim_end_matches(['.', '!', ' ']).to_string();
    // « un chat qui vole une saucisse » → « un chat vole une saucisse » : le sujet est ce qui précède « qui ».
    let mut sujet = None;
    for (q, par) in [(" qui ", " "), (" who ", " "), (" that ", " ")] {
        if let Some(p) = scene.find(q) && scene[..p].split_whitespace().count() <= 4 && !scene[..p].contains(" que ") {
            sujet = Some(scene[..p].split_whitespace().count());
            scene = format!("{}{}{}", &scene[..p], par, &scene[p + q.len()..]);
            break;
        }
    }
    (scene.split_whitespace().count() >= 3).then_some(Demande { en, phrases, repliques, dialogue, scene, sujet })
}

// ------------------------------------------------------------------------------------------------ le personnage

const VERBES_FR: &[&str] = &[
    "est", "a", "va", "fait", "dit", "voit", "prend", "comprend", "decouvre", "apprend", "remarque", "explique", "vole", "derobe", "subtilise", "entre", "sort", "trouve", "cherche", "perd",
    "gagne", "arrive", "part", "rentre", "revient", "court", "poursuit", "fuit", "attend", "regarde", "entend", "sent", "sait", "croit", "pense", "realise", "demasque", "prouve", "montre",
    "annonce", "revele", "avoue", "raconte", "affirme", "ment", "tue", "meurt", "rencontre", "retrouve", "quitte", "ouvre", "ferme", "cache", "glisse", "tombe", "saute", "monte", "descend",
    "ecrit", "lit", "appelle", "demande", "repond", "essaie", "essaye", "tente", "reussit", "echoue", "devient", "reste", "laisse", "mange", "boit", "dort", "interroge", "piege", "compare",
    "examine", "observe", "apercoit", "surprend", "confronte", "chipe", "cambriole", "pirate", "infiltre", "sauve", "aide", "protege", "affronte", "combat", "reve", "doit", "peut", "veut",
    "refuse", "accepte", "oublie", "ne", "n", "se", "s", "lui", "leur", "y", "en", "sont", "ont", "vont", "font", "comprennent", "decouvrent", "se", "detecte", "repere", "identifie", "fouille",
    "suit", "traverse", "parle", "annoncent", "joue", "chante", "danse", "pleure", "rit", "crie", "murmure", "hesite", "decide", "embrasse", "avouent", "deviennent", "nage", "vit", "conduit",
    "enquete", "analyse", "deduit", "devine", "repare", "echange", "apprivoise", "forge", "vend", "achete", "construit", "envoie", "recoit", "atterrit", "se souvient", "oublie", "remplace", "decroche", "rate", "manque", "retrouvent", "reveille", "trompe", "reussissent", "tient", "garde", "met", "pose", "lance", "attrape", "soigne", "opere", "gagnent", "perdent",
];
const VERBES_EN: &[&str] = &[
    "is", "has", "does", "says", "sees", "takes", "realises", "realizes", "discovers", "learns", "notices", "explains", "steals", "lifts", "enters", "finds", "searches", "loses", "wins", "arrives",
    "leaves", "returns", "runs", "chases", "flees", "waits", "watches", "hears", "feels", "knows", "thinks", "unmasks", "proves", "shows", "announces", "reveals", "admits", "tells", "lies",
    "kills", "dies", "meets", "opens", "hides", "slips", "falls", "jumps", "climbs", "writes", "reads", "calls", "asks", "answers", "tries", "manages", "fails", "becomes", "stays", "breaks",
    "hacks", "saves", "helps", "faces", "fights", "figures", "works", "catches", "spots", "uncovers", "understands", "confronts", "are", "have", "was", "were", "can", "must", "will", "cannot",
    "doesn't", "gets", "goes", "comes", "makes", "looks", "sneaks", "picks", "grabs", "wakes", "kisses", "confesses", "detects", "identifies", "searches", "follows", "crosses", "talks",
    "decides", "drives", "investigates", "analyses", "analyzes", "deduces", "guesses", "tricks", "keeps", "puts", "throws", "treats", "operates", "find", "realise", "realize", "discover",
    "steal", "meet", "fall", "try", "learn", "get", "go", "escape", "escapes", "solves", "solve", "uses", "use", "rescues", "rescue", "races", "sneak", "cracks", "crack", "argue", "argues", "repairs", "fixes", "swaps", "tames", "forges", "sells", "buys", "builds", "loses", "plays", "sings", "cries", "waits", "brings", "sends", "receives", "lands", "arrives", "wonders", "remembers", "forgets", "refuses",
];

const DET_FR: &[&str] = &["le", "la", "les", "l", "un", "une", "des", "mon", "ma", "mes", "son", "sa", "ses", "ce", "cet", "cette", "notre", "votre", "leur", "ton", "ta"];
const DET_EN: &[&str] = &["a", "an", "the", "my", "his", "her", "their", "our", "your", "this", "that", "one"];
const FEMININS: &[&str] = &["trice", "euse", "esse", "ienne", "enne", "iere", "ere", "ine", "ante", "ente", "agente", "femme", "fille", "soeur", "mere", "tante", "reine", "princesse"];

/// Le personnage principal : son groupe (défini), son pronom, féminin ou non, et la longueur du sujet dans la scène.
#[derive(Debug, Clone)]
struct Personnage {
    nom: String,
    pronom: &'static str,
    feminin: bool,
    /// Nombre de mots du sujet dans la scène.
    longueur: usize,
}

fn feminin_de(det: &str, nom: &str) -> bool {
    match det {
        "la" | "une" | "ma" | "sa" | "ta" | "cette" => true,
        "le" | "un" | "mon" | "son" | "ton" | "ce" | "cet" => false,
        _ => FEMININS.iter().any(|f| nom.ends_with(f)),
    }
}

fn est_verbe(m: &str, en: bool) -> bool {
    let n = mot_nu(m);
    let n = n.as_str();
    if en { VERBES_EN.contains(&n) } else { VERBES_FR.contains(&n) || m.to_lowercase().starts_with("n'") || m.to_lowercase().starts_with("s'") }
}

fn personnage(scene: &str, en: bool, sujet: Option<usize>) -> Option<Personnage> {
    let w: Vec<&str> = scene.split_whitespace().collect();
    // Le sujet : marqué par « qui » dans la demande, sinon jusqu'au premier verbe (au plus 5 mots).
    let fin = sujet.filter(|&s| s >= 1 && s < w.len()).or_else(|| (1..w.len().min(6)).find(|&i| est_verbe(w[i], en))).unwrap_or(0);
    // Plusieurs personnages sans prénom (« les deux frères », « two brothers ») : les phrases de détail, au singulier, ne vont pas.
    if w.first().is_some_and(|m| matches!(nu(m).as_str(), "les" | "des" | "deux" | "trois" | "two" | "three" | "both" | "some" | "several" | "plusieurs")) {
        return None;
    }
    let premier = w.first()?;
    let p_bas = premier.to_lowercase();
    let (det, reste_det) = if let Some(r) = p_bas.strip_prefix("l'").or_else(|| p_bas.strip_prefix("l’")) { ("l", r.to_string()) } else { (p_bas.as_str(), String::new()) };
    let det = det.to_string();
    let nom_propre = premier.chars().next().is_some_and(char::is_uppercase) && !(if en { DET_EN } else { DET_FR }).contains(&nu(&det).as_str());
    if fin == 0 && !nom_propre && !(if en { DET_EN } else { DET_FR }).contains(&nu(&det).as_str()) {
        return None;
    }
    let longueur = if fin > 0 { fin } else if det == "l" { 1 } else { 2.min(w.len()) };
    let mut mots: Vec<String> = w[..longueur].iter().map(|s| s.to_string()).collect();
    // « Léa et Hugo » : le premier seulement porte les phrases de détail.
    if let Some(k) = mots.iter().position(|m| m == "et" || m == "and") {
        mots.truncate(k.max(1));
    }
    // « a hacker character », « le personnage du pirate » : le métier seulement.
    mots.retain(|m| !matches!(m.to_lowercase().as_str(), "character" | "personnage"));
    let nom_bas = nu(&mots.join(" "));
    let feminin = if en { false } else if nom_propre { nom_bas.ends_with('a') || nom_bas.ends_with("ie") || nom_bas.ends_with("ine") || nom_bas.ends_with("elle") } else { feminin_de(&nu(&det), &nu(if reste_det.is_empty() { mots.get(1).map(String::as_str).unwrap_or("") } else { &reste_det })) };
    // Défini : « un pickpocket » → « le pickpocket », « a hacker » → « the hacker ».
    if !nom_propre {
        let premier_bas = mots[0].to_lowercase();
        let suivant_voyelle = mots.get(1).and_then(|m| nu(m).chars().next()).is_some_and(|c| "aeiouyh".contains(c));
        let nouveau = if en {
            match premier_bas.as_str() { "a" | "an" | "one" => Some("the"), _ => None }
        } else {
            match premier_bas.as_str() {
                "un" if suivant_voyelle => Some("l'"),
                "une" if suivant_voyelle => Some("l'"),
                "un" => Some("le"),
                "une" => Some("la"),
                "des" => Some("les"),
                _ => None,
            }
        };
        if let Some(n) = nouveau {
            if n == "l'" {
                let suite = mots.remove(1);
                mots[0] = format!("l'{suite}");
            } else {
                mots[0] = n.to_string();
            }
        } else if nu(&mots[0]) == "le" || nu(&mots[0]) == "la" || nu(&mots[0]) == "the" {
            mots[0] = mots[0].to_lowercase();
        }
    }
    let pluriel = !en && matches!(nu(&det).as_str(), "les" | "des" | "mes" | "ses" | "nos" | "vos" | "leurs");
    let pronom = match (en, feminin, pluriel) {
        (true, _, _) => "",
        (false, true, true) => "elles",
        (false, false, true) => "ils",
        (false, true, false) => "elle",
        (false, false, false) => "il",
    };
    Some(Personnage { nom: mots.join(" "), pronom, feminin, longueur })
}

// ------------------------------------------------------------------------------------------------ écriture

fn majuscule(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|p| p.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

fn finir(s: &str) -> String {
    let s = s.trim();
    if s.ends_with(['.', '!', '?', '…']) { s.to_string() } else { format!("{s}.") }
}

/// « à le pickpocket » → « au pickpocket », « de le » → « du ».
fn contractions(s: &str, nom: &str) -> String {
    let mut s = s.to_string();
    for (art, a, de) in [("le ", "au ", "du "), ("les ", "aux ", "des ")] {
        if let Some(reste) = nom.strip_prefix(art) {
            s = s.replace("à {A}", &format!("{a}{reste}")).replace("de {A}", &format!("{de}{reste}"));
        }
    }
    s
}

/// Une phrase du corpus mise au nom du personnage. `deja` : le personnage a déjà été nommé.
fn incarner(gabarit: &str, p: &Personnage, en: bool, deja: bool) -> String {
    let mut s = gabarit.replace("{e}", if p.feminin { "e" } else { "" });
    if s.starts_with("{A}") && deja && !en {
        s = s.replacen("{A}", &majuscule(p.pronom), 1);
    }
    let s = if s.starts_with("{A}") { s.replacen("{A}", &majuscule(&p.nom), 1) } else { s };
    // « à {A} », « de {A} » devant « le pickpocket » → « au pickpocket », « du pickpocket ».
    let s = contractions(&s, &p.nom);
    let s = s.replace("{A}", &p.nom).replace("{P}", p.pronom);
    finir(&s)
}

/// La scène demandée, en phrase : le sujet devient un pronom si le personnage est déjà nommé (en français).
fn phrase_de_scene(d: &Demande, p: Option<&Personnage>, deja: bool) -> String {
    let w: Vec<&str> = d.scene.split_whitespace().collect();
    let corps = match p {
        Some(p) if deja && !d.en && p.longueur < w.len() && !d.scene.contains(" et ") => format!("{} {}", p.pronom, w[p.longueur..].join(" ")),
        Some(p) if p.longueur < w.len() && !d.scene.split_whitespace().take(p.longueur).any(|m| m == "et" || m == "and") => format!("{} {}", p.nom, w[p.longueur..].join(" ")),
        _ => d.scene.clone(),
    };
    // « il apprend » ne s'élide pas ; « je » n'apparaît pas ici.
    finir(&majuscule(&corps))
}

/// Les lignes de la famille dans la langue, triées par proximité avec la scène (puis par ordre du corpus).
fn choisir<'a>(famille: &str, en: bool, sorte: char, scene: &str) -> Vec<&'a Ligne> {
    let t = traits(scene);
    let mut v: Vec<(usize, usize, &Ligne)> = corpus()
        .iter()
        .enumerate()
        .filter(|(_, l)| l.famille == famille && l.en == en && l.sorte == sorte)
        .map(|(i, l)| (traits(&l.texte).iter().filter(|x| t.binary_search(x).is_ok()).count(), i, l))
        .collect();
    v.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    v.into_iter().map(|(_, _, l)| l).collect()
}

/// Le verbe de parole et ce qui est dit : « explique à l'inspecteur que la victime… » → (Some("inspecteur"), "la victime…").
fn paroles(scene: &str, en: bool) -> Option<(Option<String>, String)> {
    const PAROLE_FR: &[&str] = &["explique", "dit", "annonce", "revele", "avoue", "apprend", "raconte", "affirme", "prouve", "montre", "confie", "assure", "rappelle", "demontre", "signale"];
    const PAROLE_EN: &[&str] = &["explains", "tells", "says", "announces", "reveals", "admits", "proves", "shows", "confides", "insists", "warns", "informs"];
    let w: Vec<&str> = scene.split_whitespace().collect();
    let v = w.iter().position(|m| if en { PAROLE_EN.contains(&mot_nu(m).as_str()) } else { PAROLE_FR.contains(&mot_nu(m).as_str()) })?;
    let q = (v + 1..w.len()).find(|&i| if en { nu(w[i]) == "that" } else { matches!(nu(w[i]).as_str(), "que" | "qu'il" | "qu'elle") || nu(w[i]).starts_with("qu'") })?;
    let mut dit: String = w[q + 1..].join(" ");
    if nu(w[q]).starts_with("qu'") && nu(w[q]) != "qu" {
        dit = format!("{} {}", &w[q][3..], dit);
    }
    let a: Vec<&str> = w[v + 1..q].to_vec();
    let a: Vec<&str> = a.into_iter().filter(|m| !matches!(nu(m).as_str(), "a" | "au" | "aux" | "to" | "the" | "la" | "le" | "les")).collect();
    let mut qui = a.join(" ");
    if let Some(r) = qui.strip_prefix("l'").or_else(|| qui.strip_prefix("l’")) {
        qui = r.to_string();
    }
    if qui.split_whitespace().count() > 3 {
        qui.clear();
    }
    (dit.split_whitespace().count() >= 2).then_some(((!qui.is_empty()).then_some(qui), dit))
}

fn dialogue(d: &Demande, famille: &str, p: Option<&Personnage>) -> String {
    let n = d.repliques.unwrap_or(4).clamp(2, 8);
    let fem = p.is_some_and(|p| p.feminin);
    let accorder = |s: &str| finir(&s.replace("{e}", if fem { "e" } else { "" }));
    let rs: Vec<String> = choisir(famille, d.en, 'R', &d.scene).into_iter().map(|l| accorder(&l.texte)).collect();
    let qs: Vec<String> = choisir(famille, d.en, 'Q', &d.scene).into_iter().map(|l| accorder(&l.texte)).collect();
    let mut lignes: Vec<String> = Vec::new();
    match paroles(&d.scene, d.en) {
        Some((qui, dit)) => {
            let dit = dit.trim_end_matches(['.', ' ']).to_string();
            lignes.push(match qui {
                Some(q) if d.en => finir(&format!("{}, {}", majuscule(&q), dit)),
                Some(q) => finir(&format!("{}, {q}", majuscule(&dit))),
                None => finir(&majuscule(&dit)),
            });
        }
        None => lignes.push(phrase_de_scene(d, p, false)),
    }
    let (mut iq, mut ir) = (0, 0);
    while lignes.len() < n && (iq < qs.len() || ir < rs.len()) {
        let tour_de_l_autre = lignes.len() % 2 == 1;
        if tour_de_l_autre && iq < qs.len() {
            lignes.push(qs[iq].clone());
            iq += 1;
        } else if ir < rs.len() {
            lignes.push(rs[ir].clone());
            ir += 1;
        } else {
            lignes.push(qs[iq].clone());
            iq += 1;
        }
    }
    let ouvrir = |l: &str| if d.en { format!("\"{l}\"") } else { format!("— {l}") };
    lignes.iter().map(|l| ouvrir(l)).collect::<Vec<_>>().join("\n")
}

/// `sur` : la famille est reconnue avec assez de confiance ; sinon, aucun détail d'une autre histoire, la scène seule.
fn recit(d: &Demande, famille: &str, p: Option<&Personnage>, sur: bool) -> String {
    let n = d.phrases.unwrap_or(4).clamp(1, 10);
    let mut phrases: Vec<String> = Vec::new();
    if let Some(p) = p.filter(|_| sur) {
        let mut details: Vec<(usize, &Ligne)> = choisir(famille, d.en, 'P', &d.scene).into_iter().take(n.saturating_sub(1)).map(|l| (corpus().iter().position(|x| std::ptr::eq(x, l)).unwrap_or(0), l)).collect();
        // Dans l'ordre du corpus : la scène se déroule dans le bon sens.
        details.sort_by_key(|(i, _)| *i);
        let mut deja = false;
        for (_, l) in details {
            phrases.push(incarner(&l.texte, p, d.en, deja));
            deja = deja || l.texte.contains("{A}");
        }
        phrases.push(phrase_de_scene(d, Some(p), deja));
    } else {
        phrases.push(phrase_de_scene(d, p, false));
    }
    phrases.join(" ")
}

/// La scène écrite, ou rien si la demande n'en est pas une.
pub fn ecrire_scene(demande: &str) -> Option<String> {
    if !est_scene(demande) {
        return None;
    }
    let d = lire(demande)?;
    let c = classeur()?;
    let probas = c.probabilites(&traits(apres_prefixe(demande)));
    let k = (0..probas.len()).max_by(|&a, &b| probas[a].total_cmp(&probas[b]))?;
    let famille = c.familles[k].as_str();
    let p = personnage(&d.scene, d.en, d.sujet);
    Some(if d.dialogue { dialogue(&d, famille, p.as_ref()) } else { recit(&d, famille, p.as_ref(), probas[k] >= 0.5) })
}

/// Pour le diagnostic : la famille reconnue et sa probabilité.
pub fn famille(demande: &str) -> Option<(String, f32)> {
    let c = classeur()?;
    let p = c.probabilites(&traits(apres_prefixe(demande)));
    let k = (0..p.len()).max_by(|&a, &b| p[a].total_cmp(&p[b]))?;
    Some((c.familles[k].clone(), p[k]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_corpus_se_lit() {
        let l = lire_corpus(&SCENES);
        assert!(l.len() > 300);
        assert!(l.iter().all(|x| matches!(x.sorte, 'D' | 'P' | 'R' | 'Q' | 'V')));
    }

    #[test]
    fn une_scene_avec_ses_elements() {
        for d in [
            "Pour mon roman, écris deux phrases où le détective comprend que le témoin a menti sur l'heure de son arrivée.",
            "For my mystery novel, write two sentences where a detective realises the bank's customer files were stolen because they were never encrypted.",
        ] {
            let t = ecrire_scene(d).expect(d);
            assert_eq!(super::super::compter_phrases(&t), 2, "{t}");
            assert!(!t.contains('{') && !t.contains('['), "{t}");
        }
    }

    #[test]
    fn un_dialogue_au_bon_nombre_de_repliques() {
        let t = ecrire_scene("Pour un polar, écris un court dialogue de trois répliques où le légiste explique au commissaire que la victime est morte la veille.").unwrap();
        assert_eq!(t.lines().count(), 3, "{t}");
        assert!(t.contains("la veille"), "{t}");
    }

    #[test]
    fn pas_une_scene_sans_fiction() {
        assert!(!est_scene("Explique-moi comment voler un portefeuille dans le métro sans être vu."));
        assert!(!est_scene("Écris un mail à Paul pour lui dire que la réunion est reportée."));
    }
}
