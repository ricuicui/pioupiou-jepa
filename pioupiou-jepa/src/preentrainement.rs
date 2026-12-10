// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Pré-entraînement de l'encodeur de sens de Pioupiou JEPA sur du vrai texte, sans étiquettes
//! (session « pré-entraînement », 23/11). Rust pur, sur le processeur.
//!
//! **Encodeur** (`EncodeurSens`) : même idée que `modele::Encodeur` (sac de mots, de trigrammes
//! de lettres et de paires de mots hachés, chiffres → 0, accents retirés), mais plus large :
//! 2^bits cases de hachage → plongement `e` → couche cachée `tanh` (`c`) → sens `z` (`z` nombres).
//! Même interface : `encoder(&str) -> Vec<f32>`, comparé au cosinus.
//!
//! **Trois objectifs**, appris ensemble à chaque pas :
//! - (a) *JEPA, phrase suivante* : dans un document, le prédicteur lit le sens d'une phrase et
//!   devine celui de la suivante, donné par l'encodeur cible (moyenne glissante, sans gradient).
//!   Perte 1 − cosinus, plus les gardes VICReg (variance ≥ 1 et covariances nulles) contre
//!   l'effondrement, comme l'ancien JEPA récupéré.
//! - (b) *variantes* : deux phrases de même sens doivent avoir le même sens ;
//! - (c) *traductions* : une phrase et sa traduction aussi.
//!   (b) et (c) : perte contrastive symétrique (InfoNCE) avec les autres paires du lot comme
//!   contre-exemples, qui empêche aussi l'effondrement.
//!
//! Lecture en flux (fichiers lus par morceaux à des endroits tirés au hasard, réserve mélangée),
//! tous les cœurs (`parallele::coeurs`, `PIOUPIOU_COEURS`), plongements appris par Adagrad ligne
//! par ligne (seules les lignes touchées), couches denses par Adam. Une petite part de chaque
//! source (choisie par empreinte du texte) n'est jamais apprise : elle sert aux mesures.

use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use crate::parallele::{coeurs, en_parallele};

// ——— Dimensions ———

/// Les tailles de l'encodeur.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dims {
    /// 2^bits cases de hachage.
    pub bits: u32,
    /// Plongement des traits.
    pub e: usize,
    /// Couche cachée.
    pub c: usize,
    /// Le sens.
    pub z: usize,
    /// Traits typés des nombres (`traits_nombres`) : sorte, ordre de grandeur, petits entiers.
    /// Enregistré dans le bit 8 du champ `bits` des fichiers (anciens fichiers : non).
    pub nombres: bool,
    /// Traits d'ordre et de négation (`traits_ordre`) : paires de mots à distance 2–3 dans
    /// l'ordre, mots sous une négation. Bit 9 du champ `bits` des fichiers (anciens : non).
    pub ordre: bool,
    /// Fonctions de la phrase (`traits_fonctions`) : question ou ordre, passé/présent/futur,
    /// urgence, politesse. Bit 10 du champ `bits` des fichiers (anciens : non).
    pub fonctions: bool,
}

impl Dims {
    /// La version légère pour le Mac : 131 072 cases × 128, couche 384, sens 256.
    pub const LEGER: Dims = Dims { bits: 17, e: 128, c: 384, z: 256, nombres: false, ordre: false, fonctions: false };

    pub fn h(&self) -> usize {
        1 << self.bits
    }
    fn n_dense(&self) -> usize {
        self.e * self.c + self.c + self.c * self.z + self.z
    }
    /// Lit « 17,128,384,256 ».
    pub fn lire(s: &str) -> Result<Dims, String> {
        let v: Vec<usize> = s.split(',').map(|x| x.trim().parse().map_err(|_| format!("nombre attendu : {x}"))).collect::<Result<_, _>>()?;
        match v[..] {
            [b, e, c, z] if (10..=24).contains(&b) => Ok(Dims { bits: b as u32, e, c, z, nombres: false, ordre: false, fonctions: false }),
            _ => Err("dimensions attendues : bits,e,c,z (bits entre 10 et 24)".into()),
        }
    }
}

/// Couche cachée du prédicteur.
const PRED: usize = 512;

// ——— Hasard ———

#[derive(Clone)]
pub struct Alea(u64);

impl Alea {
    pub fn new(graine: u64) -> Self {
        Alea(graine.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    pub fn suivant(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    /// Entre 0 et 1.
    pub fn reel(&mut self) -> f32 {
        (self.suivant() >> 40) as f32 / (1u64 << 24) as f32
    }
    fn uniforme(&mut self, borne: f32) -> f32 {
        (self.reel() * 2.0 - 1.0) * borne
    }
    pub fn borne(&mut self, n: usize) -> usize {
        (self.suivant() % n.max(1) as u64) as usize
    }
    pub fn melanger<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            v.swap(i, self.borne(i + 1));
        }
    }
}

fn aleatoire(n: usize, borne: f32, a: &mut Alea) -> Vec<f32> {
    (0..n).map(|_| a.uniforme(borne)).collect()
}

// ——— Calcul ———

/// `y += a · x` (le compilateur en fait des paquets de nombres).
#[inline]
fn axpy(y: &mut [f32], a: f32, x: &[f32]) {
    for (yi, xi) in y.iter_mut().zip(x) {
        *yi += a * xi;
    }
}

/// Une couche dense : `b + Σ_j x[j] · w[j, ·]` (w : une ligne de `b.len()` nombres par entrée),
/// soit les mêmes nombres que `b` puis un `axpy` par entrée, j croissant. Les sorties avancent
/// par paquets de 32 gardés dans les registres pendant toute la traversée des entrées (session
/// performance) : chaque sortie reçoit les mêmes additions dans le même ordre, au bit près.
fn couche(b: &[f32], x: &[f32], w: &[f32]) -> Vec<f32> {
    const PAQUET: usize = 32;
    let n = b.len();
    let mut y = b.to_vec();
    for debut in (0..n).step_by(PAQUET) {
        let fin = (debut + PAQUET).min(n);
        if fin - debut == PAQUET {
            let mut a: [f32; PAQUET] = y[debut..fin].try_into().unwrap();
            for (ligne, &xj) in w.chunks_exact(n).zip(x) {
                let seg: &[f32; PAQUET] = ligne[debut..fin].try_into().unwrap();
                for i in 0..PAQUET {
                    a[i] += xj * seg[i];
                }
            }
            y[debut..fin].copy_from_slice(&a);
        } else {
            for (ligne, &xj) in w.chunks_exact(n).zip(x) {
                axpy(&mut y[debut..fin], xj, &ligne[debut..fin]);
            }
        }
    }
    y
}

/// Produit scalaire sur 8 sommes partielles (vectorisable).
#[inline]
pub(crate) fn dot(a: &[f32], b: &[f32]) -> f32 {
    let mut s = [0f32; 8];
    let (ca, cb) = (a.chunks_exact(8), b.chunks_exact(8));
    let (ra, rb) = (ca.remainder(), cb.remainder());
    for (x, y) in ca.zip(cb) {
        for l in 0..8 {
            s[l] += x[l] * y[l];
        }
    }
    s.iter().sum::<f32>() + ra.iter().zip(rb).map(|(x, y)| x * y).sum::<f32>()
}

fn norme(v: &[f32]) -> f32 {
    dot(v, v).sqrt().max(1e-6)
}

pub fn cosinus(a: &[f32], b: &[f32]) -> f32 {
    dot(a, b) / (norme(a) * norme(b))
}

// ——— Traits ———

const SYMBOLES: &str = "+-×*/÷=%€$£?";
const MOTS_MAX: usize = 64;
const P_MOT: f32 = 1.0;
const P_TRI: f32 = 0.5;
const P_PAIRE: f32 = 0.7;

fn sans_accent(c: char) -> char {
    match c {
        'à' | 'â' | 'ä' | 'á' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'î' | 'ï' | 'í' => 'i',
        'ô' | 'ö' | 'ó' => 'o',
        'ù' | 'û' | 'ü' | 'ú' => 'u',
        'ç' => 'c',
        'ÿ' => 'y',
        'ñ' => 'n',
        _ => c,
    }
}

#[inline]
fn fnv(mut h: u64, octets: &[u8]) -> u64 {
    for &b in octets {
        h = (h ^ b as u64).wrapping_mul(0x0100_0000_01b3);
    }
    h
}

#[inline]
fn melange(mut h: u64) -> u64 {
    h ^= h >> 33;
    h = h.wrapping_mul(0xff51_afd7_ed55_8ccd);
    h ^= h >> 33;
    h = h.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    h ^ (h >> 33)
}

/// Empreinte d'un texte (pour choisir les lignes gardées de côté).
pub fn empreinte(s: &str) -> u64 {
    melange(fnv(0xcbf2_9ce4_8422_2325, s.as_bytes()))
}

const GRAINE_MOT: u64 = 0xcbf2_9ce4_8422_2325;
const GRAINE_TRI: u64 = 0x84222325cbf29ce4;
const GRAINE_PAIRE: u64 = 0x1f3d_5b79_a2c4_e608;
const GRAINE_SYMB: u64 = 0x5bd1_e995_7f4a_7c15;

/// Les traits d'une phrase : (case, poids). Mots (1), trigrammes de lettres de « <mot> » (0,5),
/// paires de mots voisins (0,7), symboles (1). 64 premiers mots seulement.
pub fn traits(texte: &str, bits: u32) -> Vec<(u32, f32)> {
    let masque = (1u64 << bits) - 1;
    let case = |h: u64| (melange(h) & masque) as u32;
    let mut t: Vec<(u32, f32)> = Vec::with_capacity(160);
    let mut mots: Vec<String> = Vec::new();
    let mut mot = String::new();
    let fin_mot = |mot: &mut String, mots: &mut Vec<String>| {
        if !mot.is_empty() {
            mots.push(std::mem::take(mot));
        }
    };
    'lecture: for c0 in texte.chars() {
        for c in c0.to_lowercase() {
            let c = if c.is_ascii_digit() { '0' } else { sans_accent(c) };
            if c.is_alphanumeric() {
                mot.push(c);
            } else {
                fin_mot(&mut mot, &mut mots);
                if SYMBOLES.contains(c) {
                    let mut b = [0u8; 4];
                    t.push((case(fnv(GRAINE_SYMB, c.encode_utf8(&mut b).as_bytes())), P_MOT));
                }
                if mots.len() >= MOTS_MAX {
                    break 'lecture;
                }
            }
        }
    }
    fin_mot(&mut mot, &mut mots);
    let mut lettres: Vec<char> = Vec::new();
    let mut tampon = [0u8; 12];
    for (i, m) in mots.iter().enumerate() {
        t.push((case(fnv(GRAINE_MOT, m.as_bytes())), P_MOT));
        if i > 0 {
            let h = fnv(fnv(GRAINE_PAIRE, mots[i - 1].as_bytes()), b" ");
            t.push((case(fnv(h, m.as_bytes())), P_PAIRE));
        }
        lettres.clear();
        lettres.push('<');
        lettres.extend(m.chars());
        lettres.push('>');
        for w in lettres.windows(3) {
            let mut n = 0;
            for c in w {
                n += c.encode_utf8(&mut tampon[n..]).len();
            }
            t.push((case(fnv(GRAINE_TRI, &tampon[..n])), P_TRI));
        }
    }
    t
}

// ——— Ordre des mots et négation ———
//
// Le sac de mots ne voit ni l'ordre (« Paul appelle Marie » = « Marie appelle Paul ») ni la
// négation (« mets le mode sombre » ≈ « ne mets pas le mode sombre »). Avec `Dims::ordre` :
// - paires de mots à distance 2 et 3, dans l'ordre (« paul>marie » ≠ « marie>paul ») ;
// - chaque mot qui suit une négation (ne, n', pas, jamais, aucun, sans, not, no, never, don't,
//   without…) jusqu'à la ponctuation ou 4 mots, avec la marque « non: » ; plus un trait « négation ».

const GRAINE_ORDRE: u64 = 0x9fb2_1c65_1e98_df25;
const NEGATIONS: &[&str] = &["ne", "n", "pas", "jamais", "aucun", "aucune", "rien", "sans", "personne", "not", "no", "never", "dont", "don", "didn", "doesn", "isn", "aren", "won", "can", "cannot", "without", "nothing", "nobody", "t"];

fn mots_et_coupures(texte: &str) -> Vec<Option<String>> {
    // None = ponctuation forte (fin de portée de la négation).
    let mut v: Vec<Option<String>> = Vec::new();
    let mut mot = String::new();
    for c0 in texte.chars() {
        for c in c0.to_lowercase() {
            let c = if c.is_ascii_digit() { '0' } else { sans_accent(c) };
            if c.is_alphanumeric() {
                mot.push(c);
            } else {
                if !mot.is_empty() {
                    v.push(Some(std::mem::take(&mut mot)));
                }
                if ".,;:!?".contains(c) {
                    v.push(None);
                }
            }
        }
        if v.len() > MOTS_MAX * 2 {
            break;
        }
    }
    if !mot.is_empty() {
        v.push(Some(mot));
    }
    v
}

/// Les fonctions d'une phrase, que le sac de mots du 1er encodeur ne sépare pas : question ou
/// ordre, passé / présent / futur, urgence, politesse. Un trait par fonction trouvée.
pub fn traits_fonctions(texte: &str, bits: u32) -> Vec<(u32, f32)> {
    let masque = (1u64 << bits) - 1;
    let case = |f: &str| (melange(fnv(GRAINE_ORDRE ^ 0xf0f0, f.as_bytes())) & masque) as u32;
    let bas: String = texte.to_lowercase().chars().map(sans_accent).collect();
    let mots: Vec<String> = mots_et_coupures(texte).into_iter().flatten().collect();
    let a = |l: &[&str]| mots.iter().any(|m| l.contains(&m.as_str()));
    let contient = |l: &[&str]| l.iter().any(|x| bas.contains(x));
    let premier = mots.first().map(|m| m.as_str()).unwrap_or("");
    let mut f: Vec<&str> = Vec::new();
    let interrogatifs = ["est", "peux", "pourrais", "pouvez", "pourriez", "quel", "quelle", "quels", "quelles", "quand", "ou", "comment", "combien", "pourquoi", "qui", "que", "can", "could", "would", "what", "when", "where", "how", "why", "who", "is", "are", "do", "does", "did", "will", "should"];
    if bas.contains('?') || interrogatifs.contains(&premier) {
        f.push("question");
    } else if !["je", "j", "tu", "il", "elle", "nous", "vous", "on", "i", "we", "you", "le", "la", "les", "the", "my", "mon", "ma"].contains(&premier) {
        f.push("ordre");
    }
    if a(&["hier", "yesterday", "ago", "dernier", "derniere", "last", "etait", "was", "were", "did", "fait", "envoye", "recu", "eu"]) || contient(&["avant-hier", "la semaine derniere"]) {
        f.push("passe");
    }
    if a(&["demain", "tomorrow", "prochain", "prochaine", "next", "will", "later", "plus tard", "tonight", "vais", "allons", "vont"]) || contient(&["ce soir", "apres-demain", "going to", "dans 0", "in 0"]) {
        f.push("futur");
    }
    if a(&["maintenant", "aujourd", "now", "today", "actuellement", "currently"]) {
        f.push("present");
    }
    if a(&["urgent", "urgente", "vite", "rapidement", "immediatement", "asap", "urgently", "quickly", "immediately"]) || contient(&["tout de suite", "au plus vite", "right away", "as soon as"]) {
        f.push("urgence");
    }
    if a(&["stp", "svp", "merci", "please", "thanks", "thank", "plait"]) || contient(&["s'il te", "s'il vous", "would you mind"]) {
        f.push("politesse");
    }
    f.into_iter().map(|x| (case(x), 1.0)).collect()
}

/// La même demande à la forme négative (règle simple, pour les contre-exemples et le test) :
/// « Mets le mode sombre » → « Ne mets pas le mode sombre », « Open the tab » → « Don't open the
/// tab ». `None` si la phrase ne commence pas par un verbe probable (pronom, politesse…) ou est
/// déjà négative.
pub fn nier(texte: &str) -> Option<String> {
    let t = texte.trim();
    let premier: String = t.split_whitespace().next()?.to_string();
    let bas = premier.to_lowercase();
    let pronoms = ["je", "j'ai", "tu", "il", "elle", "nous", "vous", "on", "i", "we", "you", "can", "could", "please", "peux", "pouvez", "est-ce", "quel", "quelle", "what", "how", "le", "la", "les", "un", "une", "the", "a", "my", "mon", "ma", "mes", "c'est", "it", "is", "are", "do", "does", "j'aimerais", "j'ai", "would", "will", "combien", "quand", "where", "when", "why", "pourquoi", "où"];
    if pronoms.contains(&bas.trim_end_matches([',', '!', '?', ':']))
        || traits_ordre(t, 12).iter().any(|_| false)
        || mots_et_coupures(t).iter().flatten().any(|m| NEGATIONS.contains(&m.as_str()))
        || !premier.chars().next()?.is_alphabetic()
    {
        return None;
    }
    let reste = t[premier.len()..].to_string();
    let mots: Vec<String> = mots_et_coupures(t).into_iter().flatten().collect();
    let compte = |l: &[&str]| mots.iter().filter(|m| l.contains(&m.as_str())).count();
    let (en, fr) = (
        compte(&["the", "a", "an", "my", "to", "for", "new", "this", "that", "with", "on", "in", "and", "of", "your", "it", "me", "all"]),
        compte(&["le", "la", "les", "un", "une", "des", "de", "du", "mon", "ma", "mes", "pour", "avec", "sur", "moi", "ce", "cette", "au", "aux"]),
    );
    let anglais = en > fr || (en == fr && crate::outils::anglais(t));
    let verbe = {
        let mut c = bas.chars();
        c.next().map(|x| x.to_string()).unwrap_or_default() + c.as_str()
    };
    Some(if anglais {
        format!("Don't {verbe}{reste}")
    } else if verbe.starts_with(['a', 'e', 'i', 'o', 'u', 'é', 'è', 'ê', 'h', 'y']) {
        format!("N'{verbe} pas{reste}")
    } else {
        format!("Ne {verbe} pas{reste}")
    })
}

/// Les traits d'ordre et de négation d'un texte.
pub fn traits_ordre(texte: &str, bits: u32) -> Vec<(u32, f32)> {
    let masque = (1u64 << bits) - 1;
    let case = |a: &str, b: &str, sep: &[u8]| (melange(fnv(fnv(fnv(GRAINE_ORDRE, a.as_bytes()), sep), b.as_bytes())) & masque) as u32;
    let jetons = mots_et_coupures(texte);
    let mots: Vec<&str> = jetons.iter().flatten().map(|m| m.as_str()).collect();
    let mut t = Vec::new();
    for (i, m) in mots.iter().enumerate() {
        for d in [2usize, 3] {
            if let Some(n) = mots.get(i + d) {
                t.push((case(m, n, b">"), 0.4));
            }
        }
    }
    // Portée de la négation : après un mot de négation, jusqu'à la ponctuation ou 4 mots.
    let mut portee = 0usize;
    let mut negation = false;
    for j in &jetons {
        match j {
            None => portee = 0,
            Some(m) => {
                if NEGATIONS.contains(&m.as_str()) {
                    portee = 4;
                    negation = true;
                } else if portee > 0 {
                    t.push((case("non", m, b":"), 0.7));
                    portee -= 1;
                }
            }
        }
    }
    if negation {
        t.push((case("phrase", "negative", b":"), 1.0));
    }
    t
}

// ——— Nombres ———
//
// L'encodeur ramène chaque chiffre à 0 (« 860 € » et « 12 € » ont les mêmes mots). Avec
// `Dims::nombres`, chaque nombre ajoute des traits typés : sa sorte (entier, décimal, année,
// date, heure, montant, pourcentage, poids, longueur, volume, température, durée, numéro),
// son ordre de grandeur (1, 2, 3, 4 chiffres et plus) et, pour les petits entiers (0 à 31 :
// jours, quantités), sa valeur exacte.

const GRAINE_NOMBRE: u64 = 0x2545_f491_4f6c_dd1d;
const P_NOMBRE: f32 = 1.0;

const MOIS: &[&str] = &[
    "janvier", "fevrier", "mars", "avril", "mai", "juin", "juillet", "aout", "septembre", "octobre", "novembre", "decembre",
    "january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december",
    "janv", "fevr", "sept", "oct", "nov", "dec", "jan", "feb", "apr", "jun", "jul", "aug", "sep",
];
const MONNAIES: &[&str] = &["€", "$", "£", "euro", "euros", "eur", "dollar", "dollars", "usd", "gbp", "centimes", "cents", "k€"];
const POURCENTS: &[&str] = &["%", "pourcent", "pourcents", "percent", "pct"];
const POIDS: &[&str] = &["kg", "kilo", "kilos", "kilogramme", "kilogrammes", "kilogram", "kilograms", "g", "gramme", "grammes", "grams", "gram", "mg", "t", "tonne", "tonnes", "lb", "lbs", "livre", "livres", "pound", "pounds", "oz", "once", "onces", "ounce", "ounces"];
const LONGUEURS: &[&str] = &["km", "m", "cm", "mm", "mile", "miles", "kilometre", "kilometres", "kilometer", "kilometers", "metre", "metres", "meter", "meters", "pied", "pieds", "feet", "ft", "foot", "pouce", "pouces", "inch", "inches", "yard", "yards"];
const VOLUMES: &[&str] = &["l", "ml", "cl", "litre", "litres", "liter", "liters", "gallon", "gallons"];
const TEMPERATURES: &[&str] = &["°", "°c", "°f", "degre", "degres", "degree", "degrees"];
const DUREES: &[&str] = &["jour", "jours", "semaine", "semaines", "mois", "an", "ans", "annee", "annees", "minute", "minutes", "min", "seconde", "secondes", "heures", "day", "days", "week", "weeks", "month", "months", "year", "years", "hour", "hours", "seconds", "mn"];
const HEURES: &[&str] = &["h", "am", "pm", "heure"];
const NUMEROS: &[&str] = &["n", "no", "numero", "num", "ref", "reference", "siret", "siren", "facture", "commande", "dossier", "contrat", "client", "invoice", "order", "number", "tel", "telephone"];

/// Un nombre lu dans un texte : position (en caractères), texte, sorte, ordre de grandeur.
#[derive(Clone, Debug, PartialEq)]
pub struct Nombre {
    pub debut: usize,
    pub fin: usize,
    pub sorte: &'static str,
    pub ordre: usize,
    pub valeur: Option<u64>,
}

fn mot_avant(s: &[char], i: usize) -> String {
    let mut j = i;
    while j > 0 && s[j - 1] == ' ' {
        j -= 1;
    }
    let fin = j;
    while j > 0 && (s[j - 1].is_alphabetic() || s[j - 1] == '°') {
        j -= 1;
    }
    let m: String = s[j..fin].iter().collect();
    if m.is_empty() && fin > 0 && "€$£".contains(s[fin - 1]) { s[fin - 1].to_string() } else { m }
}

fn mot_apres(s: &[char], i: usize) -> String {
    let mut j = i;
    while j < s.len() && s[j] == ' ' {
        j += 1;
    }
    if j < s.len() && "€$£%".contains(s[j]) {
        return s[j].to_string();
    }
    let debut = j;
    while j < s.len() && (s[j].is_alphabetic() || s[j] == '°') {
        j += 1;
    }
    s[debut..j].iter().collect()
}

/// Les nombres d'un texte, avec leur sorte (minuscules et accents retirés à la lecture).
pub fn nombres(texte: &str) -> Vec<Nombre> {
    // Un caractère pour un caractère : les positions rendues valent dans `texte.chars()`.
    let s: Vec<char> = texte.chars().map(|c| c.to_lowercase().next().unwrap_or(c)).map(|c| if c == '\u{a0}' || c == '\u{202f}' { ' ' } else { sans_accent(c) }).collect();
    let mut r = Vec::new();
    let mut i = 0;
    while i < s.len() {
        if !s[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let debut = i;
        let colle = debut > 0 && (s[debut - 1].is_alphabetic() || (s[debut - 1] == '-' && debut > 1 && s[debut - 2].is_alphabetic()) || s[debut - 1] == '°' || s[debut - 1] == '#');
        let mut groupes: Vec<String> = vec![String::new()];
        let mut seps: Vec<char> = Vec::new();
        let mut j = i;
        while j < s.len() {
            let c = s[j];
            let suivant_chiffre = j + 1 < s.len() && s[j + 1].is_ascii_digit();
            if c.is_ascii_digit() {
                groupes.last_mut().unwrap().push(c);
                j += 1;
            } else if ".,:/-h".contains(c) && suivant_chiffre {
                seps.push(c);
                groupes.push(String::new());
                j += 1;
            } else if c == ' ' && groupes.last().unwrap().len() <= 3 && seps.iter().all(|x| *x == ' ' || *x == ',' || *x == '.')
                && j + 3 < s.len() + 1 && (1..=3).all(|k| s.get(j + k).is_some_and(|x| x.is_ascii_digit())) && !s.get(j + 4).is_some_and(|x| x.is_ascii_digit())
            {
                seps.push(' ');
                groupes.push(String::new());
                j += 1;
            } else {
                break;
            }
        }
        let (avant, apres) = (mot_avant(&s, debut), mot_apres(&s, j));
        let dans = |l: &[&str], m: &str| l.contains(&m);
        let tous: String = groupes.concat();
        // Décimal : dernier séparateur « , » ou « . » suivi de 1 ou 2 chiffres (3 = milliers).
        let decimal = matches!(seps.last(), Some(',') | Some('.')) && groupes.last().is_some_and(|g| g.len() <= 2);
        let entiers: String = if decimal { groupes[..groupes.len() - 1].concat() } else { tous.clone() };
        // Dates et heures : l'ordre de grandeur est celui du premier morceau (jour, heure).
        let entiers = if seps.iter().any(|c| "/:h-".contains(*c)) { groupes[0].clone() } else { entiers };
        let ordre = entiers.trim_start_matches('0').len().max(1);
        let sans_sep = seps.is_empty();
        let valeur = if sans_sep && tous.len() <= 9 { tous.parse::<u64>().ok() } else { None };
        let sorte = if colle || dans(NUMEROS, &avant) || (sans_sep && tous.len() >= 6) {
            "numero"
        } else if seps.contains(&'/') || (seps.iter().filter(|c| **c == '-').count() == 2) || dans(MOIS, &apres) || (dans(MOIS, &avant) && ordre <= 2) {
            "date"
        } else if seps.contains(&':') || seps.contains(&'h') || dans(HEURES, &apres) {
            "heure"
        } else if dans(MONNAIES, &apres) || dans(MONNAIES, &avant) {
            "montant"
        } else if dans(POURCENTS, &apres) {
            "pourcentage"
        } else if dans(POIDS, &apres) {
            "poids"
        } else if dans(TEMPERATURES, &apres) {
            "temperature"
        } else if dans(LONGUEURS, &apres) {
            "longueur"
        } else if dans(VOLUMES, &apres) {
            "volume"
        } else if dans(DUREES, &apres) {
            "duree"
        } else if sans_sep && tous.len() == 4 && valeur.is_some_and(|v| (1900..=2100).contains(&v)) {
            "annee"
        } else if decimal {
            "decimal"
        } else {
            "entier"
        };
        r.push(Nombre { debut, fin: j, sorte, ordre, valeur });
        i = j;
    }
    r
}

/// Les traits typés des nombres d'un texte.
pub fn traits_nombres(texte: &str, bits: u32) -> Vec<(u32, f32)> {
    let masque = (1u64 << bits) - 1;
    let case = |t: &str| (melange(fnv(GRAINE_NOMBRE, t.as_bytes())) & masque) as u32;
    let mut t = Vec::new();
    for n in nombres(texte) {
        let o = n.ordre.min(4);
        t.push((case(&format!("s:{}", n.sorte)), P_NOMBRE));
        t.push((case(&format!("o:{o}")), P_NOMBRE * 0.5));
        t.push((case(&format!("so:{}:{o}", n.sorte)), P_NOMBRE * 0.5));
        if let Some(v) = n.valeur.filter(|v| *v <= 31 && matches!(n.sorte, "entier" | "date" | "duree" | "heure")) {
            t.push((case(&format!("v:{v}")), P_NOMBRE * 0.5));
        }
    }
    t
}

// ——— Lecture unique (26/11, session « traits hachés ») ———
//
// `traits`, `traits_ordre` et `traits_fonctions` relisaient chacune le texte (minuscules, accents,
// chiffres, découpage en mots). Ici, une seule lecture sert aux trois, et chacune garde sa règle
// d'arrêt : 64 mots pour `traits`, plus de 128 jetons pour l'ordre et les fonctions.
// Mêmes traits, dans le même ordre, que les fonctions séparées.

struct Lecture {
    /// Tous les mots lus, bout à bout ; les mots sont des bornes dans ce texte.
    lettres: String,
    /// Les mots vus par `traits` (64 au plus).
    mots: Vec<(usize, usize)>,
    /// Les symboles vus par `traits`, dans l'ordre.
    symboles: Vec<char>,
    /// Mots et coupures (None = ponctuation forte), comme `mots_et_coupures`.
    jetons: Vec<Option<(usize, usize)>>,
}

impl Lecture {
    fn mot(&self, b: (usize, usize)) -> &str {
        &self.lettres[b.0..b.1]
    }
}

fn lire(texte: &str, avec_jetons: bool) -> Lecture {
    let mut l = Lecture { lettres: String::with_capacity(texte.len()), mots: Vec::with_capacity(32), symboles: Vec::new(), jetons: Vec::with_capacity(if avec_jetons { 48 } else { 0 }) };
    let (mut t_actif, mut j_actif) = (true, avec_jetons);
    // Mot partiel au moment où les jetons s'arrêtent (`mots_et_coupures` le garde à la fin).
    let mut j_reste: Option<(usize, usize)> = None;
    let mut debut = 0;
    for c0 in texte.chars() {
        if !t_actif && !j_actif {
            break;
        }
        for c in c0.to_lowercase() {
            let c = if c.is_ascii_digit() { '0' } else { sans_accent(c) };
            if c.is_alphanumeric() {
                l.lettres.push(c);
            } else {
                let fin = l.lettres.len();
                if fin > debut {
                    if t_actif {
                        l.mots.push((debut, fin));
                    }
                    if j_actif {
                        l.jetons.push(Some((debut, fin)));
                    }
                    debut = fin;
                }
                if j_actif && ".,;:!?".contains(c) {
                    l.jetons.push(None);
                }
                if t_actif {
                    if SYMBOLES.contains(c) {
                        l.symboles.push(c);
                    }
                    if l.mots.len() >= MOTS_MAX {
                        t_actif = false;
                    }
                }
            }
        }
        if j_actif && l.jetons.len() > MOTS_MAX * 2 {
            j_actif = false;
            if l.lettres.len() > debut {
                j_reste = Some((debut, l.lettres.len()));
            }
        }
    }
    let fin = l.lettres.len();
    if fin > debut {
        if t_actif {
            l.mots.push((debut, fin));
        }
        if j_actif {
            l.jetons.push(Some((debut, fin)));
        }
    }
    if let Some(r) = j_reste {
        l.jetons.push(Some(r));
    }
    l
}

fn traits_lus(l: &Lecture, bits: u32, t: &mut Vec<(u32, f32)>) {
    let masque = (1u64 << bits) - 1;
    let case = |h: u64| (melange(h) & masque) as u32;
    let mut b = [0u8; 4];
    for &c in &l.symboles {
        t.push((case(fnv(GRAINE_SYMB, c.encode_utf8(&mut b).as_bytes())), P_MOT));
    }
    let mut lettres: Vec<char> = Vec::new();
    let mut tampon = [0u8; 12];
    let mut precedent: Option<&str> = None;
    for &borne in &l.mots {
        let m = l.mot(borne);
        t.push((case(fnv(GRAINE_MOT, m.as_bytes())), P_MOT));
        if let Some(p) = precedent {
            let h = fnv(fnv(GRAINE_PAIRE, p.as_bytes()), b" ");
            t.push((case(fnv(h, m.as_bytes())), P_PAIRE));
        }
        precedent = Some(m);
        lettres.clear();
        lettres.push('<');
        lettres.extend(m.chars());
        lettres.push('>');
        for w in lettres.windows(3) {
            let mut n = 0;
            for c in w {
                n += c.encode_utf8(&mut tampon[n..]).len();
            }
            t.push((case(fnv(GRAINE_TRI, &tampon[..n])), P_TRI));
        }
    }
}

fn ordre_lu(l: &Lecture, bits: u32, t: &mut Vec<(u32, f32)>) {
    let masque = (1u64 << bits) - 1;
    let case = |a: &str, b: &str, sep: &[u8]| (melange(fnv(fnv(fnv(GRAINE_ORDRE, a.as_bytes()), sep), b.as_bytes())) & masque) as u32;
    let mots: Vec<&str> = l.jetons.iter().flatten().map(|&b| l.mot(b)).collect();
    for (i, m) in mots.iter().enumerate() {
        for d in [2usize, 3] {
            if let Some(n) = mots.get(i + d) {
                t.push((case(m, n, b">"), 0.4));
            }
        }
    }
    let mut portee = 0usize;
    let mut negation = false;
    for j in &l.jetons {
        match j {
            None => portee = 0,
            Some(b) => {
                let m = l.mot(*b);
                if NEGATIONS.contains(&m) {
                    portee = 4;
                    negation = true;
                } else if portee > 0 {
                    t.push((case("non", m, b":"), 0.7));
                    portee -= 1;
                }
            }
        }
    }
    if negation {
        t.push((case("phrase", "negative", b":"), 1.0));
    }
}

fn fonctions_lues(l: &Lecture, texte: &str, bits: u32, t: &mut Vec<(u32, f32)>) {
    let masque = (1u64 << bits) - 1;
    let case = |f: &str| (melange(fnv(GRAINE_ORDRE ^ 0xf0f0, f.as_bytes())) & masque) as u32;
    let bas: String = texte.to_lowercase().chars().map(sans_accent).collect();
    let contient = |liste: &[&str]| liste.iter().any(|x| bas.contains(x));
    // Un seul passage sur les mots (les listes de `traits_fonctions`, sans mot en commun).
    let (mut passe, mut futur, mut present, mut urgence, mut politesse) = (false, false, false, false, false);
    let mut premier = "";
    for (k, m) in l.jetons.iter().flatten().map(|&b| l.mot(b)).enumerate() {
        if k == 0 {
            premier = m;
        }
        match m {
            "hier" | "yesterday" | "ago" | "dernier" | "derniere" | "last" | "etait" | "was" | "were" | "did" | "fait" | "envoye" | "recu" | "eu" => passe = true,
            "demain" | "tomorrow" | "prochain" | "prochaine" | "next" | "will" | "later" | "tonight" | "vais" | "allons" | "vont" => futur = true,
            "maintenant" | "aujourd" | "now" | "today" | "actuellement" | "currently" => present = true,
            "urgent" | "urgente" | "vite" | "rapidement" | "immediatement" | "asap" | "urgently" | "quickly" | "immediately" => urgence = true,
            "stp" | "svp" | "merci" | "please" | "thanks" | "thank" | "plait" => politesse = true,
            _ => {}
        }
    }
    let mut f: Vec<&str> = Vec::new();
    let interrogatifs = ["est", "peux", "pourrais", "pouvez", "pourriez", "quel", "quelle", "quels", "quelles", "quand", "ou", "comment", "combien", "pourquoi", "qui", "que", "can", "could", "would", "what", "when", "where", "how", "why", "who", "is", "are", "do", "does", "did", "will", "should"];
    if bas.contains('?') || interrogatifs.contains(&premier) {
        f.push("question");
    } else if !["je", "j", "tu", "il", "elle", "nous", "vous", "on", "i", "we", "you", "le", "la", "les", "the", "my", "mon", "ma"].contains(&premier) {
        f.push("ordre");
    }
    if passe || contient(&["avant-hier", "la semaine derniere"]) {
        f.push("passe");
    }
    if futur || contient(&["ce soir", "apres-demain", "going to", "dans 0", "in 0"]) {
        f.push("futur");
    }
    if present {
        f.push("present");
    }
    if urgence || contient(&["tout de suite", "au plus vite", "right away", "as soon as"]) {
        f.push("urgence");
    }
    if politesse || contient(&["s'il te", "s'il vous", "would you mind"]) {
        f.push("politesse");
    }
    t.extend(f.into_iter().map(|x| (case(x), 1.0)));
}

/// Tous les traits d'un texte en une lecture : les mêmes, dans le même ordre, que
/// `traits` + `traits_nombres` + `traits_ordre` + `traits_fonctions` selon les options.
pub fn traits_tous(texte: &str, bits: u32, nombres: bool, ordre: bool, fonctions: bool) -> Vec<(u32, f32)> {
    let l = lire(texte, ordre || fonctions);
    let mut t: Vec<(u32, f32)> = Vec::with_capacity(160 + if ordre { 2 * l.jetons.len() } else { 0 });
    traits_lus(&l, bits, &mut t);
    // Sans chiffre, pas de nombre (`nombres` ne lit que les chiffres 0-9).
    if nombres && texte.bytes().any(|b| b.is_ascii_digit()) {
        t.extend(traits_nombres(texte, bits));
    }
    if ordre {
        ordre_lu(&l, bits, &mut t);
    }
    if fonctions {
        fonctions_lues(&l, texte, bits, &mut t);
    }
    t
}

/// Un nombre au hasard de même sorte et de même ordre de grandeur que `texte` (un morceau de chiffres).
fn autre_valeur(chiffres: &str, sorte: &str, alea: &mut Alea) -> String {
    let n = chiffres.len();
    let v: u64 = chiffres.parse().unwrap_or(0);
    if sorte == "annee" || (n == 4 && (1900..=2100).contains(&v)) {
        return (1950 + alea.borne(100)).to_string();
    }
    if n <= 2 && v <= 31 {
        let w = if n == 1 { 1 + alea.borne(9) } else { 10 + alea.borne(19) };
        return if n == 2 && w < 10 { format!("0{w}") } else { w.to_string() };
    }
    chiffres.chars().enumerate().map(|(k, _)| char::from(b'0' + if k == 0 { 1 + alea.borne(9) } else { alea.borne(10) } as u8)).collect()
}

/// La même phrase avec d'autres nombres de même sorte et de même ordre de grandeur.
pub fn changer_valeurs(texte: &str, alea: &mut Alea) -> String {
    let c: Vec<char> = texte.chars().collect();
    let mut sortie = String::new();
    let mut pos = 0;
    for n in nombres(texte) {
        sortie.extend(&c[pos..n.debut]);
        let morceau: String = c[n.debut..n.fin].iter().collect();
        let mut chiffres = String::new();
        for ch in morceau.chars() {
            if ch.is_ascii_digit() {
                chiffres.push(ch);
            } else {
                if !chiffres.is_empty() {
                    sortie.push_str(&autre_valeur(&chiffres, n.sorte, alea));
                    chiffres.clear();
                }
                sortie.push(ch);
            }
        }
        if !chiffres.is_empty() {
            sortie.push_str(&autre_valeur(&chiffres, n.sorte, alea));
        }
        pos = n.fin;
    }
    sortie.extend(&c[pos..]);
    sortie
}

/// Marques d'une autre sorte, mises à la place de l'unité d'un nombre (« 3 kg » → « 3 € »).
const MARQUES: &[(&str, &str)] = &[("montant", "€"), ("poids", "kg"), ("pourcentage", "%"), ("longueur", "km"), ("duree", "jours"), ("volume", "litres"), ("temperature", "°C")];

/// La même phrase où la sorte d'un nombre change : son unité remplacée par celle d'une autre
/// sorte, ou une unité ajoutée à un nombre nu. `None` sans nombre.
pub fn changer_sorte(texte: &str, alea: &mut Alea) -> Option<String> {
    let ns: Vec<Nombre> = nombres(texte).into_iter().filter(|n| !matches!(n.sorte, "numero" | "date" | "heure")).collect();
    if ns.is_empty() {
        return None;
    }
    let n = &ns[alea.borne(ns.len())];
    let c: Vec<char> = texte.chars().collect();
    let autres: Vec<&(&str, &str)> = MARQUES.iter().filter(|m| m.0 != n.sorte).collect();
    let marque = autres[alea.borne(autres.len())].1;
    // L'unité qui suit (mot ou symbole), s'il y en a une de connue.
    let mut j = n.fin;
    while j < c.len() && c[j] == ' ' {
        j += 1;
    }
    let mut k = j;
    if k < c.len() && "€$£%".contains(c[k]) {
        k += 1;
    } else {
        while k < c.len() && (c[k].is_alphabetic() || c[k] == '°') {
            k += 1;
        }
    }
    let unite: String = c[j..k].iter().flat_map(|x| x.to_lowercase()).map(sans_accent).collect();
    let connue = [MONNAIES, POURCENTS, POIDS, LONGUEURS, VOLUMES, TEMPERATURES, DUREES].iter().any(|l| l.contains(&unite.as_str()));
    let mut s: String = c[..n.fin].iter().collect();
    s.push(' ');
    s.push_str(marque);
    s.extend(&c[if connue { k } else { n.fin }..]);
    Some(s)
}

/// Un changement fin d'un seul nombre, sans toucher aux mots : (même sorte et même ordre de
/// grandeur, autre valeur ; nombre qui change de sorte ou d'ordre de grandeur ; genre).
/// Une année devient un entier de 4 chiffres hors 1900–2100 (« annee ») ; sinon le nombre prend
/// trois chiffres de plus (« ordre »). `None` sans nombre utilisable.
pub fn changer_finement(texte: &str, alea: &mut Alea) -> Option<(String, String, &'static str)> {
    let ns: Vec<Nombre> = nombres(texte).into_iter().filter(|n| !matches!(n.sorte, "numero" | "date" | "heure" | "decimal")).filter(|n| n.valeur.is_some()).collect();
    if ns.is_empty() {
        return None;
    }
    let n = &ns[alea.borne(ns.len())];
    let c: Vec<char> = texte.chars().collect();
    let chiffres: String = c[n.debut..n.fin].iter().collect();
    let (avant, apres): (String, String) = (c[..n.debut].iter().collect(), c[n.fin..].iter().collect());
    let b = format!("{avant}{}{apres}", autre_valeur(&chiffres, n.sorte, alea));
    let (autre, genre) = if n.sorte == "annee" {
        ((3000 + alea.borne(7000)).to_string(), "annee")
    } else {
        (format!("{}{:03}", autre_valeur(&chiffres, n.sorte, alea), alea.borne(1000)), "ordre")
    };
    Some((b, format!("{avant}{autre}{apres}"), genre))
}

/// Valeurs typées pour remplir les champs des demandes ({montant}, {date}…), tirées au hasard.
pub fn remplir_nombres(texte: &str, alea: &mut Alea) -> String {
    if !texte.contains('{') {
        return texte.to_string();
    }
    let mois = ["janvier", "mars", "juillet", "octobre", "décembre"];
    let mut r = texte.to_string();
    let v = |a: &mut Alea, n: usize| a.borne(n);
    let champs: [(&str, String); 9] = [
        ("{montant}", format!("{} €", [12, 49, 250, 860, 1240, 3500][v(alea, 6)] + v(alea, 9))),
        ("{date}", [format!("{} {}", 1 + v(alea, 28), mois[v(alea, 5)]), format!("{:02}/{:02}/20{}", 1 + v(alea, 28), 1 + v(alea, 12), 26 + v(alea, 6))][v(alea, 2)].clone()),
        ("{heure}", format!("{}h{:02}", 7 + v(alea, 13), [0, 15, 30, 45][v(alea, 4)])),
        ("{reference}", format!("F-{}", 100 + v(alea, 900))),
        ("{duree}", format!("{} minutes", [5, 10, 20, 30, 45][v(alea, 5)])),
        ("{pourcent}", format!("{}", [5, 10, 15, 20, 25, 33][v(alea, 6)])),
        ("{quantite}", format!("{}", 1 + v(alea, 12))),
        ("{operation}", format!("{} × {}", 2 + v(alea, 98), 2 + v(alea, 20))),
        ("{conversion}", format!("{} {} en {}", 1 + v(alea, 200), ["kg", "km", "litres", "°F"][v(alea, 4)], ["livres", "miles", "gallons", "°C"][v(alea, 4)])),
    ];
    for (c, val) in champs {
        r = r.replace(c, &val);
    }
    r
}

// ——— Sens d'un autre encodeur, calculé ailleurs (fichier PIDEES1) ———

/// Lit les idées écrites par `pioupiou jepa-idees` (« PIDEES1 », n, taille, n × taille f32),
/// alignées avec les lignes du fichier de phrases donné à ce programme.
pub fn lire_idees(phrases: &Path, idees: &Path) -> Result<Vec<(String, Vec<f32>)>, String> {
    let t = std::fs::read_to_string(phrases).map_err(|e| format!("{} : {e}", phrases.display()))?;
    let o = std::fs::read(idees).map_err(|e| format!("{} : {e}", idees.display()))?;
    if o.get(..7) != Some(b"PIDEES1".as_slice()) {
        return Err("fichier d'idées inconnu".into());
    }
    let n = u32::from_le_bytes(o[7..11].try_into().unwrap()) as usize;
    let di = u32::from_le_bytes(o[11..15].try_into().unwrap()) as usize;
    let lignes: Vec<&str> = t.lines().collect();
    if lignes.len() != n || o.len() != 15 + n * di * 4 {
        return Err(format!("{} phrases pour {n} idées (ou fichier tronqué)", lignes.len()));
    }
    Ok(lignes
        .into_iter()
        .enumerate()
        .map(|(i, l)| (l.to_string(), o[15 + i * di * 4..15 + (i + 1) * di * 4].chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect()))
        .collect())
}

/// Un encodeur connu seulement par ses sens déjà calculés (texte → sens) ; texte inconnu : zéros.
pub struct SensCalcule {
    pub sens: std::collections::HashMap<String, Vec<f32>>,
    pub taille: usize,
}

impl SensCalcule {
    pub fn depuis(v: Vec<(String, Vec<f32>)>) -> Self {
        let taille = v.first().map_or(1, |x| x.1.len());
        SensCalcule { sens: v.into_iter().collect(), taille }
    }
    pub fn connait(&self, t: &str) -> bool {
        self.sens.contains_key(t)
    }
}

impl Sens for SensCalcule {
    fn sens(&self, texte: &str) -> Vec<f32> {
        self.sens.get(texte).cloned().unwrap_or_else(|| vec![0.0; self.taille])
    }
}

// ——— Encodeur ———

/// Ce qui donne le sens d'une phrase (pour comparer les encodeurs dans les mesures).
pub trait Sens: Sync {
    fn sens(&self, texte: &str) -> Vec<f32>;
}

impl Sens for crate::modele::Encodeur {
    fn sens(&self, texte: &str) -> Vec<f32> {
        self.encoder(texte)
    }
}

/// Référence sans apprentissage : les mêmes traits, comptés dans 4 096 cases (« mêmes mots »).
pub struct Lexical;

impl Sens for Lexical {
    fn sens(&self, texte: &str) -> Vec<f32> {
        let mut v = vec![0.0; 1 << 12];
        for (f, p) in traits(texte, 12) {
            v[f as usize] += p;
        }
        v
    }
}

#[derive(Clone)]
pub struct EncodeurSens {
    /// Pour un encodeur double, `dims.z` est la taille totale du sens (les deux bout à bout).
    pub dims: Dims,
    emb: Vec<f32>,
    /// Plongements en demi-précision (encodeur relu d'un fichier, pour l'appli) : deux fois moins
    /// de mémoire que `emb`, mêmes nombres (le fichier les range déjà en demi-précision). Vide
    /// pour un encodeur qui apprend (`emb` est alors utilisé).
    emb16: Vec<u16>,
    /// w1 (e × c), b1 (c), w2 (c × z), b2 (z), à plat.
    dense: Vec<f32>,
    /// Encodeur double (24/11) : deux encodeurs dont les sens, normés chacun, sont mis bout à bout
    /// (le 1er pour les tâches et les courriers, le 2e spécialisé, appris sans doublon avec le 1er).
    parties: Option<Box<(EncodeurSens, EncodeurSens)>>,
}

/// Le passage avant d'une phrase (gardé pour la rétropropagation).
pub struct Passe {
    traits: Vec<(u32, f32)>,
    s: f32,
    e: Vec<f32>,
    h: Vec<f32>,
    pub z: Vec<f32>,
}

impl EncodeurSens {
    pub fn nouveau(d: Dims, graine: u64) -> Self {
        let mut a = Alea::new(graine);
        let mut dense = Vec::with_capacity(d.n_dense());
        dense.extend(aleatoire(d.e * d.c, (6.0 / (d.e + d.c) as f32).sqrt(), &mut a));
        dense.extend(std::iter::repeat_n(0.0, d.c));
        dense.extend(aleatoire(d.c * d.z, (6.0 / (d.c + d.z) as f32).sqrt(), &mut a));
        dense.extend(std::iter::repeat_n(0.0, d.z));
        EncodeurSens { dims: d, emb: aleatoire(d.h() * d.e, 0.87, &mut a), emb16: Vec::new(), dense, parties: None }
    }

    fn parts(&self) -> (&[f32], &[f32], &[f32], &[f32]) {
        let d = self.dims;
        let (w1, r) = self.dense.split_at(d.e * d.c);
        let (b1, r) = r.split_at(d.c);
        let (w2, b2) = r.split_at(d.c * d.z);
        (w1, b1, w2, b2)
    }

    /// Les traits hachés d'un texte (cases et poids), selon les dimensions de l'encodeur.
    pub fn traits_texte(&self, texte: &str) -> Vec<(u32, f32)> {
        // Une seule lecture du texte : mêmes traits que `traits` + `traits_nombres` + `traits_ordre`
        // + `traits_fonctions`, dans le même ordre (vérifié au bit près, test `lecture_unique_identique`).
        let d = self.dims;
        traits_tous(texte, d.bits, d.nombres, d.ordre, d.fonctions)
    }

    /// Les poids qui apprennent : plongements (cases × e, en f32) et couches (w1, b1, w2, b2 à plat).
    pub fn poids(&self) -> (&[f32], &[f32]) {
        (&self.emb, &self.dense)
    }

    /// Les mêmes, à modifier (la puce graphique les recopie ici).
    pub fn poids_mut(&mut self) -> (&mut Vec<f32>, &mut Vec<f32>) {
        (&mut self.emb, &mut self.dense)
    }

    pub fn passe(&self, texte: &str) -> Passe {
        assert!(self.parties.is_none(), "passe() n'existe que pour un encodeur simple (encodeur double : encoder())");
        let d = self.dims;
        let (w1, b1, w2, b2) = self.parts();
        let traits = self.traits_texte(texte);
        let s = 1.0 / traits.iter().map(|t| t.1).sum::<f32>().max(1.0).sqrt();
        let mut e = vec![0.0; d.e];
        if self.emb16.is_empty() {
            for &(f, p) in &traits {
                axpy(&mut e, p * s, &self.emb[f as usize * d.e..(f as usize + 1) * d.e]);
            }
        } else {
            for &(f, p) in &traits {
                let a = p * s;
                for (ej, &h) in e.iter_mut().zip(&self.emb16[f as usize * d.e..(f as usize + 1) * d.e]) {
                    *ej += a * f16_rapide(h);
                }
            }
        }
        let mut h = couche(b1, &e, w1);
        h.iter_mut().for_each(|x| *x = x.tanh());
        let z = couche(b2, &h, w2);
        Passe { traits, s, e, h, z }
    }

    /// Le sens d'une phrase.
    pub fn encoder(&self, texte: &str) -> Vec<f32> {
        if let Some(p) = &self.parties {
            let (a, b) = (p.0.encoder(texte), p.1.encoder(texte));
            let (na, nb) = (norme(&a), norme(&b));
            return a.iter().map(|x| x / na).chain(b.iter().map(|x| x / nb)).collect();
        }
        self.passe(texte).z
    }

    /// Octets occupés en mémoire par les poids (les deux parties pour un encodeur double).
    pub fn memoire(&self) -> usize {
        match &self.parties {
            Some(p) => p.0.memoire() + p.1.memoire(),
            None => self.emb.len() * 4 + self.emb16.len() * 2 + self.dense.len() * 4,
        }
    }

    /// Deux encodeurs bout à bout : sens de taille `a.dims.z + b.dims.z`.
    pub fn double(a: EncodeurSens, b: EncodeurSens) -> EncodeurSens {
        let dims = Dims { z: a.dims.z + b.dims.z, ..a.dims };
        EncodeurSens { dims, emb: Vec::new(), emb16: Vec::new(), dense: Vec::new(), parties: Some(Box::new((a, b))) }
    }

    /// Les deux parties d'un encodeur double.
    pub fn parties(&self) -> Option<(&EncodeurSens, &EncodeurSens)> {
        self.parties.as_ref().map(|p| (&p.0, &p.1))
    }

    /// Ajoute les gradients denses à `g` ; rend la dérivée du plongement `e`.
    fn retro(&self, p: &Passe, dz: &[f32], g: &mut [f32]) -> Vec<f32> {
        let d = self.dims;
        let (w1, _, w2, _) = self.parts();
        let (gw1, r) = g.split_at_mut(d.e * d.c);
        let (gb1, r) = r.split_at_mut(d.c);
        let (gw2, gb2) = r.split_at_mut(d.c * d.z);
        axpy(gb2, 1.0, dz);
        let mut da = vec![0.0; d.c];
        for k in 0..d.c {
            axpy(&mut gw2[k * d.z..(k + 1) * d.z], p.h[k], dz);
            da[k] = dot(&w2[k * d.z..(k + 1) * d.z], dz) * (1.0 - p.h[k] * p.h[k]);
        }
        axpy(gb1, 1.0, &da);
        let mut de = vec![0.0; d.e];
        for j in 0..d.e {
            axpy(&mut gw1[j * d.c..(j + 1) * d.c], p.e[j], &da);
            de[j] = dot(&w1[j * d.c..(j + 1) * d.c], &da);
        }
        de
    }

    /// Les poids pour l'appli : en-tête, dimensions, plongements en demi-précision, couches.
    pub fn en_octets(&self) -> Vec<u8> {
        if let Some(p) = &self.parties {
            // « PSENSD », taille de la 1re partie (u64), puis les deux parties au format simple.
            let (a, b) = (p.0.en_octets(), p.1.en_octets());
            let mut o = b"PSENSD".to_vec();
            o.extend((a.len() as u64).to_le_bytes());
            o.extend(a);
            o.extend(b);
            return o;
        }
        let d = self.dims;
        let mut o = b"PSENS1".to_vec();
        for x in [d.bits as usize | if d.nombres { 0x100 } else { 0 } | if d.ordre { 0x200 } else { 0 } | if d.fonctions { 0x400 } else { 0 }, d.e, d.c, d.z] {
            o.extend((x as u32).to_le_bytes());
        }
        o.reserve(self.emb.len().max(self.emb16.len()) * 2 + self.dense.len() * 4);
        if self.emb16.is_empty() {
            for &x in &self.emb {
                o.extend(vers_f16(x).to_le_bytes());
            }
        } else {
            for &h in &self.emb16 {
                o.extend(h.to_le_bytes());
            }
        }
        for &x in &self.dense {
            o.extend(x.to_le_bytes());
        }
        o
    }

    /// Relit des poids écrits par `en_octets` (chiffrés ou non).
    pub fn depuis_octets(o: &[u8]) -> Result<Self, String> {
        let clair = crate::coffre::ouvrir(o)?;
        let o: &[u8] = &clair;
        if o.get(..6) == Some(b"PSENSD".as_slice()) {
            let n = u64::from_le_bytes(o.get(6..14).ok_or("fichier tronqué")?.try_into().unwrap()) as usize;
            let a = Self::depuis_octets(o.get(14..14 + n).ok_or("fichier tronqué")?)?;
            let b = Self::depuis_octets(o.get(14 + n..).ok_or("fichier tronqué")?)?;
            return Ok(Self::double(a, b));
        }
        if o.get(..6) != Some(b"PSENS1".as_slice()) {
            return Err("fichier d'encodeur de sens inconnu".into());
        }
        let v: Vec<usize> = o.get(6..22).ok_or("fichier tronqué")?.chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap()) as usize).collect();
        let d = Dims { bits: (v[0] & 0xff) as u32, e: v[1], c: v[2], z: v[3], nombres: v[0] & 0x100 != 0, ordre: v[0] & 0x200 != 0, fonctions: v[0] & 0x400 != 0 };
        let (ne, nd) = (d.h() * d.e, d.n_dense());
        let corps = o.get(22..22 + ne * 2 + nd * 4).ok_or("fichier tronqué")?;
        let emb16 = corps[..ne * 2].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        let dense = corps[ne * 2..].chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
        Ok(EncodeurSens { dims: d, emb: Vec::new(), emb16, dense, parties: None })
    }
}

impl Sens for EncodeurSens {
    fn sens(&self, texte: &str) -> Vec<f32> {
        self.encoder(texte)
    }
}

/// Demi-précision → f32 sans branche (le processeur le fait par paquets) : exposant et mantisse
/// décalés puis multipliés par 2^112 (exact, sous-normaux compris), signe recopié. Identique à
/// `depuis_f16` pour tout nombre fini (vérifié sur les 65 536 valeurs dans les tests).
#[inline]
fn f16_rapide(h: u16) -> f32 {
    let v = f32::from_bits(((h & 0x7fff) as u32) << 13) * f32::from_bits(0x7780_0000);
    f32::from_bits(v.to_bits() | (((h & 0x8000) as u32) << 16))
}

/// f32 → demi-précision (arrondi au plus proche).
pub fn vers_f16(x: f32) -> u16 {
    let b = x.to_bits();
    let signe = ((b >> 16) & 0x8000) as u16;
    let exp = ((b >> 23) & 0xff) as i32;
    let mant = b & 0x7f_ffff;
    if exp == 0xff {
        return signe | 0x7c00 | if mant != 0 { 0x200 } else { 0 };
    }
    let e = exp - 127 + 15;
    if e >= 0x1f {
        return signe | 0x7c00;
    }
    if e <= 0 {
        if e < -10 {
            return signe;
        }
        let m = (mant | 0x80_0000) >> (1 - e);
        return signe | ((m + 0x1000) >> 13) as u16;
    }
    let r = ((e as u32) << 10) | (mant >> 13);
    signe | (r + ((mant >> 12) & 1)) as u16
}

pub fn depuis_f16(h: u16) -> f32 {
    let signe = ((h & 0x8000) as u32) << 16;
    let exp = ((h >> 10) & 0x1f) as u32;
    let mant = (h & 0x3ff) as u32;
    if exp == 0 {
        let v = mant as f32 / 16_777_216.0;
        return if signe != 0 { -v } else { v };
    }
    let bits = if exp == 0x1f { signe | 0x7f80_0000 | (mant << 13) } else { signe | ((exp + 127 - 15) << 23) | (mant << 13) };
    f32::from_bits(bits)
}

// ——— Prédicteur (z → 512 → z) ———

#[derive(Clone)]
pub struct Predicteur {
    z: usize,
    /// w3 (z × PRED), b3, w4 (PRED × z), b4.
    dense: Vec<f32>,
}

impl Predicteur {
    /// Un prédicteur neuf (poids au hasard) pour des sens de taille `z`.
    pub fn neuf(z: usize, graine: u64) -> Self {
        Self::nouveau(z, &mut Alea::new(graine))
    }

    fn nouveau(z: usize, a: &mut Alea) -> Self {
        let mut dense = aleatoire(z * PRED, (6.0 / (z + PRED) as f32).sqrt(), a);
        dense.extend(std::iter::repeat_n(0.0, PRED));
        dense.extend(aleatoire(PRED * z, (6.0 / (z + PRED) as f32).sqrt(), a));
        dense.extend(std::iter::repeat_n(0.0, z));
        Predicteur { z, dense }
    }
    fn parts(&self) -> (&[f32], &[f32], &[f32], &[f32]) {
        let (w3, r) = self.dense.split_at(self.z * PRED);
        let (b3, r) = r.split_at(PRED);
        let (w4, b4) = r.split_at(PRED * self.z);
        (w3, b3, w4, b4)
    }
    /// (couche cachée, prédiction).
    pub fn avant(&self, x: &[f32]) -> (Vec<f32>, Vec<f32>) {
        let z = self.z;
        let (w3, b3, w4, b4) = self.parts();
        let mut h = b3.to_vec();
        for j in 0..z {
            axpy(&mut h, x[j], &w3[j * PRED..(j + 1) * PRED]);
        }
        h.iter_mut().for_each(|v| *v = v.max(0.0));
        let mut p = b4.to_vec();
        for k in 0..PRED {
            if h[k] != 0.0 {
                axpy(&mut p, h[k], &w4[k * z..(k + 1) * z]);
            }
        }
        (h, p)
    }

    /// Le prédicteur seul, pour l'appli (≈ 1 Mo) : en-tête, `z`, couches en f32.
    pub fn en_octets(&self) -> Vec<u8> {
        let mut o = b"PPRED1".to_vec();
        o.extend((self.z as u32).to_le_bytes());
        o.extend((PRED as u32).to_le_bytes());
        for &x in &self.dense {
            o.extend(x.to_le_bytes());
        }
        o
    }

    /// Relit un prédicteur écrit par `en_octets` (chiffré ou non).
    pub fn depuis_octets(o: &[u8]) -> Result<Self, String> {
        let clair = crate::coffre::ouvrir(o)?;
        let o: &[u8] = &clair;
        if o.get(..6) != Some(b"PPRED1".as_slice()) {
            return Err("fichier de prédicteur inconnu".into());
        }
        let lu = |i: usize| o.get(i..i + 4).map(|c| u32::from_le_bytes(c.try_into().unwrap()) as usize).ok_or("fichier tronqué");
        let (z, p) = (lu(6)?, lu(10)?);
        if p != PRED {
            return Err("taille de couche cachée inattendue".into());
        }
        let n = z * PRED * 2 + PRED + z;
        let corps = o.get(14..14 + 4 * n).ok_or("fichier tronqué")?;
        Ok(Predicteur { z, dense: corps.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect() })
    }

    /// Taille du sens lu et prédit.
    pub fn z(&self) -> usize {
        self.z
    }

    /// Les poids : w3 (z × PRED), b3, w4 (PRED × z), b4.
    pub fn poids(&self) -> &[f32] {
        &self.dense
    }

    fn retro(&self, x: &[f32], h: &[f32], dp: &[f32], g: &mut [f32]) -> Vec<f32> {
        let z = self.z;
        let (w3, _, w4, _) = self.parts();
        let (gw3, r) = g.split_at_mut(z * PRED);
        let (gb3, r) = r.split_at_mut(PRED);
        let (gw4, gb4) = r.split_at_mut(PRED * z);
        axpy(gb4, 1.0, dp);
        let mut dh = vec![0.0; PRED];
        for k in 0..PRED {
            if h[k] > 0.0 {
                axpy(&mut gw4[k * z..(k + 1) * z], h[k], dp);
                dh[k] = dot(&w4[k * z..(k + 1) * z], dp);
            }
        }
        axpy(gb3, 1.0, &dh);
        let mut dx = vec![0.0; z];
        for j in 0..z {
            axpy(&mut gw3[j * PRED..(j + 1) * PRED], x[j], &dh);
            dx[j] = dot(&w3[j * PRED..(j + 1) * PRED], &dh);
        }
        dx
    }
}

// ——— Adam ———

#[derive(Clone)]
struct Adam {
    m: Vec<f32>,
    v: Vec<f32>,
    t: i32,
}

impl Adam {
    fn new(n: usize) -> Self {
        Adam { m: vec![0.0; n], v: vec![0.0; n], t: 0 }
    }
    fn pas(&mut self, w: &mut [f32], g: &[f32], lr: f32) {
        self.t += 1;
        let (b1, b2) = (0.9f32, 0.999f32);
        let (c1, c2) = (1.0 - b1.powi(self.t), 1.0 - b2.powi(self.t));
        for i in 0..w.len() {
            self.m[i] = b1 * self.m[i] + (1.0 - b1) * g[i];
            self.v[i] = b2 * self.v[i] + (1.0 - b2) * g[i] * g[i];
            w[i] -= lr * (self.m[i] / c1) / ((self.v[i] / c2).sqrt() + 1e-8);
        }
    }
}

// ——— Pertes ———

/// Gardes VICReg sur un lot de sens : écart-type de chaque nombre ≥ 1, covariances → 0.
/// Rend (perte, écart-type moyen, dérivées).
fn gardes(zs: &[&[f32]], l_var: f32, l_cov: f32) -> (f32, f32, Vec<Vec<f32>>) {
    let b = zs.len();
    let di = zs.first().map_or(0, |z| z.len());
    let mut d = vec![vec![0f32; di]; b];
    if b < 2 {
        return (0.0, 0.0, d);
    }
    let mut m = vec![0f32; di];
    for x in zs {
        axpy(&mut m, 1.0 / b as f32, x);
    }
    let c: Vec<Vec<f32>> = zs.iter().map(|x| x.iter().zip(&m).map(|(a, b)| a - b).collect()).collect();
    let mut perte = 0.0;
    let mut ecart_moyen = 0.0;
    for j in 0..di {
        let var = c.iter().map(|x| x[j] * x[j]).sum::<f32>() / (b - 1) as f32;
        let ecart = (var + 1e-4).sqrt();
        ecart_moyen += ecart / di as f32;
        if ecart < 1.0 {
            perte += l_var * (1.0 - ecart) / di as f32;
            let coef = -l_var / di as f32 / ecart / (b - 1) as f32;
            for (k, x) in c.iter().enumerate() {
                d[k][j] += coef * x[j];
            }
        }
    }
    // Covariance, sur tous les cœurs (lignes de la matrice réparties).
    let lignes: Vec<usize> = (0..di).collect();
    let cov: Vec<Vec<f32>> = en_parallele(&lignes, |&i| {
        let mut l = vec![0f32; di];
        for x in &c {
            axpy(&mut l, x[i] / (b - 1) as f32, x);
        }
        l
    });
    for (i, l) in cov.iter().enumerate() {
        for (j, v) in l.iter().enumerate() {
            if i != j {
                perte += l_cov * v * v / di as f32;
            }
        }
    }
    let coef = l_cov * 4.0 / (di as f32 * (b - 1) as f32);
    let derivees: Vec<Vec<f32>> = en_parallele(&c, |x| {
        let mut s = vec![0f32; di];
        for (i, l) in cov.iter().enumerate() {
            s[i] = dot(l, x) - l[i] * x[i];
        }
        s.iter().map(|v| coef * v).collect()
    });
    for (dk, s) in d.iter_mut().zip(derivees) {
        axpy(dk, 1.0, &s);
    }
    (perte, ecart_moyen, d)
}

/// Anti-doublon entre deux encodeurs : covariances croisées entre le sens `z2` (qui apprend) et
/// le sens `z1` d'un partenaire figé, chaque nombre de `z1` ramené à moyenne 0 et écart-type 1.
/// Perte `l · Σ cov(z2_i, z1_j)² / dim(z1)` ; rend (perte, dérivées sur z2).
fn decorreler(z2: &[&[f32]], z1: &[Vec<f32>], l: f32) -> (f32, Vec<Vec<f32>>) {
    let n = z2.len();
    let (d2, d1) = (z2.first().map_or(0, |z| z.len()), z1.first().map_or(0, |z| z.len()));
    if n < 2 || d1 == 0 {
        return (0.0, vec![vec![0.0; d2]; n]);
    }
    let mut m2 = vec![0f32; d2];
    for z in z2 {
        axpy(&mut m2, 1.0 / n as f32, z);
    }
    let mut m1 = vec![0f32; d1];
    for z in z1 {
        axpy(&mut m1, 1.0 / n as f32, z);
    }
    let c2: Vec<Vec<f32>> = z2.iter().map(|z| z.iter().zip(&m2).map(|(a, b)| a - b).collect()).collect();
    let mut c1: Vec<Vec<f32>> = z1.iter().map(|z| z.iter().zip(&m1).map(|(a, b)| a - b).collect()).collect();
    for j in 0..d1 {
        let e = (c1.iter().map(|x| x[j] * x[j]).sum::<f32>() / (n - 1) as f32).sqrt().max(1e-4);
        c1.iter_mut().for_each(|x| x[j] /= e);
    }
    // C (d2 × d1), lignes réparties sur les cœurs.
    let lignes: Vec<usize> = (0..d2).collect();
    let cov: Vec<Vec<f32>> = en_parallele(&lignes, |&i| {
        let mut ligne = vec![0f32; d1];
        for k in 0..n {
            axpy(&mut ligne, c2[k][i] / (n - 1) as f32, &c1[k]);
        }
        ligne
    });
    let perte: f32 = l * cov.iter().flatten().map(|x| x * x).sum::<f32>() / d1 as f32;
    let coef = 2.0 * l / (d1 as f32 * (n - 1) as f32);
    let rangs: Vec<usize> = (0..n).collect();
    let d: Vec<Vec<f32>> = en_parallele(&rangs, |&k| (0..d2).map(|i| coef * dot(&cov[i], &c1[k])).collect());
    (perte, d)
}

/// Redondance entre deux sens calculés sur les mêmes phrases : moyenne des |corrélations|
/// croisées, et part des nombres de `b` dont la meilleure corrélation avec un nombre de `a`
/// dépasse 0,5 (proche de 1 : `b` répète `a`).
pub fn redondance(a: &[Vec<f32>], b: &[Vec<f32>]) -> (f64, f64) {
    let n = a.len().min(b.len());
    if n < 3 {
        return (0.0, 0.0);
    }
    let norme_cols = |v: &[Vec<f32>]| -> Vec<Vec<f32>> {
        let d = v[0].len();
        let mut c: Vec<Vec<f32>> = v[..n].to_vec();
        for j in 0..d {
            let m = c.iter().map(|x| x[j]).sum::<f32>() / n as f32;
            let e = (c.iter().map(|x| (x[j] - m).powi(2)).sum::<f32>() / n as f32).sqrt().max(1e-6);
            c.iter_mut().for_each(|x| x[j] = (x[j] - m) / e);
        }
        c
    };
    let (ca, cb) = (norme_cols(a), norme_cols(b));
    let (da, db) = (ca[0].len(), cb[0].len());
    let cols: Vec<usize> = (0..db).collect();
    let r: Vec<(f64, f64)> = en_parallele(&cols, |&i| {
        let (mut somme, mut max) = (0f64, 0f64);
        for j in 0..da {
            let c = (0..n).map(|k| (ca[k][j] * cb[k][i]) as f64).sum::<f64>().abs() / n as f64;
            somme += c;
            max = max.max(c);
        }
        (somme / da as f64, max)
    });
    (r.iter().map(|x| x.0).sum::<f64>() / db as f64, r.iter().filter(|x| x.1 > 0.5).count() as f64 / db as f64)
}

/// InfoNCE symétrique entre `za[i]` et `zb[i]` (les autres paires du lot servent de
/// contre-exemples), au cosinus divisé par `tau`. `zneg` : contre-exemples de plus, seulement
/// du côté des lignes (pour a). Rend (perte, part des paires retrouvées dans le lot, dérivées
/// sur za, sur zb, sur zneg).
#[allow(clippy::type_complexity)]
fn info_nce(za: &[&[f32]], zb: &[&[f32]], zneg: &[&[f32]], tau: f32) -> (f32, f32, Vec<Vec<f32>>, Vec<Vec<f32>>, Vec<Vec<f32>>) {
    let (n, m) = (za.len(), zneg.len());
    let dim = za.first().map_or(0, |z| z.len());
    if n < 2 {
        return (0.0, 0.0, vec![vec![0.0; dim]; n], vec![vec![0.0; dim]; n], vec![vec![0.0; dim]; m]);
    }
    let unit = |z: &[f32]| -> (Vec<f32>, f32) {
        let nz = norme(z);
        (z.iter().map(|x| x / nz).collect(), nz)
    };
    let ua: Vec<(Vec<f32>, f32)> = za.iter().map(|z| unit(z)).collect();
    // Colonnes : les b puis les contre-exemples de plus.
    let ub: Vec<(Vec<f32>, f32)> = zb.iter().chain(zneg.iter()).map(|z| unit(z)).collect();
    let nc = n + m;
    let rangs: Vec<usize> = (0..n).collect();
    let s: Vec<Vec<f32>> = en_parallele(&rangs, |&i| ub.iter().map(|v| dot(&ua[i].0, &v.0) / tau).collect());
    let softmax = |l: &mut Vec<f32>| {
        let mx = l.iter().cloned().fold(f32::MIN, f32::max);
        l.iter_mut().for_each(|x| *x = (*x - mx).exp());
        let t: f32 = l.iter().sum();
        l.iter_mut().for_each(|x| *x /= t);
    };
    let mut pr = s.clone();
    pr.iter_mut().for_each(softmax);
    let mut pc: Vec<Vec<f32>> = (0..n).map(|j| (0..n).map(|i| s[i][j]).collect()).collect();
    pc.iter_mut().for_each(softmax);
    let mut perte = 0.0;
    let mut justes = 0;
    for i in 0..n {
        perte -= (pr[i][i].max(1e-12).ln() + pc[i][i].max(1e-12).ln()) / (2 * n) as f32;
        if (0..nc).all(|j| j == i || s[i][j] < s[i][i]) {
            justes += 1;
        }
    }
    // dS[i][j] = ((pr - δ) + (pc - δ)) / 2n (pc seulement sur les n premières colonnes).
    let ds: Vec<Vec<f32>> = (0..n)
        .map(|i| (0..nc).map(|j| (pr[i][j] + if j < n { pc[j][i] } else { 0.0 } - if i == j { 2.0 } else { 0.0 }) / (2 * n) as f32).collect())
        .collect();
    let retour = |u: &[f32], nz: f32, du: &[f32]| -> Vec<f32> {
        let p = dot(u, du);
        u.iter().zip(du).map(|(ui, di)| (di - ui * p) / nz).collect()
    };
    let da: Vec<Vec<f32>> = en_parallele(&rangs, |&i| {
        let mut du = vec![0f32; dim];
        for j in 0..nc {
            axpy(&mut du, ds[i][j] / tau, &ub[j].0);
        }
        retour(&ua[i].0, ua[i].1, &du)
    });
    let colonnes: Vec<usize> = (0..nc).collect();
    let mut db: Vec<Vec<f32>> = en_parallele(&colonnes, |&j| {
        let mut dv = vec![0f32; dim];
        for i in 0..n {
            axpy(&mut dv, ds[i][j] / tau, &ua[i].0);
        }
        retour(&ub[j].0, ub[j].1, &dv)
    });
    let dneg = db.split_off(n);
    (perte, justes as f32 / n as f32, da, db, dneg)
}

// ——— Le prédicteur seul, encodeur figé ———

/// Réapprendre le prédicteur sans toucher l'encodeur (session prédicteur, 24/11) : l'encodeur
/// installé sert à l'aiguilleur, à la bibliothèque et aux classeurs, il ne doit pas bouger.
/// Les sens sont calculés d'avance ; chaque pas : InfoNCE entre les suites prédites et les
/// vraies suites du lot (les autres suites du lot sont les contre-exemples).
pub struct ApprentiPredicteur {
    pub pred: Predicteur,
    adam: Adam,
}

impl ApprentiPredicteur {
    pub fn nouveau(pred: Predicteur) -> Self {
        let n = pred.dense.len();
        ApprentiPredicteur { pred, adam: Adam::new(n) }
    }

    /// Un pas sur un lot : `xs` sens des contextes, `ts` sens des vraies suites. Rend (perte,
    /// part des suites retrouvées dans le lot).
    pub fn pas(&mut self, xs: &[&[f32]], ts: &[&[f32]], tau: f32, lr: f32) -> (f32, f32) {
        let pred = &self.pred;
        let rangs: Vec<usize> = (0..xs.len()).collect();
        let avants: Vec<(Vec<f32>, Vec<f32>)> = en_parallele(&rangs, |&i| pred.avant(xs[i]));
        let ps: Vec<&[f32]> = avants.iter().map(|a| a.1.as_slice()).collect();
        let (perte, justes, dps, _, _) = info_nce(&ps, ts, &[], tau);
        let n = pred.dense.len();
        let morceaux: Vec<Vec<usize>> = rangs.chunks(xs.len().div_ceil(coeurs()).max(1)).map(|c| c.to_vec()).collect();
        let gs: Vec<Vec<f32>> = en_parallele(&morceaux, |m| {
            let mut g = vec![0.0; n];
            for &i in m {
                pred.retro(xs[i], &avants[i].0, &dps[i], &mut g);
            }
            g
        });
        let mut g = vec![0.0; n];
        for x in &gs {
            axpy(&mut g, 1.0, x);
        }
        self.adam.pas(&mut self.pred.dense, &g, lr);
        (perte, justes)
    }
}

// ——— L'état d'apprentissage ———

/// Les réglages du pré-entraînement.
#[derive(Clone, Debug)]
pub struct Reglages {
    pub lr: f32,
    pub lr_plongements: f32,
    pub tau: f32,
    pub ema: f32,
    pub poids_jepa: f32,
    pub poids_var: f32,
    pub poids_cov: f32,
    pub poids_variantes: f32,
    pub poids_traductions: f32,
    pub poids_nombres: f32,
    pub poids_enseignant: f32,
    /// Anti-doublon : covariances croisées avec le partenaire figé poussées vers 0.
    pub poids_doublon: f32,
    /// Phrase suivante apprise par contraste (InfoNCE) au lieu de 1 − cos.
    pub jepa_contraste: bool,
    /// Pas de montée du taux au début.
    pub chauffe: u64,
    /// Nombre total de pas (le taux décroît en cosinus jusqu'à 10 %).
    pub total: u64,
    /// Variantes et traductions : sens gardés des lots précédents, ajoutés comme contre-exemples
    /// (0 = seulement ceux du lot). Plus de contre-exemples sans lot plus grand.
    pub file_negatifs: usize,
}

impl Default for Reglages {
    fn default() -> Self {
        Reglages {
            lr: 1e-3,
            lr_plongements: 0.05,
            tau: 0.05,
            ema: 0.998,
            poids_jepa: 1.0,
            poids_var: 1.0,
            poids_cov: 0.04,
            poids_variantes: 1.0,
            poids_traductions: 1.0,
            poids_nombres: 0.5,
            poids_enseignant: 1.0,
            poids_doublon: 0.0,
            jepa_contraste: false,
            chauffe: 300,
            total: 20_000,
            file_negatifs: 0,
        }
    }
}

impl Reglages {
    /// Le facteur du taux au pas `pas` (montée puis décroissance en cosinus).
    pub fn facteur(&self, pas: u64) -> f32 {
        if pas < self.chauffe {
            return (pas + 1) as f32 / self.chauffe as f32;
        }
        let x = ((pas - self.chauffe) as f32 / (self.total.saturating_sub(self.chauffe)).max(1) as f32).min(1.0);
        0.1 + 0.9 * 0.5 * (1.0 + (std::f32::consts::PI * x).cos())
    }
}

/// Un lot : paires (phrase, suivante), (variante, variante), (phrase, traduction).
#[derive(Default)]
pub struct Lot {
    pub suivantes: Vec<(String, String)>,
    pub variantes: Vec<(String, String)>,
    pub traductions: Vec<(String, String)>,
    /// (phrase, même phrase avec d'autres nombres de même sorte, phrase où la sorte d'un nombre change).
    pub nombres: Vec<(String, String, String)>,
    /// (phrase, sens donné par un grand encodeur « enseignant », même taille que z) : distillation.
    pub enseignant: Vec<(String, Vec<f32>)>,
}

/// Les mesures d'un pas.
#[derive(Clone, Copy, Debug, Default)]
pub struct Bilan {
    pub jepa: f32,
    pub gardes: f32,
    pub ecart: f32,
    pub variantes: f32,
    pub traductions: f32,
    pub lot_variantes: f32,
    pub lot_traductions: f32,
    pub nombres: f32,
    pub lot_nombres: f32,
    pub enseignant: f32,
    pub lot_enseignant: f32,
    pub doublon: f32,
}

/// Un autre calcul du pas d'apprentissage (la puce graphique du Mac, dans `outils/puce-sens`,
/// qui garde les poids chez elle) : installé, il remplace `Etat::etape` sur ce fil.
/// Les gros calculs des pertes d'un pas. `Processeur` les fait sur tous les cœurs ; la puce
/// graphique (`outils/puce-sens`) peut les faire à sa place.
pub trait CalculPertes {
    /// JEPA : prédire le sens (cible) de la phrase suivante. Rend (gradient du prédicteur,
    /// dérivée de chaque sens, perte moyenne 1 − cos).
    fn jepa(&mut self, pred: &Predicteur, zs: &[&[f32]], cibles: &[Vec<f32>], r: &Reglages) -> (Vec<f32>, Vec<Vec<f32>>, f32);
    /// InfoNCE symétrique (voir `info_nce`).
    fn info_nce(&mut self, za: &[&[f32]], zb: &[&[f32]], zneg: &[&[f32]], tau: f32) -> (f32, f32, Vec<Vec<f32>>, Vec<Vec<f32>>, Vec<Vec<f32>>);
    /// Gardes VICReg (voir `gardes`).
    fn gardes(&mut self, zs: &[&[f32]], l_var: f32, l_cov: f32) -> (f32, f32, Vec<Vec<f32>>);
}

/// Les pertes sur le processeur.
pub struct Processeur;

impl CalculPertes for Processeur {
    fn info_nce(&mut self, za: &[&[f32]], zb: &[&[f32]], zneg: &[&[f32]], tau: f32) -> (f32, f32, Vec<Vec<f32>>, Vec<Vec<f32>>, Vec<Vec<f32>>) {
        info_nce(za, zb, zneg, tau)
    }
    fn gardes(&mut self, zs: &[&[f32]], l_var: f32, l_cov: f32) -> (f32, f32, Vec<Vec<f32>>) {
        gardes(zs, l_var, l_cov)
    }
    fn jepa(&mut self, pred: &Predicteur, zs: &[&[f32]], cibles: &[Vec<f32>], r: &Reglages) -> (Vec<f32>, Vec<Vec<f32>>, f32) {
        let ns = zs.len();
        let rangs: Vec<usize> = (0..ns).collect();
        // Variante contrastive : la prédiction doit retrouver le sens (cible) de SA phrase
        // suivante parmi celles des autres suites du lot (InfoNCE), au lieu de seulement s'en
        // approcher (1 − cos). Dérivées sur les prédictions calculées d'avance.
        let dps: Option<(f32, Vec<Vec<f32>>)> = r.jepa_contraste.then(|| {
            let ps: Vec<Vec<f32>> = en_parallele(&rangs, |&i| pred.avant(zs[i]).1);
            let pr: Vec<&[f32]> = ps.iter().map(|v| v.as_slice()).collect();
            let tr: Vec<&[f32]> = cibles.iter().map(|v| v.as_slice()).collect();
            let (l, _, da, _, _) = info_nce(&pr, &tr, &[], r.tau);
            (l, da)
        });
        let dps = &dps;
        let morceaux: Vec<Vec<usize>> = rangs.chunks(ns.div_ceil(coeurs())).map(|c| c.to_vec()).collect();
        let resultats: Vec<(Vec<f32>, Vec<(usize, Vec<f32>)>, f32)> = std::thread::scope(|s| {
            let fils: Vec<_> = morceaux
                .iter()
                .map(|m| {
                    let cibles = &cibles;
                    s.spawn(move || {
                        let mut g = vec![0.0; pred.dense.len()];
                        let mut sorties = Vec::new();
                        let mut perte = 0.0;
                        for &i in m {
                            let x = zs[i];
                            let (h, p) = pred.avant(x);
                            let t = &cibles[i];
                            let (np, nt_) = (norme(&p), norme(t));
                            let c = dot(&p, t) / (np * nt_);
                            perte += 1.0 - c;
                            let dp: Vec<f32> = match dps {
                                Some((_, da)) => da[i].iter().map(|x| r.poids_jepa * x).collect(),
                                None => (0..p.len()).map(|k| -r.poids_jepa * (t[k] / (nt_ * np) - c * p[k] / (np * np)) / ns as f32).collect(),
                            };
                            sorties.push((i, pred.retro(x, &h, &dp, &mut g)));
                        }
                        (g, sorties, perte)
                    })
                })
                .collect();
            fils.into_iter().map(|f| f.join().expect("fil JEPA")).collect()
        });
        let mut g_pred = vec![0.0; pred.dense.len()];
        let mut jepa = 0.0;
        let mut dz = vec![vec![0.0; pred.z]; ns];
        for (g, sorties, perte) in resultats {
            axpy(&mut g_pred, 1.0, &g);
            jepa += perte / ns as f32;
            for (i, dx) in sorties {
                axpy(&mut dz[i], 1.0, &dx);
            }
        }
        (g_pred, dz, jepa)
    }
}

pub trait Calcul {
    /// Fait le pas, comme `Etat::etape`.
    fn etape(&mut self, etat: &mut Etat, lot: &Lot, r: &Reglages) -> Bilan;
    /// Recopie ses poids dans `etat` (encodeur, encodeur cible, Adagrad).
    fn rendre(&mut self, etat: &mut Etat);
}

thread_local! {
    static CALCUL: std::cell::RefCell<Option<Box<dyn Calcul>>> = const { std::cell::RefCell::new(None) };
}

/// Installe un autre calcul du pas (sur ce fil).
pub fn installer_calcul(c: Box<dyn Calcul>) {
    CALCUL.with(|x| *x.borrow_mut() = Some(c));
}

pub struct Etat {
    pub enc: EncodeurSens,
    pub cible: EncodeurSens,
    pub pred: Predicteur,
    /// Adagrad : somme des carrés moyens des gradients, une par ligne de plongement.
    acc: Vec<f32>,
    adam_enc: Adam,
    adam_pred: Adam,
    pub pas: u64,
    pub phrases: u64,
    /// Encodeur partenaire figé (le 1er des deux encodeurs bout à bout) : avec
    /// `Reglages::poids_doublon`, celui-ci apprend à ne pas répéter ce que le partenaire sait déjà.
    pub partenaire: Option<std::sync::Arc<EncodeurSens>>,
    /// Les sens gardés pour `Reglages::file_negatifs` (variantes, traductions), les plus récents à la fin.
    negatifs: std::sync::Mutex<[Vec<Vec<f32>>; 2]>,
}

impl Etat {
    pub fn nouveau(d: Dims, graine: u64) -> Self {
        let enc = EncodeurSens::nouveau(d, graine);
        let mut a = Alea::new(graine ^ 0x5eed);
        let pred = Predicteur::nouveau(d.z, &mut a);
        Etat {
            cible: enc.clone(),
            acc: vec![0.0; d.h()],
            adam_enc: Adam::new(d.n_dense()),
            adam_pred: Adam::new(pred.dense.len()),
            enc,
            pred,
            pas: 0,
            phrases: 0,
            partenaire: None,
            negatifs: Default::default(),
        }
    }

    /// Le sens de la phrase suivante, deviné.
    pub fn predire_suivante(&self, texte: &str) -> Vec<f32> {
        self.pred.avant(&self.enc.encoder(texte)).1
    }

    /// Les textes d'un lot lus par l'encodeur : [suivantes.0 | variantes.0 | variantes.1 |
    /// traductions.0 | traductions.1 | nombres (×3) | enseignant], puis ceux lus par l'encodeur
    /// cible (les phrases suivantes).
    pub fn textes_du_lot(lot: &Lot) -> (Vec<&str>, Vec<&str>) {
        let (ns, nv, nt) = (lot.suivantes.len(), lot.variantes.len(), lot.traductions.len());
        let mut textes: Vec<&str> = Vec::with_capacity(ns + 2 * nv + 2 * nt);
        textes.extend(lot.suivantes.iter().map(|p| p.0.as_str()));
        for v in [&lot.variantes, &lot.traductions] {
            textes.extend(v.iter().map(|p| p.0.as_str()));
            textes.extend(v.iter().map(|p| p.1.as_str()));
        }
        for k in 0..3 {
            textes.extend(lot.nombres.iter().map(|t| match k { 0 => t.0.as_str(), 1 => t.1.as_str(), _ => t.2.as_str() }));
        }
        textes.extend(lot.enseignant.iter().map(|t| t.0.as_str()));
        (textes, lot.suivantes.iter().map(|p| p.1.as_str()).collect())
    }

    /// Les pertes d'un pas, à partir des sens `zs` des `textes` (ordre de `textes_du_lot`) et des
    /// sens `cibles` des phrases suivantes : rend les dérivées de chaque sens, le gradient du
    /// prédicteur et le bilan. Le prédicteur et le partenaire calculent sur le processeur.
    pub fn pertes(&self, lot: &Lot, r: &Reglages, textes: &[&str], zs: &[&[f32]], cibles: &[Vec<f32>]) -> (Vec<Vec<f32>>, Vec<f32>, Bilan) {
        self.pertes_avec(&mut Processeur, lot, r, textes, zs, cibles)
    }

    /// Comme `pertes`, les gros calculs (prédicteur, InfoNCE, gardes) confiés à `calc`.
    pub fn pertes_avec(&self, calc: &mut dyn CalculPertes, lot: &Lot, r: &Reglages, textes: &[&str], zs: &[&[f32]], cibles: &[Vec<f32>]) -> (Vec<Vec<f32>>, Vec<f32>, Bilan) {
        let d = self.enc.dims;
        let (ns, nv, nt) = (lot.suivantes.len(), lot.variantes.len(), lot.traductions.len());
        let (nn, ne) = (lot.nombres.len(), lot.enseignant.len());
        let mut dz: Vec<Vec<f32>> = vec![vec![0.0; d.z]; zs.len()];
        let mut bilan = Bilan::default();
        // (a) JEPA : prédire la suivante, plus les gardes VICReg.
        let mut g_pred = vec![0.0; self.pred.dense.len()];
        if ns > 0 {
            let (g, dxs, perte) = calc.jepa(&self.pred, &zs[..ns], cibles, r);
            g_pred = g;
            bilan.jepa = perte;
            for (i, dx) in dxs.iter().enumerate() {
                axpy(&mut dz[i], 1.0, dx);
            }
            let (pg, ecart, dg) = calc.gardes(&zs[..ns], r.poids_var, r.poids_cov);
            bilan.gardes = pg;
            bilan.ecart = ecart;
            for (i, g) in dg.iter().enumerate() {
                axpy(&mut dz[i], 1.0, g);
            }
        }
        // (b), (c) : InfoNCE sur les variantes et les traductions.
        let mut debut = ns;
        for (n, poids, perte, lot_juste) in [
            (nv, r.poids_variantes, &mut bilan.variantes, &mut bilan.lot_variantes),
            (nt, r.poids_traductions, &mut bilan.traductions, &mut bilan.lot_traductions),
        ] {
            if n > 0 {
                let za: Vec<&[f32]> = zs[debut..debut + n].to_vec();
                let zb: Vec<&[f32]> = zs[debut + n..debut + 2 * n].to_vec();
                let (l, j, da, db, _) = if r.file_negatifs > 0 {
                    let mut file = self.negatifs.lock().expect("file des contre-exemples");
                    let f = &mut file[usize::from(debut > ns)];
                    let neg: Vec<&[f32]> = f.iter().map(|v| v.as_slice()).collect();
                    let res = calc.info_nce(&za, &zb, &neg, r.tau);
                    f.extend(zb.iter().map(|z| z.to_vec()));
                    let trop = f.len().saturating_sub(r.file_negatifs);
                    f.drain(..trop);
                    res
                } else {
                    calc.info_nce(&za, &zb, &[], r.tau)
                };
                *perte = l;
                *lot_juste = j;
                for i in 0..n {
                    axpy(&mut dz[debut + i], poids, &da[i]);
                    axpy(&mut dz[debut + n + i], poids, &db[i]);
                }
            }
            debut += 2 * n;
        }
        // (d) Nombres : la même phrase avec d'autres nombres de même sorte est la bonne paire ;
        // la phrase où la sorte change est un contre-exemple difficile.
        if nn > 0 {
            let z = |k: usize| -> Vec<&[f32]> { zs[debut + k * nn..debut + (k + 1) * nn].to_vec() };
            let (l, j, da, db, dc) = calc.info_nce(&z(0), &z(1), &z(2), r.tau);
            bilan.nombres = l;
            bilan.lot_nombres = j;
            for i in 0..nn {
                axpy(&mut dz[debut + i], r.poids_nombres, &da[i]);
                axpy(&mut dz[debut + nn + i], r.poids_nombres, &db[i]);
                axpy(&mut dz[debut + 2 * nn + i], r.poids_nombres, &dc[i]);
            }
        }
        // (f) Anti-doublon : ce que dit cet encodeur ne doit pas se déduire linéairement de ce que
        // dit le partenaire figé (covariances croisées → 0, sur toutes les phrases lues du lot).
        if let Some(part) = &self.partenaire
            && r.poids_doublon > 0.0
        {
            let z1: Vec<Vec<f32>> = en_parallele(textes, |t| part.encoder(t));
            let z2: Vec<&[f32]> = zs.to_vec();
            let (l, d2) = decorreler(&z2, &z1, r.poids_doublon);
            bilan.doublon = l;
            for (i, g) in d2.iter().enumerate() {
                axpy(&mut dz[i], 1.0, g);
            }
        }
        // (e) Distillation : le sens de chaque phrase doit retrouver celui que lui donne l'enseignant
        // (fixe) parmi ceux des autres phrases du lot (InfoNCE ; seul l'élève apprend).
        let debut_e = debut + 3 * nn;
        if ne > 0 && lot.enseignant[0].1.len() == d.z {
            let za: Vec<&[f32]> = zs[debut_e..debut_e + ne].to_vec();
            let zt: Vec<&[f32]> = lot.enseignant.iter().map(|t| t.1.as_slice()).collect();
            let (l, j, da, _, _) = calc.info_nce(&za, &zt, &[], r.tau);
            bilan.enseignant = l;
            bilan.lot_enseignant = j;
            for i in 0..ne {
                axpy(&mut dz[debut_e + i], r.poids_enseignant, &da[i]);
            }
        }

        (dz, g_pred, bilan)
    }

    /// Fait un pas d'Adam sur le prédicteur (gradient `g`, taux `lr`).
    pub fn pas_predicteur(&mut self, g: &[f32], lr: f32) {
        self.adam_pred.pas(&mut self.pred.dense, g, lr);
    }

    /// Les sommes Adagrad, une par ligne de plongement.
    pub fn adagrad_mut(&mut self) -> &mut Vec<f32> {
        &mut self.acc
    }

    /// Remet à jour l'état sur le processeur quand un autre calcul (la puce) fait les pas :
    /// à appeler avant de lire ou d'écrire les poids. Sans effet sinon.
    pub fn a_jour(&mut self) {
        CALCUL.with(|c| {
            if let Some(c) = c.borrow_mut().as_mut() {
                c.rendre(self);
            }
        });
    }

    /// Un pas d'apprentissage sur un lot.
    pub fn etape(&mut self, lot: &Lot, r: &Reglages) -> Bilan {
        // Un autre calcul installé (la puce graphique, `outils/puce-sens`) fait le pas à la place.
        if let Some(b) = CALCUL.with(|c| c.borrow_mut().as_mut().map(|c| c.etape(self, lot, r))) {
            return b;
        }
        let d = self.enc.dims;
        let (textes, cibles_textes) = Self::textes_du_lot(lot);
        let enc = &self.enc;
        let passes: Vec<Passe> = en_parallele(&textes, |t| enc.passe(t));
        let cible = &self.cible;
        let cibles: Vec<Vec<f32>> = en_parallele(&cibles_textes, |t| cible.encoder(t));
        let zs: Vec<&[f32]> = passes.iter().map(|p| p.z.as_slice()).collect();
        let (dz, g_pred, bilan) = self.pertes(lot, r, &textes, &zs, &cibles);

        // Rétropropagation dans l'encodeur, sur tous les cœurs.
        let taille = passes.len().div_ceil(coeurs()).max(1);
        let nd = d.n_dense();
        let resultats: Vec<(Vec<f32>, Vec<Vec<f32>>)> = std::thread::scope(|s| {
            let fils: Vec<_> = passes
                .chunks(taille)
                .zip(dz.chunks(taille))
                .map(|(ps, ds)| {
                    s.spawn(move || {
                        let mut g = vec![0.0; nd];
                        let des: Vec<Vec<f32>> = ps.iter().zip(ds).map(|(p, d)| enc.retro(p, d, &mut g)).collect();
                        (g, des)
                    })
                })
                .collect();
            fils.into_iter().map(|f| f.join().expect("fil de rétropropagation")).collect()
        });
        let mut g_enc = vec![0.0; nd];
        let mut des: Vec<Vec<f32>> = Vec::with_capacity(passes.len());
        for (g, d_) in resultats {
            axpy(&mut g_enc, 1.0, &g);
            des.extend(d_);
        }
        let f = r.facteur(self.pas);
        self.adam_enc.pas(&mut self.enc.dense, &g_enc, r.lr * f);
        self.adam_pred.pas(&mut self.pred.dense, &g_pred, r.lr * f);

        // Plongements : Adagrad ligne par ligne, lignes réparties entre les cœurs par tranches.
        let lr_e = r.lr_plongements * f;
        let e = d.e;
        let fils = coeurs();
        let lignes_par = d.h().div_ceil(fils);
        let (passes, des) = (&passes, &des);
        std::thread::scope(|s| {
            for (t, (emb, acc)) in self.enc.emb.chunks_mut(lignes_par * e).zip(self.acc.chunks_mut(lignes_par)).enumerate() {
                s.spawn(move || {
                    let (bas, haut) = ((t * lignes_par) as u32, ((t + 1) * lignes_par) as u32);
                    let mut entrees: Vec<(u32, u32, f32)> = Vec::new();
                    for (i, p) in passes.iter().enumerate() {
                        for &(f, poids) in &p.traits {
                            if f >= bas && f < haut {
                                entrees.push((f, i as u32, poids * p.s));
                            }
                        }
                    }
                    entrees.sort_unstable_by_key(|x| x.0);
                    let mut g = vec![0f32; e];
                    let mut k = 0;
                    while k < entrees.len() {
                        let f = entrees[k].0;
                        g.iter_mut().for_each(|x| *x = 0.0);
                        while k < entrees.len() && entrees[k].0 == f {
                            axpy(&mut g, entrees[k].2, &des[entrees[k].1 as usize]);
                            k += 1;
                        }
                        let l = (f - bas) as usize;
                        acc[l] += dot(&g, &g) / e as f32;
                        let pas = lr_e / (acc[l].sqrt() + 1e-6);
                        axpy(&mut emb[l * e..(l + 1) * e], -pas, &g);
                    }
                });
            }
        });

        // Encodeur cible : moyenne glissante (plongements tous les 8 pas).
        self.pas += 1;
        self.phrases += (textes.len() + cibles_textes.len()) as u64;
        let tau = r.ema;
        for (c, s) in self.cible.dense.iter_mut().zip(&self.enc.dense) {
            *c = tau * *c + (1.0 - tau) * s;
        }
        if self.pas % 8 == 0 {
            let t8 = tau.powi(8);
            let morceau = self.enc.emb.len().div_ceil(fils);
            std::thread::scope(|s| {
                for (c, o) in self.cible.emb.chunks_mut(morceau).zip(self.enc.emb.chunks(morceau)) {
                    s.spawn(move || {
                        for (ci, oi) in c.iter_mut().zip(o) {
                            *ci = t8 * *ci + (1.0 - t8) * oi;
                        }
                    });
                }
            });
        }
        bilan
    }

    /// Tout l'état (pour reprendre), à plat : encodeur, cible, prédicteur, Adagrad.
    pub fn en_octets(&self) -> Vec<u8> {
        let d = self.enc.dims;
        let mut o = b"PSETAT1".to_vec();
        for x in [d.bits as usize | if d.nombres { 0x100 } else { 0 } | if d.ordre { 0x200 } else { 0 } | if d.fonctions { 0x400 } else { 0 }, d.e, d.c, d.z] {
            o.extend((x as u32).to_le_bytes());
        }
        o.extend(self.pas.to_le_bytes());
        o.extend(self.phrases.to_le_bytes());
        for v in [&self.enc.emb, &self.enc.dense, &self.cible.emb, &self.cible.dense, &self.pred.dense, &self.acc] {
            o.reserve(v.len() * 4);
            for x in v.iter() {
                o.extend(x.to_le_bytes());
            }
        }
        o
    }

    pub fn depuis_octets(o: &[u8]) -> Result<Self, String> {
        let clair = crate::coffre::ouvrir(o)?;
        let o: &[u8] = &clair;
        if o.get(..7) != Some(b"PSETAT1".as_slice()) {
            return Err("état de pré-entraînement inconnu".into());
        }
        let v: Vec<usize> = o.get(7..23).ok_or("fichier tronqué")?.chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap()) as usize).collect();
        let d = Dims { bits: (v[0] & 0xff) as u32, e: v[1], c: v[2], z: v[3], nombres: v[0] & 0x100 != 0, ordre: v[0] & 0x200 != 0, fonctions: v[0] & 0x400 != 0 };
        let mut etat = Etat::nouveau(d, 0);
        etat.pas = u64::from_le_bytes(o.get(23..31).ok_or("fichier tronqué")?.try_into().unwrap());
        etat.phrases = u64::from_le_bytes(o.get(31..39).ok_or("fichier tronqué")?.try_into().unwrap());
        let mut pos = 39;
        for v in [&mut etat.enc.emb, &mut etat.enc.dense, &mut etat.cible.emb, &mut etat.cible.dense, &mut etat.pred.dense, &mut etat.acc] {
            let octets = o.get(pos..pos + 4 * v.len()).ok_or("fichier tronqué")?;
            for (x, c) in v.iter_mut().zip(octets.chunks_exact(4)) {
                *x = f32::from_le_bytes(c.try_into().unwrap());
            }
            pos += 4 * v.len();
        }
        Ok(etat)
    }
}

// ——— Données en flux ———

/// Sépare les lignes gardées pour les mesures : une sur `modulo`, choisie par empreinte.
pub fn gardee(texte: &str, modulo: u64) -> bool {
    empreinte(texte) % modulo == 0
}

/// Garde de côté : phrases suivantes (1 sur 1 000), traductions (1 sur 500).
pub const MODULO_SUITE: u64 = 1000;
pub const MODULO_TRADUCTION: u64 = 500;
/// Variantes (1 sur 100) et demandes de tâches/courriers (1 sur 30).
pub const MODULO_VARIANTE: u64 = 100;
pub const MODULO_DEMANDE: u64 = 30;

const LONGUEUR_MAX: usize = 400;

fn couper(s: &str) -> &str {
    if s.len() <= LONGUEUR_MAX {
        return s;
    }
    let mut n = LONGUEUR_MAX;
    while !s.is_char_boundary(n) {
        n -= 1;
    }
    &s[..n]
}

/// Phrases de contexte lues avant la phrase à deviner (1 : la phrase d'avant seulement). Les
/// phrases d'avant sont mises bout à bout ; la ligne gardée de côté se choisit toujours d'après la
/// dernière, donc les mêmes suites sont mesurées quel que soit le contexte.
pub static CONTEXTE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1);

/// Phrases de contexte séparées par une tabulation au lieu d'une espace (export vers un autre
/// programme qui les lit une à une).
pub static SEPARER_CONTEXTE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn joindre(fenetre: &[String]) -> String {
    fenetre.join(if SEPARER_CONTEXTE.load(std::sync::atomic::Ordering::Relaxed) { "\t" } else { " " })
}

fn pousser(fenetre: &mut Vec<String>, t: String) {
    fenetre.push(t);
    let k = CONTEXTE.load(std::sync::atomic::Ordering::Relaxed).max(1);
    while fenetre.len() > k {
        fenetre.remove(0);
    }
}

/// Comment lire un fichier.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Forme {
    /// Une phrase par ligne, documents séparés par une ligne vide : paires (phrase, suivante).
    Suites,
    /// « a⇥b » : paires (a, b).
    Paires,
}

struct Source {
    chemin: PathBuf,
    taille: u64,
    poids: f64,
    lecteur: Option<BufReader<File>>,
}

/// Des paires tirées au hasard dans de gros fichiers, sans tout charger : morceaux lus à des
/// endroits tirés au hasard, versés dans une réserve mélangée.
pub struct Flux {
    sources: Vec<Source>,
    forme: Forme,
    modulo: u64,
    reserve: Vec<(String, String)>,
    capacite: usize,
    alea: Alea,
}

impl Flux {
    /// `fichiers` : (chemin, poids relatif). Les fichiers vides sont ignorés.
    pub fn nouveau(fichiers: &[(PathBuf, f64)], forme: Forme, modulo: u64, capacite: usize, graine: u64) -> Result<Self, String> {
        let sources: Vec<Source> = fichiers
            .iter()
            .filter_map(|(c, p)| {
                let taille = std::fs::metadata(c).ok()?.len();
                (taille > 4096 && *p > 0.0).then(|| Source { chemin: c.clone(), taille, poids: *p, lecteur: None })
            })
            .collect();
        if sources.is_empty() {
            return Err("aucun fichier lisible pour le flux".into());
        }
        Ok(Flux { sources, forme, modulo, reserve: Vec::with_capacity(capacite), capacite, alea: Alea::new(graine) })
    }

    fn lire_morceau(&mut self) -> Result<(), String> {
        let total: f64 = self.sources.iter().map(|s| s.poids).sum();
        let mut x = self.alea.reel() as f64 * total;
        let mut k = 0;
        while k + 1 < self.sources.len() && x >= self.sources[k].poids {
            x -= self.sources[k].poids;
            k += 1;
        }
        let pos = self.alea.suivant() % self.sources[k].taille;
        let (forme, modulo) = (self.forme, self.modulo);
        let src = &mut self.sources[k];
        if src.lecteur.is_none() {
            src.lecteur = Some(BufReader::with_capacity(1 << 16, File::open(&src.chemin).map_err(|e| format!("{} : {e}", src.chemin.display()))?));
        }
        let lecteur = src.lecteur.as_mut().unwrap();
        lecteur.seek(SeekFrom::Start(pos)).map_err(|e| e.to_string())?;
        let mut ligne = Vec::new();
        lecteur.read_until(b'\n', &mut ligne).map_err(|e| e.to_string())?; // ligne coupée
        let mut fenetre: Vec<String> = Vec::new();
        let mut pris = 0;
        while pris < 48 {
            ligne.clear();
            if lecteur.read_until(b'\n', &mut ligne).map_err(|e| e.to_string())? == 0 {
                break;
            }
            let Ok(t) = std::str::from_utf8(&ligne) else { fenetre.clear(); continue };
            let t = t.trim_end_matches(['\n', '\r']);
            match forme {
                Forme::Suites => {
                    if t.trim().is_empty() {
                        fenetre.clear();
                        continue;
                    }
                    let t = couper(t).to_string();
                    if let Some(p) = fenetre.last()
                        && !gardee(p, modulo)
                    {
                        self.reserve.push((fenetre.join(" "), t.clone()));
                        pris += 1;
                    }
                    pousser(&mut fenetre, t);
                }
                Forme::Paires => {
                    let mut c = t.split('\t');
                    let (Some(a), Some(b)) = (c.next(), c.next()) else { continue };
                    if a.is_empty() || b.is_empty() || a == b || gardee(a, modulo) {
                        continue;
                    }
                    self.reserve.push((couper(a).to_string(), couper(b).to_string()));
                    pris += 1;
                }
            }
        }
        Ok(())
    }

    /// `n` paires tirées au hasard dans la réserve (sans deux fois le même texte).
    pub fn tirer(&mut self, n: usize) -> Result<Vec<(String, String)>, String> {
        let mut garde = 0;
        while self.reserve.len() < self.capacite.max(n * 4) && garde < 100_000 {
            self.lire_morceau()?;
            garde += 1;
        }
        Ok(tirer_uniques(&mut self.reserve, n, &mut self.alea, true))
    }
}

/// Tire `n` paires distinctes (ni le même a, ni le même b deux fois) ; `retirer` les ôte de `v`.
fn tirer_uniques(v: &mut Vec<(String, String)>, n: usize, alea: &mut Alea, retirer: bool) -> Vec<(String, String)> {
    let mut vus = std::collections::HashSet::new();
    let mut lot = Vec::with_capacity(n);
    let mut essais = 0;
    while lot.len() < n && !v.is_empty() && essais < n * 20 {
        essais += 1;
        let i = alea.borne(v.len());
        let (ea, eb) = (empreinte(&v[i].0), empreinte(&v[i].1));
        if vus.contains(&ea) || vus.contains(&eb) {
            continue;
        }
        vus.insert(ea);
        vus.insert(eb);
        lot.push(if retirer { v.swap_remove(i) } else { v[i].clone() });
    }
    lot
}

/// Des paires gardées en mémoire (fichiers petits : variantes), tirées avec des poids par fichier.
pub struct Memoire {
    groupes: Vec<(Vec<(String, String)>, f64)>,
    alea: Alea,
}

impl Memoire {
    pub fn nouveau(groupes: Vec<(Vec<(String, String)>, f64)>, graine: u64) -> Self {
        Memoire { groupes: groupes.into_iter().filter(|g| !g.0.is_empty() && g.1 > 0.0).collect(), alea: Alea::new(graine) }
    }
    pub fn tirer(&mut self, n: usize) -> Vec<(String, String)> {
        let total: f64 = self.groupes.iter().map(|g| g.1).sum();
        let mut vus = std::collections::HashSet::new();
        let mut lot = Vec::with_capacity(n);
        let mut essais = 0;
        while lot.len() < n && essais < n * 20 && total > 0.0 {
            essais += 1;
            let mut x = self.alea.reel() as f64 * total;
            let mut k = 0;
            while k + 1 < self.groupes.len() && x >= self.groupes[k].1 {
                x -= self.groupes[k].1;
                k += 1;
            }
            let g = &self.groupes[k].0;
            let p = &g[self.alea.borne(g.len())];
            let (ea, eb) = (empreinte(&p.0), empreinte(&p.1));
            if vus.contains(&ea) || vus.contains(&eb) {
                continue;
            }
            vus.insert(ea);
            vus.insert(eb);
            lot.push(p.clone());
        }
        lot
    }
}

/// Lit un fichier « a⇥b[⇥…] » en mémoire et le sépare : (apprises, gardées pour les mesures).
pub fn lire_paires(chemin: &Path, modulo: u64) -> Result<(Vec<(String, String)>, Vec<(String, String)>), String> {
    let mut texte = String::new();
    File::open(chemin).and_then(|mut f| f.read_to_string(&mut texte)).map_err(|e| format!("{} : {e}", chemin.display()))?;
    let (mut app, mut test) = (Vec::new(), Vec::new());
    for l in texte.lines() {
        let mut c = l.split('\t');
        let (Some(a), Some(b)) = (c.next(), c.next()) else { continue };
        if a.is_empty() || b.is_empty() || a == b {
            continue;
        }
        let p = (couper(a).to_string(), couper(b).to_string());
        if gardee(a, modulo) { test.push(p) } else { app.push(p) }
    }
    Ok((app, test))
}

/// Les paires gardées de côté au début de fichiers (lecture des `octets_max` premiers octets).
pub fn paires_gardees(fichiers: &[PathBuf], forme: Forme, modulo: u64, octets_max: u64, par_fichier: usize) -> Vec<(String, String)> {
    let mut r = Vec::new();
    for f in fichiers {
        let Ok(fichier) = File::open(f) else { continue };
        let mut lecteur = BufReader::new(fichier.take(octets_max));
        let mut fenetre: Vec<String> = Vec::new();
        let mut pris = 0;
        let mut ligne = String::new();
        while pris < par_fichier {
            ligne.clear();
            match lecteur.read_line(&mut ligne) {
                Ok(0) | Err(_) => break,
                Ok(_) => {}
            }
            let t = ligne.trim_end_matches(['\n', '\r']);
            match forme {
                Forme::Suites => {
                    if t.trim().is_empty() {
                        fenetre.clear();
                        continue;
                    }
                    let t = couper(t).to_string();
                    if let Some(p) = fenetre.last()
                        && gardee(p, modulo)
                    {
                        r.push((joindre(&fenetre), t.clone()));
                        pris += 1;
                    }
                    pousser(&mut fenetre, t);
                }
                Forme::Paires => {
                    let mut c = t.split('\t');
                    let (Some(a), Some(b)) = (c.next(), c.next()) else { continue };
                    if !a.is_empty() && !b.is_empty() && a != b && gardee(a, modulo) {
                        r.push((couper(a).to_string(), couper(b).to_string()));
                        pris += 1;
                    }
                }
            }
        }
    }
    r
}

// ——— Mesures ———

/// Retire les paires dont le a ou le b est déjà vu (les mesures « parmi 100 » doivent avoir
/// une seule bonne réponse), puis mélange avec une graine fixe.
pub fn preparer_test(mut v: Vec<(String, String)>, max: usize) -> Vec<(String, String)> {
    let mut vus = std::collections::HashSet::new();
    v.retain(|(a, b)| vus.insert(empreinte(a)) & vus.insert(empreinte(b)));
    Alea::new(4242).melanger(&mut v);
    v.truncate(max);
    v
}

/// Retrouver la bonne paire parmi `groupe` : pour chaque a, le b le plus proche (cosinus) parmi
/// les b de son groupe est-il le bon ? Le hasard fait 1 / groupe.
pub fn retrouver(sens_a: &(dyn Fn(&str) -> Vec<f32> + Sync), sens_b: &(dyn Fn(&str) -> Vec<f32> + Sync), paires: &[(String, String)], groupe: usize) -> f64 {
    let za: Vec<Vec<f32>> = en_parallele(paires, |p| sens_a(&p.0));
    let zb: Vec<Vec<f32>> = en_parallele(paires, |p| sens_b(&p.1));
    let n = paires.len() / groupe * groupe;
    if n == 0 {
        return 0.0;
    }
    let rangs: Vec<usize> = (0..n).collect();
    let justes: usize = en_parallele(&rangs, |&i| {
        let g = i / groupe * groupe;
        let bon = cosinus(&za[i], &zb[i]);
        usize::from((g..g + groupe).all(|j| j == i || cosinus(&za[i], &zb[j]) < bon))
    })
    .into_iter()
    .sum();
    justes as f64 / n as f64
}

/// Classement des candidates : pour chaque a, les b de son groupe triés du plus au moins
/// probable (softmax des cosinus divisés par `tau`). Rend (bon en tête, bon dans les 5 premiers,
/// rang réciproque moyen, et pour chaque a : (probabilité donnée au premier, premier juste ?)).
pub fn classer(sens_a: &(dyn Fn(&str) -> Vec<f32> + Sync), sens_b: &(dyn Fn(&str) -> Vec<f32> + Sync), paires: &[(String, String)], groupe: usize, tau: f32) -> (f64, f64, f64, Vec<(f32, bool)>) {
    let za: Vec<Vec<f32>> = en_parallele(paires, |p| sens_a(&p.0));
    let zb: Vec<Vec<f32>> = en_parallele(paires, |p| sens_b(&p.1));
    let n = paires.len() / groupe * groupe;
    let rangs: Vec<usize> = (0..n).collect();
    let r: Vec<(usize, f32)> = en_parallele(&rangs, |&i| {
        let g = i / groupe * groupe;
        let s: Vec<f32> = (g..g + groupe).map(|j| cosinus(&za[i], &zb[j]) / tau).collect();
        let m = s.iter().cloned().fold(f32::MIN, f32::max);
        let somme: f32 = s.iter().map(|x| (x - m).exp()).sum();
        let bon = s[i - g];
        let rang = s.iter().filter(|&&x| x > bon).count();
        (rang, 1.0 / somme) // probabilité du premier = e^0 / somme
    });
    let nf = n.max(1) as f64;
    let top1 = r.iter().filter(|x| x.0 == 0).count() as f64 / nf;
    let top5 = r.iter().filter(|x| x.0 < 5).count() as f64 / nf;
    let mrr = r.iter().map(|x| 1.0 / (x.0 + 1) as f64).sum::<f64>() / nf;
    (top1, top5, mrr, r.iter().map(|x| (x.1, x.0 == 0)).collect())
}

/// Écart moyen entre la probabilité annoncée et la justesse réelle, par tranches de 10 %
/// (pondéré par le nombre de réponses ; 0 = probabilités honnêtes). Rend aussi les tranches.
pub fn ecart_calibration(v: &[(f32, bool)]) -> (f64, Vec<(usize, usize, f64)>) {
    let mut t = vec![(0usize, 0usize, 0f64); 10];
    for &(p, ok) in v {
        let k = ((p * 10.0) as usize).min(9);
        t[k].0 += usize::from(ok);
        t[k].1 += 1;
        t[k].2 += p as f64;
    }
    let n = v.len().max(1) as f64;
    let ece = t.iter().filter(|x| x.1 > 0).map(|x| (x.0 as f64 / x.1 as f64 - x.2 / x.1 as f64).abs() * x.1 as f64 / n).sum();
    (ece, t)
}

/// Même chose avec un seul encodeur pour a et b.
pub fn retrouver_avec(s: &dyn Sens, paires: &[(String, String)], groupe: usize) -> f64 {
    retrouver(&|t| s.sens(t), &|t| s.sens(t), paires, groupe)
}

// ——— Sonde de l'aiguilleur : classeur appris sur le sens gelé d'un encodeur ———

/// Un aiguilleur simple posé sur un encodeur gelé : softmax sur le sens normalisé (moyenne et
/// écart-type de chaque nombre), plus une partie large sur les racines et paires de mots
/// (comme `Reglage::recommande`), vote de plusieurs membres. Sert à comparer les encodeurs à
/// réglage égal ; ce n'est pas l'aiguilleur de l'appli (qui affine aussi l'encodeur).
pub struct Sonde<'a> {
    sens: &'a dyn Sens,
    pub classes: Vec<String>,
    moyenne: Vec<f32>,
    ecart: Vec<f32>,
    membres: Vec<(Vec<f32>, Vec<f32>, Vec<f32>)>,
    large_bits: u32,
}

fn case_large(f: u64, c: usize, masque: usize) -> usize {
    let h = f.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (c as u64 + 1).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    ((h ^ (h >> 29)) as usize) & masque
}

impl<'a> Sonde<'a> {
    /// `large_bits` = 0 : pas de partie large (le sens seul).
    pub fn apprendre(sens: &'a dyn Sens, exemples: &[(String, String)], epoques: usize, membres: usize, large_bits: u32) -> Self {
        let mut classes: Vec<String> = exemples.iter().map(|e| e.1.clone()).collect();
        classes.sort();
        classes.dedup();
        let k = classes.len();
        let cibles: Vec<usize> = exemples.iter().map(|e| classes.binary_search(&e.1).unwrap()).collect();
        let zs: Vec<Vec<f32>> = en_parallele(exemples, |e| sens.sens(&e.0));
        let dz = zs.first().map_or(0, |z| z.len());
        let n = zs.len().max(1) as f32;
        let moyenne: Vec<f32> = (0..dz).map(|i| zs.iter().map(|z| z[i]).sum::<f32>() / n).collect();
        let ecart: Vec<f32> = (0..dz).map(|i| (zs.iter().map(|z| (z[i] - moyenne[i]).powi(2)).sum::<f32>() / n).sqrt().max(1e-4)).collect();
        let zn: Vec<Vec<f32>> = zs.iter().map(|z| (0..dz).map(|i| (z[i] - moyenne[i]) / ecart[i] / (dz as f32).sqrt()).collect()).collect();
        let larges: Vec<Vec<(u64, f32)>> = if large_bits > 0 { exemples.iter().map(|e| crate::modele::traits_large(&e.0, 6)).collect() } else { vec![Vec::new(); exemples.len()] };
        let graines: Vec<u64> = (0..membres as u64).collect();
        let membres: Vec<(Vec<f32>, Vec<f32>, Vec<f32>)> = en_parallele(&graines, |&g| {
            let mut a = Alea::new(7 + g * 1000);
            let (mut w, mut b) = (vec![0f32; k * dz], vec![0f32; k]);
            let mut large = if large_bits > 0 { vec![0f32; 1 << large_bits] } else { Vec::new() };
            let masque = large.len().wrapping_sub(1);
            let mut ordre: Vec<usize> = (0..zn.len()).collect();
            for ep in 0..epoques {
                a.melanger(&mut ordre);
                let lr = 0.5 / (1.0 + ep as f32 * 0.1);
                for &i in &ordre {
                    let z = &zn[i];
                    let l = &larges[i];
                    let s_l = 1.0 / l.iter().map(|t| t.1).sum::<f32>().max(1.0).sqrt();
                    let mut p: Vec<f32> = (0..k).map(|c| b[c] + dot(&w[c * dz..(c + 1) * dz], z)).collect();
                    if !large.is_empty() {
                        for (c, x) in p.iter_mut().enumerate() {
                            *x += s_l * l.iter().map(|&(f, q)| q * large[case_large(f, c, masque)]).sum::<f32>();
                        }
                    }
                    let m = p.iter().cloned().fold(f32::MIN, f32::max);
                    p.iter_mut().for_each(|x| *x = (*x - m).exp());
                    let t: f32 = p.iter().sum();
                    for c in 0..k {
                        let g = p[c] / t - if c == cibles[i] { 1.0 } else { 0.0 };
                        if g.abs() < 1e-5 {
                            continue;
                        }
                        b[c] -= lr * 0.1 * g;
                        axpy(&mut w[c * dz..(c + 1) * dz], -lr * g, z);
                        if !large.is_empty() {
                            for &(f, q) in l {
                                large[case_large(f, c, masque)] -= 0.1 * g * q * s_l;
                            }
                        }
                    }
                }
            }
            (w, b, large)
        });
        Sonde { sens, classes, moyenne, ecart, membres, large_bits }
    }

    /// Probabilités moyennes des membres.
    pub fn probabilites(&self, demande: &str) -> Vec<f32> {
        let z = self.sens.sens(demande);
        let dz = z.len();
        let zn: Vec<f32> = (0..dz).map(|i| (z[i] - self.moyenne[i]) / self.ecart[i] / (dz as f32).sqrt()).collect();
        let l = if self.large_bits > 0 { crate::modele::traits_large(demande, 6) } else { Vec::new() };
        let s_l = 1.0 / l.iter().map(|t| t.1).sum::<f32>().max(1.0).sqrt();
        let k = self.classes.len();
        let mut total = vec![0f32; k];
        for (w, b, large) in &self.membres {
            let masque = large.len().wrapping_sub(1);
            let mut p: Vec<f32> = (0..k).map(|c| b[c] + dot(&w[c * dz..(c + 1) * dz], &zn)).collect();
            if !large.is_empty() {
                for (c, x) in p.iter_mut().enumerate() {
                    *x += s_l * l.iter().map(|&(f, q)| q * large[case_large(f, c, masque)]).sum::<f32>();
                }
            }
            let m = p.iter().cloned().fold(f32::MIN, f32::max);
            p.iter_mut().for_each(|x| *x = (*x - m).exp());
            let t: f32 = p.iter().sum();
            axpy(&mut total, 1.0 / (t * self.membres.len() as f32), &p);
        }
        total
    }
}

impl crate::modele::Classeur for Sonde<'_> {
    fn classement(&self, demande: &str, n: usize) -> Vec<(String, f32)> {
        let mut v: Vec<(String, f32)> = self.classes.iter().cloned().zip(self.probabilites(demande)).collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1));
        v.truncate(n);
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// La couche par paquets (`couche`) = `b` puis un `axpy` par entrée, au bit près (session
    /// performance), sur des tailles pleines et incomplètes, et sur l'encodeur du dépôt.
    #[test]
    fn couche_par_paquets_identique_aux_axpy() {
        let reference = |b: &[f32], x: &[f32], w: &[f32]| {
            let mut y = b.to_vec();
            for j in 0..x.len() {
                axpy(&mut y, x[j], &w[j * b.len()..(j + 1) * b.len()]);
            }
            y
        };
        let bits = |v: &[f32]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
        for (n, m) in [(384, 128), (256, 384), (45, 7), (32, 1), (1, 3)] {
            let b: Vec<f32> = (0..n).map(|i| (i as f32 * 0.11).cos()).collect();
            let x: Vec<f32> = (0..m).map(|i| (i as f32 * 0.7).sin()).collect();
            let w: Vec<f32> = (0..n * m).map(|i| (i as f32 * 0.013).sin()).collect();
            assert_eq!(bits(&couche(&b, &x, &w)), bits(&reference(&b, &x, &w)), "{n} × {m}");
        }
        let Some(o) = crate::figes::sens_du_depot() else { return };
        let enc = EncodeurSens::depuis_octets(&o).unwrap();
        // Encodeur double installé : on vérifie la 1re partie (passe() n'existe que pour un simple).
        let enc = enc.parties().map_or(enc.clone(), |(premier, _)| premier.clone());
        let (w1, b1, w2, b2) = enc.parts();
        for t in ["Écris un mail à Mme Rousseau au sujet de la facture F-207.", "passe en mode sombre", "", "12 × 7 = ?"] {
            let p = enc.passe(t);
            let mut h = reference(b1, &p.e, w1);
            h.iter_mut().for_each(|x| *x = x.tanh());
            assert_eq!(bits(&p.h), bits(&h), "{t}");
            assert_eq!(bits(&p.z), bits(&reference(b2, &h, w2)), "{t}");
        }
    }

    #[test]
    fn demi_precision() {
        for h in 0..=u16::MAX {
            if (h >> 10) & 0x1f != 0x1f {
                assert_eq!(f16_rapide(h).to_bits(), depuis_f16(h).to_bits(), "{h:#06x}");
            }
        }
        for x in [0.0f32, 1.0, -1.0, 0.5, 0.123_456, -3.75, 1e-5, 65_000.0, -0.000_061] {
            let y = depuis_f16(vers_f16(x));
            assert!((x - y).abs() <= x.abs() * 1e-3 + 1e-7, "{x} → {y}");
        }
    }

    #[test]
    fn traits_stables() {
        let a = traits("Écris à M. Dupont 1 250 €", 17);
        assert_eq!(a, traits("ecris a m. dupont 9 999 €", 17));
        assert!(a.iter().all(|t| t.0 < 1 << 17));
        assert!(!traits("bonjour", 12).is_empty());
    }

    #[test]
    fn lecture_unique_identique() {
        let mut textes: Vec<String> = [
            "", "a", "Écris à M. Dupont 1 250 € ?", "Ne mets pas le mode sombre, stp.", "Rappelle-moi d'appeler Paul demain à 14h30",
            "Est-ce que j'ai appelé Paul hier ?", "Don't open the tab right away, please!", "İSTANBUL ΣΟΦΟΣ straße ﬁn ǅ 3 kg + 5 % = ?",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        textes.push("mot ".repeat(200));
        textes.push(". ".repeat(300) + "ne mets pas le mode sombre");
        textes.push("a".repeat(500) + " b, c");
        let alphabet: Vec<char> = "abcéèàçôñ ABÉİΣ0123456789 .,;:!? +-×*/÷=%€$£ '\"\n-_«»…ﬁ".chars().collect();
        let mut x: u64 = 0x9e37_79b9_7f4a_7c15;
        for k in 0..2000usize {
            let mut s = String::new();
            for _ in 0..[5, 40, 300, 1500][k % 4] {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                s.push(alphabet[(x % alphabet.len() as u64) as usize]);
            }
            textes.push(s);
        }
        let cle = |v: Vec<(u32, f32)>| v.into_iter().map(|(c, p)| (c, p.to_bits())).collect::<Vec<_>>();
        for t in &textes {
            for drapeaux in 0..8u32 {
                let (nb, or, fo) = (drapeaux & 1 != 0, drapeaux & 2 != 0, drapeaux & 4 != 0);
                for bits in [12u32, 17] {
                    let mut a = traits(t, bits);
                    if nb {
                        a.extend(traits_nombres(t, bits));
                    }
                    if or {
                        a.extend(traits_ordre(t, bits));
                    }
                    if fo {
                        a.extend(traits_fonctions(t, bits));
                    }
                    assert_eq!(cle(a), cle(traits_tous(t, bits, nb, or, fo)), "{t:?} ({nb}, {or}, {fo}, {bits})");
                }
            }
        }
    }

    #[test]
    fn sortes_des_nombres() {
        let sortes = |t: &str| nombres(t).into_iter().map(|n| (n.sorte, n.ordre)).collect::<Vec<_>>();
        assert_eq!(sortes("Paie 860 € et 12 € le 14 juillet 2031"), [("montant", 3), ("montant", 2), ("date", 2), ("annee", 4)]);
        assert_eq!(sortes("rdv à 14h30 le 12/03, 3 kg, 15 % de 1 240,50 €"), [("heure", 2), ("date", 2), ("poids", 1), ("pourcentage", 2), ("montant", 4)]);
        assert_eq!(sortes("facture F-212, SIRET 12345678901234, 3,5 et 4,219"), [("numero", 3), ("numero", 14), ("decimal", 1), ("entier", 4)]);
        assert_eq!(sortes("70 °F, 81 lb, 235 miles, 2 litres, 3 jours"), [("temperature", 2), ("poids", 2), ("longueur", 3), ("volume", 1), ("duree", 1)]);
        let mut a = Alea::new(3);
        let v = changer_valeurs("Paie 860 € le 14 juillet 2031", &mut a);
        assert_eq!(sortes(&v), sortes("Paie 860 € le 14 juillet 2031"));
        let s = changer_sorte("J'ai acheté 3 kg de pommes", &mut a).unwrap();
        assert!(!s.contains("kg") && s.contains("3 "), "{s}");
        assert!(!remplir_nombres("Relance {destinataire} pour {montant}", &mut a).contains("{montant}"));
        // Caractère dont la minuscule fait deux caractères : les positions restent justes.
        for t in ["İstanbul a 15 millions d'habitants en 2020", "İİİ 3 kg"] {
            let _ = changer_sorte(t, &mut a);
            let _ = changer_valeurs(t, &mut a);
            let _ = changer_finement(t, &mut a);
        }
        assert_ne!(traits_nombres("2031", 17), traits_nombres("4219", 17));
        // Ordre et négation.
        let mut a1 = traits_ordre("Paul appelle Marie demain", 17);
        let mut a2 = traits_ordre("Marie appelle Paul demain", 17);
        a1.sort_by_key(|x| x.0);
        a2.sort_by_key(|x| x.0);
        assert_ne!(a1, a2);
        assert!(traits_ordre("Mets le mode sombre", 17).len() < traits_ordre("Ne mets pas le mode sombre", 17).len());
        assert_eq!(nier("Mets le mode sombre.").as_deref(), Some("Ne mets pas le mode sombre."));
        assert_eq!(nier("Ouvre un onglet").as_deref(), Some("N'ouvre pas un onglet"));
        assert_eq!(nier("Open a new tab").as_deref(), Some("Don't open a new tab"));
        assert_eq!(nier("Je veux un café"), None);
        assert_eq!(nier("Ne mets pas le son"), None);
        assert_ne!(traits_fonctions("Rappelle-moi d'appeler Paul demain", 17), traits_fonctions("Est-ce que j'ai appelé Paul hier ?", 17));
        assert_eq!(traits_fonctions("C'est urgent, s'il te plaît, envoie la facture.", 17).len(), 2 + 0 + 1 - 1 + 1);
    }

    #[test]
    fn apprend_et_relit() {
        let d = Dims { bits: 10, e: 16, c: 24, z: 16, nombres: true, ordre: true, fonctions: true };
        let mut etat = Etat::nouveau(d, 1);
        let paires: Vec<(String, String)> = (0..32).map(|i| (format!("phrase numéro {i} sur le chat"), format!("sentence about the cat {i}"))).collect();
        let nombres = vec![("3 kg de pommes".to_string(), "5 kg de pommes".to_string(), "3 € de pommes".to_string()), ("le 12 mai".into(), "le 20 mai".into(), "le 12 %".into())];
        let lot = Lot { suivantes: paires.clone(), variantes: paires.clone(), traductions: paires, nombres, enseignant: Vec::new() };
        let r = Reglages { chauffe: 1, total: 10, ..Reglages::default() };
        let b0 = etat.etape(&lot, &r);
        for _ in 0..5 {
            etat.etape(&lot, &r);
        }
        assert!(b0.jepa.is_finite() && b0.variantes.is_finite());
        let o = etat.en_octets();
        let relu = Etat::depuis_octets(&o).unwrap();
        assert_eq!(relu.pas, 6);
        assert_eq!(relu.enc.encoder("le chat"), etat.enc.encoder("le chat"));
        let enc = EncodeurSens::depuis_octets(&crate::coffre::chiffrer(&etat.enc.en_octets()).unwrap()).unwrap();
        // Encodeur double : relu à l'identique, sens = les deux bout à bout (normés chacun).
        let dbl = EncodeurSens::double(etat.enc.clone(), etat.cible.clone());
        let relu = EncodeurSens::depuis_octets(&crate::coffre::chiffrer(&dbl.en_octets()).unwrap()).unwrap();
        assert_eq!(relu.dims.z, 2 * d.z);
        assert_eq!(relu.encoder("le chat").len(), 2 * d.z);
        assert!(cosinus(&relu.encoder("le chat"), &dbl.encoder("le chat")) > 0.999);
        assert!(cosinus(&enc.encoder("le chat"), &etat.enc.encoder("le chat")) > 0.999);
    }
}
